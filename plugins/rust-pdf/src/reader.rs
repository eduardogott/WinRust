//! Reading: the pages under each other, selecting text, following links, and the mouse for the tools.
use crate::marks::{self, Tool};
use crate::state::*;
use crate::{paint, sheet};
use pdf_core::desk::{Span, Spot, tiles};
use pdf_core::links::Target;
use pdf_core::text::Text;
use std::cell::Cell;
use std::sync::Arc;
use winrust_common::style::pal;
use winrust_gui::{draw, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;

pub enum Drag {
    /// Text, from here; a click with no way in it opens a link or takes a mark.
    Text { from: Spot, at: (i32, i32), way: bool },
    Pan { at: (i32, i32), was: (i32, i32) },
    Pen { page: usize, line: Vec<(f32, f32)> },
    /// A rectangle on a page: black, or a highlight where there is no text.
    Box { page: usize, from: (f32, f32), to: (f32, f32) },
    /// A mark that is moved, or made larger at its corner.
    Mark { page: usize, n: usize, from: (f32, f32), to: (f32, f32), corner: bool },
    /// Pages on the board.
    Pages { at: (i32, i32), gap: Option<usize>, only: Option<usize> },
}

thread_local!(static TWICE: Cell<u32> = const { Cell::new(0) }); // when a double click was

const FOUND: u32 = 0x0000_D7FF; // golden, as GDI wants it
const FOUND_NOW: u32 = 0x0000_80FF;

pub fn paint(a: &mut App, dc: HDC, r: &RECT) {
    let p = pal();
    draw::fill(dc, r, theme::strip());
    let hits: Vec<(usize, usize, usize)> = a.find.hits.clone();
    for i in a.column.seen(a.y, a.high) {
        let (Some((x, y, w, h)), Some(s)) = (a.column.page(i, a.wide), a.pages().get(i).cloned()) else { continue };
        let at = (x - a.x, y - a.y);
        let whole = RECT { left: at.0, top: at.1, right: at.0 + w, bottom: at.1 + h };
        if unsafe { RectVisible(dc, &whole) } == 0 {
            continue;
        }
        paint::frame(dc, &whole, p.line, 1);
        let list = tiles(&s, a.scale, (-at.0, -at.1, a.wide, a.high));
        list.iter().for_each(|t| paint::tile(a, dc, t, at, &whole));
        if a.options.night {
            let seen = RECT { left: whole.left.max(0), top: whole.top.max(0), right: whole.right.min(r.right), bottom: whole.bottom.min(r.bottom) };
            unsafe { InvertRect(dc, &seen) };
        }
        let from = hits.partition_point(|h| h.0 < i);
        let here: Vec<usize> = (from..hits.len()).take_while(|n| hits[*n].0 == i).collect();
        let chosen = a.span.and_then(|s| s.on(i));
        if chosen.is_some() || !here.is_empty() {
            if let Some(t) = a.known.text(&s) {
                for n in here {
                    let colour = if a.find.now == Some(n) { FOUND_NOW } else { FOUND };
                    veils(a, dc, i, &t, (hits[n].1, hits[n].2), colour, 110);
                }
                if let Some(c) = chosen {
                    veils(a, dc, i, &t, c, p.accent, 90);
                }
            }
        }
        marks::paint(a, dc, i);
    }
}

fn veils(a: &App, dc: HDC, page: usize, t: &Text, part: (usize, usize), colour: u32, alpha: u8) {
    t.rects(part.0, part.1).into_iter().filter_map(|r| a.in_view(page, r)).for_each(|r| paint::veil(dc, &r, colour, alpha));
}

/// The place in the text nearest to a point.
fn spot(a: &mut App, x: i32, y: i32) -> Option<(Spot, Arc<Text>, (f32, f32))> {
    let (page, px, py) = a.on_page(x, y)?;
    let s = a.pages()[page].clone();
    // not read yet: a click before the page is ready selects nothing
    let t = a.known.text(&s).unwrap_or_default();
    Some((Spot { page, at: t.place(px, py) }, t, (px, py)))
}

fn link(a: &App, x: i32, y: i32) -> Option<Target> {
    let (page, px, py) = a.on_page(x, y)?;
    let all = a.known.links(&a.pages()[page])?;
    all.iter().rev().find(|l| l.at.has(px, py)).map(|l| l.to.clone())
}

pub fn down(x: i32, y: i32, keys: u32, twice: bool, middle: bool) {
    with(|a| {
        if middle || a.tool == Tool::Hand {
            a.drag = Some(Drag::Pan { at: (x, y), was: (a.x, a.y) });
            return;
        }
        if marks::down(a, x, y) {
            return;
        }
        a.held = None;
        let Some((at, t, (px, py))) = spot(a, x, y) else { return };
        if a.tool == Tool::Highlight && !t.over(px, py) {
            a.drag = Some(Drag::Box { page: at.page, from: (px, py), to: (px, py) });
            return;
        }
        let on = |r: (usize, usize)| Span::new(Spot { at: r.0, ..at }, Spot { at: r.1, ..at });
        let now = a.span.filter(|s| !s.is_empty());
        let (time, wait) = unsafe { (GetMessageTime() as u32, GetDoubleClickTime()) };
        if twice {
            a.span = Some(on(t.word(at.at)));
            TWICE.set(time);
        } else if now.is_some() && time.wrapping_sub(TWICE.get()) < wait {
            a.span = Some(on(t.line(at.at))); // the third click
        } else {
            let from = if keys & 4 != 0 { a.span.map_or(at, |s| s.from) } else { at };
            a.span = Some(Span::new(from, at));
            a.drag = Some(Drag::Text { from, at: (x, y), way: false });
        }
    });
    fresh();
}

pub fn moved(x: i32, y: i32) {
    let mut scrolled = false;
    let drew = with(|a| {
        let Some(mut d) = a.drag.take() else {
            let over = if a.tool == Tool::Select { link(a, x, y) } else { None };
            let over = match over {
                Some(Target::Web(s)) => s,
                Some(Target::Page(p, _)) => crate::texts::page_number(p + 1),
                None => String::new(),
            };
            let new = over != a.over;
            a.over = over;
            return new;
        };
        match &mut d {
            Drag::Text { from, at, way } => {
                *way |= (x - at.0).abs().max((y - at.1).abs()) > px(3);
                if *way {
                    if let Some((to, ..)) = spot(a, x, y) {
                        a.span = Some(Span::new(*from, to));
                    }
                }
            }
            Drag::Pan { at, was } => {
                (a.x, a.y) = (was.0 + at.0 - x, was.1 + at.1 - y);
                a.settle();
                scrolled = true;
            }
            _ => marks::moved(a, &mut d, x, y),
        }
        a.drag = Some(d);
        true
    });
    if scrolled {
        sheet::scroll_bars();
    }
    if drew == Some(true) {
        fresh();
    }
}

pub fn left() {
    if with(|a| !std::mem::take(&mut a.over).is_empty()) == Some(true) {
        titles();
    }
}

pub fn up(x: i32, y: i32, done: bool) {
    let Some(d) = with(|a| a.drag.take()).flatten() else { return };
    if !done {
        return fresh();
    }
    match d {
        Drag::Text { way: false, .. } => {
            let to = with(|a| {
                a.span = None;
                if a.tool != Tool::Select || marks::take(a, x, y) { None } else { link(a, x, y) }
            }).flatten();
            match to {
                Some(Target::Web(s)) => open_address(&s),
                Some(Target::Page(p, down)) => crate::contents::go(p, down),
                None => {}
            }
        }
        Drag::Text { .. } if with(|a| a.tool) == Some(Tool::Highlight) => marks::highlight(),
        Drag::Text { .. } | Drag::Pan { .. } => {}
        d => marks::up(d),
    }
    fresh();
}

/// Only addresses that `safe_address` let through come here.
fn open_address(s: &str) {
    unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(main_h(), w("open").as_ptr(), w(s).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

pub fn cursor() {
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        ScreenToClient(sheet_h(), &mut p);
    }
    let shape = with(|a| {
        if a.sorting || a.pages().is_empty() {
            return IDC_ARROW;
        }
        if matches!(a.drag, Some(Drag::Pan { .. })) || a.tool == Tool::Hand {
            return IDC_SIZEALL;
        }
        if let Some(c) = marks::cursor(a, p.x, p.y) {
            return c;
        }
        if !a.over.is_empty() {
            return IDC_HAND;
        }
        match spot(a, p.x, p.y) {
            Some((_, t, (x, y))) if t.over(x, y) => IDC_IBEAM,
            _ if a.tool == Tool::Highlight => IDC_CROSS,
            _ => IDC_ARROW,
        }
    });
    unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), shape.unwrap_or(IDC_ARROW))) };
}

/// The selected text; pages that were not read yet are read now.
pub fn selected() -> Option<String> {
    with(|a| {
        let s = a.span.filter(|s| !s.is_empty())?;
        let mut out = String::new();
        for i in s.pages() {
            let (Some((from, to)), Some(p)) = (s.on(i), a.pages().get(i).cloned()) else { continue };
            let t = a.known.text(&p).unwrap_or_else(|| Arc::new(pdf_core::text::read(&p.file, p.page)));
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out += &t.string(from, to);
        }
        (!out.trim().is_empty()).then(|| out.replace('\n', "\r\n"))
    }).flatten()
}
