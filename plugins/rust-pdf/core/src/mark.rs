//! What is put on a page: marked text, writing, drawing, pictures and black bars. A mark is measured like the page it is on.
use crate::Rect;
use hayro::kurbo::{Affine, BezPath, Cap, Join, Point, Rect as KRect, Shape, Stroke};
use hayro::vello_cpu::peniko::{BlendMode, Compose, ImageAlphaType, ImageQuality, ImageSampler, Mix};
use hayro::vello_cpu::{Image, ImageSource, Pixmap, RenderContext, PixelMetadata, color::AlphaColor};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Colour that lets the text through.
    Highlight,
    /// A line drawn by hand, or a straight one.
    Pen,
    /// Letters, as their outlines: any script, without its font in the file.
    Text,
    Picture,
    /// What is under it is not in the saved file any more.
    Black,
}

/// Pixels of 0xAARRGGBB, not premultiplied.
#[derive(Debug, PartialEq)]
pub struct Picture { pub w: u16, pub h: u16, pub px: Vec<u32> }

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub kind: Kind,
    /// 0xRRGGBB.
    pub colour: u32,
    pub path: Arc<BezPath>,
    /// The width of the line; 0: the path is filled.
    pub width: f32,
    /// What was written, or the text under a highlight.
    pub note: String,
    pub picture: Option<Arc<Picture>>,
}

fn rects(all: &[Rect]) -> BezPath {
    let mut p = BezPath::new();
    all.iter().for_each(|r| p.extend(KRect::new(r.x0 as f64, r.y0 as f64, r.x1 as f64, r.y1 as f64).path_elements(0.1)));
    p
}

impl Mark {
    fn new(kind: Kind, colour: u32, path: BezPath) -> Mark {
        Mark { kind, colour, path: Arc::new(path), width: 0.0, note: String::new(), picture: None }
    }

    pub fn highlight(lines: &[Rect], colour: u32, text: String) -> Mark {
        Mark { note: text, ..Mark::new(Kind::Highlight, colour, rects(lines)) }
    }

    pub fn black(r: Rect) -> Mark {
        Mark::new(Kind::Black, 0, rects(&[r]))
    }

    pub fn pen(points: &[(f32, f32)], colour: u32, width: f32) -> Mark {
        let mut p = BezPath::new();
        let at = |p: &(f32, f32)| Point::new(p.0 as f64, p.1 as f64);
        if let Some(first) = points.first() {
            p.move_to(at(first));
        }
        // through the middles, with the points as handles: a smooth line
        for w in points.windows(2).skip(1) {
            p.quad_to(at(&w[0]), at(&w[0]).midpoint(at(&w[1])));
        }
        if let Some(last) = points.last() {
            p.line_to(at(last));
        }
        Mark { width, ..Mark::new(Kind::Pen, colour, p) }
    }

    pub fn text(outline: BezPath, colour: u32, text: String) -> Mark {
        Mark { note: text, ..Mark::new(Kind::Text, colour, outline) }
    }

    pub fn picture(r: Rect, picture: Arc<Picture>) -> Mark {
        Mark { picture: Some(picture), ..Mark::new(Kind::Picture, 0, rects(&[r])) }
    }

    /// The part of the page it covers.
    pub fn area(&self) -> Rect {
        let (b, w) = (self.path.bounding_box(), self.width / 2.0);
        Rect { x0: b.x0 as f32 - w, y0: b.y0 as f32 - w, x1: b.x1 as f32 + w, y1: b.y1 as f32 + w }
    }

    pub fn moved(&self, dx: f32, dy: f32) -> Mark {
        self.changed(Affine::translate((dx as f64, dy as f64)))
    }

    /// Fits it into another area.
    pub fn fitted(&self, to: Rect) -> Mark {
        let b = self.path.bounding_box();
        let (sx, sy) = (to.w() as f64 / b.width().max(0.1), to.h() as f64 / b.height().max(0.1));
        self.changed(Affine::translate((to.x0 as f64, to.y0 as f64)) * Affine::scale_non_uniform(sx, sy) * Affine::translate((-b.x0, -b.y0)))
    }

    fn changed(&self, by: Affine) -> Mark {
        Mark { path: Arc::new(by * (*self.path).clone()), ..self.clone() }
    }
}

/// `to` leads from the page to the pixels.
pub(crate) fn draw(ctx: &mut RenderContext, to: Affine, m: &Mark) {
    ctx.set_transform(to);
    let [_, r, g, b] = m.colour.to_be_bytes();
    ctx.set_paint(AlphaColor::from_rgb8(r, g, b));
    if m.kind == Kind::Highlight {
        ctx.set_blend_mode(BlendMode::new(Mix::Multiply, Compose::SrcOver));
    }
    if let Some(p) = &m.picture {
        let b = m.path.bounding_box();
        let mut px = Vec::with_capacity(p.px.len() * 4);
        p.px.iter().for_each(|p| { let [a, r, g, b] = p.to_be_bytes(); px.extend([r, g, b, a]) });
        if p.px.len() == p.w as usize * p.h as usize && !px.is_empty() {
            let image = Pixmap::from_parts(px, p.w, p.h, PixelMetadata::new(ImageAlphaType::Alpha, true));
            ctx.set_paint(Image { image: ImageSource::Pixmap(Arc::new(image)), sampler: ImageSampler::new().with_quality(ImageQuality::Medium) });
            ctx.set_paint_transform(Affine::translate((b.x0, b.y0)) * Affine::scale_non_uniform(b.width() / p.w as f64, b.height() / p.h as f64));
            ctx.fill_path(&m.path);
            ctx.reset_paint_transform();
        }
    } else if m.width > 0.0 {
        ctx.set_stroke(Stroke::new(m.width as f64).with_caps(Cap::Round).with_join(Join::Round));
        ctx.stroke_path(&m.path);
    } else {
        ctx.fill_path(&m.path);
    }
    ctx.set_blend_mode(BlendMode::default());
    ctx.reset_transform();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_move_and_grow() {
        let r = Rect::new(10.0, 20.0, 30.0, 60.0);
        let m = Mark::black(r);
        assert_eq!((m.area(), m.moved(5.0, -5.0).area()), (r, r.moved(5.0, -5.0)));
        let to = Rect::new(0.0, 0.0, 100.0, 10.0);
        assert_eq!(m.fitted(to).area(), to);
        let p = Mark::pen(&[(0.0, 0.0), (10.0, 0.0), (20.0, 10.0)], 0xFF, 2.0);
        assert_eq!(p.area(), Rect::new(-1.0, -1.0, 21.0, 11.0));
        assert_eq!(Mark::pen(&[(5.0, 5.0)], 0, 2.0).area(), Rect::new(4.0, 4.0, 6.0, 6.0));
    }
}
