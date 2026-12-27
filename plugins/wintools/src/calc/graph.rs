//! A graph without its window: formulas of x, the view (zoom, drag), the grid, and the lines to draw. Pure.
use super::eval::{chars, parse};

pub struct Formula {
    s: Vec<char>,
    radians: bool,
}

impl Formula {
    /// None where the text is no formula at any x. A leading "y=" is fine.
    pub fn new(text: &str, decimal_comma: bool, radians: bool) -> Option<Formula> {
        let mut s = chars(&text.to_lowercase(), decimal_comma)?;
        if s.starts_with(&['y', '=']) {
            s.drain(..2);
        }
        let f = Formula { s, radians };
        [0.5, 1.0, 2.0, 0.0, -1.5, 3.0, 100.0, -100.0, 1e6, -1e6].iter().any(|&x| f.at(x).is_some()).then_some(f)
    }

    pub fn at(&self, x: f64) -> Option<f64> {
        parse(&self.s, Some(x), self.radians).map(|n| n.v)
    }
}

/// What is seen: the point in the middle and the pixels per unit (the same both ways).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub width: f64,
    pub height: f64,
}

const MOST_AWAY: f64 = 1e9;

impl View {
    pub const HOME: View = View { x: 0.0, y: 0.0, scale: 40.0, width: 1.0, height: 1.0 };

    pub fn x_at(&self, px: f64) -> f64 {
        self.x + (px - self.width / 2.0) / self.scale
    }

    pub fn y_at(&self, py: f64) -> f64 {
        self.y - (py - self.height / 2.0) / self.scale
    }

    pub fn px(&self, x: f64) -> f64 {
        self.width / 2.0 + (x - self.x) * self.scale
    }

    pub fn py(&self, y: f64) -> f64 {
        self.height / 2.0 - (y - self.y) * self.scale
    }

    /// The content moves along with the mouse.
    pub fn drag(&mut self, dx: f64, dy: f64) {
        self.x = (self.x - dx / self.scale).clamp(-MOST_AWAY, MOST_AWAY);
        self.y = (self.y + dy / self.scale).clamp(-MOST_AWAY, MOST_AWAY);
    }

    /// `factor` > 1 comes closer; what is under (px, py) stays there.
    pub fn zoom(&mut self, px: f64, py: f64, factor: f64) {
        let (x, y) = (self.x_at(px), self.y_at(py));
        self.scale = (self.scale * factor).clamp(1e-4, 1e7);
        self.x = (x - (px - self.width / 2.0) / self.scale).clamp(-MOST_AWAY, MOST_AWAY);
        self.y = (y + (py - self.height / 2.0) / self.scale).clamp(-MOST_AWAY, MOST_AWAY);
    }

    /// The grid's step: 1, 2 or 5 times a power of ten, at least `apart` pixels.
    pub fn step(&self, apart: f64) -> f64 {
        let least = apart / self.scale;
        let ten = 10f64.powf(least.log10().floor());
        [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * ten).find(|&s| s >= least).unwrap_or(ten * 10.0)
    }

    /// Where grid lines cross an axis between the two values.
    pub fn marks(&self, from: f64, to: f64, step: f64) -> impl Iterator<Item = f64> {
        let first = (from / step).ceil();
        (0..200).map(move |i| (first + i as f64) * step).take_while(move |&v| v <= to)
    }
}

/// Whether the curve really goes from one sample to the next: at a jump or a pole the gap does not close however
/// near the two points come.
fn joined(f: &Formula, v: &View, (mut x0, mut p0): (f64, f64), (mut x1, mut p1): (f64, f64)) -> bool {
    for _ in 0..24 {
        if (p1 - p0).abs() <= 2.0 {
            return true;
        }
        let m = (x0 + x1) / 2.0;
        let Some(pm) = f.at(m).map(|y| v.py(y)) else { return false };
        if (pm - p0).abs() > (p1 - pm).abs() {
            (x1, p1) = (m, pm);
        } else {
            (x0, p0) = (m, pm);
        }
    }
    false
}

