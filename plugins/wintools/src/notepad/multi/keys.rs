//! What the control is told while there are several cursors, and the keys that make them.
use super::ranges::{Edit, Motion};
use super::*;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows_sys::Win32::UI::Shell::DefSubclassProc;

const CF_UNICODETEXT: u32 = 13;

thread_local! {
    /// The first half of a character beyond the basic plane, until the second comes.
    static HALF: Cell<u16> = const { Cell::new(0) };
    /// Alt was used for a click: letting it go opens no menu.
    static ALT_CLICK: Cell<bool> = const { Cell::new(false) };
    /// A key was done here: the control character that follows it is not for the control, also when one cursor is left.
    static DONE: Cell<bool> = const { Cell::new(false) };
}

fn down(key: u16) -> bool {
    unsafe { GetKeyState(key.into()) < 0 }
}

fn copy(e: HWND) -> bool {
    let Some(set) = current(e) else { return false };
    let mut s = ranges::copied(&raw(e), &set);
    if s.is_empty() {
        return false;
    }
    s.push(0);
    unsafe {
        let m = GlobalAlloc(GMEM_MOVEABLE, s.len() * 2);
        let to = GlobalLock(m).cast::<u16>();
        if to.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(s.as_ptr(), to, s.len());
        GlobalUnlock(m);
        let mut kept = false;
        if OpenClipboard(e) != 0 {
            EmptyClipboard();
            kept = !SetClipboardData(CF_UNICODETEXT, m).is_null();
            CloseClipboard();
        }
        if !kept {
            GlobalFree(m);
        }
        kept
    }
}

fn clipboard(e: HWND) -> Option<Vec<u16>> {
    unsafe {
        if OpenClipboard(e) == 0 {
            return None;
        }
        let m = GetClipboardData(CF_UNICODETEXT);
        let from = if m.is_null() { std::ptr::null() } else { GlobalLock(m).cast::<u16>().cast_const() };
        // another program filled it: no more than its memory holds, and no more than is sensible
        let s = (!from.is_null()).then(|| std::slice::from_raw_parts(from, (GlobalSize(m) / 2).min(8 << 20)).to_vec());
        if !from.is_null() {
            GlobalUnlock(m);
        }
        CloseClipboard();
        s
    }
}

fn paste(e: HWND) {
    let Some(set) = current(e) else { return };
    if let Some(clip) = clipboard(e) {
        edit_all(e, &ranges::pasted(&clip, set.list.len()));
    }
}

/// Cuts nothing that could not be put on the clipboard.
fn cut(e: HWND) {
    if copy(e) {
        edit_all(e, &Edit::Delete { word: false });
    }
}

fn walk(e: HWND, m: Motion) {
    let Some(set) = current(e) else { return };
    let text = raw(e);
    keep(e, ranges::motion(&text, &set, &Visual { e, text: &text }, m, down(VK_CONTROL), down(VK_SHIFT)));
}

/// true: the key is done with.
fn key(e: HWND, k: u16) -> bool {
    let (ctrl, shift, alt) = (down(VK_CONTROL), down(VK_SHIFT), down(VK_MENU));
    if ctrl && alt && matches!(k, VK_UP | VK_DOWN) {
        add_vertical(e, k == VK_UP);
        return true;
    }
    if ctrl && !alt {
        if k == u16::from(b'D') && !shift {
            add_next(e);
            return true;
        }
        if k == u16::from(b'L') && shift {
            select_all_matches(e);
            return true;
        }
    }
    if !active(e) {
        if k == VK_ESCAPE && super::super::find::is_open() {
            super::super::find::close();
            return true;
        }
        return false;
    }
    let motion = match k {
        VK_LEFT => Some(Motion::Left),
        VK_RIGHT => Some(Motion::Right),
        VK_UP => Some(Motion::Up),
        VK_DOWN => Some(Motion::Down),
        VK_HOME if !ctrl => Some(Motion::Home),
        VK_END if !ctrl => Some(Motion::End),
        _ => None,
    };
    if let Some(m) = motion {
        walk(e, m);
        return true;
    }
    match k {
        // the control does these on the key itself, not on the character that follows
        VK_BACK => edit_all(e, &Edit::Backspace { word: ctrl }),
        VK_RETURN => edit_all(e, &Edit::Type(vec![13])),
        VK_TAB if !ctrl => edit_all(e, &Edit::Type(vec![9])),
        VK_ESCAPE => single(e),
        VK_DELETE if shift => cut(e),
        VK_DELETE => edit_all(e, &Edit::Delete { word: ctrl }),
        VK_INSERT if ctrl => {
            copy(e);
        }
        VK_INSERT if shift => paste(e),
        VK_C if ctrl && !alt => {
            copy(e);
        }
        VK_X if ctrl && !alt => cut(e),
        VK_V if ctrl && !alt => paste(e),
        // these go to the control, which knows only its own caret
        VK_HOME | VK_END | VK_PRIOR | VK_NEXT => {
            drop_others(e);
            return false;
        }
        VK_Z | VK_Y if ctrl && !alt => {
            drop_others(e);
            return false;
        }
        _ => return false,
    }
    true
}

fn typed(e: HWND, c: u16) {
    if (0xD800..0xDC00).contains(&c) {
        return HALF.set(c);
    }
    let half = HALF.replace(0);
    let s = match c {
        // Backspace, Tab and Enter were done with their keys; 127 is Ctrl+Backspace
        0..32 | 127 => return,
        0xDC00..0xE000 if half != 0 => vec![half, c],
        _ => vec![c],
    };
    edit_all(e, &Edit::Type(s));
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    let on = active(h);
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let done = key(h, wp as u16);
            DONE.set(done);
            if done {
                return 0;
            }
        }
        WM_CHAR if DONE.replace(false) && (wp < 32 || wp == 127) => return 0,
        // the letters of Ctrl+D and Ctrl+Shift+L
        WM_CHAR if matches!(wp, 4 | 12) && down(VK_CONTROL) => return 0,
        WM_CHAR if on => {
            typed(h, wp as u16);
            return 0;
        }
        WM_PASTE if on => {
            paste(h);
            return 0;
        }
        WM_COPY if on => {
            copy(h);
            return 0;
        }
        WM_CUT if on => {
            cut(h);
            return 0;
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if down(VK_MENU) && !down(VK_CONTROL) => {
            unsafe { SetFocus(h) };
            toggle_at(h, i32::from(lp as i16), i32::from((lp >> 16) as i16));
            ALT_CLICK.set(true);
            return 0;
        }
        WM_SYSKEYUP if wp as u16 == VK_MENU && ALT_CLICK.replace(false) => return 0,
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_IME_STARTCOMPOSITION if on => drop_others(h),
        EM_UNDO | EM_REDO | EM_SETSEL | EM_EXSETSEL if on && !OWN.get() => drop_others(h),
        WM_NCDESTROY => drop_others(h),
        WM_PAINT if on => return super::paint::over(h, wp, lp),
        _ => {}
    }
    let r = unsafe { DefSubclassProc(h, msg, wp, lp) };
    // the control also paints outside WM_PAINT; all is made anew after what moves the text
    if on && matches!(msg, WM_VSCROLL | WM_HSCROLL | WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_SIZE | WM_SETFOCUS | WM_KILLFOCUS) {
        unsafe { InvalidateRect(h, std::ptr::null(), 0) };
    }
    r
}
