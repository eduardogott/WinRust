//! Reads a folder tree for comparing. Links and junctions are not followed; what cannot be read whole is marked unknown.

use super::plan::{Item, Meta, Scan, State, Why, nested};
use crate::*;
use crate::exact::{self, exact};
use std::{io::Read, os::windows::fs::OpenOptionsExt, sync::atomic::AtomicU64};
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_SEQUENTIAL_SCAN};

const MOST: usize = 200_000; // of each side
const DEEPEST: usize = 100;

pub(crate) struct Watch<'a> { pub(crate) stop: &'a AtomicBool, pub(crate) seen: &'a AtomicU64 }

pub(crate) enum Stop { Cancelled, Unreadable(PathBuf), TooMany }

pub(crate) fn meta(m: &fs::Metadata) -> Meta { Meta { dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.file_size() }, time: if m.is_dir() { 0 } else { m.last_write_time() } } }

pub(crate) fn tree(root: &Path, w: &Watch) -> Result<Scan, Stop> {
    let mut scan = Scan::default();
    read(root, PathBuf::new(), 0, &mut scan, w)?;
    // the folder itself unread: then there is nothing to compare, not an empty folder
    if scan.unknown.contains_key("") { return Err(Stop::Unreadable(root.to_path_buf())); }
    Ok(scan)
}

fn read(dir: &Path, rel: PathBuf, depth: usize, scan: &mut Scan, w: &Watch) -> Result<(), Stop> {
    let unknown = |scan: &mut Scan, rel: &Path, why| { scan.unknown.insert(rel.to_string_lossy().to_lowercase(), (rel.to_path_buf(), why)); };
    let entries = match exact::read_dir(dir) {
        Ok(e) if depth < DEEPEST => e,
        _ => { unknown(scan, &rel, Why::NoAccess); return Ok(()); }
    };
    for e in entries {
        if w.stop.load(Relaxed) { return Err(Stop::Cancelled); }
        let Ok(e) = e else { unknown(scan, &rel, Why::NoAccess); return Ok(()) };
        let name = e.file_name();
        // a name that is no text cannot be matched with the other side
        if name.to_str().is_none() { unknown(scan, &rel, Why::BadName); continue; }
        let below = rel.join(&name);
        let key = below.to_string_lossy().to_lowercase();
        let path = dir.join(&name);
        let Ok(m) = exact::symlink_metadata(&path) else { unknown(scan, &below, Why::NoAccess); continue };
        if m.file_type().is_symlink() { unknown(scan, &below, Why::Link); continue; }
        if scan.items.insert(key, (below.clone(), meta(&m))).is_some() { unknown(scan, &below, Why::SameName); continue; }
        w.seen.fetch_add(1, Relaxed);
        if scan.items.len() > MOST { return Err(Stop::TooMany); }
        if m.is_dir() { read(&path, below, depth + 1, scan, w)?; }
    }
    Ok(())
}

/// Opens a file to read it; None for one that would have to be fetched from a cloud first.
fn local(p: &Path) -> Option<fs::File> {
    let away = |a: u32| a & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS) != 0;
    if away(exact::symlink_metadata(p).ok()?.file_attributes()) { return None; }
    let f = fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_SEQUENTIAL_SCAN).open(exact(p)).ok()?;
    (!away(f.metadata().ok()?.file_attributes())).then_some(f)
}

/// Some(true): the same bytes. None: one of them could not be read.
fn equal(a: &Path, b: &Path, stop: &AtomicBool) -> Option<bool> {
    let (mut a, mut b) = (local(a)?, local(b)?);
    let fill = |f: &mut fs::File, buf: &mut [u8]| -> Option<usize> {
        let mut n = 0;
        while n < buf.len() {
            match f.read(&mut buf[n..]) { Ok(0) => break, Ok(k) => n += k, Err(_) => return None }
        }
        Some(n)
    };
    let (mut x, mut y) = (vec![0u8; 1 << 17], vec![0u8; 1 << 17]);
    loop {
        if stop.load(Relaxed) { return None; }
        let (n, m) = (fill(&mut a, &mut x)?, fill(&mut b, &mut y)?);
        if x[..n] != y[..m] { return Some(false); }
        if n == 0 { return Some(true); }
    }
}

/// Settles by their bytes the files both sides have with one size. What cannot be read is left alone.
pub(crate) fn contents(left: &Path, right: &Path, items: &mut [Item], w: &Watch) -> Result<(), Stop> {
    w.seen.store(0, Relaxed);
    for i in items {
        let (Some(l), Some(r)) = (i.left, i.right) else { continue };
        if l.dir || r.dir || l.size != r.size || matches!(i.state, State::Unknown(_) | State::Kind) { continue; }
        match equal(&left.join(&i.rel), &right.join(&i.rel), w.stop) {
            _ if w.stop.load(Relaxed) => return Err(Stop::Cancelled),
            Some(true) => i.state = State::Same,
            Some(false) if i.state == State::Same => i.state = State::Differs,
            Some(false) => {}
            None => i.state = State::Unknown(Why::Unread),
        }
        w.seen.fetch_add(1, Relaxed);
    }
    Ok(())
}

/// The same folder, or one inside the other: by the names Windows resolves them to (case, junctions, subst), and by the
/// numbers of the folders above them (a share of this computer under its network name).
pub(crate) fn overlap(a: &Path, b: &Path) -> bool {
    let real = |p: &Path| fs::canonicalize(exact(p)).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().into_owned();
    if nested(&real(a), &real(b)) || nested(&a.to_string_lossy(), &b.to_string_lossy()) { return true; }
    let id = |p: &Path| crate::desk::rename_entry(&exact(p)).map(|r| r.1).filter(|i| i.1 != [0; 16]);
    let holds = |outer: &Path, inner: &Path| id(outer).is_some_and(|o| inner.ancestors().any(|x| id(x) == Some(o)));
    holds(a, b) || holds(b, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_is_read_and_contents_tell_files_apart() {
        let d = env::temp_dir().join(format!("rx-scan-{}", std::process::id()));
        let (a, b) = (d.join("a"), d.join("b"));
        for r in [&a, &b] { fs::create_dir_all(r.join("s")).unwrap(); }
        fs::write(a.join(r"s\f"), "one").unwrap();
        fs::write(b.join(r"s\f"), "two").unwrap();
        fs::write(a.join("only"), "x").unwrap();
        let (stop, seen) = (AtomicBool::new(false), AtomicU64::new(0));
        let w = Watch { stop: &stop, seen: &seen };
        let (Ok(l), Ok(r)) = (tree(&a, &w), tree(&b, &w)) else { panic!() };
        let mut v = super::super::plan::compare(&l, &r);
        for i in &mut v { if i.left.is_some() && i.right.is_some() { i.state = State::Same; } }
        assert!(contents(&a, &b, &mut v, &w).is_ok());
        assert_eq!(v.iter().map(|i| i.state).collect::<Vec<_>>(), [State::OnlyLeft, State::Differs]);
        assert!(overlap(&a, &a.join("s")) && overlap(&d, &b) && !overlap(&a, &b));
        assert!(matches!(tree(&d.join("none"), &w), Err(Stop::Unreadable(_))));
        fs::remove_dir_all(d).unwrap();
    }
}
