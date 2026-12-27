//! One line of the text as it stands on the screen: its pieces, how high it is, what is drawn around it.
use super::gfx::{Font, Laid};
use super::view::View;
use notes_core::doc::Doc;
use notes_core::inline::What;
use notes_core::lines::{Kind, Line, Mark, Side, cells, columns};
use notes_core::shown::show;
use std::path::PathBuf;
use std::rc::Rc;

/// Letters that stand together: a line has one, a row of a table one for each column.
#[derive(Clone)]
pub struct Piece { pub x: f32, pub wide: f32, pub laid: Rc<Laid> }

#[derive(Clone, Default)]
pub struct Row {
    /// The room above the letters.
    pub above: f32,
    pub high: f32,
    pub pieces: Vec<Piece>,
    /// Which, and its corner and size in the row.
    pub picture: Option<(PathBuf, [f32; 4])>,
    /// Marks are shown because of the caret: another height than usual.
    pub near: bool,
}

impl Row {
    /// The piece that holds a place of the text.
    pub fn piece(&self, at: usize) -> Option<&Piece> {
        self.pieces.iter().find(|p| at <= *p.laid.shown.from.last().unwrap_or(&0)).or(self.pieces.last())
    }

    pub fn piece_at(&self, x: f32) -> Option<&Piece> {
        self.pieces.iter().rfind(|p| p.x - 4.0 <= x).or(self.pieces.first())
    }

    pub fn text_high(&self) -> f32 {
        self.pieces.iter().map(|p| p.laid.high).fold(0.0, f32::max)
    }
}

pub fn size(k: Kind) -> f32 {
    match k { Kind::Head(1) => 2.0, Kind::Head(2) => 1.55, Kind::Head(3) => 1.28, Kind::Head(4) => 1.12, Kind::Head(6) => 0.92, _ => 1.0 }
}

impl View {
    /// Where the letters of a line begin.
    pub fn indent(&self, l: &Line) -> f32 {
        if self.source { return self.left }
        self.left + self.em * (l.quote as f32 * 1.2 + l.depth as f32 * 1.7 + if l.kind.plain() { 0.8 } else { 0.0 })
    }

    pub fn row(&mut self, d: &Doc, i: usize) -> Row {
        let l = d.lines()[i];
        let em = self.em;
        let near = self.near(d);
        let here = near.is_some_and(|(a, z)| a <= l.end && z >= l.at);
        if self.source {
            let r = self.text(d, &l, (l.at, l.end), Font { size: em * 0.95, mono: true, bold: matches!(l.kind, Kind::Head(_)), dim: false, side: 0 }, self.left, None);
            return Row { above: 0.0, high: r.laid.high, pieces: vec![r], ..Row::default() };
        }
        match l.kind {
            Kind::Under | Kind::TableRule => return Row::default(),
            Kind::TableHead | Kind::TableRow => return self.table_row(d, i, near.filter(|_| here)),
            _ => {}
        }
        let x = self.indent(&l);
        let mut f = Font { size: em * size(l.kind), mono: false, bold: matches!(l.kind, Kind::Head(_)), dim: matches!(l.kind, Kind::Head(6)) || l.mark_done(), side: 0 };
        if l.kind.plain() {
            f = Font { size: em * 0.9, mono: true, bold: false, dim: !matches!(l.kind, Kind::Code), side: 0 };
            // of the fences only the language is of use
            let mut r = if l.kind == Kind::Fence && !here {
                let from = l.body + d.text()[l.body..l.tail].find(|c: char| c != '`' && c != '~').unwrap_or(l.tail - l.body);
                self.text(d, &l, (from, l.tail), Font { size: em * 0.75, mono: false, ..f }, x, None)
            } else { self.text(d, &l, (l.at.max(l.body.min(l.tail)), l.tail), f, x, None) };
            r.wide = r.laid.wide;
            return Row { above: 0.0, high: r.laid.high, pieces: vec![r], near: here, ..Row::default() };
        }
        let blank = l.kind == Kind::Blank && !here;
        if blank { f.size *= 0.6 }
        // the line itself is drawn in the place of its signs
        let from = if l.kind == Kind::Rule && !here { l.tail } else { l.body };
        let r = self.text(d, &l, (from, l.tail), f, x, near.filter(|_| here));
        let (above, below) = match l.kind {
            Kind::Head(1) => (em * if i == 0 { 0.2 } else { 0.8 }, em * 0.5),
            Kind::Head(_) => (em * if i == 0 { 0.1 } else { 0.6 }, em * 0.15),
            _ if l.mark != Mark::None => (em * 0.08, em * 0.08),
            _ => (0.0, 0.0),
        };
        let mut row = Row { above, high: above + r.laid.high + below, pieces: vec![r], near: here, picture: None };
        self.picture(d, i, x, here, &mut row);
        row
    }

