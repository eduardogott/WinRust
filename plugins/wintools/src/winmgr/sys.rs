//! What Windows says about the open windows.
use super::rules::{self, Facts};
use crate::gui::*;
use windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Win {
    pub h: isize,
    pub pid: u32,
    pub title: String,
    pub class: String,
    pub exe: String,
}

impl Win {
    pub fn hwnd(&self) -> HWND {
        self.h as HWND
    }

    /// The program's file name, or "" when Windows does not tell.
    pub fn program(&self) -> &str {
        rules::file_name(&self.exe)
    }
}

pub fn pid_of(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    pid
}

pub fn class_of(h: HWND) -> String {
    let mut b = [0u16; 256];
    unsafe { GetClassNameW(h, b.as_mut_ptr(), 256) };
    from_w(&b)
}

/// On another virtual desktop, or a Store app's hidden twin.
pub fn cloaked(h: HWND) -> bool {
    let mut v = 0u32;
    let ok = unsafe { DwmGetWindowAttribute(h, 14, (&mut v as *mut u32).cast(), 4) } >= 0; // DWMWA_CLOAKED
    ok && v != 0
}

/// What is seen of a window: without the invisible borders Windows 10 adds.
pub fn visible_bounds(h: HWND) -> RECT {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    let size = size_of::<RECT>() as u32;
    if unsafe { DwmGetWindowAttribute(h, 9, (&mut r as *mut RECT).cast(), size) } < 0 { // DWMWA_EXTENDED_FRAME_BOUNDS
        unsafe { GetWindowRect(h, &mut r) };
    }
    r
}

/// The window, when the tool may touch it. `own`: this process.
pub fn ordinary(h: HWND, own: u32) -> Option<Win> {
    if h.is_null() || unsafe { IsWindowVisible(h) } == 0 {
        return None;
    }
    let pid = pid_of(h);
    let class = class_of(h);
    let exe = winrust_common::proc::exe_path(pid).unwrap_or_default();
    let facts = Facts {
        visible: true,
        cloaked: cloaked(h),
        own: pid == own,
        owned: unsafe { !GetWindow(h, GW_OWNER).is_null() },
        titled: unsafe { GetWindowTextLengthW(h) > 0 },
        style: unsafe { GetWindowLongW(h, GWL_STYLE) } as u32,
        ex: unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32,
        class: &class,
        exe: &exe,
    };
    if !rules::ordinary(facts) {
        return None;
    }
    let mut b = [0u16; 512];
    // InternalGetWindowText asks the window manager, so a hung program does not hang us
    unsafe { InternalGetWindowText(h, b.as_mut_ptr(), 512) };
    Some(Win { h: h as isize, pid, title: from_w(&b), class, exe })
}

/// The ordinary windows, the frontmost first.
pub fn list(own: u32) -> Vec<Win> {
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> i32 {
        unsafe { (*(lp as *mut Vec<isize>)).push(h as isize) };
        1
    }
    let mut all: Vec<isize> = vec![];
    unsafe { EnumWindows(Some(each), &mut all as *mut _ as isize) };
    all.into_iter().filter_map(|h| ordinary(h as HWND, own)).take(super::format::MOST_WINDOWS).collect()
}

/// Every top-level window, to find what an earlier run of the tool left marked.
pub fn all() -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> i32 {
        unsafe { (*(lp as *mut Vec<isize>)).push(h as isize) };
        1
    }
    let mut all: Vec<isize> = vec![];
    unsafe { EnumWindows(Some(each), &mut all as *mut _ as isize) };
    all
}

/// The window's small icon, the program's, or the plain one. Never waits long for a busy program.
pub fn icon(h: HWND) -> HICON {
    for kind in [2 /* ICON_SMALL2 */, ICON_SMALL, ICON_BIG] {
        let mut icon = 0usize;
        unsafe { SendMessageTimeoutW(h, WM_GETICON, kind as usize, 0, SMTO_ABORTIFHUNG, 50, &mut icon) };
        if icon != 0 {
            return icon as HICON;
        }
    }
    for index in [GCLP_HICONSM, GCLP_HICON] {
        let icon = unsafe { GetClassLongPtrW(h, index) };
        if icon != 0 {
            return icon as HICON;
        }
    }
    unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION) }
}
