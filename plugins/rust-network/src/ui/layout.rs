//! Where every control goes. Sizes follow the texts, so a long language and a large scale fit too.
use super::{BLOCKED, BLOCKS, CHANGE, CONNS, FILTER, INTERNET, PAGE_BLOCKS, PAGE_CONNS, PROGRAMS, STATUS, WARNING, ctl_h, lists, menu, page_name};
use windows_sys::Win32::Graphics::Gdi::{DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, GetDC, ReleaseDC, SelectObject};
use winrust_common::dwrite;
use winrust_gui::gui::*;

/// Size of `s` in the interface font; wrapped when `width` is not 0.
fn measure(h: HWND, s: &str, width: i32) -> (i32, i32) {
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, winrust_gui::theme::ui_font());
        let size = dwrite::measure_text(dc, s, width, DT_NOPREFIX | if width == 0 { DT_SINGLELINE } else { DT_WORDBREAK });
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        size
    }
}

/// Widths of the buttons: the longest text each can get, so nothing moves when it changes.
fn widths(h: HWND) -> [i32; 4] {
    let wide = |s: &str| measure(h, s, 0).0 + px(26);
    [wide(&text(ctl_h(PAGE_CONNS))), wide(&page_name(88)), wide(&text(ctl_h(INTERNET))), wide(menu::block()).max(wide(menu::unblock()))]
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let (gap, bar) = (px(6), px(28));
    let [conns, blocks, internet, change] = widths(h);
    let page = BLOCKED.get();
    place(ctl_h(PAGE_CONNS), gap, gap, conns, bar);
    place(ctl_h(PAGE_BLOCKS), gap * 2 + conns, gap, blocks, bar);
    let left = gap * 4 + conns + blocks;
    let right = cx - gap - change;
    let end = if page { right } else { right - gap - internet };
    place(ctl_h(FILTER), left, gap + px(2), end - gap - left, bar - px(4));
    place(ctl_h(INTERNET), end, gap, internet, bar);
    place(ctl_h(CHANGE), right, gap, change, bar);
    let mut top = gap * 2 + bar;
    let warning = text(ctl_h(WARNING));
    if !warning.is_empty() {
        let high = measure(h, &warning, (cx - gap * 4).max(px(100))).1 + px(2);
        place(ctl_h(WARNING), gap * 2, top, cx - gap * 4, high);
        top += high + gap;
    }
    let low = px(24);
    let room = (cy - top - low).max(0);
    let upper = (room - gap) * 55 / 100;
    place(ctl_h(PROGRAMS), 0, top, cx, upper);
    place(ctl_h(CONNS), 0, top + upper + gap, cx, room - gap - upper);
    place(ctl_h(BLOCKS), 0, top, cx, room);
    place(ctl_h(STATUS), gap * 2, cy - low + px(4), cx - gap * 4, low - px(4));
    for (id, on) in [(PROGRAMS, !page), (CONNS, !page), (INTERNET, !page), (BLOCKS, page), (WARNING, !warning.is_empty())] {
        unsafe { ShowWindow(ctl_h(id), if on { SW_SHOWNA } else { SW_HIDE }) };
    }
    for id in [PROGRAMS, CONNS, BLOCKS] {
        lists::stretch(id);
    }
}

/// The narrowest window in which the filter still has room to type.
pub fn least(h: HWND) -> POINT {
    POINT { x: widths(h).iter().sum::<i32>() + px(220), y: px(360) }
}
