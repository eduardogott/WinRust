//! A GIF written frame by frame: only what changed since the last one is stored, as a rectangle with see-through holes.
//! Memory is a few pictures however long the film is (pure, tested).
use super::palette::{Histogram, Palette, Rgb};
use gif::{DisposalMethod, Encoder, EncodingError, Frame, Repeat};
use std::io::Write;

/// Hundredths of a second between frames: 12.5 a second. Browsers slow down anything faster than 2.
pub(super) const STEP: i64 = 8;
/// The video's own noise: a channel this close to what is shown is the same picture.
const NOISE: i32 = 6;
const LONGEST: i64 = 60_000; // a frame's time has 16 bits

pub(super) struct Film<W: Write> {
    out: Encoder<W>,
    size: (usize, usize),
    shown: Vec<u8>, // BGRX of what a viewer has on screen, before its colours were reduced
    next: Option<(Frame<'static>, i64)>, // its length is known when the one after it comes
    counts: Histogram,
}

impl<W: Write> Film<W> {
    pub(super) fn new(out: W, w: usize, h: usize) -> Result<Self, EncodingError> {
        let mut out = Encoder::new(out, w as u16, h as u16, &[])?;
        out.set_repeat(Repeat::Infinite)?;
        Ok(Self { out, size: (w, h), shown: Vec::new(), next: None, counts: Histogram::new() })
    }

    /// The picture (BGRX, no gaps between rows) shown from `at` on, in hundredths of a second.
    pub(super) fn push(&mut self, px: &[u8], at: i64) -> Result<(), EncodingError> {
        let (w, h) = self.size;
        assert_eq!(px.len(), w * h * 4);
        let first = self.shown.is_empty();
        if first {
            self.shown = vec![0; px.len()];
        }
        let Some(area) = (if first { Some((0, 0, w, h)) } else { changes(&self.shown, px, w) }) else { return Ok(()) };
        let frame = self.frame(px, area, first);
        self.flush(at)?;
        self.next = Some((frame, at));
        Ok(())
    }

    fn frame(&mut self, px: &[u8], (l, t, r, b): (usize, usize, usize, usize), first: bool) -> Frame<'static> {
        let w = self.size.0;
        self.counts.clear();
        let mut new = vec![first; (r - l) * (b - t)];
        for (y, row) in (t..b).zip(new.chunks_mut(r - l)) {
            for (x, new) in (l..r).zip(row) {
                let i = (y * w + x) * 4;
                *new |= differs(&self.shown[i..i + 3], &px[i..i + 3]);
                if *new {
                    self.shown[i..i + 3].copy_from_slice(&px[i..i + 3]);
                    self.counts.add(rgb(px, i));
                }
            }
        }
        let mut palette = self.counts.palette(255);
        let hole = palette.colors.len() as u8; // one entry more, behind the colours
        let at = |x: usize, y: usize| rgb(px, ((t + y) * w + l + x) * 4);
        let buffer = dither(&mut palette, r - l, at, &new, hole);
        let mut colors = palette.bytes();
        if !first {
            colors.extend([0; 3]);
        }
        Frame {
            left: l as u16, top: t as u16, width: (r - l) as u16, height: (b - t) as u16,
            transparent: (!first).then_some(hole), palette: Some(colors), buffer: buffer.into(), dispose: DisposalMethod::Keep, ..Frame::default()
        }
    }

    /// Writes the waiting frame, which is shown until `until`.
    fn flush(&mut self, until: i64) -> Result<(), EncodingError> {
        let Some((mut frame, from)) = self.next.take() else { return Ok(()) };
        let mut left = (until - from).max(STEP);
        loop {
            frame.delay = left.min(LONGEST) as u16;
            self.out.write_frame(&frame)?;
            left -= LONGEST;
            if left <= 0 {
                return Ok(());
            }
            // nothing moves for more than ten minutes: the time goes on with one see-through pixel
            frame = Frame { width: 1, height: 1, transparent: Some(0), palette: Some(vec![0; 6]), buffer: vec![0].into(), dispose: DisposalMethod::Keep, ..Frame::default() };
        }
    }

    pub(super) fn finish(mut self, end: i64) -> Result<W, EncodingError> {
        self.flush(end)?;
        self.out.into_inner()
    }
}

fn rgb(px: &[u8], i: usize) -> Rgb {
    [px[i + 2] as i32, px[i + 1] as i32, px[i] as i32]
}

fn differs(a: &[u8], b: &[u8]) -> bool {
    a.iter().zip(b).any(|(a, b)| (*a as i32 - *b as i32).abs() > NOISE)
}

/// The rectangle (right and bottom exclusive) around everything that differs, None when nothing does.
fn changes(old: &[u8], new: &[u8], w: usize) -> Option<(usize, usize, usize, usize)> {
    let mut area: Option<(usize, usize, usize, usize)> = None;
    for (y, (old, new)) in old.chunks(w * 4).zip(new.chunks(w * 4)).enumerate() {
        if old == new {
            continue; // most rows: compared as memory
        }
        let changed = |x: &usize| differs(&old[x * 4..x * 4 + 3], &new[x * 4..x * 4 + 3]);
        let Some(first) = (0..w).find(changed) else { continue };
        let last = (0..w).rev().find(changed).unwrap_or(first);
        let (l, t, r, _) = area.unwrap_or((first, y, last + 1, y));
        area = Some((l.min(first), t, r.max(last + 1), y + 1));
    }
    area
}

