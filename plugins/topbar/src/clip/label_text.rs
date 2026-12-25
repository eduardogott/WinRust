//! topbar: the text of a label being typed: the string and its caret, a byte offset at a character's edge (pure, tested).

const MAX: usize = 500; // characters

#[derive(Default)]
pub(super) struct Line {
    pub(super) text: String,
    pub(super) caret: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Go { Left, Right, Up, Down, Home, End }

impl Line {
    pub(super) fn insert(&mut self, s: &str) {
        let room = MAX.saturating_sub(self.text.chars().count());
        let s: String = s.chars().take(room).collect();
        self.text.insert_str(self.caret, &s);
        self.caret += s.len();
    }

    /// Clipboard text: its line breaks stay, a tab is a space, other control characters go.
    pub(super) fn paste(&mut self, s: &str) {
        let s = s.replace("\r\n", "\n").replace('\r', "\n").replace('\t', " ");
        self.insert(&s.chars().filter(|c| *c == '\n' || !c.is_control()).collect::<String>());
    }

    fn before(&self) -> usize {
        self.text[..self.caret].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn after(&self) -> usize {
        self.caret + self.text[self.caret..].chars().next().map_or(0, char::len_utf8)
    }

    /// Backspace, or the word before the caret with `word` (Ctrl).
    pub(super) fn back(&mut self, word: bool) {
        let from = if word {
            let kept = self.text[..self.caret].trim_end();
            kept.char_indices().rev().find(|(_, c)| c.is_whitespace()).map_or(0, |(i, c)| i + c.len_utf8())
        } else {
            self.before()
        };
        self.text.replace_range(from..self.caret, "");
        self.caret = from;
    }

    pub(super) fn delete(&mut self) {
        self.text.replace_range(self.caret..self.after(), "");
    }

    /// Where the line with byte `i` begins and ends.
    fn line(&self, i: usize) -> (usize, usize) {
        (self.text[..i].rfind('\n').map_or(0, |n| n + 1), self.text[i..].find('\n').map_or(self.text.len(), |n| i + n))
    }

    pub(super) fn go(&mut self, to: Go) {
        let (start, end) = self.line(self.caret);
        let column = self.text[start..self.caret].chars().count();
        let at = |(from, to): (usize, usize)| self.text[from..to].char_indices().nth(column).map_or(to, |(i, _)| from + i);
        self.caret = match to {
            Go::Left => self.before(),
            Go::Right => self.after(),
            Go::Home => start,
            Go::End => end,
            Go::Up => if start == 0 { 0 } else { at(self.line(start - 1)) },
            Go::Down => if end == self.text.len() { end } else { at(self.line(end + 1)) },
        };
    }

    /// What is on screen: the text with the unconfirmed input of the IME at the caret, and the byte range that input takes.
    pub(super) fn shown(&self, preedit: &str) -> (String, std::ops::Range<usize>) {
        let mut s = self.text.clone();
        s.insert_str(self.caret, preedit);
        (s, self.caret..self.caret + preedit.len())
    }
}

/// Characters outside the first plane (emoji, rare hanzi) come as two WM_CHAR messages.
pub(super) fn unit(high: &mut Option<u16>, c: u16) -> Option<char> {
    let first = high.take();
    if (0xD800..0xDC00).contains(&c) {
        *high = Some(c);
        return None;
    }
    let units: &[u16] = &first.filter(|_| (0xDC00..0xE000).contains(&c)).map_or(vec![c], |h| vec![h, c]);
    char::decode_utf16(units.iter().copied()).next()?.ok().filter(|c| !c.is_control())
}

/// Byte offset in `s` of UTF-16 position `n`, as the IME counts its cursor.
pub(super) fn from_utf16(s: &str, n: usize) -> usize {
    let mut seen = 0;
    s.char_indices().find(|(_, c)| { let here = seen >= n; seen += c.len_utf16(); here }).map_or(s.len(), |(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(s: &str) -> Line {
        let mut l = Line::default();
        l.insert(s);
        l
    }

    #[test]
    fn editing_keeps_to_whole_characters() {
        let mut l = typed("да中😀");
        l.back(false);
        l.go(Go::Left);
        l.insert("x");
        assert_eq!((l.text.as_str(), l.caret), ("даx中", 5));
        l.delete();
        l.delete(); // nothing there: nothing happens
        assert_eq!(l.text, "даx");
        l.go(Go::Home);
        l.back(false);
        l.back(true);
        assert_eq!((l.text.as_str(), l.caret), ("даx", 0));
    }

    #[test]
    fn a_word_goes_with_the_blanks_after_it() {
        let mut l = typed("one два  ");
        l.back(true);
        assert_eq!(l.text, "one ");
        l.back(true);
        assert_eq!(l.text, "");
    }

    #[test]
    fn the_caret_moves_between_lines_and_stays_in_short_ones() {
        let mut l = typed("abcd\nя\n1234");
        l.go(Go::Up);
        assert_eq!(l.caret, 7); // the end of the short line
        l.go(Go::Up);
        assert_eq!(l.caret, 1);
        l.go(Go::Up);
        assert_eq!(l.caret, 0);
        l.go(Go::End);
        l.go(Go::Down);
        l.go(Go::Down);
        assert_eq!(l.caret, 9);
        l.go(Go::Down);
        assert_eq!(l.caret, l.text.len());
    }

    #[test]
    fn long_and_odd_clipboard_text_is_taken_in() {
        let mut l = Line::default();
        l.paste("a\tb\r\nc\u{7}\rd");
        assert_eq!(l.text, "a b\nc\nd");
        l.paste(&"я".repeat(MAX * 2));
        assert_eq!(l.text.chars().count(), MAX);
        l.insert("more");
        assert_eq!(l.text.chars().count(), MAX);
    }

    #[test]
    fn a_pair_of_messages_makes_one_character() {
        let mut high = None;
        assert_eq!(unit(&mut high, b'a' as u16), Some('a'));
        assert_eq!(unit(&mut high, 0xD83D), None);
        assert_eq!(unit(&mut high, 0xDE00), Some('😀'));
        assert_eq!(unit(&mut high, 0xDE00), None); // the second half alone
        assert_eq!(unit(&mut high, 0xD83D), None);
        assert_eq!(unit(&mut high, b'b' as u16), Some('b')); // the first half alone is dropped
        assert_eq!((unit(&mut high, 13), unit(&mut high, 127)), (None, None));
    }

    #[test]
    fn unconfirmed_input_stands_at_the_caret() {
        let mut l = typed("ab");
        l.go(Go::Left);
        assert_eq!(l.shown("中文"), ("a中文b".to_string(), 1..7));
        assert_eq!((from_utf16("a😀中", 0), from_utf16("a😀中", 1), from_utf16("a😀中", 3), from_utf16("a😀中", 9)), (0, 1, 5, 8));
    }
}
