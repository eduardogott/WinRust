//! The letters of a page and where they stand: what is selected, copied, searched and marked.
use crate::{File, Rect, file::guarded};
use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache, InterpreterSettings, RenderContent, SoftMask, TransformExt, interpret_page,
};
use hayro::kurbo::{Affine, BezPath, Point, Rect as KRect};

/// Letters of one page at most.
const MOST: usize = 2_000_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter { pub c: char, pub at: Rect }

/// In the order of the file, which is the order of reading in all but the strangest ones. Spaces and line ends that the file
/// leaves to the eye are put in; they have the place they stand for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text { pub letters: Vec<Letter> }

#[derive(Default)]
struct Reader { out: Vec<Letter>, last: Option<Last> }

/// Where the last letter ended: its end on the base line, the direction of writing and its height.
struct Last { end: Point, dir: (f64, f64), size: f64 }

impl Reader {
    fn letter(&mut self, s: &str, to: Affine, width: f64) {
        // the letter in thousandths of its size: from the base line up and down
        let c = to.as_coeffs();
        let (along, up) = (c[0].hypot(c[1]), c[2].hypot(c[3]));
        let size = up * 1000.0;
        if !size.is_finite() || !along.is_finite() || size < 0.01 || self.out.len() > MOST {
            return;
        }
        let dir = (c[0] / along.max(1e-9), c[1] / along.max(1e-9));
        let start = to * Point::new(0.0, 0.0);
        let end = to * Point::new(width, 0.0);
        self.gap(start, dir, size);
        let n = s.chars().count().max(1) as f64;
        for (i, ch) in s.chars().enumerate() {
            let ch = if ch.is_control() || ch == '\u{A0}' { ' ' } else { ch };
            let b = to.transform_rect_bbox(KRect::new(width * i as f64 / n, -220.0, width * (i + 1) as f64 / n, 780.0));
            self.out.push(Letter { c: ch, at: Rect::new(b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32) });
        }
        self.last = Some(Last { end, dir, size });
    }

    /// A line end or a space, when the new letter stands apart from the last one.
    fn gap(&mut self, start: Point, dir: (f64, f64), size: f64) {
        let (Some(l), Some(before)) = (&self.last, self.out.last().copied()) else { return };
        let (dx, dy) = (start.x - l.end.x, start.y - l.end.y);
        let along = dx * l.dir.0 + dy * l.dir.1;
        let across = (dx * l.dir.1 - dy * l.dir.0).abs();
        let high = l.size.max(size);
        let same = l.dir.0 * dir.0 + l.dir.1 * dir.1 > 0.9;
        let c = if !same || across > high * 0.5 || along < -high * 1.5 {
            '\n'
        } else if along > l.size.min(size) * 0.18 && before.c != ' ' {
            ' '
        } else {
            return;
        };
        let r = before.at;
        self.out.push(Letter { c, at: Rect { x0: r.x1, x1: r.x1, ..r } });
    }
}

impl<'a> Device<'a> for Reader {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for g in run.glyphs() {
            let width = match &**g {
                Glyph::Outline(o) => o.advance_width(),
                Glyph::Type3(t) => t.advance_width(),
            };
            let to = props.transform * g.transform();
            match g.as_unicode() {
                Some(BfString::Char(c)) => self.letter(c.encode_utf8(&mut [0; 4]), to, width.unwrap_or(500.0) as f64),
                Some(BfString::String(s)) => self.letter(&s, to, width.unwrap_or(500.0) as f64),
                None => self.letter("\u{FFFD}", to, width.unwrap_or(500.0) as f64),
            }
        }
    }
}

/// The text of a page; empty when it has none or cannot be read.
pub fn read(file: &File, page: usize) -> Text {
    guarded(|| {
        let p = file.pdf.pages().get(page)?;
        let settings = InterpreterSettings { render_content: RenderContent::PAGE, ..Default::default() };
        let (w, h) = p.render_dimensions();
        let cache = InterpreterCache::new();
        let mut ctx = Context::new(p.initial_transform(true).to_kurbo(), KRect::new(0.0, 0.0, w as f64, h as f64), &cache, p.xref(), settings);
        let mut r = Reader::default();
        interpret_page(p, &mut ctx, &mut r);
        Some(Text { letters: r.out })
    })
    .flatten()
    .unwrap_or_default()
}

impl Text {
    /// The gap between two letters that is nearest to a point: 0 is before the first one.
    pub fn place(&self, x: f32, y: f32) -> usize {
        // the line first: half a line off matters more than a word to the side
        let best = self.letters.iter().enumerate().filter(|(_, l)| l.c != '\n' && l.at.w() > 0.0).min_by(|a, b| {
            let d = |r: &Rect| { let (dx, dy) = r.distance(x, y); dx + dy * 8.0 };
            d(&a.1.at).total_cmp(&d(&b.1.at))
        });
        best.map_or(0, |(i, l)| i + (x > (l.at.x0 + l.at.x1) / 2.0) as usize)
    }

    /// Whether a letter stands there.
    pub fn over(&self, x: f32, y: f32) -> bool {
        self.letters.iter().any(|l| l.at.has(x, y))
    }

    pub fn string(&self, from: usize, to: usize) -> String {
        let (from, to) = (from.min(to).min(self.letters.len()), from.max(to).min(self.letters.len()));
        self.letters[from..to].iter().map(|l| l.c).collect()
    }

    /// One rectangle for each line of the letters from..to.
    pub fn rects(&self, from: usize, to: usize) -> Vec<Rect> {
        let (from, to) = (from.min(to).min(self.letters.len()), from.max(to).min(self.letters.len()));
        let mut out: Vec<Rect> = Vec::new();
        let mut fresh = true;
        for l in &self.letters[from..to] {
            if l.c == '\n' {
                fresh = true;
            } else if fresh || out.is_empty() {
                out.push(l.at);
                fresh = false;
            } else if let Some(r) = out.last_mut() {
                *r = r.with(l.at);
            }
        }
        out.retain(|r| r.w() > 0.0 && r.h() > 0.0);
        out
    }

    /// The word around a place, as a double click takes it.
    pub fn word(&self, at: usize) -> (usize, usize) {
        let kind = |i: usize| self.letters.get(i).map(|l| if l.c.is_alphanumeric() || l.c == '_' { 1 } else if l.c.is_whitespace() { 2 } else { 3 });
        // at the end of a word that word is meant
        let at = if at > 0 && kind(at) != Some(1) && kind(at - 1) == Some(1) { at - 1 } else { at.min(self.letters.len().saturating_sub(1)) };
        let Some(k) = kind(at) else { return (0, 0) };
        let (mut a, mut b) = (at, at + 1);
        while a > 0 && kind(a - 1) == Some(k) {
            a -= 1;
        }
        while kind(b) == Some(k) {
            b += 1;
        }
        (a, b)
    }

    /// The line around a place, as a third click takes it.
    pub fn line(&self, at: usize) -> (usize, usize) {
        let at = at.min(self.letters.len());
        let a = self.letters[..at].iter().rposition(|l| l.c == '\n').map_or(0, |i| i + 1);
        let b = self.letters[at..].iter().position(|l| l.c == '\n').map_or(self.letters.len(), |i| at + i);
        (a, b)
    }
}

#[cfg(test)]
pub(crate) mod tests;
