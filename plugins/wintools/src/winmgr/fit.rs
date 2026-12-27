//! Where a saved window goes on the monitors that are here now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Monitor {
    pub name: String,
    pub area: Rect,
    /// The area without the taskbar and the bars.
    pub work: Rect,
}

/// A title bar is reachable when this much of its width, and some of its height, is on a screen.
const GRIP: i64 = 64;
const BAR: i64 = 32;

impl Rect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Rect {
        Rect { left, top, right, bottom }
    }

    pub fn moved(self, dx: i32, dy: i32) -> Rect {
        Rect::new(self.left.saturating_add(dx), self.top.saturating_add(dy), self.right.saturating_add(dx), self.bottom.saturating_add(dy))
    }

    fn width(self) -> i64 {
        (self.right as i64 - self.left as i64).max(0)
    }

    fn height(self) -> i64 {
        (self.bottom as i64 - self.top as i64).max(0)
    }

    /// Twice the centre, so that nothing is rounded.
    fn centre(self) -> (i64, i64) {
        (self.left as i64 + self.right as i64, self.top as i64 + self.bottom as i64)
    }
}

fn reachable(r: Rect, work: Rect) -> bool {
    let across = (r.right.min(work.right) as i64) - (r.left.max(work.left) as i64);
    let down = (r.top as i64 + BAR).min(work.bottom as i64) - (r.top.max(work.top) as i64);
    across >= GRIP.min(r.width()).max(1) && down >= BAR / 2
}

/// The monitor whose centre is closest to the rectangle's.
pub fn nearest(r: Rect, monitors: &[Monitor]) -> Option<usize> {
    let (x, y) = r.centre();
    (0..monitors.len()).min_by_key(|&i| {
        let (a, b) = monitors[i].work.centre();
        (x - a).pow(2).saturating_add((y - b).pow(2))
    })
}

/// Shrunk to the work area if need be, and moved inside it.
pub fn inside(r: Rect, work: Rect) -> Rect {
    let w = r.width().min(work.width());
    let h = r.height().min(work.height());
    let left = (r.left as i64).min(work.right as i64 - w).max(work.left as i64);
    let top = (r.top as i64).min(work.bottom as i64 - h).max(work.top as i64);
    Rect::new(left as i32, top as i32, (left + w) as i32, (top + h) as i32)
}

/// `saved` on the monitor `was`: it follows that monitor if it has been moved, and if no screen would show its title bar it
/// goes to the nearest one.
pub fn place(saved: Rect, was: &Monitor, monitors: &[Monitor]) -> Rect {
    let r = match monitors.iter().find(|m| m.name == was.name) {
        Some(m) => saved.moved(m.area.left.saturating_sub(was.area.left), m.area.top.saturating_sub(was.area.top)),
        None => saved,
    };
    if monitors.iter().any(|m| reachable(r, m.work)) {
        return r;
    }
    nearest(r, monitors).map_or(r, |i| inside(r, monitors[i].work))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, x: i32, w: i32) -> Monitor {
        Monitor { name: name.into(), area: Rect::new(x, 0, x + w, 1080), work: Rect::new(x, 0, x + w, 1040) }
    }

    #[test]
    fn a_window_that_can_be_reached_stays() {
        let m = [monitor("A", 0, 1920)];
        let r = Rect::new(-200, 100, 600, 700);
        assert_eq!(place(r, &m[0], &m), r);
    }

    #[test]
    fn a_lost_window_goes_to_the_nearest_monitor() {
        let two = [monitor("A", 0, 1920), monitor("B", 1920, 1280)];
        let gone = monitor("C", -1920, 1920);
        assert_eq!(place(Rect::new(-1800, 100, -1000, 700), &gone, &two), Rect::new(0, 100, 800, 700));
        assert_eq!(place(Rect::new(4000, 2000, 4800, 2600), &gone, &two), Rect::new(2400, 440, 3200, 1040));
        // bigger than the screen: shrunk to it
        assert_eq!(place(Rect::new(9000, 9000, 14000, 14000), &gone, &two), Rect::new(1920, 0, 3200, 1040));
        // above the screen, the title bar cannot be taken hold of
        assert_eq!(place(Rect::new(100, -500, 900, 300), &gone, &two), Rect::new(100, 0, 900, 800));
    }

    #[test]
    fn it_follows_its_monitor() {
        let now = [monitor("B", -1280, 1280), monitor("A", 0, 1920)];
        let was = monitor("B", 1920, 1280);
        assert_eq!(place(Rect::new(2000, 50, 2500, 500), &was, &now), Rect::new(-1200, 50, -700, 500));
    }

    #[test]
    fn odd_numbers_do_not_panic() {
        let m = [monitor("A", 0, 1920)];
        let r = Rect::new(i32::MIN, i32::MAX, i32::MAX, i32::MIN);
        place(r, &monitor("A", i32::MIN, 0), &m);
        place(r, &m[0], &[]);
    }
}
