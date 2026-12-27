//! The marks a line can begin with, and lines that are a mark as a whole.
use super::Mark;

pub(super) fn spaces(s: &str) -> (usize, usize) {
    // (columns, bytes)
    let mut cols = 0;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b' ' => cols += 1,
            b'\t' => cols += 4 - cols % 4,
            _ => return (cols, i),
        }
    }
    (cols, s.len())
}

/// Bytes that make up `cols` columns of the space at the start.
pub(super) fn skip_cols(s: &str, cols: usize) -> usize {
    let mut c = 0;
    for (i, b) in s.bytes().enumerate() {
        if c >= cols || !matches!(b, b' ' | b'\t') {
            return i;
        }
        c += if b == b'\t' { 4 - c % 4 } else { 1 };
    }
    s.len()
}

/// The quote marks at the start, at most `most`: (how many, bytes).
pub(super) fn quotes(s: &str, most: u8) -> (u8, usize) {
    let (mut n, mut at) = (0, 0);
    while n < most {
        let (cols, b) = spaces(&s[at..]);
        if cols > 3 || s.as_bytes().get(at + b) != Some(&b'>') {
            break;
        }
        at += b + 1;
        if s.as_bytes().get(at) == Some(&b' ') {
            at += 1;
        }
        n += 1;
    }
    (n, at)
}

pub(super) fn rule(s: &str) -> bool {
    let t = s.trim();
    let Some(c) = t.bytes().next().filter(|c| b"-*_".contains(c)) else { return false };
    t.bytes().all(|b| b == c || b == b' ' || b == b'\t') && t.bytes().filter(|b| *b == c).count() >= 3
}

/// A list mark at the start: (mark, its bytes without the space after it).
pub(super) fn marker(s: &str) -> Option<(Mark, usize)> {
    let b = s.as_bytes();
    let (m, n) = match b.first()? {
        b'-' | b'+' | b'*' => (Mark::Bullet, 1),
        b'0'..=b'9' => {
            let d = b.iter().take_while(|c| c.is_ascii_digit()).count();
            if d > 9 || !matches!(b.get(d), Some(b'.' | b')')) {
                return None;
            }
            (Mark::Number(s[..d].parse().ok()?), d + 1)
        }
        _ => return None,
    };
    matches!(b.get(n), None | Some(b' ' | b'\t')).then_some((m, n))
}

pub(super) fn head(s: &str) -> Option<(u8, usize)> {
    let n = s.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&n) || !matches!(s.as_bytes().get(n), None | Some(b' ' | b'\t')) {
        return None;
    }
    Some((n as u8, n + spaces(&s[n..]).1))
}

pub(super) fn fence(s: &str) -> Option<(u8, usize)> {
    let c = s.bytes().next().filter(|c| *c == b'`' || *c == b'~')?;
    let n = s.bytes().take_while(|b| *b == c).count();
    (n >= 3 && (c == b'~' || !s[n..].contains('`'))).then_some((c, n))
}

pub(super) fn html(s: &str) -> bool {
    let Some(r) = s.strip_prefix('<') else { return false };
    if r.starts_with("!--") || r.starts_with('?') || r.starts_with("!D") {
        return true;
    }
    let r = r.strip_prefix('/').unwrap_or(r);
    let n = r.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'-').count();
    r.starts_with(|c: char| c.is_ascii_alphabetic()) && matches!(r.as_bytes().get(n), None | Some(b' ' | b'>' | b'/' | b'\t'))
}
