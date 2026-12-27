//! How a scanned page lies: crooked, on its side, on its head.
//!
//! The angle is the one at which the ink gathers in the sharpest rows. A turn is only reported when the page is clear about
//! it: a wrong turn is worse than none. Works on a grey copy of about 150 pixels per inch. From the author's own ScanFlow.
use super::blobs::{components, neighbour_votes};
use super::lines::{Glyph, line_stats, verdict};
use crate::Turn;
use image::GrayImage;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    /// Straight after a turn of so many radians clockwise.
    pub skew: f32,
    /// What brings the text upright; None: the page does not tell.
    pub turn: Option<Turn>,
}

const MAX_SKEW_DEG: f32 = 8.0;
const MIN_SKEW_DEG: f32 = 0.1;
const MAX_POINTS: usize = 90_000;

/// Sharpness of the projection of `pts` onto the axis perpendicular to lines
/// rotated by `angle`. `vertical` projects onto x instead of y.
fn profile_score(pts: &[(f32, f32)], angle: f32, vertical: bool, bins: &mut Vec<u32>) -> f64 {
    let (s, c) = angle.sin_cos();
    bins.clear();
    let mut min = f32::MAX;
    let mut max = f32::MIN;
    let coord = |&(x, y): &(f32, f32)| {
        if vertical { x * c - y * s } else { x * s + y * c }
    };
    for p in pts {
        let v = coord(p);
        min = min.min(v);
        max = max.max(v);
    }
    if pts.is_empty() || !min.is_finite() {
        return 0.0;
    }
    bins.resize((max - min) as usize + 2, 0);
    for p in pts {
        bins[(coord(p) - min) as usize] += 1;
    }
    let sum_sq: f64 = bins.iter().map(|&b| (b as f64) * (b as f64)).sum();
    sum_sq / pts.len() as f64
}

/// Best angle (radians) for one axis, with its score and the average score
/// over the search range (to judge how pronounced the peak is).
fn search(pts: &[(f32, f32)], vertical: bool) -> (f32, f64, f64) {
    let mut bins = Vec::new();
    let deg = std::f32::consts::PI / 180.0;
    let mut best = (0.0f32, 0.0f64);
    let mut sum = 0.0;
    let mut n = 0.0;
    let steps = (MAX_SKEW_DEG / 0.4) as i32;
    for i in -steps..=steps {
        let a = i as f32 * 0.4 * deg;
        let s = profile_score(pts, a, vertical, &mut bins);
        sum += s;
        n += 1.0;
        if s > best.1 {
            best = (a, s);
        }
    }
    let center = best.0;
    for i in -8..=8 {
        let a = center + i as f32 * 0.05 * deg;
        let s = profile_score(pts, a, vertical, &mut bins);
        if s > best.1 {
            best = (a, s);
        }
    }
    (best.0, best.1, sum / n)
}

/// Ink mask (dark relative to the paper).
fn ink_mask(g: &GrayImage) -> Vec<bool> {
    let mut hist = [0u32; 256];
    for p in g.pixels() {
        hist[p[0] as usize] += 1;
    }
    let total: u32 = hist.iter().sum();
    let mut acc = 0;
    let mut paper = 255i32;
    for (v, &c) in hist.iter().enumerate() {
        acc += c;
        if acc >= total * 3 / 4 {
            paper = v as i32;
            break;
        }
    }
    let thr = (paper - 70).max(25) as u8;
    let (w, h) = (g.width() as usize, g.height() as usize);
    let (mx, my) = (w / 33, h / 33);
    let mut m = vec![false; w * h];
    for y in my..h - my {
        for x in mx..w - mx {
            m[y * w + x] = g.get_pixel(x as u32, y as u32)[0] < thr;
        }
    }
    m
}

/// Analyses a grayscale page (about 100-200 dpi works best).
pub fn pose(g: &GrayImage) -> Pose {
    let (w, h) = (g.width() as usize, g.height() as usize);
    if w < 100 || h < 100 {
        return Pose::default();
    }
    let mask = ink_mask(g);
    let mut pts: Vec<(f32, f32)> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                pts.push((x as f32, y as f32));
            }
        }
    }
    if pts.len() < 800 {
        return Pose::default();
    }
    // Too much ink (photos, dark pages): profiles mean nothing.
    if pts.len() as f64 / (w * h) as f64 > 0.35 {
        return Pose::default();
    }
    if pts.len() > MAX_POINTS {
        let step = pts.len().div_ceil(MAX_POINTS);
        pts = pts.into_iter().step_by(step).collect();
    }

    let (ah, sh, mean_h) = search(&pts, false);
    let (av, sv, mean_v) = search(&pts, true);

    // Text direction from neighbouring characters, measured on the
    // straightened page (using the sharper of the two skew estimates).
    let pre_angle = if sh >= sv { ah } else { av };
    let comps = components(&mask, w, h, pre_angle);
    let (hv, vv) = neighbour_votes(&comps);
    let vertical = if hv + vv >= 30 && (hv as f64 > vv as f64 * 1.5 || vv as f64 > hv as f64 * 1.5) {
        vv > hv
    } else {
        sv > sh * 1.15
    };
    let direction_clear = hv + vv >= 30 && (hv.max(vv) as f64) > (hv.min(vv) as f64) * 1.5;

    let (angle, peak, mean) = if vertical { (av, sv, mean_v) } else { (ah, sh, mean_h) };
    // Structure check: the best angle must stand out from the rest.
    let structured = peak > mean * 1.08;
    let skew = if structured && angle.abs().to_degrees() >= MIN_SKEW_DEG { angle } else { 0.0 };

    // Glyphs in the reading frame (text running left to right if upright).
    let comps = if (angle - pre_angle).abs() > 1e-4 { components(&mask, w, h, angle) } else { comps };
    let boxes: Vec<(Glyph, u32)> = comps
        .iter()
        .filter(|c| c.area <= 20_000)
        .map(|c| {
            let g = if vertical {
                // turn 90° clockwise: (u, v) -> (-v, u)
                Glyph { x0: -c.v1, x1: -c.v0, y0: c.u0, y1: c.u1 }
            } else {
                Glyph { x0: c.u0, x1: c.u1, y0: c.v0, y1: c.v1 }
            };
            (g, c.area)
        })
        .collect();
    let stats = line_stats(&boxes);
    let turn = if !direction_clear {
        None
    } else {
        verdict(&stats).map(|upright| match (vertical, upright) {
            (false, true) => Turn::default(),
            (false, false) => Turn::new(2),
            (true, true) => Turn::new(1),
            (true, false) => Turn::new(3),
        })
    };
    Pose { skew, turn }
}
