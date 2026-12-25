//! Sizes and scaling of the GIF's pictures (pure, tested).

/// A GIF has no compression to speak of: more pixels than this and nobody can send it.
const MAX_SIDE: f64 = 1280.0;
const MAX_AREA: f64 = 1_000_000.0;

pub(super) fn size(w: usize, h: usize) -> (usize, usize) {
    let (fw, fh) = (w.max(1) as f64, h.max(1) as f64);
    let k = (MAX_SIDE / fw.max(fh)).min((MAX_AREA / (fw * fh)).sqrt()).min(1.0);
    let side = |v: f64| (v * k).round().max(1.0) as usize;
    (side(fw), side(fh))
}

/// The distance between the rows of a decoded picture. Decoders hand out whole blocks of 16 pixels, with the picture in the
/// upper left part. None: this is not a picture of that size.
pub(super) fn stride(bytes: usize, w: usize, h: usize) -> Option<usize> {
    let up = |v: usize| v.next_multiple_of(16);
    [(w, h), (w, up(h)), (up(w), h), (up(w), up(h))].into_iter().find(|&(w, h)| w * h * 4 == bytes).map(|(w, _)| w * 4)
}

/// For each target pixel the first source pixel under it and how much each of them counts (a target pixel is 256).
fn spans(from: usize, to: usize) -> Vec<(usize, Vec<u32>)> {
    (0..to).map(|i| {
        let edge = |i: usize| i as u64 * from as u64 * 256 / to as u64; // in 1/256 of a source pixel
        let (a, b) = (edge(i), edge(i + 1).max(edge(i) + 1));
        let (first, last) = ((a / 256) as usize, ((b - 1) / 256) as usize);
        let mut parts: Vec<u32> = (first..=last).map(|p| {
            let p = p as u64 * 256;
            ((b.min(p + 256) - a.max(p)) * 256 / (b - a)) as u32
        }).collect();
        let sum: u32 = parts.iter().sum();
        parts[0] += 256 - sum; // rounding: a white area has to stay white
        (first, parts)
    }).collect()
}

/// Scales BGRX pictures down, each target pixel the average of what is under it: thin lines of text get lighter, not lost.
pub(super) struct Shrink {
    from: (usize, usize),
    to: (usize, usize),
    x: Vec<(usize, Vec<u32>)>,
    y: Vec<(usize, Vec<u32>)>,
    rows: Vec<Vec<u32>>, // scaled in width, the ones the current target row needs
    out: Vec<u8>,
}

impl Shrink {
    pub(super) fn new(from: (usize, usize), to: (usize, usize)) -> Self {
        let (x, y) = (spans(from.0, to.0), spans(from.1, to.1));
        let most = y.iter().map(|s| s.1.len()).max().unwrap_or(1);
        Self { from, to, x, y, rows: vec![vec![0; to.0 * 3]; most], out: vec![0; to.0 * to.1 * 4] }
    }

    /// `px`: rows `stride` bytes apart, checked by the caller through `stride`.
    pub(super) fn run(&mut self, px: &[u8], stride: usize) -> &[u8] {
        let w = self.to.0;
        if self.from == self.to {
            for (row, out) in px.chunks(stride).zip(self.out.chunks_mut(w * 4)) {
                out.copy_from_slice(&row[..w * 4]);
            }
            return &self.out;
        }
        for ((first, parts), out) in self.y.iter().zip(self.out.chunks_mut(w * 4)) {
            for (n, row) in self.rows.iter_mut().take(parts.len()).enumerate() {
                let src = &px[(first + n) * stride..][..self.from.0 * 4];
                for ((from, parts), to) in self.x.iter().zip(row.chunks_mut(3)) {
                    for (c, to) in to.iter_mut().enumerate() {
                        *to = parts.iter().zip(src[from * 4 + c..].iter().step_by(4)).map(|(k, v)| k * *v as u32).sum();
                    }
                }
            }
            for (x, out) in out.chunks_mut(4).enumerate() {
                for c in 0..3 {
                    let sum: u32 = parts.iter().zip(&self.rows).map(|(k, row)| k * row[x * 3 + c]).sum();
                    out[c] = ((sum + 32_768) >> 16).min(255) as u8;
                }
            }
        }
        &self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_recordings_are_scaled_and_small_ones_are_not() {
        assert_eq!(size(640, 360), (640, 360));
        assert_eq!(size(1920, 1080), (1280, 720));
        assert_eq!(size(4096, 160), (1280, 50));
        let (w, h) = size(1200, 1600);
        assert!(w * h <= 1_001_000 && (w as f64 / h as f64 - 0.75).abs() < 0.01, "{w}x{h}");
    }

    #[test]
    fn padded_pictures_are_recognised() {
        assert_eq!(stride(642 * 360 * 4, 642, 360), Some(642 * 4));
        assert_eq!(stride(656 * 368 * 4, 642, 360), Some(656 * 4));
        assert_eq!(stride(1920 * 1088 * 4, 1920, 1080), Some(1920 * 4));
        assert_eq!(stride(100, 642, 360), None);
    }

    #[test]
    fn averages_and_leaves_flat_areas_alone() {
        // 6 x 4 in rows with 2 pixels of padding, the left half black and the right half white
        let px: Vec<u8> = (0..8 * 4).flat_map(|i| [if i % 8 < 3 { 0 } else { 255 }; 4]).collect();
        let mut s = Shrink::new((6, 4), (2, 2));
        assert_eq!(s.run(&px, 32).chunks(4).map(|p| p[0]).collect::<Vec<_>>(), [0, 255, 0, 255]);
        let mut s = Shrink::new((6, 4), (4, 3));
        let row: Vec<u8> = s.run(&px, 32).chunks(4).take(4).map(|p| p[1]).collect();
        assert_eq!((row[0], row[1], row[2], row[3]), (0, 0, 255, 255));
        let mut same = Shrink::new((6, 4), (6, 4));
        assert_eq!(same.run(&px, 32).chunks(4).take(6).map(|p| p[2]).collect::<Vec<_>>(), [0, 0, 0, 255, 255, 255]);
    }
}
