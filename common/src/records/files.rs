//! Finding and deleting the files of a record. Only names the table gives, only in real folders: when a part of the path
//! below the base (or a file) is a junction or a symlink, somebody else's files are behind it and nothing is touched. The
//! bar runs elevated, and these folders are the user's to change.
use super::{
    lines::{self, Now},
    table::{Base, Dates, Names, Place, Record},
};
use std::{
    fs, io,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

const REPARSE: u32 = 0x400; // FILE_ATTRIBUTE_REPARSE_POINT
const OPEN_REPARSE: u32 = 0x0020_0000; // FILE_FLAG_OPEN_REPARSE_POINT: a link itself, not what it points at
const TEXT_MAX: u64 = 64 << 20; // no record of lines gets near this

/// The base folders. None: Windows does not say, so nothing is found there.
#[derive(Clone, Default)]
pub(super) struct Roots {
    pub roaming: Option<PathBuf>,
    pub local: Option<PathBuf>,
    pub temp: Option<PathBuf>,
    pub shared: Option<PathBuf>,
}

impl Roots {
    pub fn here() -> Self {
        let var = |n| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
        Roots { roaming: var("APPDATA"), local: var("LOCALAPPDATA"), temp: Some(std::env::temp_dir()), shared: crate::style::data_dir() }
    }

    fn dir(&self, p: &Place) -> Option<PathBuf> {
        let base = match p.base {
            Base::Roaming => &self.roaming,
            Base::Local => &self.local,
            Base::Temp => &self.temp,
            Base::Shared => &self.shared,
        };
        base.as_ref().map(|b| if p.dir.is_empty() { b.clone() } else { b.join(p.dir) })
    }

    /// The folder of `p` when every part of it below the base is a folder of its own.
    fn real_dir(&self, p: &Place) -> Option<PathBuf> {
        let dir = self.dir(p)?;
        let depth = p.dir.split('\\').filter(|s| !s.is_empty()).count();
        dir.ancestors().take(depth).all(|d| fs::symlink_metadata(d).is_ok_and(|m| m.is_dir() && !link(&m))).then_some(dir)
    }
}

fn link(m: &fs::Metadata) -> bool {
    m.file_attributes() & REPARSE != 0
}

/// A file (for things unpacked from archives: a folder) of a record.
#[derive(Clone, Debug)]
pub struct Found {
    pub path: PathBuf,
    pub bytes: u64,
    pub modified: Option<SystemTime>,
    place: Place,
}

impl Found {
    /// It has no dates to go by.
    pub(super) fn whole(&self) -> bool {
        self.place.dates == Dates::Whole
    }
}

fn look(place: Place, path: PathBuf) -> Option<Found> {
    let m = fs::symlink_metadata(&path).ok()?;
    let folder = matches!(place.names, Names::Unpacked | Names::Stamped);
    if link(&m) || m.is_dir() != folder || !place.names.takes(&path.file_name()?.to_string_lossy()) {
        return None;
    }
    if m.len() == 0 && matches!(place.names, Names::One(_)) {
        return None; // emptied (see `empty`): there is nothing in it
    }
    let bytes = if folder { crate::files::dir_bytes(&path, Duration::ZERO) } else { m.len() };
    Some(Found { path, bytes, modified: m.modified().ok(), place })
}

pub(super) fn find(roots: &Roots, r: &Record) -> Vec<Found> {
    let mut out = vec![];
    for p in r.places {
        let Some(dir) = roots.real_dir(p) else { continue };
        if let Names::One(name) = p.names {
            out.extend(look(*p, dir.join(name)));
        } else {
            out.extend(fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| look(*p, e.path())));
        }
    }
    out
}

