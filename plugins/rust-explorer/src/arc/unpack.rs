//! Writing files out of an archive, and the readers that notice a cancelled job.
use super::{Kind, Pack, index::{Builder, Dest, Index, Plan}, sevenz, streams, tar::{self, Source, What, damaged}};
use crate::zipx;
use std::{fs::File, io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write}, path::Path, time::{Duration, SystemTime, UNIX_EPOCH}};

/// Told the bytes written (or 0, while only reading); false = stop.
pub(super) type Step<'a> = &'a (dyn Fn(u64) -> bool + 'a);

fn told(step: Step, n: u64) -> io::Result<()> {
    // not `Interrupted`: readers would just try again
    if step(n) { Ok(()) } else { Err(io::Error::other("cancelled")) }
}

/// A reader that stops with the job.
pub(super) struct Watched<'a, R> { pub(super) r: R, pub(super) step: Step<'a> }

impl<R: Read> Read for Watched<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> { told(self.step, 0)?; self.r.read(buf) }
}
impl<R: Seek> Seek for Watched<'_, R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> { self.r.seek(to) }
}

/// A plain .tar: what is not wanted is jumped over.
struct Plain<'a> { r: BufReader<Watched<'a, File>>, at: u64, len: u64 }

impl Read for Plain<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> { let n = self.r.read(buf)?; self.at += n as u64; Ok(n) }
}
impl Source for Plain<'_> {
    fn skip(&mut self, n: u64) -> io::Result<()> {
        if n > self.len.saturating_sub(self.at) { return Err(io::ErrorKind::UnexpectedEof.into()); }
        self.r.seek_relative(n as i64)?; // the length of a file fits
        self.at += n;
        Ok(())
    }
}

/// A compressed one has to be read through.
struct Packed<'a> { r: BufReader<Watched<'a, Box<dyn Read + 'a>>> }

impl Read for Packed<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> { self.r.read(buf) }
}
impl Source for Packed<'_> {
    fn skip(&mut self, n: u64) -> io::Result<()> {
        if io::copy(&mut self.r.by_ref().take(n), &mut io::sink())? == n { Ok(()) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
    }
}

fn open<'a>(archive: &Path, pack: Pack, step: Step<'a>) -> io::Result<Box<dyn Source + 'a>> {
    let f = File::open(archive)?;
    Ok(if pack == Pack::None {
        let len = f.metadata()?.len();
        Box::new(Plain { r: BufReader::with_capacity(1 << 16, Watched { r: f, step }), at: 0, len })
    } else {
        Box::new(Packed { r: BufReader::with_capacity(1 << 16, Watched { r: streams::unpacked(Watched { r: f, step }, pack)?, step }) })
    })
}

/// Reads the list of what is inside.
pub(super) fn index(archive: &Path, kind: Kind, step: Step) -> Result<Index, String> {
    let Kind::Tar(pack) = kind else { return sevenz::index(archive, step) };
    let mut b = Builder::default();
    let mut at = 0;
    let mut run = || {
        let mut s = open(archive, pack, step)?;
        tar::walk(&mut *s, &zipx::system_name, &mut |e, _| {
            match e.what {
                What::File | What::Sparse => b.add(&e.name, false, (e.size, e.time), at, e.what == What::File),
                What::Dir => b.add(&e.name, true, (0, e.time), at, true),
                What::Link(to) => b.link(&e.name, &to),
                What::Other => b.leave_out(&e.name),
            }.map_err(io::Error::other)?;
            at += 1;
            Ok(true)
        })?;
        // to the end, where the compression keeps its checksum
        if pack != Pack::None { io::copy(&mut s, &mut io::sink())?; }
        io::Result::Ok(())
    };
    run().map_err(text)?;
    Ok(b.finish())
}

/// The names of errors in our words.
fn text(e: io::Error) -> String {
    if e.kind() == io::ErrorKind::UnexpectedEof { super::damaged_text().into() } else { e.to_string() }
}

pub(super) fn extract(archive: &Path, kind: Kind, plan: &mut Plan, step: Step) -> Result<(), String> {
    match kind {
        Kind::Tar(pack) if !plan.files.is_empty() => {
            let mut at = 0;
            let mut s = open(archive, pack, step).map_err(text)?;
            tar::walk(&mut *s, &zipx::system_name, &mut |_, data| {
                if let Some(dests) = plan.files.remove(&at) { save(data, &dests, step).map_err(io::Error::other)?; }
                at += 1;
                Ok(!plan.files.is_empty())
            }).map_err(text)?;
        }
        Kind::Tar(_) => {}
        _ => sevenz::extract(archive, plan, step)?,
    }
    // the archive changed since its list was read
    if let Some(d) = plan.files.values().flatten().next() { return Err(damaged(&d.name).to_string()); }
    Ok(())
}

/// FILETIME ticks as a time; None for none and for what no calendar reaches.
pub(super) fn moment(ticks: u64) -> Option<SystemTime> {
    let t = ticks.checked_sub(116_444_736_000_000_000)?;
    UNIX_EPOCH.checked_add(Duration::new(t / 10_000_000, (t % 10_000_000) as u32 * 100))
}

/// Writes the data of one entry to its place, or to several when they are hard links of one file. Half a file never stays.
pub(super) fn save(data: &mut dyn Read, dests: &[Dest], step: Step) -> Result<(), String> {
    let mut whole = None;
    for d in dests {
        let ctx = |e: io::Error| if e.kind() == io::ErrorKind::UnexpectedEof { damaged(&d.name).to_string() } else { format!("{}: {e}", d.name) };
        if let Some(dir) = d.path.parent() { std::fs::create_dir_all(dir).map_err(ctx)?; }
        let path = zipx::unused(d.path.clone());
        let written = match &whole {
            None => write(data, &path, d, step),
            Some(first) => File::open(first).and_then(|mut f| write(&mut f, &path, d, step)),
        };
        match written {
            Ok(()) => { whole.get_or_insert(path); }
            Err(e) => {
                if e.kind() != io::ErrorKind::AlreadyExists { let _ = std::fs::remove_file(&path); } // that one is not ours
                return Err(ctx(e));
            }
        }
    }
    Ok(())
}

/// Exactly as many bytes as the archive announced, into a file that was not there before.
fn write(data: &mut dyn Read, path: &Path, d: &Dest, step: Step) -> io::Result<()> {
    let mut w = BufWriter::with_capacity(1 << 20, File::options().write(true).create_new(true).open(path)?);
    let (mut left, mut buf) = (d.size, vec![0u8; 1 << 16]);
    loop {
        let k = data.read(&mut buf)?; // also after the last byte: there the checksum of the entry is looked at
        if k as u64 > left || (k == 0 && left > 0) { return Err(io::ErrorKind::UnexpectedEof.into()); }
        if k == 0 { break; }
        w.write_all(&buf[..k])?;
        left -= k as u64;
        told(step, k as u64)?;
    }
    let file = w.into_inner().map_err(|e| e.into_error())?;
    if let Some(t) = moment(d.time) { let _ = file.set_modified(t); }
    Ok(())
}
