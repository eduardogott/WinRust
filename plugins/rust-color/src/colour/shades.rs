//! Lighter and darker versions of a colour.
use super::{Rgb, from_hsl, gamma, hsl, lab_linear, oklab};

pub const SHADES: usize = 11;

/// From dark to light in even steps for the eye; the colour itself is in the middle.
pub fn shades(c: Rgb) -> [Rgb; SHADES] {
    let mid = (SHADES / 2) as i32;
    let lab = oklab(c);
    std::array::from_fn(|i| {
        let step = i as i32 - mid;
        if step == 0 {
            return c;
        }
        // towards black (0) or white (1), never quite there
        let t = step.abs() as f64 / (mid + 1) as f64;
        let end = if step < 0 { 0.0 } else { 1.0 };
        let v = [lab[0] + (end - lab[0]) * t, lab[1] * (1.0 - t), lab[2] * (1.0 - t)];
        Rgb::from_unit(lab_linear(v).map(|v| gamma(v.clamp(0.0, 1.0))))
    })
}

/// The lightness slider. It keeps hue and saturation while they cannot be seen: black has none, and moving back up from
/// it must give the old colour, not a grey.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    hue: f64,
    sat: f64,
    shown: Rgb,
}

impl Tone {
    pub fn new(c: Rgb) -> Self {
        let [hue, sat, _] = hsl(c);
        Tone { hue, sat, shown: c }
    }
    /// The colour was set by something else than this slider.
    pub fn follow(&mut self, c: Rgb) {
        if c != self.shown {
            *self = Tone::new(c);
        }
    }
    /// Lightness in percent.
    pub fn percent(&self) -> i32 {
        (hsl(self.shown)[2] * 100.0).round() as i32
    }
    pub fn set(&mut self, percent: i32) -> Rgb {
        if percent != self.percent() {
            self.shown = from_hsl([self.hue, self.sat, percent.clamp(0, 100) as f64 / 100.0]);
        }
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BLACK, WHITE};
    use super::*;

    #[test]
    fn shades_get_lighter_step_by_step_with_the_colour_in_the_middle() {
        for hex in [0x3366CC, 0xFF0000, 0x00FF00, 0x808080, 0x102030, 0xFFFF00] {
            let c = Rgb::from_hex(hex);
            let s = shades(c);
            assert_eq!(s[SHADES / 2], c);
            assert!(s.windows(2).all(|p| oklab(p[0])[0] < oklab(p[1])[0]), "{hex:06X}: {s:?}");
        }
        assert_eq!(shades(BLACK)[0], BLACK);
        assert_eq!(shades(WHITE)[SHADES - 1], WHITE);
    }

    #[test]
    fn the_slider_comes_back_from_black_and_white_with_the_same_hue() {
        let c = Rgb::from_hex(0x3366CC);
        let mut t = Tone::new(c);
        assert_eq!(t.percent(), 50);
        assert_eq!(t.set(0), BLACK);
        assert_eq!(t.set(100), WHITE);
        assert_eq!(t.set(50), c);
        assert_eq!(t.set(140), WHITE);
    }

    #[test]
    fn the_same_percent_does_not_move_the_colour() {
        let c = Rgb::from_hex(0x3467CB); // its lightness is not a whole percent
        let mut t = Tone::new(c);
        assert_eq!(t.set(t.percent()), c);
    }

    #[test]
    fn another_colour_takes_over_the_hue() {
        let mut t = Tone::new(Rgb::from_hex(0x3366CC));
        t.set(0);
        t.follow(BLACK); // its own
        assert_eq!(t.set(50), Rgb::from_hex(0x3366CC));
        t.follow(Rgb::from_hex(0xFF0000));
        assert_eq!(t.set(25), Rgb::from_hex(0x800000));
    }
}
