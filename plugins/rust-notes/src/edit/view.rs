//! Which part of the text is seen. The line at the top and how much of it is above the edge are what counts: heights of
//! lines that were never seen are guesses, and a better guess must not move what is on the screen.
use super::gfx::{Font, Gfx, LINE, Laid};
use super::pictures::Pictures;
use super::rows::{Row, size};
use notes_core::doc::Doc;
use notes_core::lines::{Kind, Line, Mark};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::rc::Rc;
use winrust_gui::gui::px;

const WIDEST: f32 = 50.0; // em
/// Letters at 100 %, in 96 dpi pixels.
const LETTERS: f32 = 15.5;

pub struct View {
    pub gfx: Gfx,
    pub none: Rc<Laid>,
    pub pictures: Pictures,
    /// Where the pictures of the page are looked for.
    pub base: Option<PathBuf>,
    pub wide: i32,
    pub high: i32,
    pub zoom: f32,
    pub source: bool,
    /// The size of the letters, the left edge of the text and how wide it is.
    pub em: f32,
    pub left: f32,
    pub column: f32,
    pub top: (usize, f32),
    heights: Vec<f32>,
    known: HashMap<u64, f32>,
    made_for: (u64, u32, u32, bool),
    pub tables: HashMap<usize, Rc<Vec<f32>>>,
    /// While the mouse selects, marks stay as they were: letters would run away under it.
    pub still: Option<Option<(usize, usize)>>,
    /// The column that up and down keep to.
    pub goal: Option<f32>,
    pub hits: Vec<(usize, usize)>,
    pub hit: usize,
}

pub fn dpi() -> f32 {
    px(960) as f32 / 960.0
}

impl View {
    pub fn new() -> Option<View> {
        let mut gfx = Gfx::new().ok()?;
        let none = gfx.words("", Font { size: 10.0, mono: false, bold: false, dim: false, side: 0 })?;
        Some(View {
            gfx, none, pictures: Pictures::default(), base: None, wide: 0, high: 0, zoom: 1.0, source: false, em: LETTERS, left: 0.0, column: 100.0, top: (0, 0.0),
            heights: Vec::new(), known: HashMap::new(), made_for: (u64::MAX, 0, 0, false), tables: HashMap::new(), still: None, goal: None, hits: Vec::new(), hit: 0,
        })
    }

    /// Another text: from its beginning.
    pub fn other(&mut self) {
        (self.top, self.goal, self.still) = ((0, 0.0), None, None);
        self.made_for.0 = u64::MAX;
        self.hits.clear();
    }

    /// Everything is measured again: another look, or a picture has come.
    pub fn again(&mut self) {
        self.made_for.0 = u64::MAX;
        self.known.clear();
    }

    /// The part of the text whose marks are shown: the caret, or a selection within one line.
    pub fn near(&self, d: &Doc) -> Option<(usize, usize)> {
        if let Some(s) = self.still { return s }
        let (a, z) = d.selection();
        (d.line_of(a) == d.line_of(z)).then_some((a, z))
    }

    fn key(&self, d: &Doc, l: &Line) -> u64 {
        let mut h = DefaultHasher::new();
        d.text()[l.at..l.end].hash(&mut h);
        (l.kind, l.quote, l.depth, matches!(l.mark, Mark::None)).hash(&mut h);
        h.finish()
    }

    fn guess(&self, l: &Line) -> f32 {
        let line = (self.em * size(l.kind) * LINE).round();
        if !self.source {
            match l.kind {
                Kind::Under | Kind::TableRule => return 0.0,
                Kind::Blank => return (self.em * 0.6 * LINE).round(),
                Kind::Head(_) => return line + self.em * 0.8,
                _ => {}
            }
        }
        let room = (self.left + self.column - self.indent(l)).max(self.em * 4.0);
        line * (((l.end - l.at) as f32 * self.em * 0.5) / room).ceil().max(1.0)
    }

    /// Brings what depends on the text and the window up to date. Before anything is measured.
    pub fn ready(&mut self, d: &Doc) {
        let now = (d.rev(), self.wide as u32, self.zoom.to_bits(), d.source);
        if now == self.made_for && self.heights.len() == d.lines().len() { return }
        if (now.1, now.2, now.3) != (self.made_for.1, self.made_for.2, self.made_for.3) || self.known.len() > 300_000 { self.known.clear() }
        self.made_for = now;
        self.source = d.source;
        self.em = LETTERS * dpi() * self.zoom;
        let edge = (24.0 * dpi()).min(self.wide as f32 * 0.06);
        self.column = (self.wide as f32 - 2.0 * edge).min(self.em * if self.source { WIDEST * 1.3 } else { WIDEST }).max(60.0);
        self.left = ((self.wide as f32 - self.column) / 2.0).round();
        self.tables.clear();
        self.heights = d.lines().iter().map(|l| self.known.get(&self.key(d, l)).copied().unwrap_or_else(|| self.guess(l))).collect();
        self.top.0 = self.top.0.min(self.heights.len() - 1);
    }

