//! Finds files with the same contents: by size, then by a hash of both ends, then by a hash of everything. Reads only.
use super::reader::{self, Key, Seen, Skip};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs, io::{Seek, SeekFrom}, sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}};

/// How much of the start and of the end is looked at first.
const END: u64 = 64 << 10;

/// `id` is the caller's own.
pub struct Candidate { pub id: u32, pub path: String }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy { pub id: u32, pub path: String, pub seen: Seen }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group { pub size: u64, pub copies: Vec<Copy> }

impl Group {
    /// What deleting all copies but one frees. A file with more names (hard links) keeps its space when one of them goes.
    pub fn wasted(&self) -> u64 {
        let alone = self.copies.iter().filter(|c| c.seen.links <= 1).count();
        self.size.saturating_mul(alone.min(self.copies.len().saturating_sub(1)) as u64)
    }
}

/// Files that were not compared, by reason.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub cloud: usize,
    /// Symlinks and the like, and more names of a file that is there already.
    pub links: usize,
    /// Changed since the scan or while they were read.
    pub changed: usize,
    pub unreadable: usize,
}

impl Skipped {
    fn add(&mut self, s: Skip) {
        *(match s { Skip::Cloud => &mut self.cloud, Skip::Link => &mut self.links, Skip::Unreadable => &mut self.unreadable }) += 1;
    }
}

/// How far it is: files while `reading` is false (both ends of each), then bytes.
#[derive(Default)]
pub struct Progress { pub stop: AtomicBool, pub reading: AtomicBool, pub done: AtomicU64, pub all: AtomicU64 }

impl Progress {
    pub fn begin(&self, reading: bool, all: u64) {
        self.reading.store(reading, Relaxed);
        self.done.store(0, Relaxed);
        self.all.store(all, Relaxed);
    }
    pub fn stopped(&self) -> bool { self.stop.load(Relaxed) }
}

#[derive(Default)]
pub struct Found { pub groups: Vec<Group>, pub skipped: Skipped, /** Not everything was compared; the groups are right all the same. */ pub stopped: bool }

/// The files (size, whatever) that share their size with another one, the biggest first. Empty files are all alike and take nothing.
pub fn same_size<T>(files: impl Iterator<Item = (u64, T)>, least: u64) -> Vec<(u64, Vec<T>)> {
    let mut by: HashMap<u64, Vec<T>> = HashMap::new();
    for (size, f) in files { if size >= least.max(1) { by.entry(size).or_default().push(f); } }
    let mut v: Vec<_> = by.into_iter().filter(|(_, f)| f.len() > 1).collect();
    v.sort_unstable_by_key(|(size, _)| std::cmp::Reverse(*size));
    v
}

type Hash = [u8; 32];

/// The hash of both ends: of the whole file when they meet.
fn ends(f: &mut fs::File, size: u64, stop: &AtomicBool) -> std::io::Result<Option<Hash>> {
    let mut h = Sha256::new();
    let first = size.min(END);
    let last = (size - first).min(END);
    let mut all = reader::read(f, first, stop, |b| h.update(b))?;
    f.seek(SeekFrom::Start(size - last))?;
    all &= reader::read(f, last, stop, |b| h.update(b))?;
    Ok(all.then(|| h.finalize().into()))
}

/// Splits files of one size by what `hash` says of each; None drops it.
fn split(files: Vec<Copy>, mut hash: impl FnMut(&Copy) -> Option<Hash>) -> Vec<Vec<Copy>> {
    let mut by: BTreeMap<Hash, Vec<Copy>> = BTreeMap::new();
    for c in files { if let Some(h) = hash(&c) { by.entry(h).or_default().push(c); } }
    by.into_values().filter(|v| v.len() > 1).collect()
}

