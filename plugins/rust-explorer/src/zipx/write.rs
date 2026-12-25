use super::*; use super::deflate::{CHUNK, Deflater, deflate}; use crate::exact as fs; use super::{crypt::{Seal, Secret}, times::dos_time}; use std::{io::{self, Read, Write}, path::{Path}};
// ---------- ZIP container: writing ----------

pub(super) const U32_MAX: u64 = 0xFFFF_FFFF;

/// A file compressed in memory by a worker thread, ready to be written.
pub struct Prepared {
    name: String,
    time: (u16, u16),
    method: u16,
    crc: u32,
    usize: u64,
    data: Vec<u8>,
    sealed: bool, // `data` is encrypted, `crc` left empty
}

impl Prepared {
    pub fn uncompressed_size(&self) -> u64 {
        self.usize
    }
}

/// `prepare` for an archive with a password.
pub fn prepare_sealed(name: String, path: &Path, secret: &Secret) -> io::Result<Prepared> {
    let mut p = prepare(name, path)?;
    let mut seal = Seal::new(secret)?;
    seal.data(&mut p.data);
    p.data.splice(0..0, seal.head.iter().copied());
    p.data.extend_from_slice(&seal.tag());
    (p.crc, p.sealed) = (0, true); // AE-2: the checksum would tell something about the file
    Ok(p)
}

/// Reads and compresses one file (the caller keeps these small: it all sits in memory).
pub fn prepare(name: String, path: &Path) -> io::Result<Prepared> {
    let raw = fs::read(path)?;
    let time = dos_time(path);
    let crc = crc32(0, &raw);
    let data = deflate(&raw);
    if raw.is_empty() || data.len() >= raw.len() {
        return Ok(Prepared { name, time, method: 0, crc, usize: raw.len() as u64, data: raw, sealed: false });
    }
    Ok(Prepared { name, time, method: 8, crc, usize: raw.len() as u64, data, sealed: false })
}

struct Cd {
    name: String,
    time: (u16, u16),
    method: u16,
    crc: u32,
    csize: u64,
    usize: u64,
    offset: u64,
    dir: bool,
    sealed: bool,
}

pub struct Writer<W: Write> {
    w: W,
    pos: u64,
    cd: Vec<Cd>,
    limit: u64, // sizes and offsets from here on need ZIP64 fields
}

