#![windows_subsystem = "windows"]
//! WinRust Manual: starts every program of WinRust and explains the parts without a window of their own.
//! `rust-manual <topic>` opens that page (`smooth`, `topbar`, `search`...: the names after `==` in `texts\en.txt`).
mod apps;
mod page;
mod paint;
mod texts;
mod wnd;

use std::ptr::null;
use windows_sys::Win32::System::Threading::CreateMutexW;
use winrust_gui::gui::*;

fn main() {
    winrust_common::crash::log_panics("rust-manual");
    let topic = winrust_common::launch::args().nth(1).unwrap_or_default();
    unsafe {
        let m = CreateMutexW(null(), 0, w(r"Local\WinRustManual").as_ptr()); // kept until the process ends
        let there = FindWindowW(w(wnd::CLASS).as_ptr(), null());
        if !m.is_null() && GetLastError() == ERROR_ALREADY_EXISTS && !there.is_null() {
            ShowWindow(there, if IsIconic(there) != 0 { SW_RESTORE } else { SW_SHOW });
            SetForegroundWindow(there);
            return;
        }
    }
    run(wnd::create(&topic), &[]);
}
