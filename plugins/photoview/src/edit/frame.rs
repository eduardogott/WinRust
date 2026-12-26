//! The frame of the crop mode, in pixels of the picture: which part of it the mouse holds, how it follows, and how it
//! keeps its proportions. No Windows calls.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Area { pub(crate) x: i32, pub(crate) y: i32, pub(crate) w: i32, pub(crate) h: i32 }

/// The proportions to choose from; None = free, 0:0 = those of the picture.
pub(crate) const ASPECTS: [Option<(i32, i32)>; 6] = [None, Some((0, 0)), Some((1, 1)), Some((4, 3)), Some((3, 2)), Some((16, 9))];

/// Width : height for a choice; `tall` turns it on its side.
pub(crate) fn ratio(choice: usize, tall: bool, (w, h): (i32, i32)) -> Option<f64> {
    let (a, b) = match *ASPECTS.get(choice)? {
        None => return None,
        Some((0, _)) => (w, h),
        Some(r) => r,
    };
    let r = a as f64 / b.max(1) as f64;
    Some(if tall { 1.0 / r } else { r })
}

/// What the mouse holds: the whole frame, or the edges it moves (-1 left or top, 1 right or bottom, 0 none of them).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Grab { Move, Edges(i32, i32) }

/// The part of the frame `(left, top, right, bottom)` under a point; `reach` is how far a handle is felt.
pub(crate) fn grab((l, t, r, b): (i32, i32, i32, i32), (x, y): (i32, i32), reach: i32) -> Option<Grab> {
    if x < l - reach || x > r + reach || y < t - reach || y > b + reach {
        return None;
    }
    let side = |v: i32, near: i32, far: i32| match ((v - near).abs(), (v - far).abs()) {
        (n, f) if n.min(f) > reach => 0,
        (n, f) if n < f => -1,
        _ => 1,
    };
    let (sx, sy) = (side(x, l, r), side(y, t, b));
    Some(if (sx, sy) == (0, 0) { Grab::Move } else { Grab::Edges(sx, sy) })
}

fn round(v: f64) -> i32 {
    v.round().clamp(1.0, i32::MAX as f64) as i32
}

/// One axis: start and length after its edge `side` moved by `by`, inside 0..max.
fn pull(at: i32, len: i32, side: i32, by: i32, max: i32) -> (i32, i32) {
    let by = by.clamp(-max, max);
    match side {
        -1 => {
            let to = (at + by).clamp(0, at + len - 1);
            (to, at + len - to)
        }
        1 => (at, (len + by).clamp(1, max - at)),
        _ => (at, len),
    }
}

/// The frame after the mouse went `(dx, dy)` pixels of the picture from where it took hold of `from`.
pub(crate) fn drag(from: Area, what: Grab, (dx, dy): (i32, i32), ratio: Option<f64>, (pw, ph): (i32, i32)) -> Area {
    let (sx, sy) = match what {
        Grab::Move => {
            return Area { x: (from.x + dx.clamp(-pw, pw)).clamp(0, pw - from.w), y: (from.y + dy.clamp(-ph, ph)).clamp(0, ph - from.h), ..from };
        }
        Grab::Edges(x, y) => (x, y),
    };
    let ((x, w), (y, h)) = (pull(from.x, from.w, sx, dx, pw), pull(from.y, from.h, sy, dy, ph));
    let Some(r) = ratio else { return Area { x, y, w, h } };
    // how long a side can get: from the edge that stays to the end, or both ways from the middle
    let most = |at: i32, len: i32, side: i32, max: i32| match side {
        -1 => (at + len) as f64,
        1 => (max - at) as f64,
        _ => {
            let middle = at as f64 + len as f64 / 2.0;
            2.0 * middle.min(max as f64 - middle)
        }
    };
    let wide = match (sx, sy) {
        (_, 0) => w as f64,
        (0, _) => h as f64 * r,
        _ => (w as f64).max(h as f64 * r),
    };
    let wide = wide.min(most(from.x, from.w, sx, pw)).min(most(from.y, from.h, sy, ph) * r);
    let (w, h) = (round(wide).min(pw), round(wide / r).min(ph));
    let place = |at: i32, old: i32, new: i32, side: i32, max: i32| match side {
        -1 => at + old - new,
        1 => at,
        _ => at + (old - new) / 2,
    }.clamp(0, max - new);
    Area { x: place(from.x, from.w, w, sx, pw), y: place(from.y, from.h, h, sy, ph), w, h }
}

