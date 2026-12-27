//! The bar with what is needed most, the row for finding and the status line: painted by hand.
use crate::names::{self, *};
use crate::state::*;
use crate::{commands, finder, texts};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::pal;
use winrust_gui::{anim::mix, draw::{self, Font}, gui::*, theme};

/// Heights: the row of the menus, a row of buttons, the status line.
pub const ROW: i32 = 34;
const LINE: i32 = 40;
pub const STATUS: i32 = 28;

/// A command and its sign; one that is no letter of the icon font is drawn as text.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part { Icon(usize, &'static str), Sign(usize, &'static str), Gap }
use Part::*;

const PARTS: [Part; 28] = [
    Icon(NEW, "\u{E710}"), Icon(OPEN, "\u{E8E5}"), Icon(SAVE, "\u{E74E}"), Gap,
    Icon(UNDO, "\u{E7A7}"), Icon(REDO, "\u{E7A6}"), Gap,
    Sign(H1, "H1"), Sign(H2, "H2"), Sign(H3, "H3"), Icon(BULLETS, "\u{E8FD}"), Sign(NUMBERS, "1."), Icon(TASKS, "\u{E73A}"), Icon(QUOTE, "\u{E9B2}"), Icon(CODE_BLOCK, "\u{E943}"), Icon(TABLE, "\u{E80A}"), Gap,
    Icon(BOLD, "\u{E8DD}"), Icon(ITALIC, "\u{E8DB}"), Icon(STRIKE, "\u{EDE0}"), Icon(BRIGHT, "\u{E7E6}"), Icon(LINK, "\u{E71B}"), Icon(PICTURE, "\u{E8B9}"), Gap,
    Icon(FIND, "\u{E721}"), Icon(CONTENTS, "\u{E700}"), Sign(SOURCE, "M↓"), Gap,
];

/// In the row for finding: the sign and how wide it is.
const FINDING: [(usize, &str, i32); 7] = [(BEFORE, "\u{E70E}", 30), (NEXT, "\u{E70D}", 30), (CASE, "Aa", 34), (WORD, "ab|", 34), (REPLACE_ONE, "", 92), (REPLACE_ALL, "", 112), (CLOSE_FIND, "\u{E711}", 30)];
/// Buttons of that row have numbers from here on in `hot`.
const FIRST: usize = 100;

fn width(p: Part) -> i32 {
    if p == Gap { 12 } else { 32 }
}

/// The lines of the bar in a window this wide, in 96 dpi pixels: corner and line of every part.
fn flow(wide: i32) -> (Vec<(i32, i32)>, i32) {
    let (mut x, mut line, mut out) = (8, 0, Vec::new());
    for (i, p) in PARTS.iter().enumerate() {
        // a group stays together
        let group: i32 = PARTS[i..].iter().take_while(|p| **p != Gap).map(|p| width(*p) + 2).sum();
        if (i == 0 || PARTS[i - 1] == Gap) && x > 8 && x + group > wide { (x, line) = (8, line + 1) }
        out.push((x, line));
        x += width(*p) + 2;
    }
    (out, line + 1)
}

fn small(v: i32) -> i32 {
    v * 96 / px(96).max(1)
}

fn find_lines(wide: i32) -> i32 {
    if with(|a| a.finding) != Some(true) { 0 } else if wide < 800 { 2 } else { 1 }
}

/// The lower edge of the bar.
pub fn height(cx: i32) -> i32 {
    px(ROW) + (flow(small(cx)).1 + find_lines(small(cx))) * px(LINE)
}

/// Where the two boxes for finding stand; `top` is the lower edge of the bar.
pub fn find_boxes(cx: i32, top: i32) -> (RECT, RECT) {
    let two = small(cx) < 800;
    let y = top - px(LINE) + px(7);
    let wide = if two { (cx - px(300)).clamp(px(90), px(260)) } else { px(210) };
    let r = |x: i32, y: i32| RECT { left: x, top: y, right: x + wide, bottom: y + px(25) };
    if two { (r(px(8), y - px(LINE)), r(px(8), y)) } else { (r(px(8), y), r(px(8 + 210 + 8 + 4 * 34 + 8 + 80), y)) }
}

fn find_places(cx: i32) -> Vec<(usize, RECT)> {
    if find_lines(1000) == 0 { return Vec::new() }
    let (a, b) = find_boxes(cx, height(cx));
    let mut out = Vec::new();
    let mut x = a.right + px(6);
    for (i, f) in FINDING.iter().enumerate() {
        if i == 4 { x = b.right + px(6) }
        let top = if i < 4 { a.top } else { b.top } - px(3);
        out.push((FIRST + i, RECT { left: x, top, right: x + px(f.2), bottom: top + px(30) }));
        x += px(f.2 + 4);
    }
    out
}

