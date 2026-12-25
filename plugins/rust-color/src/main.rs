#![windows_subsystem = "windows"]
//! Colour picker: a magnifier over the screen, the colour in every common format, shades, contrast, a history.
//! `--pick` picks at once and shows no window; `--background` waits for the hotkey (see `resident`).
mod app;
mod clipboard;
mod colour;
mod layout;
mod menu;
mod paint;
mod pick;
mod resident;
mod store;
mod swatches;
mod toast;
mod wnd;

use std::ptr::null;
use winrust_gui::gui::*;
use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Start {
    Window,
    Pick,
    Background,
}

fn start(args: impl Iterator<Item = String>) -> Start {
    let mut s = Start::Window;
    for a in args {
        match a.to_ascii_lowercase().as_str() {
            "--pick" | "/pick" => s = Start::Pick,
            resident::BACKGROUND if s == Start::Window => s = Start::Background,
            _ => {}
        }
    }
    s
}

/// One program per user session. true: this is the one. Else the other has been told what to do.
fn only_one(what: Start) -> bool {
    unsafe {
        let m = CreateMutexW(null(), 0, w(r"Local\WinRustColor").as_ptr()); // kept until the process ends
        if m.is_null() {
            return true;
        }
        // the other one may be starting (no window yet) or ending (the window is gone already)
        for _ in 0..50 {
            if matches!(WaitForSingleObject(m, 100), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                return true;
            }
            let h = FindWindowW(w(wnd::CLASS).as_ptr(), null());
            if !h.is_null() {
                if what != Start::Background {
                    let mut pid = 0;
                    GetWindowThreadProcessId(h, &mut pid);
                    AllowSetForegroundWindow(pid);
                    PostMessageW(h, app::WM_START, (what == Start::Pick) as usize, 0);
                }
                return false;
            }
        }
        false
    }
}

fn main() {
    winrust_common::crash::log_panics("rust-color");
    let what = start(winrust_common::launch::args().skip(1));
    if !only_one(what) {
        return;
    }
    let h = wnd::create();
    // picking once is not worth a hotkey, unless this process stays for it anyway
    if what != Start::Pick || resident::on() {
        app::hotkey();
    }
    match what {
        Start::Window => app::show(),
        Start::Pick => app::pick(),
        Start::Background => app::leave_if_done(), // switched off meanwhile: nothing to wait for
    }
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            if !wnd::key(&m) && IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments() {
        let s = |a: &[&str]| start(a.iter().map(|s| s.to_string()));
        assert_eq!(s(&[]), Start::Window);
        assert_eq!(s(&["--PICK"]), Start::Pick);
        assert_eq!(s(&["--background"]), Start::Background);
        assert_eq!(s(&["--pick", "--background"]), Start::Pick);
        assert_eq!(s(&["what", ""]), Start::Window);
    }
}
