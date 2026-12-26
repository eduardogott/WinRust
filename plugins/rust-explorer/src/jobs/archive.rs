use super::*;
use super::volume::{seek_penalty};
use super::walk::{Entry, JobProduct, free_name, spawn, walk};
use crate::{arc, exact as fs};
use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicU64, Ordering::Relaxed}}};
use winrust_common::{t, tf};

// ---------- ZIP / 7z ----------

/// Files at most this big are compressed on worker threads in memory; bigger ones are streamed by the writer itself.
const PAR_MAX: u64 = 64 << 20;

pub(super) fn packing_label(dest: &Path) -> String {
    tf!("Упаковка {}", "Packing {}", ja: "{} を圧縮中", pt: "Compactando {}", zh: "正在压缩 {}", es: "Comprimiendo {}", de: "{} wird gepackt", fr: "Création de l’archive {}", tr: "{} paketleniyor", tw: "正在壓縮 {}", uk: "Пакування {}", dest.file_name().unwrap_or_default().to_string_lossy())
}

/// Packs `from` into the new ZIP `dest`, encrypted when there is a password.
pub fn zip(h: isize, from: Vec<PathBuf>, dest: PathBuf, secret: Option<crate::zipx::Secret>) -> bool {
    spawn(h, packing_label(&dest), move |p| {
        let r = pack(&from, &dest, secret.as_ref(), p).inspect_err(|_| _ = fs::remove_file(&dest));
        if p.cancelled() { return Ok(JobProduct::None); }
        r.map(|_| JobProduct::Invalidate).map_err(Into::into)
    })
}

