//! Sorting: the pages side by side, to be moved, turned and taken out.
use crate::reader::Drag;
use crate::state::*;
use crate::{paint, sheet};
use pdf_core::desk::Tile;
use pdf_core::draw::View;
use pdf_core::write::Sheet;
use std::collections::BTreeSet;
use winrust_common::style::pal;
use winrust_gui::{anim::mix, draw::{self, Font}, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;

const SIDE: i32 = 164;

pub fn tile(s: &Sheet) -> Tile {
    let view = View::fitted(&s.file, s.page, s.turn, px(SIDE)).unwrap_or(View { page: s.page, turn: s.turn, scale: 1.0, x: 0, y: 0, w: 0, h: 0 });
    Tile { file: s.file.id, view, marks: s.marks.clone() }
}

pub fn paint(a: &mut App, dc: HDC, r: &RECT) {
    let p = pal();
    draw::fill(dc, r, theme::strip());
    let f = Font::new(theme::ui_face(), 9, 400);
    let (cw, ch) = a.board.cell;
    for i in a.board.seen(a.board_y, a.high) {
        let Some(s) = a.pages().get(i).cloned() else { continue };
        let (x, y) = a.board.corner(i);
        let cell = RECT { left: x + px(4), top: y - a.board_y + px(4), right: x + cw - px(4), bottom: y - a.board_y + ch - px(4) };
        let on = a.chosen.contains(&i);
        if on {
            draw::round(dc, &cell, px(6), mix(theme::strip(), p.accent, 0.35), Some(p.accent));
        }
        let t = tile(&s);
        let left = (cell.left + cell.right - t.view.w) / 2;
        let top = cell.top + px(8) + (px(SIDE) - t.view.h) / 2;
        let whole = RECT { left, top, right: left + t.view.w, bottom: top + t.view.h };
        paint::frame(dc, &whole, p.line, 1);
        paint::tile(a, dc, &t, (left, top), &whole);
        draw::text(dc, &(i + 1).to_string(), RECT { top: cell.bottom - px(28), ..cell }, if on { p.text } else { p.dim }, &f, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
    if let Some(Drag::Pages { gap: Some(g), .. }) = a.drag {
        // the line stands before the page, or behind the last one of a row
        let end = g > 0 && (g == a.pages().len() || g as i32 % a.board.columns == 0 && !a.chosen.contains(&g));
        let (x, y) = a.board.corner(if end { g - 1 } else { g });
        let x = if end { x + cw } else { x };
        draw::fill(dc, &RECT { left: x - px(2), top: y - a.board_y + px(6), right: x + px(2), bottom: y - a.board_y + ch - px(6) }, p.accent);
    }
}

pub fn down(x: i32, y: i32, keys: u32, twice: bool) {
    if twice {
        return read_chosen();
    }
    with(|a| {
        let Some(i) = a.board.at(x, y + a.board_y) else {
            if keys & 12 == 0 {
                a.chosen.clear();
            }
            return;
        };
        let mut only = None;
        if keys & 4 != 0 {
            a.chosen = (a.first.min(i)..=a.first.max(i)).collect();
        } else if keys & 8 != 0 {
            if !a.chosen.remove(&i) {
                a.chosen.insert(i);
            }
            a.first = i;
        } else {
            // of several that are chosen one may be meant, or all of them moved: that is known when the button is up
            if a.chosen.contains(&i) { only = Some(i) } else { a.chosen = BTreeSet::from([i]) }
            a.first = i;
        }
        a.drag = Some(Drag::Pages { at: (x, y), gap: None, only });
    });
    fresh();
}

pub fn moved(x: i32, y: i32) {
    let new = with(|a| {
        let to = a.board.gap(x, y + a.board_y);
        let any = !a.chosen.is_empty();
        match &mut a.drag {
            Some(Drag::Pages { at, gap, .. }) if any && (gap.is_some() || (x - at.0).abs().max((y - at.1).abs()) > px(6)) => gap.replace(to) != Some(to),
            _ => false,
        }
    });
    if new == Some(true) {
        with(|a| a.repaint());
    }
}

pub fn up(_: i32, _: i32, done: bool) {
    let moved = with(|a| match a.drag.take() {
        Some(Drag::Pages { gap: Some(g), .. }) if done => {
            let to = a.doc.move_to(&a.chosen.clone(), g);
            Some(to)
        }
        Some(Drag::Pages { gap: None, only: Some(i), .. }) if done => {
            a.chosen = BTreeSet::from([i]);
            None
        }
        _ => None,
    }).flatten();
    if let Some(to) = moved {
        changed();
        with(|a| {
            a.first = to.first().copied().unwrap_or(0);
            a.chosen = to;
        });
    }
    fresh();
}

/// Opens the chosen page for reading.
pub fn read_chosen() {
    let page = with(|a| a.chosen.first().copied()).flatten();
    if page.is_some() || with(|a| a.sorting) == Some(true) {
        show(false);
    }
}

/// From reading to sorting and back; the page stays in sight.
pub fn show(on: bool) {
    with(|a| {
        if a.sorting == on || a.pages().is_empty() && on {
            return;
        }
        let page = a.page();
        a.sorting = on;
        a.drag = None;
        a.go_to(page, 0.0);
        a.first = page;
    });
    sheet::scroll_bars();
    fresh();
}

pub fn arrow(k: u16, extend: bool) {
    with(|a| {
        let n = a.pages().len();
        if n == 0 {
            return;
        }
        let row = a.board.columns as usize;
        // with Shift the other end of the range moves
        let now = match (extend, a.chosen.first(), a.chosen.last()) {
            (true, Some(l), Some(h)) => if *l < a.first { *l } else { *h },
            (_, Some(l), _) => *l,
            _ => 0,
        };
        let to = match k {
            VK_LEFT => now.saturating_sub(1),
            VK_RIGHT => now + 1,
            VK_UP => if now >= row { now - row } else { now },
            _ => if now + row < n { now + row } else { now },
        }.min(n - 1);
        if extend {
            a.chosen = (a.first.min(to)..=a.first.max(to)).collect();
        } else {
            a.chosen = BTreeSet::from([to]);
            a.first = to;
        }
        let (top, high) = (a.board.corner(to).1, a.board.cell.1);
        a.board_y = a.board_y.clamp((top + high - a.high).min(top), top);
    });
    sheet::scroll_bars();
    fresh();
}
