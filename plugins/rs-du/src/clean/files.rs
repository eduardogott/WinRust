//! Deleting and moving files as an administrator in folders a normal user can change.
use super::*;
use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::LocalFree, Security::{Authorization::*, *}, Storage::FileSystem::*};

/// A folder this elevated process works in, held by a file of ours inside it. As long as that is open, neither the folder nor
/// one above it can be renamed or turned into a junction that leads somewhere else (Windows does that to empty folders only,
/// and a handle on the folder itself would not prevent it). Windows removes the file when the handle closes.
pub(super) struct Held(#[allow(dead_code)] fs::File);

impl Held {
    /// None when `dir` is not the real folder of that name: it is a link, or there is one on the way.
    pub(super) fn new(dir: &Path) -> Option<Held> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if linked(dir) { return None; } // the check below is the one that counts, this one spares a stranger's folder the file
        let p = dir.join(format!(".rs-du-{}-{}.tmp", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let f = fs::OpenOptions::new().write(true).create_new(true).access_mode(FILE_GENERIC_WRITE | DELETE).share_mode(0)
            .attributes(FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_TEMPORARY).custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(&p).ok()?;
        let mut b = vec![0u16; 1 << 15];
        let n = unsafe { GetFinalPathNameByHandleW(f.as_raw_handle(), b.as_mut_ptr(), b.len() as u32, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS) } as usize;
        let low = |s: &str| s.trim_start_matches(r"\\?\").replace('/', "\\").to_lowercase();
        let real = String::from_utf16(b.get(..n).filter(|_| n > 0)?).ok()?;
        (low(&real) == low(p.to_str()?)).then_some(Held(f))
    }

    /// The same for a folder that may be gone: it is made again, each level inside one that is already held.
    pub(super) fn make(dir: &Path) -> Option<Held> {
        if let Some(h) = Held::new(dir) { return Some(h); }
        if !matches!(dir.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) { return None; }
        let _above = Held::make(dir.parent()?)?;
        fs::create_dir(dir).ok()?;
        Held::new(dir)
    }
}

/// Leaves a folder to administrators and SYSTEM alone (under a drive root the other users may edit it, or have made it first
/// with rights of their own). Goes by handle: a link put in its place is refused and not followed to what it leads to.
pub(super) fn close(dir: &Path) -> bool {
    let Ok(f) = fs::OpenOptions::new().access_mode(READ_CONTROL | WRITE_DAC | WRITE_OWNER | FILE_READ_ATTRIBUTES).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).open(dir) else { return false };
    if !f.metadata().is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) { return false; }
    let sddl: Vec<u16> = "O:BAD:P(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)\0".encode_utf16().collect();
    let mut sd = null_mut();
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, null_mut()) == 0 { return false; }
        // not SetSecurityInfo: it hands the new rights down to what earlier runs put in here, and a file that was brought back
        // would open for administrators only
        let ok = SetKernelObjectSecurity(f.as_raw_handle(), OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, sd) != 0;
        LocalFree(sd);
        ok
    }
}

/// Moves on the same drive, never over something that is already there (std's rename would replace a file).
pub(super) fn move_new(from: &Path, to: &Path) -> std::io::Result<()> {
    let wide = |p: &Path| -> Vec<u16> { r"\\?\".encode_utf16().filter(|_| !p.as_os_str().as_encoded_bytes().starts_with(br"\\?\")).chain(p.as_os_str().encode_wide()).chain([0]).collect() };
    if unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), 0) } != 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Bytes under `p`, not following symlinks/junctions.
pub(super) fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_symlink() => 0,
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(_) => fs::symlink_metadata(e.path()).map_or(0, |m| m.len()),
            Err(_) => 0,
        })
        .sum()
}

pub(super) fn size_of(p: &Path) -> u64 {
    p.symlink_metadata().map_or(0, |m| if m.is_dir() { dir_size(p) } else if m.is_file() { m.len() } else { 0 })
}

/// Neither written nor created within `age` (a folder: nothing inside it either).
pub(super) fn older(p: &Path, age: Duration) -> bool {
    let Ok(m) = p.symlink_metadata() else { return false };
    let own = [m.modified(), m.created()].into_iter().flatten().all(|t| t.elapsed().is_ok_and(|e| e >= age));
    own && (!m.is_dir() || fs::read_dir(p).into_iter().flatten().flatten().all(|e| older(&e.path(), age)))
}

/// What emptying `dir` takes, with sizes. Entries touched within `min_age` stay, running programs and installers still need
/// them; of a folder with something new in it only the old contents go. Links stay: they take no space.
pub(super) fn contents(dir: &Path, min_age: Duration, out: &mut Vec<(PathBuf, u64)>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (p, Ok(t)) = (e.path(), e.file_type()) else { continue };
        if t.is_symlink() { continue; }
        if !min_age.is_zero() && !older(&p, min_age) {
            if t.is_dir() { contents(&p, min_age, out); }
            continue;
        }
        let size = size_of(&p);
        out.push((p, size));
    }
}

/// Deletes for good; what is in use or not ours stays.
pub(super) fn erase(p: &Path) {
    let Ok(m) = p.symlink_metadata() else { return };
    // remove_dir_all works by handle and removes links inside without following them
    let _ = if m.is_dir() { fs::remove_dir_all(p) } else if m.is_file() { fs::remove_file(p) } else { Ok(()) };
}

/// Keeps the folder of the last path held: the paths of one item mostly lie side by side.
#[derive(Default)]
pub(super) struct Holder(Option<(PathBuf, Option<Held>)>);

