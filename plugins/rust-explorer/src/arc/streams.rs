//! The compressions around a .tar, each as a plain reader.
use super::tar::damaged;
use super::Pack;
use ruzstd::decoding::{FrameDecoder, StreamingDecoder};
use std::io::{self, BufRead, Read};

/// The most memory one decoder may ask for: an archive names the size of its own window.
pub(super) const MEM_KB: u32 = 1 << 20;

/// A buffered reader that can look ahead without taking anything.
pub(super) struct Raw<R> { r: R, buf: Vec<u8>, pos: usize, end: usize }

impl<R: Read> Raw<R> {
    pub(super) fn new(r: R) -> Self { Raw { r, buf: vec![0; 1 << 16], pos: 0, end: 0 } }

    /// The next `n` bytes, fewer only at the end.
    fn ahead(&mut self, n: usize) -> io::Result<&[u8]> {
        if self.end - self.pos < n {
            self.buf.copy_within(self.pos..self.end, 0);
            (self.end, self.pos) = (self.end - self.pos, 0);
            while self.end < n {
                match self.r.read(&mut self.buf[self.end..])? { 0 => break, k => self.end += k }
            }
        }
        Ok(&self.buf[self.pos..self.end.min(self.pos + n)])
    }
}

impl<R: Read> BufRead for Raw<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.pos == self.end { (self.pos, self.end) = (0, self.r.read(&mut self.buf)?); }
        Ok(&self.buf[self.pos..self.end])
    }
    fn consume(&mut self, n: usize) { self.pos = (self.pos + n).min(self.end); }
}

impl<R: Read> Read for Raw<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut have = self.fill_buf()?;
        let n = have.read(out)?;
        self.consume(n);
        Ok(n)
    }
}

/// The unpacked bytes of `r`.
pub(super) fn unpacked<'a>(r: impl Read + 'a, pack: Pack) -> io::Result<Box<dyn Read + 'a>> {
    let raw = Raw::new(r);
    Ok(match pack {
        Pack::None => Box::new(raw),
        Pack::Xz => Box::new(lzma_rust2::XzReader::new_mem_limit(raw, true, MEM_KB)),
        Pack::Gz | Pack::Bz2 | Pack::Zst => Box::new(Members { now: Some(Member::next(raw, pack)?.ok_or_else(|| damaged(""))?), pack }),
    })
}

/// Parallel packers write a file as many compressed parts, one after another; each decoder knows one.
struct Members<R: Read> { now: Option<Member<R>>, pack: Pack }

enum Member<R: Read> {
    Gz(flate2::bufread::GzDecoder<Raw<R>>),
    Bz2(bzip2::bufread::BzDecoder<Raw<R>>),
    Zst(Box<StreamingDecoder<Raw<R>, FrameDecoder>>),
}

impl<R: Read> Member<R> {
    /// The part that starts here; None = no more of them (what follows is padding, as gzip itself sees it).
    fn next(mut raw: Raw<R>, pack: Pack) -> io::Result<Option<Self>> {
        if pack == Pack::Zst { skip_notes(&mut raw)?; }
        let magic: &[u8] = match pack { Pack::Gz => &[0x1F, 0x8B], Pack::Bz2 => b"BZh", _ => &[0x28, 0xB5, 0x2F, 0xFD] };
        if raw.ahead(magic.len())? != magic { return Ok(None); }
        Ok(Some(match pack {
            Pack::Gz => Member::Gz(flate2::bufread::GzDecoder::new(raw)),
            Pack::Bz2 => Member::Bz2(bzip2::bufread::BzDecoder::new(raw)),
            _ => Member::Zst(Box::new(StreamingDecoder::new(raw).map_err(io::Error::other)?)), // it refuses windows over 100 MB itself
        }))
    }

    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self { Member::Gz(d) => d.read(buf), Member::Bz2(d) => d.read(buf), Member::Zst(d) => d.read(buf) }
    }

    /// The part is over: the rest of the file, once its checksum was right (the others look at theirs themselves).
    fn end(self) -> io::Result<Raw<R>> {
        Ok(match self {
            Member::Gz(d) => d.into_inner(),
            Member::Bz2(d) => d.into_inner(),
            Member::Zst(d) => {
                if d.decoder.get_checksum_from_data().is_some_and(|sum| d.decoder.get_calculated_checksum() != Some(sum)) { return Err(damaged("")); }
                d.into_inner()
            }
        })
    }
}

/// zstd's skippable frames: notes of the packer between the parts.
fn skip_notes<R: Read>(raw: &mut Raw<R>) -> io::Result<()> {
    loop {
        let h = raw.ahead(8)?;
        if h.len() < 8 || h[0] & 0xF0 != 0x50 || h[1..4] != [0x2A, 0x4D, 0x18] { return Ok(()); }
        let len = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64;
        raw.consume(8);
        if io::copy(&mut raw.by_ref().take(len), &mut io::sink())? != len { return Err(io::ErrorKind::UnexpectedEof.into()); }
    }
}

impl<R: Read> Read for Members<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let Some(now) = &mut self.now else { return Ok(0) };
            let n = now.read(buf)?;
            if n > 0 || buf.is_empty() { return Ok(n); }
            if let Some(over) = self.now.take() { self.now = Member::next(over.end()?, self.pack)?; }
        }
    }
}
