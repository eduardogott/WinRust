//! The colours of one GIF frame: median cut (at the place that leaves the least error) over a histogram with 5 bits a channel (pure, tested).
//! A colour is the average of its pixels, so the flat areas of a window keep their exact colour.

const BINS: usize = 1 << 15;
const UNKNOWN: u16 = u16::MAX;

pub(super) type Rgb = [i32; 3];

#[derive(Clone, Copy, Default)]
struct Bin {
    n: u32,
    sum: [u32; 3],
    first: [u8; 3],
    mixed: bool, // it has shades that one entry would flatten
}

impl Bin {
    fn mean(&self, c: usize) -> i32 {
        ((self.sum[c] + self.n / 2) / self.n.max(1)) as i32
    }
}

fn bin(c: Rgb) -> usize {
    ((c[0] >> 3) << 10 | (c[1] >> 3) << 5 | c[2] >> 3) as usize
}

/// Counts pixels. Kept from frame to frame, so that its memory is asked for once.
pub(super) struct Histogram {
    bins: Vec<Bin>,
    used: Vec<u16>,
}

impl Histogram {
    pub(super) fn new() -> Self {
        Self { bins: vec![Bin::default(); BINS], used: Vec::new() }
    }

    pub(super) fn clear(&mut self) {
        for i in self.used.drain(..) {
            self.bins[i as usize] = Bin::default();
        }
    }

    pub(super) fn add(&mut self, c: Rgb) {
        let i = bin(c);
        let b = &mut self.bins[i];
        if b.n == 0 {
            self.used.push(i as u16);
            b.first = c.map(|v| v as u8);
        }
        b.mixed |= c.iter().zip(b.first).any(|(a, b)| (a - b as i32).abs() > 2);
        b.n += 1;
        for (sum, c) in b.sum.iter_mut().zip(c) {
            *sum += c as u32;
        }
    }

    /// At most `max` colours for what was counted.
    pub(super) fn palette(&self, max: usize) -> Palette {
        let mut order = self.used.clone();
        let mut boxes: Vec<(usize, usize)> = if order.is_empty() { Vec::new() } else { vec![(0, order.len())] };
        let mut worth: Vec<(f64, usize)> = boxes.iter().map(|&(a, b)| self.error(&order[a..b])).collect();
        while boxes.len() < max {
            let Some(at) = (0..boxes.len()).filter(|&i| boxes[i].1 - boxes[i].0 > 1).max_by(|&i, &j| worth[i].0.total_cmp(&worth[j].0)) else { break };
            let ((a, b), axis) = (boxes[at], worth[at].1);
            let part = &mut order[a..b];
            part.sort_unstable_by_key(|&i| self.bins[i as usize].mean(axis));
            let cut = self.cut(part, axis);
            let halves = [(a, a + cut), (a + cut, b)];
            let measured = halves.map(|(a, b)| self.error(&order[a..b]));
            (boxes[at], worth[at]) = (halves[0], measured[0]);
            boxes.push(halves[1]);
            worth.push(measured[1]);
        }
        let exact = boxes.iter().all(|&(a, b)| b - a == 1) && self.used.iter().all(|&i| !self.bins[i as usize].mixed);
        let colors: Vec<Rgb> = boxes.iter().map(|&(a, b)| {
            let (mut n, mut sum) = (0u64, [0u64; 3]);
            for &i in &order[a..b] {
                let bin = &self.bins[i as usize];
                n += bin.n as u64;
                for (sum, s) in sum.iter_mut().zip(bin.sum) { *sum += s as u64; }
            }
            sum.map(|s| ((s + n / 2) / n.max(1)) as i32)
        }).collect();
        let mut nearest = vec![UNKNOWN; BINS];
        for &i in &self.used {
            let b = &self.bins[i as usize];
            nearest[i as usize] = closest(&colors, [b.mean(0), b.mean(1), b.mean(2)]);
        }
        Palette { colors, nearest, exact }
    }

