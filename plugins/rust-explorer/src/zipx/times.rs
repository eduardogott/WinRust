//! DOS times, as a ZIP stores them.
use crate::exact as fs;
use std::{path::Path, time::{Duration, SystemTime, UNIX_EPOCH}};

/// (DOS time, DOS date) of the file's modification, in local time.
pub fn dos_time(p: &Path) -> (u16, u16) {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, Storage::FileSystem::FileTimeToLocalFileTime, System::Time::FileTimeToSystemTime};
    let t = fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    let Some(t) = t else { return (0, 0x21) };
    let ft100 = t.as_secs() * 10_000_000 + (t.subsec_nanos() / 100) as u64 + 116_444_736_000_000_000;
    let (ft, mut local, mut st) = (FILETIME { dwLowDateTime: ft100 as u32, dwHighDateTime: (ft100 >> 32) as u32 }, unsafe { std::mem::zeroed::<FILETIME>() }, unsafe { std::mem::zeroed::<SYSTEMTIME>() });
    unsafe {
        if FileTimeToLocalFileTime(&ft, &mut local) == 0 || FileTimeToSystemTime(&local, &mut st) == 0 || st.wYear < 1980 {
            return (0, 0x21);
        }
    }
    ((st.wHour << 11) | (st.wMinute << 5) | (st.wSecond / 2), ((st.wYear - 1980) << 9) | (st.wMonth << 5) | st.wDay)
}

/// The moment a (DOS time, DOS date) pair stands for (local time); None for "no time" (date 0 or the 1980-01-01 placeholder).
pub(super) fn from_dos(t: (u16, u16)) -> Option<SystemTime> {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, Storage::FileSystem::LocalFileTimeToFileTime, System::Time::SystemTimeToFileTime};
    let (tm, dt) = t;
    if dt == 0 || (dt == 0x21 && tm == 0) {
        return None;
    }
    let st = SYSTEMTIME { wYear: (dt >> 9) + 1980, wMonth: (dt >> 5) & 15, wDayOfWeek: 0, wDay: dt & 31, wHour: tm >> 11, wMinute: (tm >> 5) & 63, wSecond: (tm & 31) * 2, wMilliseconds: 0 };
    let (mut local, mut utc) = unsafe { (std::mem::zeroed::<FILETIME>(), std::mem::zeroed::<FILETIME>()) };
    unsafe {
        if SystemTimeToFileTime(&st, &mut local) == 0 || LocalFileTimeToFileTime(&local, &mut utc) == 0 {
            return None;
        }
    }
    let t100 = (utc.dwHighDateTime as u64) << 32 | utc.dwLowDateTime as u64;
    t100.checked_sub(116_444_736_000_000_000).map(|x| UNIX_EPOCH + Duration::from_nanos(x * 100))
}

pub(super) fn set_mtime(path: &Path, t: SystemTime) {
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_FLAG_BACKUP_SEMANTICS lets a folder be opened too
    if let Ok(f) = fs::OpenOptions::new().write(true).custom_flags(0x0200_0000).open(fs::exact(path)) {
        let _ = f.set_modified(t);
    }
}

/// A DOS time as FILETIME ticks (what the file list sorts and shows); 0 for none.
pub fn dos_to_filetime(t: (u16, u16)) -> u64 {
    from_dos(t).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() * 10_000_000 + 116_444_736_000_000_000)
}
