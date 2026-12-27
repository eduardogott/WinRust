//! What the tool does to other programs' windows: on top, and see-through. What was done is written on the window itself
//! (a window property), so that it can be taken back, also by a later run when this one was ended by force.
use super::opacity::{self, Former};
use super::sys;
use crate::gui::*;
use std::cell::RefCell;
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, SetLastError};

const PINNED: &str = "WinRust.Pinned";
const FADED: &str = "WinRust.Faded";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    /// An administrator's window, and we are not.
    Denied,
    Hung,
    Gone,
    /// Draws its own transparency: leave it.
    Layered,
    /// Keeps itself on top: not ours to take away.
    OwnTop,
    Other(u32),
}

/// (window, its process): a handle can be used again by another window.
#[derive(Default)]
struct Ours {
    pinned: Vec<(isize, u32)>,
    faded: Vec<(isize, u32)>,
}

thread_local!(static OURS: RefCell<Ours> = RefCell::new(Ours::default()));

fn prop(h: HWND, name: &str) -> u64 {
    unsafe { GetPropW(h, w(name).as_ptr()) as usize as u64 }
}

fn mark(h: HWND, name: &str, v: u64) -> bool {
    unsafe { SetPropW(h, w(name).as_ptr(), v as usize as HANDLE) != 0 }
}

fn unmark(h: HWND, name: &str) {
    unsafe { RemovePropW(h, w(name).as_ptr()) };
}

fn failed() -> Fail {
    match unsafe { GetLastError() } {
        ERROR_ACCESS_DENIED => Fail::Denied,
        e => Fail::Other(e),
    }
}

fn usable(h: HWND) -> Result<(), Fail> {
    unsafe {
        if IsWindow(h) == 0 {
            return Err(Fail::Gone);
        }
        if IsHungAppWindow(h) != 0 {
            return Err(Fail::Hung); // a change of style would hang us with it
        }
    }
    Ok(())
}

fn ex_style(h: HWND) -> u32 {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 }
}

fn on_top(h: HWND, yes: bool) -> Result<(), Fail> {
    let after = if yes { HWND_TOPMOST } else { HWND_NOTOPMOST };
    if unsafe { SetWindowPos(h, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) } == 0 {
        return Err(failed());
    }
    Ok(())
}

/// The windows still here, out of those written down.
fn alive(list: &mut Vec<(isize, u32)>, name: &str) -> Vec<isize> {
    list.retain(|&(h, pid)| sys::pid_of(h as HWND) == pid && prop(h as HWND, name) != 0);
    list.iter().map(|p| p.0).collect()
}

pub fn pinned() -> Vec<isize> {
    let marked = OURS.with_borrow_mut(|o| alive(&mut o.pinned, PINNED));
    // something else may have taken it off the top: then it is not pinned any more
    let (on, off): (Vec<isize>, Vec<isize>) = marked.into_iter().partition(|&h| ex_style(h as HWND) & WS_EX_TOPMOST != 0);
    for h in off {
        unmark(h as HWND, PINNED);
        OURS.with_borrow_mut(|o| o.pinned.retain(|p| p.0 != h));
    }
    on
}

pub fn is_pinned(h: isize) -> bool {
    OURS.with_borrow(|o| o.pinned.iter().any(|p| p.0 == h))
}

/// Pins or unpins; true: it is pinned now.
pub fn toggle_pin(h: HWND) -> Result<bool, Fail> {
    usable(h)?;
    let key = (h as isize, sys::pid_of(h));
    if pinned().contains(&key.0) {
        unpin(h)?;
        return Ok(false);
    }
    if ex_style(h) & WS_EX_TOPMOST != 0 {
        return Err(Fail::OwnTop);
    }
    on_top(h, true)?;
    if !mark(h, PINNED, 1) {
        let e = failed();
        let _ = on_top(h, false); // without the mark it could never be taken back
        return Err(e);
    }
    OURS.with_borrow_mut(|o| o.pinned.push(key));
    Ok(true)
}

fn unpin(h: HWND) -> Result<(), Fail> {
    on_top(h, false)?;
    unmark(h, PINNED);
    OURS.with_borrow_mut(|o| o.pinned.retain(|p| p.0 != h as isize));
    Ok(())
}