fn places(cx: i32) -> Vec<(usize, RECT)> {
    flow(small(cx)).0.into_iter().enumerate().filter(|(i, _)| PARTS[*i] != Gap).map(|(i, (x, l))| {
        let top = px(ROW) + l * px(LINE) + px(4);
        (i, RECT { left: px(x), top, right: px(x + width(PARTS[i])), bottom: top + px(32) })
    }).chain(find_places(cx)).collect()
}

fn command_of(i: usize) -> usize {
    if i >= FIRST { return FINDING[i - FIRST].0 }
    match PARTS[i] { Icon(c, _) | Sign(c, _) => c, Gap => 0 }
}

fn hit(cx: i32, p: (i32, i32)) -> Option<usize> {
    places(cx).into_iter().find(|(_, r)| draw::inside(r, p)).map(|(i, _)| i)
}

pub fn hover(h: HWND, p: Option<(i32, i32)>) {
    let new = p.and_then(|p| hit(client(h).0, p));
    if with(|a| std::mem::replace(&mut a.hot, new) != new) == Some(true) {
        unsafe { InvalidateRect(h, std::ptr::null(), 0) };
    }
}

/// true: a button was there.
pub fn click(h: HWND, p: (i32, i32)) -> bool {
    let Some(i) = hit(client(h).0, p) else { return false };
    let c = command_of(i);
    if i < FIRST && c != FIND { unsafe { SetFocus(sheet_h()) }; }
    if with(|a| commands::usable(a, c)) == Some(true) { commands::command(c) }
    true
}

fn tip(i: usize) -> String {
    let (n, k) = names::name(command_of(i));
    if k.is_empty() { n.into() } else { format!("{n}  ({k})") }
}

pub fn paint(h: HWND) {
    let (all, top, split) = { let cx = client(h).0; (places(cx), height(cx), crate::wnd::splitter(h)) };
    draw::paint(h, |dc, r| {
        with(|a| {
            let p = pal();
            let bg = theme::strip();
            draw::fill(dc, &r, bg);
            let f = Font::new(theme::ui_face(), 9, 400);
            let strong = Font::new(theme::ui_face(), 9, 600);
            let centre = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
            for (i, c) in all {
                let id = command_of(i);
                let (on, usable) = (commands::pressed(a, id), commands::usable(a, id));
                if on || a.hot == Some(i) && usable {
                    draw::round(dc, &c, px(5), mix(bg, if on { p.accent } else { p.text }, if on { 0.35 } else { 0.10 }), None);
                }
                let ink = if usable { p.text } else { mix(bg, p.text, 0.35) };
                if i >= FIRST {
                    let s = FINDING[i - FIRST].1;
                    match s {
                        "" => draw::text(dc, names::name(id).0, c, ink, &f, centre | DT_END_ELLIPSIS),
                        s if s.len() == 3 && !s.is_ascii() => draw::glyph(dc, s, c, ink, 9),
                        s => draw::text(dc, s, c, ink, &f, centre),
                    }
                    continue;
                }
                match PARTS[i] {
                    Icon(_, g) => draw::glyph(dc, g, c, ink, 11),
                    Sign(_, s) => draw::text(dc, s, c, ink, &strong, centre),
                    Gap => {}
                }
            }
            if a.finding {
                let (b, _) = find_boxes(r.right, top);
                let x = b.right + px(6 + 4 * 38);
                draw::text(dc, &finder::state(a), RECT { left: x, right: x + px(84), ..b }, p.dim, &f, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            }
            if let Some(s) = split { draw::fill(dc, &s, p.line) }
            let line = RECT { top: r.bottom - px(STATUS), left: px(12), right: r.right - px(12), bottom: r.bottom };
            draw::fill(dc, &RECT { left: 0, right: r.right, bottom: line.top + 1, ..line }, p.line);
            let count = if a.open { let (n, c) = a.counted(); texts::count(n, c) } else { String::new() };
            let wide = if count.is_empty() { 0 } else { draw::width(dc, &count, &f) + px(16) };
            draw::text(dc, &count, line, p.dim, &f, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            let said = match a.hot {
                Some(i) => tip(i),
                None if !a.notice.is_empty() => a.notice.clone(),
                None => a.path.as_ref().map(|p| p.strip_prefix(&a.root).ok().filter(|_| a.book).unwrap_or(p).display().to_string()).unwrap_or_default(),
            };
            draw::text(dc, &said, RECT { right: line.right - wide, ..line }, p.dim, &f, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_stay_together_in_a_narrow_window() {
        assert_eq!(flow(2000).1, 1);
        let (at, lines) = flow(480);
        assert!(lines > 1);
        for (i, w) in PARTS.windows(2).enumerate() {
            if w[0] != Gap && w[1] != Gap { assert_eq!(at[i].1, at[i + 1].1) }
        }
        assert!(at.iter().zip(PARTS).all(|(a, p)| p == Gap || a.0 + width(p) <= 480));
    }
}
