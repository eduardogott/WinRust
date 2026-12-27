//! The keyboard on the page.
use super::view::{View, caret_in};
use crate::names::*;
use crate::state::*;
use crate::{commands, finder};
use notes_core::doc::Doc;
use winrust_gui::gui::*;

fn held(k: u16) -> bool {
    unsafe { GetKeyState(k as i32) < 0 }
}

const SHIFT: u8 = 1;
const ALT: u8 = 2;

/// Keys with Ctrl: (key, with Shift or Alt too, command).
const CTRL: [(u16, u8, usize); 44] = [
    (b'N' as u16, 0, NEW), (b'O' as u16, 0, OPEN), (b'S' as u16, 0, SAVE), (b'S' as u16, SHIFT, SAVE_AS), (b'W' as u16, 0, EXIT),
    (b'Z' as u16, 0, UNDO), (b'Y' as u16, 0, REDO), (b'Z' as u16, SHIFT, REDO), (b'X' as u16, 0, CUT), (b'C' as u16, 0, COPY), (b'V' as u16, 0, PASTE), (b'V' as u16, SHIFT, PASTE), (b'A' as u16, 0, ALL),
    (VK_INSERT, 0, COPY), (b'F' as u16, 0, FIND), (b'H' as u16, 0, FIND), (b'F' as u16, SHIFT, SEARCH), (b'G' as u16, 0, GO_ON),
    (b'0' as u16, 0, H0), (b'1' as u16, 0, H1), (b'2' as u16, 0, H2), (b'3' as u16, 0, H3), (b'4' as u16, 0, H4),
    (b'7' as u16, SHIFT, NUMBERS), (b'8' as u16, SHIFT, BULLETS), (b'9' as u16, SHIFT, TASKS), (b'Q' as u16, SHIFT, QUOTE), (b'K' as u16, SHIFT, CODE_BLOCK),
    (b'B' as u16, 0, BOLD), (b'I' as u16, 0, ITALIC), (b'X' as u16, SHIFT, STRIKE), (b'H' as u16, SHIFT, BRIGHT), (b'E' as u16, 0, CODE), (b'K' as u16, 0, LINK), (VK_SPACE, 0, CLEAR), (b'T' as u16, 0, TABLE),
    (VK_OEM_2, 0, SOURCE), (VK_OEM_5, 0, CONTENTS), (VK_OEM_PLUS, 0, BIGGER), (VK_ADD, 0, BIGGER), (VK_OEM_MINUS, 0, SMALLER), (VK_SUBTRACT, 0, SMALLER), (VK_RETURN, 0, ROW_BELOW), (VK_F4, 0, EXIT),
];

pub fn shortcut(k: u16) -> Option<usize> {
    let with = held(VK_SHIFT) as u8 * SHIFT + held(VK_MENU) as u8 * ALT;
    if held(VK_CONTROL) {
        // `/` and `\` are other keys on other keyboards (Brazil, for one): what is printed on the key counts
        let sign = unsafe { MapVirtualKeyW(k as u32, MAPVK_VK_TO_CHAR) };
        let k = match char::from_u32(sign) {
            Some('/') => VK_OEM_2,
            Some('\\') => VK_OEM_5,
            Some(';' | ']') => 0, // what those two keys are in Brazil
            _ => k,
        };
        return CTRL.iter().find(|c| (c.0, c.1) == (k, with)).map(|c| c.2);
    }
    match (k, with) {
        (VK_F3, 0) => Some(NEXT),
        (VK_F3, SHIFT) => Some(BEFORE),
        (VK_F2, 0) => Some(RENAME),
        (VK_DELETE, SHIFT) => Some(CUT),
        (VK_INSERT, SHIFT) => Some(PASTE),
        (VK_UP, ALT) => Some(UP),
        (VK_DOWN, ALT) => Some(DOWN),
        _ => None,
    }
}

