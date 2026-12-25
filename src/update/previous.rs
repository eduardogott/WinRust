//! The programs as they were before the last update, so that one click goes back to them when the new version misbehaves.
//! `keep` copies the installed files aside before an update replaces the first of them, `restore` puts them back. The
//! folder lies under Program Files like everything the updater touches: a normal user cannot change what comes back.
//! WinRust.exe itself (installer and updater) is not part of it: only the new one knows that its version is on hold.
//! Also a test target (no crate:: imports here but the hash).
//!
//!   index.txt:  winrust-previous 1
//!               from v0.8.9          the version the files are of
//!               to v0.9.0            the version that replaced them
//!               <sha256 hex> <path>  one line per file, stored as 0.exe, 1.exe ...
use super::manifest::{sha256_hex, ver};
use std::{fs, path::{Path, PathBuf}};

pub(crate) struct Kept {
    pub from: String,
    pub to: String,
    files: Vec<(String, PathBuf)>, // sha256, where it was installed
}

fn stored(dir: &Path, i: usize) -> PathBuf {
    dir.join(format!("{i}.exe"))
}

fn parse(text: &str) -> Option<Kept> {
    let mut lines = text.lines();
    if lines.next()? != "winrust-previous 1" {
        return None;
    }
    let (from, to) = (lines.next()?.strip_prefix("from ")?, lines.next()?.strip_prefix("to ")?);
    let files = lines.map(|l| l.split_once(' ').filter(|(sha, _)| sha.len() == 64).map(|(sha, p)| (sha.to_string(), PathBuf::from(p)))).collect::<Option<Vec<_>>>()?;
    (ver(from).is_some() && ver(to).is_some() && !files.is_empty()).then(|| Kept { from: from.into(), to: to.into(), files })
}

pub(crate) fn kept(dir: &Path) -> Option<Kept> {
    parse(&fs::read_to_string(dir.join("index.txt")).ok()?)
}

/// Copies `files` aside as version `from`, before the update to `to`. An update in several runs (WinRust.exe first, the
/// programs inside it later, a failed file again) keeps the set of its first run: later ones would store a mixture.
pub(crate) fn keep(dir: &Path, from: &str, to: &str, files: &[PathBuf]) -> Result<(), String> {
    if ver(from).zip(ver(to)).is_none_or(|(a, b)| a >= b) || files.is_empty() || kept(dir).is_some_and(|k| k.to == to) {
        return Ok(());
    }
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    let (new, gone) = (dir.with_extension("new"), dir.with_extension("gone"));
    let clear = |d: &Path| fs::remove_dir_all(d).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) });
    clear(&new).map_err(|e| err(&new, e))?;
    let copied = (|| {
        fs::create_dir_all(&new).map_err(|e| err(&new, e))?;
        let mut index = format!("winrust-previous 1\nfrom {from}\nto {to}\n");
        for (i, f) in files.iter().enumerate() {
            let bytes = fs::read(f).map_err(|e| err(f, e))?;
            fs::write(stored(&new, i), &bytes).map_err(|e| err(f, e))?;
            index += &format!("{} {}\n", sha256_hex(&bytes), f.display());
        }
        fs::write(new.join("index.txt"), index).map_err(|e| err(&new, e))
    })();
    if copied.is_err() {
        let _ = clear(&new); // an older set stays: it is still a whole one
        return copied;
    }
    // two renames instead of delete and copy: a power cut leaves one whole set or none, never half of one
    clear(&gone).map_err(|e| err(&gone, e))?;
    if dir.exists() {
        fs::rename(dir, &gone).map_err(|e| err(dir, e))?;
    }
    fs::rename(&new, dir).map_err(|e| err(dir, e))?;
    let _ = clear(&gone);
    Ok(())
}

