#![windows_subsystem = "windows"]
//! App uninstaller.
use winrust_gui::gui::*;

fn main() {
    let main = window("winrust-apps", winrust_common::install::component_label("rust-apps"), 900, 600, proc, MAIN, 0);
    run(main, &[]);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
        return 0;
    }
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}