/// The unbroken pieces of the curve in pixels, a sample per column.
pub fn lines(f: &Formula, v: &View) -> Vec<Vec<(i32, i32)>> {
    let mut all: Vec<Vec<(i32, i32)>> = vec![];
    let mut piece = vec![];
    let mut last: Option<(f64, f64)> = None;
    for column in 0..=(v.width as i32).clamp(0, 8192) {
        let x = v.x_at(column as f64);
        let now = f.at(x).map(|y| (x, v.py(y)));
        let broken = match (last, now) {
            (Some(a), Some(b)) => (b.1 - a.1).abs() > 8.0 && !joined(f, v, a, b),
            _ => true,
        };
        if broken && !piece.is_empty() {
            all.push(std::mem::take(&mut piece));
        }
        if let Some((_, py)) = now {
            // GDI takes no huge coordinates; this far out nothing is seen anyway
            piece.push((column, py.clamp(-v.height, 2.0 * v.height) as i32));
        }
        last = now;
    }
    if !piece.is_empty() {
        all.push(piece);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(s: &str) -> Formula {
        Formula::new(s, false, true).unwrap()
    }

    #[test]
    fn formulas() {
        for (s, at_2) in [("x", 2.0), ("y = 2x+1", 5.0), ("x^2", 4.0), ("-x^2", -4.0), ("3(x+1)", 9.0), ("xx", 4.0), ("2x^2", 8.0), ("0x+1", 1.0), ("sqrt(x*8)", 4.0), ("abs(-x)", 2.0), ("2pi", 2.0 * std::f64::consts::PI)] {
            assert_eq!(f(s).at(2.0), Some(at_2), "{s}");
        }
        assert!(f("sin(x)").at(std::f64::consts::PI).unwrap().abs() < 1e-9);
        assert!((Formula::new("sin x", false, false).unwrap().at(90.0).unwrap() - 1.0).abs() < 1e-9);
        assert_eq!(f("1/x").at(0.0), None);
        assert_eq!(f("ln x").at(-1.0), None);
        assert_eq!(Formula::new("0,5x", true, true).unwrap().at(4.0), Some(2.0));
        for bad in ["", "y=", "x+", "hello", "(x", "z", &"(".repeat(5000)] {
            assert!(Formula::new(bad, false, true).is_none(), "{bad}");
        }
        // the calculator itself knows no x
        assert_eq!(super::super::eval::eval("2x"), None);
    }

    fn view() -> View {
        View { width: 400.0, height: 300.0, ..View::HOME }
    }

    #[test]
    fn poles_are_gaps_and_steep_curves_are_not() {
        assert_eq!(lines(&f("1/x"), &view()).len(), 2);
        assert_eq!(lines(&f("tan(x)"), &view()).len(), 5);
        assert_eq!(lines(&f("100x"), &view()).len(), 1);
        assert_eq!(lines(&f("x^9"), &view()).len(), 1);
        // a pole between two columns
        assert_eq!(lines(&f("1/(x-0.0101)"), &view()).len(), 2);
        assert_eq!(lines(&f("sqrt(x)"), &view()).len(), 1);
        assert!(lines(&f("sqrt(x-50)"), &view()).is_empty());
    }

    #[test]
    fn zoom_keeps_the_point_and_drag_moves() {
        let mut v = view();
        let before = (v.x_at(100.0), v.y_at(50.0));
        v.zoom(100.0, 50.0, 2.0);
        assert!((v.x_at(100.0) - before.0).abs() < 1e-9 && (v.y_at(50.0) - before.1).abs() < 1e-9 && v.scale == 80.0);
        let at = v.px(1.0);
        v.drag(10.0, -20.0);
        assert!((v.px(1.0) - at - 10.0).abs() < 1e-9);
        for _ in 0..200 {
            v.zoom(0.0, 0.0, 0.5);
        }
        assert!(v.scale > 0.0 && v.x.is_finite() && v.marks(-1e9, 1e9, v.step(60.0)).count() <= 200);
        assert_eq!([view().step(60.0), View { scale: 1000.0, ..view() }.step(60.0)], [2.0, 0.1]);
    }
}
