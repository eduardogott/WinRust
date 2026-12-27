//! One keeper per user session, and the switch that starts it in the tray with Windows: the value WinRustWindows under
//! HKCU Run.
use crate::gui::*;
use windows_sys::Win32::System::Threading::CreateMutexW;
use winrust_common::{reg, startup::{self, Scope}};

pub const CLASS: &str = "wintools-windows";
/// How Run starts it: no window, only the tray and the shortcuts.
pub const BACKGROUND: &str = "--background";
pub const SHOW: u32 = WM_APP + 2;
const RUN_NAME: &str = "WinRustWindows";

fn run_key() -> String {
    format!(r"HKCU\{}", startup::RUN_KEY)
}

pub fn command(exe: &str) -> String {
    format!("\"{exe}\" windows {BACKGROUND}")
}

/// Whether Windows starts it at sign-in; switched off in Task Manager counts as off.
pub fn on() -> bool {
    reg::get_text(&run_key(), RUN_NAME).is_some() && startup::is_approved(Scope::HkcuRun, RUN_NAME)
}

pub fn set(on: bool) -> bool {
    if !on {
        return reg::delete_value(&run_key(), RUN_NAME);
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    let written = reg::set_text(&run_key(), RUN_NAME, &command(&exe.to_string_lossy()));
    written && (startup::is_approved(Scope::HkcuRun, RUN_NAME) || startup::set_approved(Scope::HkcuRun, RUN_NAME, true).is_ok())
}

/// true: this is the first keeper and it goes on. false: another one runs, and was asked to show itself.
pub fn claim(show: bool) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    // the handle stays open as long as the process does
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, w("Local\\WinRustWindowTools").as_ptr()) };
    if mutex.is_null() || unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        return true;
    }
    for _ in 0..40 {
        let other = unsafe { FindWindowW(w(CLASS).as_ptr(), std::ptr::null()) };
        if !other.is_null() {
            if show {
                unsafe {
                    AllowSetForegroundWindow(super::sys::pid_of(other));
                    PostMessageW(other, SHOW, 0, 0);
                }
            }
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    true // it has no window: it is on its way out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_survives_spaces_in_the_path() {
        assert_eq!(command(r"C:\Program Files\wintools\wintools.exe"), r#""C:\Program Files\wintools\wintools.exe" windows --background"#);
    }
}
