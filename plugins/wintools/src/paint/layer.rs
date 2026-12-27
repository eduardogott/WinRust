//! What one action does to the picture: the tiles it touches as they were before, and how much of each pixel is covered.
//! A stroke drawn in many overlapping pieces has the smooth edge of one shape, a shape that follows the mouse is taken back
//! exactly, and the tiles are what undo needs. Nothing here costs more than the pixels that are touched.
use super::canvas::{Area, Canvas, blend};
use std::collections::HashMap;

pub const TILE: i32 = 64;

struct Tile { old: Vec<u32>, cover: Vec<u8> }

#[derive(Default)]
pub struct Layer {
    tiles: HashMap<(i32, i32), Tile>,
    changed: Area,
}

/// Changed rectangles with the pixels they had.
pub type Patch = Vec<(Area, Vec<u32>)>;

fn place(tx: i32, ty: i32, c: &Canvas) -> Area {
    Area::new(tx * TILE, ty * TILE, TILE, TILE).cut(c.whole())
}

fn grab(c: &Canvas, a: Area) -> Vec<u32> {
    let mut v = Vec::with_capacity(a.w as usize * a.h as usize);
    (a.y..a.bottom()).for_each(|y| v.extend_from_slice(c.row(y, a.x, a.right())));
    v
}

fn give(c: &mut Canvas, a: Area, px: &[u32]) {
    for (y, line) in px.chunks_exact(a.w as usize).enumerate() {
        c.row_mut(a.y + y as i32, a.x, a.right()).copy_from_slice(line);
    }
}

/// Puts the pixels of the patch in the picture and those of the picture in the patch: undo, and once more redo.
pub fn swap(c: &mut Canvas, patch: &mut Patch) -> Area {
    let mut all = Area::default();
    for (a, px) in patch {
        let now = grab(c, *a);
        give(c, *a, px);
        *px = now;
        all = all.with(*a);
    }
    all
}

impl Layer {
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Everything changed since the last call.
    pub fn take_changed(&mut self) -> Area {
        std::mem::take(&mut self.changed)
    }

    /// Goes over pixels `x0..x1` of line `y`, cut to the picture. `f` gets x, the pixel as it was before this layer and how
    /// much of it is covered so far, and returns the new pixel.
    pub fn row(&mut self, c: &mut Canvas, y: i32, x0: i32, x1: i32, mut f: impl FnMut(i32, u32, &mut u8) -> u32) {
        let (x0, x1) = (x0.max(0), x1.min(c.w));
        if y < 0 || y >= c.h || x0 >= x1 {
            return;
        }
        self.changed = self.changed.with(Area::new(x0, y, x1 - x0, 1));
        let ty = y / TILE;
        for tx in x0 / TILE..=(x1 - 1) / TILE {
            let a = place(tx, ty, c);
            let t = self.tiles.entry((tx, ty)).or_insert_with(|| {
                let old = grab(c, a);
                Tile { cover: vec![0; old.len()], old }
            });
            let (from, to) = (x0.max(a.x), x1.min(a.right()));
            let at = ((y - a.y) * a.w + from - a.x) as usize;
            let n = (to - from) as usize;
            for (i, (p, (old, cover))) in c.row_mut(y, from, to).iter_mut().zip(t.old[at..at + n].iter().zip(&mut t.cover[at..at + n])).enumerate() {
                *p = f(from + i as i32, *old, cover);
            }
        }
    }

    /// Colours the pixels as far as `cover(x)` says; where pieces of a stroke meet, the larger cover counts, not their sum.
    pub fn paint(&mut self, c: &mut Canvas, y: i32, x0: i32, x1: i32, colour: u32, cover: impl Fn(i32) -> u8) {
        self.row(c, y, x0, x1, |x, old, seen| {
            *seen = cover(x).max(*seen);
            blend(old, colour, *seen)
        });
    }

    /// Sets the pixels to exactly this colour.
    pub fn set(&mut self, c: &mut Canvas, a: Area, colour: u32) {
        let a = a.cut(c.whole());
        (a.y..a.bottom()).for_each(|y| self.row(c, y, a.x, a.right(), |_, _, _| colour));
    }

