//! The menus: from the buttons above, and with the right mouse button.
use crate::commands::{pressed, usable};
use crate::names::{self, *};
use crate::state::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use winrust_gui::{draw, gui::*, theme};

/// The buttons: 1080 to 1084.
pub const FIRST: usize = 1080;
const N: usize = 5;

thread_local! {
    static NAMES: RefCell<HashMap<String, usize>> = RefCell::default();
    static WIDE: Cell<[i32; N]> = const { Cell::new([0; N]) };
}

fn book() -> bool {
    with(|a| a.book).unwrap_or(false)
}

pub fn make(h: HWND) {
    let mut wide = [0; N];
    let f = draw::Font::new(theme::ui_face(), 9, 400);
    unsafe {
        let dc = windows_sys::Win32::Graphics::Gdi::GetDC(h);
        for (i, (n, _)) in names::menus(book()).iter().enumerate() {
            set_kind(ctl(h, "BUTTON", n, BS_PUSHBUTTON as u32, 0, FIRST + i), KIND_FLAT);
            wide[i] = draw::width(dc, n, &f) + px(22);
        }
        windows_sys::Win32::Graphics::Gdi::ReleaseDC(h, dc);
    }
    WIDE.set(wide);
}

pub fn layout(h: HWND) {
    let mut x = px(6);
    for (i, w) in WIDE.get().into_iter().enumerate() {
        place(unsafe { GetDlgItem(h, (FIRST + i) as i32) }, x, px(3), w, px(crate::bar::ROW - 6));
        x += w + px(2);
    }
}

struct Entry { id: usize, name: String, on: bool, ticked: bool }

fn track(all: &[Entry], at: Option<(i32, i32)>, flags: u32) -> usize {
    let mut p = POINT { x: 0, y: 0 };
    let h = main_h();
    unsafe {
        match at { Some((x, y)) => p = POINT { x, y }, None => _ = GetCursorPos(&mut p) }
        let m = CreatePopupMenu();
        for e in all {
            let data = NAMES.with_borrow_mut(|n| *n.entry(e.name.clone()).or_insert_with(|| theme::add_menu_label(&e.name)));
            AppendMenuW(m, MF_OWNERDRAW | if e.id == 0 { MF_SEPARATOR } else { (if e.on { 0 } else { MF_GRAYED }) | if e.ticked { MF_CHECKED } else { 0 } }, e.id, data as *const u16);
        }
        theme::mark_checkable_menu(m);
        theme::menu_bg(m);
        let r = TrackPopupMenu(m, flags, p.x, p.y, 0, h, std::ptr::null());
        DestroyMenu(m);
        r as usize
    }
}

fn commands(ids: &[usize]) -> Vec<Entry> {
    with(|a| ids.iter().map(|i| Entry { id: *i, name: names::label(*i), on: usable(a, *i), ticked: pressed(a, *i) }).collect()).unwrap_or_default()
}

pub fn open(i: usize) {
    let h = main_h();
    let ids = names::menus(book())[i].1;
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(GetDlgItem(h, (FIRST + i) as i32), &mut r) };
    let c = track(&commands(ids), Some((r.left, r.bottom)), TPM_LEFTALIGN | TPM_RETURNCMD);
    unsafe { SetFocus(sheet_h()) };
    if c != 0 { crate::commands::command(c) }
}

/// On the page. `keyboard`: at the caret, not at the mouse.
pub fn page(keyboard: bool) {
    if with(|a| a.open) != Some(true) { return }
    let table = with(|a| a.doc.in_table().is_some()) == Some(true);
    let ids: &[usize] = if table { &[CUT, COPY, PASTE, 0, ROW_ABOVE, ROW_BELOW, ROW_OUT, COL_LEFT, COL_RIGHT, COL_OUT, 0, SIDE_LEFT, SIDE_MIDDLE, SIDE_RIGHT, 0, BOLD, ITALIC, LINK] } else { &[CUT, COPY, PASTE, ALL, 0, BOLD, ITALIC, STRIKE, BRIGHT, CODE, LINK, CLEAR, 0, H0, H1, H2, H3, BULLETS, NUMBERS, TASKS, 0, PICTURE, TABLE] };
    let at = if keyboard {
        with(|a| {
            let (x, y, h) = a.view.caret(&a.doc).unwrap_or((0.0, 0.0, 0.0));
            let mut p = POINT { x: x as i32, y: (y + h) as i32 };
            unsafe { ClientToScreen(a.sheet as HWND, &mut p) };
            (p.x, p.y)
        })
    } else { None };
    let c = track(&commands(ids), at, TPM_LEFTALIGN | TPM_RETURNCMD);
    if c != 0 { crate::commands::command(c) }
}

/// On the tree of the notebooks.
pub fn tree(page: bool) -> usize {
    let ids: &[usize] = if page { &[NEW, NEW_FOLDER, 0, RENAME, REMOVE, UP, DOWN, 0, WINDOW, SHOW] } else { &[NEW, NEW_FOLDER, NEW_BOOK, 0, RENAME, REMOVE, UP, DOWN, 0, SHOW] };
    let all: Vec<Entry> = ids.iter().map(|i| {
        // the keys for moving are those of the page
        let name = names::label(*i);
        Entry { id: *i, name: if matches!(*i, UP | DOWN) { names::moving(*i == DOWN).into() } else { name }, on: true, ticked: false }
    }).collect();
    track(&all, None, TPM_LEFTALIGN | TPM_RETURNCMD)
}

/// One of a few names, asked with a menu at the mouse.
pub fn choose(names: &[String]) -> Option<usize> {
    let all: Vec<_> = names.iter().enumerate().map(|(i, n)| Entry { id: i + 1, name: n.clone(), on: true, ticked: false }).collect();
    track(&all, None, TPM_LEFTALIGN | TPM_RETURNCMD).checked_sub(1)
}
