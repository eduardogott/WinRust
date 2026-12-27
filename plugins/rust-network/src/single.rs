//! One window per session: a second start brings the first to the front.
use std::{ptr::null, ptr::null_mut, sync::atomic::{AtomicU32, Ordering::Relaxed}, thread::sleep, time::Duration};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
    System::DataExchange::COPYDATASTRUCT,
    System::Threading::CreateMutexW,
};
use winrust_gui::gui::*;

pub const CLASS: &str = "winrust-network";
/// WM_COPYDATA with this mark carries the path for `--show`.
const SHOW_MARK: usize = 0x5752_4E31;

/// Sent to the first window by the second start.
pub fn msg() -> u32 {
    static M: AtomicU32 = AtomicU32::new(0);
    if M.load(Relaxed) == 0 {
        M.store(unsafe { RegisterWindowMessageW(w("WinRustNetworkShow").as_ptr()) }, Relaxed);
    }
    M.load(Relaxed)
}

/// True: another window is there and was called to the front. `replace`: this start takes the place of the caller
/// (restarted as administrator), so it does not look. `show`: the program the first one is to choose.
pub fn taken(replace: bool, show: Option<&str>) -> bool {
    let first = unsafe {
        // kept until the program ends. No handle at all: it belongs to a first program that runs as administrator
        let mutex = CreateMutexW(null(), 0, w(r"Local\WinRustNetwork").as_ptr());
        !mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    };
    if first || replace {
        return false;
    }
    // the first one may still be starting
    for _ in 0..20 {
        let h = unsafe { FindWindowW(w(CLASS).as_ptr(), null()) };
        if !h.is_null() {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(h, &mut pid);
                AllowSetForegroundWindow(pid);
                if let Some(path) = show {
                    let text = w(path);
                    let data = COPYDATASTRUCT { dwData: SHOW_MARK, cbData: (text.len() * 2) as u32, lpData: text.as_ptr().cast_mut().cast() };
                    SendMessageTimeoutW(h, WM_COPYDATA, 0, &data as *const _ as isize, SMTO_ABORTIFHUNG, 3000, null_mut());
                }
                PostMessageW(h, msg(), 0, 0);
            }
            return true;
        }
        sleep(Duration::from_millis(100));
    }
    false // it was ending just now
}

/// The window's side: takes the message also from a program with fewer rights.
pub fn listen(h: HWND) {
    unsafe {
        ChangeWindowMessageFilterEx(h, msg(), MSGFLT_ALLOW, null_mut());
        ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, null_mut());
    }
}

/// The path in a WM_COPYDATA of ours; another program may send anything.
///
/// # Safety
/// `lp` is the lParam of a WM_COPYDATA.
pub unsafe fn shown(lp: LPARAM) -> Option<String> {
    let data = unsafe { (lp as *const COPYDATASTRUCT).as_ref() }?;
    if data.dwData != SHOW_MARK || data.lpData.is_null() || data.cbData > 4096 {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize) };
    let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16(&units).ok()
}

pub fn show(h: HWND) {
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}