/// The frame in other proportions: about as large as before, around the same middle.
pub(crate) fn reshape(a: Area, ratio: Option<f64>, (pw, ph): (i32, i32)) -> Area {
    let Some(r) = ratio else { return a };
    let wide = (a.w as f64 * a.h as f64 * r).sqrt().min(pw as f64).min(ph as f64 * r);
    let (w, h) = (round(wide).min(pw), round(wide / r).min(ph));
    Area { x: (a.x + (a.w - w) / 2).clamp(0, pw - w), y: (a.y + (a.h - h) / 2).clamp(0, ph - h), w, h }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIC: (i32, i32) = (400, 300);
    const A: Area = Area { x: 100, y: 100, w: 100, h: 50 };

    fn inside(a: Area) -> bool {
        a.x >= 0 && a.y >= 0 && a.w >= 1 && a.h >= 1 && a.x + a.w <= PIC.0 && a.y + a.h <= PIC.1
    }

    #[test]
    fn the_mouse_takes_corners_edges_and_the_middle() {
        let f = (100, 100, 200, 180);
        assert_eq!(grab(f, (102, 97), 8), Some(Grab::Edges(-1, -1)));
        assert_eq!(grab(f, (205, 140), 8), Some(Grab::Edges(1, 0)));
        assert_eq!(grab(f, (150, 183), 8), Some(Grab::Edges(0, 1)));
        assert_eq!(grab(f, (150, 140), 8), Some(Grab::Move));
        assert_eq!(grab(f, (80, 140), 8), None);
        assert_eq!(grab((100, 100, 101, 101), (101, 101), 8), Some(Grab::Edges(1, 1)), "a tiny frame can still be made larger");
    }

    #[test]
    fn a_free_frame_follows_the_mouse_and_stops_at_the_picture() {
        assert_eq!(drag(A, Grab::Move, (-500, 20), None, PIC), Area { x: 0, y: 120, ..A });
        assert_eq!(drag(A, Grab::Edges(1, 1), (50, 1000), None, PIC), Area { w: 150, h: 200, ..A });
        assert_eq!(drag(A, Grab::Edges(-1, 0), (1000, 9), None, PIC), Area { x: 199, w: 1, ..A }, "never past the other edge");
        assert_eq!(drag(A, Grab::Edges(-1, -1), (i32::MIN, i32::MIN), None, PIC), Area { x: 0, y: 0, w: 200, h: 150 });
    }

    #[test]
    fn proportions_hold_wherever_it_is_pulled() {
        for r in [1.0, 4.0 / 3.0, 9.0 / 16.0] {
            let a = reshape(A, Some(r), PIC);
            for sx in -1..=1 {
                for sy in -1..=1 {
                    for by in [(-300, 0), (0, 300), (37, -11), (-1000, 1000), (0, 0)] {
                        let what = if (sx, sy) == (0, 0) { Grab::Move } else { Grab::Edges(sx, sy) };
                        let b = drag(a, what, by, Some(r), PIC);
                        assert!(inside(b), "{b:?}");
                        assert!((b.w as f64 - b.h as f64 * r).abs() <= 1.0 + r, "{b:?} {r}");
                        assert!(sx != 1 || sy != 1 || (b.x, b.y) == (a.x, a.y), "the other corner stays");
                    }
                }
            }
        }
        assert_eq!(drag(A, Grab::Edges(1, 0), (100, 0), Some(2.0), PIC), Area { x: 100, y: 75, w: 200, h: 100 });
    }

    #[test]
    fn choices_reshape_around_the_middle() {
        let whole = Area { x: 0, y: 0, w: 400, h: 300 };
        assert_eq!(reshape(whole, ratio(2, false, PIC), PIC), Area { x: 50, y: 0, w: 300, h: 300 });
        assert_eq!(reshape(whole, ratio(5, false, PIC), PIC), Area { x: 0, y: 37, w: 400, h: 225 });
        assert_eq!(reshape(whole, ratio(5, true, PIC), PIC), Area { x: 115, y: 0, w: 169, h: 300 });
        assert_eq!(reshape(A, ratio(0, false, PIC), PIC), A);
        assert_eq!(ratio(1, false, PIC), Some(4.0 / 3.0));
        assert_eq!(ratio(9, false, PIC), None);
        let line = (10_000, 1); // a picture of one row
        let a = reshape(Area { x: 0, y: 0, w: 10_000, h: 1 }, ratio(2, false, line), line);
        assert_eq!((a.w, a.h), (1, 1));
    }
}
