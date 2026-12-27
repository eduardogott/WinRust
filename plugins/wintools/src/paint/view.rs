//! Where the picture is on the screen: zoom, scrolling, and which pixel of it a pixel of the window shows.
use super::canvas::{Area, Canvas, blend};

pub const STEPS: [i32; 16] = [12, 25, 33, 50, 67, 75, 100, 125, 150, 200, 300, 400, 500, 600, 700, 800];
/// From here on the grid can be seen.
pub const GRID: i32 = 400;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub zoom: i32, // percent
    pub x: i32, // how far it is scrolled, in pixels of the window
    pub y: i32,
    pub wide: i32, // the window
    pub high: i32,
    pub margin: i32, // empty space round the picture
}

impl View {
    fn scaled(&self, v: i32) -> i32 {
        (v as i64 * self.zoom as i64 / 100) as i32
    }

    /// The picture with the space around it.
    pub fn extent(&self, w: i32, h: i32) -> (i32, i32) {
        (self.scaled(w).max(1) + 2 * self.margin, self.scaled(h).max(1) + 2 * self.margin)
    }

    pub fn scroll_to(&mut self, x: i32, y: i32, (w, h): (i32, i32)) {
        let (all_x, all_y) = self.extent(w, h);
        self.x = x.min(all_x - self.wide).max(0);
        self.y = y.min(all_y - self.high).max(0);
    }

    /// The pixel of the picture under a point of the window; it may be outside the picture.
    pub fn pixel(&self, x: i32, y: i32) -> (i32, i32) {
        let one = |v: i32, scroll: i32| ((v as i64 + scroll as i64 - self.margin as i64) * 100).div_euclid(self.zoom as i64) as i32;
        (one(x, self.x), one(y, self.y))
    }

    /// The same with its fraction: for strokes made of smooth pieces.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        let one = |v: i32, scroll: i32| (v as f64 + 0.5 + scroll as f64 - self.margin as f64) * 100.0 / self.zoom as f64;
        (one(x, self.x) as f32, one(y, self.y) as f32)
    }

    /// The first pixel of the window that shows this one of the picture.
    fn first(&self, v: i32, scroll: i32) -> i32 {
        ((v as i64 * self.zoom as i64 + 99).div_euclid(100) + self.margin as i64 - scroll as i64).clamp(-1_000_000, 1_000_000) as i32
    }

    /// The part of the window that shows `a` of the picture.
    pub fn on_screen(&self, a: Area) -> Area {
        let (x, y) = (self.first(a.x, self.x), self.first(a.y, self.y));
        Area::new(x, y, self.first(a.right(), self.x) - x, self.first(a.bottom(), self.y) - y)
    }

    /// Another zoom; what is at `at` of the window stays there.
    pub fn zoom_at(&mut self, zoom: i32, at: (i32, i32), size: (i32, i32)) {
        let zoom = zoom.clamp(STEPS[0], STEPS[STEPS.len() - 1]);
        let go = |p: i32, scroll: i32| ((p + scroll - self.margin) as i64 * zoom as i64 / self.zoom as i64) as i32 + self.margin - p;
        let (x, y) = (go(at.0, self.x), go(at.1, self.y));
        self.zoom = zoom;
        self.scroll_to(x, y, size);
    }

    /// The next step up or down.
    pub fn next(&self, up: bool) -> i32 {
        if up { STEPS.into_iter().find(|z| *z > self.zoom) } else { STEPS.into_iter().rev().find(|z| *z < self.zoom) }.unwrap_or(self.zoom)
    }

    /// The largest step at which the whole picture is seen, 100% at most: for a file that was just opened.
    pub fn fitting(&self, (w, h): (i32, i32)) -> i32 {
        let fits = |z: i32| View { zoom: z, ..*self }.extent(w, h);
        STEPS.into_iter().rev().find(|z| *z <= 100 && fits(*z).0 <= self.wide && fits(*z).1 <= self.high).unwrap_or(STEPS[0])
    }
}

