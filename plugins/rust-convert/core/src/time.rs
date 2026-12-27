//! Times as people type them.

/// "1:02:03.5", "2:03", "75" or "75,5" in seconds.
pub fn parse(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    let mut total = 0.0;
    for (i, p) in parts.iter().enumerate() {
        let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
        let last = i + 1 == parts.len();
        let ok = match p.split_once('.') {
            Some((a, b)) => last && digits(a) && digits(b),
            None => digits(p),
        };
        let n: f64 = if ok { p.parse().ok()? } else { return None };
        if i > 0 && n >= 60.0 {
            return None;
        }
        total = total * 60.0 + n;
    }
    (total < 1e7).then_some(total)
}

/// "1:02:03" or "2:03"; tenths only when asked for.
pub fn text(seconds: f64, tenths: bool) -> String {
    let t = (seconds.max(0.0) * 10.0).round() as u64;
    let t = if tenths { t } else { t / 10 * 10 };
    let (h, m, s) = (t / 36000, t / 600 % 60, t / 10 % 60);
    let end = if tenths && t % 10 > 0 { format!(".{}", t % 10) } else { String::new() };
    if h > 0 { format!("{h}:{m:02}:{s:02}{end}") } else { format!("{m}:{s:02}{end}") }
}

/// A number for FFmpeg, without an exponent or useless zeros.
pub fn number(n: f64) -> String {
    let s = format!("{n:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes() {
        for (s, v) in [("75", 75.0), ("1:15", 75.0), ("1:02:03.5", 3723.5), ("0:05,25", 5.25), (" 0 ", 0.0)] {
            assert_eq!(parse(s), Some(v), "{s}");
        }
        for s in ["", "a", "1:60", "1:2:3:4", "-5", "1.5:20", "1e3", "5.", ":5"] {
            assert_eq!(parse(s), None, "{s}");
        }
        assert_eq!((text(75.0, false), text(3723.54, true), text(59.96, true)), ("1:15".into(), "1:02:03.5".into(), "1:00".into()));
        assert_eq!((number(5.0), number(0.25), number(10.0)), ("5".into(), "0.25".into(), "10".into()));
    }
}
