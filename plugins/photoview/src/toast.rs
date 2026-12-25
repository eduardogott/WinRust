//! A short message over the picture ("Copied"), gone after a moment.
use crate::{APP, buttons::{panel, text}, wide};
use std::{cell::RefCell, ptr::null};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};
use winrust_common::style::pal;

pub(crate) const TIMER: usize = 4;
const SHOWN_MS: u32 = 1500;
thread_local! { static TEXT: RefCell<String> = const { RefCell::new(String::new()) } }

pub(crate) fn show(hwnd: HWND, s: &str) {
    TEXT.set(s.into());
    unsafe {
        SetTimer(hwnd, TIMER, SHOWN_MS, None);
        InvalidateRect(hwnd, null(), 0);
    }
}

pub(crate) fn hide(hwnd: HWND) {
    TEXT.set(String::new());
    unsafe {
        KillTimer(hwnd, TIMER);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// At the top centre: the buttons and their hints are at the bottom.
pub(crate) fn draw(dc: HDC, cw: i32) {
    let s = TEXT.with_borrow(String::clone);
    if s.is_empty() {
        return;
    }
    let (dpi, font) = APP.with_borrow(|a| (a.dpi, a.font as HFONT));
    let px = |v: i32| v * dpi / 96;
    let mut m = RECT::default();
    unsafe {
        let old = SelectObject(dc, font as _);
        DrawTextW(dc, wide(&s).as_ptr(), -1, &mut m, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
    }
    let w = (m.right + px(32)).min(cw);
    let left = (cw - w) / 2;
    let r = RECT { left, top: px(16), right: left + w, bottom: px(16) + m.bottom + px(14) };
    if w > 0 {
        panel(dc, r, px(10), |dc| text(dc, &s, r, pal().text, font));
    }
}
