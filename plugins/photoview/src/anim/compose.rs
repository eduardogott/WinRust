//! Puts the frames of an animation together: a GIF frame is only the part that changed, laid over what the ones before
//! it left. One canvas is kept, never the finished frames, so a long GIF costs no more memory than a short one.

/// A part of the picture; for `Patch` it may hang over any side of the canvas.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Area { pub(crate) x: i32, pub(crate) y: i32, pub(crate) w: i32, pub(crate) h: i32 }

/// What happens to a frame before the next one is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum After { Keep, Clear, Restore }

/// GIF's disposal method. 4 is written by some old encoders that mean 3, and browsers read it so.
pub(crate) fn after(disposal: u16) -> After {
    match disposal {
        2 => After::Clear,
        3 | 4 => After::Restore,
        _ => After::Keep,
    }
}

/// Browsers show a frame with 10 ms or less for 100 ms: old encoders wrote 0 for "at some speed", not for "at once".
pub(crate) fn delay_ms(ms: u32) -> u32 {
    if ms <= 10 { 100 } else { ms }
}

/// How often a GIF starts again: without the loop block it plays once, 0 is for ever, and N is N more times (as browsers do).
pub(crate) fn gif_repeats(looped: Option<u16>) -> Option<u32> {
    match looped {
        None => Some(0),
        Some(0) => None,
        Some(n) => Some(n as u32),
    }
}

/// WebP counts the plays, not the repeats.
pub(crate) fn webp_repeats(plays: Option<u16>) -> Option<u32> {
    plays.filter(|&n| n > 0).map(|n| n as u32 - 1)
}

/// The size of the canvas: the logical screen, or the first frame when that is bigger (as browsers do).
pub(crate) fn canvas_size(screen: (i32, i32), first: Area) -> (i32, i32) {
    (screen.0.max(first.x.saturating_add(first.w)), screen.1.max(first.y.saturating_add(first.h)))
}

/// The part of `a` inside a canvas of `w` x `h`, in canvas coordinates.
pub(crate) fn visible(a: Area, w: i32, h: i32) -> Option<Area> {
    let (x0, y0) = (a.x.clamp(0, w), a.y.clamp(0, h));
    let (x1, y1) = (a.x.saturating_add(a.w).clamp(0, w), a.y.saturating_add(a.h).clamp(0, h));
    (x0 < x1 && y0 < y1).then_some(Area { x: x0, y: y0, w: x1 - x0, h: y1 - y0 })
}

/// The picture so far, premultiplied BGRA, transparent where nothing was drawn yet.
pub(crate) struct Canvas {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) px: Vec<u8>,
    last: Option<(Area, After)>,
    under: Vec<u8>, // what the last frame covered, when it wants that back
}

impl Canvas {
    pub(crate) fn new(w: i32, h: i32) -> Self {
        Self { w, h, px: vec![0; w as usize * h as usize * 4], last: None, under: Vec::new() }
    }

    /// Back to before the first frame.
    pub(crate) fn reset(&mut self) {
        self.px.fill(0);
        self.last = None;
    }

    fn rows(&self, a: Area) -> impl Iterator<Item = std::ops::Range<usize>> + use<> {
        let w = self.w as usize;
        (a.y as usize..(a.y + a.h) as usize).map(move |y| {
            let start = (y * w + a.x as usize) * 4;
            start..start + a.w as usize * 4
        })
    }

    /// Takes the last frame away as it asked, then draws the next one. `area` is inside the canvas (see `visible`), None for
    /// a frame that lies outside of it; `patch` has exactly its pixels, premultiplied.
    pub(crate) fn draw(&mut self, area: Option<Area>, patch: &[u8], then: After) {
        match self.last.take() {
            Some((a, After::Clear)) => {
                for r in self.rows(a) {
                    self.px[r].fill(0);
                }
            }
            Some((a, After::Restore)) => {
                for (r, old) in self.rows(a).zip(self.under.chunks_exact(a.w as usize * 4)) {
                    self.px[r].copy_from_slice(old);
                }
            }
            _ => {}
        }
        let Some(a) = area else { return };
        if then == After::Restore {
            self.under.clear();
            for r in self.rows(a) {
                self.under.extend_from_slice(&self.px[r]);
            }
        }
        for (r, new) in self.rows(a).zip(patch.chunks_exact(a.w as usize * 4)) {
            over(&mut self.px[r], new);
        }
        self.last = Some((a, then));
    }
}

