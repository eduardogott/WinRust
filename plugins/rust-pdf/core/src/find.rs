//! Search in the text of a page: in any case, without accents, over line ends, and through words divided at a line end.

/// A text made ready for searching, and for each of its characters the place it came from.
pub struct Ready { chars: Vec<char>, from: Vec<usize> }

/// The letter without its accent, for the letters of European languages.
fn plain(c: char) -> char {
    const TABLE: [(&str, char); 14] = [
        ("àáâãäåāăą", 'a'), ("çćĉċč", 'c'), ("ďđ", 'd'), ("èéêëēĕėęě", 'e'), ("ĝğġģ", 'g'), ("ìíîïĩīĭįı", 'i'), ("ñńņň", 'n'),
        ("òóôõöøōŏő", 'o'), ("ŕŗř", 'r'), ("śŝşšș", 's'), ("ţťțŧ", 't'), ("ùúûüũūŭůűų", 'u'), ("ýÿŷ", 'y'), ("źżž", 'z'),
    ];
    if (c as u32) < 0xDF { c } else { TABLE.iter().find(|t| t.0.contains(c)).map_or(c, |t| t.1) }
}

/// Printed forms of two letters in one, and dashes and quotes, as they are typed.
fn typed(c: char) -> &'static str {
    match c {
        'ﬁ' => "fi", 'ﬂ' => "fl", 'ﬀ' => "ff", 'ﬃ' => "ffi", 'ﬄ' => "ffl",
        '‐' | '‑' | '–' | '—' | '−' => "-",
        '’' | '‘' => "'",
        '“' | '”' | '„' => "\"",
        _ => "",
    }
}

impl Ready {
    pub fn new(text: impl IntoIterator<Item = char>) -> Ready {
        let mut r = Ready { chars: Vec::new(), from: Vec::new() };
        for (i, c) in text.into_iter().enumerate() {
            if c == '\u{AD}' {
                continue; // a place where a word may be divided
            }
            if c.is_whitespace() {
                let n = r.chars.len();
                if c == '\n' && n > 1 && r.chars[n - 1] == '-' && r.chars[n - 2].is_alphabetic() {
                    r.pop(); // a word divided at the end of the line
                } else if n > 0 && r.chars[n - 1] != ' ' {
                    r.push(' ', i);
                }
                continue;
            }
            match typed(c) {
                "" => c.to_lowercase().take(1).for_each(|c| r.push(plain(c), i)),
                s => s.chars().for_each(|c| r.push(c, i)),
            }
        }
        r
    }

    fn push(&mut self, c: char, from: usize) {
        self.chars.push(c);
        self.from.push(from);
    }

    fn pop(&mut self) {
        self.chars.pop();
        self.from.pop();
    }

    /// Where the wanted text stands: from..to in the text this was made of.
    pub fn find(&self, wanted: &str) -> Vec<(usize, usize)> {
        let w = Ready::new(wanted.trim().chars()).chars;
        if w.is_empty() {
            return Vec::new();
        }
        let (mut out, mut i) = (Vec::new(), 0);
        while i + w.len() <= self.chars.len() {
            if self.chars[i..].starts_with(&w) {
                out.push((self.from[i], self.from[i + w.len() - 1] + 1));
                i += w.len();
            } else {
                i += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(text: &str, wanted: &str) -> Vec<String> {
        let c: Vec<char> = text.chars().collect();
        Ready::new(c.iter().copied()).find(wanted).into_iter().map(|(a, b)| c[a..b].iter().collect()).collect()
    }

    #[test]
    fn what_people_type_is_found() {
        assert_eq!(hits("Informação da INFORMACAO", "informacao"), ["Informação", "INFORMACAO"]);
        assert_eq!(hits("two\n  words", "two words"), ["two\n  words"]);
        assert_eq!(hits("a divi-\nded word, well-known", "divided"), ["divi-\nded"]);
        assert_eq!(hits("well-known", "well-known"), ["well-known"]);
        assert_eq!(hits("of\u{FB01}ce “x”", "office \"x\""), ["of\u{FB01}ce “x”"]);
        assert_eq!(hits("Привет ПРИВЕТ", "привет").len(), 2);
        assert_eq!(hits("aaa", "aa").len(), 1);
        assert!(hits("abc", "  ").is_empty() && hits("", "a").is_empty());
    }
}
