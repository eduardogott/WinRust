//! The search over all pages: a box above the tree; what is found stands in the tree until the box is empty again.
use super::{SEARCH_BOX, tree};
use crate::{edit, later, state::*, texts};
use notes_core::store::{Page, search};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use winrust_gui::gui::*;

pub const TIMER: usize = 4;
const MOST: usize = 300;

/// The search that counts; an older one ends itself.
static NOW: AtomicUsize = AtomicUsize::new(0);
thread_local!(static ON: Cell<bool> = const { Cell::new(false) });

pub fn on() -> bool {
    ON.get()
}

pub fn make(h: HWND) -> HWND {
    let e = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, SEARCH_BOX);
    unsafe {
        SendMessageW(e, EM_SETCUEBANNER, 1, w(texts::search_hint()).as_ptr() as isize);
        SetWindowSubclass(e, Some(proc), 1, 0);
    }
    e
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match msg {
        WM_KEYDOWN => match wp as u16 {
            VK_ESCAPE => {
                set_text(h, "");
                begin();
                unsafe { SetFocus(sheet_h()) };
                return 0;
            }
            VK_DOWN | VK_RETURN | VK_TAB => {
                unsafe { SetFocus(with(|a| a.tree).unwrap_or(0) as HWND) };
                return 0;
            }
            k => if let Some(c) = edit::keys::shortcut(k).filter(|c| [crate::names::NEW, crate::names::SEARCH, crate::names::EXIT, crate::names::CONTENTS].contains(c)) {
                crate::commands::command(c);
                return 0;
            },
        },
        WM_CHAR if matches!(wp, 9 | 13 | 27) => return 0, // no sound
        _ => {}
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

pub fn typed() {
    unsafe { SetTimer(main_h(), TIMER, 250, None) };
}

pub fn begin() {
    unsafe { KillTimer(main_h(), TIMER) };
    let id = NOW.fetch_add(1, Relaxed) + 1;
    let wanted = text(with(|a| a.search_box).unwrap_or(0) as HWND);
    if wanted.trim().is_empty() {
        if ON.replace(false) {
            tree::fill();
            tree::mark();
        }
        return;
    }
    // what was typed last is found, too
    crate::files::store();
    let Some(pages) = with(|a| a.folder.all_pages().into_iter().cloned().collect::<Vec<Page>>()) else { return };
    later::run(move || {
        let (mut all, left) = (Vec::new(), Cell::new(MOST));
        search(&pages, &wanted, &|| NOW.load(Relaxed) == id && left.get() > 0, &mut |h| {
            left.set(left.get().saturating_sub(1));
            all.push(h);
        });
        all
    }, move |all| if NOW.load(Relaxed) == id {
        tree::found(all, texts::nothing_found());
        ON.set(true);
    });
}

/// The tree is to show the notebooks again.
pub fn end() {
    NOW.fetch_add(1, Relaxed);
    if ON.replace(false) { set_text(with(|a| a.search_box).unwrap_or(0) as HWND, "") }
}
