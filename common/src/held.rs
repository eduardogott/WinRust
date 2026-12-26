//! Work of an elevated program in a folder that a normal user can change.
use crate::folders::linked;
use std::{fs, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::Path};
use windows_sys::Win32::Storage::FileSystem::*;

/// A folder this elevated process works in, held by a file of ours inside it. As long as that is open, neither the folder nor
/// one above it can be renamed or turned into a junction that leads somewhere else (Windows does that to empty folders only,
/// and a handle on the folder itself would not prevent it). Windows removes the file when the handle closes.
pub struct Held(#[allow(dead_code)] fs::File);

impl Held {
    /// None when `dir` is not the real folder of that name: it is a link, or there is one on the way.
    pub fn new(dir: &Path) -> Option<Held> {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if linked(dir) { return None; } // the check below is the one that counts, this one spares a stranger's folder the file
        let p = dir.join(format!(".winrust-{}-{}.tmp", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let f = fs::OpenOptions::new().write(true).create_new(true).access_mode(FILE_GENERIC_WRITE | DELETE).share_mode(0)
            .attributes(FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_TEMPORARY).custom_flags(FILE_FLAG_DELETE_ON_CLOSE).open(&p).ok()?;
        let mut b = vec![0u16; 1 << 15];
        let n = unsafe { GetFinalPathNameByHandleW(f.as_raw_handle(), b.as_mut_ptr(), b.len() as u32, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS) } as usize;
        let low = |s: &str| s.trim_start_matches(r"\\?\").replace('/', "\\").to_lowercase();
        let real = String::from_utf16(b.get(..n).filter(|_| n > 0)?).ok()?;
        (low(&real) == low(p.to_str()?)).then_some(Held(f))
    }

    /// The same for a folder that may be gone: it is made again, each level inside one that is already held.
    pub fn make(dir: &Path) -> Option<Held> {
        if let Some(h) = Held::new(dir) { return Some(h); }
        if !matches!(dir.symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound) { return None; }
        let _above = Held::make(dir.parent()?)?;
        fs::create_dir(dir).ok()?;
        Held::new(dir)
    }
}
