//! The numbers of the lines, on a strip beside the text.
use super::lines::digits;
use super::look::{known, line_range, place_of};
use super::state::*;
use super::view::view;
use crate::{draw::{self, fill}, gui::*, richedit::*};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use winrust_common::style::pal;

const CLASS: &str = "wintools-lines";

thread_local! {
    static GUTTER: Cell<isize> = const { Cell::new(0) };
    static WIDE: Cell<i32> = const { Cell::new(0) }; // 0 = not shown
}

/// Makes the strip for the numbers.
pub(super) fn make(main: HWND) {
    let class = w(CLASS);
    unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(gutter_proc), hInstance: GetModuleHandleW(std::ptr::null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
    GUTTER.set(ctl(main, CLASS, "", 0, 0, 92) as isize);
}

fn needed() -> i32 {
    let d = doc();
    if !view().numbers || d.big {
        return 0;
    }
    let lines = known(d.edit as HWND);
    unsafe {
        let dc = GetDC(main_h());
        let w = draw::width(dc, &"0".repeat(digits(lines as u64) as usize), &text_font());
        ReleaseDC(main_h(), dc);
        w + px(22)
    }
}

/// Places the strip; the text begins behind it.
pub(super) fn arrange(y: i32, high: i32) -> i32 {
    let wide = needed();
    WIDE.set(wide);
    place(GUTTER.get() as HWND, 0, y, wide, high);
    wide
}

pub(super) fn redraw() {
    if WIDE.get() > 0 {
        unsafe { InvalidateRect(GUTTER.get() as HWND, std::ptr::null(), 0) };
    }
}

/// After the lines were counted: their numbers may need another digit.
pub(super) fn widen() {
    if needed() != WIDE.get() {
        layout();
    } else {
        redraw();
    }
}

unsafe extern "system" fn gutter_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => draw::paint(h, |dc, r| {
            let (e, p) = (edit(), pal());
            fill(dc, &r, p.bg);
            fill(dc, &RECT { left: r.right - 1, ..r }, p.line);
            let font = text_font();
            let mut sel = CHARRANGE { cpMin: 0, cpMax: 0 };
            send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
            let caret = place_of(e, sel.cpMax).0;
            let mut row = send(e, EM_GETFIRSTVISIBLELINE, 0, 0) as usize;
            loop {
                let at = send(e, EM_LINEINDEX, row, 0);
                if at < 0 {
                    break;
                }
                let mut top = POINT { x: 0, y: 0 };
                send(e, EM_POSFROMCHAR, &mut top as *mut _ as usize, at);
                if top.y >= r.bottom {
                    break;
                }
                // only where a line begins, not where the window broke it
                if let (line, 0) = place_of(e, at as i32) {
                    let colour = if line == caret { p.text } else { p.dim };
                    draw::text(dc, &(line + 1).to_string(), RECT { top: top.y, right: r.right - px(10), ..r }, colour, &font, DT_RIGHT | DT_SINGLELINE | DT_NOCLIP);
                }
                row += 1;
            }
        }),
        WM_ERASEBKGND => return 1,
        WM_LBUTTONDOWN => {
            // a click on a number takes the whole line
            let e = edit();
            let p = POINT { x: 0, y: i32::from((lp >> 16) as i16) };
            let line = place_of(e, send(e, EM_CHARFROMPOS, 0, &p as *const _ as isize) as i32).0;
            let r = line_range(e, line);
            unsafe { SetFocus(e) };
            send(e, EM_EXSETSEL, 0, &if r.cpMax < 0 { CHARRANGE { cpMin: r.cpMin, cpMax: i32::MAX } } else { r } as *const _ as isize);
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
