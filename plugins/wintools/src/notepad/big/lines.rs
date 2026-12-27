//! A regular expression over a file of any size, one line at a time: no pattern reaches over a line end here.
use super::super::codec::Enc;
use super::rows::{Mark, Reader};
use super::text;
use regex::Regex;
use std::io::{self, Read, Seek};

/// A longer line is searched in pieces of this many rows (about 256 KB).
const ROWS: usize = 64;

#[derive(Default)]
struct Line {
    units: Vec<u16>,
    /// Of every row: its first unit, its first byte and its bytes.
    rows: Vec<(usize, u64, Vec<u8>)>,
}

impl Line {
    fn byte(&self, enc: Enc, unit: usize) -> u64 {
        let row = &self.rows[self.rows.partition_point(|r| r.0 <= unit).saturating_sub(1)];
        row.1 + text::byte_of(&row.2, enc, unit - row.0) as u64
    }

    /// (byte, length) of the first match that begins in `begin..end`, or with `last` of the last one.
    fn search(&self, enc: Enc, re: &Regex, (begin, end): (u64, u64), last: bool) -> Option<(u64, usize)> {
        let hay = String::from_utf16_lossy(&self.units);
        let (mut byte, mut unit) = (0, 0);
        let mut found = None;
        // empty matches have nothing to show, and the next search would find them again
        for m in re.find_iter(&hay).filter(|m| !m.is_empty()) {
            unit += hay[byte..m.start()].chars().map(char::len_utf16).sum::<usize>();
            byte = m.start();
            let a = self.byte(enc, unit);
            if a >= end {
                break;
            }
            if a >= begin {
                let b = self.byte(enc, unit + m.as_str().chars().map(char::len_utf16).sum::<usize>());
                found = Some((a, b.saturating_sub(a) as usize));
                if !last {
                    break;
                }
            }
        }
        found
    }
}

/// Reads from byte `read`, where a row begins. `go` gets the place now and then; false stops.
pub(super) fn search<R: Read + Seek>(from: R, enc: Enc, re: &Regex, read: u64, range: (u64, u64), last: bool, mut go: impl FnMut(u64) -> bool) -> io::Result<Option<(u64, usize)>> {
    let mut r = Reader::new(from, enc, Mark { at: read, row: 0, line: 0 }, true)?;
    let (mut line, mut found, mut seen) = (Line::default(), None, 0u64);
    loop {
        let mark = r.next;
        let row = r.step()?.map(|(m, first, bytes)| (m, first, bytes.to_vec()));
        let ends = row.as_ref().is_none_or(|(_, first, _)| *first) || line.rows.len() >= ROWS;
        if ends && !line.rows.is_empty() {
            found = line.search(enc, re, range, last).or(found);
            (line.units, line.rows) = (vec![], vec![]);
            if found.is_some() && !last {
                return Ok(found);
            }
        }
        let Some((m, _, bytes)) = row else { return Ok(found) };
        // the line that begins at or behind the end can hold no match
        if m.at >= range.1 && line.rows.is_empty() {
            return Ok(found);
        }
        if mark.at.saturating_sub(seen) >= 4 << 20 || seen == 0 {
            seen = mark.at.max(1);
            if !go(mark.at) {
                return Ok(None);
            }
        }
        let units = text::units(&bytes, enc);
        line.rows.push((line.units.len(), m.at, bytes));
        line.units.extend(units);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn find(b: &[u8], enc: Enc, pattern: &str, from: u64, last: bool) -> Option<(u64, usize)> {
        search(Cursor::new(b), enc, &Regex::new(pattern).unwrap(), 0, (from, b.len() as u64), last, |_| true).unwrap()
    }

    #[test]
    fn every_line_is_searched_alone() {
        let b = "ab1\r\nбв2\r\nab3".as_bytes();
        assert_eq!(find(b, Enc::Utf8, r"^ab\d$", 0, false), Some((0, 3)));
        assert_eq!(find(b, Enc::Utf8, r"^ab\d$", 1, false), Some((12, 3)));
        assert_eq!(find(b, Enc::Utf8, r"в\d", 0, false), Some((7, 3)));
        assert_eq!(find(b, Enc::Utf8, r"\d", 0, true), Some((14, 1)));
        assert_eq!(find(b, Enc::Utf8, r"1\nб|x*", 0, false), None);
        let le: Vec<u8> = "a🙂b\nb".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(find(&le, Enc::Utf16Le, "🙂b", 0, false), Some((2, 6)));
    }

    #[test]
    fn a_long_line_is_found_in_its_later_rows_and_a_search_can_be_stopped() {
        let mut b = vec![b'.'; 600_000];
        b[500_000..500_003].copy_from_slice(b"abc");
        assert_eq!(find(&b, Enc::Utf8, "a.c", 0, false), Some((500_000, 3)));
        assert_eq!(search(Cursor::new(&b), Enc::Utf8, &Regex::new("abc").unwrap(), 0, (0, u64::MAX), false, |_| false).unwrap(), None);
    }
}
