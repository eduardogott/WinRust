//! Where every control goes. Sizes follow the texts, so a long language and a large scale fit too.
use super::{BLOCKED, BLOCKS, CHANGE, CLEAR, CONNS, FILTER, INTERNET, LISTS, NOTIFY, SPEED, PAGE_BLOCKS, PAGE_CONNS, PAGE_USAGE, PROGRAMS, STATUS, USAGE, WARNING, ctl_h, lists, menu, page_name, usage};
use windows_sys::Win32::Graphics::Gdi::{DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, GetDC, ReleaseDC, SelectObject};
use winrust_common::dwrite;
use winrust_gui::gui::*;

/// Size of `s` in the interface font; wrapped when `width` is not 0.
pub fn measure(h: HWND, s: &str, width: i32) -> (i32, i32) {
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
fn widths(h: HWND) -> [i32; 6] {
    let wide = |s: &str| measure(h, s, 0).0 + px(26);
    [wide(&text(ctl_h(PAGE_CONNS))), wide(&page_name(88)), wide(&text(ctl_h(PAGE_USAGE))), wide(&text(ctl_h(INTERNET))), wide(menu::block()).max(wide(menu::unblock())).max(wide(usage::clear_label())), wide(&text(ctl_h(SPEED)))]
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let (gap, bar) = (px(6), px(28));
    let [conns, blocks, used, internet, change, speed] = widths(h);
    let (page, counted) = (BLOCKED.get(), usage::OPEN.get());
    place(ctl_h(PAGE_CONNS), gap, gap, conns, bar);
    place(ctl_h(PAGE_BLOCKS), gap * 2 + conns, gap, blocks, bar);
    place(ctl_h(PAGE_USAGE), gap * 3 + conns + blocks, gap, used, bar);
    place(ctl_h(SPEED), gap * 4 + conns + blocks + used, gap, speed, bar);
    let left = gap * 6 + conns + blocks + used + speed;
    let right = cx - gap - change;
    let end = if page || counted { right } else { right - gap - internet };
    place(ctl_h(FILTER), left, gap + px(2), end - gap - left, bar - px(4));
    place(ctl_h(INTERNET), end, gap, internet, bar);
    place(ctl_h(CHANGE), right, gap, change, bar);
    place(ctl_h(CLEAR), right, gap, change, bar);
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
    place(ctl_h(USAGE), 0, top, cx, room);
    let note = measure(h, usage::notify_label(), 0).0 + px(28);
    let note = note.min(cx * 2 / 3);
    place(ctl_h(STATUS), gap * 2, cy - low + px(4), cx - gap * 5 - note, low - px(4));
    place(ctl_h(NOTIFY), cx - gap - note, cy - low + px(2), note, low - px(2));
    let conn_page = !page && !counted;
    for (id, on) in [(PROGRAMS, conn_page), (CONNS, conn_page), (INTERNET, conn_page), (CHANGE, !counted), (BLOCKS, page), (USAGE, counted), (CLEAR, counted), (WARNING, !warning.is_empty())] {
        unsafe { ShowWindow(ctl_h(id), if on { SW_SHOWNA } else { SW_HIDE }) };
    }
    for id in LISTS {
        lists::stretch(id);
    }
}

/// The narrowest window in which the filter still has room to type.
pub fn least(h: HWND) -> POINT {
    POINT { x: widths(h).iter().sum::<i32>() + px(220), y: px(360) }
}
