//! Runs a program's own uninstaller as Windows' list would, and tells when it is done. `tree.rs`: which processes count.
mod tree;

use crate::left::subject::Subject;
use std::{os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle}, path::Path, ptr::{null, null_mut}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::*,
    System::Threading::*,
    UI::{Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW}, WindowsAndMessaging::SW_SHOWNORMAL},
};
use winrust_common::{launch, proc, programs::{self, Entry, Hive}, reg};

/// Why the uninstaller did not start.
#[derive(Debug, PartialEq)]
pub enum Fail {
    /// No command, or a file that is not there any more.
    Missing(String),
    /// The user said no to Windows' question.
    No,
    Os(u32),
}

/// How an uninstaller ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End { Gone, StillListed, Told }

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn windows() -> Vec<u16> {
    wide(&std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()))
}

/// Started directly, with the file named apart from the arguments: no shell reads the command.
fn create(file: &str, args: &str) -> Result<OwnedHandle, u32> {
    let (app, mut line, dir) = (wide(file), wide(&format!("\"{file}\" {args}")), windows());
    unsafe {
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        if CreateProcessW(app.as_ptr(), line.as_mut_ptr(), null(), null(), 0, 0, null(), dir.as_ptr(), &si, &mut pi) == 0 {
            return Err(GetLastError());
        }
        CloseHandle(pi.hThread);
        Ok(OwnedHandle::from_raw_handle(pi.hProcess))
    }
}

/// Through the shell: `runas` for an uninstaller that wants an administrator, no verb for what is no program itself.
fn shell(owner: isize, file: &str, args: &str, runas: bool) -> Result<Option<OwnedHandle>, u32> {
    let (verb, file, args, dir) = (wide("runas"), wide(file), wide(args), windows());
    unsafe {
        let mut e: SHELLEXECUTEINFOW = std::mem::zeroed();
        e.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        e.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        e.hwnd = owner as HWND;
        e.lpVerb = if runas { verb.as_ptr() } else { null() };
        (e.lpFile, e.lpParameters, e.lpDirectory) = (file.as_ptr(), args.as_ptr(), dir.as_ptr());
        e.nShow = SW_SHOWNORMAL;
        if ShellExecuteExW(&mut e) == 0 {
            return Err(GetLastError());
        }
        Ok((!e.hProcess.is_null()).then(|| OwnedHandle::from_raw_handle(e.hProcess)))
    }
}

fn is_exe(file: &str) -> bool {
    file.get(file.len().saturating_sub(4)..).is_some_and(|e| e.eq_ignore_ascii_case(".exe"))
}

/// An uninstaller that is running, or was started without telling us its process.
pub struct Running {
    root: u32,
    file: String,
    before: std::collections::HashMap<u32, u32>,
    _process: Option<OwnedHandle>, // while it is open the number is not given to another process
}

/// Starts the entry's own uninstall command. Not on a window thread: Windows may ask first.
pub fn start(owner: isize, e: &Entry) -> Result<Running, Fail> {
    let (file, args) = programs::resolve(&e.uninstall).ok_or_else(|| Fail::Missing(e.uninstall.clone()))?;
    if !Path::new(&file).is_file() {
        return Err(Fail::Missing(file));
    }
    let before = proc::parent_ids();
    let process = if e.hive == Hive::User && is_exe(&file) && proc::elevated() {
        // any program of the user may have written this entry: it does not get our administrator rights
        if !launch::executable_cmdline(Path::new(&file), &args) {
            return Err(Fail::Os(ERROR_ACCESS_DENIED));
        }
        None
    } else {
        let _com = crate::com::Com::start();
        let r = match is_exe(&file).then(|| create(&file, &args)) {
            Some(Err(ERROR_ELEVATION_REQUIRED)) => shell(owner, &file, &args, true),
            Some(r) => r.map(Some),
            None => shell(owner, &file, &args, false),
        };
        r.map_err(|c| if c == ERROR_CANCELLED { Fail::No } else { Fail::Os(c) })?
    };
    let root = process.as_ref().map_or(0, |p| unsafe { GetProcessId(p.as_raw_handle()) });
    Ok(Running { root, file, before, _process: process })
}

/// How long the entry may stay after the last process ended: the installer service writes the registry a little later.
const GRACE: Duration = Duration::from_secs(3);

/// Waits until the program's entry is gone and its uninstaller has ended, or `told` says so.
pub fn wait(r: &Running, who: &Subject, told: impl Fn() -> bool) -> End {
    let folders: Vec<String> = who.places.iter().map(|p| p.path.clone()).collect();
    let mut tree = tree::Tree::new(r.root, &r.before);
    let mut quiet: Option<Instant> = None;
    loop {
        if told() {
            return End::Told;
        }
        let gone = !reg::exists(&who.entry, None);
        let alive = tree.step(&proc::parent_ids());
        let busy = if gone { alive.iter().any(|&p| tree::still_works(proc::exe_path(p).as_deref(), &r.file, &folders)) } else { !alive.is_empty() };
        if busy {
            quiet = None;
        } else if gone {
            return End::Gone;
        } else if r.root != 0 && quiet.get_or_insert_with(Instant::now).elapsed() > GRACE {
            return End::StillListed;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(uninstall: &str) -> Entry {
        Entry { hive: Hive::User, key: "rust-apps-none".into(), name: "Foo".into(), publisher: String::new(), version: String::new(), uninstall: uninstall.into(), date: String::new(), kb: 0, location: String::new(), display_icon: String::new(), hidden: false, msi: false, no_remove: false }
    }

    #[test]
    fn a_missing_uninstaller_is_told_apart() {
        assert_eq!(start(0, &entry("")).err(), Some(Fail::Missing(String::new())));
        assert_eq!(start(0, &entry(r#""C:\no such\u.exe" /S"#)).err(), Some(Fail::Missing(r"C:\no such\u.exe".into())));
        assert!(is_exe(r"C:\a.EXE") && !is_exe("a.bat") && !is_exe("é") && !is_exe(""));
    }

    #[test]
    fn the_user_can_say_it_is_done() {
        let r = Running { root: std::process::id(), file: String::new(), before: Default::default(), _process: None };
        assert_eq!(wait(&r, &Subject::default(), || true), End::Told);
    }
}