/// Where the files of a record are, for people: `folder\*.reg`, or the folder when several kinds of files are in it.
pub(super) fn shown(roots: &Roots, r: &Record) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    for p in r.places {
        let Some(dir) = roots.dir(p) else { continue };
        let alone = r.places.iter().filter(|o| (o.base, o.dir) == (p.base, p.dir)).count() == 1;
        let path = match p.names {
            Names::One(n) if alone => dir.join(n),
            Names::Digits(a, b) | Names::Like(a, b) if alone => dir.join(format!("{a}*{b}")),
            _ => dir,
        };
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// Some file under `dir` was changed after `since`, or cannot be looked at.
fn changed_after(dir: &Path, since: SystemTime) -> bool {
    let Ok(rd) = fs::read_dir(dir) else { return true };
    rd.flatten().any(|e| match e.metadata() {
        Ok(m) if link(&m) => false,
        Ok(m) if m.is_dir() => changed_after(&e.path(), since),
        Ok(m) => m.modified().is_ok_and(|t| t > since),
        Err(_) => true,
    })
}

/// Deletes `f`. Ok(false): kept, because it holds changes that exist nowhere else.
pub(super) fn remove(roots: &Roots, f: &Found) -> io::Result<bool> {
    // again: time has passed since `find`
    let parent = f.path.parent().map(Path::to_path_buf);
    if roots.real_dir(&f.place).is_none() || roots.real_dir(&f.place) != parent {
        return Err(io::ErrorKind::NotFound.into());
    }
    if f.place.names == Names::Unpacked {
        let marker = f.path.with_extension("done");
        // the marker is written after the last file: without one the archive is being unpacked right now, or that failed
        let since = fs::symlink_metadata(&marker).and_then(|m| m.modified()).ok().or_else(|| {
            let made = fs::symlink_metadata(&f.path).and_then(|m| m.created()).ok()?;
            old(Some(made), Duration::from_secs(86_400)).then_some(made + Duration::from_secs(60))
        });
        if since.is_none_or(|t| changed_after(&f.path, t)) {
            return Ok(false);
        }
        fs::remove_dir_all(&f.path)?; // std's one follows no link, also not one put there meanwhile
        let _ = fs::remove_file(marker);
        return Ok(true);
    }
    if f.place.names == Names::Stamped {
        return fs::remove_dir_all(&f.path).map(|()| true); // follows no link either
    }
    match fs::remove_file(&f.path) {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && !crate::proc::elevated() => empty(&f.path).map_err(|_| e)?,
        r => r?,
    }
    Ok(true)
}

/// A file one may write but not delete (dock-seen.txt belongs to the elevated bar) loses its contents instead.
fn empty(path: &Path) -> io::Result<()> {
    let f = fs::OpenOptions::new().write(true).custom_flags(OPEN_REPARSE).open(path)?;
    if link(&f.metadata()?) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    f.set_len(0)
}

fn old(t: Option<SystemTime>, age: Duration) -> bool {
    t.and_then(|t| t.elapsed().ok()).is_some_and(|a| a >= age)
}

pub(super) enum Trimmed {
    Nothing,
    Kept,
    Done,
}

fn now() -> Now {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    Now { utc: super::unix_now() as i64, local: lines::wall([t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond]) }
}

/// Takes what is older than `days` out of `f`.
pub(super) fn trim(roots: &Roots, f: &Found, days: u32) -> io::Result<Trimmed> {
    let gone = |f| remove(roots, f).map(|ok| if ok { Trimmed::Done } else { Trimmed::Kept });
    // not changed for longer than that: every line in it is older too
    let all_old = old(f.modified, Duration::from_secs(u64::from(days) * 86_400));
    match f.place.dates {
        _ if all_old => return gone(f),
        Dates::Whole => return gone(f),
        Dates::File => return Ok(Trimmed::Nothing),
        _ => {}
    }
    if f.bytes > TEXT_MAX {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    let text = fs::read_to_string(&f.path)?;
    match lines::trim(&text, f.place.dates, days, now()) {
        None => Ok(Trimmed::Nothing),
        Some(t) if t.is_empty() => gone(f),
        Some(t) => crate::style::write_atomic_bytes(&f.path, t.as_bytes()).map(|_| Trimmed::Done),
    }
}
