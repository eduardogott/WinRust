//! One window per session: a second start brings the first to the front and may name an entry to show.
use std::{ptr::{null, null_mut}, thread::sleep, time::Duration};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError},
    System::{DataExchange::COPYDATASTRUCT, Threading::CreateMutexW},
};
use winrust_gui::gui::*;

pub const CLASS: &str = "winrust-startup";
const TAG: usize = 0x5753_5550;

/// True: another window is there and was called. `replace`: that one is just closing to make room for this copy.
pub fn taken(id: Option<&str>, replace: bool) -> bool {
    for _ in 0..30 {
        unsafe {
            // kept until the program ends. No handle at all: it belongs to a copy that runs as administrator
            let mutex = CreateMutexW(null(), 0, w(r"Local\WinRustStartup").as_ptr());
            if !mutex.is_null() && GetLastError() != ERROR_ALREADY_EXISTS {
                return false;
            }
            if !mutex.is_null() {
                CloseHandle(mutex);
            }
        }
        // the first one may still be starting, or ending
        let h = unsafe { FindWindowW(w(CLASS).as_ptr(), null()) };
        if !h.is_null() && !replace {
            call(h, id);
            return true;
        }
        sleep(Duration::from_millis(100));
    }
    false
}

fn call(h: HWND, id: Option<&str>) {
    let id = id.unwrap_or("").as_bytes();
    let data = COPYDATASTRUCT { dwData: TAG, cbData: id.len() as u32, lpData: id.as_ptr() as *mut _ };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        AllowSetForegroundWindow(pid);
        SendMessageTimeoutW(h, WM_COPYDATA, 0, &data as *const _ as isize, SMTO_ABORTIFHUNG, 3000, null_mut());
    }
}

/// The window's side: takes the message also from a program with fewer rights.
pub fn listen(h: HWND) {
    unsafe { ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, null_mut()) };
}

/// WM_COPYDATA. Some: a call to the front, with the id of an entry when there is a valid one. Any program can send this.
pub unsafe fn called(lp: LPARAM) -> Option<Option<String>> {
    let c = unsafe { (lp as *const COPYDATASTRUCT).as_ref() }.filter(|c| c.dwData == TAG)?;
    if c.cbData == 0 || c.cbData > 64 || c.lpData.is_null() {
        return Some(None);
    }
    let id = unsafe { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
    Some(std::str::from_utf8(id).ok().filter(|id| crate::entry::valid_id(id)).map(str::to_string))
}
