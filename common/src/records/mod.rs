//! What WinRust programs write down about their user (launch counts, searches, visited folders, logs...): one table of it,
//! and the user's choices for it. Settings > "Stored on this PC" shows the table; every program that writes one of these
//! files asks `remember(id)` first. Settings, pins and reminders are not here: they are the user's own, not traces.
//!
//! The choices are in %APPDATA%\WinRust\records.txt (`usage.remember = off`, `usage.days = 30`), written by Settings only.
mod files;
mod lines;
pub mod notepad;
mod store;
mod table;
mod texts;

pub use files::Found;
pub use table::{Group, RECORDS, Record};

use files::Roots;
use store::Since;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

/// The choices for "forget after", in days. 0: never.
pub const DAYS: [u32; 5] = [0, 1, 7, 30, 90];

const TIDY_EVERY: Duration = Duration::from_secs(3600);

/// What clearing did.
#[derive(Default, Debug)]
pub struct Outcome {
    pub removed: usize,
    /// Left alone: folders with changes that exist nowhere else.
    pub kept: usize,
    /// "why (file)", for what could not be cleared.
    pub failed: Vec<String>,
}

impl Outcome {
    fn add(&mut self, path: &Path, r: std::io::Result<()>) {
        match r {
            Ok(()) => self.removed += 1,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {} // gone meanwhile
            Err(e) => self.failed.push(format!("{e} ({})", path.file_name().unwrap_or_default().to_string_lossy())),
        }
    }

    pub fn join(&mut self, o: Outcome) {
        self.removed += o.removed;
        self.kept += o.kept;
        self.failed.extend(o.failed);
    }
}

pub fn record(id: &str) -> Option<&'static Record> {
    let r = RECORDS.iter().find(|r| r.id == id);
    debug_assert!(r.is_some(), "no record {id}");
    r
}

/// Whether `id` may be written now. A program calls this before it reads and writes the file: it also drops what is older
/// than the user wants (at most once an hour), and a program that holds the file in memory must read it after that.
pub fn remember(id: &'static str) -> bool {
    static TIDIED: Mutex<Vec<(&str, Instant)>> = Mutex::new(Vec::new());
    if !on(id) {
        return false;
    }
    if keep_days(id) > 0 {
        let mut done = TIDIED.lock().unwrap_or_else(|e| e.into_inner());
        if done.iter().all(|(i, at)| *i != id || at.elapsed() >= TIDY_EVERY) {
            done.retain(|(i, _)| *i != id);
            done.push((id, Instant::now()));
            drop(done);
            tidy(id);
        }
    }
    true
}

/// The switch "Remember" of `id`. Changes nothing, so a crash handler may ask.
pub fn on(id: &str) -> bool {
    if id == notepad::ID { notepad::on() } else { store::get(&format!("{id}.remember")).as_deref() != Some("off") }
}

/// Turns the switch. Off also clears what is there.
pub fn set_on(id: &str, on: bool) -> Result<Outcome, String> {
    if id == notepad::ID {
        return notepad::set_on(on);
    }
    store::set(&format!("{id}.remember"), (!on).then_some("off")).map_err(|e| e.to_string())?;
    Ok(if on { Outcome::default() } else { clear(id) })
}

/// Days after which `id` is forgotten; 0: never.
pub fn keep_days(id: &str) -> u32 {
    store::get(&format!("{id}.days")).and_then(|v| v.parse().ok()).unwrap_or(0)
}

pub fn set_keep_days(id: &str, days: u32) -> Result<Outcome, String> {
    store::set(&format!("{id}.days"), (days > 0).then(|| days.to_string()).as_deref()).map_err(|e| e.to_string())?;
    store::set_since(id, None); // what has no dates counts from now
    Ok(tidy(id))
}

/// The files of `id` that are there now. Reads the disk.
pub fn found(id: &str) -> Vec<Found> {
    record(id).map_or_else(Vec::new, |r| files::find(&Roots::here(), r))
}

/// Where `id` is kept, for people.
pub fn shown(id: &str) -> Vec<PathBuf> {
    record(id).map_or_else(Vec::new, |r| files::shown(&Roots::here(), r))
}

