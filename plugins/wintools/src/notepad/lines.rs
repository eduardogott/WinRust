//! Where the lines of a text begin: the numbers beside it, the status line and "go to line" count lines as the file has
//! them, however often the window breaks them.

/// The first character of every line. In the text control a line ends with one `\r`.
pub(super) fn starts(text: &[u16]) -> Vec<u32> {
    let mut v = Vec::with_capacity(text.len() / 32 + 1);
    v.push(0);
    v.extend(text.iter().enumerate().filter(|&(_, &c)| c == 13).map(|(i, _)| i as u32 + 1));
    v
}

/// The line a character is in, from 0.
pub(super) fn line_of(starts: &[u32], at: u32) -> usize {
    starts.partition_point(|&s| s <= at).saturating_sub(1)
}

/// What was typed for "go to line": a number from 1, no further than the last line. Spaces and separators of thousands are allowed.
pub(super) fn wanted(typed: &str, lines: u64) -> Option<u64> {
    let digits: String = typed.chars().filter(|c| !c.is_whitespace() && !matches!(c, '.' | ',' | '\'')).collect();
    let n: u64 = digits.parse().ok()?;
    Some(n.clamp(1, lines.max(1)))
}

/// How many digits the numbers need; three at least, so that the text does not jump at line 10 and 100.
pub(super) fn digits(lines: u64) -> i32 {
    (lines.max(1).ilog10() as i32 + 1).max(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_counted_as_in_the_file() {
        let s: Vec<u16> = "ab\r\rcd\r".encode_utf16().collect();
        let v = starts(&s);
        assert_eq!(v, [0, 3, 4, 7]);
        assert_eq!([0, 2, 3, 4, 6, 7, 99].map(|c| line_of(&v, c)), [0, 0, 1, 2, 2, 3, 3]);
        assert_eq!(starts(&[]), [0]);
    }

    #[test]
    fn go_to_line_takes_what_people_type() {
        assert_eq!([wanted(" 12 ", 50), wanted("1 200", 5000), wanted("1,200", 5000), wanted("99", 50), wanted("0", 50)], [Some(12), Some(1200), Some(1200), Some(50), Some(1)]);
        assert_eq!([wanted("", 5), wanted("x", 5), wanted("-3", 5)], [None; 3]);
        assert_eq!([digits(0), digits(999), digits(1000)], [3, 3, 4]);
    }
}
