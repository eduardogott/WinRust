//! "Tell me about new entries": a Run value of the user (the installer removes it with the program) and the watcher it starts.
use std::path::Path;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::Threading::{EVENT_MODIFY_STATE, OpenEventW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent},
};
use winrust_common::{launch, reg, startup::{RUN_KEY, Scope, is_approved, set_approved}};
use winrust_gui::gui::w;

/// The name of the Run value. The installer deletes exactly this one.
pub const RUN_NAME: &str = "WinRustStartup";
/// Held by the watcher while it runs, one per session.
pub(super) const RUNNING: &str = r"Local\WinRustStartupWatch";
/// Set to end the watcher.
pub(super) const STOP: &str = r"Local\WinRustStartupWatchStop";

fn key() -> String {
    format!(r"HKCU\{RUN_KEY}")
}

fn command() -> Option<String> {
    Some(format!("\"{}\" --watch", std::env::current_exe().ok()?.display()))
}

/// The value is there and not switched off, here or in Windows' own Task Manager.
pub fn on() -> bool {
    reg::get_text(&key(), RUN_NAME).is_some() && is_approved(Scope::HkcuRun, RUN_NAME)
}

/// Writes the switch and starts or ends the watcher.
pub fn set(on: bool) -> bool {
    let done = if on {
        command().is_some_and(|c| reg::set_text(&key(), RUN_NAME, &c)) && (is_approved(Scope::HkcuRun, RUN_NAME) || set_approved(Scope::HkcuRun, RUN_NAME, true).is_ok())
    } else {
        reg::delete_value(&key(), RUN_NAME)
    };
    sync();
    done
}

/// Makes the watcher run exactly while the switch is on: it may have been turned in the list, or by another program.
pub fn sync() {
    match (on(), running()) {
        (true, false) => {
            if let Ok(exe) = std::env::current_exe() {
                launch::executable_args(Path::new(&exe), &["--watch"]); // never with administrator rights
            }
        }
        (false, true) => stop(),
        _ => {}
    }
}

fn running() -> bool {
    close(unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, w(RUNNING).as_ptr()) })
}

fn stop() {
    unsafe {
        let e = OpenEventW(EVENT_MODIFY_STATE, 0, w(STOP).as_ptr());
        if !e.is_null() {
            SetEvent(e);
        }
        close(e);
    }
}

fn close(h: HANDLE) -> bool {
    if !h.is_null() {
        unsafe { CloseHandle(h) };
    }
    !h.is_null()
}
