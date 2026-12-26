//! Lines, arrows, rectangles and ellipses with smooth edges. Only the pixels of the outline are looked at one by one: the
//! inside is filled in runs, or left alone.
use super::brush::{self, cover, middle};
use super::canvas::{Area, Canvas, blend};
use super::layer::Layer;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape { Line, Arrow, Rect, Round, Ellipse }

/// The colours of the outline and of the inside, and how thick the outline is.
#[derive(Clone, Copy)]
pub struct Look { pub line: Option<u32>, pub fill: Option<u32>, pub width: i32 }

/// Where the shape ends with Shift held: straight lines go in steps of 45 degrees, the others get equal sides.
pub fn straight(s: Shape, a: (i32, i32), b: (i32, i32)) -> (i32, i32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.abs().max(dy.abs());
    if matches!(s, Shape::Line | Shape::Arrow) {
        if dx.abs() > 2 * dy.abs() {
            return (b.0, a.1);
        }
        if dy.abs() > 2 * dx.abs() {
            return (a.0, b.1);
        }
    }
    let side = |d: i32| if d < 0 { -long } else { long };
    (a.0 + side(dx), a.1 + side(dy))
}

/// Draws the shape from pixel `a` to pixel `b`.
pub fn draw(l: &mut Layer, c: &mut Canvas, s: Shape, a: (i32, i32), b: (i32, i32), look: Look) {
    match s {
        Shape::Line | Shape::Arrow => {
            let Some(colour) = look.line.or(look.fill) else { return };
            if s == Shape::Line || a == b {
                brush::line(l, c, middle(a), middle(b), look.width as f32, colour);
            } else {
                arrow(l, c, middle(a), middle(b), look.width as f32, colour);
            }
        }
        _ => body(l, c, s, Area::of(a, b), look),
    }
}

fn arrow(l: &mut Layer, c: &mut Canvas, a: (f32, f32), b: (f32, f32), width: f32, colour: u32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    let (ux, uy) = (dx / len, dy / len);
    let head = (8.0 + 3.0 * width).min(len);
    let half = head * 0.5;
    if len > head {
        brush::line(l, c, a, (b.0 - ux * head * 0.9, b.1 - uy * head * 0.9), width, colour);
    }
    let base = (b.0 - ux * head, b.1 - uy * head);
    let p = [b, (base.0 - uy * half, base.1 + ux * half), (base.0 + uy * half, base.1 - ux * half)];
    let low = |f: fn(&(f32, f32)) -> f32| p.iter().map(f).fold(f32::MAX, f32::min).floor() as i32 - 1;
    let high = |f: fn(&(f32, f32)) -> f32| p.iter().map(f).fold(f32::MIN, f32::max).ceil() as i32 + 1;
    let (x0, x1) = (low(|p| p.0), high(|p| p.0));
    // a triangle is what lies inside all three edges
    let edge = |i: usize, x: f32, y: f32| {
        let (p, q) = (p[i], p[(i + 1) % 3]);
        let (ex, ey) = (q.0 - p.0, q.1 - p.1);
        (ey * (x - p.0) - ex * (y - p.1)) / ex.hypot(ey).max(f32::MIN_POSITIVE)
    };
    let turn = if edge(0, base.0, base.1) > 0.0 { -1.0 } else { 1.0 };
    for y in low(|p| p.1).max(0)..high(|p| p.1).min(c.h) {
        l.paint(c, y, x0, x1, colour, |x| {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            cover((0..3).map(|i| turn * edge(i, x, y)).fold(f32::MIN, f32::max))
        });
    }
}

/// A shape around the origin: half its width and height, and the radius of its corners.
#[derive(Clone, Copy)]
struct Body { oval: bool, hw: f32, hh: f32, r: f32 }

impl Body {
    /// Half the width at the height `dy`; None: above or below it.
    fn half(&self, dy: f32) -> Option<f32> {
        let dy = dy.abs();
        if self.hw <= 0.0 || dy >= self.hh {
            return None;
        }
        if self.oval {
            return Some(self.hw * (1.0 - (dy / self.hh).powi(2)).sqrt());
        }
        let over = dy - (self.hh - self.r);
        Some(if over <= 0.0 { self.hw } else { self.hw - self.r + (self.r * self.r - over * over).max(0.0).sqrt() })
    }

