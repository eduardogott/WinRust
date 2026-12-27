//! Which way up the lines of a page are.
//!
//! In Latin, Greek and Cyrillic writing far more letters reach above the small ones (b d f h k l t, capitals, accents) than
//! below them (g j p q y). On a page that stands on its head it is the other way round.
use super::blobs::median;

/// Evidence for "upright" vs "upside down" gathered from the text lines.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct LineStats {
    /// Text lines measured.
    pub lines: usize,
    /// Lines voting upright / upside down.
    pub up: usize,
    pub down: usize,
    /// Evidence for upright / upside down (sum of ascender and descender
    /// heights in x-heights, plus marks above / below the lines).
    pub up_score: f64,
    pub down_score: f64,
    /// Characters in measured lines.
    pub chars: usize,
}

/// A character-sized blob in the frame where text should run left to right:
/// x0..x1 horizontally, y0..y1 vertically (y grows downwards).
#[derive(Clone, Copy, Debug)]
pub(super) struct Glyph {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}

impl Glyph {
    fn h(&self) -> f32 {
        self.y1 - self.y0 + 1.0
    }
    fn w(&self) -> f32 {
        self.x1 - self.x0 + 1.0
    }
    fn cy(&self) -> f32 {
        (self.y0 + self.y1) / 2.0
    }
}


/// Ascender/descender statistics. `boxes` are all blobs in the reading frame
/// (with their pixel count); glyphs are chained into lines, then for each line
/// we measure how far letters reach above the x-height (b d f h k l t, capitals)
/// and below the baseline (g j p q y), plus the small marks above it
/// (i/j dots, accents) and below it (commas, cedilla).
pub(super) fn line_stats(boxes: &[(Glyph, u32)]) -> LineStats {
    let mut st = LineStats::default();
    let glyph_ok = |g: &Glyph, area: u32| {
        let (w, h) = (g.w(), g.h());
        let (big, small) = (w.max(h), w.min(h));
        (4.0..=90.0).contains(&big) && small >= 2.0 && area >= 8 && (area as f32) < w * h * 0.95 && big < small * 8.0
    };
    let candidates: Vec<Glyph> = boxes.iter().filter(|(g, a)| glyph_ok(g, *a)).map(|b| b.0).collect();
    if candidates.len() < 10 {
        return st;
    }
    let mh = median(candidates.iter().map(Glyph::h).collect());
    let mut gl: Vec<Glyph> = candidates.into_iter().filter(|g| g.h() >= mh * 0.45 && g.h() <= mh * 3.0).collect();
    let marks: Vec<Glyph> =
        boxes.iter().filter(|(g, a)| *a >= 3 && g.h() < mh * 0.45 && g.w() < mh * 0.9).map(|b| b.0).collect();

    gl.sort_by(|a, b| a.x0.partial_cmp(&b.x0).unwrap());
    let n = gl.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    for i in 0..n {
        for j in i + 1..n {
            if gl[j].x0 > gl[i].x1 + mh * 1.2 {
                break;
            }
            let lim = 0.4 * gl[i].h().max(gl[j].h());
            if (gl[i].cy() - gl[j].cy()).abs() < lim {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j));
                if a != b {
                    parent[a] = b;
                }
            }
        }
    }
    let mut groups: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for i in 0..n {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    // (x0, x1, xline, base, xh, up, down, chars)
    let mut lines: Vec<(f32, f32, f32, f32, f32, f64, f64, usize)> = Vec::new();
    for members in groups.values() {
        if members.len() < 5 {
            continue;
        }
        let base = median(members.iter().map(|&i| gl[i].y1).collect());
        let xline = median(members.iter().map(|&i| gl[i].y0).collect());
        let xh = base - xline;
        if xh < 3.0 {
            continue;
        }
        let (mut up, mut down) = (0.0f64, 0.0f64);
        let mut protruding = 0;
        for &i in members {
            let g = gl[i];
            let rise = (xline - g.y0) / xh;
            let drop = (g.y1 - base) / xh;
            if rise > 0.2 {
                up += rise.min(1.0) as f64;
            }
            if drop > 0.2 {
                down += drop.min(1.0) as f64;
            }
            if rise > 0.2 || drop > 0.2 {
                protruding += 1;
            }
        }
        // Mixed-case text has plenty of ascenders/descenders (either way up);
        // ALL-CAPS lines, numbers and codes do not and tell us nothing.
        if (protruding as f64) < members.len() as f64 * LINE_MIN_PROTRUDING {
            continue;
        }
        let x0 = members.iter().map(|&i| gl[i].x0).fold(f32::MAX, f32::min);
        let x1 = members.iter().map(|&i| gl[i].x1).fold(f32::MIN, f32::max);
        lines.push((x0, x1, xline, base, xh, up, down, members.len()));
    }
    // Attach each small mark to the nearest line band it lies over.
    for m in &marks {
        let (mx, my) = ((m.x0 + m.x1) / 2.0, m.cy());
        let mut best: Option<(f32, usize, bool)> = None;
        for (k, l) in lines.iter().enumerate() {
            let (x0, x1, xline, base, xh) = (l.0, l.1, l.2, l.3, l.4);
            if mx < x0 - xh || mx > x1 + xh {
                continue;
            }
            let (dist, above) = if my < xline - 0.15 * xh {
                (xline - my, true)
            } else if my > base + 0.15 * xh {
                (my - base, false)
            } else {
                continue;
            };
            if dist > 1.1 * xh {
                continue;
            }
            if best.is_none_or(|b| dist < b.0) {
                best = Some((dist, k, above));
            }
        }
        if let Some((_, k, above)) = best {
            if above {
                lines[k].5 += 0.7;
            } else {
                lines[k].6 += 0.7;
            }
        }
    }
    for l in &lines {
        let (up, down) = (l.5, l.6);
        st.lines += 1;
        st.up_score += up;
        st.down_score += down;
        st.chars += l.7;
        if up > down * 1.3 && up >= 1.0 {
            st.up += 1;
        } else if down > up * 1.3 && down >= 1.0 {
            st.down += 1;
        }
    }
    st
}

/// Turns the line statistics into a verdict: Some(true) upright,
/// Some(false) upside down, None when unsure.
pub(super) fn verdict(st: &LineStats) -> Option<bool> {
    let votes = st.up + st.down;
    let evidence = st.up_score + st.down_score;
    if st.lines < 2 || votes < 2 || evidence < 6.0 {
        return None;
    }
    // ALL-CAPS text and number tables have hardly any ascenders/descenders.
    if evidence < st.chars as f64 * MIN_DENSITY {
        return None;
    }
    let (hi, lo) = (st.up_score.max(st.down_score), st.up_score.min(st.down_score));
    if hi < (lo + 1.0) * MIN_RATIO {
        return None;
    }
    let upright = st.up_score > st.down_score;
    let agree = if upright { st.up } else { st.down } as f64 / votes as f64;
    if agree < MIN_AGREE {
        return None;
    }
    Some(upright)
}

const MIN_DENSITY: f64 = 0.08;
const LINE_MIN_PROTRUDING: f64 = 0.15;
const MIN_RATIO: f64 = 1.8;
const MIN_AGREE: f64 = 0.7;
