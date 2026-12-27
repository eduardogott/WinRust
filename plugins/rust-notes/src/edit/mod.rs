//! The window inside the window: the page, with its caret and its scroll bar.
pub mod gfx;
pub mod keys;
pub mod mouse;
pub mod paint;
pub mod pictures;
pub mod rows;
pub mod view;

use crate::state::*;
use crate::{menus, texts};
use std::cell::Cell;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::Ime::*;
use winrust_gui::{draw, gui::*};

const CLASS: &str = "rust-notes-page";

thread_local!(static CARET: Cell<(i32, i32, i32)> = const { Cell::new((-1, -1, 0)) });

pub fn make(parent: HWND) -> HWND {
    let class = w(CLASS);
    unsafe {
        let wc = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(std::ptr::null()), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
    ctl(parent, CLASS, "", WS_VSCROLL | WS_TABSTOP, 0, 1)
}

fn paint_all(h: HWND) {
    draw::paint(h, |dc, r| {
        with(|a| {
            let all = windows::Win32::Foundation::RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom };
            let dc = windows::Win32::Graphics::Gdi::HDC(dc);
            if a.open {
                paint::paint(&mut a.view, &a.doc, dc, all, texts::hint());
            } else {
                let (w, em) = (r.right as f32, 15.0 * view::dpi());
                a.view.gfx.frame(dc, all, |g| {
                    let f = gfx::Font { size: em, mono: false, bold: false, dim: true, side: 0 };
                    if let Some(t) = g.words(texts::no_page(), f) { g.text(&t, ((w - t.wide) / 2.0).max(8.0), r.bottom as f32 * 0.4, true) }
                });
            }
        });
    });
}

/// The scroll bar and the caret, after anything that may have moved them.
pub fn settled() {
    let Some((h, all, at, page, caret)) = with(|a| {
        a.view.ready(&a.doc);
        let caret = if a.open { a.view.caret(&a.doc) } else { None };
        let (all, at) = if a.open { a.view.whole() } else { (0.0, 0.0) };
        (a.sheet as HWND, all, at, a.view.high, caret)
    }) else { return };
    let i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, nMin: 0, nMax: (all as i32 - 1).max(0), nPage: page.max(0) as u32, nPos: at as i32, nTrackPos: 0 };
    unsafe {
        SetScrollInfo(h, SB_VERT, &i, 1);
        if GetFocus() == h { caret_to(h, caret) }
    }
}

/// Windows' own caret: magnifiers and typing aids look for it.
unsafe fn caret_to(h: HWND, at: Option<(f32, f32, f32)>) {
    let (x, y, high) = at.map_or((-100, -100, px(16)), |(x, y, h)| (x.round() as i32, (y + h * 0.12) as i32, (h * 0.8) as i32));
    unsafe {
        if CARET.get().2 != high {
            CreateCaret(h, std::ptr::null_mut(), px(2).max(1), high);
            ShowCaret(h);
        }
        SetCaretPos(x, y);
        CARET.set((x, y, high));
        let ime = ImmGetContext(h);
        if !ime.is_null() {
            let form = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x, y }, rcArea: std::mem::zeroed() };
            ImmSetCompositionWindow(ime, &form);
            let mut f: LOGFONTW = std::mem::zeroed();
            f.lfHeight = -(high * 3 / 4);
            ImmSetCompositionFontW(ime, &f);
            ImmReleaseContext(h, ime);
        }
    }
}

use windows_sys::Win32::Graphics::Gdi::{LOGFONTW, ScreenToClient};

pub fn scroll(by: f32) {
    with(|a| if a.open { a.view.scroll(&a.doc, by) });
    fresh();
}

fn scroll_message(h: HWND, code: i32) {
    let mut i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..unsafe { std::mem::zeroed() } };
    if unsafe { GetScrollInfo(h, SB_VERT, &mut i) } == 0 { return }
    let page = i.nPage as f32 * 0.9;
    match code {
        SB_LINEUP => scroll(-px(50) as f32),
        SB_LINEDOWN => scroll(px(50) as f32),
        SB_PAGEUP => scroll(-page),
        SB_PAGEDOWN => scroll(page),
        SB_THUMBTRACK | SB_THUMBPOSITION => {
            with(|a| if a.open { a.view.scroll_to(&a.doc, i.nTrackPos as f32) });
            // the bar itself stays under the mouse
            with(|a| unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(a.sheet as HWND, std::ptr::null(), 0) });
        }
        SB_ENDSCROLL => fresh(),
        _ => {}
    }
}

pub fn zoom(to: impl FnOnce(f32) -> f32) {
    with(|a| {
        a.view.zoom = (to(a.view.zoom) * 20.0).round().clamp(10.0, 80.0) / 20.0;
        a.options.zoom = a.view.zoom;
        a.options.save();
    });
    say(format!("{:.0} %", with(|a| a.view.zoom).unwrap_or(1.0) * 100.0));
    fresh();
}

fn focus(h: HWND, on: bool) {
    if on {
        CARET.set((-1, -1, 0));
        settled();
    } else {
        unsafe { DestroyCaret() };
        with(|a| { a.doc.pause(); a.half = 0 });
    }
    _ = h;
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = draw::point(lp);
    match msg {
        WM_SIZE => {
            with(|a| (a.view.wide, a.view.high) = (at.0.max(1), at.1.max(1)));
            fresh();
        }
        WM_PAINT => paint_all(h),
        WM_ERASEBKGND => return 1,
        WM_SETFOCUS => focus(h, true),
        WM_KILLFOCUS => focus(h, false),
        WM_GETDLGCODE => return (DLGC_WANTALLKEYS | DLGC_WANTCHARS | DLGC_WANTARROWS | DLGC_WANTTAB) as LRESULT,
        WM_VSCROLL => scroll_message(h, (wp & 0xffff) as i32),
        WM_MOUSEWHEEL => {
            let turn = (wp >> 16) as u16 as i16 as f32 / 120.0;
            if wp as u32 & 8 != 0 { zoom(|z| z + 0.1 * turn.signum()) } else { scroll(-turn * px(110) as f32) }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => if !keys::down(wp as u16) { return unsafe { DefWindowProcW(h, msg, wp, lp) } },
        WM_CHAR => keys::letter(wp as u16),
        WM_LBUTTONDOWN => mouse::down(h, at, false),
        WM_LBUTTONDBLCLK => mouse::down(h, at, true),
        WM_MOUSEMOVE => mouse::moved(h, at),
        WM_LBUTTONUP | WM_CAPTURECHANGED => mouse::up(h),
        WM_TIMER => mouse::tick(h),
        WM_SETCURSOR if lp & 0xffff == HTCLIENT as isize => return mouse::cursor(h),
        WM_CONTEXTMENU => {
            let mut p = POINT { x: at.0, y: at.1 };
            if lp != -1 {
                unsafe { ScreenToClient(h, &mut p) };
                mouse::right(h, (p.x, p.y));
            }
            menus::page(lp == -1);
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
