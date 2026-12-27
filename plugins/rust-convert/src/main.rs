#![windows_subsystem = "windows"]
//! Converter: a window for FFmpeg. `rust-convert <files...>` opens with them.
mod install;
mod keep;
mod texts;
mod tools;
mod ui;
mod work;

fn main() {
    winrust_common::crash::log_panics("rust-convert");
    ui::run(winrust_common::launch::args().skip(1).map(Into::into).collect());
}

/// Hands `value` to a window's thread as the message's lParam; the window takes it with Box::from_raw.
fn post<T>(window: isize, msg: u32, wp: usize, value: T) {
    use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;
    let p = Box::into_raw(Box::new(value));
    unsafe {
        if PostMessageW(window as _, msg, wp, p as isize) == 0 {
            drop(Box::from_raw(p)); // the window is gone
        }
    }
}
