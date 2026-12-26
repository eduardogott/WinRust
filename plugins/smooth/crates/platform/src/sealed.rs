//! What was copied is written down in a form only this Windows account can read (DPAPI, through `winrust_common::protect`):
//! the list, and every picture in it. Nothing is ever written in the clear because sealing failed.
//!
//! Other programs cannot read a sealed picture. The moment somebody drags one out or opens it, they get a copy: see `lend`.
use smooth_core::store::write_atomic;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;
use winrust_common::protect;

/// Sealed files begin with this, so that one from before can be told apart.
const MARK: &[u8] = b"SMOOTH-SEALED-1\n";
/// The end of the name of a sealed picture.
const END: &str = ".sealed";

pub fn seal(bytes: &[u8]) -> Result<Vec<u8>> {
    let b = protect::seal(bytes).ok_or_else(|| Error::other("Windows could not encrypt it"))?;
    Ok([MARK, &b].concat())
}
/// What is in it; bytes that were never sealed come back as they are.
pub fn open(bytes: Vec<u8>) -> Result<Vec<u8>> {
    match bytes.strip_prefix(MARK) {
        Some(b) => protect::open(b).ok_or_else(|| Error::new(ErrorKind::InvalidData, "sealed by another account, or damaged")),
        None => Ok(bytes),
    }
}
pub fn read(path: &Path) -> Result<Vec<u8>> {
    open(std::fs::read(path)?)
}
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    write_atomic(path, &seal(bytes)?)
}

/// The text of a sealed file, or `None` if there is none. As in `core::store`: a file that is busy is tried again, and
/// one that cannot be read is kept as `.bad`, because the next save would replace it.
pub fn text(path: &Path) -> Option<String> {
    let bad = || drop(std::fs::rename(path, path.with_extension("bad")));
    for wait in [0, 50, 150, 400, 900] {
        std::thread::sleep(Duration::from_millis(wait));
        match std::fs::read(path) {
            Ok(b) => {
                let t = open(b).ok().and_then(|b| String::from_utf8(b).ok());
                if t.is_none() {
                    bad();
                }
                return t;
            }
            Err(e) if e.kind() == ErrorKind::NotFound => return None,
            Err(_) => {}
        }
    }
    bad();
    None
}

pub fn is_sealed(path: &str) -> bool {
    path.ends_with(END)
}
/// The name a picture gets once it is sealed.
pub fn sealed_name(path: &Path) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(END);
    p.into()
}
/// Seal a picture an earlier version left as it was. Its new name, or `None` if it has to stay.
pub fn convert(path: &Path) -> Option<PathBuf> {
    let to = sealed_name(path);
    let b = std::fs::read(path).ok()?;
    write(&to, &b).ok()?;
    // The old one goes only when the new one can really be read.
    if read(&to).ok()? != b {
        return None;
    }
    let _ = std::fs::remove_file(path);
    Some(to)
}

/// Where the copies are that other programs may read.
fn lent() -> PathBuf {
    crate::util::data_dir().join("lent")
}
/// A path another program can read: the file itself, or a readable copy of a sealed one. `fixed` makes the copy
/// read-only: a program that changes pictures then asks for a new place, instead of saving into one that will be gone.
pub fn lend(path: &str, fixed: bool) -> Option<String> {
    lend_in(&lent(), path, fixed)
}
fn lend_in(dir: &Path, path: &str, fixed: bool) -> Option<String> {
    let Some(plain) = path.strip_suffix(END) else { return Some(path.to_string()) };
    let plain = Path::new(plain);
    // The folder has the name of the picture's own one, which differs for every picture.
    let dir = dir.join(plain.parent()?.file_name()?);
    let to = dir.join(plain.file_name()?);
    let b = read(Path::new(path)).ok()?;
    if std::fs::read(&to).ok().is_none_or(|there| there != b) {
        writable(&to, true);
        write_atomic(&to, &b).ok()?;
    }
    writable(&to, !fixed);
    Some(to.to_string_lossy().into_owned())
}
#[allow(clippy::permissions_set_readonly_false)] // Windows has no such thing as "writable by the world" here
fn writable(p: &Path, yes: bool) {
    if let Ok(m) = p.metadata() {
        let mut r = m.permissions();
        r.set_readonly(!yes);
        let _ = std::fs::set_permissions(p, r);
    }
}
/// Nobody needs the copies any more: when the program starts and when it ends.
pub fn take_back() {
    clear(&lent());
}
/// The copy of one picture, which has left the list.
pub fn take_back_one(path: &str) {
    if let Some(own) = path.strip_suffix(END).and_then(|p| Path::new(p).parent()?.file_name().map(|n| lent().join(n))) {
        clear(&own);
    }
}
fn clear(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // A link is not followed.
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            clear(&e.path());
        } else {
            writable(&e.path(), true);
            let _ = std::fs::remove_file(e.path());
        }
    }
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("smooth-sealed-{n}-{}", std::process::id()));
        clear(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    const SECRET: &[u8] = b"the harbour office opens at eight";

    #[test]
    fn nothing_readable_reaches_the_disk() {
        let d = dir("disk");
        let f = d.join("list");
        write(&f, SECRET).unwrap();
        let raw = std::fs::read(&f).unwrap();
        assert!(raw.starts_with(MARK) && !raw.windows(8).any(|w| w == &SECRET[..8]));
        assert_eq!(read(&f).unwrap(), SECRET);
        assert_eq!(text(&f).unwrap().as_bytes(), SECRET);
        clear(&d);
        assert!(!d.exists());
    }
    #[test]
    fn files_from_before_are_read_and_broken_ones_are_kept() {
        let d = dir("old");
        let f = d.join("list.bin");
        assert_eq!(text(&f), None);
        std::fs::write(&f, SECRET).unwrap();
        assert_eq!(text(&f).unwrap().as_bytes(), SECRET);
        std::fs::write(&f, [MARK, b"nonsense"].concat()).unwrap();
        assert_eq!(text(&f), None);
        assert!(!f.exists() && d.join("list.bad").exists());
        clear(&d);
    }
    #[test]
    fn a_picture_is_sealed_lent_and_taken_back() {
        let d = dir("lend");
        let own = d.join("stash").join("0123");
        std::fs::create_dir_all(&own).unwrap();
        let png = own.join("Screenshot 1.png");
        std::fs::write(&png, SECRET).unwrap();
        let sealed = convert(&png).unwrap();
        assert!(!png.exists() && is_sealed(&sealed.to_string_lossy()));
        let out = d.join("lent");
        for fixed in [true, false, true] {
            let p = lend_in(&out, &sealed.to_string_lossy(), fixed).unwrap();
            assert_eq!(Path::new(&p), out.join("0123").join("Screenshot 1.png"));
            assert_eq!(std::fs::read(&p).unwrap(), SECRET);
            assert_eq!(std::fs::metadata(&p).unwrap().permissions().readonly(), fixed);
        }
        clear(&out);
        assert!(!out.exists() && sealed.exists());
        // Not one of ours: nothing is copied.
        assert_eq!(lend_in(&out, r"C:\a.png", true).as_deref(), Some(r"C:\a.png"));
        assert!(!out.exists());
        clear(&d);
    }
}
