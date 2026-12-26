//! Packing into a new .7z with a password: LZMA2 and AES-256, the names of the files locked too when the user wants that.
use super::*;
use super::archive::{cancelled_text, gather, packing_label, zip_name};
use super::volume::seek_penalty;
use super::walk::{Entry, JobProduct, spawn};
use crate::{arc::password, exact as fs, zipx::Secret};
use sevenz_rust2::{ArchiveEntry, ArchiveWriter, EncoderConfiguration, NtTime, PreparedBlock, SourceReader, encoder_options::{AesEncoderOptions, Lzma2Options}, prepare_block};
use std::{io::{self, Read}, os::windows::fs::MetadataExt, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering::Relaxed}}};

/// Files share a block (they compress better together) until it has this many bytes; what is bigger is streamed by itself.
const BLOCK: u64 = if cfg!(test) { 1 << 20 } else { 32 << 20 };
const LEVEL: u32 = 5;
const THREADS: usize = 8; // each takes about 100 MB
const CYCLES: u8 = 19; // 2^19 rounds from password to key, as 7-Zip does; the crate's own 2^8 would be guessed fast

/// Packs `from` into the new `dest`. `hide`: nobody without the password sees the names either.
pub fn seven(h: isize, from: Vec<PathBuf>, dest: PathBuf, secret: Secret, hide: bool) -> bool {
    spawn(h, packing_label(&dest), move |p| {
        let r = pack_seven(&from, &dest, &secret, hide, p);
        if p.cancelled() { return Ok(JobProduct::None); }
        r.map(|_| JobProduct::Invalidate).map_err(Into::into)
    })
}

/// How a block is stored: the coder next to the file comes first. Each block starts its cipher anew, so each needs a new IV; the
/// salt can stay, which saves working out the key again.
fn methods(aes: &AesEncoderOptions, lzma: Lzma2Options) -> Vec<EncoderConfiguration> {
    let fresh = AesEncoderOptions { iv: AesEncoderOptions::new(sevenz_rust2::Password::empty()).iv, ..aes.clone() };
    vec![fresh.into(), lzma.into()]
}

fn entry(src: &Path, rel: &Path, dir: bool) -> ArchiveEntry {
    const KEEP: u32 = 0x37; // read-only, hidden, system, folder, archive: not what only this disk knows (compressed, offline, a link)
    let mut e = if dir { ArchiveEntry::new_directory(&zip_name(rel)) } else { ArchiveEntry::new_file(&zip_name(rel)) };
    if let Ok(m) = fs::metadata(src) {
        (e.has_last_modified_date, e.last_modified_date) = (m.last_write_time() > 0, NtTime::from(m.last_write_time()));
        (e.has_windows_attributes, e.windows_attributes) = (true, m.file_attributes() & KEEP);
    }
    e
}

/// A file that is opened when its turn comes and closed at its end: a block can hold thousands.
struct Turn<'a> { path: &'a Path, rel: &'a Path, file: Option<std::fs::File>, over: bool, p: &'a Progress, why: &'a Mutex<Option<String>> }

impl Turn<'_> {
    fn step(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.over { return Ok(0); }
        if self.file.is_none() {
            self.p.set_current(self.rel);
            self.file = Some(fs::File::open(self.path)?);
        }
        let n = self.file.as_mut().map_or(Ok(0), |f| f.read(buf))?;
        self.p.bytes.fetch_add(n as u64, Relaxed);
        if n == 0 && !buf.is_empty() {
            (self.over, self.file) = (true, None);
            self.p.files.fetch_add(1, Relaxed);
        }
        Ok(n)
    }
}

impl Read for Turn<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let r = if self.p.wait() { self.step(buf) } else { Err(io::Error::other(cancelled_text())) };
        r.inspect_err(|e| _ = self.why.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(format!("{}: {e}", self.path.display())))
    }
}

