//! A file of any size as rows on the screen. Nothing of it is kept but a mark every so often: where a row begins, its number
//! and the number of its line. A line that is too long for one row goes on in the next ones.
use super::super::codec::Enc;
use std::io::{self, Read, Seek, SeekFrom};

/// The longest row, in bytes.
pub const ROW: usize = 4096;
/// A mark comes after this many rows or bytes, whichever is first.
const ROWS: u64 = 1024;
const BYTES: u64 = 256 << 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: u64,
    pub row: u64,
    pub line: u64,
}

/// One row: where it is in the file (without the line end), its line from 0, and whether the line begins here.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub at: u64,
    pub bytes: Vec<u8>,
    pub line: u64,
    pub first: bool,
}

/// What the beginning of a file says about its text. None = not text.
pub fn sniff(head: &[u8]) -> Option<(Enc, usize)> {
    let nuls = |b: &[u8]| b.iter().filter(|&&c| c == 0).count();
    match head {
        [0xEF, 0xBB, 0xBF, ..] => Some((Enc::Utf8Bom, 3)),
        [0xFF, 0xFE, ..] => Some((Enc::Utf16Le, 2)),
        [0xFE, 0xFF, ..] => Some((Enc::Utf16Be, 2)),
        _ if nuls(head) > head.len() / 64 => None,
        _ => Some(match std::str::from_utf8(head) {
            Err(e) if e.error_len().is_some() => (Enc::Ansi, 0),
            _ => (Enc::Utf8, 0), // an error without a length is a character cut in two by the end of the piece
        }),
    }
}

pub fn unit(enc: Enc) -> usize {
    if matches!(enc, Enc::Utf16Le | Enc::Utf16Be) { 2 } else { 1 }
}

/// The next row in `b`: (its bytes, the bytes up to the next row, does a line end here). `b` holds more than a whole row or the rest of the file.
fn cut(b: &[u8], enc: Enc) -> (usize, usize, bool) {
    let u = unit(enc);
    let value = |i: usize| match enc {
        Enc::Utf16Le => u16::from_le_bytes([b[i], b[i + 1]]),
        Enc::Utf16Be => u16::from_be_bytes([b[i], b[i + 1]]),
        _ => u16::from(b[i]),
    };
    let whole = b.len() / u * u;
    let end = whole.min(ROW);
    let found = if u == 1 { b[..end].iter().position(|&c| c == b'\n') } else { (0..end).step_by(2).find(|&i| value(i) == 10) };
    if let Some(i) = found {
        let text = if i >= u && value(i - u) == 13 { i - u } else { i };
        return (text, i + u, true);
    }
    if whole <= ROW {
        return (whole, b.len().max(whole), false); // the end of the file; a lonely last byte of UTF-16 belongs to it
    }
    // no character is cut in two, nor \r\n
    let mut i = end;
    let inside = |i: usize| match enc {
        Enc::Utf16Le | Enc::Utf16Be => (0xDC00..0xE000).contains(&value(i)),
        Enc::Ansi => false,
        _ => b[i] & 0xC0 == 0x80,
    };
    while i > end - 8 && inside(i) {
        i -= u;
    }
    if value(i) == 10 && value(i - u) == 13 {
        i -= u;
    }
    (i, i, false)
}

/// Reads the rows from a mark on.
pub struct Reader<R> {
    from: R,
    enc: Enc,
    buf: Vec<u8>,
    used: usize,
    end: bool,
    pub next: Mark,
    first: bool,
    /// The last line ended with a line end, so an empty row follows it at the end of the file.
    tail: bool,
}

impl<R: Read + Seek> Reader<R> {
    /// `first`: the mark is at the beginning of a line.
    pub fn new(mut from: R, enc: Enc, mark: Mark, first: bool) -> io::Result<Self> {
        from.seek(SeekFrom::Start(mark.at))?;
        Ok(Self { from, enc, buf: vec![], used: 0, end: false, next: mark, first, tail: first })
    }

