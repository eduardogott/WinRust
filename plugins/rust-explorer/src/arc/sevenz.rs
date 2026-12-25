//! 7z through sevenz-rust2, also with AES-256: a password can lock the list of names, the contents, or both.
use super::{index::{Builder, Dest, Index, Plan}, streams::MEM_KB, unpack::{Step, Watched, save}};
use crate::{zippass, zipx::Secret};
use sevenz_rust2::{Archive, BlockDecoder, Error, Password};
use std::{collections::HashMap, fs::File, io::{self, Read}, path::Path};

const TASTE: u64 = 1 << 20; // so much of a locked block is unpacked to see whether a password fits

/// A password as 7-Zip takes it. None: bytes of an old code page, which only ZIP programs used.
pub(crate) fn password(s: &Secret) -> Option<Password> { std::str::from_utf8(s.bytes()).ok().filter(|s| !s.is_empty()).map(Password::from) }

fn text(e: Error) -> String {
    match e {
        Error::MaybeBadPassword(_) | Error::ChecksumVerificationFailed | Error::NextHeaderCrcMismatch => super::damaged_text().into(),
        e => e.to_string(),
    }
}

fn read<'a>(f: &mut Watched<'a, File>, password: &Password) -> Result<Archive, Error> { Archive::read_with_memory_limit(f, password, MEM_KB as usize) }

/// The archive with its list; the user is asked for a password when the list itself is locked.
fn open<'a>(archive: &Path, step: Step<'a>) -> Result<(Archive, Watched<'a, File>), String> {
    let mut f = Watched { r: File::open(archive).map_err(|e| e.to_string())?, step };
    match read(&mut f, &Password::empty()) {
        Ok(a) => return Ok((a, f)),
        Err(Error::PasswordRequired) => {}
        Err(e) => return Err(text(e)),
    }
    let mut opened = Err(String::new());
    let name = archive.file_name().unwrap_or_default().to_string_lossy();
    let secret = zippass::find(archive, &name, false, |s| {
        let Some(p) = password(s) else { return false };
        match read(&mut f, &p) {
            Ok(a) => opened = Ok(a),
            Err(_) if !step(0) => opened = Err("cancelled".into()),
            // no password changes these
            Err(e @ (Error::MaxMemLimited { .. } | Error::UnsupportedCompressionMethod(_) | Error::UnsupportedVersion { .. })) => opened = Err(text(e)),
            Err(_) => return false,
        }
        true
    })?;
    if opened.is_err() { zippass::forget(archive, &secret); } // it was not seen to fit
    opened.map(|a| (a, f))
}

/// A symbolic link or a junction, as Windows and as Unix programs mark them: its data is a path, not a file.
fn is_link(attributes: u32) -> bool { attributes & 0x400 != 0 || (attributes & 0x8000 != 0 && attributes >> 28 == 0xA) }

pub(super) fn index(archive: &Path, step: Step) -> Result<Index, String> {
    let (a, _) = open(archive, step)?;
    let mut b = Builder::default();
    for (i, f) in a.files.iter().enumerate().filter(|(_, f)| !f.is_anti_item()) {
        if is_link(f.windows_attributes()) { b.leave_out(f.name())?; continue; }
        b.add(f.name(), f.is_directory(), (f.size(), u64::from(f.last_modified_date())), i as u64, true)?;
    }
    Ok(b.finish())
}

/// The data of one entry; knows whether it was the archive that failed and not the disk it is written to.
struct Noted<'a> { r: &'a mut dyn Read, left: u64, broken: bool }

impl Read for Noted<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let r = self.r.read(buf);
        match &r {
            Ok(0) if !buf.is_empty() => self.broken |= self.left > 0,
            Ok(n) => self.left = self.left.saturating_sub(*n as u64),
            Err(_) => self.broken = true,
        }
        r
    }
}

enum Fail { Data(String), Place(String) } // the archive (perhaps a wrong password), or the disk, a stop

/// One block of the archive and what is wanted of it: entry -> where to.
struct Block<'a> { a: &'a Archive, at: usize, first: usize, last: usize, wanted: HashMap<usize, Vec<Dest>> }

