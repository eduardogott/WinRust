//! Direct2D and DirectWrite: letters, boxes and pictures on the window's back buffer.
use notes_core::shown::{BRIGHT, CODE, EMPH, FAINT, LINK, STRIKE, STRONG, Shown};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC;
use windows::core::{HSTRING, Result};
use windows_numerics::Vector2;
use winrust_common::style::{Pal, pal, style};
use winrust_gui::anim::mix;

/// How a whole piece of text is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Font { pub size: f32, pub mono: bool, pub bold: bool, pub dim: bool, pub side: u8 }

pub struct Laid {
    layout: IDWriteTextLayout,
    pub shown: Shown,
    pub wide: f32,
    pub high: f32,
    pub line: f32,
}

/// Letters in a height of `LINE` times their size.
pub const LINE: f32 = 1.55;
/// Layouts that are kept: some screens full.
const KEPT: usize = 1500;

pub struct Gfx {
    target: ID2D1DCRenderTarget,
    dw: IDWriteFactory,
    brushes: HashMap<u32, ID2D1SolidColorBrush>,
    laid: HashMap<u64, Rc<Laid>>,
    face: HSTRING,
    mono: HSTRING,
    pub pal: Pal,
}

fn colour(c: u32) -> D2D1_COLOR_F {
    let part = |n: u32| ((c >> n) & 0xFF) as f32 / 255.0;
    D2D1_COLOR_F { r: part(0), g: part(8), b: part(16), a: 1.0 }
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

impl Gfx {
    pub fn new() -> Result<Gfx> {
        unsafe {
            let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let how = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, // as in winrust-common: the picture ends in a GDI bitmap
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let target = f.CreateDCRenderTarget(&how)?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut all = None;
            dw.GetSystemFontCollection(&mut all, false)?;
            let has = |n: &str| all.as_ref().is_some_and(|c| {
                let (mut i, mut yes) = (0, false.into());
                c.FindFamilyName(&HSTRING::from(n), &mut i, &mut yes).is_ok() && yes.as_bool()
            });
            let mono = ["Cascadia Mono", "Consolas"].into_iter().find(|n| has(n)).unwrap_or("Courier New");
            Ok(Gfx { target, dw, brushes: HashMap::new(), laid: HashMap::new(), face: winrust_gui::theme::ui_face().into(), mono: mono.into(), pal: *pal() })
        }
    }

    /// After the style has changed.
    pub fn new_look(&mut self) {
        self.face = winrust_gui::theme::ui_face().into();
        self.pal = *pal();
        self.laid.clear();
    }

    fn brush(&mut self, c: u32) -> Option<ID2D1SolidColorBrush> {
        if !self.brushes.contains_key(&c) {
            let b = unsafe { self.target.CreateSolidColorBrush(&colour(c), None) }.ok()?;
            self.brushes.insert(c, b);
        }
        self.brushes.get(&c).cloned()
    }

    /// What is drawn within `f` comes to `r` of the back buffer.
    pub fn frame(&mut self, dc: HDC, r: RECT, f: impl FnOnce(&mut Gfx)) {
        unsafe {
            if self.target.BindDC(dc, &r).is_err() { return }
            self.target.BeginDraw();
            self.target.Clear(Some(&colour(self.pal.bg)));
            f(self);
            if self.target.EndDraw(None, None).is_err() {
                // the target is gone: colours belong to it
                self.brushes.clear();
                self.laid.clear();
            }
        }
    }

    pub fn fill(&mut self, r: D2D_RECT_F, c: u32) {
        if let Some(b) = self.brush(c) { unsafe { self.target.FillRectangle(&r, &b) } }
    }

    pub fn round(&mut self, r: D2D_RECT_F, radius: f32, c: u32, line: Option<u32>) {
        let radius = if style().square() { 0.0 } else { radius };
        let (Some(b), line) = (self.brush(c), line.and_then(|l| self.brush(l))) else { return };
        let q = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
        unsafe {
            self.target.FillRoundedRectangle(&q, &b);
            if let Some(l) = line { self.target.DrawRoundedRectangle(&q, &l, 1.0, None) }
        }
    }

    pub fn dot(&mut self, x: f32, y: f32, radius: f32, c: u32, full: bool) {
        let Some(b) = self.brush(c) else { return };
        let e = D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius };
        unsafe { if full { self.target.FillEllipse(&e, &b) } else { self.target.DrawEllipse(&e, &b, (radius * 0.4).max(1.0), None) } }
    }

    pub fn stroke(&mut self, from: (f32, f32), to: (f32, f32), wide: f32, c: u32) {
        let Some(b) = self.brush(c) else { return };
        unsafe { self.target.DrawLine(Vector2 { X: from.0, Y: from.1 }, Vector2 { X: to.0, Y: to.1 }, &b, wide, None) }
    }

    /// `px`: BGRA from the top row down, already multiplied with its alpha.
    pub fn bitmap(&self, px: &[u8], w: u32, h: u32) -> Option<ID2D1Bitmap> {
        let how = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
        if px.len() < w as usize * h as usize * 4 { return None }
        unsafe { self.target.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr().cast()), w * 4, &how) }.ok()
    }

    pub fn picture(&mut self, b: &ID2D1Bitmap, to: D2D_RECT_F) {
        unsafe { self.target.DrawBitmap(b, Some(&to), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) }
    }

    pub fn text(&mut self, l: &Laid, x: f32, y: f32, dim: bool) {
        // only code has a ground of its own, and what is marked
        for (look, c) in [(CODE, mix(self.pal.bg, self.pal.text, 0.09)), (BRIGHT, bright(&self.pal))] {
            for r in l.shown.runs.iter().filter(|r| r.look & look != 0) {
                for q in l.boxes(r.from, r.to) {
                    self.round(rect(x + q.0 - 1.0, y + q.1 + l.line * 0.1, q.2 + 2.0, q.3 - l.line * 0.2), 3.0, c, None);
                }
            }
        }
        let c = if dim { self.pal.dim } else { self.pal.text };
        if let Some(b) = self.brush(c) { unsafe { self.target.DrawTextLayout(Vector2 { X: x, Y: y }, &l.layout, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) } }
    }

    /// A few words on one line.
    pub fn words(&mut self, s: &str, f: Font) -> Option<Rc<Laid>> {
        let text: Vec<u16> = s.encode_utf16().collect();
        self.lay(Shown { from: vec![0; text.len() + 1], text, runs: Vec::new() }, f, 100_000.0)
    }

    pub fn lay(&mut self, shown: Shown, f: Font, wide: f32) -> Option<Rc<Laid>> {
        let mut h = DefaultHasher::new();
        (&shown.text, f.size.to_bits(), f.mono, f.bold, f.dim, f.side, wide.to_bits()).hash(&mut h);
        shown.runs.iter().for_each(|r| (r.from, r.to, r.look).hash(&mut h));
        let key = h.finish();
        if let Some(l) = self.laid.get(&key) {
            // the same words may stand elsewhere: only the places are others
            if l.shown.from == shown.from { return Some(l.clone()) }
            let l = Rc::new(Laid { layout: l.layout.clone(), shown, ..**l });
            self.laid.insert(key, l.clone());
            return Some(l);
        }
        let l = Rc::new(self.make(shown, f, wide.max(20.0)).ok()?);
        if self.laid.len() >= KEPT { self.laid.clear() }
        self.laid.insert(key, l.clone());
        Some(l)
    }

    fn make(&mut self, shown: Shown, f: Font, wide: f32) -> Result<Laid> {
        let line = (f.size * LINE).round();
        unsafe {
            let weight = if f.bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
            let form = self.dw.CreateTextFormat(if f.mono { &self.mono } else { &self.face }, None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, f.size, windows::core::w!(""))?;
            form.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, (line * 0.72).round())?;
            form.SetTextAlignment(match f.side { 1 => DWRITE_TEXT_ALIGNMENT_CENTER, 2 => DWRITE_TEXT_ALIGNMENT_TRAILING, _ => DWRITE_TEXT_ALIGNMENT_LEADING })?;
            form.SetIncrementalTabStop(f.size * if f.mono { 2.2 } else { 2.0 })?;
            let layout = self.dw.CreateTextLayout(&shown.text, &form, wide, 1.0)?;
            for r in &shown.runs {
                let at = DWRITE_TEXT_RANGE { startPosition: r.from, length: r.to - r.from };
                if r.look & STRONG != 0 { layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, at)? }
                if r.look & EMPH != 0 { layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, at)? }
                if r.look & STRIKE != 0 { layout.SetStrikethrough(true, at)? }
                if r.look & CODE != 0 {
                    layout.SetFontFamilyName(&self.mono, at)?;
                    layout.SetFontSize(f.size * 0.92, at)?;
                }
                if r.look & (LINK | FAINT) != 0 {
                    let c = if r.look & FAINT != 0 { mix(self.pal.bg, self.pal.dim, 0.8) } else { self.pal.accent };
                    if let Some(b) = self.brush(c) { layout.SetDrawingEffect(&b, at)? }
                }
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut m)?;
            Ok(Laid { layout, shown, wide: m.widthIncludingTrailingWhitespace, high: m.lineCount.max(1) as f32 * line, line })
        }
    }
}

