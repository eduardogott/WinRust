//! Text to the clipboard.
use std::ptr::copy_nonoverlapping;
use winrust_gui::gui::{GlobalFree, HWND, w};
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

const CF_UNICODETEXT: u32 = 13;

/// false: another program held the clipboard for too long, or there is no memory.
pub fn set(owner: HWND, text: &str) -> bool {
    let wide = w(text);
    unsafe {
        // clipboard managers open it for a moment after every change: Shift+click after Shift+click meets them
        let open = (0..10).any(|i| {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            OpenClipboard(owner) != 0
        });
        if !open {
            return false;
        }
        EmptyClipboard();
        let g = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        let p = if g.is_null() { std::ptr::null_mut() } else { GlobalLock(g) as *mut u16 };
        let mut ok = false;
        if !p.is_null() {
            copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            GlobalUnlock(g);
            ok = !SetClipboardData(CF_UNICODETEXT, g).is_null(); // from here on the memory is the clipboard's
        }
        if !ok && !g.is_null() {
            GlobalFree(g);
        }
        CloseClipboard();
        ok
    }
}
