//! Rectangles on a page and quarter turns.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x0: f32, pub y0: f32, pub x1: f32, pub y1: f32 }

impl Rect {
    pub fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect { x0: x0.min(x1), y0: y0.min(y1), x1: x0.max(x1), y1: y0.max(y1) }
    }

    pub fn w(&self) -> f32 {
        self.x1 - self.x0
    }

    pub fn h(&self) -> f32 {
        self.y1 - self.y0
    }

    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }

    /// The smallest one around both.
    pub fn with(&self, o: Rect) -> Rect {
        Rect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }

    /// How far a point is from it; 0 inside.
    pub fn distance(&self, x: f32, y: f32) -> (f32, f32) {
        ((self.x0 - x).max(x - self.x1).max(0.0), (self.y0 - y).max(y - self.y1).max(0.0))
    }

    pub fn moved(&self, dx: f32, dy: f32) -> Rect {
        Rect { x0: self.x0 + dx, y0: self.y0 + dy, x1: self.x1 + dx, y1: self.y1 + dy }
    }
}

/// Quarter turns clockwise, 0..=3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Turn(u8);

impl Turn {
    pub fn new(quarters: i32) -> Turn {
        Turn(quarters.rem_euclid(4) as u8)
    }

    pub fn quarters(self) -> i32 {
        self.0 as i32
    }

    pub fn then(self, o: Turn) -> Turn {
        Turn((self.0 + o.0) % 4)
    }

    pub fn back(self) -> Turn {
        Turn((4 - self.0) % 4)
    }

    pub fn size(self, (w, h): (f32, f32)) -> (f32, f32) {
        if self.0 % 2 == 1 { (h, w) } else { (w, h) }
    }

    /// Where a point of a page of `size` is once the page is turned.
    pub fn point(self, (x, y): (f32, f32), (w, h): (f32, f32)) -> (f32, f32) {
        match self.0 {
            1 => (h - y, x),
            2 => (w - x, h - y),
            3 => (y, w - x),
            _ => (x, y),
        }
    }

    pub fn rect(self, r: Rect, size: (f32, f32)) -> Rect {
        let (a, b) = (self.point((r.x0, r.y0), size), self.point((r.x1, r.y1), size));
        Rect::new(a.0, a.1, b.0, b.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_and_its_way_back_are_nothing() {
        let size = (200.0, 300.0);
        for q in 0..4 {
            let t = Turn::new(q);
            let r = Rect::new(10.0, 20.0, 50.0, 90.0);
            assert_eq!(t.back().rect(t.rect(r, size), t.size(size)), r, "{q}");
            assert_eq!(t.then(t.back()), Turn::default());
        }
        assert_eq!(Turn::new(1).point((0.0, 0.0), size), (300.0, 0.0));
        assert_eq!(Turn::new(-1), Turn::new(3));
    }
}
