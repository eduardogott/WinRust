//! The page on the screen.
use super::gfx::{Font, bright, rect};
use super::rows::Row;
use super::view::{View, dpi};
use notes_core::doc::Doc;
use notes_core::lines::{Kind, Mark};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::HDC;
use winrust_gui::anim::mix;

pub fn paint(v: &mut View, d: &Doc, dc: HDC, r: RECT, hint: &str) {
    let seen = v.seen(d);
    // the drawing side is taken out for as long as it draws: it needs the rest of the view, too
    let grids: Vec<Vec<f32>> = seen.iter().map(|(i, ..)| if !v.source && d.lines()[*i].kind.table() { v.grid(d, *i) } else { Vec::new() }).collect();
    let (left, column, em, high, source) = (v.left, v.column, v.em, v.high as f32, v.source);
    let indents: Vec<f32> = seen.iter().map(|(i, ..)| v.indent(&d.lines()[*i])).collect();
    let hits: Vec<(usize, usize)> = v.hits.clone();
    let hit = v.hit;
    let View { gfx, pictures, .. } = v;
    gfx.frame(dc, r, |g| {
        let p = g.pal;
        let ground = mix(p.bg, p.text, 0.05);
        let (a, z) = d.selection();
        for (k, (i, y, row)) in seen.iter().enumerate() {
            let (l, y, x) = (d.lines()[*i], *y, indents[k]);
            if y + row.high < 0.0 || y > high { continue }
            if !source {
                for q in 0..l.quote { g.fill(rect(left + em * (q as f32 * 1.2 + 0.2), y, (3.0 * dpi()).round(), row.high), mix(p.bg, p.accent, 0.6)) }
                if l.kind.plain() { g.fill(rect(x - em * 0.8, y, left + column - x + em * 0.8, row.high), ground) }
            }
            if l.kind == Kind::TableHead && !source { g.fill(rect(grids[k][0], y, grids[k][grids[k].len() - 1] - grids[k][0], row.high), ground) }
            // what is found lies under what is selected
            let from = hits.partition_point(|h| h.1 <= l.at);
            for (n, h) in hits.iter().enumerate().skip(from).take_while(|(_, h)| h.0 < l.end) {
                let c = if n == hit { mix(bright(&p), p.accent, 0.5) } else { bright(&p) };
                marked(row, *h, y, |q| g.fill(q, c));
            }
            if a < z && a <= l.end && z > l.at {
                let c = mix(p.bg, p.accent, 0.38);
                marked(row, (a, z), y, |q| g.fill(q, c));
                if let Some(e) = row.pieces.last().filter(|_| z > l.end && grids[k].is_empty()) {
                    let (cx, cy) = e.laid.caret(e.laid.shown.text.len() as u32);
                    g.fill(rect(e.x + cx, y + row.above + cy, em * 0.35, e.laid.line), c);
                }
            }
            if !source { around(g, d, *i, y, x, row, (left, column, em), &grids[k]) }
            for t in &row.pieces {
                // a picture stands in for its text
                if row.picture.is_none() || row.near { g.text(&t.laid, t.x, y + row.above, l.mark_done() || l.kind == Kind::Fence || matches!(l.kind, Kind::Html | Kind::Meta | Kind::Head(6))) }
            }
            if let Some((f, [px, py, w, h])) = &row.picture {
                if let Some(b) = pictures.bitmap(g, f) { g.picture(&b, rect(*px, y + py, *w, *h)) }
            }
        }
        if d.text().is_empty() && !hint.is_empty() {
            if let (Some(t), Some((_, y, row))) = (g.words(hint, Font { size: em, mono: false, bold: false, dim: true, side: 0 }), seen.first()) { g.text(&t, left, y + row.above, true) }
        }
    });
    pictures.tidy();
}

/// The boxes of a part of the text within a row.
fn marked(row: &Row, (a, z): (usize, usize), y: f32, mut f: impl FnMut(windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F)) {
    for t in &row.pieces {
        let s = &t.laid.shown;
        if z < s.from[0] || a > s.from[s.from.len() - 1] { continue }
        for q in t.laid.boxes(s.unit(a), s.unit(z)) { f(rect(t.x + q.0, y + row.above + q.1, q.2, q.3)) }
    }
}

/// What stands beside the letters: the mark of an item, the lines of a table, a rule.
fn around(g: &mut super::gfx::Gfx, d: &Doc, i: usize, y: f32, x: f32, row: &Row, (left, column, em): (f32, f32, f32), grid: &[f32]) {
    let (p, l, thin) = (g.pal, d.lines()[i], dpi().round().max(1.0));
    let mid = y + row.above + row.pieces.first().map_or(em, |t| t.laid.line) / 2.0;
    match l.kind {
        Kind::Rule => g.fill(rect(x, mid.round(), left + column - x, thin * 2.0), p.line),
        Kind::Head(1) => g.fill(rect(x, (y + row.high - em * 0.25).round(), left + column - x, thin), p.line),
        k if k.table() && !grid.is_empty() => {
            let (a, z) = (grid[0], grid[grid.len() - 1]);
            if k == Kind::TableHead { g.fill(rect(a, y.round(), z - a, thin), p.line) }
            g.fill(rect(a, (y + row.high).round() - thin, z - a + thin, thin), p.line);
            for x in grid { g.fill(rect(x.round(), y.round(), thin, row.high), p.line) }
        }
        _ => {}
    }
    match l.mark {
        Mark::Bullet => {
            let at = x - em * 0.75;
            match l.depth {
                0 | 1 => g.dot(at, mid, em * 0.17, p.text, true),
                2 => g.dot(at, mid, em * 0.17, p.text, false),
                _ => g.fill(rect(at - em * 0.15, mid - em * 0.15, em * 0.3, em * 0.3), p.text),
            }
        }
        Mark::Number(n) => {
            if let Some(t) = g.words(&format!("{n}."), Font { size: em, mono: false, bold: false, dim: false, side: 0 }) { g.text(&t, x - em * 0.45 - t.wide, y + row.above, false) }
        }
        Mark::Task(done, _) => {
            let [bx, by, s] = task_box(x, mid, em);
            g.round(rect(bx, by, s, s), em * 0.2, if done { p.accent } else { p.bg }, Some(if done { p.accent } else { p.dim }));
            if done {
                let c = winrust_gui::draw::on(p.accent);
                g.stroke((bx + s * 0.22, by + s * 0.52), (bx + s * 0.42, by + s * 0.72), em * 0.12, c);
                g.stroke((bx + s * 0.42, by + s * 0.72), (bx + s * 0.78, by + s * 0.3), em * 0.12, c);
            }
        }
        Mark::None => {}
    }
}

/// The box of a task: left, top, side.
pub fn task_box(x: f32, mid: f32, em: f32) -> [f32; 3] {
    let s = (em * 0.95).round();
    [(x - em * 1.25).round(), (mid - s / 2.0).round(), s]
}