pub fn bright(p: &Pal) -> u32 {
    mix(p.bg, winrust_common::style::rgb(255, 208, 0), if style().light() { 0.5 } else { 0.35 })
}

impl Laid {
    /// Boxes behind the units `a..z`: (x, y, width, height).
    pub fn boxes(&self, a: u32, z: u32) -> Vec<(f32, f32, f32, f32)> {
        if a >= z { return Vec::new() }
        let mut v = vec![DWRITE_HIT_TEST_METRICS::default(); 8];
        let mut n = 0;
        unsafe {
            if self.layout.HitTestTextRange(a, z - a, 0.0, 0.0, Some(&mut v), &mut n).is_err() {
                v = vec![DWRITE_HIT_TEST_METRICS::default(); n as usize];
                if self.layout.HitTestTextRange(a, z - a, 0.0, 0.0, Some(&mut v), &mut n).is_err() { return Vec::new() }
            }
        }
        v.truncate(n as usize);
        v.into_iter().map(|m| (m.left, m.top, m.width, m.height)).collect()
    }

    /// Where the caret stands before a unit: x and the top of its line.
    pub fn caret(&self, unit: u32) -> (f32, f32) {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        // at the end of the text it stands after the last letter
        let (unit, after) = if unit > 0 && unit as usize >= self.shown.text.len() { (unit - 1, true) } else { (unit, false) };
        _ = unsafe { self.layout.HitTestTextPosition(unit, after, &mut x, &mut y, &mut m) };
        (x, (y / self.line).floor().max(0.0) * self.line)
    }

    /// The unit whose left side is nearest.
    pub fn at(&self, x: f32, y: f32) -> u32 {
        let (mut after, mut inside, mut m) = (false.into(), false.into(), DWRITE_HIT_TEST_METRICS::default());
        _ = unsafe { self.layout.HitTestPoint(x, y.clamp(0.0, self.high - 1.0), &mut after, &mut inside, &mut m) };
        (m.textPosition + if after.as_bool() { m.length } else { 0 }).min(self.shown.text.len() as u32)
    }

    pub fn place(&self, x: f32, y: f32) -> usize {
        self.shown.place(self.at(x, y))
    }
}