impl Block<'_> {
    fn decoder<'b, 'f>(&'b self, password: &'b Password, f: &'b mut Watched<'f, File>, threads: u32) -> BlockDecoder<'b, Watched<'f, File>> {
        BlockDecoder::new_with_memory_limit(threads, MEM_KB as usize, self.at, self.a, password, f)
    }

    /// Whether the start of the block makes sense with `password`.
    fn fits(&self, password: &Password, f: &mut Watched<File>) -> bool {
        let mut enough = false;
        let r = self.decoder(password, f, 1).for_each_entries(&mut |e, data| {
            if !e.has_stream() { return Ok(true); }
            // the reader looks at the checksum after the last byte: taste past the end of a short entry
            enough = io::copy(&mut data.take(TASTE), &mut io::sink())? > 0 || e.size() == 0;
            Ok(false)
        });
        r.is_ok() && enough
    }

    /// Writes the wanted files; `done` counts those that arrived whole.
    fn unpack(&self, password: &Password, f: &mut Watched<File>, step: Step, done: &mut usize) -> Result<(), Fail> {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        let (mut at, mut failed) = (self.first, None);
        let r = self.decoder(password, f, threads).for_each_entries(&mut |e, data| {
            let i = at;
            at += 1;
            if i > self.last { return Ok(false); }
            let Some(dests) = self.wanted.get(&i).filter(|_| e.has_stream()) else { return Ok(true) };
            let mut data = Noted { r: data, left: e.size(), broken: false };
            if let Err(e) = save(&mut data, dests, step) {
                failed = Some(if data.broken { Fail::Data(e) } else { Fail::Place(e) });
                return Err(Error::Other("stopped".into()));
            }
            *done += 1;
            Ok(true)
        });
        if !step(0) { return Err(Fail::Place("cancelled".into())); }
        if let Some(e) = failed { return Err(e); }
        r.map(drop).map_err(|e| Fail::Data(text(e)))
    }
}

pub(super) fn extract(archive: &Path, plan: &mut Plan, step: Step) -> Result<(), String> {
    let (a, mut f) = open(archive, step)?;
    let mut good: Option<Password> = None; // what opened the last locked block, nearly always right for the next
    let none = Password::empty();
    let mut proven = false; // files came out with a password
    for at in 0..a.blocks.len() {
        let first = a.stream_map.block_first_file_index[at];
        let end = first + BlockDecoder::new(1, at, &a, &none, &mut f).entry_count();
        let wanted: HashMap<usize, Vec<Dest>> = (first..end).filter(|&i| a.files[i].has_stream()).filter_map(|i| Some((i, plan.files.remove(&(i as u64))?))).collect();
        // a block is one stream: nothing after its last wanted file has to be unpacked, and no block without one
        let Some(&last) = wanted.keys().max() else { continue };
        let block = Block { a: &a, at, first, last, wanted };
        let mut done = 0;
        if !a.is_file_encrypted(last) {
            match block.unpack(&none, &mut f, step, &mut done) { Ok(()) => continue, Err(Fail::Data(e) | Fail::Place(e)) => return Err(e) }
        }
        let mut wrong = false;
        loop {
            let (mut secret, known) = (None, good.is_some());
            let p = match good.take() {
                Some(p) => p,
                None => {
                    let mut stopped = false;
                    let found = zippass::find(archive, a.files[last].name(), wrong, |s| {
                        if password(s).is_some_and(|p| block.fits(&p, &mut f)) { return true; }
                        stopped = !step(0); // a stop must not look like a wrong password
                        stopped
                    });
                    // giving up on a part that the right password did not open is worth a message
                    let found = found.map_err(|e| if e.is_empty() && proven { format!("{}: {}", a.files[last].name(), super::damaged_text()) } else { e })?;
                    if stopped { zippass::forget(archive, &found); return Err("cancelled".into()); }
                    let p = password(&found).ok_or_else(String::new)?;
                    secret = Some(found);
                    p
                }
            };
            match block.unpack(&p, &mut f, step, &mut done) {
                Ok(()) => { (good, proven) = (Some(p), true); break; }
                Err(Fail::Place(e)) => return Err(e),
                // a file with the right checksum came out: the password is right and the archive is damaged
                Err(Fail::Data(e)) if done > 0 => return Err(e),
                Err(Fail::Data(_)) => {
                    // the password of another block says nothing about this one, unless it is the user who has to look
                    if let Some(s) = secret { zippass::forget(archive, &s); }
                    wrong = !known;
                }
            }
        }
    }
    // files without data are in no block
    let empty: Vec<u64> = plan.files.keys().copied().filter(|&i| a.files.get(i as usize).is_some_and(|f| !f.has_stream())).collect();
    for i in empty { if let Some(dests) = plan.files.remove(&i) { save(&mut io::empty(), &dests, step)?; } }
    Ok(())
}
