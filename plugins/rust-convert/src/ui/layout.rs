//! Where everything goes.
use super::*;
use convert_core::opts::Kind;
use windows_sys::Win32::Graphics::Gdi::{DT_NOPREFIX, DT_SINGLELINE, GetDC, ReleaseDC, SelectObject};
use winrust_common::dwrite;

fn width(h: HWND, s: &str) -> i32 {
    unsafe {
        let dc = GetDC(h);
        let old = SelectObject(dc, winrust_gui::theme::ui_font());
        let size = dwrite::measure_text(dc, s, 0, DT_NOPREFIX | DT_SINGLELINE);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        size.0
    }
}

pub fn layout(h: HWND) {
    if item(START).is_null() {
        return; // still being made
    }
    let (cx, cy) = client(h);
    let (gap, bar) = (px(10), px(28));
    let room = cx - 2 * gap;
    let wide = |id| width(h, &text(item(id))) + px(28);
    // the row of buttons above
    let mut x = gap;
    for id in [ADD, FOLDER, REMOVE, JOIN] {
        place(item(id), x, gap, wide(id), bar);
        x += wide(id) + px(6);
    }
    let go = px(150);
    place(item(START), cx - gap - go, gap, go, bar);

    // from below: the status, the command, the folder
    let mut y = cy - gap - bar;
    let (install, choose) = (wide(NEED_INSTALL), wide(NEED_CHOOSE));
    let need = STATE.with_borrow(|s| s.looked && s.tools.is_none());
    place(item(NEED_CHOOSE), cx - gap - choose, y, choose, bar);
    place(item(NEED_INSTALL), cx - gap * 2 - choose - install, y, install, bar);
    let status = if need { room - choose - install - gap * 2 } else { room };
    place(item(STATUS), gap, y - px(4), status, bar + px(8));
    let labels = width(h, say("where")).max(width(h, say("command"))) + gap;
    y -= bar + px(10);
    let copy = wide(COPY).max(px(80));
    place(item(COMMAND_LABEL), gap, y + px(5), labels, px(20));
    place(item(COMMAND), gap + labels, y, room - labels - copy - gap, px(26));
    place(item(COPY), cx - gap - copy, y, copy, px(26));
    y -= bar + px(4);
    let (reset, other) = (wide(WHERE_RESET), wide(WHERE_CHOOSE));
    place(item(WHERE_LABEL), gap, y + px(5), labels, px(20));
    place(item(WHERE), gap + labels, y, room - labels - reset - other - gap * 2, px(26));
    place(item(WHERE_CHOOSE), cx - gap * 2 - reset - other, y, other, px(26));
    place(item(WHERE_RESET), cx - gap - reset, y, reset, px(26));

    // the form has the height of its fullest page, so that nothing jumps
    let (line, lines) = (px(30), most_lines(room));
    y -= px(34);
    place(item(HINT), gap, y, room, px(32));
    let form = y - lines * line - px(4);
    place_form(h, gap, form, room, line);
    y = form - bar - px(8);
    let mut x = gap;
    for i in 0..PAGES.len() {
        place(item(PAGE + i), x, y, wide(PAGE + i), bar);
        x += wide(PAGE + i) + px(4);
    }
    y -= bar + px(8);
    let (label, save, delete) = (width(h, say("preset")) + gap, wide(PRESET_SAVE), wide(PRESET_DELETE));
    let list = px(320).min(room - label - save - delete);
    place(item(PRESET_LABEL), gap, y + px(5), label, px(20));
    place(item(PRESET), gap + label, y + px(1), list, px(420));
    place(item(PRESET_SAVE), gap * 2 + label + list, y, save, px(26));
    place(item(PRESET_DELETE), gap * 2 + label + list + save + px(6), y, delete, px(26));
    let after = gap * 3 + label + list + save + px(6) + delete;
    place(item(FOR), after, y - px(3), cx - after - gap, px(34));
    let top = gap * 2 + bar;
    place(item(LIST), gap, top, room, y - top - gap);
}

fn columns(room: i32) -> i32 {
    if room >= px(1000) { 3 } else { 2 }
}

fn most_lines(room: i32) -> i32 {
    let n = PAGES.iter().map(|(p, _)| convert_core::opts::FIELDS.iter().filter(|f| f.page == *p).count()).max().unwrap_or(0) as i32;
    let c = columns(room);
    (n + c - 1) / c
}

fn place_form(h: HWND, left: i32, top: i32, room: i32, line: i32) {
    let fields = form::fields();
    let (cols, gap) = (columns(room), px(18));
    let wide = (room - gap * (cols - 1)) / cols;
    let lines = most_lines(room);
    // column by column: what belongs together stays together
    let per = (fields.len() as i32 + cols - 1) / cols;
    let per = per.min(lines).max(1);
    for col in 0..cols {
        let these: Vec<_> = fields.iter().skip((col * per) as usize).take(per as usize).collect();
        let label = these.iter().filter(|f| f.1.kind != Kind::Check).map(|f| width(h, say(f.1.key))).max().unwrap_or(0).min(wide * 11 / 20) + px(8);
        for (n, (i, f)) in these.into_iter().enumerate() {
            let (x, y) = (left + col * (wide + gap), top + n as i32 * line);
            match f.kind {
                Kind::Check => place(item(CONTROL + i), x, y, wide, px(24)),
                Kind::Choice(_) => {
                    place(item(LABEL + i), x, y, label, px(24));
                    place(item(CONTROL + i), x + label, y, wide - label, px(420));
                }
                Kind::Text => {
                    place(item(LABEL + i), x, y, label, px(24));
                    place(item(CONTROL + i), x + label, y, wide - label, px(24));
                }
                Kind::File => {
                    let b = px(34);
                    place(item(LABEL + i), x, y, label, px(24));
                    place(item(CONTROL + i), x + label, y, wide - label - b - px(4), px(24));
                    set_text(item(BROWSE + i), "…");
                    place(item(BROWSE + i), x + wide - b, y, b, px(24));
                }
            }
        }
    }
}