/// Colours of what is not the picture itself, as pixels.
#[derive(Clone, Copy)]
pub struct Look { pub around: u32, pub grid: Option<u32> }

/// The squares behind transparent parts, in pixels of the window.
fn behind(x: i32, y: i32) -> u32 {
    if ((x >> 3) + (y >> 3)) & 1 == 0 { 0xFFFF_FFFF } else { 0xFFDC_DCDC }
}

/// The part `a` of the window. `float` is a picture held over the other one, with its place.
pub fn render(v: &View, c: &Canvas, float: Option<(&Canvas, i32, i32)>, a: Area, look: Look, out: &mut Vec<u32>) {
    out.clear();
    out.resize(a.w.max(0) as usize * a.h.max(0) as usize, look.around);
    let shown = v.on_screen(c.whole()).cut(a);
    if shown.is_empty() {
        return;
    }
    let grid = look.grid.filter(|_| v.zoom >= GRID);
    let columns: Vec<i32> = (shown.x..shown.right()).map(|x| v.pixel(x, 0).0.clamp(0, c.w - 1)).collect();
    let first = |x: i32| grid.is_some() && v.pixel(x, 0).0 != v.pixel(x - 1, 0).0;
    let lines: Vec<bool> = (shown.x..shown.right()).map(first).collect();
    // made smaller, several pixels go into one: the average of up to 4 x 4 of them
    let n = if v.zoom >= 100 { 1 } else { (100 / v.zoom + 1).clamp(2, 4) };
    for y in shown.y..shown.bottom() {
        let at = ((y - a.y) * a.w + shown.x - a.x) as usize;
        let row = &mut out[at..at + shown.w as usize];
        let py = v.pixel(0, y).1.clamp(0, c.h - 1);
        if let Some(g) = grid.filter(|_| v.pixel(0, y - 1).1 != v.pixel(0, y).1) {
            row.fill(g);
            continue;
        }
        if n == 1 {
            let line = c.row(py, 0, c.w);
            for (i, (to, px)) in row.iter_mut().zip(&columns).enumerate() {
                let p = over(line[*px as usize], float, *px, py);
                *to = if lines[i] { grid.unwrap_or(p) } else if p >> 24 == 255 { p } else { blend(behind(shown.x + i as i32, y), p, 255) };
            }
            continue;
        }
        // each line of the 4 x 4 a little further than the last: fine stripes do not vanish or turn solid
        let part = |p: i32, i: i32, j: i32, most: i32| (p + (i * n + j) * 100 / (v.zoom * n * n)).min(most - 1);
        for (i, to) in row.iter_mut().enumerate() {
            let back = behind(shown.x + i as i32, y);
            let mut sum = [0u32; 3];
            for sy in 0..n {
                for sx in 0..n {
                    let (qx, qy) = (part(columns[i], sx, sy, c.w), part(py, sy, sx, c.h));
                    let p = over(c.px[qy as usize * c.w as usize + qx as usize], float, qx, qy);
                    let p = if p >> 24 == 255 { p } else { blend(back, p, 255) }.to_le_bytes();
                    (0..3).for_each(|c| sum[c] += p[c] as u32);
                }
            }
            let all = (n * n) as u32;
            *to = u32::from_le_bytes([sum[0], sum[1], sum[2], 255 * all].map(|s| ((s + all / 2) / all) as u8));
        }
    }
}

