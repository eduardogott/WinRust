//! WCAG 2 contrast of two colours.
use super::{Rgb, linear};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Aaa,
    Aa,
    /// Only text from 24 px (bold: 18.7 px) on, and icons.
    Large,
    Fail,
}

fn luminance(c: Rgb) -> f64 {
    let [r, g, b] = c.unit().map(linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// 1 (the same) to 21 (black on white); the order does not matter.
pub fn ratio(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub fn level(ratio: f64) -> Level {
    match ratio {
        r if r >= 7.0 => Level::Aaa,
        r if r >= 4.5 => Level::Aa,
        r if r >= 3.0 => Level::Large,
        _ => Level::Fail,
    }
}

/// "4.49:1": cut, not rounded, so the number never says more than the level.
pub fn ratio_text(ratio: f64) -> String {
    format!("{:.2}:1", (ratio * 100.0 + 1e-6).floor() / 100.0)
}

#[cfg(test)]
mod tests {
    use super::super::{BLACK, WHITE};
    use super::*;

    #[test]
    fn known_ratios() {
        assert_eq!(ratio_text(ratio(BLACK, WHITE)), "21.00:1");
        assert_eq!(ratio(WHITE, BLACK), ratio(BLACK, WHITE));
        assert_eq!(ratio_text(ratio(WHITE, WHITE)), "1.00:1");
        // the well-known pair: #767676 is the lightest grey that passes on white
        assert_eq!(level(ratio(Rgb::from_hex(0x767676), WHITE)), Level::Aa);
        assert_eq!(level(ratio(Rgb::from_hex(0x777777), WHITE)), Level::Large);
        assert_eq!(ratio_text(ratio(Rgb::from_hex(0x777777), WHITE)), "4.47:1");
        assert_eq!(level(ratio(Rgb::from_hex(0x595959), WHITE)), Level::Aaa);
        assert_eq!(level(ratio(Rgb::from_hex(0xFFFF00), WHITE)), Level::Fail);
    }

    #[test]
    fn a_ratio_just_below_a_level_does_not_read_as_that_level() {
        assert_eq!((level(4.4999), ratio_text(4.4999).as_str()), (Level::Large, "4.49:1"));
        assert_eq!((level(7.0), ratio_text(7.0).as_str()), (Level::Aaa, "7.00:1"));
    }
}
