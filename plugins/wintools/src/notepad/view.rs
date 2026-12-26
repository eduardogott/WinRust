//! What the View menu switches: word wrap, line numbers, colours. Kept for the next start.
use super::state::*;
use crate::{gui::*, richedit::*};
use std::cell::Cell;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct View {
    pub(super) wrap: bool,
    pub(super) numbers: bool,
    pub(super) colours: bool,
}

const DEFAULT: View = View { wrap: true, numbers: false, colours: true };

thread_local!(static VIEW: Cell<Option<View>> = const { Cell::new(None) });

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"WinRust\notepad.txt"))
}

impl View {
    fn parse(text: &str) -> Self {
        let mut v = DEFAULT;
        for l in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = l.split_once('=') else { continue };
            let Some(on) = ["0", "1"].iter().position(|s| *s == value.trim()).map(|i| i == 1) else { continue };
            match key.trim() {
                "wrap" => v.wrap = on,
                "numbers" => v.numbers = on,
                "colours" => v.colours = on,
                _ => {}
            }
        }
        v
    }
    fn text(self) -> String {
        format!("wrap={}\nnumbers={}\ncolours={}\n", self.wrap as u8, self.numbers as u8, self.colours as u8)
    }
}

pub(super) fn view() -> View {
    VIEW.get().unwrap_or_else(|| {
        let v = file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(DEFAULT, |s| View::parse(&s));
        VIEW.set(Some(v));
        v
    })
}

fn set(v: View) {
    VIEW.set(Some(v));
    if cfg!(test) {
        return; // the tester's own choices stay
    }
    if let Some(f) = file() {
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = winrust_common::style::write_atomic_bytes(&f, v.text().as_bytes());
    }
}

/// Lines end at the window's edge, or go on to the right.
pub(super) fn wrap(e: HWND) {
    send(e, EM_SETTARGETDEVICE, 0, !view().wrap as isize);
}

pub(super) const WRAP: usize = 20;
pub(super) const NUMBERS: usize = 21;
pub(super) const COLOURS: usize = 22;

pub(super) fn sync_menu() {
    let v = view();
    for (id, on) in [(WRAP, v.wrap), (NUMBERS, v.numbers), (COLOURS, v.colours)] {
        unsafe { CheckMenuItem(BAR.get() as HMENU, id as u32, MF_BYCOMMAND | if on { MF_CHECKED } else { MF_UNCHECKED }) };
    }
}

pub(super) fn toggle(id: usize) {
    let mut v = view();
    match id {
        WRAP => v.wrap = !v.wrap,
        NUMBERS => v.numbers = !v.numbers,
        _ => v.colours = !v.colours,
    }
    set(v);
    sync_menu();
    for d in DOCS.with_borrow(Clone::clone).iter().filter(|d| !d.big) {
        let e = d.edit as HWND;
        if id == WRAP {
            wrap(e);
            send(e, EM_SCROLLCARET, 0, 0);
        }
        super::look::forget(e);
    }
    layout();
    super::look::soon(edit());
}

#[cfg(test)]
pub(super) fn set_for_test(v: View) {
    VIEW.set(Some(v));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_come_back_from_their_file() {
        for v in [DEFAULT, View { wrap: false, numbers: true, colours: false }] {
            assert_eq!(View::parse(&v.text()), v);
        }
        assert_eq!(View::parse("\u{feff}numbers = 1\r\nwrap=yes\nx\n"), View { numbers: true, ..DEFAULT });
    }
}