/// Palette entries for the pixels that are `new`, `hole` for the others. The error of each pixel goes on to its neighbours
/// (Floyd-Steinberg) when the palette cannot hold the picture; a picture of few colours stays clean.
fn dither(palette: &mut Palette, w: usize, at: impl Fn(usize, usize) -> Rgb, new: &[bool], hole: u8) -> Vec<u8> {
    let mut out = vec![hole; new.len()];
    let (mut here, mut below) = (vec![[0i32; 3]; w + 2], vec![[0i32; 3]; w + 2]); // sixteenths, one entry of margin on each side
    for (y, (row, new)) in out.chunks_mut(w).zip(new.chunks(w)).enumerate() {
        for x in (0..w).filter(|&x| new[x]) {
            let want = at(x, y);
            if palette.exact {
                row[x] = palette.index(want);
                continue;
            }
            let c: Rgb = std::array::from_fn(|i| (want[i] + here[x + 1][i] / 16).clamp(0, 255));
            row[x] = palette.index(c);
            let got = palette.colors[row[x] as usize];
            for i in 0..3 {
                let e = c[i] - got[i];
                here[x + 2][i] += e * 7;
                below[x][i] += e * 3;
                below[x + 1][i] += e * 5;
                below[x + 2][i] += e;
            }
        }
        std::mem::swap(&mut here, &mut below);
        below.fill([0; 3]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 40;
    const H: usize = 30;

    fn flat(c: [u8; 3]) -> Vec<u8> {
        [c[2], c[1], c[0], 0].repeat(W * H)
    }

    fn put(px: &mut [u8], x: usize, y: usize, c: [u8; 3]) {
        px[(y * W + x) * 4..][..3].copy_from_slice(&[c[2], c[1], c[0]]);
    }

    /// Plays the file: each frame's rectangle and length, and the RGB on screen after it.
    fn play(bytes: &[u8]) -> Vec<((u16, u16, u16, u16), u16, Vec<u8>)> {
        let mut o = gif::DecodeOptions::new();
        o.set_color_output(gif::ColorOutput::RGBA);
        let mut d = o.read_info(bytes).unwrap();
        assert_eq!((d.width() as usize, d.height() as usize), (W, H));
        let (mut screen, mut out) = (vec![0u8; W * H * 3], Vec::new());
        while let Some(f) = d.read_next_frame().unwrap() {
            for (i, p) in f.buffer.chunks(4).enumerate().filter(|(_, p)| p[3] != 0) {
                let (x, y) = (f.left as usize + i % f.width as usize, f.top as usize + i / f.width as usize);
                screen[(y * W + x) * 3..][..3].copy_from_slice(&p[..3]);
            }
            out.push(((f.left, f.top, f.width, f.height), f.delay, screen.clone()));
        }
        out
    }

    fn near(rgb: &[u8], bgrx: &[u8], by: i32) -> bool {
        rgb.chunks(3).zip(bgrx.chunks(4)).all(|(a, b)| (0..3).all(|c| (a[c] as i32 - b[2 - c] as i32).abs() <= by))
    }

    #[test]
    fn only_what_changed_is_stored_and_the_rest_stays() {
        let mut film = Film::new(Vec::new(), W, H).unwrap();
        let one = flat([30, 30, 34]);
        let mut two = one.clone();
        for (x, y) in [(5, 7), (6, 7), (12, 9)] {
            put(&mut two, x, y, [255, 69, 58]);
        }
        film.push(&one, 0).unwrap();
        film.push(&one, 8).unwrap(); // the same picture: the first one stays longer
        film.push(&two, 24).unwrap();
        let mut noisy = two.clone();
        noisy.iter_mut().for_each(|v| *v = v.saturating_add(3));
        film.push(&noisy, 32).unwrap(); // the video's noise is no change
        film.push(&one, 40).unwrap();
        let shots = play(&film.finish(50).unwrap());
        assert_eq!(shots.iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(), [((0, 0, 40, 30), 24), ((5, 7, 8, 3), 16), ((5, 7, 8, 3), 10)]);
        for (shot, want) in shots.iter().zip([&one, &two, &one]) {
            assert!(near(&shot.2, want, 0));
        }
    }

    #[test]
    fn many_colours_are_dithered_to_the_same_average() {
        let mut film = Film::new(Vec::new(), W, H).unwrap();
        let px: Vec<u8> = (0..W * H).flat_map(|i| { let (x, y) = (i % W, i / W); [(x * 6) as u8, (y * 8) as u8, ((x + y) * 3) as u8, 0] }).collect();
        film.push(&px, 0).unwrap();
        let shots = play(&film.finish(8).unwrap());
        assert!(near(&shots[0].2, &px, 40));
        for c in 0..3 {
            let got: i64 = shots[0].2.iter().skip(c).step_by(3).map(|v| *v as i64).sum();
            let want: i64 = px.iter().skip(2 - c).step_by(4).map(|v| *v as i64).sum();
            assert!((got - want).abs() < (W * H) as i64, "channel {c}: {got} for {want}");
        }
    }

    #[test]
    fn a_picture_that_stands_for_a_long_time_keeps_its_time() {
        let mut film = Film::new(Vec::new(), W, H).unwrap();
        film.push(&flat([9, 9, 9]), 0).unwrap();
        let shots = play(&film.finish(150_000).unwrap());
        assert_eq!(shots.iter().map(|s| s.1 as u32).sum::<u32>(), 150_000);
        assert!(near(&shots[2].2, &flat([9, 9, 9]), 0));
    }
}