/// true: the key was one of ours.
pub fn down(k: u16) -> bool {
    if with(|a| a.drag.on) == Some(true) { return true }
    if let Some(c) = shortcut(k) {
        // in a table Ctrl+Enter makes a row; elsewhere it is Enter
        if c == ROW_BELOW && with(|a| a.doc.in_table().is_none()) == Some(true) { edit(|d| d.enter(false)) } else { commands::command(c) }
        return true;
    }
    let (shift, ctrl) = (held(VK_SHIFT), held(VK_CONTROL));
    if held(VK_MENU) { return false }
    match k {
        VK_LEFT | VK_RIGHT => go(shift, |_, d| {
            let forward = k == VK_RIGHT;
            let (a, z) = d.selection();
            // without Shift a selection ends on the side of the arrow
            if a != z && !shift && !ctrl { if forward { z } else { a } } else if ctrl { d.word_beside(forward) } else { d.beside(forward) }
        }),
        VK_UP | VK_DOWN if ctrl => super::scroll(px(50) as f32 * if k == VK_DOWN { 1.0 } else { -1.0 }),
        VK_UP | VK_DOWN => lines(shift, k == VK_DOWN, 1),
        VK_PRIOR | VK_NEXT => {
            let n = with(|a| (a.view.high as f32 * 0.85 / (a.view.em * super::gfx::LINE)) as usize).unwrap_or(10);
            lines(shift, k == VK_NEXT, n.max(1));
        }
        VK_HOME if ctrl => go(shift, |_, d| d.settle(0, true)),
        VK_END if ctrl => go(shift, |_, d| d.settle(d.text().len(), false)),
        VK_HOME | VK_END => go(shift, |v, d| ends(v, d, k == VK_END)),
        VK_RETURN => edit(|d| d.enter(shift)),
        VK_TAB if !ctrl => edit(|d| d.tab(shift)),
        VK_BACK => edit(|d| d.backspace(ctrl)),
        VK_DELETE => edit(|d| d.delete(ctrl)),
        VK_ESCAPE => finder::close(),
        VK_APPS => crate::menus::page(true),
        _ => return false,
    }
    true
}

fn go(keep: bool, to: impl FnOnce(&mut View, &Doc) -> usize) {
    with(|a| {
        if !a.open { return }
        a.view.ready(&a.doc);
        let p = to(&mut a.view, &a.doc);
        a.doc.put(p, keep);
        a.view.goal = None;
        a.view.follow(&a.doc);
        a.notice.clear();
    });
    fresh();
}

/// The beginning or the end of the line as it stands on the screen.
fn ends(v: &mut View, d: &Doc, end: bool) -> usize {
    let r = v.row(d, d.line_of(d.caret));
    let Some((p, (_, y, _))) = r.piece(d.caret).zip(caret_in(&r, d.caret)) else { return d.caret };
    let y = y - r.above + 1.0;
    if !end { return p.laid.place(-1.0, y) }
    let u = p.laid.at(1e6, y);
    // the place after the space where a line is broken is on the next one already
    let u = if u > 0 && p.laid.caret(u).1 > y { u - 1 } else { u };
    p.laid.shown.place(u)
}

/// Up or down by `n` lines of the screen, keeping to the column where it began.
fn lines(keep: bool, down: bool, n: usize) {
    with(|a| {
        if !a.open { return }
        a.view.ready(&a.doc);
        for _ in 0..n {
            let Some((goal, at)) = line(&mut a.view, &a.doc, down) else { break };
            a.view.goal = Some(goal);
            let same = at == a.doc.caret;
            // the marks of the line are shown from now on: the column is looked for once more among them
            a.doc.put(at, keep);
            if let Some(p) = again(&mut a.view, &a.doc, goal) { a.doc.put(p, keep) }
            if same { break }
        }
        let goal = a.view.goal;
        a.view.follow(&a.doc);
        a.view.goal = goal;
        a.notice.clear();
    });
    fresh();
}

fn line(v: &mut View, d: &Doc, down: bool) -> Option<(f32, usize)> {
    let i = d.line_of(d.caret);
    let r = v.row(d, i);
    let (x, y, h) = caret_in(&r, d.caret)?;
    let goal = v.goal.unwrap_or(x);
    let p = r.piece(d.caret)?;
    let to = y - r.above + if down { h * 1.5 } else { -h * 0.5 };
    if to > 0.0 && to < p.laid.high { return Some((goal, p.laid.place(goal - p.x, to))) }
    let Some(j) = d.line_beside(i, down) else { return Some((goal, if down { d.lines()[i].tail } else { d.lines()[i].body })) };
    let r = v.row(d, j);
    let p = r.piece_at(goal)?;
    Some((goal, p.laid.place(goal - p.x, if down { 0.0 } else { p.laid.high - 1.0 })))
}

fn again(v: &mut View, d: &Doc, goal: f32) -> Option<usize> {
    let r = v.row(d, d.line_of(d.caret));
    let (_, y, _) = caret_in(&r, d.caret)?;
    let p = r.piece(d.caret)?;
    Some(p.laid.place(goal - p.x, y - r.above + 1.0))
}

pub fn letter(c: u16) {
    if with(|a| a.drag.on || !a.open) != Some(false) { return }
    let half = with(|a| std::mem::take(&mut a.half)).unwrap_or(0);
    let s = match c {
        0xD800..=0xDBFF => {
            with(|a| a.half = c);
            return;
        }
        0xDC00..=0xDFFF => String::from_utf16_lossy(&[half, c]),
        // Enter, Tab, Backspace and Ctrl with a letter came as keys
        0..=31 | 127 => return,
        _ => String::from_utf16_lossy(&[c]),
    };
    edit(|d| d.type_text(&s));
}
