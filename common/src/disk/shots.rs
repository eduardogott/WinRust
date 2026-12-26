//! The folder sizes of earlier scans: `%LOCALAPPDATA%\WinRust\disk\sizes-<volume>-<unix time>.tsv`, at most one a day and
//! 35 a volume. In the user's own profile, since the names of folders are private and "Stored on this PC" in the settings
//! (not elevated) must be able to clear them. The scan runs elevated and the user can change this folder: it is held while
//! something is written or deleted there, links in it are not followed, and what is read is checked line by line.
use super::folders::{Folders, MAX_BYTES};
use crate::{folders::known, held::Held, records, style::write_atomic_bytes};
use std::{fs, io::{self, Read}, os::windows::fs::{MetadataExt, OpenOptionsExt}, path::{Path, PathBuf}};
use windows_sys::Win32::{Storage::FileSystem::*, UI::Shell::FOLDERID_LocalAppData};

/// Its id in `records`.
pub const RECORD: &str = "disk-sizes";
const DAY: u64 = 86_400;
const KEEP_DAYS: u64 = 35;
const KEEP: usize = 35;
/// Of all volumes together.
const KEEP_BYTES: u64 = 24 << 20;
/// Another scan this soon is not kept: the first of the day is the one to compare with.
const APART: u64 = 20 * 3600;

/// What became of the sizes of a scan.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Saved { #[default] Yes, /** There is one of today. */ Already, /** The user does not want them kept. */ Off, Failed }

fn dir() -> Option<PathBuf> { Some(known(&FOLDERID_LocalAppData)?.join(r"WinRust\disk")) }

fn name(volume: u32, time: u64) -> String { format!("sizes-{volume:08X}-{time}.tsv") }

/// (volume, time) of a file name, only when it is exactly the name `name` gives.
fn parts(file: &str) -> Option<(u32, u64)> {
    let (v, t) = file.strip_prefix("sizes-")?.strip_suffix(".tsv")?.split_once('-')?;
    let p = (u32::from_str_radix(v, 16).ok()?, t.parse().ok()?);
    (name(p.0, p.1) == file).then_some(p)
}

/// The serial number of the volume `drive` is now.
pub fn volume(drive: char) -> Option<u32> {
    let root: Vec<u16> = format!("{drive}:\\").encode_utf16().chain([0]).collect();
    let (mut n, no) = (0, std::ptr::null_mut());
    (unsafe { GetVolumeInformationW(root.as_ptr(), no, 0, &mut n, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 0) } != 0).then_some(n)
}

/// (volume, time, bytes) of every file, the newest first.
fn all(dir: &Path) -> Vec<(u32, u64, u64)> {
    let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let (m, (vol, time)) = (e.metadata().ok()?, parts(e.file_name().to_str()?)?);
        (m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0).then_some((vol, time, m.len()))
    }).collect();
    v.sort_unstable_by_key(|f| std::cmp::Reverse(f.1));
    v
}

/// Which of `files` (the newest first) go.
fn surplus(files: &[(u32, u64, u64)], now: u64) -> Vec<(u32, u64)> {
    let mut count = std::collections::HashMap::new();
    let mut bytes = 0u64;
    files.iter().filter(|&&(vol, time, size)| {
        let n = count.entry(vol).or_insert(0usize);
        *n += 1;
        bytes = bytes.saturating_add(size);
        *n > KEEP || bytes > KEEP_BYTES || now.saturating_sub(time) > KEEP_DAYS * DAY
    }).map(|f| (f.0, f.1)).collect()
}

/// The times of `volume` there is something to compare with, the newest first. One from the future (the clock was wrong then,
/// or is now) is no earlier scan.
fn earlier(files: &[(u32, u64, u64)], volume: u32, now: u64) -> Vec<u64> { files.iter().filter(|f| f.0 == volume && f.1 <= now).map(|f| f.1).collect() }

/// The time nearest to a week before `now`; of two as near the older one.
pub fn week_ago(times: &[u64], now: u64) -> Option<u64> { times.iter().copied().min_by_key(|t| (now.saturating_sub(*t).abs_diff(7 * DAY), *t)) }

/// The times that `volume` can be compared with. None: the user does not want sizes kept.
pub fn times(volume: u32, now: u64) -> Option<Vec<u64>> {
    if !records::remember(RECORD) { return None; }
    Some(dir().map_or_else(Vec::new, |d| earlier(&all(&d), volume, now)))
}

pub fn load(volume: u32, time: u64) -> Option<Folders> { read(&dir()?.join(name(volume, time))).filter(|f| f.time == time) }

fn read(path: &Path) -> Option<Folders> {
    let f = fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path).ok()?;
    let m = f.metadata().ok()?;
    if !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 { return None; }
    let mut text = String::new();
    f.take(MAX_BYTES as u64 + 1).read_to_string(&mut text).ok()?;
    Folders::parse(&text)
}

/// Takes the one nearest to a week ago from `times`. What cannot be read leaves the list.
pub fn best(volume: u32, times: &mut Vec<u64>, now: u64) -> Option<Folders> {
    while let Some(t) = week_ago(times, now) {
        if let Some(f) = load(volume, t) { return Some(f); }
        times.retain(|x| *x != t);
    }
    None
}

