//! Writes a file of its own and reads it back, past the cache. The file goes away with its handle, however this ends.
use super::speed::{Jumps, Rate, rate};
use crate::gui::w;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Instant;
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{IO::OVERLAPPED, Memory::*},
};

const BIG: u64 = 1 << 20;
const SMALL: u64 = 4096;
/// The longest each of the random parts runs.
const RANDOM_SECS: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Results {
    pub write: Rate,
    pub read: Rate,
    pub random_read: Rate,
    pub random_write: Rate,
}

#[derive(Default)]
pub struct Shared {
    pub cancel: AtomicBool,
    pub percent: AtomicU32,
}

/// Page-aligned memory, as unbuffered access wants.
struct Buffer(*mut u8);

impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe { VirtualFree(self.0.cast(), 0, MEM_RELEASE) };
    }
}

struct File(HANDLE);

impl Drop for File {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

impl File {
    fn create(path: &Path) -> io::Result<File> {
        let flags = FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH | FILE_FLAG_DELETE_ON_CLOSE;
        let h = unsafe { CreateFileW(w(&path.to_string_lossy()).as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, std::ptr::null(), CREATE_NEW, flags, std::ptr::null_mut()) };
        if h == INVALID_HANDLE_VALUE { Err(io::Error::last_os_error()) } else { Ok(File(h)) }
    }

    fn at(&self, offset: u64, data: *mut u8, len: u64, write: bool) -> io::Result<()> {
        let mut o: OVERLAPPED = unsafe { std::mem::zeroed() };
        o.Anonymous.Anonymous.Offset = offset as u32;
        o.Anonymous.Anonymous.OffsetHigh = (offset >> 32) as u32;
        let mut done = 0;
        let ok = unsafe {
            if write { WriteFile(self.0, data, len as u32, &mut done, &mut o) } else { ReadFile(self.0, data, len as u32, &mut done, &mut o) }
        };
        if ok == 0 || done as u64 != len {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

/// The test file for the drive `root` ("D:\"): in the user's temporary folder when that is on it, else at its top.
pub fn test_path(root: &str) -> PathBuf {
    let temp = std::env::temp_dir();
    let on_it = temp.to_string_lossy().get(..2).is_some_and(|d| root.get(..2).is_some_and(|r| r.eq_ignore_ascii_case(d)));
    let folder = if on_it { temp } else { PathBuf::from(root) };
    folder.join(format!("winrust-speedtest-{}-{}.tmp", std::process::id(), crate::health::ticks()))
}

/// Ok(None) = cancelled.
pub fn measure(path: &Path, size: u64, shared: &Shared) -> io::Result<Option<Results>> {
    let file = File::create(path)?;
    let data = Buffer(unsafe { VirtualAlloc(std::ptr::null(), BIG as usize, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) }.cast());
    if data.0.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mut jumps = Jumps::new();
    // noise: a drive that compresses would otherwise report its compression
    for chunk in unsafe { std::slice::from_raw_parts_mut(data.0, BIG as usize) }.chunks_mut(8) {
        chunk.copy_from_slice(&jumps.number().to_le_bytes()[..chunk.len()]);
    }
    let mut results = Results::default();
    let blocks = size / BIG;
    for (pass, write) in [(0u32, true), (1, false)] {
        let start = Instant::now();
        for i in 0..blocks {
            if shared.cancel.load(Relaxed) {
                return Ok(None);
            }
            file.at(i * BIG, data.0, BIG, write)?;
            shared.percent.store(pass * 25 + (i * 25 / blocks) as u32, Relaxed);
        }
        let r = rate(blocks * BIG, BIG, start.elapsed().as_secs_f64());
        if write { results.write = r } else { results.read = r }
    }
    for (pass, write) in [(2u32, false), (3, true)] {
        let start = Instant::now();
        let mut n = 0u64;
        while start.elapsed().as_secs_f64() < RANDOM_SECS && n < 50_000 {
            if shared.cancel.load(Relaxed) {
                return Ok(None);
            }
            file.at(jumps.offset(blocks * BIG, SMALL), data.0, SMALL, write)?;
            n += 1;
            shared.percent.store(pass * 25 + (start.elapsed().as_secs_f64() / RANDOM_SECS * 25.0).min(24.0) as u32, Relaxed);
        }
        let r = rate(n * SMALL, SMALL, start.elapsed().as_secs_f64());
        if write { results.random_write = r } else { results.random_read = r }
    }
    Ok(Some(results))
}

/// The letters a test can run on (fixed and removable drives), with their free and total bytes.
pub fn volumes() -> Vec<(String, u64, u64)> {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| mask & 1 << i != 0).filter_map(|i| {
        let root = format!("{}:\\", (b'A' + i) as char);
        let wide = w(&root);
        if ![REMOVABLE, FIXED].contains(&unsafe { GetDriveTypeW(wide.as_ptr()) }) {
            return None;
        }
        let (mut free, mut total) = (0, 0);
        (unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) } != 0).then_some((root, free, total))
    }).collect()
}
