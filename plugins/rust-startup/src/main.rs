#![windows_subsystem = "windows"]
//! Startup manager.
use winrust_gui::gui::*;

fn main() {
    let main = window("winrust-startup", winrust_common::install::component_label("rust-startup"), 900, 600, proc, MAIN, 0);
    run(main, &[]);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
        return 0;
    }
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}
