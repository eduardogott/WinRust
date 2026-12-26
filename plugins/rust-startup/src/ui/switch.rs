//! An on/off switch with its caption, the size of its text: an owner-drawn button, so Space and a click press it.
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::{pal, style};
use winrust_gui::{anim, draw, gui::*, theme};

const TRACK: (i32, i32) = (34, 18);
const GAP: i32 = 8;

pub fn make(parent: HWND, label: &str, id: usize) -> HWND {
    ctl(parent, "BUTTON", label, WS_TABSTOP | BS_OWNERDRAW as u32, 0, id)
}

pub fn width(h: HWND) -> i32 {
    super::layout::measure(h, &text(h), 0).0 + px(TRACK.0 + GAP + 8)
}

/// WM_DRAWITEM of a switch. `accent`: its caption stands out.
pub fn paint(d: &DRAWITEMSTRUCT, on: bool, accent: bool) {
    let p = pal();
    draw::buffered(d.hDC, d.rcItem, |dc, r| unsafe {
        draw::fill(dc, &r, p.bg);
        let middle = (r.top + r.bottom) / 2;
        let track = RECT { left: r.left + px(2), top: middle - px(TRACK.1) / 2, right: r.left + px(2 + TRACK.0), bottom: middle + px(TRACK.1) / 2 };
        let round = if style().square() { 0 } else { px(TRACK.1) };
        let back = if on { p.accent } else { p.bg };
        draw::round(dc, &track, round, back, Some(if on { p.accent } else { p.dim }));
        let (side, inset) = (px(TRACK.1 - 8), px(4));
        let left = if on { track.right - inset - side } else { track.left + inset };
        let knob = RECT { left, top: middle - side / 2, right: left + side, bottom: middle - side / 2 + side };
        draw::round(dc, &knob, if round == 0 { 0 } else { side }, if on { draw::on(p.accent) } else { p.dim }, None);
        let words = RECT { left: track.right + px(GAP), right: r.right, ..r };
        let old = SelectObject(dc, theme::ui_font());
        SetBkMode(dc, TRANSPARENT as i32);
        let ink = if accent { anim::mix(p.accent, p.text, 0.25) } else { p.text };
        winrust_common::dwrite::draw_text(dc, &text(d.hwndItem), words, ink, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        SelectObject(dc, old);
        if d.itemState & ODS_FOCUS != 0 {
            let b = CreateSolidBrush(p.accent);
            FrameRect(dc, &r, b);
            DeleteObject(b);
        }
    });
}