/// Deletes the files of `id`, and only these.
pub fn clear(id: &str) -> Outcome {
    if id == notepad::ID && notepad::open() {
        let mut out = Outcome::default();
        out.failed.push(crate::t!("сначала закройте Блокнот WinRust: пока он открыт, он сохраняет вкладки снова", "close WinRust Notepad first: while it is open it saves its tabs again", pt: "feche primeiro o Bloco de Notas da WinRust: enquanto estiver aberto, ele salva as abas de novo", es: "cierra antes el Bloc de notas de WinRust: mientras esté abierto vuelve a guardar sus pestañas", de: "schließen Sie zuerst den WinRust Editor: solange er offen ist, speichert er seine Tabs erneut", fr: "fermez d’abord le Bloc-notes WinRust : tant qu’il est ouvert, il enregistre à nouveau ses onglets", tw: "請先關閉 WinRust 記事本：開啟期間會再次儲存分頁", uk: "спершу закрийте Блокнот WinRust: поки він відкритий, він знову зберігає вкладки").into());
        return out;
    }
    wipe(id)
}

fn wipe(id: &str) -> Outcome {
    let (roots, mut out) = (Roots::here(), Outcome::default());
    for f in record(id).map_or_else(Vec::new, |r| files::find(&roots, r)) {
        match files::remove(&roots, &f) {
            Ok(false) => out.kept += 1,
            r => out.add(&f.path, r.map(|_| ())),
        }
    }
    if keep_days(id) > 0 {
        store::set_since(id, Some(Since::Cleared(unix_now())));
    }
    out
}

/// Drops what is older than `days` from `id`: old lines where the lines have a date, else old files. A file that has
/// neither (counts, plain lists) goes as a whole unless it was cleared since: it may hold older things.
pub fn forget_older(id: &str, days: u32) -> Outcome {
    let after = match store::since(id) {
        Some(Since::Cleared(t)) => t,
        _ => 0,
    };
    drop_older(id, days, after)
}

/// `after`: from when (unix seconds) a file without dates counts as filled.
fn drop_older(id: &str, days: u32, after: u64) -> Outcome {
    let mut out = Outcome::default();
    let Some(r) = record(id).filter(|r| !r.care) else { return out }; // a date never decides about the only copy of something
    let roots = Roots::here();
    let young = unix_now().saturating_sub(after) < u64::from(days) * 86_400;
    for f in files::find(&roots, r).iter().filter(|f| !(f.whole() && young)) {
        match files::trim(&roots, f, days) {
            Ok(files::Trimmed::Nothing) => {}
            Ok(files::Trimmed::Kept) => out.kept += 1,
            Ok(files::Trimmed::Done) => {
                out.removed += 1;
                if f.whole() && keep_days(id) > 0 {
                    store::set_since(id, Some(Since::Cleared(unix_now())));
                }
            }
            Err(e) => out.add(&f.path, Err(e)),
        }
    }
    out
}

/// Applies the choices for `id` to what is on disk.
pub fn tidy(id: &str) -> Outcome {
    if record(id).is_none_or(|r| r.care) {
        return Outcome::default(); // never without a person asking, whatever records.txt says
    }
    if !on(id) {
        return clear(id);
    }
    match keep_days(id) {
        0 => Outcome::default(),
        days => {
            let after = match store::since(id) {
                Some(Since::Cleared(t) | Since::Counted(t)) => t.min(unix_now()), // the clock was set back
                None => {
                    let now = unix_now();
                    store::set_since(id, Some(Since::Counted(now)));
                    now
                }
            };
            drop_older(id, days, after)
        }
    }
}

/// `tidy` for everything: when a program that runs all day starts, and when the page opens.
pub fn tidy_all() {
    for r in RECORDS {
        tidy(r.id);
    }
}

/// Keeps `tidy_all` going in the background of a program that runs for days.
pub fn keep_tidy() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(60)); // not while the user signs in
        loop {
            tidy_all();
            std::thread::sleep(TIDY_EVERY * 6);
        }
    });
}

pub(crate) fn unix_now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Tells a program that holds a file in memory that somebody else changed or cleared it: it must read it again, or its next
/// write brings the cleared data back.
pub struct Watch(Mutex<Option<(Option<SystemTime>, Instant)>>);

impl Default for Watch {
    fn default() -> Self {
        Self::new()
    }
}

impl Watch {
    pub const fn new() -> Self {
        Watch(Mutex::new(None))
    }

    fn time(path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path).and_then(|m| m.modified()).ok()
    }

    /// The file is not the one seen last (also the first time). Looks at the disk at most once a second, or always for `now`.
    pub fn changed(&self, path: &Path, now: bool) -> bool {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !now && g.is_some_and(|(_, at)| at.elapsed() < Duration::from_secs(1)) {
            return false;
        }
        let time = Self::time(path);
        g.replace((time, Instant::now())).is_none_or(|(old, _)| old != time)
    }

    /// The program itself wrote the file.
    pub fn wrote(&self, path: &Path) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some((Self::time(path), Instant::now()));
    }
}

#[cfg(test)]
mod tests;