/// Archive name of an entry: forward slashes, as ZIP wants.
pub(super) fn zip_name(rel: &Path) -> String {
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
pub(super) fn zip_now(from: &[PathBuf], dest: &Path, p: &Progress) -> Result<(), String> { pack(from, dest, None, p) }

pub(super) fn cancelled_text() -> String { t!("Отменено", "Cancelled", ja: "キャンセルされました", pt: "Cancelado", zh: "已取消", es: "Cancelado", de: "Abgebrochen", fr: "Annulé", tr: "İptal edildi", tw: "已取消", uk: "Скасовано").to_string() }

/// Everything in `from` with its name in the archive `dest`, counted for the progress.
pub(super) fn gather(from: &[PathBuf], dest: &Path, p: &Progress) -> Result<Vec<Entry>, String> {
    let mut entries = vec![];
    let mut taken = std::collections::HashSet::new(); // lowercased: Windows unpacks names that differ in case onto one file
    for src in from {
        let name = src.file_name().ok_or_else(|| format!("{}: no name", src.display()))?.to_string_lossy();
        // search results and the desktop can hold same-named items from different folders: "x.txt", "x (2).txt"...
        let is_dir = fs::is_dir(src);
        let name = (1..).map(|n| crate::new_entry_name(&name, is_dir, n)).find(|n| taken.insert(n.to_lowercase())).unwrap();
        walk(src, PathBuf::from(name), &mut entries).map_err(|e| format!("{}: {e}", src.display()))?;
    }
    entries.retain(|e| e.0 != dest); // packing the folder the archive is written into
    p.total_files.store(entries.iter().filter(|e| e.2.is_some()).count() as u64, Relaxed);
    p.total_bytes.store(entries.iter().filter_map(|e| e.2).sum(), Relaxed);
    Ok(entries)
}

pub(super) fn pack(from: &[PathBuf], dest: &Path, secret: Option<&crate::zipx::Secret>, p: &Progress) -> Result<(), String> {
    use crate::zipx::{self, Prepared, Writer};
    let entries = gather(from, dest, p)?;
    let file = fs::File::create(dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let mut w = Writer::new(std::io::BufWriter::with_capacity(1 << 20, file));
    let err = |e: &dyn std::fmt::Display, path: &Path| format!("{}: {e}", path.display());
    for (src, rel, size) in &entries {
        if size.is_none() {
            w.add_dir(&zip_name(rel), zipx::dos_time(src)).map_err(|e| err(&e, src))?;
        }
    }
    let small: Vec<&Entry> = entries.iter().filter(|e| e.2.is_some_and(|s| s <= PAR_MAX)).collect();
    let hdd = from.iter().any(|p| seek_penalty(p)) || seek_penalty(dest);
    let threads = if hdd { 1 } else { std::thread::available_parallelism().map_or(4, |n| n.get()) };
    let next = AtomicU64::new(0);
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<Prepared, String>>(threads * 2); // bounded: memory stays small
    let written: Result<(), String> = std::thread::scope(|s| {
        for _ in 0..threads {
            let tx = tx.clone();
            let (small, next) = (&small, &next);
            s.spawn(move || {
                while let Some(e) = small.get(next.fetch_add(1, Relaxed) as usize) {
                    if !p.wait() { break; }
                    let r = match secret { Some(s) => zipx::prepare_sealed(zip_name(&e.1), &e.0, s), None => zipx::prepare(zip_name(&e.1), &e.0) };
                    let r = r.map_err(|x| format!("{}: {x}", e.0.display()));
                    if tx.send(r).is_err() {
                        break; // the writer gave up
                    }
                }
            });
        }
        drop(tx);
        for r in rx {
            if !p.wait() {
                return Err(cancelled_text());
            }
            let f = r?;
            let n = f.uncompressed_size();
            w.add_prepared(f).map_err(|e| e.to_string())?;
            p.bytes.fetch_add(n, Relaxed);
            p.files.fetch_add(1, Relaxed);
        }
        Ok(())
    });
    written?;
    for (src, rel, _) in entries.iter().filter(|e| e.2.is_some_and(|s| s > PAR_MAX)) {
        if !p.wait() { return Err(cancelled_text()); }
        p.set_current(rel);
        w.add_stream(zip_name(rel), src, secret, |n| { p.bytes.fetch_add(n, Relaxed); p.wait() }).map_err(|e| err(&e, src))?;
        p.files.fetch_add(1, Relaxed);
    }
    w.finish().map_err(|e| err(&e, dest))?;
    Ok(())
}

pub fn is_archive(p: &Path) -> bool { arc::kind(p).is_some() }

/// Unpacks each archive into a new folder named after it, in the folder given with it.
pub fn extract(h: isize, archives: Vec<(PathBuf, PathBuf)>) -> bool {
    let what = extract_label(&archives.iter().map(|(a, _)| a.file_name().unwrap_or_default().to_string_lossy()).collect::<Vec<_>>().join(", "));
    spawn(h, what, move |p| {
        p.total_files.store(archives.len() as u64, Relaxed);
        let mut left_out = 0;
        for (a, dir) in &archives {
            if !p.wait() { return Ok(JobProduct::None); }
            p.set_current(a);
            let out = free_name(dir, &arc::stem(a), true);
            let r = extract_with(a, &out, None, p);
            if called_off(&r, p) {
                let _ = fs::remove_dir_all(&out); // the folder is the one just made for this archive
                return Ok(JobProduct::None);
            }
            if r.is_err() { let _ = fs::remove_dir(&out); } // nothing came out of it: no empty folder stays
            left_out += r.map_err(|e| format!("{}: {e}", a.display()))?;
            p.files.fetch_add(1, Relaxed);
        }
        extracted(left_out)
    })
}

pub(super) fn extract_label(what: &str) -> String {
    tf!("Распаковка {}", "Extracting {}", ja: "{} を展開中", pt: "Extraindo {}", zh: "正在解压 {}", es: "Extrayendo {}", de: "{} wird entpackt", fr: "Extraction de {}", tr: "{} çıkarılıyor", tw: "正在解壓縮 {}", uk: "Розпакування {}", what)
}

/// Takes the chosen things of a browsed archive out into `out`, a folder that does not exist yet.
pub fn extract_names(h: isize, archive: PathBuf, names: Vec<String>, out: PathBuf) -> bool {
    let what = extract_label(&archive.file_name().unwrap_or_default().to_string_lossy());
    spawn(h, what, move |p| {
        p.set_current(&archive);
        let r = extract_with(&archive, &out, Some(&names), p);
        if called_off(&r, p) {
            let _ = fs::remove_dir_all(&out); // made just now, for this
            return Ok(JobProduct::None);
        }
        if r.is_err() { let _ = fs::remove_dir(&out); }
        extracted(r.map_err(|e| format!("{}: {e}", archive.display()))?)
    })
}

/// The job is done; what an archive had that Windows cannot store as a file is told.
fn extracted(left_out: usize) -> Result<JobProduct, super::walk::JobError> {
    if left_out == 0 { return Ok(JobProduct::Invalidate); }
    Err(super::walk::JobError { message: arc::left_out_text(left_out), invalidate_undo: true })
}

/// The user stopped it, or gave no password (an empty error).
fn called_off<T>(r: &Result<T, String>, p: &Progress) -> bool { r.as_ref().is_err_and(|e| e.is_empty() || p.cancelled()) }

/// Entry names that would land outside `out` are refused (zip-slip).
#[cfg(test)]
pub(super) fn extract_one(archive: &Path, out: &Path) -> Result<(), String> {
    extract_with(archive, out, None, &Progress::new(String::new())).map(drop)
}

fn extract_with(archive: &Path, out: &Path, names: Option<&[String]>, p: &Progress) -> Result<usize, String> {
    arc::extract(archive, out, names, |t| _ = p.total_bytes.fetch_add(t, Relaxed), |n| { p.bytes.fetch_add(n, Relaxed); p.wait() })
}
