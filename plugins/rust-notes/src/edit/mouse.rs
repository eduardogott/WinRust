//! The mouse on the page: placing the caret, selecting, ticking boxes, opening links.
use super::paint::task_box;
use super::rows::Row;
use super::view::View;
use crate::links;
use crate::state::*;
use notes_core::doc::Doc;
use notes_core::inline::What;
use notes_core::lines::Mark;
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use winrust_gui::gui::*;

/// Scrolls on while the mouse is held outside.
const DRAGGING: usize = 1;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum By { #[default] Letter, Word, Line }

#[derive(Default)]
pub struct Drag { pub on: bool, by: By, first: (usize, usize), last: (u32, i32, i32), clicks: u8 }

/// The row under a height and its upper edge; the nearest one beside the text.
fn row_at(v: &mut View, d: &Doc, y: f32) -> Option<(usize, f32, Row)> {
    let mut all = v.seen(d);
    all.retain(|r| r.2.high > 0.0);
    let k = all.iter().rposition(|r| r.1 <= y).unwrap_or(0);
    (!all.is_empty()).then(|| all.swap_remove(k))
}

/// The place in the text under the mouse.
pub fn place(v: &mut View, d: &Doc, (x, y): (i32, i32)) -> usize {
    let (x, y) = (x as f32, y as f32);
    let Some((i, top, row)) = row_at(v, d, y) else { return d.caret };
    // below the last line: its end
    if y > top + row.high && i + 1 == d.lines().len() { return d.lines()[i].tail }
    let Some(p) = row.piece_at(x) else { return d.lines()[i].body };
    p.laid.place(x - p.x, y - top - row.above)
}

enum On { Box(usize), Link(String), Text }

fn on(v: &mut View, d: &Doc, at: (i32, i32)) -> On {
    let (x, y) = (at.0 as f32, at.1 as f32);
    let Some((i, top, row)) = row_at(v, d, y) else { return On::Text };
    let l = d.lines()[i];
    if d.source || y > top + row.high { return On::Text }
    if let Mark::Task(..) = l.mark {
        let mid = top + row.above + row.pieces.first().map_or(0.0, |p| p.laid.line) / 2.0;
        let [bx, by, s] = task_box(v.indent(&l), mid, v.em);
        let room = v.em * 0.2;
        if x >= bx - room && x <= bx + s + room && y >= by - room && y <= by + s + room { return On::Box(i) }
    }
    let Some(p) = row.piece_at(x) else { return On::Text };
    let (px, py) = (x - p.x, y - top - row.above);
    let n = p.laid.shown.unit(p.laid.place(px, py));
    // on the letters themselves, not in the room after them
    let near = p.laid.boxes(n.saturating_sub(1), (n + 1).min(p.laid.shown.text.len() as u32)).iter().any(|b| px >= b.0 && px <= b.0 + b.2 && py >= b.1 && py <= b.1 + b.3);
    let at = p.laid.place(px, py);
    d.spans(i).into_iter().rfind(|s| near && at >= s.from && at <= s.to && matches!(s.what, What::Link(_))).map_or(On::Text, |s| match s.what { What::Link(u) => On::Link(u), _ => On::Text })
}

fn held(k: u16) -> bool {
    unsafe { GetKeyState(k as i32) < 0 }
}

pub fn down(h: HWND, at: (i32, i32), double: bool) {
    unsafe { SetFocus(h) };
    let now = unsafe { GetMessageTime() } as u32;
    let found = with(|a| if a.open { Some(on(&mut a.view, &a.doc, at)) } else { None }).flatten();
    match found {
        None => return,
        Some(On::Box(line)) => return edit(|d| {
            let (caret, anchor) = (d.caret, d.anchor);
            d.tick(line);
            d.select(anchor, caret);
        }),
        Some(On::Link(u)) if held(VK_CONTROL) => return links::open(&u),
        _ => {}
    }
    with(|a| {
        let (t, x, y) = a.drag.last;
        let quick = now.wrapping_sub(t) < unsafe { GetDoubleClickTime() } && (at.0 - x).abs() < px(5) && (at.1 - y).abs() < px(5);
        a.drag.clicks = if double { 2 } else if quick && a.drag.clicks >= 2 { 3 } else { 1 };
        a.drag.last = (now, at.0, at.1);
        let by = match a.drag.clicks { 1 => By::Letter, 2 => By::Word, _ => By::Line };
        let before = a.view.near(&a.doc);
        let p = place(&mut a.view, &a.doc, at);
        if held(VK_SHIFT) && by == By::Letter { a.doc.put(p, true) } else {
            let r = part(&a.doc, p, by);
            if r.0 == r.1 { a.doc.put(p, false) } else { a.doc.select(r.0, r.1) }
            a.drag.first = if r.0 == r.1 { (a.doc.caret, a.doc.caret) } else { r };
        }
        a.drag.by = by;
        a.drag.on = true;
        a.view.still = Some(before);
        a.view.goal = None;
        a.notice.clear();
    });
    unsafe {
        SetCapture(h);
        SetTimer(h, DRAGGING, 40, None);
    }
    fresh();
}

fn part(d: &Doc, at: usize, by: By) -> (usize, usize) {
    match by { By::Letter => (at, at), By::Word => d.word_at(at), By::Line => d.line_ends(at) }
}

pub fn moved(_: HWND, at: (i32, i32)) {
    let changed = with(|a| {
        if !a.drag.on { return false }
        let old = a.doc.selection();
        let p = place(&mut a.view, &a.doc, at);
        let (f, r) = (a.drag.first, part(&a.doc, p, a.drag.by));
        // a shaking hand on the first letter selects nothing
        if a.drag.by == By::Letter { a.doc.put(p, true) } else if r.0 < f.0 { a.doc.select(f.1, r.0) } else { a.doc.select(f.0, r.1.max(f.1)) }
        old != a.doc.selection()
    });
    if changed == Some(true) { fresh() }
}

/// The mouse is held outside of the page: the text comes to it.
pub fn tick(h: HWND) {
    if with(|a| a.drag.on) != Some(true) { return }
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        ScreenToClient(h, &mut p);
    }
    let high = client(h).1;
    let by = if p.y < 0 { p.y } else if p.y > high { p.y - high } else { return };
    super::scroll(by.clamp(-px(80), px(80)) as f32);
    moved(h, (p.x, p.y));
}