    /// A line that is nothing but a picture shows it; its text comes back when the caret is there.
    fn picture(&mut self, d: &Doc, i: usize, x: f32, here: bool, row: &mut Row) {
        let l = d.lines()[i];
        if l.kind != Kind::Text || !d.text()[l.body..l.tail].starts_with("![") { return }
        let v = d.spans(i);
        let Some(What::Picture(u)) = v.first().filter(|s| s.from == l.body && d.text()[s.to..l.tail].trim().is_empty()).map(|s| &s.what) else { return };
        let Some(p) = notes_core::links::local(u, self.base.as_deref()) else { return };
        let Some((w, h)) = self.pictures.size(&p) else { return };
        let most = (self.left + self.column - x).max(20.0);
        let s = (most / w as f32).min(self.em / 15.0 * 1.0).min(self.high as f32 * 0.9 / h as f32);
        let (w, h) = (w as f32 * s, h as f32 * s);
        let top = if here { row.high + self.em * 0.3 } else {
            row.above = h - row.text_high().min(h);
            0.0
        };
        row.high = top + h + self.em * 0.3;
        row.picture = Some((p, [x, top, w, h]));
    }

    /// `part`: which part of the line is shown.
    fn text(&mut self, d: &Doc, l: &Line, part: (usize, usize), f: Font, x: f32, near: Option<(usize, usize)>) -> Piece {
        let wide = (self.left + self.column - x).max(self.em * 4.0);
        let s = &d.text()[part.0..part.1];
        let spans = if l.kind.plain() || self.source { Vec::new() } else { notes_core::inline::spans(s, &|n| d.reference(n)) };
        let laid = self.gfx.lay(show(s, part.0, &spans, near), f, wide);
        Piece { x, wide, laid: laid.unwrap_or_else(|| self.none.clone()) }
    }

    /// How wide the columns of a table are: what they need, and when that is too much, the widest give way first.
    fn widths(&mut self, d: &Doc, first: usize) -> Rc<Vec<f32>> {
        if let Some(w) = self.tables.get(&first) { return w.clone() }
        let n = cells(d.line_text(first)).len().max(1);
        let mut need = vec![self.em * 2.0; n];
        let rows = d.lines()[first..].iter().take(400).take_while(|l| l.kind.table() && l.group == first).filter(|l| l.kind != Kind::TableRule);
        for l in rows {
            let s = &d.text()[l.body..l.tail];
            for (c, (a, z)) in cells(s).into_iter().enumerate().take(n) {
                // a very long cell is broken anyway
                let part = if z - a > 2000 { "" } else { &s[a..z] };
                if z - a > 2000 { need[c] = 100_000.0 }
                let spans = notes_core::inline::spans(part, &|n| d.reference(n));
                let f = Font { size: self.em, mono: false, bold: l.kind == Kind::TableHead, dim: false, side: 0 };
                if let Some(t) = self.gfx.lay(show(part, 0, &spans, None), f, 100_000.0) { need[c] = need[c].max(t.wide + 2.0) }
            }
        }
        let x = self.indent(&d.lines()[first]);
        let room = self.left + self.column - x - n as f32 * self.em * 1.2;
        let w = Rc::new(share(need, room.max(n as f32 * self.em * 2.0)));
        self.tables.insert(first, w.clone());
        w
    }

    fn table_row(&mut self, d: &Doc, i: usize, near: Option<(usize, usize)>) -> Row {
        let l = d.lines()[i];
        let (w, pad) = (self.widths(d, l.group), self.em * 0.6);
        let sides = d.lines().get(l.group + 1).and_then(|r| columns(d.text()[r.body..r.tail].trim())).unwrap_or_default();
        let at = cells(d.line_text(i));
        let mut x = self.indent(&l) + pad;
        let mut row = Row { above: self.em * 0.25, near: near.is_some(), ..Row::default() };
        for (c, wide) in w.iter().enumerate() {
            // a row may have fewer cells than the first one
            let Some(&(a, z)) = at.get(c) else { break };
            let side = match sides.get(c) { Some(Side::Middle) => 1, Some(Side::Right) => 2, _ => 0 };
            let f = Font { size: self.em, mono: false, bold: l.kind == Kind::TableHead, dim: false, side };
            let s = &d.text()[l.body + a..l.body + z];
            let spans = notes_core::inline::spans(s, &|n| d.reference(n));
            let laid = self.gfx.lay(show(s, l.body + a, &spans, near), f, *wide).unwrap_or_else(|| self.none.clone());
            row.pieces.push(Piece { x, wide: *wide, laid });
            x += wide + 2.0 * pad;
        }
        row.high = row.text_high().max(self.em) + self.em * 0.5;
        row
    }

    /// The lines of a table's grid: where its columns begin and where the last one ends.
    pub fn grid(&mut self, d: &Doc, i: usize) -> Vec<f32> {
        let l = d.lines()[i];
        let mut x = vec![self.indent(&l)];
        for w in self.widths(d, l.group).iter() { x.push(x[x.len() - 1] + w + self.em * 1.2) }
        x
    }
}

/// Shares `room` out: a column that needs less than its share leaves the rest to the others.
pub fn share(mut need: Vec<f32>, room: f32) -> Vec<f32> {
    if need.iter().sum::<f32>() <= room { return need }
    let mut order: Vec<usize> = (0..need.len()).collect();
    order.sort_by(|a, b| need[*a].total_cmp(&need[*b]));
    let mut left = room;
    for (k, i) in order.iter().enumerate() {
        need[*i] = need[*i].min(left / (order.len() - k) as f32);
        left -= need[*i];
    }
    need
}

#[cfg(test)]
mod tests {
    #[test]
    fn narrow_columns_keep_what_they_need() {
        assert_eq!(super::share(vec![10.0, 20.0], 100.0), [10.0, 20.0]);
        assert_eq!(super::share(vec![10.0, 500.0, 300.0], 110.0), [10.0, 50.0, 50.0]);
    }
}
