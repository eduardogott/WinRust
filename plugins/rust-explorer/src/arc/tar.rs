//! The .tar format: ustar, GNU long names and pax records. Read only.
use std::io::{self, Read};

const BLOCK: u64 = 512;
const NOTE_MAX: u64 = 1 << 20; // a long name or a pax record; real ones are tiny

/// What a .tar is read from.
pub(super) trait Source: Read {
    fn skip(&mut self, n: u64) -> io::Result<()>;
}

pub(super) struct Found { pub(super) name: String, pub(super) what: What, pub(super) size: u64, pub(super) time: u64 }

#[derive(Debug, PartialEq, Eq)]
pub(super) enum What {
    File,
    Dir,
    Link(String), // a hard link: the name of the file it is
    Sparse,       // a file stored without its holes, which needs a map we do not read
    Other,        // symbolic links and devices
}

/// The data of one entry.
struct Part<'a> { s: &'a mut dyn Source, left: u64 }

impl Read for Part<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(usize::try_from(self.left).unwrap_or(usize::MAX));
        if n == 0 { return Ok(0); }
        let k = self.s.read(&mut buf[..n])?;
        if k == 0 { return Err(io::ErrorKind::UnexpectedEof.into()); }
        self.left -= k as u64;
        Ok(k)
    }
}

pub(super) fn damaged(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{what}{}{}", if what.is_empty() { "" } else { ": " }, super::damaged_text()))
}

/// Everything read up to the end or to `max` bytes; None = the source ended before the first byte.
fn block(s: &mut dyn Source) -> io::Result<Option<[u8; BLOCK as usize]>> {
    let (mut b, mut n) = ([0; BLOCK as usize], 0);
    while n < b.len() {
        match s.read(&mut b[n..])? {
            0 if n == 0 => return Ok(None),
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            k => n += k,
        }
    }
    Ok(Some(b))
}

fn text(b: &[u8]) -> &[u8] { &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())] }

/// A number of the header: octal, or GNU's big-endian form for the ones that do not fit. None = neither, or below zero.
fn number(b: &[u8]) -> Option<u64> {
    if b[0] & 0x80 != 0 {
        if b[0] & 0x40 != 0 { return None; }
        return b.iter().enumerate().try_fold(0u64, |n, (i, &c)| n.checked_mul(256)?.checked_add(if i == 0 { c & 0x3F } else { c } as u64));
    }
    let digits = text(b).trim_ascii();
    digits.iter().try_fold(0u64, |n, &c| if (b'0'..=b'7').contains(&c) { n.checked_mul(8)?.checked_add((c - b'0') as u64) } else { None })
}

/// The sum of the header's bytes with its own field taken as spaces. Some old programs added them up as signed.
fn sum_fits(b: &[u8; BLOCK as usize]) -> bool {
    let at = |i: usize| if (148..156).contains(&i) { b' ' } else { b[i] };
    let Some(want) = number(&b[148..156]) else { return false };
    let signed: i64 = (0..b.len()).map(|i| at(i) as i8 as i64).sum();
    (0..b.len()).map(|i| at(i) as u64).sum::<u64>() == want || i64::try_from(want) == Ok(signed)
}

/// Seconds since 1970 as FILETIME ticks (0 = none).
fn ticks(secs: Option<u64>) -> u64 { secs.filter(|&s| s > 0).and_then(|s| s.checked_mul(10_000_000)?.checked_add(116_444_736_000_000_000)).unwrap_or(0) }

/// What the entries before an entry say about it.
#[derive(Default)]
struct Notes { name: Option<Vec<u8>>, link: Option<Vec<u8>>, size: Option<u64>, time: Option<u64>, sparse: bool }

