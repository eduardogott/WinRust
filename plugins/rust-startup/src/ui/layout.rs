//! Where everything goes. Sizes follow the texts, so a long language and a large scale fit too.
use super::{COMMAND, FILTER, GROUP, HIDE, LIST, TELL, actions::BUTTONS, ctl_h, details, list, state::Group, switch, tell_hint};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::{DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, GetDC, InvalidateRect, ReleaseDC, SelectObject};
use winrust_common::dwrite;
use winrust_gui::gui::*;

/// The places the window paints itself.
#[derive(Clone, Copy)]
pub struct Painted {
    pub hint: RECT,
    pub details: RECT,
    pub status: RECT,
}

const NOWHERE: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };
thread_local!(static PAINTED: Cell<Painted> = const { Cell::new(Painted { hint: NOWHERE, details: NOWHERE, status: NOWHERE }) });

pub fn painted() -> Painted {
    PAINTED.get()
}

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

/// Places things of these widths one after another and starts a new line where `room` ends: (x, line) of each.
pub fn flow(widths: &[i32], room: i32, gap: i32) -> Vec<(i32, i32)> {
    let (mut x, mut line) = (0, 0);
    widths.iter().map(|w| {
        if x > 0 && x + w > room {
            (x, line) = (0, line + 1);
        }
        let at = (x, line);
        x += w + gap;
        at
    }).collect()
}

fn group_width(h: HWND) -> i32 {
    Group::ALL.into_iter().map(|g| measure(h, g.label(), 0).0).max().unwrap_or(0) + px(40)
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let (gap, bar) = (px(8), px(28));
    let room = (cx - gap * 2).max(px(100));
    let (group, hide, tell) = (group_width(h), switch::width(ctl_h(HIDE)), switch::width(ctl_h(TELL)));
    // first line: search, where from, the Microsoft switch (on the second line when it would squeeze the search)
    let squeezed = room - group - hide - gap * 2 < px(200);
    let filter = room - group - gap - if squeezed { 0 } else { hide + gap };
    place(ctl_h(FILTER), gap, gap + px(1), filter, bar - px(2));
    // a combo box is as high as its closed part whatever is asked for; the rest is the open list
    place(ctl_h(GROUP), gap * 2 + filter, gap + px(2), group, px(400));
    let mut top = gap * 2 + bar;
    if squeezed {
        place(ctl_h(HIDE), gap, top, hide, px(24));
        top += px(24) + gap / 2;
    } else {
        place(ctl_h(HIDE), cx - gap - hide, gap, hide, bar);
    }
    place(ctl_h(TELL), gap, top, tell, px(24));
    let hint_left = gap * 3 + tell;
    let hint_room = cx - gap - hint_left;
    let hint = if hint_room >= px(220) {
        let high = measure(h, tell_hint(), hint_room).1.max(px(24));
        RECT { left: hint_left, top, right: cx - gap, bottom: top + high }
    } else {
        let below = top + px(26);
        RECT { left: gap * 2, top: below, right: cx - gap, bottom: below + measure(h, tell_hint(), room - gap).1 }
    };
    top = hint.bottom.max(top + px(24)) + gap;

    let line = measure(h, "Ag", 0).1;
    let status = RECT { left: gap * 2, top: cy - line - px(8), right: cx - gap * 2, bottom: cy - px(4) };
    let shown: Vec<(HWND, i32)> = BUTTONS.iter().map(|&id| ctl_h(id)).filter(|&b| super::wanted(b)).map(|b| (b, measure(h, &text(b), 0).0 + px(28))).collect();
    let at = flow(&shown.iter().map(|b| b.1).collect::<Vec<_>>(), room - gap * 2, gap);
    let lines = at.last().map_or(1, |a| a.1 + 1);
    let texts = details::height(h, room - gap * 2);
    let high = texts + gap + bar + gap + lines * (bar + gap);
    let details = RECT { left: gap, top: status.top - px(4) - high, right: cx - gap, bottom: status.top - px(4) };
    place(ctl_h(LIST), 0, top, cx, details.top - gap - top);
    list::stretch();
    let mut y = details.top + texts + gap;
    place(ctl_h(COMMAND), details.left + gap, y, room - gap * 2, px(24));
    y += bar + gap;
    for ((button, wide), (x, line)) in shown.iter().zip(at) {
        place(*button, details.left + gap + x, y + line * (bar + gap), *wide, bar);
    }
    PAINTED.set(Painted { hint, details, status });
    unsafe { InvalidateRect(h, std::ptr::null(), 1) };
}

/// The smallest useful window.
pub fn least(h: HWND) -> POINT {
    POINT { x: (group_width(h) + px(260)).max(px(560)), y: px(480) }
}

#[cfg(test)]
mod tests {
    use super::flow;

    #[test]
    fn buttons_wrap_where_the_room_ends() {
        assert_eq!(flow(&[50, 60, 40], 200, 10), [(0, 0), (60, 0), (130, 0)]);
        assert_eq!(flow(&[50, 60, 40], 120, 10), [(0, 0), (60, 0), (0, 1)]);
        assert_eq!(flow(&[500, 20], 100, 10), [(0, 0), (0, 1)], "one too wide still gets a line");
        assert_eq!(flow(&[], 100, 10), []);
    }
}
