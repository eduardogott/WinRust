//! Connected spots of ink: letters, dots, lines.

/// A connected blob of ink, with its extent in the straightened frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Comp {
    /// extent along the rotated axes: u = x', v = y'
    pub u0: f32,
    pub u1: f32,
    pub v0: f32,
    pub v1: f32,
    pub area: u32,
}

/// Connected components (8-connectivity) of the ink mask, measured in a frame
/// rotated clockwise by `angle` around the image centre.
pub(super) fn components(mask: &[bool], w: usize, h: usize, angle: f32) -> Vec<Comp> {
    let mut labels = vec![0u32; w * h];
    let mut parent: Vec<u32> = vec![0];
    fn find(p: &mut [u32], mut x: u32) -> u32 {
        while p[x as usize] != x {
            p[x as usize] = p[p[x as usize] as usize];
            x = p[x as usize];
        }
        x
    }
    for y in 0..h {
        for x in 0..w {
            if !mask[y * w + x] {
                continue;
            }
            let mut best = 0u32;
            let mut nb = [0u32; 4];
            if x > 0 {
                nb[0] = labels[y * w + x - 1];
            }
            if y > 0 {
                nb[1] = labels[(y - 1) * w + x];
                if x > 0 {
                    nb[2] = labels[(y - 1) * w + x - 1];
                }
                if x + 1 < w {
                    nb[3] = labels[(y - 1) * w + x + 1];
                }
            }
            for &l in &nb {
                if l != 0 {
                    let r = find(&mut parent, l);
                    if best == 0 || r < best {
                        best = r;
                    }
                }
            }
            if best == 0 {
                best = parent.len() as u32;
                parent.push(best);
            } else {
                for &l in &nb {
                    if l != 0 {
                        let r = find(&mut parent, l);
                        if r != best {
                            parent[r as usize] = best;
                        }
                    }
                }
            }
            labels[y * w + x] = best;
        }
    }
    let (sn, cs) = angle.sin_cos();
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let mut idx = vec![u32::MAX; parent.len()];
    let mut comps: Vec<Comp> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let l = labels[y * w + x];
            if l == 0 {
                continue;
            }
            let r = find(&mut parent, l) as usize;
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            let (u, v) = (dx * cs - dy * sn, dx * sn + dy * cs);
            if idx[r] == u32::MAX {
                idx[r] = comps.len() as u32;
                comps.push(Comp { u0: u, u1: u, v0: v, v1: v, area: 0 });
            }
            let c = &mut comps[idx[r] as usize];
            c.u0 = c.u0.min(u);
            c.u1 = c.u1.max(u);
            c.v0 = c.v0.min(v);
            c.v1 = c.v1.max(v);
            c.area += 1;
        }
    }
    comps
}

/// Character-like blobs: not specks, not rules, boxes or pictures.
fn glyph_like(c: &Comp) -> bool {
    let (w, h) = (c.u1 - c.u0 + 1.0, c.v1 - c.v0 + 1.0);
    let big = w.max(h);
    let small = w.min(h);
    (4.0..=90.0).contains(&big) && small >= 2.0 && c.area >= 8 && (c.area as f32) < w * h * 0.95 && big < small * 8.0
}

/// Horizontal vs vertical text: direction to each glyph's nearest neighbour.
/// Returns (horizontal votes, vertical votes).
pub(super) fn neighbour_votes(comps: &[Comp]) -> (usize, usize) {
    let g: Vec<(f32, f32)> =
        comps.iter().filter(|c| glyph_like(c)).map(|c| ((c.u0 + c.u1) / 2.0, (c.v0 + c.v1) / 2.0)).collect();
    if g.len() < 20 {
        return (0, 0);
    }
    let sizes: Vec<f32> =
        comps.iter().filter(|c| glyph_like(c)).map(|c| (c.u1 - c.u0).max(c.v1 - c.v0) + 1.0).collect();
    let cell = (median(sizes) * 2.5).max(8.0);
    let mut grid: std::collections::HashMap<(i32, i32), Vec<usize>> = std::collections::HashMap::new();
    for (i, &(x, y)) in g.iter().enumerate() {
        grid.entry(((x / cell) as i32, (y / cell) as i32)).or_default().push(i);
    }
    let (mut hv, mut vv) = (0, 0);
    for (i, &(x, y)) in g.iter().enumerate() {
        let (gx, gy) = ((x / cell) as i32, (y / cell) as i32);
        let mut best = (f32::MAX, 0.0f32, 0.0f32);
        for ox in -1..=1 {
            for oy in -1..=1 {
                if let Some(list) = grid.get(&(gx + ox, gy + oy)) {
                    for &j in list {
                        if j == i {
                            continue;
                        }
                        let (dx, dy) = (g[j].0 - x, g[j].1 - y);
                        let d = dx * dx + dy * dy;
                        if d < best.0 {
                            best = (d, dx, dy);
                        }
                    }
                }
            }
        }
        if best.0 < f32::MAX {
            if best.1.abs() > best.2.abs() * 1.5 {
                hv += 1;
            } else if best.2.abs() > best.1.abs() * 1.5 {
                vv += 1;
            }
        }
    }
    (hv, vv)
}

pub(super) fn median(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}
