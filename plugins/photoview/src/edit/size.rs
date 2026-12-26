//! Sizes typed into the resize window. No Windows calls.
use crate::decode::MAX_PIXELS;

/// More than any of the formats takes (JPEG ends here).
const MAX_SIDE: i64 = 65_000;

/// What the list offers: parts of the size, and lengths of the longer side.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Preset { Percent(i32), Long(i32) }

pub(crate) const PRESETS: [Preset; 10] = [
    Preset::Percent(75), Preset::Percent(50), Preset::Percent(25), Preset::Percent(200),
    Preset::Long(3840), Preset::Long(2560), Preset::Long(1920), Preset::Long(1280), Preset::Long(1024), Preset::Long(640),
];

/// The other side for the one that was typed, in the proportions `a : b` (typed : other).
pub(crate) fn linked(typed: i32, a: i32, b: i32) -> i32 {
    ((typed as i64 * b as i64 * 2 + a.max(1) as i64) / (a.max(1) as i64 * 2)).clamp(1, i32::MAX as i64) as i32
}

pub(crate) fn percent((w, h): (i32, i32), p: f64) -> (i32, i32) {
    let side = |v: i32| (v as f64 * p / 100.0).round().clamp(1.0, 1e9) as i32;
    (side(w), side(h))
}

pub(crate) fn preset((w, h): (i32, i32), p: Preset) -> (i32, i32) {
    match p {
        Preset::Percent(p) => percent((w, h), p as f64),
        Preset::Long(n) if w >= h => (n, linked(n, w, h)),
        Preset::Long(n) => (linked(n, h, w), n),
    }
}

/// Room for the pixels and a side no format refuses.
pub(crate) fn possible((w, h): (i32, i32)) -> bool {
    (1..=MAX_SIDE).contains(&(w as i64)) && (1..=MAX_SIDE).contains(&(h as i64)) && w as u64 * h as u64 <= MAX_PIXELS
}

/// A percentage as typed, with a point or a comma.
pub(crate) fn parse_percent(s: &str) -> Option<f64> {
    s.trim().trim_end_matches('%').trim_end().replace(',', ".").parse().ok().filter(|p: &f64| p.is_finite() && *p > 0.0)
}

/// How large the new size is, with a digit after the point only when it is needed.
pub(crate) fn percent_text(new: i32, old: i32) -> String {
    let s = format!("{:.1}", new as f64 * 100.0 / old.max(1) as f64);
    s.strip_suffix(".0").map(String::from).unwrap_or(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sides_stay_linked_and_never_vanish() {
        assert_eq!([linked(2000, 4000, 3000), linked(1, 4000, 10), linked(333, 1000, 667), linked(i32::MAX, 1, i32::MAX)], [1500, 1, 222, i32::MAX]);
        assert_eq!(percent((4000, 3000), 33.3), (1332, 999));
        assert_eq!(percent((3, 1), 1.0), (1, 1));
        assert_eq!(preset((4000, 3000), Preset::Long(1920)), (1920, 1440));
        assert_eq!(preset((3000, 4000), Preset::Long(1920)), (1440, 1920));
        assert_eq!(preset((3000, 4000), Preset::Percent(25)), (750, 1000));
    }

    #[test]
    fn impossible_sizes_are_known() {
        assert!(possible((1, 65_000)) && possible((15_000, 15_000)));
        assert!(![(0, 5), (5, -1), (65_001, 1), (20_000, 20_000)].iter().any(|&s| possible(s)));
    }

    #[test]
    fn percentages_read_with_either_comma() {
        assert_eq!([" 50 % ", "12,5", "33.3"].map(parse_percent), [Some(50.0), Some(12.5), Some(33.3)]);
        assert_eq!(["", "0", "-5", "x", "inf", "nan"].map(parse_percent), [None; 6]);
        assert_eq!([percent_text(1500, 3000), percent_text(1, 3)], ["50", "33.3"]);
    }
}
