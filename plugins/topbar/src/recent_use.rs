//! topbar: when each app was last used, by the name its launches are counted under (topbar-recent.txt): Start's recent apps
//! in the macOS style.

use super::*;
use winrust_common::records::{Watch, remember};

/// Unix seconds by app name, as the file has them.
static RECENT: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);
/// Goes up whenever a use is counted or stamped, or the counts are cleared: Start orders its list again.
pub(super) static RECENT_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Settings > "Stored on this PC" clears the files while the bar runs.
static RECENT_SEEN: Watch = Watch::new();
static USAGE_SEEN: Watch = Watch::new();

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn parse(text: &str) -> HashMap<String, u64> {
    text.lines().filter_map(|l| l.rsplit_once('\t')).filter_map(|(k, n)| Some((k.to_string(), n.parse().ok()?))).collect()
}

/// Reads the times again when somebody else changed the file; `now`: also when that was looked at a moment ago.
fn reread(m: &mut Option<HashMap<String, u64>>, seen: &Watch, file: &std::path::Path, now: bool) -> bool {
    if !seen.changed(file, now) && m.is_some() {
        return false;
    }
    match std::fs::read_to_string(file) {
        Ok(t) => *m = Some(parse(&t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => *m = None,
        Err(_) => {} // locked for a moment: what is known stays
    }
    true
}

fn read(m: &mut Option<HashMap<String, u64>>, now: bool) -> &mut HashMap<String, u64> {
    if reread(m, &RECENT_SEEN, &appdata_file("topbar-recent.txt"), now) {
        RECENT_GEN.fetch_add(1, Relaxed);
    }
    if USAGE_SEEN.changed(&winrust_common::usage::file(), now) {
        RECENT_GEN.fetch_add(1, Relaxed);
    }
    m.get_or_insert_default()
}

/// Notices files that were cleared, before the list Start keeps is shown again.
pub(super) fn sync_recent() {
    read(&mut RECENT.lock().unwrap(), false);
}

pub(super) fn last_used(name: &str) -> u64 {
    read(&mut RECENT.lock().unwrap(), false).get(name).copied().unwrap_or(0)
}

/// The app called `name` (lower case) was used now. One it was stamped for in the last 20 seconds is left alone, so
/// going back and forth between two windows does not write a file each time.
pub(super) fn stamp(name: &str) {
    if name.is_empty() || !remember("recent-apps") {
        return;
    }
    let mut g = RECENT.lock().unwrap();
    let (m, now) = (read(&mut g, true), unix_now());
    if now.saturating_sub(m.get(name).copied().unwrap_or(0)) < 20 {
        return;
    }
    m.insert(name.to_string(), now);
    // the newest 200 are plenty for a list of a dozen
    if m.len() > 240 {
        let mut all: Vec<(String, u64)> = m.drain().collect();
        all.sort_by(|a, b| b.1.cmp(&a.1));
        all.truncate(200);
        m.extend(all);
    }
    let file = appdata_file("topbar-recent.txt");
    let _ = std::fs::write(&file, m.iter().map(|(k, n)| format!("{k}\t{n}\n")).collect::<String>());
    RECENT_SEEN.wrote(&file);
    RECENT_GEN.fetch_add(1, Relaxed);
}

/// The app in front counts as used now, however it was started (the macOS style's recent apps). Once a second: only
/// a change of the window in front does any work.
pub(super) unsafe fn note_front() {
    thread_local! { static FRONT: Cell<isize> = const { Cell::new(0) }; }
    if !mac() {
        return;
    }
    let w = GetForegroundWindow();
    if w.is_null() || FRONT.replace(w as isize) == w as isize {
        return;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(w, &mut pid);
    if pid == windows_sys::Win32::System::Threading::GetCurrentProcessId() {
        return; // the bar's own panels
    }
    let exe = exe_of(w);
    if !exe.is_empty() {
        stamp(&mac::real_name(&exe, w, "").to_lowercase());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_cleared_by_settings_do_not_come_back_from_memory() {
        let f = std::env::temp_dir().join(format!("topbar-recent-test-{}.txt", std::process::id()));
        std::fs::write(&f, "calc\t5\n").unwrap();
        let (mut m, seen) = (None, Watch::new());
        assert!(reread(&mut m, &seen, &f, false));
        assert_eq!(m.as_ref().unwrap()["calc"], 5);
        assert!(!reread(&mut m, &seen, &f, true));
        std::fs::remove_file(&f).unwrap();
        assert!(reread(&mut m, &seen, &f, true) && m.is_none());
    }
}