impl Notes {
    /// pax records: "length key=value\n" each.
    fn pax(&mut self, mut b: &[u8]) -> Option<()> {
        while !b.is_empty() {
            let gap = b.iter().take(20).position(|&c| c == b' ')?;
            let len: usize = std::str::from_utf8(&b[..gap]).ok()?.parse().ok()?;
            let line = b.get(gap + 1..len)?.strip_suffix(b"\n")?;
            b = &b[len..];
            let eq = line.iter().position(|&c| c == b'=')?;
            let (key, value) = (&line[..eq], &line[eq + 1..]);
            let int = || std::str::from_utf8(value).ok()?.split('.').next()?.parse::<u64>().ok();
            match key {
                b"path" if !self.sparse || self.name.is_none() => self.name = Some(value.to_vec()),
                b"GNU.sparse.name" => self.name = Some(value.to_vec()),
                b"linkpath" => self.link = Some(value.to_vec()),
                b"size" => self.size = Some(int()?),
                b"mtime" => self.time = int(), // one before 1970 is none
                _ => {}
            }
            if key.starts_with(b"GNU.sparse.") { self.sparse = true; }
        }
        Some(())
    }
}

/// The data of a note, whole.
fn note(s: &mut dyn Source, size: u64) -> io::Result<Vec<u8>> {
    if size > NOTE_MAX { return Err(damaged("")); }
    let mut v = vec![0; size as usize];
    let mut part = Part { s, left: size };
    part.read_exact(&mut v)?;
    s.skip(padding(size))?;
    Ok(v)
}

fn padding(size: u64) -> u64 { (BLOCK - size % BLOCK) % BLOCK }

/// Shows every entry to `visit`, with its data; false from it ends the walk. `decode` makes a name of its bytes.
pub(super) fn walk(s: &mut dyn Source, decode: &dyn Fn(&[u8]) -> String, visit: &mut dyn FnMut(Found, &mut dyn Read) -> io::Result<bool>) -> io::Result<()> {
    let mut notes = Notes::default();
    let mut first = true;
    loop {
        let Some(h) = block(s)? else { return if first { Err(damaged("")) } else { Ok(()) } };
        if h.iter().all(|&c| c == 0) { return Ok(()); }
        if !sum_fits(&h) { return Err(damaged("")); }
        first = false;
        let kind = h[156];
        let mut size = number(&h[124..136]).ok_or_else(|| damaged(""))?;
        match kind {
            b'x' | b'X' => { notes.pax(&note(s, size)?).ok_or_else(|| damaged(""))?; continue; }
            b'L' => { notes.name = Some(text(&note(s, size)?).to_vec()); continue; }
            b'K' => { notes.link = Some(text(&note(s, size)?).to_vec()); continue; }
            b'g' | b'V' => { s.skip(size)?; s.skip(padding(size))?; continue; } // defaults for all entries, a label of the archive
            _ => {}
        }
        let n = std::mem::take(&mut notes);
        let name = n.name.unwrap_or_else(|| {
            let (name, prefix) = (text(&h[..100]), text(&h[345..500]));
            if &h[257..263] == b"ustar\0" && !prefix.is_empty() { [prefix, b"/", name].concat() } else { name.to_vec() }
        });
        let what = match kind {
            _ if n.sparse => What::Sparse,
            b'S' => What::Sparse,
            0 | b'0' | b'7' if name.ends_with(b"/") => What::Dir, // from before there was a kind for them
            0 | b'0' | b'7' => What::File,
            b'5' | b'D' => What::Dir,
            b'1' => What::Link(decode(&n.link.unwrap_or_else(|| text(&h[157..257]).to_vec()))),
            _ => What::Other,
        };
        // these have no data, whatever the header says
        if matches!(kind, b'1'..=b'6') { size = 0; } else if let Some(real) = n.size { size = real; }
        if kind == b'S' { // the map of the holes goes on after the header
            let mut more = h[482] != 0;
            while more { more = block(s)?.ok_or(io::ErrorKind::UnexpectedEof)?[504] != 0; }
        }
        let time = n.time.or_else(|| number(&h[136..148]));
        let mut data = Part { s, left: size };
        let on = visit(Found { name: decode(&name), what, size, time: ticks(time) }, &mut data)?;
        if !on { return Ok(()); }
        let left = data.left;
        s.skip(left)?;
        s.skip(padding(size))?;
    }
}
