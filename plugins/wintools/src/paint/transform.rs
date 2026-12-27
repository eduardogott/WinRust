//! The whole picture at another size, turned or mirrored.
use super::canvas::Canvas;
use std::collections::VecDeque;

/// Which pixels of the old picture make one of the new, and how much each counts.
struct Mix { from: usize, weights: Vec<f32> }

/// Catmull-Rom: sharp and without rings that would show.
fn cubic(x: f32) -> f32 {
    let x = x.abs();
    if x < 1.0 {
        (1.5 * x - 2.5) * x * x + 1.0
    } else if x < 2.0 {
        ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0
    } else {
        0.0
    }
}

fn mixes(old: i32, new: i32) -> Vec<Mix> {
    let step = old as f32 / new as f32;
    let wide = step.max(1.0); // made smaller, every old pixel counts
    (0..new)
        .map(|i| {
            let at = (i as f32 + 0.5) * step - 0.5;
            let (first, last) = ((at - 2.0 * wide).ceil() as i32, (at + 2.0 * wide).floor() as i32);
            let from = first.clamp(0, old - 1);
            let to = last.clamp(0, old - 1);
            let mut weights = vec![0.0; (to - from + 1) as usize];
            // past the edge the last pixel goes on
            (first..=last).for_each(|p| weights[(p.clamp(0, old - 1) - from) as usize] += cubic((p as f32 - at) / wide));
            let sum: f32 = weights.iter().sum();
            weights.iter_mut().for_each(|w| *w /= sum);
            Mix { from: from as usize, weights }
        })
        .collect()
}

/// The picture at `w` x `h`. The colours count by their alpha: what is transparent does not shine through. None: no such size.
pub fn resized(c: &Canvas, w: i32, h: i32) -> Option<Canvas> {
    let mut out = Canvas::new(w, h, 0)?;
    let (across, down) = (mixes(c.w, w), mixes(c.h, h));
    let mut lines: VecDeque<Vec<[f32; 4]>> = VecDeque::new(); // old lines at the new width, from `first` on
    let mut first = 0;
    let mut wide = vec![[0f32; 4]; c.w as usize];
    for (y, m) in down.iter().enumerate() {
        while first < m.from && !lines.is_empty() {
            lines.pop_front();
            first += 1;
        }
        if lines.is_empty() {
            first = m.from;
        }
        while first + lines.len() < m.from + m.weights.len() {
            for (to, p) in wide.iter_mut().zip(c.row((first + lines.len()) as i32, 0, c.w)) {
                let [b, g, r, a] = p.to_le_bytes().map(f32::from);
                *to = [b * a / 255.0, g * a / 255.0, r * a / 255.0, a];
            }
            lines.push_back(across.iter().map(|m| mixed(wide[m.from..].iter(), &m.weights)).collect());
        }
        for (x, to) in out.row_mut(y as i32, 0, w).iter_mut().enumerate() {
            let [b, g, r, a] = mixed(lines.iter().map(|l| &l[x]), &m.weights);
            let a = a.clamp(0.0, 255.0);
            if a >= 0.5 {
                let byte = |v: f32| (v * 255.0 / a + 0.5).clamp(0.0, 255.0) as u8;
                *to = u32::from_le_bytes([byte(b), byte(g), byte(r), (a + 0.5) as u8]);
            }
        }
    }
    Some(out)
}

fn mixed<'a>(px: impl Iterator<Item = &'a [f32; 4]>, weights: &[f32]) -> [f32; 4] {
    let mut sum = [0.0; 4];
    for (p, w) in px.zip(weights) {
        for i in 0..4 {
            sum[i] += p[i] * w;
        }
    }
    sum
}

/// Turned by quarters to the right. None: no memory.
pub fn turned(c: &Canvas, quarters: u8) -> Option<Canvas> {
    let (w, h) = (c.w, c.h);
    let mut out = match quarters % 4 {
        0 => return c.copy(c.whole()),
        2 => {
            let mut out = c.copy(c.whole())?;
            out.px.reverse();
            return Some(out);
        }
        _ => Canvas::new(h, w, 0)?,
    };
    // in blocks: a whole column at a time would miss the cache at every pixel
    for by in (0..h).step_by(32) {
        for bx in (0..w).step_by(32) {
            for y in by..(by + 32).min(h) {
                for (x, p) in (bx..).zip(c.row(y, bx, (bx + 32).min(w))) {
                    let (nx, ny) = if quarters % 4 == 1 { (h - 1 - y, x) } else { (y, w - 1 - x) };
                    out.px[ny as usize * h as usize + nx as usize] = *p;
                }
            }
        }
    }
    Some(out)
}

pub fn mirror(c: &mut Canvas) {
    c.px.chunks_exact_mut(c.w as usize).for_each(<[u32]>::reverse);
}

