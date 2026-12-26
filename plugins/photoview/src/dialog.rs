//! A small modal window with native controls in the style of the others, for what the picture cannot be asked with the mouse.
use std::{cell::Cell, ptr::null_mut};
use windows_sys::Win32::{
    Graphics::Gdi::{DT_CALCRECT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DrawTextW, GetDC, GetTextExtentPoint32W, ReleaseDC, SelectObject},
    UI::Shell::{DefSubclassProc, SetWindowSubclass},
};
use winrust_common::style::{pal, style};
use winrust_gui::{draw, gui::*, theme};

/// Called for every notice of a control: window, control, code. Some(n) closes the window with that answer.
type On<'a> = &'a dyn Fn(HWND, usize, u32) -> Option<usize>;

thread_local! {
    static ON: Cell<Option<On<'static>>> = const { Cell::new(None) };
    static ANSWER: Cell<Option<usize>> = const { Cell::new(None) };
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (id, code) = match msg {
        WM_COMMAND => (wp & 0xFFFF, (wp >> 16) as u32),
        WM_HSCROLL if lp != 0 => (unsafe { GetDlgCtrlID(lp as HWND) } as usize, WM_HSCROLL), // a slider
        WM_CLOSE => (IDCANCEL as usize, 0),
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    };
    if id == IDCANCEL as usize {
        ANSWER.set(Some(id));
    } else if let Some(n) = ON.get().and_then(|on| on(h, id, code)) {
        ANSWER.set(Some(n));
    }
    0
}

/// The theme paints every button as one to press; a check box needs its mark.
unsafe extern "system" fn marks(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        if msg == WM_NOTIFY && (*(lp as *const NMHDR)).code == NM_CUSTOMDRAW {
            let c = &*(lp as *const NMCUSTOMDRAW);
            if c.dwDrawStage == CDDS_PREPAINT && GetWindowLongW(c.hdr.hwndFrom, GWL_STYLE) & 0xF == BS_AUTOCHECKBOX {
                check_box(c);
                return CDRF_SKIPDEFAULT as LRESULT;
            }
        }
        DefSubclassProc(h, msg, wp, lp)
    }
}

fn check_box(c: &NMCUSTOMDRAW) {
    let (p, on) = (pal(), send(c.hdr.hwndFrom, BM_GETCHECK, 0, 0) == 1);
    let side = px(16);
    let top = (c.rc.top + c.rc.bottom - side) / 2;
    let mark = RECT { left: c.rc.left + 1, top, right: c.rc.left + 1 + side, bottom: top + side };
    let radius = if style().square() { 0 } else { px(5) };
    let border = if on || c.uItemState & (CDIS_FOCUS | CDIS_HOT) != 0 { p.accent } else { p.dim };
    draw::fill(c.hdc, &c.rc, p.bg);
    draw::round(c.hdc, &mark, radius, if on { p.accent } else { p.bg }, Some(border));
    if on {
        draw::glyph(c.hdc, "\u{E73E}", mark, draw::on(p.accent), 8);
    }
    let words = RECT { left: mark.right + px(8), ..c.rc };
    let font = draw::Font::new(theme::ui_face(), 9, 400);
    draw::text(c.hdc, &text(c.hdr.hwndFrom), words, p.text, &font, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    if c.uItemState & CDIS_FOCUS != 0 {
        let wide = draw::width(c.hdc, &text(c.hdr.hwndFrom), &font);
        draw::fill(c.hdc, &RECT { top: c.rc.bottom - 1, right: words.left + wide, ..words }, p.accent);
    }
}

/// Shows it over `owner` until it is answered: IDCANCEL, or what `on` said. `build` makes the controls for the inner width it
/// gets and returns the inner height and the control to begin with. Both work in pixels.
pub(crate) fn run(owner: HWND, title: &str, width: i32, build: impl FnOnce(HWND, i32) -> (i32, HWND), on: On) -> usize {
    let h = window("WinRustPhotoDialog", title, width, 200, proc, WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME);
    // SAFETY: only used while this function runs; the window that calls it is gone at the end
    ON.set(Some(unsafe { std::mem::transmute::<On, On<'static>>(on) }));
    ANSWER.set(None);
    let (high, focus) = build(h, client(h).0);
    unsafe {
        SetWindowLongPtrW(h, GWLP_HWNDPARENT, owner as isize); // on top of it, with no button in the taskbar
        theme::attach(h);
        SetWindowSubclass(h, Some(marks), 2, 0); // before the theme, which is called next
        let (mut o, mut r): (RECT, RECT) = (std::mem::zeroed(), std::mem::zeroed());
        GetWindowRect(owner, &mut o);
        GetWindowRect(h, &mut r);
        let (w, full) = (r.right - r.left, r.bottom - r.top - client(h).1 + high);
        SetWindowPos(h, null_mut(), (o.left + o.right - w) / 2, (o.top + (o.bottom - o.top - full) / 3).max(0), w, full, SWP_NOZORDER);
        EnableWindow(owner, 0);
        ShowWindow(h, SW_SHOW);
        SetFocus(focus);
        let mut m: MSG = std::mem::zeroed();
        while ANSWER.get().is_none() {
            if !winrust_common::msg::next(&mut m) {
                PostQuitMessage(0); // for the loop of the window behind
                break;
            }
            if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        ON.set(None);
        EnableWindow(owner, 1);
        DestroyWindow(h);
        SetForegroundWindow(owner);
    }
    ANSWER.take().unwrap_or(IDCANCEL as usize)
}

/// A text of any length at `(x, y)`; returns how high it is.
pub(crate) fn note(h: HWND, id: usize, s: &str, x: i32, y: i32, width: i32) -> i32 {
    let c = ctl(h, "STATIC", s, 0x80, 0, id); // SS_NOPREFIX
    let mut r = RECT { left: 0, top: 0, right: width, bottom: 0 };
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, theme::ui_font() as _);
        DrawTextW(dc, w(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
    }
    place(c, x, y, width, r.bottom);
    r.bottom
}

/// How wide a text of a button or label is.
pub(crate) fn text_width(h: HWND, s: &str) -> i32 {
    let (s, mut z) = (w(s), SIZE { cx: 0, cy: 0 });
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, theme::ui_font() as _);
        GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32 - 1, &mut z);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
    }
    z.cx
}

/// Buttons at the right end of a row, as wide as their texts; under each other when they do not fit. The first is the default.
/// Returns where the row ends.
pub(crate) fn buttons(h: HWND, all: &[(usize, &str)], y: i32, width: i32) -> i32 {
    let made: Vec<(HWND, i32)> = all.iter().enumerate().map(|(i, (id, s))| {
        let style = WS_TABSTOP | if i == 0 { BS_DEFPUSHBUTTON as u32 } else { 0 };
        let c = ctl(h, "BUTTON", s, style, 0, *id);
        if i == 0 { set_kind(c, KIND_ACCENT); }
        (c, (text_width(h, s) + px(28)).max(px(90)))
    }).collect();
    let (gap, high, side) = (px(8), px(30), px(16));
    let whole = made.iter().map(|b| b.1).sum::<i32>() + gap * (made.len() as i32 - 1);
    if whole <= width - 2 * side {
        let mut x = width - side - whole;
        for (c, w) in made {
            place(c, x, y, w, high);
            x += w + gap;
        }
        return y + high;
    }
    let mut y = y;
    for (c, _) in &made {
        place(*c, side, y, width - 2 * side, high);
        y += high + gap;
    }
    y - gap
}
