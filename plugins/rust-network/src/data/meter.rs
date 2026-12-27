//! Adds up what goes through while we run, and keeps it in %LOCALAPPDATA%\WinRust\network-usage.tsv. Per program only with
//! the ETW count (administrator); the PC's total from the network cards' own counters, which anybody may read.
use super::usage::{Line, OTHER, TOTAL, Usage};
use std::{collections::HashMap, io::Read, path::PathBuf, sync::Mutex, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SYSTEMTIME, WAIT_ABANDONED, WAIT_OBJECT_0},
    NetworkManagement::{IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2}, Ndis::IfOperStatusUp},
    System::{SystemInformation::GetLocalTime, Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject}},
};
use winrust_common::records;
use winrust_gui::gui::w;

pub const RECORD: &str = "network-usage";
const WRITE_EVERY: Duration = Duration::from_secs(60);
const MAX_FILE: u64 = 8 << 20;

#[derive(Default)]
struct Meter {
    /// Not in the file yet.
    pending: Usage,
    /// Interface -> its counters at the last look.
    cards: HashMap<u64, (u64, u64)>,
    /// Held while this process is the one that counts the PC's total (isize: a handle).
    counts_total: Option<isize>,
    written: Option<Instant>,
}

static METER: Mutex<Option<Meter>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Meter) -> T) -> T {
    f(METER.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Meter::default))
}

pub fn today() -> String {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\network-usage.tsv"))
}

fn read_file() -> Usage {
    let mut text = Vec::new();
    if let Some(f) = file().and_then(|p| std::fs::File::open(p).ok()) {
        let _ = f.take(MAX_FILE).read_to_end(&mut text);
    }
    Usage::parse(&String::from_utf8_lossy(&text))
}

/// The bytes each program moved since the last call: (the exe's path or its name, down, up).
pub fn add_programs(bytes: impl IntoIterator<Item = (String, u64, u64)>) {
    let day = today();
    with(|m| {
        for (program, down, up) in bytes {
            m.pending.add(&day, if program.is_empty() { OTHER } else { &program }, (down, up));
        }
    });
}

/// (interface, received, sent) of every real network card that is up: no loopback, no virtual ones that carry the same
/// bytes a second time (VPN, Hyper-V).
fn cards() -> Vec<(u64, u64, u64)> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) } != 0 || table.is_null() {
        return Vec::new();
    }
    let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
    // bit 0 of the flags: HardwareInterface
    let found = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && r.OperStatus == IfOperStatusUp)
        .map(|r| (unsafe { r.InterfaceLuid.Value }, r.InOctets, r.OutOctets)).collect();
    unsafe { FreeMibTable(table.cast()) };
    found
}

/// What the cards moved since `before`; a counter that went back (the card was reset) starts anew.
fn moved(before: &mut HashMap<u64, (u64, u64)>, now: &[(u64, u64, u64)]) -> (u64, u64) {
    let mut sum = (0u64, 0u64);
    for &(id, down, up) in now {
        if let Some((d, u)) = before.insert(id, (down, up)) {
            sum = (sum.0.saturating_add(down.saturating_sub(d)), sum.1.saturating_add(up.saturating_sub(u)));
        }
    }
    sum
}

/// A named mutex of this session: (handle, somebody else made it). None: it belongs to a program with more rights.
fn mutex(name: &str) -> Option<(HANDLE, bool)> {
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, w(name).as_ptr()) };
    let there = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    (!h.is_null()).then_some((h, there))
}

/// Counts the PC's total, unless another of our processes (window or background) does.
pub fn sample_total() {
    with(|m| {
        if m.counts_total.is_none() {
            match mutex(r"Local\WinRustNetworkTotals") {
                Some((h, false)) => m.counts_total = Some(h as isize),
                Some((h, true)) => {
                    unsafe { CloseHandle(h) };
                    return m.cards.clear(); // the other one counts: start anew when it is gone
                }
                None => return m.cards.clear(),
            }
        }
        let (down, up) = moved(&mut m.cards, &cards());
        m.pending.add(&today(), TOTAL, (down, up));
    });
}

/// Runs `f` while no other of our processes touches the file.
fn alone(f: impl FnOnce()) -> bool {
    let Some((h, _)) = mutex(r"Local\WinRustNetworkFile") else { return false };
    let got = matches!(unsafe { WaitForSingleObject(h, 2000) }, WAIT_OBJECT_0 | WAIT_ABANDONED);
    if got {
        f();
        unsafe { ReleaseMutex(h) };
    }
    unsafe { CloseHandle(h) };
    got
}

/// Writes what was counted, about once a minute; `now`: at once (the program ends).
pub fn flush(now: bool) {
    with(|m| {
        if m.pending.is_empty() || (!now && m.written.is_some_and(|t| t.elapsed() < WRITE_EVERY)) {
            return;
        }
        m.written = Some(Instant::now());
        if !records::remember(RECORD) {
            m.pending = Usage::default(); // switched off in Settings
            return;
        }
        let Some(path) = file() else { return };
        alone(|| {
            let mut all = read_file();
            all.merge(&m.pending);
            all.prune(&today());
            let _ = path.parent().map(std::fs::create_dir_all);
            if winrust_common::style::write_atomic_bytes(&path, all.to_text().as_bytes()).is_ok() {
                m.pending = Usage::default();
            }
        });
    });
}

/// What the window shows: the file and what is not written yet.
pub fn view() -> Vec<Line> {
    let mut all = read_file();
    with(|m| all.merge(&m.pending));
    all.summary(&today())
}

/// The "Clear" button.
pub fn clear() -> bool {
    with(|m| {
        m.pending = Usage::default();
        let Some(path) = file() else { return false };
        let mut gone = false;
        alone(|| gone = std::fs::remove_file(&path).map_or_else(|e| e.kind() == std::io::ErrorKind::NotFound, |()| true));
        gone
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_moved_since_the_last_look_counts() {
        let mut seen = HashMap::new();
        assert_eq!(moved(&mut seen, &[(1, 100, 50)]), (0, 0), "what was there before we looked");
        assert_eq!(moved(&mut seen, &[(1, 150, 70), (2, 9, 9)]), (50, 20));
        assert_eq!(moved(&mut seen, &[(1, 10, 5), (2, 10, 10)]), (1, 1), "a reset card");
    }
}