fn le16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn le32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn le64(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

impl<W: Write> Writer<W> {
    pub fn new(w: W) -> Self {
        Writer { w, pos: 0, cd: vec![], limit: U32_MAX }
    }

    /// Tests: ZIP64 fields from a small size on, to exercise them without gigabytes.
    #[cfg(test)]
    pub(super) fn with_limit(mut self, limit: u64) -> Self {
        self.limit = limit;
        self
    }

    fn put(&mut self, b: &[u8]) -> io::Result<()> {
        self.w.write_all(b)?;
        self.pos += b.len() as u64;
        Ok(())
    }

    pub fn add_dir(&mut self, name: &str, time: (u16, u16)) -> io::Result<()> {
        let name = format!("{}/", name.trim_end_matches('/'));
        let offset = self.pos;
        let mut h = vec![];
        local_header(&mut h, &name, time, 0, 0, 0, 0, false, false);
        self.put(&h)?;
        self.cd.push(Cd { name, time, method: 0, crc: 0, csize: 0, usize: 0, offset, dir: true, sealed: false });
        Ok(())
    }

    pub fn add_prepared(&mut self, f: Prepared) -> io::Result<()> {
        let offset = self.pos;
        let mut h = vec![];
        local_header(&mut h, &f.name, f.time, f.method, f.crc, f.data.len() as u32, f.usize as u32, false, f.sealed);
        self.put(&h)?;
        self.put(&f.data)?;
        self.cd.push(Cd { name: f.name, time: f.time, method: f.method, crc: f.crc, csize: f.data.len() as u64, usize: f.usize, offset, dir: false, sealed: f.sealed });
        Ok(())
    }

    /// A big file streamed from disk (sizes are unknown up front: ZIP64 data descriptor). A reader thread keeps the next chunk
    /// coming while this one is compressed. With a `secret` the entry is encrypted. `done` is told the bytes read in each step; false stops with an Interrupted error.
    pub fn add_stream(&mut self, name: String, path: &Path, secret: Option<&Secret>, mut done: impl FnMut(u64) -> bool) -> io::Result<()> {
        let time = dos_time(path);
        let mut f = fs::File::open(path)?;
        let offset = self.pos;
        let mut h = vec![];
        local_header(&mut h, &name, time, 8, 0, U32_MAX as u32, U32_MAX as u32, true, secret.is_some());
        self.put(&h)?;
        let mut seal = secret.map(Seal::new).transpose()?;
        if let Some(s) = &seal { self.put(&s.head)?; }
        let (mut d, mut out) = (Deflater::new(), Vec::new());
        let (mut crc, mut total, mut csize) = (0u32, 0u64, 0u64);
        let (tx, rx) = std::sync::mpsc::sync_channel::<io::Result<Vec<u8>>>(2);
        std::thread::scope(|s| -> io::Result<()> {
            s.spawn(move || loop {
                let mut buf = vec![0u8; CHUNK];
                let mut n = 0;
                let r = loop {
                    if n == CHUNK {
                        break Ok(n);
                    }
                    match f.read(&mut buf[n..]) {
                        Ok(0) => break Ok(n),
                        Ok(k) => n += k,
                        Err(e) => break Err(e),
                    }
                };
                let last = !matches!(r, Ok(n) if n == CHUNK);
                let msg = r.map(|n| { buf.truncate(n); buf });
                if tx.send(msg).is_err() || last {
                    break; // the writer gave up, or the file ended
                }
            });
            for r in rx {
                let buf = r?;
                if buf.is_empty() {
                    break;
                }
                crc = crc32(crc, &buf);
                total += buf.len() as u64;
                out.clear();
                d.chunk(&buf, &mut out);
                if let Some(s) = &mut seal { s.data(&mut out); }
                csize += out.len() as u64;
                self.put(&out)?;
                if !done(buf.len() as u64) {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
                }
            }
            Ok(())
        })?;
        out.clear();
        d.finish(&mut out);
        if let Some(s) = &mut seal { s.data(&mut out); }
        csize += out.len() as u64;
        self.put(&out)?;
        if let Some(s) = seal { self.put(&s.tag())?; (crc, csize) = (0, csize + Seal::OVERHEAD); }
        let mut dd = vec![];
        le32(&mut dd, 0x0807_4b50);
        le32(&mut dd, crc);
        le64(&mut dd, csize);
        le64(&mut dd, total);
        self.put(&dd)?;
        self.cd.push(Cd { name, time, method: 8, crc, csize, usize: total, offset, dir: false, sealed: secret.is_some() });
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        let start = self.pos;
        let mut v = vec![];
        for e in &self.cd {
            let mut x = vec![]; // zip64 extra: only the fields that do not fit 32 bits, in this order
            let (us, cs, of) = (e.usize >= self.limit, e.csize >= self.limit, e.offset >= self.limit);
            if us {
                le64(&mut x, e.usize);
            }
            if cs {
                le64(&mut x, e.csize);
            }
            if of {
                le64(&mut x, e.offset);
            }
            let big = |b: bool, v: u64| if b { U32_MAX as u32 } else { v as u32 };
            let mut extra = vec![];
            if !x.is_empty() {
                le16(&mut extra, 1);
                le16(&mut extra, x.len() as u16);
                extra.extend_from_slice(&x);
            }
            if e.sealed { aes_extra(&mut extra, e.method); }
            le32(&mut v, 0x0201_4b50);
            le16(&mut v, 45 | 10 << 8); // made by: 4.5, FAT
            le16(&mut v, if e.sealed { 51 } else if x.is_empty() { 20 } else { 45 });
            le16(&mut v, 0x0800 | e.sealed as u16); // UTF-8 names
            le16(&mut v, if e.sealed { 99 } else { e.method });
            le16(&mut v, e.time.0);
            le16(&mut v, e.time.1);
            le32(&mut v, e.crc);
            le32(&mut v, big(cs, e.csize));
            le32(&mut v, big(us, e.usize));
            le16(&mut v, e.name.len() as u16);
            le16(&mut v, extra.len() as u16);
            le16(&mut v, 0);
            le16(&mut v, 0);
            le16(&mut v, 0);
            le32(&mut v, if e.dir { 0x10 } else { 0x20 }); // DOS attributes: directory / archive
            le32(&mut v, big(of, e.offset));
            v.extend_from_slice(e.name.as_bytes());
            v.extend_from_slice(&extra);
        }
        let (n, size) = (self.cd.len() as u64, v.len() as u64);
        let z64 = n >= 0xFFFF || start >= self.limit || size >= self.limit;
        if z64 {
            let z = start + size;
            le32(&mut v, 0x0606_4b50); // zip64 end of central directory
            le64(&mut v, 44);
            le16(&mut v, 45);
            le16(&mut v, 45);
            le32(&mut v, 0);
            le32(&mut v, 0);
            le64(&mut v, n);
            le64(&mut v, n);
            le64(&mut v, size);
            le64(&mut v, start);
            le32(&mut v, 0x0706_4b50); // locator
            le32(&mut v, 0);
            le64(&mut v, z);
            le32(&mut v, 1);
        }
        le32(&mut v, 0x0605_4b50);
        le16(&mut v, 0);
        le16(&mut v, 0);
        let sat = |v: u64, m: u64| if z64 { m } else { v }; // with a ZIP64 directory the old fields hold the markers
        le16(&mut v, sat(n, 0xFFFF) as u16);
        le16(&mut v, sat(n, 0xFFFF) as u16);
        le32(&mut v, sat(size, U32_MAX) as u32);
        le32(&mut v, sat(start, U32_MAX) as u32);
        le16(&mut v, 0);
        self.put(&v)?;
        self.w.flush()?;
        Ok(self.w)
    }
}

#[allow(clippy::too_many_arguments)]
fn local_header(h: &mut Vec<u8>, name: &str, time: (u16, u16), method: u16, crc: u32, csize: u32, usize: u32, stream: bool, sealed: bool) {
    le32(h, 0x0403_4b50);
    le16(h, if sealed { 51 } else if stream { 45 } else { 20 });
    le16(h, 0x0800 | if stream { 8 } else { 0 } | sealed as u16);
    le16(h, if sealed { 99 } else { method });
    le16(h, time.0);
    le16(h, time.1);
    le32(h, crc);
    le32(h, csize);
    le32(h, usize);
    le16(h, name.len() as u16);
    le16(h, if stream { 20 } else { 0 } + if sealed { 11 } else { 0 });
    h.extend_from_slice(name.as_bytes());
    if stream {
        le16(h, 1); // zip64 extra: the real sizes follow in the data descriptor
        le16(h, 16);
        le64(h, 0);
        le64(h, 0);
    }
    if sealed { aes_extra(h, method); }
}

/// The field that says an entry is encrypted with AES-256 the AE-2 way, and how it was packed before.
fn aes_extra(v: &mut Vec<u8>, method: u16) {
    le16(v, 0x9901);
    le16(v, 7);
    le16(v, 2);
    v.extend_from_slice(b"AE\x03");
    le16(v, method);
}
