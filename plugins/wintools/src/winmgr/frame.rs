//! The thin accent frame around a pinned window: a click-through window of our own that lies just above it.
use super::sys;
use crate::gui::*;
use std::cell::RefCell;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::HiDpi::GetDpiForWindow,
};
use winrust_common::style::pal;

const CLASS: &str = "wintools-windows-frame";

struct Frame {
    target: isize,
    own: isize,
    /// What it was last placed and painted for.
    at: (i32, i32, i32, i32, u32),
}

thread_local!(static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) });

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_ERASEBKGND => unsafe {
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(h, &mut r);
            let b = CreateSolidBrush(pal().accent);
            FillRect(wp as HDC, &r, b);
            DeleteObject(b);
            1
        },
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

fn make() -> HWND {
    unsafe {
        let class = w(CLASS);
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
        RegisterClassW(&wc); // fails harmlessly the second time
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let h = CreateWindowExW(ex, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());
        SetLayeredWindowAttributes(h, 0, 255, LWA_ALPHA);
        h
    }
}

/// The frame's window keeps only a border of `t` pixels.
fn hollow(h: HWND, width: i32, height: i32, t: i32) {
    unsafe {
        let outer = CreateRectRgn(0, 0, width, height);
        let inner = CreateRectRgn(t, t, width - t, height - t);
        CombineRgn(outer, outer, inner, RGN_DIFF);
        DeleteObject(inner);
        SetWindowRgn(h, outer, 1); // the window owns the region now
    }
}

fn follow(f: &mut Frame) {
    let (target, own) = (f.target as HWND, f.own as HWND);
    let shown = unsafe { IsWindowVisible(target) != 0 && IsIconic(target) == 0 } && !sys::cloaked(target);
    if !shown {
        unsafe { ShowWindow(own, SW_HIDE) };
        f.at = Default::default();
        return;
    }
    let r = sys::visible_bounds(target);
    let at = (r.left, r.top, r.right - r.left, r.bottom - r.top, pal().accent);
    // just above its window, under whatever else is on top of that one
    let mut above = unsafe { GetWindow(target, GW_HWNDPREV) };
    let placed = above == own && at == f.at && unsafe { IsWindowVisible(own) } != 0;
    if placed {
        return;
    }
    if above == own {
        above = unsafe { GetWindow(own, GW_HWNDPREV) };
    }
    let after = if above.is_null() { HWND_TOPMOST } else { above };
    unsafe { SetWindowPos(own, after, at.0, at.1, at.2, at.3, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    if at != f.at {
        let t = (3 * unsafe { GetDpiForWindow(target) }.max(96) / 96) as i32;
        hollow(own, at.2, at.3, t);
        unsafe { InvalidateRect(own, std::ptr::null(), 1) };
        f.at = at;
    }
}

/// One frame for each of `targets`, none for others. An empty list takes them all away.
pub fn sync(targets: &[isize]) {
    let _dpi = super::DpiAware::new();
    // taken out while Windows is called: a call may bring us back here
    let mut frames = FRAMES.take();
    frames.retain(|f| {
        let keep = targets.contains(&f.target) && unsafe { IsWindow(f.own as HWND) } != 0;
        if !keep {
            unsafe { DestroyWindow(f.own as HWND) };
        }
        keep
    });
    for &target in targets {
        if !frames.iter().any(|f| f.target == target) {
            frames.push(Frame { target, own: make() as isize, at: Default::default() });
        }
    }
    frames.iter_mut().for_each(follow);
    FRAMES.with_borrow_mut(|f| f.append(&mut frames));
}

pub fn any() -> bool {
    FRAMES.with_borrow(|f| !f.is_empty())
}

pub fn watched(h: isize) -> bool {
    FRAMES.with(|f| f.try_borrow().is_ok_and(|f| f.iter().any(|x| x.target == h)))
}

#[cfg(test)]
pub fn windows() -> Vec<(isize, isize)> {
    FRAMES.with_borrow(|f| f.iter().map(|x| (x.target, x.own)).collect())
}
