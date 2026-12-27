//! The tools that put something on a page, and choosing, moving and deleting what is there.
use crate::reader::Drag;
use crate::state::*;
use crate::{commands, letters, paint, texts};
use pdf_core::mark::{Kind, Mark};
use pdf_core::{Rect, desk::Known, write::Sheet};
use winrust_common::style::pal;
use winrust_gui::{draw, gui::*};
use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool { Select, Hand, Highlight, Pen, Text, Black }

/// 0xRRGGBB: for highlights, and stronger ones for pen and letters.
pub const COLOURS: [(u32, u32); 6] = [(0xFFE94D, 0x000000), (0x9BE88F, 0x1B7A2F), (0x8FD3FF, 0x1F5FD0), (0xFFA8D0, 0xD02060), (0xFFC27A, 0xD06010), (0xD6B8FF, 0x7030B0)];

const PEN: f32 = 1.6;
/// Letters put on a page, in points.
const LETTERS: f32 = 12.0;

fn colour(a: &App) -> u32 {
    let (soft, strong) = COLOURS[a.colour.min(COLOURS.len() - 1)];
    if a.tool == Tool::Highlight { soft } else { strong }
}

/// The mark under a point, the last one put there first.
fn under(a: &App, x: i32, y: i32) -> Option<(usize, usize)> {
    let (page, px, py) = a.on_page(x, y)?;
    let near = 3.0;
    let n = a.pages()[page].marks.iter().rposition(|m| { let (dx, dy) = m.area().distance(px, py); dx.max(dy) <= near })?;
    Some((page, n))
}

/// The point to pull a chosen mark larger with: its lower right corner, as it is seen.
fn corner(a: &App) -> Option<RECT> {
    let (page, n) = a.held?;
    let m = a.pages().get(page)?.marks.get(n)?;
    let r = a.in_view(page, m.area())?;
    let half = px(5);
    (m.kind != Kind::Highlight).then_some(RECT { left: r.right - half, top: r.bottom - half, right: r.right + half, bottom: r.bottom + half })
}

/// true: the tool or a mark takes the mouse.
pub fn down(a: &mut App, x: i32, y: i32) -> bool {
    let Some((page, px, py)) = a.on_page(x, y) else { return false };
    let at = (px, py);
    match a.tool {
        Tool::Pen => a.drag = Some(Drag::Pen { page, line: vec![at] }),
        Tool::Black => a.drag = Some(Drag::Box { page, from: at, to: at }),
        Tool::Text => {
            // asking for the text shows a window: not while the state is in use
            unsafe { PostMessageW(a.main as HWND, WM_COMMAND, texts::WRITE, 0) };
            WRITE_AT.set((page, px, py));
        }
        Tool::Select => {
            let large = corner(a).is_some_and(|r| draw::inside(&r, (x, y)));
            let held = if large { a.held } else { under(a, x, y) };
            let Some((page, n)) = held else { return false };
            // text under a highlight can still be selected: that one is taken with a click
            if a.pages()[page].marks[n].kind == Kind::Highlight {
                return false;
            }
            a.held = held;
            a.span = None;
            a.drag = Some(Drag::Mark { page, n, from: at, to: at, corner: large });
        }
        _ => return false,
    }
    a.held = a.held.filter(|_| a.tool == Tool::Select);
    true
}

thread_local!(static WRITE_AT: std::cell::Cell<(usize, f32, f32)> = const { std::cell::Cell::new((0, 0.0, 0.0)) });

pub fn moved(a: &App, d: &mut Drag, x: i32, y: i32) {
    let on = |page: usize| {
        // beyond the page it began on, the nearest point of that page
        let s = a.pages().get(page)?;
        let (left, top, ..) = a.column.page(page, a.wide)?;
        let p = s.turn.back().point(((a.x + x - left) as f32 / a.scale, (a.y + y - top) as f32 / a.scale), s.size());
        let (w, h) = s.file.sizes[s.page];
        Some((p.0.clamp(0.0, w), p.1.clamp(0.0, h)))
    };
    match d {
        Drag::Pen { page, line } => {
            if let Some(p) = on(*page).filter(|p| line.last() != Some(p) && line.len() < 20_000) {
                line.push(p);
            }
        }
        Drag::Box { page, to, .. } | Drag::Mark { page, to, .. } => *to = on(*page).unwrap_or(*to),
        _ => {}
    }
}

