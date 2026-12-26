//! The places of the table: reading what is there now, and writing a restore as a whole or not at all.
use super::{Row, table::{At, Base}, kinds::VALUE_MAX};
use crate::reg;
use std::{
    fs,
    io::{self, Read},
    path::PathBuf,
};

/// Where the bases are. Tests have their own.
#[derive(Clone, Debug)]
pub struct Roots {
    pub(super) roaming: PathBuf,
    pub(super) local: PathBuf,
    pub(super) shared: PathBuf,
    /// The user's profile folder.
    pub(super) profile: String,
    /// In front of the keys of `Base::User`: `HKCU` for real.
    pub(super) user: String,
}

/// What is in a place.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Raw {
    Missing,
    Bytes(Vec<u8>),
    Dword(u32),
}

impl Roots {
    /// The signed-in user's. None when Windows does not say where the folders are.
    pub fn here() -> Option<Roots> {
        let var = |n| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
        Some(Roots {
            roaming: var("APPDATA")?,
            local: var("LOCALAPPDATA")?,
            shared: crate::style::data_dir()?,
            profile: var("USERPROFILE").map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            user: "HKCU".into(),
        })
    }

    fn file(&self, at: At) -> io::Result<PathBuf> {
        match at.base {
            Base::Roaming => Ok(self.roaming.join(at.path)),
            Base::Local => Ok(self.local.join(at.path)),
            Base::Shared => Ok(self.shared.join(at.path)),
            Base::User | Base::Machine => Err(io::Error::new(io::ErrorKind::InvalidInput, "a registry value")),
        }
    }

    /// The key and the name of a registry value.
    fn value(&self, at: At) -> Option<(String, &'static str)> {
        (at.base == Base::User).then(|| at.path.rsplit_once('\\')).flatten().map(|(key, name)| (format!(r"{}\{key}", self.user), name))
    }

    pub(super) fn raw(&self, at: At) -> io::Result<Raw> {
        if let Some((key, name)) = self.value(at) {
            return Ok(reg::get_dword(&key, name).map_or(Raw::Missing, Raw::Dword));
        }
        let f = match fs::File::open(self.file(at)?) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Raw::Missing),
            r => r?,
        };
        let mut bytes = vec![];
        f.take(VALUE_MAX as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > VALUE_MAX { Err(io::Error::new(io::ErrorKind::InvalidData, "too big")) } else { Ok(Raw::Bytes(bytes)) }
    }

    fn put(&self, at: At, raw: &Raw) -> io::Result<()> {
        if let Some((key, name)) = self.value(at) {
            let ok = match raw {
                Raw::Dword(v) => reg::set_dword(&key, name, *v),
                _ => reg::delete_value(&key, name),
            };
            return if ok { Ok(()) } else { Err(io::Error::other(format!(r"{key}\{name}"))) };
        }
        let file = self.file(at)?;
        match raw {
            Raw::Bytes(b) if at.base == Base::Shared => crate::style::write_shared(&self.shared, at.path, b),
            Raw::Bytes(b) => crate::style::write_atomic_bytes(&file, b),
            _ => match fs::remove_file(&file) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                // users may write the shared files the bar made, not delete them; an empty one is the default to every reader but one
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied && at.base == Base::Shared => {
                    let left = if at.path == "align-left.txt" && !crate::win11() { b"1".as_slice() } else { b"" };
                    crate::style::write_shared(&self.shared, at.path, left)
                }
                r => r,
            },
        }
    }

    /// Whether a restore could write there: asked before the first change.
    fn open_to_us(&self, at: At) -> io::Result<()> {
        let Ok(file) = self.file(at) else { return Ok(()) };
        match fs::OpenOptions::new().append(true).open(&file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r.map(drop),
        }
    }
}

fn why(at: At, e: &io::Error) -> String {
    format!("{}: {e}", at.path)
}

/// What a place holds once `value` is in it.
fn next(roots: &Roots, row: &Row, value: Option<&str>, old: &Raw) -> Raw {
    if let super::Kind::Dword(..) = row.kind {
        return value.and_then(|v| v.parse().ok()).map_or(Raw::Missing, Raw::Dword);
    }
    let before = match old {
        Raw::Bytes(b) => String::from_utf8_lossy(b),
        _ => "".into(),
    };
    match (value, row.kind.keys()) {
        (None, None) => Raw::Missing,
        (None, Some(_)) if *old == Raw::Missing => Raw::Missing,
        (v, _) => Raw::Bytes(row.kind.write(v, &before, &roots.profile)),
    }
}

/// A restore or undo that did not go through.
#[derive(Debug)]
pub struct Failed {
    pub what: String,
    /// Some settings are changed and could not be put back.
    pub partly: bool,
}

impl From<String> for Failed {
    fn from(what: String) -> Failed {
        Failed { what, partly: false }
    }
}

/// Writes every change, or none: a failure puts back what was already written.
pub(super) fn write_all(roots: &Roots, changes: &[(&'static Row, Option<String>)]) -> Result<(), Failed> {
    for (r, _) in changes {
        roots.open_to_us(r.at).map_err(|e| why(r.at, &e))?;
    }
    let mut done: Vec<(At, Raw)> = vec![];
    for (r, value) in changes {
        let wrote = roots.raw(r.at).and_then(|old| {
            // of a file that also holds other things every part has to be readable, or it would be lost
            if let (Raw::Bytes(b), Some(_)) = (&old, r.kind.keys()) {
                std::str::from_utf8(b).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "UTF-8?"))?;
            }
            let new = next(roots, r, value.as_deref(), &old);
            done.push((r.at, old));
            roots.put(r.at, &new)
        });
        if let Err(e) = wrote {
            let mut failed = Failed { what: why(r.at, &e), partly: false };
            for (at, old) in done.iter().rev() {
                // the one that failed may refuse again; it only counts if it is not as it was
                if let Err(e) = roots.put(*at, old) {
                    if roots.raw(*at).ok().as_ref() != Some(old) {
                        failed.what += &format!("; {}", why(*at, &e));
                        failed.partly = true;
                    }
                }
            }
            return Err(failed);
        }
    }
    Ok(())
}

/// Tells running programs. What each of them only reads at its start is said on the page.
pub(super) fn tell(roots: &Roots, changes: &[(&'static Row, Option<String>)]) {
    let has = |topic: &str| changes.iter().any(|(r, _)| r.topic == topic);
    if changes.iter().any(|(r, _)| r.at.base == Base::Shared) || has("explorer") || has("desktop") {
        crate::style::reload();
        crate::style::broadcast(); // announces the language too
    }
    if has("shortcuts") {
        crate::shortcuts::reload();
        crate::shortcuts::broadcast();
    }
    if has("night") {
        // the overlay acts when the schedule's state changes: without this mark it looks at it anew
        reg::delete_value(&format!(r"{}\Software\WinRust\NightLight", roots.user), "SchedApplied");
    }
}