impl Holder {
    /// True when the folder `p` lies in is the real one, and stays so until the next call.
    pub(super) fn hold(&mut self, p: &Path) -> bool {
        let Some(dir) = p.parent() else { return false };
        if self.0.as_ref().is_none_or(|h| h.0 != dir) { self.0 = Some((dir.into(), Held::new(dir))); }
        self.0.as_ref().is_some_and(|h| h.1.is_some())
    }
}

/// A folder of its own for one test, with its real name.
#[cfg(test)]
pub(super) fn test_dir(name: &str) -> PathBuf {
    let t = env::temp_dir().canonicalize().unwrap();
    let d = PathBuf::from(t.to_string_lossy().trim_start_matches(r"\\?\")).join(format!("rs-du-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(d: &Path, age: Duration) -> Vec<(String, u64)> {
        let mut v = vec![];
        contents(d, age, &mut v);
        let mut v: Vec<_> = v.into_iter().map(|(p, s)| (p.strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"), s)).collect();
        v.sort();
        v
    }

    #[test]
    fn contents_and_erase_empty_a_folder_but_keep_it() {
        let d = test_dir("wipe");
        fs::create_dir_all(d.join("a/b")).unwrap();
        fs::write(d.join("a/b/f"), [0u8; 100]).unwrap();
        fs::write(d.join("g"), [0u8; 50]).unwrap();
        assert_eq!(dir_size(&d), 150);
        assert!(names(&d, Duration::from_secs(3600)).is_empty(), "new files stay");
        assert_eq!(names(&d, Duration::ZERO), [("a".into(), 100), ("g".into(), 50)]);
        for n in ["a", "g", "missing"] { erase(&d.join(n)); }
        assert!(d.is_dir() && fs::read_dir(&d).unwrap().count() == 0);
        fs::remove_dir(&d).unwrap();
    }

    #[test]
    fn a_new_folder_stays_and_its_old_contents_go() {
        use std::os::windows::fs::FileTimesExt;
        let d = test_dir("age");
        for p in ["new/old", "old/deeper"] { fs::create_dir_all(d.join(p)).unwrap(); }
        let t = SystemTime::now() - Duration::from_secs(7200);
        for p in ["new/old", "old/deeper", "old"] {
            let f = fs::OpenOptions::new().write(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(d.join(p)).unwrap();
            f.set_times(fs::FileTimes::new().set_created(t).set_modified(t)).unwrap();
        }
        assert_eq!(names(&d, Duration::from_secs(3600)), [("new/old".into(), 0), ("old".into(), 0)]);
        fs::remove_dir_all(&d).unwrap();
    }

    /// The rights of `p` as text.
    fn rights(p: &Path) -> String {
        let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        let (mut sd, mut text, mut n) = (null_mut(), null_mut(), 0);
        unsafe {
            assert_eq!(GetNamedSecurityInfoW(w.as_ptr(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, null_mut(), null_mut(), null_mut(), null_mut(), &mut sd), 0);
            assert!(ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, SDDL_REVISION_1, DACL_SECURITY_INFORMATION, &mut text, &mut n) != 0);
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(text, n as usize)).trim_end_matches('\0').to_string();
            LocalFree(text as _);
            LocalFree(sd);
            s
        }
    }

    #[test]
    fn closing_the_quarantine_leaves_the_files_in_it_their_rights() {
        let d = test_dir("rights");
        fs::create_dir(d.join("run")).unwrap();
        fs::write(d.join("run/1"), "x").unwrap();
        let (folder, file) = (rights(&d), rights(&d.join("run/1")));
        if close(&d) { // without administrator rights it cannot be done
            assert_ne!(rights(&d), folder);
            assert_eq!(rights(&d.join("run/1")), file);
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn nothing_is_moved_over_a_file() {
        let d = test_dir("move");
        let (a, b, c) = (d.join("a"), d.join("b"), d.join("c"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        assert!(move_new(&a, &b).is_err());
        assert_eq!(fs::read_to_string(&b).unwrap(), "b");
        move_new(&a, &c).unwrap();
        assert_eq!((a.exists(), fs::read_to_string(&c).unwrap()), (false, "a".into()));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_junction_is_neither_held_nor_cleaned() {
        let d = test_dir("linked");
        fs::create_dir_all(d.join("real/sub")).unwrap();
        let link = d.join("link");
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(d.join("real")).output().unwrap().status.success());
        assert!(!linked(&d.join("real/sub")) && !linked(&d.join("missing")));
        assert!(linked(&link) && linked(&link.join("sub")));
        assert!(Held::new(&d.join("real/sub")).is_some() && Held::new(&d.join("missing")).is_none());
        assert!(Held::new(&link).is_none() && Held::new(&link.join("sub")).is_none());
        assert!(Held::make(&link).is_none() && Held::make(&link.join("sub/new")).is_none() && !d.join("real/sub/new").exists());
        assert!(Held::make(&d.join("real/a/b")).is_some() && d.join("real/a/b").is_dir());
        assert!(!Holder::default().hold(&link.join("sub")) && Holder::default().hold(&d.join("real/sub")));
        assert_eq!(names(&d, Duration::ZERO).len(), 1, "the link stays");
        erase(&link);
        assert!(d.join("real/sub").is_dir());
        fs::remove_dir(&link).unwrap(); // the junction itself, never its target
        fs::remove_dir_all(&d).unwrap();
    }
}
