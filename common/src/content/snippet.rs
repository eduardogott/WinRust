//! The line a match is on, cut to what a result row can show. Pure.
use std::ops::Range;

const BEFORE: usize = 32;
const AFTER: usize = 120;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snippet {
    pub line: usize, // from 1
    pub text: String,
    pub mark: Range<usize>, // the match, in bytes of `text`
}

/// Characters that would not show, or would show the line in another order than it is read.
fn hidden(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// `start..end`: a match in `text`. A match over several lines is shown from its first one.
pub fn snippet(text: &str, start: usize, end: usize) -> Snippet {
    // a file in a code page is read twice, one after the other with a NUL between (extract): count within that part
    let part = text[..start].rfind('\0').map_or(0, |i| i + 1);
    let line = text[part..start].matches('\n').count() + 1;
    let from = text[part..start].rfind('\n').map_or(part, |i| part + i + 1);
    let lead = &text[from..start];
    let lead = lead.trim_start();
    let cut = lead.char_indices().rev().nth(BEFORE - 1).map(|x| x.0).filter(|&i| i > 0);
    let mut out = Snippet { line, ..Snippet::default() };
    if cut.is_some() {
        out.text.push('\u{2026}');
    }
    let push = |out: &mut String, c: char| {
        // runs of blanks and line ends become one space
        if c.is_whitespace() {
            if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
        } else if !hidden(c) {
            out.push(c);
        }
    };
    lead[cut.unwrap_or(0)..].chars().for_each(|c| push(&mut out.text, c));
    let mark = out.text.len();
    let mut room = AFTER;
    for c in text[start..end].chars().take(AFTER) {
        push(&mut out.text, c);
        room -= 1;
    }
    out.mark = mark..out.text.len();
    let mut tail = text[end..].chars().take_while(|&c| c != '\n' && c != '\0');
    tail.by_ref().take(room).for_each(|c| push(&mut out.text, c));
    if tail.next().is_some() {
        out.text.push('\u{2026}');
    }
    out.text.truncate(out.text.trim_end().len().max(out.mark.end));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(text: &str, needle: &str) -> (usize, String, String) {
        let at = text.find(needle).unwrap();
        let s = snippet(text, at, at + needle.len());
        (s.line, s.text.clone(), s.text[s.mark].to_string())
    }

    #[test]
    fn the_line_around_the_match_in_its_own_case() {
        assert_eq!(of("one\r\n\t Two Three\r\nfour", "Three"), (2, "Two Three".into(), "Three".into()));
        assert_eq!(of("a\nb\nc  d", "c  d"), (3, "c d".into(), "c d".into()));
        assert_eq!(of("x foo\nbar y\nz", "foo\nbar"), (1, "x foo bar y".into(), "foo bar".into()));
        assert_eq!(of("utf8\nbad\0a\nneedle", "needle"), (2, "needle".into(), "needle".into()));
    }

    #[test]
    fn long_lines_are_cut_and_hostile_characters_dropped() {
        let text = format!("{}needle{}", "é".repeat(500), "ß".repeat(500));
        let (_, shown, mark) = of(&text, "needle");
        assert_eq!(mark, "needle");
        assert!(shown.starts_with('\u{2026}') && shown.ends_with('\u{2026}') && shown.chars().count() <= BEFORE + AFTER + 8, "{shown}");
        assert_eq!(of("a\u{202e}\u{1}b\u{7}needle\u{9b}", "needle"), (1, "abneedle".into(), "needle".into()));
        let long = "n".repeat(1000);
        assert_eq!(of(&long, &long).2.len(), AFTER);
    }
}
