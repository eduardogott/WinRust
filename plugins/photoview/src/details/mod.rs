//! The details panel at the right (I, Alt+Enter, a button): the file, how the photo was taken, its colours. It follows the
//! picture; a click on a value copies it, Ctrl+Shift+C all of them. Whether it is open is remembered.
mod draw;
mod format;
mod read;
use crate::{APP, GEN, WM_DETAILS, copy, render, title};
use std::{cell::RefCell, path::PathBuf, ptr::null, sync::atomic::{AtomicBool, Ordering::Relaxed}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{InvalidateRect, ScreenToClient},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::shortcuts::{MOD_CONTROL, MOD_SHIFT};

pub(crate) use draw::draw;

struct Row { label: String, value: String }

/// lparam of WM_DETAILS, boxed: the picture (as in GEN) and its rows.
pub(crate) struct Found(u32, Vec<Row>, bool);

#[derive(Default)]
struct Panel {
    open: bool,
    rows: Vec<Row>,
    of: u32,           // the picture the rows are of
    places: Vec<RECT>, // of the rows as they were painted
    located: bool,     // the file says where it was taken: there is a button to remove that
    remove: RECT,      // that button, as painted
    close: RECT,       // the cross: a narrow window has no room for the button that closes the panel
    scroll: i32,
    longest: i32, // how far it scrolls
    hot: Option<usize>,
    pressed: Option<usize>,
}
thread_local! { static PANEL: RefCell<Panel> = RefCell::new(Panel::default()) }

static READING: AtomicBool = AtomicBool::new(false);

/// The cross among the rows, for `hot` and `pressed`.
const CLOSE: usize = usize::MAX;
const REMOVE: usize = usize::MAX - 1;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// How much of a client area `cw` wide the panel takes: never more than half.
pub(crate) fn width(cw: i32, dpi: i32) -> i32 {
    if PANEL.with_borrow(|p| p.open) { wide_as(cw, dpi) } else { 0 }
}

fn wide_as(cw: i32, dpi: i32) -> i32 {
    (300 * dpi / 96).min(cw / 2).max(0)
}

fn file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"WinRust\photoview.txt"))
}

/// At the start: as it was left.
pub(crate) fn restore() {
    let open = file().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|s| s.lines().any(|l| l.trim() == "details = 1"));
    PANEL.with_borrow_mut(|p| p.open = open);
}

pub(crate) fn toggle(hwnd: HWND) {
    let open = PANEL.with_borrow_mut(|p| {
        p.open = !p.open;
        (p.hot, p.pressed) = (None, None);
        p.open
    });
    if let Some(f) = file() {
        let _ = f.parent().map(std::fs::create_dir_all);
        // not saved: it opens as before next time, nothing to bother anyone with
        let _ = winrust_common::style::write_atomic_bytes(&f, format!("details = {}\n", u8::from(open)).as_bytes());
    }
    // a fitted picture has another size now
    render::cancel_hq(hwnd);
    APP.with_borrow_mut(|a| a.immediate_hq = true);
    unsafe { InvalidateRect(hwnd, null(), 0) };
    title(hwnd);
    refresh(hwnd);
}

/// Another picture is on the screen: reads its details if the panel shows them. One reader at a time; it is asked again when
/// it comes back with the details of a picture that is gone.
pub(crate) fn refresh(hwnd: HWND) {
    let now = GEN.load(Relaxed);
    if PANEL.with_borrow(|p| !p.open || (p.of == now && !p.rows.is_empty())) {
        return;
    }
    let job = APP.with_borrow(|a| {
        let path = a.files.get(a.idx).filter(|_| !a.loading())?.clone();
        let size = a.img.as_ref().map(|i| if a.turns & 1 == 0 { (i.w, i.h) } else { (i.h, i.w) });
        Some((path, read::Known { size, page: a.page }))
    });
    let Some((path, known)) = job else {
        if APP.with_borrow(|a| a.files.is_empty()) {
            PANEL.with_borrow_mut(|p| p.rows.clear());
        }
        return;
    };
    if READING.swap(true, Relaxed) {
        return;
    }
    let h = hwnd as isize;
    std::thread::spawn(move || {
        let p = Box::into_raw(Box::new(Found(now, read::rows(&path, &known), crate::location::present(&path))));
        if unsafe { PostMessageW(h as HWND, WM_DETAILS, 0, p as isize) } == 0 {
            drop(unsafe { Box::from_raw(p) });
        }
    });
}