    /// The squared error of showing a box in its average colour, and the channel with the most of it.
    fn error(&self, bins: &[u16]) -> (f64, usize) {
        let (mut n, mut sum, mut sq) = (0.0, [0.0; 3], [0.0; 3]);
        for &i in bins {
            let b = &self.bins[i as usize];
            let k = b.n as f64;
            n += k;
            for c in 0..3 {
                let v = b.sum[c] as f64 / k;
                sum[c] += k * v;
                sq[c] += k * v * v;
            }
        }
        let e: [f64; 3] = std::array::from_fn(|c| (sq[c] - sum[c] * sum[c] / n).max(0.0));
        let axis = (0..3).max_by(|&a, &b| e[a].total_cmp(&e[b])).unwrap_or(0);
        (e.iter().sum(), axis)
    }

    /// Where to cut a sorted box so that the least error is left. The middle would lose a small button in its own colour
    /// to a large, uneven background.
    fn cut(&self, part: &[u16], axis: usize) -> usize {
        let of = |i: u16| { let b = &self.bins[i as usize]; (b.n as f64, b.sum[axis] as f64) };
        let (n, sum) = part.iter().fold((0.0, 0.0), |a, &i| { let b = of(i); (a.0 + b.0, a.1 + b.1) });
        let (mut left, mut best) = ((0.0, 0.0), (f64::MIN, 1));
        for (at, &i) in part.iter().enumerate().take(part.len() - 1) {
            let b = of(i);
            left = (left.0 + b.0, left.1 + b.1);
            let gain = left.1 * left.1 / left.0 + (sum - left.1) * (sum - left.1) / (n - left.0);
            if gain > best.0 {
                best = (gain, at + 1);
            }
        }
        best.1
    }
}

fn closest(colors: &[Rgb], c: Rgb) -> u16 {
    let far = |p: &Rgb| (0..3).map(|i| (p[i] - c[i]).pow(2)).sum::<i32>();
    colors.iter().enumerate().min_by_key(|(_, p)| far(p)).map_or(0, |(i, _)| i as u16)
}

pub(super) struct Palette {
    pub(super) colors: Vec<Rgb>,
    pub(super) exact: bool, // every pixel gets its own colour: nothing to dither
    nearest: Vec<u16>, // by bin
}

impl Palette {
    /// The entry closest to `c` (0..=255 a channel).
    pub(super) fn index(&mut self, c: Rgb) -> u8 {
        let i = bin(c);
        if self.nearest[i] == UNKNOWN {
            self.nearest[i] = closest(&self.colors, c.map(|v| v & !7 | 4)); // made by dithering: the middle of its bin
        }
        self.nearest[i] as u8
    }

    pub(super) fn bytes(&self) -> Vec<u8> {
        self.colors.iter().flat_map(|c| c.map(|v| v as u8)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette(colors: impl IntoIterator<Item = Rgb>, max: usize) -> Palette {
        let mut h = Histogram::new();
        colors.into_iter().for_each(|c| h.add(c));
        h.palette(max)
    }

    #[test]
    fn few_colours_are_kept_exactly() {
        let ui = [[32, 32, 32], [255, 255, 255], [0, 120, 215], [255, 69, 58]];
        let mut p = palette(ui.iter().flat_map(|&c| std::iter::repeat_n(c, 1000)), 255);
        assert!(p.exact);
        assert_eq!(p.colors.len(), 4);
        for c in ui {
            let i = p.index(c);
            assert_eq!(p.colors[i as usize], c);
        }
    }

    #[test]
    fn a_small_spot_survives_beside_a_large_gradient() {
        let ramp = (0..200_000).map(|i| [i % 400 / 2, 128 + i / 1600, 200 - i % 400 / 4]);
        let mut p = palette(ramp.chain(std::iter::repeat_n([250, 20, 20], 60)), 64);
        assert_eq!((p.colors.len(), p.exact), (64, false));
        let i = p.index([250, 20, 20]);
        let got = p.colors[i as usize];
        assert!((got[0] - 250).abs() < 12 && got[1] < 40, "{got:?}");
    }

    #[test]
    fn the_histogram_starts_over_and_nothing_gives_nothing() {
        let mut h = Histogram::new();
        assert!(h.palette(255).colors.is_empty());
        h.add([1, 2, 3]);
        h.clear();
        h.add([200, 0, 0]);
        assert_eq!(h.palette(255).colors, [[200, 0, 0]]);
    }
}