/// How opaque the window is now, in percent.
pub fn opacity_of(h: HWND) -> u8 {
    let (mut key, mut alpha, mut flags) = (0, 255u8, 0);
    let layered = ex_style(h) & WS_EX_LAYERED != 0;
    if layered && unsafe { GetLayeredWindowAttributes(h, &mut key, &mut alpha, &mut flags) } != 0 && flags & LWA_ALPHA != 0 {
        opacity::percent(alpha)
    } else {
        opacity::FULL
    }
}

fn former(h: HWND) -> Result<Former, Fail> {
    if ex_style(h) & WS_EX_LAYERED == 0 {
        return Ok(Former { layered: false, flags: 0, alpha: 255, key: 0 });
    }
    let (mut key, mut alpha, mut flags) = (0, 0u8, 0);
    if unsafe { GetLayeredWindowAttributes(h, &mut key, &mut alpha, &mut flags) } == 0 {
        return Err(Fail::Layered);
    }
    Ok(Former { layered: true, flags: flags as u8, alpha, key })
}

fn set_ex(h: HWND, ex: u32) -> Result<(), Fail> {
    unsafe {
        SetLastError(0);
        if SetWindowLongPtrW(h, GWL_EXSTYLE, ex as i32 as isize) == 0 && GetLastError() != 0 {
            return Err(failed());
        }
    }
    Ok(())
}

/// 100: the window is put back as it was.
pub fn set_opacity(h: HWND, percent: u8) -> Result<(), Fail> {
    usable(h)?;
    let percent = percent.clamp(opacity::LEAST, opacity::FULL);
    let was = Former::decode(prop(h, FADED));
    if percent == opacity::FULL {
        return match was {
            Some(f) => restore(h, f),
            None => Ok(()),
        };
    }
    let f = match was {
        Some(f) => f,
        None => former(h)?,
    };
    if was.is_none() && !mark(h, FADED, f.encode()) {
        return Err(failed());
    }
    let done = set_ex(h, ex_style(h) | WS_EX_LAYERED).and_then(|()| {
        let flags = f.flags as u32 & LWA_COLORKEY | LWA_ALPHA;
        if unsafe { SetLayeredWindowAttributes(h, f.key, opacity::alpha(percent), flags) } == 0 {
            return Err(failed());
        }
        Ok(())
    });
    match done {
        Ok(()) => {
            let key = (h as isize, sys::pid_of(h));
            OURS.with_borrow_mut(|o| {
                if !o.faded.contains(&key) {
                    o.faded.push(key);
                }
            });
        }
        Err(_) if was.is_none() => {
            if !f.layered {
                let _ = set_ex(h, ex_style(h) & !WS_EX_LAYERED); // layered and never given an alpha, it would not show
            }
            unmark(h, FADED);
        }
        Err(_) => {}
    }
    done
}

fn restore(h: HWND, f: Former) -> Result<(), Fail> {
    if f.layered {
        if unsafe { SetLayeredWindowAttributes(h, f.key, f.alpha, f.flags as u32) } == 0 {
            return Err(failed());
        }
    } else {
        set_ex(h, ex_style(h) & !WS_EX_LAYERED)?;
        unsafe {
            use windows_sys::Win32::Graphics::Gdi::*;
            RedrawWindow(h, std::ptr::null(), std::ptr::null_mut(), RDW_ERASE | RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
        }
    }
    unmark(h, FADED);
    OURS.with_borrow_mut(|o| o.faded.retain(|p| p.0 != h as isize));
    Ok(())
}

/// Takes over what an earlier run left on windows that are still open.
pub fn adopt() {
    for h in sys::all() {
        let hwnd = h as HWND;
        let key = (h, sys::pid_of(hwnd));
        OURS.with_borrow_mut(|o| {
            if prop(hwnd, PINNED) != 0 && !o.pinned.contains(&key) {
                o.pinned.push(key);
            }
            if Former::decode(prop(hwnd, FADED)).is_some() && !o.faded.contains(&key) {
                o.faded.push(key);
            }
        });
    }
}

/// When the tool ends: everything it changed is as before.
pub fn restore_all() {
    for h in pinned() {
        if usable(h as HWND).is_ok() {
            let _ = unpin(h as HWND);
        }
    }
    let faded = OURS.with_borrow_mut(|o| alive(&mut o.faded, FADED));
    for h in faded {
        let hwnd = h as HWND;
        if let (Ok(()), Some(f)) = (usable(hwnd), Former::decode(prop(hwnd, FADED))) {
            let _ = restore(hwnd, f);
        }
    }
}
