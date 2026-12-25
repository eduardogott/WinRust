//! "Copied: #3366CC" beside the place it was picked, for when no window is open. A click on it opens the window.
use crate::{app, colour::Rgb, pick::{frame, lens::scale, paint::font}};
use std::{cell::RefCell, ptr::{null, null_mut}};
use winrust_common::style::pal;
use winrust_gui::{draw, gui::*};
use windows_sys::Win32::{
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
};

const TIMER: usize = 1;

struct Toast {
    text: String,
    colour: Option<Rgb>,
    dpi: u32,
}

thread_local! {
    static TOAST: RefCell<Option<(isize, Toast)>> = const { RefCell::new(None) };
}

/// Shows `text` near the screen point `at`; an error (no colour) stays longer. false: no window came of it.
pub fn show(text: &str, colour: Option<Rgb>, at: (i32, i32)) -> bool {
    close();
    let old = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let h = unsafe { create(text, colour, at) };
    unsafe { SetThreadDpiAwarenessContext(old) };
    !h.is_null()
}

pub fn open() -> bool {
    TOAST.with_borrow(|t| t.is_some())
}

pub fn close() {
    if let Some((h, _)) = TOAST.take() {
        unsafe { DestroyWindow(h as HWND) };
    }
}

unsafe fn create(text: &str, colour: Option<Rgb>, at: (i32, i32)) -> HWND {
    unsafe {
        let m = MonitorFromPoint(POINT { x: at.0, y: at.1 }, MONITOR_DEFAULTTONEAREST);
        let dpi = frame::dpi(m);
        let px = |v| scale(v, dpi);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(m, &mut info);
        let area = info.rcWork;
        let dc = GetDC(null_mut());
        let room = (area.right - area.left - px(16)).max(px(80));
        let side = if colour.is_some() { px(24) + px(10) } else { 0 };
        let width = (draw::width(dc, text, &font(14, 400, dpi)) + side + px(28) + px(2)).min(room);
        ReleaseDC(null_mut(), dc);
        let height = px(44);
        let x = (at.0 - width / 2).min(area.right - width - px(8)).max(area.left + px(8));
        let below = at.1 + px(20);
        let y = if below + height > area.bottom { at.1 - px(20) - height } else { below }.max(area.top);
        let class = w("winrust-color-toast");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(null_mut(), IDC_HAND), ..std::mem::zeroed() };
        RegisterClassW(&wc);
        // it never takes the focus: the user goes on typing where they were
        let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), w(text).as_ptr(), WS_POPUP, x, y, width, height, null_mut(), null_mut(), wc.hInstance, null());
        if h.is_null() {
            return h;
        }
        let round = 2u32; // DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND; Windows 10 has square ones
        DwmSetWindowAttribute(h, 33, (&round as *const u32).cast(), 4);
        TOAST.set(Some((h as isize, Toast { text: text.into(), colour, dpi })));
        SetTimer(h, TIMER, if colour.is_some() { 1600 } else { 5000 }, None);
        ShowWindow(h, SW_SHOWNOACTIVATE);
        h
    }
}

fn paint(dc: HDC, r: RECT, t: &Toast) {
    let (p, px) = (pal(), |v| scale(v, t.dpi));
    draw::fill(dc, &r, p.line);
    let one = px(1).max(1);
    draw::fill(dc, &RECT { left: one, top: one, right: r.right - one, bottom: r.bottom - one }, p.bg);
    let mut left = px(14);
    if let Some(c) = t.colour {
        let side = px(24);
        let top = (r.bottom - side) / 2;
        draw::round(dc, &RECT { left, top, right: left + side, bottom: top + side }, px(6), c.colorref(), Some(p.line));
        left += side + px(10);
    }
    draw::text(dc, &t.text, RECT { left, right: r.right - px(8), ..r }, p.text, &font(14, 400, t.dpi), DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            draw::paint(h, |dc, r| TOAST.with_borrow(|t| if let Some((_, t)) = t { paint(dc, r, t) }));
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_TIMER if wp == TIMER => {
            close();
            app::leave_if_done();
            0
        }
        WM_LBUTTONUP => {
            close();
            app::show();
            0
        }
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}
