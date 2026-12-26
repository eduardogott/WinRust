//! The picture: 32-bit pixels in memory (0xAARRGGBB, the colours not multiplied by the alpha) and work on parts of it.

/// 800 MB of pixels: more is refused instead of ending the program on a failed allocation.
pub const MAX_PIXELS: u64 = 200_000_000;
/// No side longer than this: i32 coordinates keep room for zoom and scrolling.
pub const MAX_SIDE: i32 = 100_000;

pub const WHITE: u32 = 0xFFFF_FFFF;
pub const BLACK: u32 = 0xFF00_0000;

/// A rectangle of pixels; empty when a side is not positive.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Area { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

impl Area {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Area {
        Area { x, y, w, h }
    }

    /// The one that holds both pixels, in any order.
    pub fn of(a: (i32, i32), b: (i32, i32)) -> Area {
        let (x, y) = (a.0.min(b.0), a.1.min(b.1));
        Area { x, y, w: a.0.max(b.0) - x + 1, h: a.1.max(b.1) - y + 1 }
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn right(self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub fn has(self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    pub fn cut(self, o: Area) -> Area {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Area { x, y, w: (self.right().min(o.right()) - x).max(0), h: (self.bottom().min(o.bottom()) - y).max(0) }
    }

    /// The smallest one around both; an empty one adds nothing.
    pub fn with(self, o: Area) -> Area {
        if self.is_empty() || o.is_empty() {
            return if self.is_empty() { o } else { self };
        }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Area { x, y, w: self.right().max(o.right()) - x, h: self.bottom().max(o.bottom()) - y }
    }

    pub fn grown(self, by: i32) -> Area {
        Area { x: self.x - by, y: self.y - by, w: self.w + 2 * by, h: self.h + 2 * by }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Canvas { pub w: i32, pub h: i32, pub px: Vec<u32> }

/// May a picture have this size?
pub fn fits(w: i64, h: i64) -> bool {
    w > 0 && h > 0 && w <= MAX_SIDE as i64 && h <= MAX_SIDE as i64 && (w * h) as u64 <= MAX_PIXELS
}

/// Room for `n` pixels, or None: the program would end on a failed allocation.
pub fn room(n: usize, colour: u32) -> Option<Vec<u32>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).ok()?;
    v.resize(n, colour);
    Some(v)
}

impl Canvas {
    pub fn new(w: i32, h: i32, colour: u32) -> Option<Canvas> {
        if !fits(w as i64, h as i64) {
            return None;
        }
        Some(Canvas { w, h, px: room(w as usize * h as usize, colour)? })
    }

    pub fn whole(&self) -> Area {
        Area::new(0, 0, self.w, self.h)
    }

    fn at(&self, x: i32, y: i32) -> usize {
        y as usize * self.w as usize + x as usize
    }

    pub fn get(&self, x: i32, y: i32) -> Option<u32> {
        self.whole().has(x, y).then(|| self.px[self.at(x, y)])
    }

    /// Pixels `x0..x1` of a line; the caller keeps them inside.
    pub fn row(&self, y: i32, x0: i32, x1: i32) -> &[u32] {
        let at = self.at(x0, y);
        &self.px[at..at + (x1 - x0) as usize]
    }

    pub fn row_mut(&mut self, y: i32, x0: i32, x1: i32) -> &mut [u32] {
        let at = self.at(x0, y);
        &mut self.px[at..at + (x1 - x0) as usize]
    }

    /// The part of the picture in `a`, cut to the picture. None: nothing there, or no memory.
    pub fn copy(&self, a: Area) -> Option<Canvas> {
        let a = a.cut(self.whole());
        let mut out = Canvas::new(a.w, a.h, 0)?;
        for y in 0..a.h {
            out.row_mut(y, 0, a.w).copy_from_slice(self.row(a.y + y, a.x, a.right()));
        }
        Some(out)
    }

    /// The picture in a frame of `w` x `h` with the upper left corner in place: cut, or with `colour` in what is new.
    pub fn framed(&self, w: i32, h: i32, colour: u32) -> Option<Canvas> {
        let mut out = Canvas::new(w, h, colour)?;
        let both = self.whole().cut(out.whole());
        for y in 0..both.h {
            out.row_mut(y, 0, both.w).copy_from_slice(self.row(y, 0, both.w));
        }
        Some(out)
    }

    pub fn has_alpha(&self) -> bool {
        self.px.iter().any(|&p| p >> 24 != 255)
    }

    /// Every pixel with its colours turned round; the alpha stays. Twice is nothing.
    pub fn invert(&mut self) {
        self.px.iter_mut().for_each(|p| *p ^= 0x00FF_FFFF);
    }

    /// Shades of grey, as bright as the colours look.
    pub fn grey(&mut self) {
        for p in &mut self.px {
            let [b, g, r, _] = p.to_le_bytes().map(u32::from);
            let v = (r * 299 + g * 587 + b * 114 + 500) / 1000;
            *p = *p & 0xFF00_0000 | v << 16 | v << 8 | v;
        }
    }

    /// As the formats without transparency keep it.
    #[cfg(test)]
    pub fn over_white(&mut self) {
        self.px.iter_mut().filter(|p| **p >> 24 != 255).for_each(|p| *p = blend(WHITE, *p, 255));
    }
}

/// `src` put over `dst`, `cover` (0..=255) of the pixel covered by it.
pub fn blend(dst: u32, src: u32, cover: u8) -> u32 {
    let a = ((src >> 24) * cover as u32 + 127) / 255;
    if a == 0 {
        return dst;
    }
    let under = dst >> 24;
    if a == 255 {
        return src | 0xFF00_0000;
    }
    let (d, s) = (dst.to_le_bytes(), src.to_le_bytes());
    let mut out = [0u8; 4];
    if under == 255 {
        for c in 0..3 {
            out[c] = ((s[c] as u32 * a + d[c] as u32 * (255 - a) + 127) / 255) as u8;
        }
        out[3] = 255;
    } else {
        // the weights of both colours in the result, times 255
        let (ws, wd) = (a * 255, under * (255 - a));
        let sum = ws + wd;
        for c in 0..3 {
            out[c] = ((s[c] as u32 * ws + d[c] as u32 * wd + sum / 2) / sum) as u8;
        }
        out[3] = ((sum + 127) / 255) as u8;
    }
    u32::from_le_bytes(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas() {
        let a = Area::of((5, 7), (2, 3));
        assert_eq!(a, Area::new(2, 3, 4, 5));
        assert!(a.has(5, 7) && !a.has(6, 7));
        assert_eq!(a.cut(Area::new(4, 0, 10, 4)), Area::new(4, 3, 2, 1));
        assert!(a.cut(Area::new(20, 20, 5, 5)).is_empty());
        assert_eq!(a.with(Area::new(0, 0, 1, 1)), Area::new(0, 0, 6, 8));
        assert_eq!((a.with(Area::default()), Area::default().with(a)), (a, a));
        assert_eq!(a.grown(1), Area::new(1, 2, 6, 7));
    }

    #[test]
    fn a_picture_too_large_is_refused_before_it_takes_memory() {
        assert!(!fits(0, 5) && !fits(-3, -3) && !fits(i32::MAX as i64, i32::MAX as i64) && !fits(100_000, 100_000));
        assert!(fits(20_000, 10_000) && !fits(20_000, 10_001));
        assert!(Canvas::new(0, 1, 0).is_none() && Canvas::new(i32::MAX, 2, 0).is_none());
    }

    #[test]
    fn parts_and_frames() {
        let c = Canvas { w: 3, h: 2, px: vec![1, 2, 3, 4, 5, 6] };
        assert_eq!(c.copy(Area::new(1, 0, 9, 9)).unwrap(), Canvas { w: 2, h: 2, px: vec![2, 3, 5, 6] });
        assert!(c.copy(Area::new(3, 0, 1, 1)).is_none());
        assert_eq!(c.framed(2, 3, 9).unwrap().px, [1, 2, 4, 5, 9, 9]);
        assert_eq!((c.get(2, 1), c.get(3, 0), c.get(0, -1)), (Some(6), None, None));
    }

    #[test]
    fn blending() {
        assert_eq!(blend(WHITE, BLACK, 0), WHITE);
        assert_eq!(blend(WHITE, BLACK, 255), BLACK);
        assert_eq!(blend(WHITE, BLACK, 128), 0xFF7F_7F7F);
        assert_eq!(blend(0, 0xFF12_3456, 128), 0x8012_3456, "over nothing the colour stays whole");
        assert_eq!(blend(0x80FF_0000, 0x8000_00FF, 255) >> 24, 192);
        let mut c = Canvas { w: 2, h: 1, px: vec![0, 0xFF00_00FF] };
        assert!(c.has_alpha());
        c.over_white();
        assert_eq!(c.px, [WHITE, 0xFF00_00FF]);
    }

    #[test]
    fn colours_change_and_the_alpha_does_not() {
        let mut c = Canvas { w: 2, h: 1, px: vec![0x40FF_0010, 0xFF80_8080] };
        let before = c.clone();
        c.invert();
        assert_eq!(c.px, [0x4000_FFEF, 0xFF7F_7F7F]);
        c.invert();
        assert_eq!(c, before);
        c.grey();
        assert_eq!(c.px, [0x404E_4E4E, 0xFF80_8080]);
    }
}