    /// The bytes of the next row and whether its line begins with it; `next` moves behind it.
    pub fn step(&mut self) -> io::Result<Option<(Mark, bool, &[u8])>> {
        if !self.end && self.buf.len() - self.used <= ROW + 8 {
            self.buf.drain(..self.used);
            self.used = 0;
            let want = (1 << 20) - self.buf.len();
            let got = self.from.by_ref().take(want as u64).read_to_end(&mut self.buf)?;
            self.end = got < want;
        }
        let (mark, first) = (self.next, self.first);
        let left = self.used..self.buf.len();
        if left.is_empty() {
            if !std::mem::take(&mut self.tail) {
                return Ok(None);
            }
            self.next.row += 1;
            return Ok(Some((mark, first, &[])));
        }
        let (text, whole, ends) = cut(&self.buf[left], self.enc);
        let start = self.used;
        self.used += whole;
        self.next = Mark { at: mark.at + whole as u64, row: mark.row + 1, line: mark.line + u64::from(ends) };
        (self.first, self.tail) = (ends, ends);
        Ok(Some((mark, first, &self.buf[start..start + text])))
    }
}

/// The marks so far, whether each begins a line, and where the reading has come to.
#[derive(Default, Clone)]
pub struct Index {
    marks: Vec<(Mark, bool)>,
    pub rows: u64,
    pub lines: u64,
    pub done: u64,
    pub whole: bool,
}

impl Index {
    /// Reads the file from beginning to end. `go` gets the index now and then; false stops.
    pub fn build<R: Read + Seek>(from: R, enc: Enc, bom: usize, mut go: impl FnMut(&[(Mark, bool)], &Index) -> bool) -> io::Result<()> {
        let mut r = Reader::new(from, enc, Mark { at: bom as u64, row: 0, line: 0 }, true)?;
        let (mut last, mut told): (Option<Mark>, u64) = (None, 0);
        let mut fresh = vec![];
        let mut now = Index::default();
        while let Some((m, first, _)) = r.step()? {
            if last.is_none_or(|l| m.row - l.row >= ROWS || m.at - l.at >= BYTES) {
                fresh.push((m, first));
                last = Some(m);
            }
            (now.rows, now.lines, now.done) = (m.row + 1, m.line + 1, r.next.at);
            if now.done - told >= 32 << 20 {
                told = now.done;
                if !go(&fresh, &now) {
                    return Ok(());
                }
                fresh.clear();
            }
        }
        now.whole = true;
        go(&fresh, &now);
        Ok(())
    }

    pub fn add(&mut self, fresh: &[(Mark, bool)], now: &Index) {
        self.marks.extend_from_slice(fresh);
        (self.rows, self.lines, self.done, self.whole) = (now.rows, now.lines, now.done, now.whole);
    }

    /// The numbers without the marks.
    pub fn clone_head(&self) -> Index {
        Index { marks: vec![], ..*self }
    }

    fn before(&self, key: impl Fn(&Mark) -> bool) -> Option<(Mark, bool)> {
        self.marks.get(self.marks.partition_point(|(m, _)| key(m)).checked_sub(1)?).copied()
    }

    /// `n` rows from `row` on.
    pub fn rows_at<R: Read + Seek>(&self, from: R, enc: Enc, row: u64, n: usize) -> io::Result<Vec<Row>> {
        let mut out = Vec::with_capacity(n);
        let Some((mark, first)) = self.before(|m| m.row <= row) else { return Ok(out) };
        let mut r = Reader::new(from, enc, mark, first)?;
        while out.len() < n {
            let Some((m, first, bytes)) = r.step()? else { break };
            if m.row >= row {
                out.push(Row { at: m.at, bytes: bytes.to_vec(), line: m.line, first });
            }
        }
        Ok(out)
    }

    /// The first row for which `found` holds, looked for from the mark that `key` picks.
    fn row_of<R: Read + Seek>(&self, from: R, enc: Enc, key: impl Fn(&Mark) -> bool, found: impl Fn(&Mark, &Mark) -> bool) -> io::Result<Option<u64>> {
        let Some((mark, first)) = self.before(key) else { return Ok(None) };
        let mut r = Reader::new(from, enc, mark, first)?;
        while let Some((m, _, _)) = r.step()? {
            if found(&m, &r.next) {
                return Ok(Some(m.row));
            }
        }
        Ok(None)
    }

    /// The row that begins a line (from 0).
    pub fn row_of_line<R: Read + Seek>(&self, from: R, enc: Enc, line: u64) -> io::Result<Option<u64>> {
        // of several marks in one long line the one before the line itself
        self.row_of(from, enc, |m| m.line < line || m.row == 0, |m, _| m.line >= line)
    }

    /// The row that holds a byte.
    pub fn row_of_byte<R: Read + Seek>(&self, from: R, enc: Enc, at: u64) -> io::Result<Option<u64>> {
        self.row_of(from, enc, |m| m.at <= at, |_, next| next.at > at)
    }
}

#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