    /// How far a point is outside the edge; exact enough close to it.
    fn distance(&self, dx: f32, dy: f32) -> f32 {
        if self.hw <= 0.0 || self.hh <= 0.0 {
            return f32::MAX;
        }
        if self.oval {
            let k = (dx / self.hw).hypot(dy / self.hh);
            let steep = (dx / (self.hw * self.hw)).hypot(dy / (self.hh * self.hh));
            return if steep == 0.0 { -self.hw.min(self.hh) } else { k * (k - 1.0) / steep };
        }
        let (qx, qy) = (dx.abs() - self.hw + self.r, dy.abs() - self.hh + self.r);
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - self.r
    }

    fn inset(&self, by: f32) -> Body {
        Body { hw: self.hw - by, hh: self.hh - by, r: (self.r - by).max(0.0), ..*self }
    }
}

fn body(l: &mut Layer, c: &mut Canvas, s: Shape, a: Area, look: Look) {
    let (hw, hh) = (a.w as f32 / 2.0, a.h as f32 / 2.0);
    let r = if s == Shape::Round { (hw.min(hh) / 2.0).min(40.0) } else { 0.0 };
    let outer = Body { oval: s == Shape::Ellipse, hw, hh, r };
    let inner = outer.inset(if look.line.is_some() { look.width.max(1) as f32 } else { 0.0 });
    let (cx, cy) = (a.x as f32 + hw, a.y as f32 + hh);
    for y in a.y.max(0)..a.bottom().min(c.h) {
        let dy = y as f32 + 0.5 - cy;
        let Some(wide) = outer.half((dy.abs() - 0.5).max(0.0)) else { continue };
        let (x0, x1) = ((cx - wide - 1.0).floor() as i32, (cx + wide + 1.0).ceil() as i32);
        // what surely is inside, both edges far enough away
        let sure = inner.half(dy.abs() + 0.5).map_or(-1.0, |h| h - 1.0);
        let (m0, m1) = if sure > 1.0 { ((cx - sure).ceil() as i32, (cx + sure).floor() as i32) } else { (x1, x1) };
        let mut edge = |from: i32, to: i32| {
            l.row(c, y, from, to, |x, old, _| {
                let dx = x as f32 + 0.5 - cx;
                let out = cover(outer.distance(dx, dy));
                match (look.line, look.fill) {
                    (None, None) => old,
                    (None, Some(f)) => blend(old, f, out),
                    (Some(line), Some(f)) => blend(old, blend(f, line, 255 - cover(inner.distance(dx, dy))), out),
                    (Some(line), None) => blend(old, line, out.min(255 - cover(inner.distance(dx, dy)))),
                }
            });
        };
        edge(x0, m0);
        edge(m1, x1);
        if let Some(f) = look.fill {
            l.row(c, y, m0, m1, |_, old, _| blend(old, f, 255));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::canvas::{BLACK, WHITE};

    const RED: u32 = 0xFFFF_0000;

    fn drawn(s: Shape, a: (i32, i32), b: (i32, i32), look: Look) -> Canvas {
        let mut c = Canvas::new(60, 60, WHITE).unwrap();
        draw(&mut Layer::default(), &mut c, s, a, b, look);
        c
    }

    fn count(c: &Canvas, colour: u32) -> usize {
        c.px.iter().filter(|p| **p == colour).count()
    }

    #[test]
    fn a_rectangle_is_sharp_and_exact() {
        let c = drawn(Shape::Rect, (30, 40), (11, 21), Look { line: Some(BLACK), fill: None, width: 2 });
        assert_eq!((count(&c, BLACK), count(&c, WHITE)), (2 * 20 * 4 - 16, 3600 - 144));
        assert_eq!((c.get(11, 21), c.get(30, 40), c.get(10, 21), c.get(13, 23)), (Some(BLACK), Some(BLACK), Some(WHITE), Some(WHITE)));
        let c = drawn(Shape::Rect, (5, 5), (24, 14), Look { line: Some(BLACK), fill: Some(RED), width: 3 });
        assert_eq!((count(&c, BLACK), count(&c, RED)), (200 - 14 * 4, 14 * 4));
        let c = drawn(Shape::Rect, (5, 5), (5, 5), Look { line: Some(BLACK), fill: None, width: 9 });
        assert_eq!(count(&c, BLACK), 1);
        let c = drawn(Shape::Rect, (-50, -50), (100, 100), Look { line: None, fill: Some(RED), width: 1 });
        assert_eq!(count(&c, RED), 3600);
    }

    #[test]
    fn an_ellipse_has_its_area_and_symmetry() {
        let full = drawn(Shape::Ellipse, (5, 10), (54, 39), Look { line: None, fill: Some(BLACK), width: 1 });
        let dark = |c: &Canvas| c.px.iter().map(|p| (255 - (p & 255)) as f32 / 255.0).sum::<f32>();
        assert!((dark(&full) - 1178.1).abs() < 8.0, "{}", dark(&full));
        let ring = drawn(Shape::Ellipse, (5, 10), (54, 39), Look { line: Some(BLACK), fill: None, width: 4 });
        assert!((dark(&ring) - (1178.1 - 21.0 * 11.0 * std::f32::consts::PI)).abs() < 12.0, "{}", dark(&ring));
        assert_eq!(ring.get(29, 25), Some(WHITE));
        for y in 0..60 {
            for x in 0..60 {
                assert_eq!(ring.get(x, y), ring.get(59 - x, y).or(ring.get(x, y)));
            }
        }
        assert!(full.px.iter().any(|p| !matches!(*p, BLACK | WHITE)), "smooth");
    }

    #[test]
    fn round_corners_and_a_filled_inside() {
        let c = drawn(Shape::Round, (0, 0), (59, 59), Look { line: Some(BLACK), fill: Some(RED), width: 2 });
        assert_eq!((c.get(0, 0), c.get(30, 0), c.get(0, 30), c.get(30, 30)), (Some(WHITE), Some(BLACK), Some(BLACK), Some(RED)));
        let c = drawn(Shape::Round, (0, 0), (2, 1), Look { line: Some(BLACK), fill: Some(RED), width: 30 });
        assert!(count(&c, RED) == 0 && count(&c, BLACK) > 0);
    }

    #[test]
    fn an_arrow_points_at_its_end() {
        let look = Look { line: Some(BLACK), fill: None, width: 3 };
        for (a, b) in [((5, 30), (50, 30)), ((50, 30), (5, 30)), ((30, 5), (30, 50)), ((5, 5), (45, 45))] {
            let c = drawn(Shape::Arrow, a, b, look);
            let near = |p: (i32, i32)| (-9..=9).flat_map(|y| (-9..=9).map(move |x| (x, y))).filter(|d| c.get(p.0 + d.0, p.1 + d.1) == Some(BLACK)).count();
            let back = |p: (i32, i32), q: (i32, i32)| (p.0 + (q.0 - p.0).signum() * 9, p.1 + (q.1 - p.1).signum() * 9);
            assert!(near(back(b, a)) > near(back(a, b)) + 30, "{a:?} {b:?}");
            assert_eq!(c.get(a.0, a.1), Some(BLACK));
        }
        drawn(Shape::Arrow, (5, 5), (6, 5), look);
        drawn(Shape::Arrow, (5, 5), (5, 5), look);
    }

    #[test]
    fn shift_makes_it_straight() {
        assert_eq!(straight(Shape::Line, (10, 10), (50, 15)), (50, 10));
        assert_eq!(straight(Shape::Arrow, (10, 10), (12, -30)), (10, -30));
        assert_eq!(straight(Shape::Line, (10, 10), (30, 25)), (30, 30));
        assert_eq!(straight(Shape::Rect, (10, 10), (50, 15)), (50, 50));
        assert_eq!(straight(Shape::Ellipse, (10, 10), (5, 12)), (5, 15));
    }
}
