//! "Tell me when a program goes online for the first time": a process without a window (`--watch`) that looks at the
//! connections every few seconds and shows a card. It also keeps counting the PC's total. Off unless switched on: the value
//! WinRustNetwork under HKCU Run.
mod card;
mod seen;

use crate::data::{addr, meter, table};
use std::{collections::HashSet, path::PathBuf, ptr::null};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_TIMEOUT},
    System::Threading::{CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForSingleObject},
};
use winrust_common::{install::is_fullscreen_or_busy, launch, proc, quiet, records, reg, startup::{RUN_KEY, Scope, is_approved, set_approved}};
use winrust_gui::gui::w;

/// The name of the Run value; the installer has to delete it when it removes the program.
pub const RUN_NAME: &str = "WinRustNetwork";
pub const ARG: &str = "--watch";
const RUNNING: &str = r"Local\WinRustNetworkWatch";
const STOP: &str = r"Local\WinRustNetworkWatchStop";
const RECORD: &str = "network-seen";
const EVERY_MS: u32 = 5000;

fn key() -> String {
    format!(r"HKCU\{RUN_KEY}")
}

pub fn on() -> bool {
    reg::get_text(&key(), RUN_NAME).is_some() && is_approved(Scope::HkcuRun, RUN_NAME)
}

/// Writes the switch and starts or ends the watcher.
pub fn set(on: bool) -> bool {
    let done = if on {
        std::env::current_exe().is_ok_and(|exe| reg::set_text(&key(), RUN_NAME, &format!("\"{}\" {ARG}", exe.display())))
            && (is_approved(Scope::HkcuRun, RUN_NAME) || set_approved(Scope::HkcuRun, RUN_NAME, true).is_ok())
    } else {
        reg::delete_value(&key(), RUN_NAME)
    };
    sync();
    done
}

fn close(h: HANDLE) -> bool {
    if !h.is_null() {
        unsafe { CloseHandle(h) };
    }
    !h.is_null()
}

/// Makes the watcher run exactly while the switch is on.
pub fn sync() {
    let running = close(unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, w(RUNNING).as_ptr()) });
    match (on(), running) {
        (true, false) => {
            if let Ok(exe) = std::env::current_exe() {
                launch::executable_args(&exe, &[ARG]); // never with administrator rights
            }
        }
        (false, true) => unsafe {
            let e = OpenEventW(EVENT_MODIFY_STATE, 0, w(STOP).as_ptr());
            if !e.is_null() {
                SetEvent(e);
            }
            close(e);
        },
        _ => {}
    }
}

fn file() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\network-seen.txt"))
}

/// The exes with a connection to the internet now.
fn online() -> Vec<String> {
    let pids: HashSet<u32> = table::connections().iter().filter(|c| c.remote.is_some_and(|r| addr::internet(r.ip()))).map(|c| c.pid).filter(|&p| p > 4).collect();
    let mut paths: Vec<String> = pids.into_iter().filter_map(proc::exe_path).collect();
    paths.sort();
    paths.dedup();
    paths
}

fn check() {
    if !records::remember(RECORD) {
        return;
    }
    let Some(path) = file() else { return };
    let old = std::fs::read(&path).ok();
    let mut known = seen::parse(&String::from_utf8_lossy(old.as_deref().unwrap_or_default()));
    let before = known.len();
    let news = seen::take(&mut known, old.is_none(), &online());
    if known.len() == before && old.is_some() {
        return;
    }
    let _ = path.parent().map(std::fs::create_dir_all);
    if winrust_common::style::write_atomic_bytes(&path, seen::to_text(&known).as_bytes()).is_err() {
        return; // else the same card would come again and again
    }
    // nothing over a game or a presentation
    if !quiet::on() && !is_fullscreen_or_busy() {
        for program in news.into_iter().take(3) {
            std::thread::spawn(move || card::show(&program));
        }
    }
}

pub fn run() {
    unsafe {
        let one = CreateMutexW(null(), 1, w(RUNNING).as_ptr());
        if one.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let stop = CreateEventW(null(), 0, 0, w(STOP).as_ptr());
        if stop.is_null() {
            return;
        }
        // the uninstaller, or somebody in Task Manager, may take the switch away without telling
        while on() {
            check();
            meter::sample_total();
            meter::flush(false);
            if WaitForSingleObject(stop, EVERY_MS) != WAIT_TIMEOUT {
                break;
            }
        }
        meter::flush(true);
    }
}
