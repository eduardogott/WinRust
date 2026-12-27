//! When a program that stands in for one of Windows crashes: Windows' own opens instead. Three crashes within a day, and it
//! opens at once until the day is over or a new version is installed.
use std::{path::PathBuf, sync::atomic::{AtomicBool, Ordering::SeqCst}, time::Duration};

const DAY: u64 = 24 * 3600;
const ENOUGH: usize = 3;
const KEPT: usize = 100;

/// An exit code no program chooses for itself: Windows ended it for a fault, `abort` (every Rust panic of ours) included.
pub fn is_crash(code: u32) -> bool {
    match code {
        0xC000_013A => false, // Ctrl+C, or the console was closed
        0x8000_0003 | 0x8000_0004 => true, // breakpoint, single step
        _ => code >> 28 == 0xC,
    }
}

/// `text` with one more crash, the oldest ones dropped. A line: unix seconds, tool, version.
fn with_crash(text: &str, tool: &str, version: &str, now: u64) -> String {
    let new = format!("{now}\t{tool}\t{version}");
    let old: Vec<&str> = text.lines().filter(|l| parse(l).is_some_and(|(t, ..)| t <= now && now - t < DAY)).collect();
    old[old.len().saturating_sub(KEPT - 1)..].iter().copied().chain([new.as_str()]).map(|l| format!("{l}\n")).collect()
}

fn parse(line: &str) -> Option<(u64, &str, &str)> {
    let mut f = line.split('\t');
    Some((f.next()?.parse().ok()?, f.next()?, f.next()?))
}

fn too_many(text: &str, tool: &str, version: &str, now: u64) -> bool {
    text.lines().filter_map(parse).filter(|&(t, n, v)| n == tool && v == version && t <= now && now - t < DAY).count() >= ENOUGH
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\fallback.txt"))
}

fn read() -> String {
    let small = |f: &PathBuf| f.metadata().is_ok_and(|m| m.len() < 1 << 16);
    file().filter(small).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Of WinRust, not of this crate: every update gives the tools a new chance.
fn version() -> String {
    crate::install::installed_version().unwrap_or_default()
}

/// `tool` crashed too often lately: Windows' own program is the better one for now.
pub fn paused(tool: &str) -> bool {
    too_many(&read(), tool, &version(), now())
}

/// Writes a crash down; true when `tool` is paused from now on.
pub fn crashed(tool: &str) -> bool {
    let (v, now) = (version(), now());
    let text = with_crash(&read(), tool, &v, now);
    if let Some(f) = file() {
        let _ = f.parent().map(std::fs::create_dir_all);
        let _ = crate::style::write_atomic_bytes(&f, text.as_bytes());
    }
    too_many(&text, tool, &v, now)
}

static LAST: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// `last` runs once when this process is ended by a fault that is no panic (a bad pointer, a full stack). It runs in a
/// thread of its own, as the one that failed may have no stack left, and gets five seconds.
pub fn on_fault(last: fn()) {
    use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
    unsafe extern "system" fn filter(_: *const EXCEPTION_POINTERS) -> i32 {
        static DONE: AtomicBool = AtomicBool::new(false);
        if !DONE.swap(true, SeqCst) {
            if let Some(&last) = LAST.get() {
                let (tx, rx) = std::sync::mpsc::channel();
                let _ = std::thread::Builder::new().spawn(move || {
                    last();
                    let _ = tx.send(());
                });
                let _ = rx.recv_timeout(Duration::from_secs(5));
            }
        }
        0 // EXCEPTION_CONTINUE_SEARCH: Windows ends the process and notes it in the Event Viewer as always
    }
    let _ = LAST.set(last);
    unsafe { SetUnhandledExceptionFilter(Some(filter)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faults_are_told_from_exit_codes() {
        for c in [0xC000_0005, 0xC000_0409, 0xC000_00FD, 0xC000_0135, 0x8000_0003] { assert!(is_crash(c), "{c:x}"); }
        for c in [0, 1, 101, 0xFFFF_FFFF, 0xC000_013A, 0x4001_0004, 1223] { assert!(!is_crash(c), "{c:x}"); }
    }

    #[test]
    fn three_crashes_of_one_version_within_a_day_pause_a_tool() {
        let t = 1_000_000;
        let mut s = String::from("damaged\n\u{1}\n");
        for i in 0..2 { s = with_crash(&s, "calc", "1.0", t + i); }
        s = with_crash(&s, "notepad", "1.0", t + 2);
        assert!(!too_many(&s, "calc", "1.0", t + 3));
        s = with_crash(&s, "calc", "1.0", t + 3);
        assert_eq!(s.lines().count(), 4);
        assert!(too_many(&s, "calc", "1.0", t + 4));
        assert!(!too_many(&s, "notepad", "1.0", t + 4));
        assert!(!too_many(&s, "calc", "1.1", t + 4), "a new version gets a new chance");
        assert!(!too_many(&s, "calc", "1.0", t + DAY + 1), "the next day too");
        assert!(!too_many(&s, "calc", "1.0", 5), "a clock set back");
    }

    #[test]
    fn the_list_stays_short() {
        let s = (0..300).fold(String::new(), |s, i| with_crash(&s, "calc", "1", 1000 + i));
        assert_eq!(s.lines().count(), KEPT);
        assert!(s.ends_with("1299\tcalc\t1\n"));
    }
}