/// `sizes` are the scan's: a file that has another size by now is left out.
pub fn find(sizes: Vec<(u64, Vec<Candidate>)>, p: &Progress) -> Found {
    let (mut skipped, mut out) = (Skipped::default(), vec![]);
    p.begin(false, sizes.iter().map(|s| s.1.len() as u64).sum());
    let mut near: Vec<(u64, Vec<Copy>)> = vec![];
    for (size, files) in sizes {
        let mut names: HashSet<Key> = HashSet::new();
        let mut by: BTreeMap<Hash, Vec<Copy>> = BTreeMap::new();
        for c in files {
            if p.stopped() { break; }
            p.done.fetch_add(1, Relaxed);
            let (mut f, seen) = match reader::open(&c.path, false) { Ok(x) => x, Err(s) => { skipped.add(s); continue } };
            if seen.size != size { skipped.changed += 1; continue; }
            if !names.insert(seen.key) { skipped.links += 1; continue; }
            match ends(&mut f, size, &p.stop) {
                Ok(Some(h)) => by.entry(h).or_default().push(Copy { id: c.id, path: c.path, seen }),
                Ok(None) => {}
                Err(_) => skipped.unreadable += 1,
            }
        }
        for v in by.into_values().filter(|v| v.len() > 1) { near.push((size, v)); }
    }
    let read = |size: u64| if size > 2 * END { size } else { 0 }; // both ends were the whole file
    p.begin(true, near.iter().map(|(size, v)| read(*size).saturating_mul(v.len() as u64)).fold(0, u64::saturating_add));
    for (size, files) in near {
        let groups = if read(size) == 0 { vec![files] } else {
            split(files, |c| {
                if p.stopped() { return None; }
                let before = p.done.load(Relaxed);
                let r = whole(c, p);
                p.done.store(before.saturating_add(size), Relaxed); // also after a file that was given up half way
                match r { Ok(h) => h, Err(true) => { skipped.changed += 1; None } Err(false) => { skipped.unreadable += 1; None } }
            })
        };
        for mut copies in groups {
            copies.retain(|c| same_still(c) || { skipped.changed += 1; false });
            copies.sort_by(|a, b| a.path.cmp(&b.path));
            if copies.len() > 1 { out.push(Group { size, copies }); }
        }
    }
    out.sort_by(|a, b| b.wasted().cmp(&a.wasted()).then_with(|| a.copies[0].path.cmp(&b.copies[0].path)));
    Found { groups: out, skipped, stopped: p.stopped() }
}

/// Nothing was written to it since it was looked at first.
fn same_still(c: &Copy) -> bool { reader::open(&c.path, false).is_ok_and(|(_, s)| (s.key, s.size, s.modified) == (c.seen.key, c.seen.size, c.seen.modified)) }

/// None when stopped. The error says whether the file changed.
fn whole(c: &Copy, p: &Progress) -> Result<Option<Hash>, bool> {
    let (mut f, s) = reader::open(&c.path, false).map_err(|_| false)?;
    if (s.key, s.size, s.modified) != (c.seen.key, c.seen.size, c.seen.modified) { return Err(true); }
    let mut h = Sha256::new();
    let all = reader::read(&mut f, s.size, &p.stop, |b| { h.update(b); p.done.fetch_add(b.len() as u64, Relaxed); });
    match all {
        Ok(all) => Ok(all.then(|| h.finalize().into())),
        Err(_) => Err(reader::seen(&f).is_none_or(|now| now.size != s.size)),
    }
}

/// Folders whose identical files are meant to be there (Windows, programs and what they share) or are nobody's business
/// (the Recycle Bin, the quarantine), in lower case. One that `scope` itself lies in is not left out: it was asked for.
pub fn left_out(scope: &str) -> Vec<String> {
    use windows_sys::Win32::UI::Shell::{FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Windows};
    let drive = scope.get(..2).unwrap_or("C:");
    let mut v: Vec<String> = ["Windows", "Program Files", "Program Files (x86)", "ProgramData", "$Recycle.Bin", "System Volume Information", "$Extend", "Recovery", ".rs-du-quarantine"]
        .iter().map(|n| format!(r"{drive}\{n}")).collect();
    v.extend([&FOLDERID_Windows, &FOLDERID_ProgramFiles, &FOLDERID_ProgramFilesX86, &FOLDERID_ProgramData].into_iter().filter_map(crate::folders::known).map(|p| p.to_string_lossy().into_owned()));
    let mut v: Vec<String> = v.iter().map(|p| p.trim_end_matches('\\').to_lowercase()).collect();
    v.sort();
    v.dedup();
    v.retain(|p| !inside(scope, p));
    v
}

