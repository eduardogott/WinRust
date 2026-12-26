#![windows_subsystem = "windows"]
//! Everything that starts with Windows in one list, and a note when something new joins it.
mod change;
mod entry;
mod seen;
mod single;
mod ui;
mod watch;

use winrust_gui::gui::*;

/// Start arguments: show this entry; take the place of the window that restarts itself as administrator.
const SHOW: &str = "--show";
const AGAIN: &str = "--again";

fn main() {
    winrust_common::crash::log_panics("rust-startup");
    let args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let (first, rest) = args.split_first().map_or(("", &[][..]), |(f, r)| (f.as_str(), r));
    match first {
        change::VERB => std::process::exit(change::serve(rest) as i32),
        "--watch" => watch::run(),
        _ => {
            let id = rest.first().filter(|id| first == SHOW && entry::valid_id(id)).map(String::as_str);
            if !single::taken(id, first == AGAIN) {
                ui::run(id);
            }
        }
    }
}

/// Hands `value` to a window's thread as the message's lParam; the window takes it with Box::from_raw.
fn post<T>(window: isize, msg: u32, wp: usize, value: T) {
    let p = Box::into_raw(Box::new(value));
    unsafe {
        if PostMessageW(window as HWND, msg, wp, p as LPARAM) == 0 {
            drop(Box::from_raw(p)); // the window is gone
        }
    }
}
