//! Calendar files (.ics) the user added, shown in the calendar flyout beside the reminders. Local files only: nothing is
//! downloaded. Their paths are kept in `%APPDATA%\topbar-ics.txt`, one per line; the files themselves are only read.
//! Reading and working out a month happen on a worker, the flyout paints the last answer.

use std::{path::PathBuf, sync::{Arc, Mutex, atomic::AtomicBool}, time::SystemTime};

mod clock;
mod expand;
mod lex;
mod rule;
mod time;
mod zones;
#[cfg(test)]
mod tests;

pub(crate) use expand::Item;
pub(crate) use lex::MAX_EVENTS;

pub(crate) const MAX_FILES: usize = 20;
const MAX_BYTES: u64 = 16 << 20;
const MAX_MONTHS: usize = 24; // kept worked out

type Month = (i32, i32);

/// How the last reading of a file went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum State {
    Events(usize),
    Cut, // it has more events than are kept
    TooBig,
    Unreadable,
}

struct Shown {
    months: Vec<(Month, u32, Arc<Vec<Item>>)>, // with the turn they were worked out in
    wanted: Vec<Month>,
    turn: u32, // goes up when the files may have changed
    states: Vec<(String, State)>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown { months: vec![], wanted: vec![], turn: 0, states: vec![] });

/// A file as it was read last; `stamp`: its length and time, read again only when they changed.
struct Source {
    path: String,
    stamp: Option<(u64, SystemTime)>,
    file: lex::File,
    state: State,
}

fn list_file() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("topbar-ics.txt")
}

fn paths() -> Vec<String> {
    let mut v = list(&std::fs::read_to_string(list_file()).unwrap_or_default());
    v.truncate(MAX_FILES);
    v
}

fn list(text: &str) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for l in text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty()) {
        if !v.iter().any(|x| x.eq_ignore_ascii_case(l)) {
            v.push(l.to_string());
        }
    }
    v
}

/// The calendar opens, or the list changed: the months are worked out anew when they are asked for next.
pub(crate) fn refresh() {
    SHOWN.lock().unwrap().turn += 1;
}

/// The events of a month as far as they are known now; the flyout is told when there is more.
pub(crate) fn of_month(month: Month) -> Arc<Vec<Item>> {
    let mut s = SHOWN.lock().unwrap();
    let have = s.months.iter().find(|m| m.0 == month).map(|m| (m.1 == s.turn, m.2.clone()));
    if !have.as_ref().is_some_and(|h| h.0) {
        if !s.wanted.contains(&month) {
            s.wanted.push(month);
        }
        drop(s);
        static BUSY: AtomicBool = AtomicBool::new(false);
        crate::shared::spawn_one(&BUSY, work); // busy: asked again within a second, with the flyout's timer
    }
    have.map(|h| h.1).unwrap_or_default()
}

/// Bit 1 to 31: the days of a month with an event.
pub(crate) fn marks(month: Month) -> u32 {
    of_month(month).iter().fold(0, |bits, i| bits | 1 << i.day.2)
}

pub(crate) fn on_day(day: (i32, i32, i32)) -> Vec<Item> {
    of_month((day.0, day.1)).iter().filter(|i| i.day == day).cloned().collect()
}

/// The user's files and how the last reading of each went; None: it was not read yet, `settings::calendar_files_read` tells.
pub(crate) fn files() -> Vec<(String, Option<State>)> {
    let list = paths();
    let states = &SHOWN.lock().unwrap().states;
    list.into_iter().map(|p| { let s = states.iter().find(|s| s.0 == p).map(|s| s.1); (p, s) }).collect()
}

/// Reads the list and the files again.
pub(crate) fn read_again() {
    refresh();
    let n = crate::rem::now();
    of_month((n.0, n.1));
}

pub(crate) fn add(path: String) { change(|v| v.push(path)); }

/// Takes a file off the list; the file itself stays.
pub(crate) fn forget(path: &str) { change(|v| v.retain(|p| p != path)); }

fn work() {
    static SOURCES: Mutex<(u32, Vec<Source>)> = Mutex::new((u32::MAX, vec![])); // and the turn they were read in
    let mut sources = SOURCES.lock().unwrap();
    let mut clock = None;
    loop {
        let (month, turn) = {
            let mut s = SHOWN.lock().unwrap();
            let Some(m) = s.wanted.pop() else { return };
            (m, s.turn)
        };
        if sources.0 != turn {
            let old = std::mem::take(&mut sources.1);
            sources.1 = read_all(old);
            sources.0 = turn;
            SHOWN.lock().unwrap().states = sources.1.iter().map(|x| (x.path.clone(), x.state)).collect();
        }
        let (a, len) = (crate::civil::serial((month.0, month.1, 1)), crate::civil::month_len(month.0, month.1));
        let mut items: Vec<Item> = sources.1.iter().flat_map(|x| expand::items(&x.file, clock.get_or_insert_with(clock::System::new), a, a + len - 1)).collect();
        items.sort_by_key(|i| (i.day, i.from));
        let mut s = SHOWN.lock().unwrap();
        s.months.retain(|m| m.0 != month);
        if s.months.len() >= MAX_MONTHS {
            s.months.remove(0);
        }
        s.months.push((month, turn, Arc::new(items)));
        drop(s);
        crate::fly::events_changed();
        crate::settings::calendar_files_read();
    }
}

fn read_all(mut old: Vec<Source>) -> Vec<Source> {
    paths().into_iter().map(|path| {
        let stamp = std::fs::metadata(&path).ok().filter(|m| m.is_file()).and_then(|m| Some((m.len(), m.modified().ok()?)));
        if let Some(i) = old.iter().position(|s| s.path == path && s.stamp == stamp && stamp.is_some()) {
            return old.swap_remove(i);
        }
        let (file, state) = read(&path, stamp.is_some());
        Source { path, stamp, file, state }
    }).collect()
}

fn read(path: &str, exists: bool) -> (lex::File, State) {
    use std::io::Read;
    let mut bytes = vec![];
    let got = exists && std::fs::File::open(path).and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes)).is_ok();
    if !got {
        return (lex::File::default(), State::Unreadable);
    }
    if bytes.len() as u64 > MAX_BYTES {
        return (lex::File::default(), State::TooBig);
    }
    let f = lex::parse(&String::from_utf8_lossy(&bytes));
    let state = if f.cut { State::Cut } else { State::Events(f.events.len()) };
    (f, state)
}

fn change(f: impl FnOnce(&mut Vec<String>)) {
    let mut v = match std::fs::read_to_string(list_file()) {
        Ok(text) => list(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(_) => return, // cannot be read now: writing would lose the others
    };
    f(&mut v);
    let text: String = v.iter().map(|p| format!("{p}\r\n")).collect();
    _ = winrust_common::style::write_atomic_bytes(&list_file(), text.as_bytes()); // the settings show the list as it is on the disk
    read_again();
}