/// Keeps the sizes of a scan that was just made, and drops the files whose time is over.
pub fn save(volume: u32, sizes: &Folders) -> Saved {
    if !records::remember(RECORD) { return Saved::Off; }
    dir().map_or(Saved::Failed, |d| save_in(&d, volume, sizes).unwrap_or(Saved::Failed))
}

fn save_in(dir: &Path, volume: u32, sizes: &Folders) -> io::Result<Saved> {
    let _held = Held::make(dir).ok_or(io::ErrorKind::PermissionDenied)?;
    let files = all(dir);
    let done = if earlier(&files, volume, sizes.time).first().is_some_and(|t| sizes.time - t < APART) { Saved::Already } else {
        write_atomic_bytes(&dir.join(name(volume, sizes.time)), sizes.text().as_bytes())?;
        Saved::Yes
    };
    for (vol, time) in surplus(&all(dir), sizes.time) { let _ = fs::remove_file(dir.join(name(vol, time))); }
    Ok(done)
}

/// Deletes all of them, of every drive. The error names what could not be deleted.
pub fn clear() -> Result<(), String> {
    let Some(d) = dir().filter(|d| d.symlink_metadata().is_ok()) else { return Ok(()) };
    let Some(_held) = Held::new(&d) else { return Err(d.display().to_string()) };
    let out = records::clear(RECORD);
    if out.failed.is_empty() { Ok(()) } else { Err(out.failed.join("\n")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_own_names_are_files_of_ours() {
        assert_eq!(parts(&name(0x1A2B, 1766620800)), Some((0x1A2B, 1766620800)));
        for no in ["sizes-1A2B-5.tsv", "sizes-00001a2b-5.tsv", "sizes-00001A2B-05.tsv", "sizes-00001A2B-+5.tsv", "sizes-00001A2B-5.tsv.exe", r"sizes-00001A2B-..\5.tsv", "sizes-.tsv", ""] { assert_eq!(parts(no), None, "{no}"); }
    }

    #[test]
    fn the_scan_of_a_week_ago_is_the_one_to_compare_with() {
        let now = 100 * DAY;
        let ago = |v: &[u64]| v.iter().map(|d| now - d * DAY).collect::<Vec<_>>();
        for (days, best) in [(&[0, 1, 6, 8, 30][..], 8), (&[0, 6, 30], 6), (&[1, 3], 3), (&[0], 0), (&[30, 20], 20)] { assert_eq!(week_ago(&ago(days), now), Some(now - best * DAY), "{days:?}"); }
        assert_eq!(week_ago(&[], now), None);
        assert_eq!(earlier(&[(1, now + 5, 9), (1, now, 9), (2, 7, 9), (1, 3, 9)], 1, now), [now, 3]);
    }

    #[test]
    fn a_bounded_number_is_kept() {
        let now = 1000 * DAY;
        let daily: Vec<_> = (0..50).map(|d| (1, now - d * DAY, 1000)).collect();
        let gone = surplus(&daily, now);
        assert_eq!((gone.len(), gone[0]), (15, (1, now - 35 * DAY)));
        assert_eq!(surplus(&[(1, now, 10), (2, now - 36 * DAY, 10), (1, now - 35 * DAY, 10)], now), [(2, now - 36 * DAY)]);
        let big: Vec<_> = (0..30).map(|d| (d as u32, now - d * DAY, 2 << 20)).collect();
        assert_eq!(surplus(&big, now).len(), 18, "24 MB of all drives");
        assert_eq!(surplus(&[(1, u64::MAX, u64::MAX), (1, 0, u64::MAX)], 5).len(), 2);
    }

    #[test]
    fn one_scan_a_day_is_written_and_read_back() {
        let t = std::env::temp_dir().canonicalize().unwrap();
        let d = PathBuf::from(t.to_string_lossy().trim_start_matches(r"\\?\")).join(format!("winrust-shots-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let at = |time| Folders { time, ..Folders::of(&Default::default(), &Default::default(), 0) };
        let now = 1000 * DAY;
        let save = |time| save_in(&d, 7, &at(time)).unwrap();
        assert_eq!((save(now - 40 * DAY), save(now), save(now + 60), save(now + APART)), (Saved::Yes, Saved::Yes, Saved::Already, Saved::Yes));
        fs::write(d.join("notes.txt"), "mine").unwrap();
        assert_eq!(all(&d).iter().map(|f| (f.0, f.1)).collect::<Vec<_>>(), [(7, now + APART), (7, now)], "the old one is gone");
        assert_eq!(read(&d.join(name(7, now))), Some(at(now)));
        fs::write(d.join(name(7, now)), [0xFF; 9]).unwrap();
        assert!(read(&d.join(name(7, now))).is_none() && read(&d.join("none")).is_none() && read(&d).is_none());
        assert_eq!(fs::read_dir(&d).unwrap().count(), 3, "no half-written or helper files stay");
        fs::remove_dir_all(&d).unwrap();
    }
}
