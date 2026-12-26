//! A search in the bytes of a file, without turning them into text first. Capital and small letters are the same.
use super::super::codec::{Enc, string_to_ansi};
use std::io::{self, Read, Seek, SeekFrom};

/// What is looked for: for every character the ways it may be written in the file.
pub struct Needle {
    chars: Vec<Vec<Vec<u8>>>,
    first: [bool; 256],
    step: usize,
    longest: usize,
}

fn bytes(c: char, enc: Enc) -> Option<Vec<u8>> {
    let mut u = [0u16; 2];
    Some(match enc {
        Enc::Utf8 | Enc::Utf8Bom => c.to_string().into_bytes(),
        Enc::Utf16Le => c.encode_utf16(&mut u).iter().flat_map(|c| c.to_le_bytes()).collect(),
        Enc::Utf16Be => c.encode_utf16(&mut u).iter().flat_map(|c| c.to_be_bytes()).collect(),
        Enc::Ansi if c.is_ascii() => vec![c as u8],
        Enc::Ansi => string_to_ansi(&c.to_string())?,
    })
}

impl Needle {
    /// None: nothing to look for, or the encoding has no such character.
    pub fn new(s: &str, enc: Enc) -> Option<Self> {
        let mut chars = vec![];
        for c in s.chars() {
            let one = |mut i: Box<dyn Iterator<Item = char>>| i.next().filter(|_| i.next().is_none());
            let mut ways: Vec<Vec<u8>> = [Some(c), one(Box::new(c.to_lowercase())), one(Box::new(c.to_uppercase()))].into_iter().flatten().filter_map(|c| bytes(c, enc)).collect();
            ways.dedup();
            if ways.is_empty() {
                return None;
            }
            chars.push(ways);
        }
        let mut first = [false; 256];
        chars.first()?.iter().for_each(|w| first[w[0] as usize] = true);
        let longest = chars.iter().map(|c| c.iter().map(Vec::len).max().unwrap_or(0)).sum();
        Some(Self { chars, first, step: super::rows::unit(enc), longest })
    }

    /// The length of the match at the beginning of `b`.
    fn here(&self, b: &[u8]) -> Option<usize> {
        let mut i = 0;
        for ways in &self.chars {
            i += ways.iter().find(|w| b[i..].starts_with(w))?.len();
        }
        Some(i)
    }

    fn within(&self, b: &[u8]) -> Option<(usize, usize)> {
        (0..b.len()).step_by(self.step).find_map(|i| if self.first[b[i] as usize] { self.here(&b[i..]).map(|n| (i, n)) } else { None })
    }

    /// The first match from byte `at` on, that begins before `end`. `go` gets the place now and then; false stops.
    pub fn search<R: Read + Seek>(&self, mut from: R, at: u64, end: u64, mut go: impl FnMut(u64) -> bool) -> io::Result<Option<(u64, usize)>> {
        const PIECE: usize = 4 << 20;
        from.seek(SeekFrom::Start(at))?;
        let (mut buf, mut base) = (Vec::with_capacity(PIECE + self.longest), at);
        while base < end && go(base) {
            let want = PIECE + self.longest - buf.len();
            let got = from.by_ref().take(want as u64).read_to_end(&mut buf)?;
            if let Some((i, n)) = self.within(&buf) {
                return Ok((base + (i as u64) < end).then_some((base + i as u64, n)));
            }
            if got < want {
                break;
            }
            // the rest may be the beginning of a match
            buf.drain(..PIECE);
            base += PIECE as u64;
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn find(b: &[u8], what: &str, enc: Enc, at: u64) -> Option<(u64, usize)> {
        Needle::new(what, enc).unwrap().search(Cursor::new(b), at, b.len() as u64, |_| true).unwrap()
    }

    #[test]
    fn letters_match_in_any_case_and_encoding() {
        let text = "Привет, WORLD привет";
        assert_eq!(find(text.as_bytes(), "ПРИВЕТ", Enc::Utf8, 0), Some((0, 12)));
        assert_eq!(find(text.as_bytes(), "привет", Enc::Utf8, 1), Some((20, 12)));
        assert_eq!(find(text.as_bytes(), "world", Enc::Utf8, 0), Some((14, 5)));
        assert_eq!(find(text.as_bytes(), "worlds", Enc::Utf8, 0), None);
        let le: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(find(&le, "World", Enc::Utf16Le, 0), Some((16, 10)));
        // only whole units count
        let shifted: Vec<u8> = [&[0x20][..], &le].concat();
        assert_eq!(find(&shifted, "World", Enc::Utf16Le, 0), None);
        assert!(Needle::new("", Enc::Utf8).is_none());
    }

    #[test]
    fn a_match_across_two_pieces_is_found() {
        let mut b = vec![b'.'; 9 << 20];
        for at in [(4 << 20) - 2, (4 << 20) + 1, (8 << 20) - 1] {
            b[at..at + 3].copy_from_slice(b"abc");
            assert_eq!(find(&b, "ABC", Enc::Utf8, 0), Some((at as u64, 3)));
            b[at..at + 3].fill(b'.');
        }
        b[(9 << 20) - 3..].copy_from_slice(b"abc");
        assert_eq!(find(&b, "abc", Enc::Utf8, 5), Some(((9 << 20) - 3, 3)));
        let n = Needle::new("abc", Enc::Utf8).unwrap();
        assert_eq!(n.search(Cursor::new(&b), 0, 100, |_| true).unwrap(), None);
        assert_eq!(n.search(Cursor::new(&b), 0, u64::MAX, |_| false).unwrap(), None);
    }
}