fn over(p: u32, float: Option<(&Canvas, i32, i32)>, x: i32, y: i32) -> u32 {
    let Some((f, fx, fy)) = float else { return p };
    f.get(x.wrapping_sub(fx), y.wrapping_sub(fy)).map_or(p, |top| blend(p, top, 255))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::canvas::{BLACK, WHITE};

    fn view(zoom: i32) -> View {
        View { zoom, x: 0, y: 0, wide: 400, high: 300, margin: 10 }
    }

    #[test]
    fn a_pixel_and_its_place_agree_at_every_zoom() {
        for zoom in STEPS {
            let v = View { x: 7, y: 3, ..view(zoom) };
            for p in [0, 1, 5, 16, 99] {
                let a = v.on_screen(Area::new(p, p, 1, 1));
                if a.w > 0 {
                    assert_eq!((v.pixel(a.x, a.y), v.pixel(a.right() - 1, a.bottom() - 1)), ((p, p), (p, p)), "{zoom}");
                    assert!(v.pixel(a.x - 1, a.y).0 < p);
                }
            }
            assert!(v.pixel(0, 0).0 < 0);
        }
    }

    #[test]
    fn scrolling_stays_with_the_picture() {
        let mut v = view(200);
        v.scroll_to(9999, -5, (1000, 100));
        assert_eq!((v.x, v.y), (2020 - 400, 0));
        v.scroll_to(50, 50, (10, 10));
        assert_eq!((v.x, v.y), (0, 0));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_mouse() {
        let mut v = view(100);
        v.scroll_to(300, 200, (2000, 2000));
        let at = (120, 80);
        let p = v.pixel(at.0, at.1);
        for z in [200, 400, 800, 300, 100] {
            v.zoom_at(z, at, (2000, 2000));
            let q = v.pixel(at.0, at.1);
            assert!((q.0 - p.0).abs() <= 1 && (q.1 - p.1).abs() <= 1, "{z}: {p:?} {q:?}");
        }
        assert_eq!((v.next(true), v.next(false)), (125, 75));
        v.zoom_at(5000, at, (2000, 2000));
        assert_eq!((v.zoom, v.next(true)), (800, 800));
        assert_eq!((v.fitting((380, 280)), v.fitting((381, 10)), v.fitting((90_000, 90_000)), v.fitting((3, 3))), (100, 75, 12, 100));
    }

    #[test]
    fn enlarged_pixels_are_squares_and_the_grid_lies_between_them() {
        let c = Canvas { w: 2, h: 1, px: vec![BLACK, WHITE] };
        let v = View { margin: 1, ..view(400) };
        let mut out = Vec::new();
        render(&v, &c, None, Area::new(0, 0, 10, 6), Look { around: 7, grid: None }, &mut out);
        assert_eq!(out[..10], [7; 10]);
        assert_eq!(out[10..20], [7, BLACK, BLACK, BLACK, BLACK, WHITE, WHITE, WHITE, WHITE, 7]);
        render(&v, &c, None, Area::new(0, 1, 10, 2), Look { around: 7, grid: Some(9) }, &mut out);
        assert_eq!(out[..10], [7, 9, 9, 9, 9, 9, 9, 9, 9, 7]);
        assert_eq!(out[10..], [7, 9, BLACK, BLACK, BLACK, 9, WHITE, WHITE, WHITE, 7]);
        // a part drawn alone is the same as that part of the whole
        let float = Canvas::new(1, 1, 0xFF00_FF00).unwrap();
        render(&v, &c, Some((&float, 1, 0)), Area::new(4, 3, 3, 1), Look { around: 7, grid: None }, &mut out);
        assert_eq!(out, [BLACK, 0xFF00_FF00, 0xFF00_FF00]);
    }

    #[test]
    fn made_smaller_the_pixels_are_mixed() {
        let mut c = Canvas::new(80, 80, WHITE).unwrap();
        c.px.iter_mut().step_by(2).for_each(|p| *p = BLACK); // stripes
        for zoom in [12, 25, 50] {
            let mut out = Vec::new();
            render(&View { margin: 0, ..view(zoom) }, &c, None, Area::new(0, 0, 9, 9), Look { around: 7, grid: Some(9) }, &mut out);
            assert!(out.iter().all(|p| (60..200).contains(&(p & 255))), "{zoom}: {out:x?}");
        }
        render(&view(100), &Canvas { w: 1, h: 1, px: vec![0] }, None, Area::new(10, 10, 1, 1), Look { around: 7, grid: None }, &mut Vec::new());
    }
}
