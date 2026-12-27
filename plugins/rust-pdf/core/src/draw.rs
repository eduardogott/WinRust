//! Pages as pixels. Only the part that is asked for is drawn, so a page can be enlarged without end.
use crate::{File, Turn, file::guarded, mark::{self, Mark}};
use hayro::hayro_interpret::{InterpreterSettings, TransformExt};
use hayro::kurbo::Affine;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit, color::palette::css::WHITE};
use hayro::{RenderCache, RenderSettings, render_into};

/// A picture of 0xFFRRGGBB pixels, rows from the top.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Image { pub w: i32, pub h: i32, pub px: Vec<u32> }

/// Which part of a page is wanted: `scale` pixels for a point, and there the rectangle of `w` x `h` pixels at `x`, `y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View { pub page: usize, pub turn: Turn, pub scale: f32, pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

/// Pixels of one picture at most.
pub const MOST: i64 = 64 << 20;

impl View {
    /// The whole page.
    pub fn whole(file: &File, page: usize, turn: Turn, scale: f32) -> Option<View> {
        let (w, h) = turn.size(*file.sizes.get(page)?);
        Some(View { page, turn, scale, x: 0, y: 0, w: ((w * scale).round() as i32).max(1), h: ((h * scale).round() as i32).max(1) })
    }

    /// The whole page with its longer side so many pixels long.
    pub fn fitted(file: &File, page: usize, turn: Turn, side: i32) -> Option<View> {
        let (w, h) = *file.sizes.get(page)?;
        View::whole(file, page, turn, side as f32 / w.max(h))
    }
}

/// White paper with the page on it and the marks over it. None: no such page, too large a picture, or a page that cannot be drawn.
pub fn draw<'a>(file: &'a File, cache: &RenderCache<'a>, settings: &InterpreterSettings, v: View, marks: &[Mark]) -> Option<Image> {
    let (w, h) = (u16::try_from(v.w).ok().filter(|w| *w > 0)?, u16::try_from(v.h).ok().filter(|h| *h > 0)?);
    if w as i64 * h as i64 > MOST || !v.scale.is_finite() || v.scale <= 0.0 {
        return None;
    }
    guarded(|| {
        let page = file.pdf.pages().get(v.page)?;
        let (pw, ph) = page.render_dimensions();
        let (pw, ph) = (pw as f64, ph as f64);
        let turn = match v.turn.quarters() {
            1 => Affine::new([0.0, 1.0, -1.0, 0.0, ph, 0.0]),
            2 => Affine::new([-1.0, 0.0, 0.0, -1.0, pw, ph]),
            3 => Affine::new([0.0, -1.0, 1.0, 0.0, 0.0, pw]),
            _ => Affine::IDENTITY,
        };
        let to = Affine::translate((-v.x as f64, -v.y as f64)) * Affine::scale(v.scale as f64) * turn;
        let mut ctx = RenderContext::new(w, h);
        render_into(page, cache, settings, &RenderSettings::default(), &mut ctx, to * page.initial_transform(true).to_kurbo());
        marks.iter().for_each(|m| mark::draw(&mut ctx, to, m));
        ctx.flush();
        let mut out = Pixmap::new(w, h);
        ctx.render_with(&mut out, &mut Resources::default(), RasterizerSettings { target_init: TargetInit::Clear(WHITE), ..Default::default() });
        // the paper is opaque, so nothing of the alpha is left to undo
        let px = out.data().iter().map(|p| 0xFF00_0000 | (p.r as u32) << 16 | (p.g as u32) << 8 | p.b as u32).collect();
        Some(Image { w: v.w, h: v.h, px })
    })?
}

/// One picture of a page as it is in the document, for paper and for reading its letters: `scale` pixels for a point.
pub fn once(s: &crate::write::Sheet, scale: f32) -> Option<Image> {
    let v = View::whole(&s.file, s.page, s.turn, scale)?;
    draw(&s.file, &RenderCache::new(), &InterpreterSettings::default(), v, &s.marks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tests::sample;
    use std::sync::Arc;

    fn dark(i: &Image) -> Vec<(i32, i32)> {
        i.px.iter().enumerate().filter(|(_, p)| **p & 0xFF < 100).map(|(n, _)| (n as i32 % i.w, n as i32 / i.w)).collect()
    }

    #[test]
    fn a_part_is_what_the_whole_has_there() {
        let f = File::new(Arc::new(sample(&["Hello world"])), "").unwrap();
        let (cache, set) = (RenderCache::new(), InterpreterSettings::default());
        for q in 0..4 {
            let v = View::whole(&f, 0, Turn::new(q), 2.0).unwrap();
            let all = draw(&f, &cache, &set, v, &[]).unwrap();
            let ink = dark(&all);
            assert!(ink.len() > 50, "{q}");
            let (x, y) = (ink.iter().map(|p| p.0).min().unwrap() - 3, ink.iter().map(|p| p.1).min().unwrap() - 3);
            let part = draw(&f, &cache, &set, View { x, y, w: 60, h: 40, ..v }, &[]).unwrap();
            let same = (0..40).flat_map(|r| (0..60).map(move |c| (r, c))).filter(|(r, c)| {
                let (a, b) = (part.px[(r * 60 + c) as usize] & 0xFF, all.px[((y + r) * all.w + x + c) as usize] & 0xFF);
                a.abs_diff(b) < 40
            }).count();
            assert!(same > 2350, "{q}: {same}");
        }
    }

    #[test]
    fn impossible_views_are_refused() {
        let f = File::new(Arc::new(sample(&["x"])), "").unwrap();
        let (cache, set) = (RenderCache::new(), InterpreterSettings::default());
        let v = View::whole(&f, 0, Turn::default(), 1.0).unwrap();
        for bad in [View { page: 9, ..v }, View { w: 0, ..v }, View { w: 70_000, ..v }, View { w: 60_000, h: 60_000, ..v }, View { scale: f32::NAN, ..v }, View { scale: 0.0, ..v }] {
            assert_eq!(draw(&f, &cache, &set, bad, &[]), None);
        }
        assert!(View::fitted(&f, 0, Turn::new(1), 200).is_some_and(|v| v.w == 200 && v.h < 200));
    }
}
