//! What Find looks for and Replace writes. No window calls. Places are counted in UTF-16 units, as the text control counts them;
//! the text is searched with `\n` for its line ends, so `^`, `$` and `\n` mean what the lines on the screen say.
use regex::{Regex, RegexBuilder};

/// The longest pattern taken, in bytes, and the most memory its program may need.
const PATTERN: usize = 10_000;
const PROGRAM: usize = 4 << 20;
/// Matches beyond these are not counted.
pub(crate) const MOST: usize = 1_000_000;
/// The longest text one Replace all may write, in units.
const WRITTEN: usize = 32 << 20;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Opts {
    pub(crate) case: bool,
    pub(crate) word: bool,
    pub(crate) regex: bool,
}

/// Err: a short reason; empty when the pattern is too large.
pub(crate) fn build(pattern: &str, o: Opts) -> Result<Regex, String> {
    if pattern.len() > PATTERN {
        return Err(String::new());
    }
    let mut p = if o.regex { pattern.to_owned() } else { regex::escape(pattern) };
    let make = |p: &str| RegexBuilder::new(p).case_insensitive(!o.case).multi_line(true).size_limit(PROGRAM).build();
    let why = |e: regex::Error| match e {
        regex::Error::Syntax(s) => s.lines().rev().find_map(|l| l.strip_prefix("error: ")).unwrap_or("syntax").to_owned(),
        _ => String::new(),
    };
    if o.word {
        // checked alone first: "a)(b" must not become valid between the brackets below
        make(&p).map_err(why)?;
        // half boundaries: also right when the pattern begins or ends with something that is no letter.
        // In the (?x) mode a comment would swallow the bracket without the line break.
        let end = if o.regex && pattern.contains("(?x") { "\n" } else { "" };
        p = format!(r"\b{{start-half}}(?:{p}{end})\b{{end-half}}");
    }
    make(&p).map_err(why)
}

/// The text to search. Half a surrogate pair becomes U+FFFD, which is one unit too, so places stay the same.
pub(crate) fn haystack(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied()).map(|c| match c.unwrap_or('\u{fffd}') { '\r' => '\n', c => c }).collect()
}

/// Walks a haystack forward and says for a byte place which unit it is.
struct Units<'a> {
    hay: &'a str,
    byte: usize,
    unit: usize,
}

impl Units<'_> {
    fn at(&mut self, byte: usize) -> usize {
        self.unit += self.hay[self.byte..byte].chars().map(char::len_utf16).sum::<usize>();
        self.byte = byte;
        self.unit
    }
}

/// The byte of a unit; the middle of a surrogate pair counts as its end.
pub(crate) fn byte_of(hay: &str, unit: usize) -> usize {
    let mut seen = 0;
    for (i, c) in hay.char_indices() {
        if seen >= unit {
            return i;
        }
        seen += c.len_utf16();
    }
    hay.len()
}

/// Regex replacement as people type it: `$1`, `${name}`, `$$`, and `\n`, `\t`, `\\`, `\$`.
pub(crate) fn template(typed: &str) -> String {
    let mut out = String::with_capacity(typed.len());
    let mut it = typed.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('n' | 'r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some('$') => out.push_str("$$"),
                Some(o) => out.extend(['\\', o]),
                None => out.push('\\'),
            },
            // "$1st" is group 1 and "st", not a group named "1st"
            '$' if it.peek().is_some_and(char::is_ascii_digit) => {
                out.push_str("${");
                while let Some(d) = it.next_if(char::is_ascii_digit) {
                    out.push(d);
                }
                out.push('}');
            }
            '$' if it.peek() == Some(&'$') => {
                it.next();
                out.push_str("$$");
            }
            c => out.push(c),
        }
    }
    out
}

/// What a match is replaced with, in the control's line ends.
fn expansion(c: &regex::Captures, with: &str, regex: bool) -> Vec<u16> {
    let mut s = String::new();
    if regex {
        c.expand(&template(with), &mut s);
    } else {
        s.push_str(with);
    }
    s.replace("\r\n", "\r").replace('\n', "\r").encode_utf16().collect()
}

/// Every match, in order; at most `MOST`. None: `go` said stop.
pub(crate) fn scan(hay: &str, re: &Regex, mut go: impl FnMut() -> bool) -> Option<Vec<(u32, u32)>> {
    let mut u = Units { hay, byte: 0, unit: 0 };
    let mut out = vec![];
    for m in re.find_iter(hay).take(MOST) {
        out.push((u.at(m.start()) as u32, u.at(m.end()) as u32));
        if !go() {
            return None;
        }
    }
    Some(out)
}

/// One write that replaces every match: the units `from..to` become `text`.
#[derive(Debug, PartialEq)]
pub(crate) struct Change {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) text: Vec<u16>,
    pub(crate) count: usize,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Trouble {
    Stopped,
    TooLong,
}

/// None inside Ok: nothing matches. What lies between the matches is copied unit for unit.
pub(crate) fn replace_all(units: &[u16], hay: &str, re: &Regex, with: &str, regex: bool, mut go: impl FnMut() -> bool) -> Result<Option<Change>, Trouble> {
    let mut u = Units { hay, byte: 0, unit: 0 };
    let mut change: Option<Change> = None;
    for c in re.captures_iter(hay) {
        let m = c.get_match();
        let (a, b) = (u.at(m.start()), u.at(m.end()));
        let ch = change.get_or_insert(Change { from: a as u32, to: a as u32, text: vec![], count: 0 });
        ch.text.extend_from_slice(&units[ch.to as usize..a]);
        ch.text.extend(expansion(&c, with, regex));
        (ch.to, ch.count) = (b as u32, ch.count + 1);
        if ch.text.len() > WRITTEN {
            return Err(Trouble::TooLong);
        }
        if !go() {
            return Err(Trouble::Stopped);
        }
    }
    Ok(change)
}

/// The text for `from..to` when exactly that is a match; None otherwise.
pub(crate) fn replacement_at(hay: &str, re: &Regex, from: u32, to: u32, with: &str, regex: bool) -> Option<Vec<u16>> {
    let (a, b) = (byte_of(hay, from as usize), byte_of(hay, to as usize));
    let c = re.captures_at(hay, a)?;
    let m = c.get_match();
    (m.start() == a && m.end() == b).then(|| expansion(&c, with, regex))
}

/// The match after the selection `a..b` (or before it), going round the end. The selection itself is not it again.
pub(crate) fn step(found: &[(u32, u32)], (a, b): (u32, u32), back: bool) -> Option<usize> {
    if found.is_empty() {
        return None;
    }
    if back {
        let mut i = found.partition_point(|m| m.0 < a);
        while i > 0 && (found[i - 1].1 > a || found[i - 1] == (a, b)) {
            i -= 1;
        }
        Some(i.checked_sub(1).unwrap_or(found.len() - 1))
    } else {
        let mut i = found.partition_point(|m| m.0 < b);
        if found.get(i) == Some(&(a, b)) {
            i += 1;
        }
        Some(if i < found.len() { i } else { 0 })
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
