//! The right-click menu of an entry (also the context-menu key and Shift+F10): the buttons, as a menu.
use super::{STATE, actions::{self, COPY, DELETE, FILE, PLACE, TOGGLE}, ctl_h, LIST};
use std::{cell::Cell, ptr::null};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use winrust_gui::{draw, gui::*, theme};

/// (command, shown for an entry that is on).
const ITEMS: [(usize, bool); 6] = [(TOGGLE, true), (TOGGLE, false), (DELETE, true), (FILE, true), (PLACE, true), (COPY, true)];

thread_local!(static LABELS: Cell<[usize; 6]> = const { Cell::new([0; 6]) });

/// The labels are kept by the theme for good, so they are made once.
pub fn make() {
    LABELS.set(ITEMS.map(|(id, on)| theme::add_menu_label(actions::label(id, on))));
}

pub fn open(h: HWND, lp: LPARAM) {
    let entry = STATE.with_borrow(|s| s.chosen().map(|r| r.entry.clone()));
    let (Some(e), Some(row)) = (entry, selected(ctl_h(LIST))) else { return };
    let (x, y) = draw::point(lp);
    let mut pt = POINT { x, y };
    if lp as i32 == -1 {
        let mut r = RECT::default(); // left = 0: the whole row
        send(ctl_h(LIST), LVM_ENSUREVISIBLE, row, 0);
        send(ctl_h(LIST), LVM_GETITEMRECT, row, &mut r as *mut _ as isize);
        pt = POINT { x: r.left + px(24), y: r.bottom };
        unsafe { ClientToScreen(ctl_h(LIST), &mut pt) };
    }
    unsafe {
        let m = CreatePopupMenu();
        for ((id, on), label) in ITEMS.into_iter().zip(LABELS.get()) {
            if id == TOGGLE && on != e.item.enabled {
                continue;
            }
            let grey = if actions::can(id, Some(&e)) { 0 } else { MF_GRAYED };
            AppendMenuW(m, MF_OWNERDRAW | grey, id, label as *const u16);
        }
        theme::menu_bg(m);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
        DestroyMenu(m);
        if cmd != 0 {
            actions::command(h, cmd as usize);
        }
    }
}
