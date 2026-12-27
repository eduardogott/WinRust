//! The menus: from the buttons above, and with the right mouse button.
use crate::state::*;
use crate::texts::{self, *};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use winrust_gui::{gui::*, theme};

/// The buttons: 80 to 83.
pub const FIRST: usize = 80;

thread_local! {
    static BAR: Cell<isize> = const { Cell::new(0) };
    static NAMES: RefCell<HashMap<String, usize>> = RefCell::default(); // those of menus made for the moment
}

pub fn make(h: HWND) {
    let named = texts::menus();
    let all: Vec<Vec<(usize, String)>> = named.iter().map(|(_, ids)| ids.iter().map(|i| (*i, label(*i))).collect()).collect();
    let items: Vec<Vec<Item>> = all.iter().map(|v| v.iter().map(|(i, s)| (*i, s.as_str())).collect()).collect();
    let refs: Vec<(&str, &[Item])> = named.iter().zip(&items).map(|((n, _), v)| (*n, v.as_slice())).collect();
    menu(h, &refs);
    // they open from buttons, not from a bar of Windows
    unsafe {
        BAR.set(GetMenu(h) as isize);
        [2, 3].into_iter().for_each(|i| theme::mark_checkable_menu(GetSubMenu(GetMenu(h), i)));
        SetMenu(h, std::ptr::null_mut());
    }
    for (i, (n, _)) in named.iter().enumerate() {
        set_kind(ctl(h, "BUTTON", n, BS_PUSHBUTTON as u32, 0, FIRST + i), KIND_FLAT);
    }
}

pub fn end() {
    unsafe { DestroyMenu(BAR.take() as HMENU) };
}

pub fn layout(h: HWND) {
    for i in 0..4 {
        place(unsafe { GetDlgItem(h, (FIRST + i) as i32) }, px(6) + i as i32 * px(94), px(3), px(90), px(crate::bar::ROW - 6));
    }
}

/// What cannot be done now is grey.
fn sync() {
    let Some((undo, redo, empty, text, some, sorting, contents, night)) = with(|a| {
        let (u, r) = a.doc.can();
        let text = a.span.is_some_and(|s| !s.is_empty());
        (u, r, a.pages().is_empty(), text, a.held.is_some() || a.sorting && !a.chosen.is_empty(), a.sorting, a.options.contents, a.options.night)
    }) else { return };
    let m = BAR.get() as HMENU;
    let set = |id: usize, on: bool| _ = unsafe { EnableMenuItem(m, id as u32, MF_BYCOMMAND | if on { MF_ENABLED } else { MF_GRAYED }) };
    for (_, ids) in texts::menus() {
        ids.iter().filter(|i| !matches!(**i, 0 | OPEN | ADD | SCAN | EXIT | CONTENTS | NIGHT)).for_each(|i| set(*i, !empty));
    }
    set(UNDO, undo);
    set(REDO, redo);
    set(COPY, text);
    set(DELETE, some);
    let check = |id: usize, on: bool| unsafe { CheckMenuItem(m, id as u32, MF_BYCOMMAND | if on { MF_CHECKED } else { MF_UNCHECKED }) };
    check(BOARD, sorting);
    check(CONTENTS, contents);
    check(NIGHT, night);
}

pub fn open(i: usize) {
    sync();
    let h = main_h();
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(GetDlgItem(h, (FIRST + i) as i32), &mut r);
        TrackPopupMenu(GetSubMenu(BAR.get() as HMENU, i as i32), TPM_LEFTALIGN, r.left, r.bottom, 0, h, std::ptr::null());
        SetFocus(sheet_h());
    }
}

fn track(ids: &[(usize, String, bool)], flags: u32) -> i32 {
    let mut p = POINT { x: 0, y: 0 };
    let h = main_h();
    unsafe {
        GetCursorPos(&mut p);
        let m = CreatePopupMenu();
        for (id, s, on) in ids {
            let data = NAMES.with_borrow_mut(|n| *n.entry(s.clone()).or_insert_with(|| theme::add_menu_label(s)));
            AppendMenuW(m, MF_OWNERDRAW | if *id == 0 { MF_SEPARATOR } else if *on { 0 } else { MF_GRAYED }, *id, data as *const u16);
        }
        theme::menu_bg(m);
        let r = TrackPopupMenu(m, flags, p.x, p.y, 0, h, std::ptr::null());
        DestroyMenu(m);
        r
    }
}

pub fn popup(_: HWND, _: i32, _: i32) {
    let Some((empty, sorting, text, held)) = with(|a| (a.pages().is_empty(), a.sorting, a.span.is_some_and(|s| !s.is_empty()), a.held.is_some())) else { return };
    if empty {
        return;
    }
    let ids: &[usize] = if sorting { &[RIGHT, LEFT, TAKE_OUT, 0, ADD, EXTRACT, 0, ALL] } else { &[COPY, HIGHLIGHT, DELETE, 0, SELECT, PEN, LETTERS, BLACK, 0, RIGHT, LEFT, TAKE_OUT, EXTRACT] };
    let on = |i: usize| match i {
        COPY => text,
        DELETE => held,
        _ => true,
    };
    track(&ids.iter().map(|i| (*i, label(*i), on(*i))).collect::<Vec<_>>(), TPM_LEFTALIGN);
}

/// One of a few names, asked with a menu at the mouse.
pub fn choose(names: &[&str]) -> Option<usize> {
    let all: Vec<_> = names.iter().enumerate().map(|(i, n)| (i + 1, n.to_string(), true)).collect();
    (track(&all, TPM_LEFTALIGN | TPM_RETURNCMD) as usize).checked_sub(1)
}
