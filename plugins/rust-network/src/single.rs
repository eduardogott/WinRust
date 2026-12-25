//! One window per session: a second start brings the first to the front.
use std::{ptr::null, ptr::null_mut, sync::atomic::{AtomicU32, Ordering::Relaxed}, thread::sleep, time::Duration};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
    System::Threading::CreateMutexW,
};
use winrust_gui::gui::*;

pub const CLASS: &str = "winrust-network";

/// Sent to the first window by the second start.
pub fn msg() -> u32 {
    static M: AtomicU32 = AtomicU32::new(0);
    if M.load(Relaxed) == 0 {
        M.store(unsafe { RegisterWindowMessageW(w("WinRustNetworkShow").as_ptr()) }, Relaxed);
    }
    M.load(Relaxed)
}

/// True: another window is there and was called to the front. `replace`: this start takes the place of the caller
/// (restarted as administrator), so it does not look.
pub fn taken(replace: bool) -> bool {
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
    unsafe { ChangeWindowMessageFilterEx(h, msg(), MSGFLT_ALLOW, null_mut()) };
}

pub fn show(h: HWND) {
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}
