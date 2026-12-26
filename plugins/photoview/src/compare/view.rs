//! Where the two pictures stand. Zoom and place are kept relative to each picture, so that pictures of different sizes
//! (an edit and its original) show the same part of the scene.

/// Shared by both sides. `zoom` is in times the fitted size; `at` is the point of the picture in the middle of its pane,
/// in parts of its width and height.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Look { pub(crate) zoom: f64, pub(crate) at: (f64, f64) }

pub(crate) const FIT: Look = Look { zoom: 1.0, at: (0.5, 0.5) };
const MOST: f64 = 64.0; // times 100 %

fn fitted((w, h): (i32, i32), (pw, ph): (i32, i32)) -> f64 {
    (pw as f64 / w.max(1) as f64).min(ph as f64 / h.max(1) as f64).min(1.0)
}

/// Screen pixels for one of the picture, and where its left upper corner is inside the pane.
pub(crate) fn place(look: Look, size: (i32, i32), pane: (i32, i32)) -> (f64, f64, f64) {
    let z = fitted(size, pane) * look.zoom;
    (z, pane.0 as f64 / 2.0 - look.at.0 * size.0 as f64 * z, pane.1 as f64 / 2.0 - look.at.1 * size.1 as f64 * z)
}

/// The zoom that shows this picture pixel for pixel.
pub(crate) fn one_to_one(size: (i32, i32), pane: (i32, i32)) -> f64 {
    1.0 / fitted(size, pane).max(1e-9)
}

/// Zoomed by `k` with the point under `p` (inside the pane) staying there.
pub(crate) fn zoomed(look: Look, k: f64, p: (i32, i32), size: (i32, i32), pane: (i32, i32)) -> Look {
    let (z, x, y) = place(look, size, pane);
    let zoom = (look.zoom * k).clamp(1.0, one_to_one(size, pane) * MOST);
    let z2 = fitted(size, pane) * zoom;
    let at = |p: i32, o: f64, s: i32, half: i32| ((p as f64 - o) / z + (half as f64 / 2.0 - p as f64) / z2) / s.max(1) as f64;
    let look2 = Look { zoom, at: (at(p.0, x, size.0, pane.0), at(p.1, y, size.1, pane.1)) };
    if zoom <= 1.0 { FIT } else { clamped(look2) }
}

/// Dragged by so many screen pixels, over the picture of the pane under the mouse.
pub(crate) fn dragged(look: Look, by: (i32, i32), size: (i32, i32), pane: (i32, i32)) -> Look {
    let (z, ..) = place(look, size, pane);
    clamped(Look { at: (look.at.0 - by.0 as f64 / (z * size.0.max(1) as f64), look.at.1 - by.1 as f64 / (z * size.1.max(1) as f64)), ..look })
}

/// The middle never leaves the picture.
fn clamped(l: Look) -> Look {
    Look { at: (l.at.0.clamp(0.0, 1.0), l.at.1.clamp(0.0, 1.0)), ..l }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_of_different_sizes_show_the_same_part() {
        let look = Look { zoom: 4.0, at: (0.25, 0.75) };
        let (a, b) = (place(look, (4000, 3000), (600, 600)), place(look, (400, 300), (600, 600)));
        // the same relative point is in the middle of both
        for (p, w) in [(a, 4000.0), (b, 400.0)] {
            assert!(((300.0 - p.1) / p.0 / w - 0.25).abs() < 1e-9);
        }
    }

    #[test]
    fn zooming_keeps_the_point_under_the_mouse_and_never_below_the_fit() {
        let (size, pane) = ((1000, 1000), (500, 500));
        let l = zoomed(FIT, 2.0, (125, 125), size, pane);
        let (z, x, y) = place(l, size, pane);
        assert!(((125.0 - x) / z - 250.0).abs() < 1e-9 && ((125.0 - y) / z - 250.0).abs() < 1e-9);
        assert_eq!(zoomed(l, 0.01, (0, 0), size, pane), FIT);
        assert_eq!(dragged(l, (100_000, -100_000), size, pane).at, (0.0, 1.0));
        assert_eq!(one_to_one(size, pane), 2.0);
        assert!(place(FIT, (0, 0), (0, 0)).0.is_finite());
    }
}
