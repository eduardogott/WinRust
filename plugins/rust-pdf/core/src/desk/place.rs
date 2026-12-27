//! Where the pages stand: one under the other for reading, side by side for sorting. All in pixels.

/// The pages under each other, in the middle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column { pub width: i32, pub height: i32, gap: i32, pages: Vec<(i32, i32, i32)> } // top, width, height

impl Column {
    /// `sizes` in points as they are seen, `scale` pixels for a point.
    pub fn new(sizes: impl Iterator<Item = (f32, f32)>, scale: f32, gap: i32) -> Column {
        let mut c = Column { gap, height: gap, ..Column::default() };
        for (w, h) in sizes {
            let (w, h) = (((w * scale).round() as i32).max(1), ((h * scale).round() as i32).max(1));
            c.pages.push((c.height, w, h));
            c.width = c.width.max(w + 2 * gap);
            c.height = c.height.saturating_add(h + gap);
        }
        c
    }

    /// The page in a view that is so wide: left, top, width, height.
    pub fn page(&self, i: usize, wide: i32) -> Option<(i32, i32, i32, i32)> {
        let (y, w, h) = *self.pages.get(i)?;
        Some(((self.width.max(wide) - w) / 2, y, w, h))
    }

    /// The pages that are seen between `top` and `top + high`.
    pub fn seen(&self, top: i32, high: i32) -> std::ops::Range<usize> {
        let a = self.pages.partition_point(|p| p.0 + p.2 <= top);
        a..self.pages.partition_point(|p| p.0 < top + high).max(a)
    }

    /// The page a point belongs to; between two of them, the nearer one.
    pub fn at(&self, y: i32) -> Option<usize> {
        let i = self.pages.partition_point(|p| p.0 + p.2 + self.gap / 2 <= y);
        (!self.pages.is_empty()).then(|| i.min(self.pages.len() - 1))
    }

    /// The page being read: the one that takes most of the view.
    pub fn main(&self, top: i32, high: i32) -> usize {
        self.seen(top, high).max_by_key(|i| { let p = self.pages[*i]; ((p.0 + p.2).min(top + high) - p.0.max(top), usize::MAX - i) }).unwrap_or(0)
    }
}

/// Pages side by side, in cells of one size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Board { pub cell: (i32, i32), pub columns: i32, pub count: usize, left: i32 }

impl Board {
    pub fn new(count: usize, cell: (i32, i32), wide: i32) -> Board {
        let columns = (wide / cell.0.max(1)).max(1);
        Board { cell, columns, count, left: (wide - columns * cell.0).max(0) / 2 }
    }

    pub fn height(&self) -> i32 {
        (self.count as i32).div_euclid(self.columns).saturating_add((self.count as i32 % self.columns != 0) as i32) * self.cell.1
    }

    /// Left and top of a cell.
    pub fn corner(&self, i: usize) -> (i32, i32) {
        let i = i as i32;
        (self.left + i % self.columns * self.cell.0, i / self.columns * self.cell.1)
    }

    pub fn at(&self, x: i32, y: i32) -> Option<usize> {
        let (c, r) = ((x - self.left).div_euclid(self.cell.0), y.div_euclid(self.cell.1));
        let i = (0..self.columns).contains(&c).then(|| r * self.columns + c).filter(|i| *i >= 0)? as usize;
        (i < self.count).then_some(i)
    }

    /// The gap that is nearest to a point: pages dropped there go before the page of that number.
    pub fn gap(&self, x: i32, y: i32) -> usize {
        let c = ((x - self.left + self.cell.0 / 2).div_euclid(self.cell.0)).clamp(0, self.columns);
        ((y.div_euclid(self.cell.1)).max(0) * self.columns + c).min(self.count as i32) as usize
    }

    pub fn seen(&self, top: i32, high: i32) -> std::ops::Range<usize> {
        let a = (top.div_euclid(self.cell.1).max(0) * self.columns).min(self.count as i32) as usize;
        a..(((top + high - 1).div_euclid(self.cell.1) + 1) * self.columns).clamp(a as i32, self.count as i32) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_of_pages() {
        let c = Column::new([(100.0, 200.0), (300.0, 100.0)].into_iter(), 2.0, 10);
        assert_eq!((c.width, c.height), (620, 630));
        assert_eq!((c.page(0, 700), c.page(1, 100), c.page(2, 1)), (Some((250, 10, 200, 400)), Some((10, 420, 600, 200)), None));
        assert_eq!((c.seen(0, 50), c.seen(405, 20), c.seen(0, 1000), c.seen(410, 5), c.seen(9000, 5)), (0..1, 0..2, 0..2, 1..1, 2..2));
        assert_eq!((c.at(-5), c.at(412), c.at(418), c.at(9000)), (Some(0), Some(0), Some(1), Some(1)));
        assert_eq!((c.main(0, 500), c.main(300, 400), Column::default().at(1), Column::default().main(0, 9)), (0, 1, None, 0));
    }

    #[test]
    fn a_board_of_pages() {
        let b = Board::new(7, (100, 150), 350);
        assert_eq!((b.columns, b.height(), b.corner(4)), (3, 450, (125, 150)));
        assert_eq!((b.at(130, 160), b.at(10, 10), b.at(130, 310), b.at(30, 310)), (Some(4), None, None, Some(6)));
        assert_eq!((b.gap(30, 10), b.gap(80, 10), b.gap(340, 10), b.gap(200, 900), b.gap(0, -5)), (0, 1, 3, 7, 0));
        assert_eq!((b.seen(0, 150), b.seen(149, 10), b.seen(300, 500)), (0..3, 0..6, 6..7));
        assert_eq!((Board::new(0, (100, 150), 50).height(), Board::new(0, (100, 150), 50).seen(0, 99)), (0, 0..0));
    }
}
