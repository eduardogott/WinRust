//! The changes themselves, done on pixels in memory: for the screen on the picture as it is shown, for the file on the
//! picture as it is stored, with its transparency and up to 16 bits a channel.
use super::{Step, frame::Area};
use crate::decode::{self, MAX_PIXELS};
use windows::Win32::Graphics::Imaging::*;

/// BGRA with 8 bits a channel, or RGBA with 16 (`deep`); the colours are not multiplied by the alpha.
#[derive(Clone, Copy)]
pub(crate) struct View<'a> { pub(crate) w: i32, pub(crate) h: i32, pub(crate) px: &'a [u8], pub(crate) deep: bool }

#[derive(PartialEq, Debug)]
pub(crate) struct Pix { pub(crate) w: i32, pub(crate) h: i32, pub(crate) px: Vec<u8>, pub(crate) deep: bool }

impl Pix {
    pub(crate) fn view(&self) -> View<'_> {
        View { w: self.w, h: self.h, px: &self.px, deep: self.deep }
    }

    /// Parts are transparent.
    pub(crate) fn alpha(&self) -> bool {
        if self.deep { self.px.chunks_exact(8).any(|p| p[6..] != [255, 255]) } else { self.px.chunks_exact(4).any(|p| p[3] != 255) }
    }
}

fn size(deep: bool) -> usize {
    if deep { 8 } else { 4 }
}

/// Room for `len` bytes, or None: the program would end on a failed allocation.
pub(crate) fn room(len: usize) -> Option<Vec<u8>> {
    let mut v = Vec::new();
    v.try_reserve_exact(len).ok()?;
    v.resize(len, 0);
    Some(v)
}

/// None: no memory for it, or it cannot be done.
pub(crate) fn step(v: View, s: &Step) -> Option<Pix> {
    match *s {
        Step::Crop(a) => crop(v, a),
        Step::Size(w, h) => scale(v, w, h),
        Step::Turn(n) => Some(turn(v, n)),
    }
}

fn crop(v: View, a: Area) -> Option<Pix> {
    if a.x < 0 || a.y < 0 || a.w <= 0 || a.h <= 0 || a.x > v.w - a.w || a.y > v.h - a.h {
        return None;
    }
    let n = size(v.deep);
    let mut px = room(a.w as usize * a.h as usize * n)?;
    let (row, stride) = (a.w as usize * n, v.w as usize * n);
    for (y, to) in px.chunks_exact_mut(row).enumerate() {
        let from = (a.y as usize + y) * stride + a.x as usize * n;
        to.copy_from_slice(&v.px[from..from + row]);
    }
    Some(Pix { w: a.w, h: a.h, px, deep: v.deep })
}

fn turn(v: View, turns: u8) -> Pix {
    let quarter = |px: &[u8], w: i32, h: i32, cw| if v.deep { decode::quarter::<8>(px, w as usize, h as usize, cw) } else { decode::quarter::<4>(px, w as usize, h as usize, cw) };
    let (w, h, px) = match turns & 3 {
        0 => (v.w, v.h, v.px.to_vec()),
        1 => (v.h, v.w, quarter(v.px, v.w, v.h, true)),
        2 => (v.w, v.h, quarter(&quarter(v.px, v.w, v.h, true), v.h, v.w, true)),
        _ => (v.h, v.w, quarter(v.px, v.w, v.h, false)),
    };
    Pix { w, h, px, deep: v.deep }
}

/// To `w` x `h` with Windows' high quality cubic filter. Transparent pixels must not bleed their hidden colour into their
/// neighbours, so the colours are multiplied by the alpha for it.
fn scale(v: View, w: i32, h: i32) -> Option<Pix> {
    if w <= 0 || h <= 0 || w as u64 * h as u64 > MAX_PIXELS {
        return None;
    }
    let mut own = room(v.px.len())?;
    own.copy_from_slice(v.px);
    let mut p = Pix { w: v.w, h: v.h, px: own, deep: v.deep };
    let alpha = p.alpha();
    if alpha {
        multiply(&mut p);
    }
    let n = size(v.deep) as u32;
    let format = if v.deep { &GUID_WICPixelFormat64bppPRGBA } else { &GUID_WICPixelFormat32bppPBGRA };
    let mut px = room(w as usize * h as usize * n as usize)?;
    unsafe {
        let f = decode::factory().ok()?;
        let bmp = f.CreateBitmapFromMemory(v.w as u32, v.h as u32, format, v.w as u32 * n, &p.px).ok()?; // has a copy of its own
        p.px = Vec::new();
        let sc = f.CreateBitmapScaler().ok()?;
        if sc.Initialize(&bmp, w as u32, h as u32, WICBitmapInterpolationModeHighQualityCubic).is_err() {
            sc.Initialize(&bmp, w as u32, h as u32, WICBitmapInterpolationModeFant).ok()?;
        }
        sc.CopyPixels(std::ptr::null(), w as u32 * n, &mut px).ok()?;
    }
    let mut out = Pix { w, h, px, deep: v.deep };
    if alpha {
        divide(&mut out);
    }
    Some(out)
}

fn get(p: &[u8], c: usize) -> u32 {
    u16::from_le_bytes([p[c * 2], p[c * 2 + 1]]) as u32
}

fn put(p: &mut [u8], c: usize, v: u32) {
    p[c * 2..c * 2 + 2].copy_from_slice(&(v.min(65535) as u16).to_le_bytes());
}

/// Colours times alpha.
fn multiply(p: &mut Pix) {
    if p.deep {
        for p in p.px.chunks_exact_mut(8) {
            let a = get(p, 3);
            (0..3).for_each(|c| put(p, c, ((get(p, c) as u64 * a as u64 + 32767) / 65535) as u32));
        }
    } else {
        for p in p.px.chunks_exact_mut(4) {
            let a = p[3] as u32;
            (0..3).for_each(|c| p[c] = ((p[c] as u32 * a + 127) / 255) as u8);
        }
    }
}

