//! The magnifier without a Windows call: its size, its place beside the pointer, and its pixels.
use crate::colour::Rgb;

/// Side of one magnified screen pixel at 100 % scale; the wheel goes through them.
pub const ZOOMS: [i32; 7] = [4, 6, 8, 12, 16, 24, 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Sizes in real pixels for the scale of one monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lens {
    /// Side of the square picture.
    pub view: i32,
    /// Side of one magnified pixel.
    pub cell: i32,
    /// Border and frame lines.
    pub line: i32,
    /// Height of the texts below the picture.
    pub info: i32,
    /// Distance from the pointer.
    pub gap: i32,
}

pub fn scale(v: i32, dpi: u32) -> i32 {
    (v as i64 * dpi.clamp(48, 960) as i64 / 96) as i32
}

impl Lens {
    pub fn new(zoom: usize, dpi: u32) -> Self {
        let px = |v| scale(v, dpi);
        Lens { view: px(200), cell: px(ZOOMS[zoom.min(ZOOMS.len() - 1)]).max(2), line: px(1).max(1), info: px(52), gap: px(20) }
    }

    pub fn size(&self) -> (i32, i32) {
        (self.view + 2 * self.line, self.view + self.info + 2 * self.line)
    }

    /// Beside the pointer, on the other side where the monitor ends, never past its edges.
    pub fn place(&self, (x, y): (i32, i32), m: Rect) -> Rect {
        let axis = |at: i32, start: i32, end: i32, size: i32| {
            let (after, before) = (at + self.gap, at - self.gap - size);
            let fits_after = after + size <= end;
            let v = if fits_after || (before < start && end - at >= at - start) { after } else { before };
            v.min(end - size).max(start)
        };
        let (w, h) = self.size();
        let (left, top) = (axis(x, m.left, m.right, w), axis(y, m.top, m.bottom, h));
        Rect { left, top, right: left + w, bottom: top + h }
    }

    /// The cell a picture coordinate is in (0 = the pixel under the pointer), and whether it is the cell's first line.
    fn cell_of(&self, at: i32) -> (i32, bool) {
        let from_middle = at - (self.view - self.cell) / 2;
        (from_middle.div_euclid(self.cell), from_middle.rem_euclid(self.cell) == 0)
    }

    /// Paints the picture (`view` x `view`, 0xRRGGBB) around the screen pixel `at`. `get` gives None beside the screens.
    pub fn draw(&self, out: &mut [u32], (x, y): (i32, i32), get: impl Fn(i32, i32) -> Option<Rgb>) {
        let n = self.view as usize;
        assert!(out.len() >= n * n);
        let grid = self.cell >= 6 * self.line;
        let cells: Vec<(i32, bool)> = (0..self.view).map(|i| self.cell_of(i)).collect();
        for (row, &(cy, ly)) in out.chunks_exact_mut(n).zip(&cells) {
            for (p, &(cx, lx)) in row.iter_mut().zip(&cells) {
                *p = match get(x + cx, y + cy) {
                    Some(c) if grid && (lx || ly) => grid_line(c).hex(),
                    Some(c) => c.hex(),
                    None => if (cx + cy) & 1 == 0 { 0x202020 } else { 0x2C2C2C },
                };
            }
        }
        self.mark(out);
    }

    /// The frame around the middle pixel: white inside black, seen on every colour. It does not cover the pixel itself.
    fn mark(&self, out: &mut [u32]) {
        let start = (self.view - self.cell) / 2;
        for (by, colour) in [(2 * self.line, 0x000000), (self.line, 0xFFFFFF)] {
            let (a, b) = (start - by, start + self.cell + by);
            for i in a..b {
                for t in 0..self.line {
                    for (x, y) in [(i, a + t), (i, b - 1 - t), (a + t, i), (b - 1 - t, i)] {
                        if (0..self.view).contains(&x) && (0..self.view).contains(&y) {
                            out[(y * self.view + x) as usize] = colour;
                        }
                    }
                }
            }
        }
    }
}

/// A little darker on light colours, a little lighter on dark ones.
fn grid_line(c: Rgb) -> Rgb {
    let light = c.r as u32 * 299 + c.g as u32 * 587 + c.b as u32 * 114 > 128_000;
    let to = |v: u8| if light { v - v / 6 } else { v + (255 - v) / 6 };
    Rgb { r: to(c.r), g: to(c.g), b: to(c.b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn covers(r: Rect, (x, y): (i32, i32)) -> bool {
        (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y)
    }

    #[test]
    fn it_stays_on_the_monitor_and_beside_the_pointer() {
        let left = Rect { left: -2560, top: -300, right: 0, bottom: 1140 };
        let small = Rect { left: 0, top: 0, right: 640, bottom: 480 };
        for (m, dpi) in [(HD, 96), (HD, 192), (left, 144), (small, 96)] {
            let l = Lens::new(3, dpi);
            for x in (m.left..m.right).step_by(7).chain([m.right - 1]) {
                for y in (m.top..m.bottom).step_by(7).chain([m.bottom - 1]) {
                    let r = l.place((x, y), m);
                    assert!(r.left >= m.left && r.top >= m.top && r.right <= m.right && r.bottom <= m.bottom, "{x} {y} {r:?}");
                    assert!(!covers(r, (x, y)), "{x} {y} {r:?}");
                }
            }
        }
        let l = Lens::new(3, 96);
        assert_eq!(l.place((100, 100), HD), Rect { left: 120, top: 120, right: 120 + 202, bottom: 120 + 254 });
        assert_eq!(l.place((1900, 1070), HD).right, 1880, "flipped at the corner");
    }

    #[test]
    fn a_monitor_smaller_than_the_magnifier_does_not_break_it() {
        let r = Lens::new(6, 960).place((50, 50), Rect { left: 0, top: 0, right: 100, bottom: 100 });
        assert_eq!((r.left, r.top), (0, 0));
    }

    #[test]
    fn the_middle_shows_the_pixel_under_the_pointer_at_every_zoom_and_scale() {
        // every screen pixel has a colour of its own
        let get = |x: i32, y: i32| Some(Rgb { r: x as u8, g: y as u8, b: 200 });
        for zoom in 0..ZOOMS.len() {
            for dpi in [96, 120, 144, 192, 288] {
                let l = Lens::new(zoom, dpi);
                let mut out = vec![0; (l.view * l.view) as usize];
                l.draw(&mut out, (70, 90), get);
                let mid = l.view / 2;
                assert_eq!(out[(mid * l.view + mid) as usize], get(70, 90).unwrap().hex(), "{zoom} {dpi}");
                let next = mid + 2 * l.cell; // two on: past the frame
                assert_eq!(out[(mid * l.view + next) as usize], get(72, 90).unwrap().hex(), "{zoom} {dpi}");
            }
        }
    }

    #[test]
    fn beside_the_screens_there_is_a_pattern_and_the_frame_is_seen_on_white() {
        let l = Lens::new(4, 96);
        let mut out = vec![0; (l.view * l.view) as usize];
        l.draw(&mut out, (0, 0), |x, y| (x >= 0 && y >= 0).then_some(Rgb::from_hex(0xFFFFFF)));
        assert!(matches!(out[0], 0x202020 | 0x2C2C2C));
        let start = (l.view - l.cell) / 2;
        assert_eq!(out[((start - 1) * l.view + start) as usize], 0xFFFFFF);
        assert_eq!(out[((start - 2) * l.view + start) as usize], 0x000000);
    }

    #[test]
    fn odd_scales_do_not_overflow() {
        for dpi in [0, 1, u32::MAX] {
            let l = Lens::new(usize::MAX, dpi);
            assert!(l.view > 0 && l.cell >= 2 && l.line >= 1);
        }
    }
}
