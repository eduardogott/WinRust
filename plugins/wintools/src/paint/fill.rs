//! The bucket: everything of a like colour that hangs together with a pixel, line by line and without recursion.
use super::canvas::Canvas;
use super::layer::Layer;

/// No channel of the two colours differs by more than `tolerance`.
fn like(a: u32, b: u32, tolerance: u8) -> bool {
    a == b || (tolerance > 0 && a.to_le_bytes().iter().zip(b.to_le_bytes()).all(|(x, y)| x.abs_diff(y) <= tolerance))
}

/// Which pixels were taken, a bit each.
struct Seen { bits: Vec<u64>, w: usize }

impl Seen {
    fn has(&self, x: i32, y: i32) -> bool {
        let i = y as usize * self.w + x as usize;
        self.bits[i / 64] >> (i % 64) & 1 != 0
    }

    fn add(&mut self, x: i32, y: i32) {
        let i = y as usize * self.w + x as usize;
        self.bits[i / 64] |= 1 << (i % 64);
    }
}

/// Fills from `at` with `colour`. Nothing outside the picture.
pub fn flood(l: &mut Layer, c: &mut Canvas, at: (i32, i32), colour: u32, tolerance: u8) {
    let Some(from) = c.get(at.0, at.1) else { return };
    let mut seen = Seen { bits: vec![0; (c.w as usize * c.h as usize).div_ceil(64)], w: c.w as usize };
    let mut todo = vec![at];
    while let Some((x, y)) = todo.pop() {
        if seen.has(x, y) {
            continue;
        }
        let (mut x0, mut x1) = (x, x + 1);
        {
            let line = c.row(y, 0, c.w);
            while x0 > 0 && like(line[x0 as usize - 1], from, tolerance) && !seen.has(x0 - 1, y) {
                x0 -= 1;
            }
            while x1 < c.w && like(line[x1 as usize], from, tolerance) && !seen.has(x1, y) {
                x1 += 1;
            }
        }
        (x0..x1).for_each(|x| seen.add(x, y));
        l.row(c, y, x0, x1, |_, _, _| colour);
        // one seed for every run above and below
        for ny in [y - 1, y + 1] {
            if ny < 0 || ny >= c.h {
                continue;
            }
            let line = c.row(ny, 0, c.w);
            let mut inside = false;
            for x in x0..x1 {
                let open = like(line[x as usize], from, tolerance) && !seen.has(x, ny);
                if open && !inside {
                    todo.push((x, ny));
                }
                inside = open;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(s: &str) -> Canvas {
        let lines: Vec<&str> = s.split_whitespace().collect();
        Canvas { w: lines[0].len() as i32, h: lines.len() as i32, px: s.split_whitespace().flat_map(|l| l.bytes().map(u32::from)).collect() }
    }

    fn filled(s: &str, at: (i32, i32), tolerance: u8) -> String {
        let mut c = picture(s);
        flood(&mut Layer::default(), &mut c, at, b'*' as u32, tolerance);
        c.px.chunks(c.w as usize).map(|l| l.iter().map(|p| *p as u8 as char).collect::<String>()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn goes_round_corners_and_not_through_walls() {
        assert_eq!(filled("..#.. .##.# .#... .###. .....", (0, 0), 0), "**#** *##*# *#*** *###* *****");
        assert_eq!(filled("..#.. .#... #....", (0, 0), 0), "**#.. *#... #....", "a diagonal is a wall");
        assert_eq!(filled("..#.. .#... #....", (4, 1), 0), "..#** .#*** #****");
    }

    #[test]
    fn the_same_colour_ends_and_the_outside_is_nothing() {
        assert_eq!(filled("*** ***", (1, 1), 0), "*** ***");
        assert_eq!(filled("ab", (5, 0), 0), "ab");
        assert_eq!(filled("ab", (0, -1), 9), "ab");
    }

    #[test]
    fn tolerance_counts_from_the_first_pixel() {
        assert_eq!(filled("abcdefg", (0, 0), 0), "*bcdefg");
        assert_eq!(filled("abcdefg", (0, 0), 3), "****efg");
        assert_eq!(filled("abcdefg", (3, 0), 1), "ab***fg");
        assert!(like(0xFF10_2030, 0xFF12_1E30, 2) && !like(0xFF10_2030, 0xFC10_2030, 2));
    }

    #[test]
    fn a_large_area_needs_no_deep_stack() {
        let mut c = Canvas::new(1000, 1000, 7).unwrap();
        // a comb: every second column a wall with one hole
        for x in (1..1000).step_by(2) {
            (0..1000).filter(|y| *y != if x % 4 == 1 { 0 } else { 999 }).for_each(|y| c.row_mut(y, x, x + 1)[0] = 1);
        }
        let mut l = Layer::default();
        flood(&mut l, &mut c, (0, 500), 9, 0);
        assert_eq!(c.px.iter().filter(|p| **p == 9).count(), 500 * 1000 + 500);
        assert!(c.px.iter().all(|p| *p != 7));
        l.restore(&mut c);
        assert!(c.px.iter().all(|p| *p != 9));
    }
}
