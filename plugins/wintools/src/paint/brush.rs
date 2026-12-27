//! Strokes: the hard one-pixel pencil and the round brush with smooth edges, one piece for each step of the mouse.
use super::canvas::Canvas;
use super::layer::Layer;

/// The pixels of a one-pixel line from `a` to `b`, both included.
pub fn pencil(l: &mut Layer, c: &mut Canvas, a: (i32, i32), b: (i32, i32), colour: u32) {
    let (dx, dy) = ((b.0 - a.0).abs(), -(b.1 - a.1).abs());
    let (sx, sy) = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    let (mut x, mut y, mut err) = (a.0, a.1, dx + dy);
    loop {
        l.paint(c, y, x, x + 1, colour, |_| 255);
        if (x, y) == b {
            return;
        }
        let twice = 2 * err;
        if twice >= dy {
            err += dy;
            x += sx;
        }
        if twice <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// How much of a pixel is covered whose middle is `d` outside (or, negative, inside) of an edge.
pub fn cover(d: f32) -> u8 {
    ((0.5 - d).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The middle of a pixel.
pub fn middle(p: (i32, i32)) -> (f32, f32) {
    (p.0 as f32 + 0.5, p.1 as f32 + 0.5)
}

/// The distance of `p` to the line from `a` to `b`.
fn distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0) };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Where the band of half width `r` around the line meets the height `y`: only these pixels are looked at.
fn span(y: f32, a: (f32, f32), b: (f32, f32), r: f32) -> Option<(f32, f32)> {
    let mut s: Option<(f32, f32)> = None;
    let mut add = |x0: f32, x1: f32| s = Some(s.map_or((x0, x1), |(l, h)| (l.min(x0), h.max(x1))));
    for p in [a, b] {
        let d = r * r - (y - p.1) * (y - p.1);
        if d >= 0.0 {
            add(p.0 - d.sqrt(), p.0 + d.sqrt());
        }
    }
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    if len > 0.0 {
        let (nx, ny) = (-(b.1 - a.1) / len * r, (b.0 - a.0) / len * r);
        let corners = [(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)];
        for i in 0..4 {
            let (p, q) = (corners[i], corners[(i + 1) % 4]);
            if (p.1 - y) * (q.1 - y) <= 0.0 && p.1 != q.1 {
                let x = p.0 + (q.0 - p.0) * (y - p.1) / (q.1 - p.1);
                add(x, x);
            }
        }
    }
    s
}

/// A round brush `size` pixels wide drawn from `a` to `b` (picture coordinates; the middle of a pixel is at .5).
pub fn line(l: &mut Layer, c: &mut Canvas, a: (f32, f32), b: (f32, f32), size: f32, colour: u32) {
    let r = size.max(1.0) / 2.0;
    let reach = r + 1.0;
    let (top, bottom) = ((a.1.min(b.1) - reach).floor().max(0.0) as i32, (a.1.max(b.1) + reach).ceil().min(c.h as f32) as i32);
    for y in top..bottom {
        let my = y as f32 + 0.5;
        let Some((x0, x1)) = span(my, a, b, reach) else { continue };
        l.paint(c, y, x0.floor() as i32, x1.ceil() as i32 + 1, colour, |x| cover(distance((x as f32 + 0.5, my), a, b) - r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::canvas::{BLACK, WHITE};

    fn white(w: i32, h: i32) -> Canvas {
        Canvas::new(w, h, WHITE).unwrap()
    }

    fn darkness(c: &Canvas) -> f32 {
        c.px.iter().map(|p| (255 - (p & 255)) as f32 / 255.0).sum()
    }

    #[test]
    fn the_pencil_is_hard_and_has_no_gaps() {
        let mut c = white(20, 20);
        pencil(&mut Layer::default(), &mut c, (1, 2), (11, 7), BLACK);
        assert!(c.px.iter().all(|p| *p == BLACK || *p == WHITE));
        assert_eq!((c.get(1, 2), c.get(11, 7), darkness(&c)), (Some(BLACK), Some(BLACK), 11.0));
        pencil(&mut Layer::default(), &mut c, (15, 15), (15, 15), BLACK);
        pencil(&mut Layer::default(), &mut c, (-5, 30), (2, -8), BLACK); // mostly outside
        assert_eq!(c.get(15, 15), Some(BLACK));
    }

    #[test]
    fn a_dot_is_round_with_smooth_edges() {
        let mut c = white(40, 40);
        let m = middle((20, 20));
        line(&mut Layer::default(), &mut c, m, m, 20.0, BLACK);
        assert!((darkness(&c) - 314.16).abs() < 3.0, "{}", darkness(&c));
        assert_eq!((c.get(20, 20), c.get(11, 11)), (Some(BLACK), Some(WHITE)));
        assert!(c.px.iter().any(|p| *p != BLACK && *p != WHITE));
        for i in 0..40 {
            assert_eq!(c.get(20, i), c.get(i, 20));
        }
    }

    #[test]
    fn pieces_of_a_stroke_look_like_one_line() {
        let (mut one, mut many) = (white(80, 60), white(80, 60));
        line(&mut Layer::default(), &mut one, (5.0, 5.0), (75.0, 40.0), 7.0, BLACK);
        let mut l = Layer::default();
        for i in 0..35 {
            let at = |i: i32| (5.0 + 2.0 * i as f32, 5.0 + i as f32);
            line(&mut l, &mut many, at(i), at(i + 1), 7.0, BLACK);
        }
        let off = one.px.iter().zip(&many.px).map(|(a, b)| (a & 255).abs_diff(b & 255)).max().unwrap();
        assert!(off <= 1, "{off}");
        // a band 7 wide and 78.3 long, with a round end on both sides
        assert!((darkness(&one) - (7.0 * 78.26 + 38.5)).abs() < 5.0, "{}", darkness(&one));
    }

    #[test]
    fn far_outside_costs_nothing_and_does_not_fail() {
        let mut c = white(10, 10);
        let mut l = Layer::default();
        line(&mut l, &mut c, (-90_000.0, -500.0), (90_000.0, -400.0), 64.0, BLACK);
        assert!(l.is_empty());
        line(&mut l, &mut c, (-90_000.0, 5.0), (90_000.0, 5.0), 4.0, BLACK);
        assert!(!l.is_empty());
    }
}
