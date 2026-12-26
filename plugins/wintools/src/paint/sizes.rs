//! Sizes as a person types them: "800x600", "800 × 600", "50%", "800x" (the other side follows).
use super::canvas::fits;

/// The size meant by `s` for a picture of `w` x `h`; None: not a size, or none a picture may have.
pub fn parse(s: &str, (w, h): (i32, i32)) -> Option<(i32, i32)> {
    let s = s.trim();
    let part = |old: i32, by: f64| ((old as f64 * by).round() as i64).max(1);
    let (nw, nh) = if let Some(p) = s.strip_suffix('%') {
        let p: f64 = p.trim().replace(',', ".").parse().ok()?;
        if !(p > 0.0 && p < 1e6) {
            return None;
        }
        (part(w, p / 100.0), part(h, p / 100.0))
    } else {
        // Latin and Cyrillic letters, the sign, or just a gap
        let (a, b) = s.split_once(['x', 'X', 'х', 'Х', '×', '*']).or_else(|| s.split_once(char::is_whitespace))?;
        match (number(a)?, number(b)?) {
            (Some(a), Some(b)) => (a as i64, b as i64),
            (Some(a), None) => (a as i64, part(h, a as f64 / w as f64)),
            (None, Some(b)) => (part(w, b as f64 / h as f64), b as i64),
            (None, None) => return None,
        }
    };
    fits(nw, nh).then_some((nw as i32, nh as i32))
}

/// None: no number. Some(None): left out.
fn number(s: &str) -> Option<Option<u32>> {
    let s = s.trim();
    if s.is_empty() { Some(None) } else { s.parse().ok().map(Some) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_people_type() {
        let p = |s| parse(s, (400, 300));
        assert_eq!([p("800x600"), p(" 800 X 600 "), p("800 × 600"), p("800х600"), p("800 600")], [Some((800, 600)); 5]);
        assert_eq!([p("50%"), p("50 %"), p("12,5%"), p("0.01%")], [Some((200, 150)), Some((200, 150)), Some((50, 38)), Some((1, 1))]);
        assert_eq!([p("800x"), p("x600")], [Some((800, 600)); 2]);
        assert_eq!([p(""), p("x"), p("abc"), p("-5x5"), p("0x5"), p("NaN%"), p("-3%"), p("1e9%"), p("99999999999x5"), p("90000x90000")], [None; 10]);
    }
}
