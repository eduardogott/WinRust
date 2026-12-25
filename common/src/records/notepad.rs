//! The session of WinRust Notepad: its open tabs, with text that was never saved to a file. Notepad has its own switch (File >
//! restore the session) in the same folder; Settings turns that one.
use super::Outcome;
use std::{io, path::PathBuf};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, PostMessageW, WM_APP};

pub const ID: &str = "notepad";
pub(super) const DIR: &str = r"WinRust\notepad-session";
/// This file is there while the session is off.
pub const OFF: &str = "disabled.txt";
pub const CLASS: &str = "wintools-notepad";
/// Tells an open Notepad that the switch was turned (wParam: on).
pub const WM_SYNC: u32 = WM_APP + 22;

fn marker() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(DIR).join(OFF))
}

pub(super) fn on() -> bool {
    marker().is_none_or(|f| !f.exists())
}

fn windows() -> Vec<windows_sys::Win32::Foundation::HWND> {
    let class: Vec<u16> = CLASS.encode_utf16().chain([0]).collect();
    let (mut out, mut w) = (vec![], std::ptr::null_mut());
    loop {
        w = unsafe { FindWindowExW(std::ptr::null_mut(), w, class.as_ptr(), std::ptr::null()) };
        if w.is_null() || out.len() > 100 {
            return out;
        }
        out.push(w);
    }
}

/// It holds its tabs in memory and writes them again.
pub fn open() -> bool {
    !windows().is_empty()
}

pub(super) fn set_on(on: bool) -> Result<Outcome, String> {
    let f = marker().ok_or("LOCALAPPDATA")?;
    let r = if on {
        std::fs::remove_file(&f).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
    } else {
        crate::style::write_atomic_bytes(&f, b"0")
    };
    r.map_err(|e| format!("{}: {e}", f.display()))?;
    let open = windows();
    for w in &open {
        unsafe { PostMessageW(*w, WM_SYNC, usize::from(on), 0) };
    }
    if on {
        return Ok(Outcome::default());
    }
    // an open Notepad writes nothing more with the marker there (it asks about unsaved tabs when it closes), but it may be
    // in the middle of a save right now
    let mut out = super::wipe(ID);
    if !open.is_empty() {
        std::thread::sleep(std::time::Duration::from_millis(500));
        out.join(super::wipe(ID));
    }
    Ok(out)
}