/// Puts the kept files back where they are still installed and returns how many changed. Everything is checked before the
/// first one is touched. A failure can be repeated: what is back already is skipped.
pub(crate) fn restore(dir: &Path, k: &Kept, swap: &impl Fn(&Path, &[PathBuf]) -> Result<(), String>) -> Result<usize, String> {
    let mut todo = vec![];
    for (i, (sha, target)) in k.files.iter().enumerate() {
        let from = stored(dir, i);
        let bytes = fs::read(&from).map_err(|e| format!("{}: {e}", from.display()))?;
        if sha256_hex(&bytes) != *sha {
            return Err(format!("{}: damaged", from.display()));
        }
        match fs::read(target) {
            Ok(now) if sha256_hex(&now) == *sha => {}
            Ok(_) => todo.push((from, target.clone())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {} // uninstalled since
            Err(e) => return Err(format!("{}: {e}", target.display())),
        }
    }
    let mut errs = vec![];
    let n = todo.len();
    for (from, target) in todo {
        if let Err(e) = swap(&from, std::slice::from_ref(&target)) {
            errs.push(e);
        }
    }
    if errs.is_empty() { Ok(n) } else { Err(errs.join("; ")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl std::ops::Deref for Dir {
        type Target = Path;
        fn deref(&self) -> &Path { &self.0 }
    }
    impl Drop for Dir {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }
    fn dir(n: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("winrust-previous-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn swap(new: &Path, targets: &[PathBuf]) -> Result<(), String> {
        targets.iter().try_for_each(|t| fs::copy(new, t).map(|_| ()).map_err(|e| e.to_string()))
    }
    fn read(p: &Path) -> String { fs::read_to_string(p).unwrap() }

    #[test]
    fn goes_back_to_the_version_before_the_update() {
        let d = dir("back");
        let (store, a, b, gone) = (d.join("previous"), d.join("a b.exe"), d.join("b.exe"), d.join("gone.exe"));
        for f in [&a, &b, &gone] { fs::write(f, "v1").unwrap(); }
        keep(&store, "v0.1.0", "v0.2.0", &[a.clone(), b.clone(), gone.clone()]).unwrap();
        fs::write(&a, "v2").unwrap();
        // the second run of the same update must not store the mixture
        keep(&store, "v0.1.0", "v0.2.0", &[a.clone(), b.clone()]).unwrap();
        fs::write(&b, "v2").unwrap();
        fs::remove_file(&gone).unwrap(); // uninstalled in the meantime: does not come back
        let k = kept(&store).unwrap();
        assert_eq!((k.from.as_str(), k.to.as_str()), ("v0.1.0", "v0.2.0"));
        assert_eq!(restore(&store, &k, &swap), Ok(2));
        assert_eq!((read(&a), read(&b), gone.exists()), ("v1".into(), "v1".into(), false));
        assert_eq!(restore(&store, &k, &swap), Ok(0));
    }

    #[test]
    fn the_next_update_replaces_the_kept_set() {
        let d = dir("next");
        let (store, a) = (d.join("previous"), d.join("a.exe"));
        fs::write(&a, "v1").unwrap();
        keep(&store, "v0.1.0", "v0.2.0", std::slice::from_ref(&a)).unwrap();
        fs::write(&a, "v2").unwrap();
        keep(&store, "v0.2.0", "v0.3.0", std::slice::from_ref(&a)).unwrap();
        fs::write(&a, "v3").unwrap();
        let k = kept(&store).unwrap();
        assert_eq!((k.from.as_str(), restore(&store, &k, &swap), read(&a)), ("v0.2.0", Ok(1), "v2".into()));
        assert!(!d.join("previous.new").exists() && !d.join("previous.gone").exists());
    }

    #[test]
    fn a_reinstall_or_an_older_version_keeps_nothing() {
        let d = dir("same");
        let (store, a) = (d.join("previous"), d.join("a.exe"));
        fs::write(&a, "v1").unwrap();
        for (from, to) in [("v0.2.0", "v0.2.0"), ("v0.3.0", "v0.2.0"), ("local", "v0.2.0")] {
            keep(&store, from, to, std::slice::from_ref(&a)).unwrap();
            assert!(kept(&store).is_none(), "{from} {to}");
        }
    }

    #[test]
    fn a_failed_copy_leaves_the_older_set() {
        let d = dir("fail");
        let (store, a) = (d.join("previous"), d.join("a.exe"));
        fs::write(&a, "v1").unwrap();
        keep(&store, "v0.1.0", "v0.2.0", std::slice::from_ref(&a)).unwrap();
        assert!(keep(&store, "v0.2.0", "v0.3.0", &[a.clone(), d.join("no.exe")]).is_err());
        assert_eq!(kept(&store).unwrap().to, "v0.2.0");
    }

    #[test]
    fn a_damaged_copy_changes_nothing() {
        let d = dir("bad");
        let (store, a, b) = (d.join("previous"), d.join("a.exe"), d.join("b.exe"));
        for f in [&a, &b] { fs::write(f, "v1").unwrap(); }
        keep(&store, "v0.1.0", "v0.2.0", &[a.clone(), b.clone()]).unwrap();
        for f in [&a, &b] { fs::write(f, "v2").unwrap(); }
        fs::write(store.join("1.exe"), "v").unwrap();
        assert!(restore(&store, &kept(&store).unwrap(), &swap).is_err());
        assert_eq!((read(&a), read(&b)), ("v2".into(), "v2".into()));
    }

    #[test]
    fn odd_index_files_are_no_set() {
        for t in ["", "winrust-previous 2\nfrom v1\nto v2\n", "winrust-previous 1\nfrom v1\nto v2\n", "winrust-previous 1\nfrom x\nto v2\n", "winrust-previous 1\nfrom v1\nto v2\nshort C:\\a.exe\n"] {
            assert!(parse(t).is_none(), "{t:?}");
        }
    }
}