fn between(a: (f32, f32), b: (f32, f32)) -> Rect {
    Rect::new(a.0, a.1, b.0, b.1)
}

/// What a mark becomes when it was moved or pulled so far.
fn changed_mark(m: &Mark, from: (f32, f32), to: (f32, f32), corner: bool) -> Mark {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    if !corner {
        return m.moved(dx, dy);
    }
    let r = m.area();
    let (w, h) = ((r.w() + dx).max(4.0), (r.h() + dy).max(4.0));
    // only black bars change their shape
    let (w, h) = if m.kind == Kind::Black { (w, h) } else { let k = (w / r.w().max(0.1)).max(h / r.h().max(0.1)); (r.w() * k, r.h() * k) };
    m.fitted(Rect { x1: r.x0 + w, y1: r.y0 + h, ..r })
}

/// What was drawn is on the page.
pub fn up(d: Drag) {
    let done = with(|a| {
        let new = match d {
            Drag::Pen { page, line } => Some((page, Mark::pen(&line, colour(a), PEN))),
            Drag::Box { page, from, to } => {
                let r = between(from, to);
                let m = if a.tool == Tool::Black { Mark::black(r) } else { Mark::highlight(&[r], colour(a), String::new()) };
                (r.w() > 2.0 && r.h() > 2.0).then_some((page, m))
            }
            Drag::Mark { page, n, from, to, corner } => {
                let far = (to.0 - from.0).abs().max((to.1 - from.1).abs()) * a.scale > 2.0;
                let m = a.pages().get(page).and_then(|s| s.marks.get(n)).filter(|_| far).map(|m| changed_mark(m, from, to, corner));
                if m.is_none() {
                    return false;
                }
                a.doc.remark(page, n, m);
                return true;
            }
            _ => None,
        };
        let Some(new) = new else { return false };
        a.doc.mark(vec![new]);
        true
    });
    if done == Some(true) {
        fresh();
    }
}

/// The selected text gets the colour.
pub fn highlight() {
    with(|a| {
        let Some(span) = a.span.take().filter(|s| !s.is_empty()) else { return };
        let soft = COLOURS[a.colour.min(COLOURS.len() - 1)].0;
        let new: Vec<(usize, Mark)> = span.pages().filter_map(|i| {
            let (from, to) = span.on(i)?;
            let s = a.pages().get(i)?.clone();
            let t = text(&mut a.known, &s);
            let lines = t.rects(from, to);
            (!lines.is_empty()).then(|| (i, Mark::highlight(&lines, soft, t.string(from, to))))
        }).collect();
        a.doc.mark(new);
    });
    fresh();
}

fn text(k: &mut Known, s: &Sheet) -> std::sync::Arc<pdf_core::text::Text> {
    k.text(s).unwrap_or_else(|| std::sync::Arc::new(pdf_core::text::read(&s.file, s.page)))
}

/// A click without a way: takes the mark there, if there is one.
pub fn take(a: &mut App, x: i32, y: i32) -> bool {
    a.held = under(a, x, y);
    a.held.is_some()
}

/// Asks for the text and puts it where the click was.
pub fn write() {
    let (page, x, y) = WRITE_AT.get();
    let Some(s) = prompt_lines(main_h(), texts::write_title(), "").filter(|s| !s.trim().is_empty()) else { return };
    with(|a| {
        let Some(sheet) = a.pages().get(page) else { return };
        // upright for the one who reads, however the page was turned
        let back = sheet.turn.back();
        let size = sheet.size();
        let (vx, vy) = sheet.turn.point((x, y), sheet.file.sizes[sheet.page]);
        let c = colour(a);
        if let Some(o) = letters::outline(&s, LETTERS, |lx, ly| back.point((vx + lx, vy + ly), size)) {
            a.doc.mark(vec![(page, Mark::text(o, c, s.clone()))]);
        }
    });
    fresh();
}