/// `new` over `old`, both premultiplied.
fn over(old: &mut [u8], new: &[u8]) {
    for (o, n) in old.as_chunks_mut::<4>().0.iter_mut().zip(new.as_chunks::<4>().0) {
        match n[3] {
            255 => *o = *n,
            0 => {}
            a => {
                let inv = 255 - a as u32;
                for c in 0..4 {
                    o[c] = (n[c] as u32 + (o[c] as u32 * inv + 127) / 255).min(255) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: [u8; 4] = [0, 0, 255, 255];
    const G: [u8; 4] = [0, 255, 0, 255];
    const NONE: [u8; 4] = [0; 4];

    fn area(x: i32, y: i32, w: i32, h: i32) -> Area { Area { x, y, w, h } }

    fn at(c: &Canvas, x: usize, y: usize) -> [u8; 4] {
        let o = (y * c.w as usize + x) * 4;
        c.px[o..o + 4].try_into().unwrap()
    }

    #[test]
    fn a_kept_frame_stays_and_its_transparent_pixels_show_what_was_below() {
        let mut c = Canvas::new(3, 2);
        c.draw(Some(area(0, 0, 3, 2)), &R.repeat(6), After::Keep);
        c.draw(Some(area(1, 0, 2, 1)), &[G, NONE].concat(), After::Keep);
        assert_eq!([at(&c, 0, 0), at(&c, 1, 0), at(&c, 2, 0), at(&c, 1, 1)], [R, G, R, R]);
    }

    #[test]
    fn a_cleared_frame_leaves_a_hole_only_where_it_was() {
        let mut c = Canvas::new(3, 1);
        c.draw(Some(area(0, 0, 3, 1)), &R.repeat(3), After::Keep);
        c.draw(Some(area(1, 0, 1, 1)), &G, After::Clear);
        assert_eq!(at(&c, 1, 0), G, "it is shown before it goes");
        c.draw(Some(area(2, 0, 1, 1)), &G, After::Keep);
        assert_eq!([at(&c, 0, 0), at(&c, 1, 0), at(&c, 2, 0)], [R, NONE, G]);
    }

    #[test]
    fn a_restored_frame_gives_back_what_it_covered() {
        let mut c = Canvas::new(2, 2);
        c.draw(Some(area(0, 0, 2, 2)), &R.repeat(4), After::Keep);
        c.draw(Some(area(1, 1, 1, 1)), &G, After::Restore);
        assert_eq!(at(&c, 1, 1), G);
        c.draw(Some(area(0, 0, 1, 1)), &G, After::Restore);
        assert_eq!([at(&c, 0, 0), at(&c, 1, 1)], [G, R]);
        // a frame with nothing on the canvas still takes the last one away
        c.draw(None, &[], After::Keep);
        assert_eq!(c.px, R.repeat(4));
        c.reset();
        assert_eq!(c.px, NONE.repeat(4));
    }

    #[test]
    fn a_first_frame_that_wants_the_picture_before_it_back_leaves_nothing() {
        let mut c = Canvas::new(1, 1);
        c.draw(Some(area(0, 0, 1, 1)), &R, After::Restore);
        c.draw(None, &[], After::Keep);
        assert_eq!(c.px, NONE);
    }

    #[test]
    fn translucent_pixels_are_blended() {
        let mut c = Canvas::new(1, 1);
        c.draw(Some(area(0, 0, 1, 1)), &[0, 0, 255, 255], After::Keep);
        c.draw(Some(area(0, 0, 1, 1)), &[0, 128, 0, 128], After::Keep);
        assert_eq!(c.px, [0, 128, 127, 255]);
    }

    #[test]
    fn frames_are_cut_to_the_canvas() {
        assert_eq!(visible(area(-2, 1, 5, 5), 4, 4), Some(area(0, 1, 3, 3)));
        assert_eq!(visible(area(65535, 0, 65535, 9), 4, 4), None);
        assert_eq!(visible(area(i32::MAX, 0, i32::MAX, 9), 4, 4), None);
        assert_eq!(visible(area(0, 0, 0, 9), 4, 4), None);
        assert_eq!(canvas_size((10, 10), area(0, 0, 4, 4)), (10, 10));
        assert_eq!(canvas_size((0, 0), area(1, 0, 4, 4)), (5, 4));
    }

    #[test]
    fn timing_and_loops_follow_the_browsers() {
        assert_eq!([0, 10, 11, 20, 500].map(delay_ms), [100, 100, 11, 20, 500]);
        assert_eq!([None, Some(0), Some(3)].map(gif_repeats), [Some(0), None, Some(3)]);
        assert_eq!([None, Some(0), Some(1), Some(3)].map(webp_repeats), [None, None, Some(0), Some(2)]);
        assert_eq!([0, 1, 2, 3, 4, 7].map(after), [After::Keep, After::Keep, After::Clear, After::Restore, After::Restore, After::Keep]);
    }
}
