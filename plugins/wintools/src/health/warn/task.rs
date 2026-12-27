//! The scheduled task the installer makes: whether it is there and switched on, and switching it. The window only reads
//! and enables or disables it; it never makes or removes it.
use crate::gui::w;
use std::os::windows::process::CommandExt;
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, GetLastError, HWND},
    System::{
        Registry::{HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, RegCloseKey, RegOpenKeyExW},
        Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    },
    UI::{
        Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
        WindowsAndMessaging::SW_HIDE,
    },
};

pub const NAME: &str = "WinRust drive check";
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Task {
    /// The installer has not made it.
    Missing,
    On,
    Off,
    /// It is there, but this user may not read it.
    Unknown,
}

/// Whether the XML of a task says it is switched on (an element that is left out means yes).
pub fn enabled(xml: &str) -> bool {
    let settings = xml.split_once("<Settings>").and_then(|(_, rest)| rest.split_once("</Settings>")).map_or("", |s| s.0);
    !settings.contains("<Enabled>false</Enabled>")
}

fn registered() -> bool {
    let path = w(&format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Schedule\TaskCache\Tree\{NAME}"));
    let mut key = std::ptr::null_mut();
    let code = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_QUERY_VALUE, &mut key) };
    if code == 0 {
        unsafe { RegCloseKey(key) };
    }
    code != ERROR_FILE_NOT_FOUND
}

fn schtasks() -> String {
    winrust_common::launch::system_program("schtasks.exe")
}

/// Starts a program: not for the window's thread.
pub fn state() -> Task {
    let out = std::process::Command::new(schtasks()).args(["/Query", "/TN", NAME, "/XML"]).creation_flags(NO_WINDOW).output();
    match out {
        Ok(o) if o.status.success() => {
            // UTF-16 or the console's code page; the tags are ASCII either way
            let bytes: Vec<u8> = o.stdout.into_iter().filter(|&b| b != 0).collect();
            if enabled(&String::from_utf8_lossy(&bytes)) { Task::On } else { Task::Off }
        }
        _ if registered() => Task::Unknown,
        _ => Task::Missing,
    }
}

/// Switches it, asking for administrator rights when needed. Ok(false): the user said no to that. Waits: not for the
/// window's thread.
pub fn set(owner: HWND, on: bool) -> Result<bool, String> {
    let switch = if on { "/ENABLE" } else { "/DISABLE" };
    let failed = |code: u32| Err(format!("schtasks: {code}"));
    if winrust_common::proc::elevated() {
        let done = std::process::Command::new(schtasks()).args(["/Change", "/TN", NAME, switch]).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
        return if done.status.success() { Ok(true) } else { failed(done.status.code().unwrap_or(1) as u32) };
    }
    let (verb, exe, args) = (w("runas"), w(&schtasks()), w(&format!("/Change /TN \"{NAME}\" {switch}")));
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    sei.hwnd = owner;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = exe.as_ptr();
    sei.lpParameters = args.as_ptr();
    sei.nShow = SW_HIDE;
    if unsafe { ShellExecuteExW(&mut sei) } == 0 {
        return match unsafe { GetLastError() } {
            ERROR_CANCELLED => Ok(false),
            e => Err(std::io::Error::from_raw_os_error(e as i32).to_string()),
        };
    }
    if sei.hProcess.is_null() {
        return failed(1);
    }
    let mut code = 1;
    let read = unsafe {
        WaitForSingleObject(sei.hProcess, INFINITE);
        let read = GetExitCodeProcess(sei.hProcess, &mut code);
        CloseHandle(sei.hProcess);
        read
    };
    if read != 0 && code == 0 { Ok(true) } else { failed(code) }
}

#[cfg(test)]
mod tests {
    use super::enabled;

    #[test]
    fn a_task_is_on_unless_its_settings_say_no() {
        let xml = |s: &str| format!("<Task><Triggers><LogonTrigger><Enabled>false</Enabled></LogonTrigger></Triggers><Settings>{s}</Settings></Task>");
        assert!(enabled(&xml("")) && enabled(&xml("<Enabled>true</Enabled>")) && enabled(""));
        assert!(!enabled(&xml("<Hidden>false</Hidden><Enabled>false</Enabled>")));
    }
}
