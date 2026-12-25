//! The remembered list in %LOCALAPPDATA%\WinRust\startup-seen.txt, shared by the window and the watcher.
use super::{Key, Now, Seen};
use crate::entry::{self, com::Apartment, trust::{self, Sign}};
use std::path::PathBuf;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
    System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
};
use winrust_common::autostart::{Item, Source};
use winrust_gui::gui::w;

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\startup-seen.txt"))
}

/// Held while the file is read and written again: the window and the watcher must not undo each other.
struct Lock(HANDLE);

impl Lock {
    fn new() -> Option<Lock> {
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, w(r"Local\WinRustStartupSeen").as_ptr());
            if h.is_null() {
                return None;
            }
            if matches!(WaitForSingleObject(h, 5000), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                return Some(Lock(h));
            }
            CloseHandle(h);
            None
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

/// Whether anybody should hear about this entry. Slow for a service in the Windows folder (its signature decides).
fn notable(item: &Item) -> bool {
    if item.source.once() {
        return false; // installers and updates leave these all the time, and they are gone after one start
    }
    let e = entry::describe(item.clone());
    if e.ours || item.name == crate::watch::RUN_NAME && item.source == Source::HkcuRun {
        return false;
    }
    !(e.inside_windows && e.target.file().is_some_and(|f| matches!(trust::check(f), Sign::By(n) if trust::microsoft(&n))))
}

/// Compares `now` with the remembered list, writes it, and returns (new entries that are on, all not yet looked at).
/// `looked`: the window shows them, so they count as seen from now on.
pub fn update(now: &[(Source, Option<Vec<Item>>)], looked: bool) -> (Vec<Key>, Vec<Key>) {
    let (Some(path), Some(_lock)) = (file(), Lock::new()) else { return Default::default() };
    let _com = Apartment::new();
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut seen = Seen::parse(&old);
    let as_now = |i: &Item| {
        let (name, program) = (i.name.clone(), entry::program_of(i));
        let notable = !seen.knows(i.source, &name, &program) && notable(i);
        Now { name, program, on: i.enabled, notable }
    };
    let now = now.iter().map(|(s, list)| (*s, list.as_ref().map(|l| l.iter().map(as_now).collect()))).collect();
    let news = seen.advance(now);
    let fresh = if looked { seen.take_fresh() } else { vec![] };
    let text = seen.format();
    if text != old {
        // unwritten, the next look says the same again: better twice than never
        let _ = winrust_common::style::write_atomic_bytes(&path, text.as_bytes());
    }
    (news, fresh)
}
