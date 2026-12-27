//! `health --check`: no window. Reads the drives as the page does, compares with last time, and shows one notification
//! when something got worse. Run by the scheduled task `WinRust drive check` that the installer makes.
mod compare;
mod state;
pub(super) mod task;
pub mod ui;
mod words;

use super::read::{self, Health};
use std::io::Read;
use std::path::{Path, PathBuf};
use winrust_common::held::Held;

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WinRust"))
}

const FILE: &str = "drive-health.tsv";
const MAX_FILE: u64 = 64 * 1024;

fn load(folder: &Path) -> state::State {
    let mut text = Vec::new();
    if let Ok(f) = std::fs::File::open(folder.join(FILE)) {
        let _ = f.take(MAX_FILE).read_to_end(&mut text);
    }
    state::parse(&String::from_utf8_lossy(&text))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Takes the drives' answers into `state`; (model, what is news about it) for each drive with news. A drive that does not
/// give its health is left as it was: that is no warning.
fn look(drives: &[read::Drive], state: &mut state::State, time: u64) -> Vec<(String, Vec<compare::Finding>, compare::Reading)> {
    let mut news = Vec::new();
    for d in drives {
        let reading = match &d.health {
            Health::Nvme(n) => compare::nvme(n, d.temperature, d.limit),
            Health::Ata(list) => compare::ata(list, super::report::temperature(d), d.limit),
            Health::None(_) => continue,
        };
        let key = state::key(&d.about.serial, &d.about.model, d.bytes.unwrap_or(0));
        let at = state.drives.iter().position(|k| k.key == key);
        let before = at.map(|i| state.drives[i].reading);
        let mut told = at.map(|i| state.drives[i].told.clone()).unwrap_or_default();
        let found = compare::compare(before.as_ref(), &reading, &mut told, time);
        let kept = state::Drive { key, seen: time, reading, told };
        match at {
            Some(i) => state.drives[i] = kept,
            None => state.drives.push(kept),
        }
        if !found.is_empty() {
            news.push((d.about.model.clone(), found, reading));
        }
    }
    state.checked = time;
    news
}

/// The card and the history are the notification way of this exe, started with the user's own rights.
fn tell(title: &str, body: &str) -> bool {
    std::env::current_exe().is_ok_and(|exe| winrust_common::launch::executable_args(&exe, &["notify", title, body, "--open", crate::notify::HEALTH]))
}

pub fn check() {
    let drives = read::drives();
    let Some(folder) = folder() else { return };
    // this runs with administrator rights in a folder the user's programs can write: it must not be a link elsewhere
    let Some(_held) = Held::make(&folder) else { return };
    let mut state = load(&folder);
    let news = look(&drives, &mut state, now());
    // not told: then not kept either, and the next look tells
    if !news.is_empty() && !tell(words::title(), &words::body(&news)) {
        return;
    }
    let _ = winrust_common::style::write_atomic_bytes(&folder.join(FILE), state::to_text(&state).as_bytes());
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::health::smart::{self, Descriptor, tests::nvme_log};

    #[test]
    fn an_unreadable_drive_changes_nothing_and_a_bad_one_is_named() {
        let n = smart::nvme(&nvme_log()).unwrap();
        let about = Descriptor { model: "Disk A".into(), serial: "SN-SECRET".into(), ..Descriptor::default() };
        let drive = |health| read::Drive { number: 0, about: about.clone(), bytes: Some(1), spinning: Some(false), temperature: Some(40), limit: Some(80), health };
        let mut state = state::State::default();
        assert!(look(&[drive(Health::Nvme(n))], &mut state, 10).is_empty());
        let good = state.drives.clone();
        assert!(look(&[drive(Health::None(read::Missing::Rights))], &mut state, 20).is_empty());
        assert_eq!((state.checked, &state.drives), (20, &good));
        let news = look(&[drive(Health::Nvme(smart::Nvme { media_errors: 3, ..n }))], &mut state, 30);
        assert_eq!(news.len(), 1);
        let body = words::body(&news);
        assert!(body.starts_with("Disk A: ") && !body.contains("SECRET"), "{body}");
        assert!(!state::to_text(&state).contains("SECRET"));
    }
}
