//! Carries a job out, checking first that nothing changed meanwhile: directly, or in an elevated copy of ourselves,
//! `wintools env --apply <file> <sha-256 of the file>`. The command line cannot be changed once the copy starts, so the
//! file it names cannot be swapped for another.
use super::hosts::Hosts;
use super::job::Job;
use super::store::{self, Sources};
use super::vars;
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError, HWND},
    System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
    UI::{Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW}, WindowsAndMessaging::SW_HIDE},
};
use winrust_common::store::sha256_hex;
use winrust_gui::gui::w;

pub const VERB: &str = "--apply";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Somebody else changed it since it was loaded.
    Changed,
    /// The job is not one this tool writes.
    Refused,
    Cancelled,
    Code(u32),
}

// exit codes besides 0 and the codes of Windows (bit 29 is reserved for programs)
const CHANGED: u32 = 0xE000_0001;
const REFUSED: u32 = 0xE000_0002;

fn code(e: std::io::Error) -> Failure {
    Failure::Code(e.raw_os_error().unwrap_or(1).max(1) as u32)
}

pub fn hash(bytes: &[u8]) -> [u8; 32] {
    let hex = sha256_hex(bytes);
    std::array::from_fn(|i| hex.get(i * 2..i * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0))
}

/// `key`: whose variables the job's changes are. Everything is checked before anything is written.
pub fn execute(job: &Job, key: &str, sources: &Sources) -> Result<(), Failure> {
    if !vars::untouched(&store::read_vars(key), &job.changes) {
        return Err(Failure::Changed);
    }
    if let Some((was, new)) = &job.hosts {
        let now = store::read_hosts(&sources.hosts).map_err(code)?;
        if hash(&now) != *was {
            return Err(Failure::Changed);
        }
        if !Hosts::acceptable(&now, new) {
            return Err(Failure::Refused);
        }
    }
    // the file first: it is the one that can be refused (read-only, an antivirus)
    if let Some((_, new)) = &job.hosts {
        store::write_hosts(&sources.hosts, new).map_err(code)?;
    }
    store::write_vars(key, &job.changes).map_err(code)
}

fn read_job(file: &str, sum: &str) -> Option<Job> {
    use std::io::Read;
    let mut bytes = vec![];
    std::fs::File::open(file).ok()?.take(super::job::MOST_BYTES as u64 + 1).read_to_end(&mut bytes).ok()?;
    (sha256_hex(&bytes) == sum).then(|| Job::from_bytes(&bytes)).flatten()
}

/// The elevated copy: the system's variables and the real hosts file only, no window, the result as the exit code.
pub fn serve(args: &[String]) -> u32 {
    let [file, sum] = args else { return REFUSED };
    let Some(job) = read_job(file, sum) else { return REFUSED };
    let sources = Sources::real();
    match execute(&job, &sources.system, &sources) {
        Ok(()) => 0,
        Err(Failure::Changed) => CHANGED,
        Err(Failure::Code(c)) => c,
        Err(_) => REFUSED,
    }
}

fn outcome(code: u32) -> Result<(), Failure> {
    match code {
        0 => Ok(()),
        CHANGED => Err(Failure::Changed),
        REFUSED => Err(Failure::Refused),
        c => Err(Failure::Code(c)),
    }
}

/// Starts the elevated copy and waits for it (not on the window's thread).
pub fn ask(owner: isize, job: &Job) -> Result<(), Failure> {
    let bytes = job.to_bytes();
    let file = std::env::temp_dir().join(format!("winrust-env-{}.job", std::process::id()));
    std::fs::write(&file, &bytes).map_err(code)?;
    let exe = std::env::current_exe().map_err(code)?;
    let args = format!("env {VERB} \"{}\" {}", file.display(), sha256_hex(&bytes));
    let result = run(owner as HWND, &exe.to_string_lossy(), &args);
    let _ = std::fs::remove_file(&file);
    result
}

fn run(owner: HWND, exe: &str, args: &str) -> Result<(), Failure> {
    let (verb, exe, args) = (w("runas"), w(exe), w(args));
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
            return Err(Failure::Code(1));
        }
        let mut code = 1;
        WaitForSingleObject(sei.hProcess, INFINITE);
        GetExitCodeProcess(sei.hProcess, &mut code);
        CloseHandle(sei.hProcess);
        outcome(code)
    }
}

#[cfg(test)]
#[path = "apply_tests.rs"]
pub(super) mod tests;
