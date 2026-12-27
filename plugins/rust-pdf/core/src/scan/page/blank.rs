//! Empty pages: the backs of sheets, with dust, folds and what shines through.

use image::GrayImage;
use std::collections::HashMap;

/// Below this share of ink a page is empty. The faintest real pages, a lone page number, have 0.021 %; empty sheets with dust, folds,
/// holes and staples stay under it. A hair may keep an empty one: better than to ever lose a page.
pub const EMPTY: f32 = 0.000_16;

/// The share of a page that is ink; needs a grey picture about 1240 pixels wide.
pub fn ink(g: &GrayImage) -> f32 {
    let (w, h) = g.dimensions();
    if w < 40 || h < 40 {
        return 1.0;
    }
    let (w, h) = (w as usize, h as usize);
    let px = g.as_raw();
    // Pixels per millimetre, taking the shorter side as an A4 width.
    let px_mm = w.min(h) as f32 / 210.0;
    let (x0, x1) = (w / 20, w - w / 20);
    let (y0, y1) = (h / 20, h - h / 20);
    let (iw, ih) = (x1 - x0, y1 - y0);

    let percentile = |hist: &[u32; 256], total: u32, q: f32| -> u8 {
        let want = (total as f32 * q) as u32;
        let mut acc = 0;
        for (v, &c) in hist.iter().enumerate() {
            acc += c;
            if acc > want {
                return v as u8;
            }
        }
        255
    };

    // Global paper level.
    let mut hist = [0u32; 256];
    for y in y0..y1 {
        for &v in &px[y * w + x0..y * w + x1] {
            hist[v as usize] += 1;
        }
    }
    let global = percentile(&hist, (iw * ih) as u32, 0.75) as i32;

    // Local paper level in blocks (follows uneven lighting, but never drops far
    // below the global level, so a photo or a dark box still counts as ink).
    let bs = ((w / 40).max(8)) as usize;
    let (bw, bh) = (iw.div_ceil(bs), ih.div_ceil(bs));
    let mut bg = vec![0u8; bw * bh];
    for by in 0..bh {
        for bx in 0..bw {
            let mut hist = [0u32; 256];
            let mut n = 0;
            for y in (y0 + by * bs)..(y0 + (by + 1) * bs).min(y1) {
                for &v in &px[y * w + x0 + bx * bs..y * w + (x0 + (bx + 1) * bs).min(x1)] {
                    hist[v as usize] += 1;
                    n += 1;
                }
            }
            let local = percentile(&hist, n, 0.8) as i32;
            bg[by * bw + bx] = local.clamp(global - 25, 255) as u8;
        }
    }

    // How much darker than the paper each pixel is.
    let mut diff = vec![0u8; iw * ih];
    let mut dh = [0u32; 256];
    for y in 0..ih {
        let brow = (y / bs) * bw;
        for x in 0..iw {
            let d = (bg[brow + x / bs] as i32 - px[(y + y0) * w + x + x0] as i32).max(0) as u8;
            diff[y * iw + x] = d;
            dh[d as usize] += 1;
        }
    }
    // Noise: the spread of the paper pixels (ignoring clearly dark ones, so a
    // big photo doesn't look like noise).
    dh[30..].fill(0);
    let noise = percentile(&dh, dh.iter().sum(), 0.5).max(1) as i32;
    let t_low = (noise * 4).max(28) as u8;
    let t_high = (noise * 7).max(32) as u8;

    // Connected marks (8-neighbourhood) over pixels darker than t_low.
    let mut parent: Vec<u32> = (0..(iw * ih) as u32).collect();
    fn find(p: &mut [u32], mut i: u32) -> u32 {
        while p[i as usize] != i {
            p[i as usize] = p[p[i as usize] as usize];
            i = p[i as usize];
        }
        i
    }
    let ink = |i: usize| diff[i] >= t_low;
    for y in 0..ih {
        for x in 0..iw {
            let i = y * iw + x;
            if !ink(i) {
                continue;
            }
            let join = |j: usize, parent: &mut Vec<u32>| {
                let (a, b) = (find(parent, i as u32), find(parent, j as u32));
                if a != b {
                    parent[a.max(b) as usize] = a.min(b);
                }
            };
            if x > 0 && ink(i - 1) {
                join(i - 1, &mut parent);
            }
            if y > 0 {
                for j in [i - iw, i - iw + 1, i - iw - 1] {
                    let jx = j % iw;
                    if jx.abs_diff(x) <= 1 && ink(j) {
                        join(j, &mut parent);
                    }
                }
            }
        }
    }
    #[derive(Clone, Copy)]
    struct Mark {
        area: u32,
        peak: u8,
        x0: usize,
        x1: usize,
        y0: usize,
        y1: usize,
    }
    let mut marks: HashMap<u32, Mark> = HashMap::new();
    for y in 0..ih {
        for x in 0..iw {
            let i = y * iw + x;
            if !ink(i) {
                continue;
            }
            let r = find(&mut parent, i as u32);
            let m = marks.entry(r).or_insert(Mark { area: 0, peak: 0, x0: x, x1: x, y0: y, y1: y });
            m.area += 1;
            m.peak = m.peak.max(diff[i]);
            m.x0 = m.x0.min(x);
            m.x1 = m.x1.max(x);
            m.y0 = m.y0.min(y);
            m.y1 = m.y1.max(y);
        }
    }
    let min_area = (0.25 * px_mm * px_mm).max(3.0) as u32;
    let mut kept: Vec<Mark> = Vec::new();
    for m in marks.values() {
        if m.peak < t_high || m.area < min_area {
            continue; // too faint (bleed-through, folds) or a speck
        }
        let (bw, bh) = ((m.x1 - m.x0 + 1) as f32 / px_mm, (m.y1 - m.y0 + 1) as f32 / px_mm);
        let touches_margin = m.x0 == 0 || m.y0 == 0 || m.x1 == iw - 1 || m.y1 == ih - 1;
        if touches_margin && (bw.min(bh) < 6.0 || bw.max(bh) < 25.0) {
            continue; // scanner edge shadow, staple or hole running in from the margin
        }
        let fill = m.area as f32 / ((m.x1 - m.x0 + 1) * (m.y1 - m.y0 + 1)) as f32;
        if (3.5..=9.0).contains(&bw) && (3.5..=9.0).contains(&bh) && (bw / bh - 1.0).abs() < 0.3 && fill > 0.6 {
            continue; // punch hole
        }
        kept.push(*m);
    }
    // Dust: a small mark with no other mark nearby. Text, numbers and stamps
    // always come in groups; a lone speck is not content.
    let small = |m: &Mark| ((m.x1 - m.x0).max(m.y1 - m.y0) + 1) as f32 / px_mm < 1.6;
    let reach = (4.0 * px_mm) as usize;
    let cell = reach.max(1);
    let mut grid: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (k, m) in kept.iter().enumerate() {
        for cy in m.y0 / cell..=m.y1 / cell {
            for cx in m.x0 / cell..=m.x1 / cell {
                grid.entry((cx, cy)).or_default().push(k);
            }
        }
    }
    let near = |a: &Mark, b: &Mark| {
        let gx = a.x0.saturating_sub(b.x1).max(b.x0.saturating_sub(a.x1));
        let gy = a.y0.saturating_sub(b.y1).max(b.y0.saturating_sub(a.y1));
        gx <= reach && gy <= reach
    };
    // Marks that sit next to other marks (letters in a word, digits in a page
    // number) are what text looks like, however faint or small it is: each one
    // also counts as a fixed bonus area. A lone mark (a hair, a scratch) doesn't.
    let bonus = (0.6 * px_mm * px_mm) as u64;
    let mut total = 0u64;
    for (k, m) in kept.iter().enumerate() {
        let (cx0, cy0) = ((m.x0 / cell).saturating_sub(1), (m.y0 / cell).saturating_sub(1));
        let mut has_neighbour = false;
        'search: for cy in cy0..=m.y1 / cell + 1 {
            for cx in cx0..=m.x1 / cell + 1 {
                if let Some(list) = grid.get(&(cx, cy))
                    && list.iter().any(|&j| j != k && near(m, &kept[j]))
                {
                    has_neighbour = true;
                    break 'search;
                }
            }
        }
        if small(m) && !has_neighbour {
            continue; // dust
        }
        total += m.area as u64 + if has_neighbour { bonus } else { 0 };
    }
    total as f32 / (iw * ih) as f32
}
