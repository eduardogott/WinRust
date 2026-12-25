//! records.txt, the user's choices (written by Settings only), and records-since.txt: when a file without dates was last
//! cleared (written by whichever program clears it). Two files, so that no program can undo a choice made meanwhile.
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

type Map = BTreeMap<String, String>;

fn file(name: &str) -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("WinRust").join(name))
}

pub(super) fn parse(text: &str) -> Map {
    text.trim_start_matches('\u{feff}').lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase())).collect()
}

pub(super) fn format(m: &Map) -> String {
    m.iter().map(|(k, v)| format!("{k} = {v}\n")).collect()
}

/// The time and size of the file and what was in it: a look at the file's time is all most questions cost.
type Seen = Option<(Option<(SystemTime, u64)>, Map)>;
static CACHE: Mutex<Seen> = Mutex::new(None);

fn stamp(f: &Path) -> Option<(SystemTime, u64)> {
    std::fs::metadata(f).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
}

pub(super) fn get(key: &str) -> Option<String> {
    let f = file("records.txt")?;
    // busy: this thread may be a crash handler of the one that holds it
    let Ok(mut seen) = CACHE.try_lock() else { return parse(&crate::style::read_or_missing(&f).ok()?).remove(key) };
    let now = stamp(&f);
    if seen.as_ref().is_none_or(|(at, _)| *at != now) {
        match crate::style::read_or_missing(&f) {
            Ok(t) => *seen = Some((now, parse(&t))),
            Err(_) if seen.is_some() => {} // locked for a moment: the choices read before stay
            Err(_) => return None,
        }
    }
    seen.as_ref()?.1.get(key).cloned()
}

fn change(f: Option<PathBuf>, key: &str, value: Option<&str>) -> io::Result<()> {
    let f = f.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA"))?;
    let mut m = parse(&crate::style::read_or_missing(&f)?);
    let old = match value {
        Some(v) => m.insert(key.into(), v.into()),
        None => m.remove(key),
    };
    if old.as_deref() == value { Ok(()) } else { crate::style::write_atomic_bytes(&f, format(&m).as_bytes()) }
}

pub(super) fn set(key: &str, value: Option<&str>) -> io::Result<()> {
    change(file("records.txt"), key, value)
}

/// From when on (unix seconds) the contents of a file without dates are, as far as we know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Since {
    /// It was cleared then: everything in it is newer.
    Cleared(u64),
    /// The user asked for a limit then; what was there already may be older.
    Counted(u64),
}

pub(super) fn parse_since(s: &str) -> Option<Since> {
    match s.strip_prefix("cleared ") {
        Some(t) => t.parse().ok().map(Since::Cleared),
        None => s.parse().ok().map(Since::Counted),
    }
}

pub(super) fn since(id: &str) -> Option<Since> {
    parse_since(parse(&crate::style::read_or_missing(&file("records-since.txt")?).ok()?).get(id)?)
}

pub(super) fn set_since(id: &str, at: Option<Since>) {
    let text = at.map(|s| match s {
        Since::Cleared(t) => format!("cleared {t}"),
        Since::Counted(t) => t.to_string(),
    });
    let _ = change(file("records-since.txt"), id, text.as_deref());
}