    /// Puts `top` over the picture with its upper left corner at `x`, `y`.
    pub fn stamp(&mut self, c: &mut Canvas, top: &Canvas, x: i32, y: i32) {
        let a = Area::new(x, y, top.w, top.h).cut(c.whole());
        for line in a.y..a.bottom() {
            let from = top.row(line - y, 0, top.w);
            // over what is there now, which a lifted selection may have cleared in this same layer
            let now = grab(c, Area::new(a.x, line, a.w, 1));
            self.row(c, line, a.x, a.right(), |px, _, _| blend(now[(px - a.x) as usize], from[(px - x) as usize], 255));
        }
    }

    /// The picture as it was; the layer is empty again.
    pub fn restore(&mut self, c: &mut Canvas) -> Area {
        let mut all = self.take_changed();
        for ((tx, ty), t) in self.tiles.drain() {
            let a = place(tx, ty, c);
            give(c, a, &t.old);
            all = all.with(a);
        }
        all
    }

    /// The changes, for undo. Tiles that were touched and look the same are left out.
    pub fn finish(&mut self, c: &Canvas) -> Patch {
        self.changed = Area::default();
        self.tiles.drain().map(|((tx, ty), t)| (place(tx, ty, c), t.old)).filter(|(a, old)| *old != grab(c, *a)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::canvas::{BLACK, WHITE};

    #[test]
    fn covers_do_not_add_up_and_everything_comes_back() {
        let mut c = Canvas::new(200, 100, WHITE).unwrap();
        let first = c.clone();
        let mut l = Layer::default();
        for _ in 0..5 {
            l.paint(&mut c, 63, 60, 70, BLACK, |_| 128);
        }
        assert_eq!(c.get(64, 63), Some(blend(WHITE, BLACK, 128)));
        assert_eq!(l.take_changed(), Area::new(60, 63, 10, 1));
        assert!(l.take_changed().is_empty());
        let drawn = c.clone();
        let mut patch = l.finish(&c);
        assert_eq!(patch.len(), 2, "two tiles, not the picture");
        assert!(l.is_empty());
        swap(&mut c, &mut patch);
        assert_eq!(c, first);
        assert_eq!(swap(&mut c, &mut patch), Area::new(0, 0, 128, 64));
        assert_eq!(c, drawn);
    }

    #[test]
    fn outside_the_picture_is_nothing() {
        let mut c = Canvas::new(70, 5, WHITE).unwrap();
        let mut l = Layer::default();
        l.paint(&mut c, -1, 0, 9, BLACK, |_| 255);
        l.paint(&mut c, 5, 0, 9, BLACK, |_| 255);
        l.paint(&mut c, 2, 90, 99, BLACK, |_| 255);
        l.paint(&mut c, 2, 9, 3, BLACK, |_| 255);
        assert!(l.is_empty());
        l.paint(&mut c, 2, -1000, 1000, BLACK, |_| 255);
        assert_eq!(c.px.iter().filter(|p| **p == BLACK).count(), 70);
        l.restore(&mut c);
        assert!(c.px.iter().all(|p| *p == WHITE));
        l.set(&mut c, Area::new(-5, -5, 10, 10), WHITE);
        assert!(l.finish(&c).is_empty(), "white on white is no change");
    }

    #[test]
    fn a_stamp_falls_on_what_the_layer_has_done() {
        let mut c = Canvas::new(8, 8, BLACK).unwrap();
        let mut l = Layer::default();
        l.set(&mut c, Area::new(0, 0, 8, 8), WHITE);
        let top = Canvas { w: 2, h: 1, px: vec![0, 0xFF00_FF00] };
        l.stamp(&mut c, &top, -1, 3);
        l.stamp(&mut c, &top, 3, 3);
        assert_eq!((c.get(0, 3), c.get(3, 3), c.get(4, 3)), (Some(0xFF00_FF00), Some(WHITE), Some(0xFF00_FF00)));
        l.restore(&mut c);
        assert!(c.px.iter().all(|p| *p == BLACK));
    }
}