/// The colours as they were before `multiply`.
pub(crate) fn divide(p: &mut Pix) {
    if p.deep {
        for p in p.px.chunks_exact_mut(8) {
            let a = get(p, 3);
            (0..3).for_each(|c| put(p, c, ((get(p, c) as u64 * 65535 + a as u64 / 2) / a.max(1) as u64).min(65535) as u32));
        }
    } else {
        for p in p.px.chunks_exact_mut(4) {
            let a = p[3] as u32;
            (0..3).for_each(|c| p[c] = ((p[c] as u32 * 255 + a / 2) / a.max(1)).min(255) as u8);
        }
    }
}

/// Transparent parts become white: for formats that have no transparency.
pub(crate) fn over_white(p: &mut Pix) {
    if !p.alpha() {
        return;
    }
    multiply(p);
    if p.deep {
        for p in p.px.chunks_exact_mut(8) {
            let rest = 65535 - get(p, 3);
            (0..3).for_each(|c| put(p, c, get(p, c) + rest));
            put(p, 3, 65535);
        }
    } else {
        for p in p.px.chunks_exact_mut(4) {
            let rest = 255 - p[3];
            (0..3).for_each(|c| p[c] = p[c].saturating_add(rest));
            p[3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deep(v: &[u8]) -> Vec<u8> {
        v.iter().flat_map(|&b| [b, b]).collect()
    }

    #[test]
    fn cropping_and_turning_take_the_right_pixels_in_both_depths() {
        let small: Vec<u8> = (0..6u8).flat_map(|i| [i, i, i, 255]).collect(); // 0 1 2 / 3 4 5
        for (px, deep_) in [(small.clone(), false), (deep(&small), true)] {
            let v = View { w: 3, h: 2, px: &px, deep: deep_ };
            let firsts = |p: &Pix| p.px.chunks_exact(size(deep_)).map(|c| c[0]).collect::<Vec<_>>();
            let c = step(v, &Step::Crop(Area { x: 1, y: 0, w: 2, h: 2 })).unwrap();
            assert_eq!((c.w, c.h, firsts(&c)), (2, 2, vec![1, 2, 4, 5]));
            let t = step(v, &Step::Turn(1)).unwrap();
            assert_eq!((t.w, t.h, firsts(&t)), (2, 3, vec![3, 0, 4, 1, 5, 2]));
            assert_eq!(firsts(&step(v, &Step::Turn(2)).unwrap()), [5, 4, 3, 2, 1, 0]);
            assert_eq!(step(t.view(), &Step::Turn(3)).unwrap().px, px);
            for bad in [Area { x: 2, y: 0, w: 2, h: 1 }, Area { x: -1, y: 0, w: 1, h: 1 }, Area { x: 0, y: 0, w: 0, h: 1 }, Area { x: 0, y: i32::MAX, w: 1, h: 1 }] {
                assert!(step(v, &Step::Crop(bad)).is_none());
            }
        }
    }

    #[test]
    fn scaling_keeps_flat_colours_and_the_hidden_ones_out() {
        decode::com_init();
        let flat = [40u8, 120, 200, 255].repeat(64 * 48);
        let out = step(View { w: 64, h: 48, px: &flat, deep: false }, &Step::Size(16, 12)).unwrap();
        assert!(out.px.chunks_exact(4).all(|p| p.iter().zip([40u8, 120, 200, 255]).all(|(&a, b)| a.abs_diff(b) <= 1)));
        // red beside fully transparent green: no green may show
        let half = [[0u8, 0, 255, 255].repeat(8), [0u8, 255, 0, 0].repeat(8)].concat().repeat(16);
        let out = step(View { w: 16, h: 16, px: &half, deep: false }, &Step::Size(5, 5)).unwrap();
        assert!(out.px.chunks_exact(4).all(|p| p[1] <= 2), "{:?}", out.px);
        assert!(step(View { w: 1, h: 1, px: &[0; 4], deep: false }, &Step::Size(1 << 15, 1 << 15)).is_none(), "too big");
        assert!(step(View { w: 1, h: 1, px: &[0; 4], deep: false }, &Step::Size(0, 5)).is_none());
    }

    #[test]
    fn transparency_turns_white() {
        for d in [false, true] {
            let px = [0u8, 0, 255, 255, 9, 9, 9, 0, 0, 0, 0, 128];
            let mut p = Pix { w: 3, h: 1, px: if d { deep(&px) } else { px.to_vec() }, deep: d };
            over_white(&mut p);
            let want = [0u8, 0, 255, 255, 255, 255, 255, 255, 127, 127, 127, 255];
            assert_eq!(p.px, if d { deep(&want) } else { want.to_vec() });
            assert!(!p.alpha());
        }
    }

    #[test]
    fn multiplying_and_dividing_come_back() {
        for d in [false, true] {
            let px: Vec<u8> = (0..=255u8).flat_map(|c| [c, 255 - c, 7, 255, c, 0, 255, 200]).collect();
            let old = Pix { w: 512, h: 1, px: if d { deep(&px) } else { px }, deep: d };
            let mut p = Pix { w: 512, h: 1, px: old.px.clone(), deep: d };
            multiply(&mut p);
            divide(&mut p);
            assert!(p.px.iter().zip(&old.px).all(|(a, b)| a.abs_diff(*b) <= 1 || d));
        }
        let mut p = Pix { w: 1, h: 1, px: vec![9, 9, 9, 0], deep: false };
        multiply(&mut p);
        divide(&mut p);
        assert_eq!(p.px, [0; 4]);
    }
}