/// Neighbours together until they are `BLOCK` bytes; a file above that alone.
fn blocks<'a>(files: &[&'a Entry]) -> Vec<Vec<&'a Entry>> {
    let (mut all, mut size) = (Vec::<Vec<&Entry>>::new(), u64::MAX);
    for e in files {
        let len = e.2.unwrap_or(0);
        size = size.saturating_add(len);
        match all.last_mut() { Some(b) if size <= BLOCK => b.push(e), _ => { all.push(vec![e]); size = len; } }
    }
    all
}

pub(super) fn pack_seven(from: &[PathBuf], dest: &Path, secret: &Secret, hide: bool, p: &Progress) -> Result<(), String> {
    let entries = gather(from, dest, p)?;
    // a new file or none: what stood there under this name is not ours to remove below
    let file = fs::OpenOptions::new().write(true).create_new(true).open(fs::exact(dest)).map_err(|e| format!("{}: {e}", dest.display()))?;
    write(&entries, file, (from, dest), secret, hide, p).inspect_err(|_| _ = fs::remove_file(dest))
}

fn write(entries: &[Entry], file: std::fs::File, (from, dest): (&[PathBuf], &Path), secret: &Secret, hide: bool, p: &Progress) -> Result<(), String> {
    let why = Mutex::new(None); // which file could not be read, in better words than the crate's
    let out = |e: &dyn std::fmt::Display| why.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_else(|| format!("{}: {e}", dest.display()));
    let password = password(secret).ok_or("password")?;
    let aes = AesEncoderOptions { num_cycles_power: CYCLES, ..AesEncoderOptions::new(password) };
    let mut w = ArchiveWriter::new(io::BufWriter::with_capacity(1 << 20, file)).map_err(|e| out(&e))?;
    w.set_encrypt_header(hide);
    for (src, rel, size) in entries.iter().filter(|e| e.2.is_none_or(|n| n == 0)) {
        w.push_archive_entry::<&[u8]>(entry(src, rel, size.is_none()), None).map_err(|e| out(&e))?;
        if size.is_some() { p.files.fetch_add(1, Relaxed); }
    }
    let (small, big): (Vec<&Entry>, Vec<&Entry>) = entries.iter().filter(|e| e.2.is_some_and(|n| n > 0)).partition(|e| e.2.is_some_and(|n| n <= BLOCK));
    let hdd = from.iter().any(|p| seek_penalty(p)) || seek_penalty(dest);
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(THREADS);
    let (small, next) = (blocks(&small), AtomicUsize::new(0));
    let threads = if hdd { 1 } else { cores }.min(small.len());
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<PreparedBlock, String>>(threads); // bounded: memory stays small
    std::thread::scope(|s| {
        for _ in 0..threads {
            let tx = tx.clone();
            let (small, next, aes, why, out) = (&small, &next, &aes, &why, &out);
            s.spawn(move || {
                while let Some(b) = small.get(next.fetch_add(1, Relaxed)) {
                    let mut lzma = Lzma2Options::from_level(LEVEL);
                    let size = b.iter().filter_map(|e| e.2).sum::<u64>();
                    lzma.set_dictionary_size(size.clamp(1 << 16, 8 << 20) as u32); // no more memory than the data needs
                    let readers = b.iter().map(|e| SourceReader::new(Turn { path: &e.0, rel: &e.1, file: None, over: false, p, why })).collect();
                    let r = prepare_block(Arc::new(methods(aes, lzma)), b.iter().map(|e| entry(&e.0, &e.1, false)).collect(), readers).map_err(|e| out(&e));
                    if tx.send(r).is_err() { break; } // the writer gave up
                }
            });
        }
        drop(tx);
        for r in rx {
            if !p.wait() { return Err(cancelled_text()); }
            w.push_prepared_block(r?).map_err(|e| out(&e))?;
        }
        Ok(())
    })?;
    for e in big {
        w.set_content_methods(methods(&aes, Lzma2Options::from_level_mt(LEVEL, cores as u32, BLOCK)));
        let r = Turn { path: &e.0, rel: &e.1, file: None, over: false, p, why: &why };
        w.push_archive_entry(entry(&e.0, &e.1, false), Some(r)).map_err(|e| out(&e))?;
    }
    if !p.wait() { return Err(cancelled_text()); }
    w.set_content_methods(methods(&aes, Lzma2Options::from_level(LEVEL))); // the list is locked with the cipher of these
    w.finish().map_err(|e| out(&e)).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arc, zippass::know};

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rx-seven-{name}"));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src/deep/empty")).unwrap();
        d
    }

    fn has(raw: &[u8], text: &str) -> bool {
        let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        raw.windows(wide.len()).any(|w| w == wide)
    }

    #[test]
    fn what_is_packed_comes_out_again_and_names_are_hidden_on_request() {
        let d = tmp("round");
        let noise: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        let files = [("secret-a.txt", b"hello".to_vec()), ("nothing", vec![]), ("deep/big.bin", noise.clone()), ("deep/пароль.txt", vec![7; 300_000]), ("deep/b", noise[..900_000].to_vec())];
        for (n, data) in &files { std::fs::write(d.join("src").join(n), data).unwrap(); }
        let p = Progress::new(String::new());
        for hide in [false, true] {
            let a = d.join(format!("{hide}.7z"));
            pack_seven(&[d.join("src")], &a, &Secret::text("пароль 1"), hide, &p).unwrap();
            let raw = std::fs::read(&a).unwrap();
            assert!(!raw.windows(5).any(|w| w == b"hello"));
            if hide {
                assert!(!has(&raw, "secret-a.txt") && arc::list_dir(&a, "src").is_err()); // nobody to ask here
                know(&a, "wrong");
                assert!(arc::list_dir(&a, "src").is_err());
            } else {
                assert_eq!(arc::list_dir(&a, "src").unwrap().len(), 3, "the list needs no password");
                know(&a, "wrong");
            }
            assert!(arc::extract(&a, &d.join("no"), None, |_| {}, |_| true).is_err());
            assert!(!d.join("no/src/secret-a.txt").exists());
            know(&a, "пароль 1");
            let out = d.join(format!("out-{hide}"));
            arc::extract(&a, &out, None, |_| {}, |_| true).unwrap();
            for (n, data) in &files { assert!(std::fs::read(out.join("src").join(n)).unwrap() == *data, "{n}"); }
            assert!(out.join("src/deep/empty").is_dir());
            let time = |p: PathBuf| std::fs::metadata(p).unwrap().last_write_time();
            assert_eq!(time(out.join("src/deep/b")), time(d.join("src/deep/b")));
        }
        assert_eq!(p.files.load(Relaxed), 10);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_stop_or_a_missing_file_leaves_no_archive_and_a_taken_name_stays() {
        let d = tmp("stop");
        std::fs::write(d.join("src/a"), vec![1; 100_000]).unwrap();
        let (a, s) = (d.join("a.7z"), Secret::text("x"));
        let p = Progress::new(String::new());
        p.cancel.store(true, Relaxed);
        assert!(pack_seven(&[d.join("src")], &a, &s, true, &p).is_err() && !a.exists());
        std::fs::write(&a, "mine").unwrap();
        assert!(pack_seven(&[d.join("src")], &a, &s, true, &Progress::new(String::new())).is_err());
        assert_eq!(std::fs::read(&a).unwrap(), b"mine");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn small_files_share_a_block() {
        let e = |n: u64| (PathBuf::new(), PathBuf::new(), Some(n));
        let all = [e(BLOCK / 2), e(BLOCK / 2), e(1), e(BLOCK), e(3), e(4)];
        let sizes: Vec<Vec<u64>> = blocks(&all.iter().collect::<Vec<_>>()).iter().map(|b| b.iter().map(|e| e.2.unwrap()).collect()).collect();
        assert_eq!(sizes, [vec![BLOCK / 2, BLOCK / 2], vec![1], vec![BLOCK], vec![3, 4]]);
        assert!(blocks(&[]).is_empty());
    }
}