/// WM_DETAILS: the rows are read.
pub(crate) fn found(hwnd: HWND, Found(of, rows, located): Found) {
    READING.store(false, Relaxed);
    if of == GEN.load(Relaxed) {
        PANEL.with_borrow_mut(|p| {
            (p.rows, p.of, p.scroll, p.located) = (rows, of, 0, located);
            p.remove = RECT::default();
            (p.hot, p.pressed) = (None, None);
            p.places.clear();
        });
        unsafe { InvalidateRect(hwnd, null(), 0) };
    } else {
        refresh(hwnd);
    }
}

fn scroll(hwnd: HWND, by: i32) {
    PANEL.with_borrow_mut(|p| p.scroll = (p.scroll + by).clamp(0, p.longest));
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

/// Keys that nothing else has taken; false = not for the panel.
pub(crate) fn key(hwnd: HWND, vk: u32, mods: u32) -> bool {
    if !PANEL.with_borrow(|p| p.open) {
        return false;
    }
    let step = APP.with_borrow(|a| 48 * a.dpi / 96);
    match vk as u16 {
        VK_UP if mods == 0 => scroll(hwnd, -step),
        VK_DOWN if mods == 0 => scroll(hwnd, step),
        k if k == b'C' as u16 && mods == MOD_CONTROL | MOD_SHIFT => {
            let all: String = PANEL.with_borrow(|p| p.rows.iter().map(|r| format!("{}: {}\r\n", r.label, r.value)).collect());
            if !all.is_empty() {
                copy::text(hwnd, &all);
            }
        }
        _ => return false,
    }
    true
}

/// Sees every message before the buttons and the viewer do; Some = it was for the panel.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !matches!(msg, WM_MOUSEMOVE | WM_MOUSELEAVE | WM_MOUSEWHEEL | WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_CAPTURECHANGED) || !PANEL.with_borrow(|p| p.open) {
        return None;
    }
    let mut p = POINT { x: (lp & 0xFFFF) as i16 as i32, y: (lp >> 16) as i16 as i32 };
    if msg == WM_MOUSEWHEEL {
        unsafe { ScreenToClient(hwnd, &mut p) };
    }
    let left = APP.with_borrow(|a| crate::stage(hwnd, a).0);
    let inside = p.x >= left && msg != WM_MOUSELEAVE && APP.with_borrow(|a| a.drag.is_none());
    let on = |r: &RECT| inside && p.x >= r.left && p.y >= r.top && p.y < r.bottom;
    let row = PANEL.with_borrow(|d| if on(&d.close) { Some(CLOSE) } else if on(&d.remove) { Some(REMOVE) } else { d.places.iter().position(on) });
    let set = |hot: Option<usize>, pressed: Option<usize>| {
        let old = PANEL.with_borrow_mut(|d| (std::mem::replace(&mut d.hot, hot), std::mem::replace(&mut d.pressed, pressed)));
        if old != (hot, pressed) {
            unsafe { InvalidateRect(hwnd, null(), 0) };
        }
        old.1
    };
    let pressed = PANEL.with_borrow(|d| d.pressed);
    match msg {
        // also for the buttons, which must see the mouse leave them
        WM_MOUSEMOVE | WM_MOUSELEAVE => {
            set(row, pressed);
            None
        }
        WM_MOUSEWHEEL if inside => {
            scroll(hwnd, -((wp >> 16) as i16 as i32) * APP.with_borrow(|a| a.dpi) / 96);
            Some(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if inside => {
            unsafe { SetCapture(hwnd) };
            set(row, row);
            Some(0)
        }
        WM_LBUTTONUP if pressed.is_some() => {
            set(row, None);
            unsafe { ReleaseCapture() };
            if row == pressed && row == Some(CLOSE) {
                toggle(hwnd);
            } else if row == pressed && row == Some(REMOVE) {
                crate::location::ask(hwnd);
            } else if row == pressed {
                if let Some(s) = PANEL.with_borrow(|d| d.rows.get(row?).map(|r| r.value.clone())) {
                    copy::text(hwnd, &s);
                }
            }
            Some(0)
        }
        WM_CAPTURECHANGED => {
            set(row, None);
            None
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_leaves_half_of_a_small_window_to_the_picture() {
        assert_eq!([(1280, 96), (1280, 192), (400, 96), (0, 96)].map(|(w, dpi)| wide_as(w, dpi)), [300, 600, 200, 0]);
    }
}