    /// A row, its height noted.
    pub fn measured(&mut self, d: &Doc, i: usize) -> Row {
        let r = self.row(d, i);
        self.heights[i] = r.high;
        if !r.near { self.known.insert(self.key(d, &d.lines()[i]), r.high); }
        r
    }

    /// The rows on the screen, each with its line and its upper edge.
    pub fn seen(&mut self, d: &Doc) -> Vec<(usize, f32, Row)> {
        self.ready(d);
        let (mut y, mut out) = (-self.top.1 + self.head(self.top.0), Vec::new());
        for i in self.top.0..d.lines().len() {
            if y > self.high as f32 { break }
            let r = self.measured(d, i);
            let h = r.high;
            out.push((i, y, r));
            y += h;
        }
        out
    }

    /// The empty strip above the first line.
    fn head(&self, i: usize) -> f32 {
        if i == 0 { (self.em * 1.2).round() } else { 0.0 }
    }

    /// (the whole height, how far down the view is), for the scroll bar.
    pub fn whole(&self) -> (f32, f32) {
        let above: f32 = self.heights[..self.top.0].iter().sum();
        let all: f32 = self.heights.iter().sum::<f32>() + self.head(0) + self.high as f32 * 0.3;
        (all, above + self.top.1 + if self.top.0 > 0 { self.head(0) } else { 0.0 })
    }

    /// Not above the first line, and not so far down that the page is gone.
    fn settle(&mut self, d: &Doc) {
        if self.top.0 == 0 { self.top.1 = self.top.1.max(0.0) }
        let below: f32 = self.heights[self.top.0..].iter().take(4000).sum::<f32>() - self.top.1;
        if below > self.high as f32 * 2.0 { return }
        let mut room = self.high as f32 * 0.7;
        for i in (0..d.lines().len()).rev() {
            let h = self.measured(d, i).high + self.head(i);
            if h >= room {
                if (i, h - room) < self.top { self.top = (i, h - room) }
                return;
            }
            room -= h;
        }
        self.top = (0, 0.0);
    }

    pub fn scroll(&mut self, d: &Doc, by: f32) {
        self.ready(d);
        if by.abs() > self.high as f32 * 4.0 { return self.scroll_to(d, self.whole().1 + by) }
        self.top.1 += by;
        while self.top.1 < 0.0 && self.top.0 > 0 {
            self.top.0 -= 1;
            self.top.1 += self.measured(d, self.top.0).high + self.head(self.top.0);
        }
        while self.top.0 + 1 < self.heights.len() {
            let h = self.measured(d, self.top.0).high + self.head(self.top.0);
            if self.top.1 < h { break }
            self.top = (self.top.0 + 1, self.top.1 - h);
        }
        self.settle(d);
    }

    /// To a height given by the scroll bar.
    pub fn scroll_to(&mut self, d: &Doc, y: f32) {
        self.ready(d);
        let mut y = y.max(0.0);
        let mut at = self.heights.len() - 1;
        for (i, h) in self.heights.iter().enumerate() {
            let h = h + self.head(i);
            if y < h { at = i; break }
            y -= h;
        }
        self.top = (at, y);
        self.settle(d);
    }

    /// The caret: left, top and height in the view. None while its line is not on the screen.
    pub fn caret(&mut self, d: &Doc) -> Option<(f32, f32, f32)> {
        let i = d.line_of(d.caret);
        self.seen(d).into_iter().find(|r| r.0 == i).and_then(|(_, y, r)| caret_in(&r, d.caret).map(|(x, t, h)| (x, y + t, h)))
    }

    /// Scrolls just so far that the caret is seen; from far away it comes to the upper third.
    pub fn follow(&mut self, d: &Doc) {
        self.ready(d);
        let edge = self.em * 1.5;
        let Some((_, y, h)) = self.caret(d) else {
            let i = d.line_of(d.caret);
            let above = i + 1 == self.top.0;
            self.top = (i, 0.0);
            let c = self.caret(d).map_or(0.0, |c| c.1);
            return self.scroll(d, c - if above { edge } else { self.high as f32 / 3.0 });
        };
        let (y, z, high) = (y - edge, y + h + edge, self.high as f32);
        if y < 0.0 { self.scroll(d, y) } else if z > high { self.scroll(d, (z - high).min(y)) }
    }
}

/// The caret in a row: left, top, height.
pub fn caret_in(r: &Row, at: usize) -> Option<(f32, f32, f32)> {
    let p = r.piece(at)?;
    let (x, y) = p.laid.caret(p.laid.shown.unit(at));
    Some((p.x + x, r.above + y, p.laid.line))
}
