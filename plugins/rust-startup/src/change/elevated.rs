//! One action with administrator rights: our own exe again, `--apply <on|off|delete> <place> <id>`. The elevated copy looks the
//! entry up by itself; nothing that could name a program, a file or a key is taken from its arguments.
use super::{Action, Failure, allowed, attempt, lookup, permitted};
use crate::entry::{com::Apartment, valid_id};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError, HWND},
    System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    UI::{Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW}, WindowsAndMessaging::SW_HIDE},
};
use winrust_common::autostart::Source;
use winrust_gui::gui::w;

pub const VERB: &str = "--apply";

// exit codes besides 0 and the codes of Windows (bit 29 is reserved for programs)
const GONE: u32 = 0xE000_0001;
const REFUSED: u32 = 0xE000_0002;
const BAD_ARGUMENTS: u32 = 0xE000_0003;

/// The arguments after `--apply`, checked word by word.
fn parse(args: &[String]) -> Option<(Action, Source, &str)> {
    let [action, source, id] = args else { return None };
    let action = Action::ALL.into_iter().find(|a| a.word() == action)?;
    let source = Source::from_id(source)?;
    // the user's own entries are never changed by an elevated copy: it may run as somebody else
    (valid_id(id) && source.needs_admin() && allowed(source, action, false, false)).then_some((action, source, id))
}

/// The elevated copy: one change, no window, the result as the exit code.
pub fn serve(args: &[String]) -> u32 {
    let Some((action, source, id)) = parse(args) else { return BAD_ARGUMENTS };
    let _com = Apartment::new();
    let Some(item) = lookup(source, id) else { return GONE };
    if !permitted(&item, action) {
        return REFUSED;
    }
    attempt(&item, action).map_or_else(|e| e.max(1), |()| 0)
}

fn outcome(code: u32) -> Result<(), Failure> {
    match code {
        0 => Ok(()),
        GONE => Err(Failure::Gone),
        REFUSED | BAD_ARGUMENTS => Err(Failure::Refused),
        c => Err(Failure::Code(c)),
    }
}

/// Starts the elevated copy and waits for it.
pub(super) fn ask(owner: HWND, source: Source, id: &str, action: Action) -> Result<(), Failure> {
    let exe = std::env::current_exe().map_err(|e| Failure::Code(e.raw_os_error().unwrap_or(2) as u32))?;
    let args = format!("{VERB} {} {} {id}", action.word(), source.id());
    let (verb, exe, args) = (w("runas"), w(&exe.to_string_lossy()), w(&args));
    unsafe {
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI;
        sei.hwnd = owner;
        (sei.lpVerb, sei.lpFile, sei.lpParameters, sei.lpDirectory, sei.nShow) = (verb.as_ptr(), exe.as_ptr(), args.as_ptr(), null(), SW_HIDE);
        if ShellExecuteExW(&mut sei) == 0 {
            let e = GetLastError();
            return Err(if e == ERROR_CANCELLED { Failure::Cancelled } else { Failure::Code(e) });
        }
        if sei.hProcess.is_null() {
            return Err(Failure::Kept);
        }
        let mut code = 1;
        WaitForSingleObject(sei.hProcess, INFINITE);
        GetExitCodeProcess(sei.hProcess, &mut code);
        CloseHandle(sei.hProcess);
        outcome(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_a_known_action_place_and_id_pass() {
        let id = "0123456789abcdef".repeat(4);
        assert_eq!(parse(&args(&["off", "hklm-run", &id])), Some((Action::Off, Source::HklmRun, id.as_str())));
        assert_eq!(parse(&args(&["delete", "task", &id])), Some((Action::Delete, Source::Task, id.as_str())));
        for bad in [
            &["off", "hklm-run"][..], &["off", "hklm-run", &id, "x"], &["OFF", "hklm-run", &id], &["off", r"HKLM\Run", &id], &["off", "hklm-run", r"C:\x.exe"],
            &["off", "hkcu-run", &id], &["off", "package", &id], &["delete", "service", &id], &["off", "winlogon", &id], &["off", "hklm-policy", &id], &["off", "hklm-once", &id], &[],
        ] {
            assert_eq!(parse(&args(bad)), None, "{bad:?}");
        }
    }

    #[test]
    fn exit_codes_say_what_happened() {
        assert_eq!(serve(&args(&["off", "nowhere", "x"])), BAD_ARGUMENTS);
        assert_eq!(serve(&args(&["off", "hklm-run", &"0".repeat(64)])), GONE);
        assert_eq!((outcome(0), outcome(GONE), outcome(REFUSED), outcome(5)), (Ok(()), Err(Failure::Gone), Err(Failure::Refused), Err(Failure::Code(5))));
    }
}