pub fn delete_held() -> bool {
    let gone = with(|a| {
        let Some((page, n)) = a.held.take() else { return false };
        a.doc.remark(page, n, None);
        true
    });
    if gone == Some(true) {
        fresh();
    }
    gone == Some(true)
}

pub fn set_tool(t: Tool) {
    with(|a| {
        a.tool = t;
        a.held = None;
        if t != Tool::Select && t != Tool::Highlight {
            a.span = None;
        }
        a.notice = if t == Tool::Black { texts::black_hint().into() } else { String::new() };
    });
    // text that is selected already is what is meant
    if t == Tool::Highlight && with(|a| a.span.is_some_and(|s| !s.is_empty())) == Some(true) {
        highlight();
    }
    crate::board::show(false);
    fresh();
}

pub fn key(k: u16) {
    let id = match k as u8 {
        b'V' => texts::SELECT,
        b'M' => texts::HAND,
        b'H' => texts::HIGHLIGHT,
        b'P' => texts::PEN,
        b'T' => texts::LETTERS,
        b'B' => texts::BLACK,
        _ => return,
    };
    commands::command(id);
}

pub fn cursor(a: &App, x: i32, y: i32) -> Option<PCWSTR> {
    match a.tool {
        Tool::Pen | Tool::Black => Some(IDC_CROSS),
        Tool::Text => Some(IDC_IBEAM),
        Tool::Select => {
            if corner(a).is_some_and(|r| draw::inside(&r, (x, y))) {
                return Some(IDC_SIZENWSE);
            }
            let (page, n) = under(a, x, y)?;
            (a.pages()[page].marks[n].kind != Kind::Highlight).then_some(IDC_SIZEALL)
        }
        _ => None,
    }
}

/// What is being drawn on a page, and the frame of the chosen mark. The marks themselves are part of the picture of the page.
pub fn paint(a: &App, dc: HDC, page: usize) {
    let accent = pal().accent;
    match &a.drag {
        Some(Drag::Pen { page: p, line }) if *p == page => unsafe {
            let pen = CreatePen(PS_SOLID, ((PEN * a.scale) as i32).max(1), paint::gdi(colour(a)));
            let old = SelectObject(dc, pen);
            let at: Vec<POINT> = line.iter().filter_map(|p| a.in_view(page, Rect::new(p.0, p.1, p.0, p.1))).map(|r| POINT { x: r.left, y: r.top }).collect();
            Polyline(dc, at.as_ptr(), at.len() as i32);
            SelectObject(dc, old);
            DeleteObject(pen);
        },
        Some(Drag::Box { page: p, from, to }) if *p == page => {
            if let Some(r) = a.in_view(page, between(*from, *to)) {
                if a.tool == Tool::Black { draw::fill(dc, &r, 0) } else { paint::veil(dc, &r, paint::gdi(colour(a)), 120) }
            }
        }
        Some(Drag::Mark { page: p, n, from, to, corner }) if *p == page => {
            if let Some(r) = a.pages()[page].marks.get(*n).and_then(|m| a.in_view(page, changed_mark(m, *from, *to, *corner).area())) {
                paint::frame(dc, &r, accent, px(1).max(1));
            }
        }
        _ => {}
    }
    if let Some((p, n)) = a.held.filter(|h| h.0 == page) {
        if let Some(r) = a.pages()[p].marks.get(n).and_then(|m| a.in_view(p, m.area())) {
            paint::frame(dc, &r, accent, px(1).max(1));
        }
        if let Some(c) = corner(a) {
            draw::fill(dc, &c, accent);
        }
    }
}

use windows_sys::core::PCWSTR;
