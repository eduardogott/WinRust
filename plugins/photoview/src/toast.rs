//! A short message over the picture ("Copied"), gone after a moment.
use crate::{APP, buttons::panel, wide};
use std::{cell::RefCell, ptr::null};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{KillTimer, SetTimer},
};
use winrust_common::style::pal;

pub(crate) const TIMER: usize = 4;
const SHOWN_MS: u32 = 1500;
const LETTER_MS: u32 = 40; // more for a sentence
/// A sentence breaks into lines.
const HOW: u32 = DT_WORDBREAK | DT_CENTER | DT_NOPREFIX;
thread_local! { static TEXT: RefCell<String> = const { RefCell::new(String::new()) } }

pub(crate) fn show(hwnd: HWND, s: &str) {
    stay(hwnd, s);
    unsafe { SetTimer(hwnd, TIMER, SHOWN_MS + LETTER_MS * s.chars().count().saturating_sub(20) as u32, None) };
}

/// Until `hide`, or the next one.
pub(crate) fn stay(hwnd: HWND, s: &str) {
    TEXT.set(s.into());
    unsafe {
        KillTimer(hwnd, TIMER);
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
    let mut m = RECT { right: cw - px(64), ..RECT::default() };
    unsafe {
        let old = SelectObject(dc, font as _);
        DrawTextW(dc, wide(&s).as_ptr(), -1, &mut m, DT_CALCRECT | HOW);
        SelectObject(dc, old);
    }
    let w = m.right + px(32);
    let left = (cw - w) / 2;
    let r = RECT { left, top: px(16), right: left + w, bottom: px(16) + m.bottom + px(14) };
    if cw <= px(64) {
        return;
    }
    panel(dc, r, px(10), |dc| unsafe {
        let old = SelectObject(dc, font as _);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, pal().text);
        let mut inner = RECT { left: r.left + px(16), top: r.top + px(7), right: r.right - px(16), bottom: r.bottom - px(7) };
        DrawTextW(dc, wide(&s).as_ptr(), -1, &mut inner, HOW);
        SelectObject(dc, old);
    });
}
