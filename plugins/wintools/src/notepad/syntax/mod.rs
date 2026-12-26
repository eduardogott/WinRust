//! Which part of a line is what, for the colours. No parser: a line is read on its own, and what it leaves open (a block
//! comment, a string over several lines) is one number that the next line begins with. Text is UTF-16, as in the control.
mod langs;
mod markup;
#[cfg(test)]
mod tests;

pub use langs::Lang;
use langs::{LANGS, Rules, Span};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Comment,
    Str,
    Number,
    Word,
    Type,
    /// The name of a value, a section, a tag.
    Key,
}

impl Kind {
    /// Readable on the light and on the dark background.
    pub fn colour(self, light: bool) -> u32 {
        let (r, g, b) = match (self, light) {
            (Kind::Comment, true) => (0, 110, 0),
            (Kind::Comment, false) => (120, 170, 100),
            (Kind::Str, true) => (163, 21, 21),
            (Kind::Str, false) => (214, 157, 133),
            (Kind::Number, true) => (9, 110, 80),
            (Kind::Number, false) => (181, 206, 168),
            (Kind::Word, true) => (0, 0, 200),
            (Kind::Word, false) => (100, 170, 235),
            (Kind::Type, true) => (30, 105, 130),
            (Kind::Type, false) => (90, 205, 180),
            (Kind::Key, true) => (125, 50, 150),
            (Kind::Key, false) => (200, 150, 220),
        };
        r | g << 8 | b << 16
    }
}

/// The format of a file, by its name.
pub fn of(path: &std::path::Path) -> Option<&'static Lang> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let ext = name.rsplit_once('.').map(|(_, e)| e);
    let named = |s: &str| LANGS.iter().find(|l| l.files.split(' ').any(|f| f == s));
    named(&name).or_else(|| ext.and_then(named))
}

impl Lang {
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Reads one line (without its end). `open` is what the line before returned, 0 for the first one. `out` gets every
    /// coloured part: start, end, kind. `words` = false leaves out what is only needed to paint, for lines nobody sees.
    pub fn line(&self, s: &[u16], open: u8, words: bool, out: &mut dyn FnMut(usize, usize, Kind)) -> u8 {
        let out: &mut dyn FnMut(usize, usize, Kind) = &mut |a, b, k| if a < b { out(a, b, k) };
        match self.rules {
            Rules::Xml => markup::xml(s, open, out),
            Rules::Markdown => markup::markdown(s, open, out),
            Rules::Diff => markup::diff(s, out),
            Rules::Ini if open == 0 => {
                let from = markup::ini_key(self, s, out);
                if from == usize::MAX { 0 } else { self.code(s, from, 0, words, out) }
            }
            Rules::Yaml if open == 0 => {
                let from = markup::yaml_key(s, out);
                self.code(s, from, 0, words, out)
            }
            _ => self.code(s, 0, open, words, out),
        }
    }

    fn code(&self, s: &[u16], from: usize, open: u8, words: bool, out: &mut dyn FnMut(usize, usize, Kind)) -> u8 {
        let mut i = from;
        if let Some(sp) = open.checked_sub(1).and_then(|k| self.spans.get(k as usize)) {
            let Some(end) = close(sp, s, 0) else {
                out(0, s.len(), sp.kind);
                return open;
            };
            out(0, end, sp.kind);
            i = end;
        }
        while i < s.len() {
            let fresh = i == 0 || !ident(s[i - 1]);
            if self.line.iter().any(|c| at(s, i, c, self.any_case) && line_comment(s, i, c)) && !self.spans.iter().any(|sp| sp.kind == Kind::Comment && at(s, i, sp.open, false)) {
                out(i, s.len(), Kind::Comment);
                return 0;
            }
            // r"…" of Rust is one only when the r begins a word
            let begins = |sp: &Span| at(s, i, sp.open, false) && (fresh || !ident(sp.open.as_bytes()[0] as u16));
            if let Some(k) = self.spans.iter().position(begins) {
                let sp = &self.spans[k];
                let Some(end) = close(sp, s, i + sp.open.len()) else {
                    out(i, s.len(), sp.kind);
                    return if sp.lines { k as u8 + 1 } else { 0 };
                };
                let key = self.rules == Rules::Json && sp.kind == Kind::Str && s[end..].iter().find(|&&c| c != 32 && c != 9) == Some(&(b':' as u16));
                out(i, end, if key { Kind::Key } else { sp.kind });
                i = end;
                continue;
            }
            if !ident(s[i]) || !fresh {
                i += 1;
                continue;
            }
            let digit = is_digit(s[i]);
            let more = |c: u16, k: usize| ident(c) || digit && c == b'.' as u16 && s.get(k + 1).copied().is_some_and(is_digit) || !digit && c == b'-' as u16 && self.name == "CSS";
            let end = (i..s.len()).find(|&k| !more(s[k], k)).unwrap_or(s.len());
            if digit {
                out(i, end, Kind::Number);
            } else if words {
                if self.has(self.words, &s[i..end]) {
                    out(i, end, Kind::Word);
                } else if self.has(self.types, &s[i..end]) {
                    out(i, end, Kind::Type);
                }
            }
            i = end;
        }
        0
    }

    fn has(&self, list: &str, word: &[u16]) -> bool {
        list.split(' ').any(|w| w.len() == word.len() && at(word, 0, w, self.any_case))
    }
}

/// `what` (ASCII) stands at `i`.
fn at(s: &[u16], i: usize, what: &str, any_case: bool) -> bool {
    let b = what.as_bytes();
    s.len() >= i + b.len() && s[i..].iter().zip(b).all(|(&c, &w)| c == w as u16 || any_case && c < 128 && (c as u8).eq_ignore_ascii_case(&w))
}

/// `#` inside a word (`$#`, `a#b`) and `rem` inside `remove` begin no comment; `https://` in a line of code does not either.
fn line_comment(s: &[u16], i: usize, what: &str) -> bool {
    let first = what.as_bytes()[0];
    let before = i.checked_sub(1).map(|k| s[k]);
    let space = |c: u16| c == 32 || c == 9;
    match first {
        b'#' => before.is_none_or(|c| space(c) || matches!(c as u8, b';' | b'(' | b')' | b'}' | b'{')),
        b'/' => before != Some(b':' as u16),
        c if c.is_ascii_alphabetic() => before.is_none_or(|c| space(c) || c == b'@' as u16 || c == b'&' as u16) && s.get(i + what.len()).is_none_or(|&c| space(c)),
        _ => true,
    }
}

/// Behind the end of a span whose text begins at `i`.
fn close(sp: &Span, s: &[u16], mut i: usize) -> Option<usize> {
    while i < s.len() {
        if sp.esc.is_some_and(|e| s[i] == e as u16) {
            i += 2;
        } else if at(s, i, sp.close, false) {
            return Some(i + sp.close.len());
        } else {
            i += 1;
        }
    }
    None
}

fn is_digit(c: u16) -> bool {
    (48..58).contains(&c)
}

fn ident(c: u16) -> bool {
    c > 127 || (c as u8).is_ascii_alphanumeric() || c == b'_' as u16
}