pub fn upside_down(c: &mut Canvas) {
    let w = c.w as usize;
    let half = c.h as usize / 2 * w;
    let split = c.px.len() - half;
    let (top, bottom) = c.px.split_at_mut(split);
    for (a, b) in top.chunks_exact_mut(w).zip(bottom.chunks_exact_mut(w).rev()) {
        a.swap_with_slice(b);
    }
}

/// The picture as its EXIF orientation (1 to 8) says it is to be looked at. None: no memory.
pub fn upright(mut c: Canvas, orientation: u16) -> Option<Canvas> {
    match orientation {
        3 => c.px.reverse(),
        5..=8 => c = turned(&c, if orientation == 8 { 3 } else { 1 })?,
        _ => {}
    }
    match orientation {
        2 | 5 => mirror(&mut c),
        4 | 7 => upside_down(&mut c),
        _ => {}
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::canvas::{BLACK, WHITE};

    fn small() -> Canvas {
        Canvas { w: 3, h: 2, px: vec![1, 2, 3, 4, 5, 6] }
    }

    #[test]
    fn turns_and_mirrors() {
        let c = small();
        assert_eq!(turned(&c, 1).unwrap(), Canvas { w: 2, h: 3, px: vec![4, 1, 5, 2, 6, 3] });
        assert_eq!(turned(&c, 3).unwrap(), Canvas { w: 2, h: 3, px: vec![3, 6, 2, 5, 1, 4] });
        assert_eq!(turned(&c, 2).unwrap().px, [6, 5, 4, 3, 2, 1]);
        let mut m = c.clone();
        mirror(&mut m);
        assert_eq!(m.px, [3, 2, 1, 6, 5, 4]);
        let mut m = c.clone();
        upside_down(&mut m);
        assert_eq!(m.px, [4, 5, 6, 1, 2, 3]);
        let mut odd = Canvas { w: 1, h: 3, px: vec![1, 2, 3] };
        upside_down(&mut odd);
        assert_eq!(odd.px, [3, 2, 1]);
        let big = Canvas { w: 100, h: 41, px: (0..4100).collect() };
        assert_eq!(turned(&turned(&big, 1).unwrap(), 3).unwrap(), big);
        assert_eq!(turned(&turned(&big, 1).unwrap(), 1).unwrap(), turned(&big, 2).unwrap());
    }

    #[test]
    fn every_way_a_camera_was_held() {
        let as_stored: [[u32; 6]; 8] = [[1, 2, 3, 4, 5, 6], [3, 2, 1, 6, 5, 4], [6, 5, 4, 3, 2, 1], [4, 5, 6, 1, 2, 3], [1, 4, 2, 5, 3, 6], [4, 1, 5, 2, 6, 3], [6, 3, 5, 2, 4, 1], [3, 6, 2, 5, 1, 4]];
        for (i, want) in as_stored.iter().enumerate() {
            let c = upright(small(), i as u16 + 1).unwrap();
            assert_eq!((c.px.as_slice(), c.w), (want.as_slice(), if i < 4 { 3 } else { 2 }), "{}", i + 1);
        }
        assert_eq!(upright(small(), 77).unwrap(), small());
    }

    #[test]
    fn one_colour_stays_that_colour_at_any_size() {
        let c = Canvas::new(17, 9, 0xFF12_8040).unwrap();
        for (w, h) in [(1, 1), (5, 40), (100, 3), (17, 9)] {
            let r = resized(&c, w, h).unwrap();
            assert!((r.w, r.h) == (w, h) && r.px.iter().all(|p| *p == 0xFF12_8040));
        }
        assert!(resized(&c, 0, 5).is_none() && resized(&c, 100_000, 100_000).is_none());
    }

    #[test]
    fn made_smaller_it_is_the_average_and_the_same_size_is_the_same() {
        let mut c = Canvas::new(64, 64, WHITE).unwrap();
        c.px.iter_mut().enumerate().filter(|(i, _)| (i + i / 64) % 2 == 0).for_each(|(_, p)| *p = BLACK);
        let r = resized(&c, 8, 8).unwrap();
        assert!(r.px.iter().all(|p| (120..136).contains(&(p & 255))), "{:x?}", r.px);
        assert_eq!(resized(&c, 64, 64).unwrap(), c);
    }

    #[test]
    fn transparent_pixels_do_not_shine_through() {
        let c = Canvas { w: 2, h: 1, px: vec![0x0000_FF00, 0xFFFF_0000] };
        let r = resized(&c, 9, 1).unwrap();
        assert!(r.px.iter().all(|p| *p >> 24 == 0 || *p & 0xFF00 == 0), "{:x?}", r.px);
    }
}
