//! Where the variables and the hosts file are, reading them and writing them. Tests point `Sources` elsewhere.
use super::vars::{Change, Var};
use crate::gui::*;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use windows_sys::Win32::{
    Storage::FileSystem::{REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW},
    System::{Registry::*, SystemInformation::GetSystemDirectoryW},
};

#[derive(Clone, Debug)]
pub struct Sources {
    pub user: String,
    pub system: String,
    pub hosts: PathBuf,
}

impl Sources {
    /// The folder comes from Windows itself, not from a variable somebody may have set.
    pub fn real() -> Sources {
        let mut b = [0u16; 300];
        let n = unsafe { GetSystemDirectoryW(b.as_mut_ptr(), b.len() as u32) } as usize;
        let system32 = if n == 0 || n >= b.len() { r"C:\Windows\System32".into() } else { String::from_utf16_lossy(&b[..n]) };
        Sources {
            user: r"HKCU\Environment".into(),
            system: r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment".into(),
            hosts: Path::new(&system32).join(r"drivers\etc\hosts"),
        }
    }
}

pub fn read_vars(key: &str) -> Vec<Var> {
    let mut v: Vec<Var> = winrust_common::reg::values(key).into_iter().filter(|x| !x.0.is_empty()).map(|(name, ty, data)| Var { name, ty, data }).collect();
    v.sort_by_key(|v| v.name.to_uppercase());
    v
}

pub fn write_vars(key: &str, changes: &[Change]) -> io::Result<()> {
    if changes.is_empty() {
        return Ok(());
    }
    let (root, sub) = match key.split_once('\\') {
        Some(("HKCU", s)) => (HKEY_CURRENT_USER, s),
        Some(("HKLM", s)) => (HKEY_LOCAL_MACHINE, s),
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let fail = |code: u32| io::Error::from_raw_os_error(code as i32);
    let mut k = std::ptr::null_mut();
    let rc = unsafe { RegCreateKeyExW(root, w(sub).as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut k, std::ptr::null_mut()) };
    if rc != 0 {
        return Err(fail(rc));
    }
    let mut result = Ok(());
    for c in changes {
        let name = w(&c.name);
        let rc = match &c.new {
            Some((ty, data)) => unsafe { RegSetValueExW(k, name.as_ptr(), 0, *ty, data.as_ptr(), data.len() as u32) },
            None => unsafe { RegDeleteValueW(k, name.as_ptr()) },
        };
        if rc != 0 {
            result = Err(fail(rc));
            break;
        }
    }
    unsafe { RegCloseKey(k) };
    result
}

/// Running programs (Explorer above all) read the variables again. Off this thread: a hung window must not hang ours.
pub fn announce() {
    let sending = std::thread::spawn(|| {
        let what = w("Environment");
        let mut r = 0usize;
        unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, what.as_ptr() as isize, SMTO_ABORTIFHUNG, 5000, &mut r) };
    });
    SENDING.lock().unwrap_or_else(|e| e.into_inner()).push(sending);
}

static SENDING: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());

/// Before the program ends: an announcement cut off reaches only some windows.
pub fn announced() {
    let all = std::mem::take(&mut *SENDING.lock().unwrap_or_else(|e| e.into_inner()));
    all.into_iter().for_each(|t| _ = t.join());
}

/// A missing file is an empty one; an unreadable or absurdly large one is an error, never "empty".
pub fn read_hosts(path: &Path) -> io::Result<Vec<u8>> {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let mut bytes = vec![];
    file.take(super::hosts::MOST_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > super::hosts::MOST_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "> 32 MB"));
    }
    Ok(bytes)
}

/// Written beside the file and put in its place, which keeps its rights and attributes. A read-only file is refused.
pub fn write_hosts(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let existing = std::fs::metadata(path).ok();
    if existing.as_ref().is_some_and(|m| m.permissions().readonly()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".winrust-new");
    let new = PathBuf::from(name);
    let done = std::fs::write(&new, bytes).and_then(|()| {
        if existing.is_none() {
            return std::fs::rename(&new, path);
        }
        let (to, from) = (w(&path.to_string_lossy()), w(&new.to_string_lossy()));
        let ok = unsafe { ReplaceFileW(to.as_ptr(), from.as_ptr(), std::ptr::null(), REPLACEFILE_IGNORE_MERGE_ERRORS, std::ptr::null(), std::ptr::null()) };
        if ok != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    done
}