pub fn up(h: HWND) {
    if with(|a| std::mem::replace(&mut a.drag.on, false)) != Some(true) { return }
    unsafe {
        KillTimer(h, DRAGGING);
        ReleaseCapture();
    }
    with(|a| {
        a.view.still = None;
        // the marks that show now may have moved the line with the caret out of view
        a.view.follow(&a.doc);
    });
    fresh();
}

/// The right button puts the caret, unless it is on what is selected.
pub fn right(h: HWND, at: (i32, i32)) {
    unsafe { SetFocus(h) };
    with(|a| if a.open {
        let p = place(&mut a.view, &a.doc, at);
        let (x, z) = a.doc.selection();
        if x == z || p < x || p > z { a.doc.put(p, false) }
    });
    fresh();
}

pub fn cursor(h: HWND) -> LRESULT {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        ScreenToClient(h, &mut p);
    }
    let what = with(|a| if a.open && !a.drag.on { Some(on(&mut a.view, &a.doc, (p.x, p.y))) } else { None }).flatten();
    let id = match what {
        Some(On::Box(_)) => IDC_HAND,
        Some(On::Link(_)) if held(VK_CONTROL) => IDC_HAND,
        None if with(|a| a.open) == Some(false) => IDC_ARROW,
        _ => IDC_IBEAM,
    };
    unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), id)) };
    1
}