/// `path` is `dir` (in lower case) or lies in it.
pub fn inside(path: &str, dir: &str) -> bool {
    let low = path.to_lowercase();
    low.strip_prefix(dir.trim_end_matches('\\')).is_some_and(|r| r.is_empty() || r.starts_with('\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sizes_that_repeat_are_looked_at() {
        let files = [(5, "a"), (9, "b"), (5, "c"), (0, "d"), (0, "e"), (9, "f"), (9, "g"), (3, "h"), (3, "i")];
        assert_eq!(same_size(files.into_iter(), 4), [(9, vec!["b", "f", "g"]), (5, vec!["a", "c"])]);
        assert_eq!(same_size(files.into_iter(), 0).len(), 3);
    }

    #[test]
    fn hard_linked_copies_free_nothing() {
        let c = |links| Copy { id: 0, path: String::new(), seen: Seen { links, ..Default::default() } };
        let g = |links: &[u32]| Group { size: 10, copies: links.iter().map(|&l| c(l)).collect() }.wasted();
        assert_eq!((g(&[1, 1, 1]), g(&[1, 2]), g(&[2, 2]), g(&[1, 1, 2]), g(&[])), (20, 10, 0, 20, 0));
        assert_eq!(Group { size: u64::MAX, copies: vec![c(1); 3] }.wasted(), u64::MAX);
    }

    #[test]
    fn what_was_asked_for_is_not_left_out() {
        let v = left_out(r"D:\");
        assert!(v.contains(&r"d:\windows".to_string()) && v.contains(&r"d:\program files".to_string()) && v.contains(&r"d:\$recycle.bin".to_string()), "{v:?}");
        assert!(!left_out(r"D:\Program Files\Game\x").contains(&r"d:\program files".to_string()));
        assert!(inside(r"D:\Windows\WinSxS\a", r"d:\windows") && inside(r"D:\WINDOWS", r"d:\windows") && !inside(r"D:\Windows.old", r"d:\windows"));
    }

    #[test]
    fn identical_files_are_found_and_others_are_not() {
        let d = std::env::temp_dir().join(format!("winrust-same-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("sub")).unwrap();
        let big: Vec<u8> = (0..400_000u32).map(|i| (i / 7) as u8).collect();
        let mut middle = big.clone();
        middle[200_000] ^= 1; // both ends are the same
        let mut start = big.clone();
        start[0] ^= 1;
        for (n, data) in [("a", &big[..]), ("sub/b", &big), ("c", &middle), ("d", &start), ("e", b"xx"), ("f", b"xx"), ("g", b"xy")] { fs::write(d.join(n), data).unwrap(); }
        let linked = fs::hard_link(d.join("a"), d.join("z")).is_ok();
        let candidates = || {
            let names = ["a", "z", "sub/b", "c", "d", "e", "f", "g", "gone"];
            let len = |n: &str| fs::metadata(d.join(n)).map_or(2, |m| m.len());
            same_size(names.iter().enumerate().filter(|(i, _)| *i != 1 || linked).map(|(i, n)| (len(n), Candidate { id: i as u32, path: d.join(n).to_string_lossy().replace('/', "\\") })), 1)
        };
        let p = Progress::default();
        let f = find(candidates(), &p);
        let ids: Vec<Vec<u32>> = f.groups.iter().map(|g| g.copies.iter().map(|c| c.id).collect()).collect();
        assert_eq!(ids, [[0, 2], [5, 6]]);
        assert_eq!((f.skipped, f.stopped), (Skipped { links: linked as usize, unreadable: 1, ..Default::default() }, false));
        assert_eq!((p.done.load(Relaxed), p.all.load(Relaxed)), (1_200_000, 1_200_000));
        let mut wrong = candidates();
        wrong[0].0 += 1; // they were longer when the drive was read
        assert_eq!(find(wrong, &Progress::default()).skipped.changed, 4 + linked as usize);
        let p = Progress::default();
        p.stop.store(true, Relaxed);
        let f = find(candidates(), &p);
        assert!(f.stopped && f.groups.is_empty());
        fs::remove_dir_all(&d).unwrap();
    }
}
