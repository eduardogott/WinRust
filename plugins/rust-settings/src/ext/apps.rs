//! The Apps page's list of installed programs (read by `winrust_common::programs`) and uninstallation.

use crate::sys::wide;
use std::{ptr::null, sync::Mutex};
use windows_sys::Win32::Foundation::*;
use winrust_common::programs::{entries, split_uninstall_cmd};

pub struct App {
    pub name: String,
    pub search_name: String,
    pub version: String,
    pub uninstall: String,
    pub date: String, // "YYYYMMDD", empty when the program did not say
    pub kb: u32,
    /// InstallLocation as registered (may hold %VARS% or quotes); measured in a thread when EstimatedSize is missing.
    pub location: String,
    /// (file, index) of the program's icon, as Windows' own list finds it; None: the generic program icon.
    pub icon: Option<(String, i32)>,
}

/// The programs of the classic list (HKLM 64/32-bit and HKCU), by name; components and updates are left out.
pub(super) fn programs() -> Vec<App> {
    let mut out: Vec<App> = vec![];
    for e in entries() {
        if !e.hidden && !e.name.is_empty() && !e.uninstall.is_empty() && !out.iter().any(|a| a.name == e.name) {
            out.push(App { icon: e.icon(), search_name: e.name.to_lowercase(), name: e.name, version: e.version, uninstall: e.uninstall, date: e.date, kb: e.kb, location: e.location });
        }
    }
    out.sort_by(|a, b| a.search_name.cmp(&b.search_name));
    out
}

/// The number of the last read and its list, until the page takes it.
pub(super) type Read = (u32, Option<Vec<App>>);
static READ: Mutex<Read> = Mutex::new((0, None));

pub(super) fn begin_read(read: &Mutex<Read>) -> u32 {
    let mut r = read.lock().unwrap();
    *r = (r.0.wrapping_add(1), None);
    r.0
}

/// Keeps `list` unless the page was opened again since read `n` began.
pub(super) fn finish_read(read: &Mutex<Read>, n: u32, list: Vec<App>) -> bool {
    let mut r = read.lock().unwrap();
    let last = r.0 == n;
    if last { r.1 = Some(list); }
    last
}

/// Reads the programs in a thread: hundreds of registry keys and a look at every icon's file would hold up the window (#2183).
pub fn read_programs(done: impl FnOnce() + Send + 'static) {
    let n = begin_read(&READ);
    std::thread::spawn(move || {
        if finish_read(&READ, n, programs()) {
            done();
        }
    });
}

/// The list `read_programs` has read, once.
pub fn take_programs() -> Option<Vec<App>> {
    READ.lock().unwrap().1.take()
}

/// Starts a program's own uninstaller (the command line it registered, as Windows' own list does).
pub fn uninstall(cmd: &str) -> bool {
    use windows_sys::Win32::{
        Foundation::{ERROR_ELEVATION_REQUIRED, GetLastError},
        System::Threading::*,
        UI::{
            Shell::{SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW, ShellExecuteExW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };
    unsafe {
        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = size_of::<STARTUPINFOW>() as u32;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let mut line = wide(cmd);
        if CreateProcessW(null(), line.as_mut_ptr(), null(), null(), 0, 0, null(), null(), &si, &mut pi) == 0 {
            if GetLastError() == ERROR_ELEVATION_REQUIRED {
                let (exe, args) = split_uninstall_cmd(cmd);
                if !exe.is_empty() {
                    let verb = wide("runas");
                    let file = wide(&exe);
                    let params = wide(&args);
                    let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
                    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
                    sei.fMask = SEE_MASK_FLAG_NO_UI;
                    sei.lpVerb = verb.as_ptr();
                    sei.lpFile = file.as_ptr();
                    sei.lpParameters = if args.is_empty() { null() } else { params.as_ptr() };
                    sei.nShow = SW_SHOWNORMAL;
                    return ShellExecuteExW(&mut sei) != 0;
                }
            }
            return false;
        }
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
        true
    }
}
