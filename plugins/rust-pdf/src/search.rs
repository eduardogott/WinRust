//! The search box: finds while typing, page by page.
use crate::state::*;
use crate::{sheet, texts};
use pdf_core::desk::Find;
use winrust_common::tf;
use winrust_gui::gui::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

pub const BOX: usize = 90;
const TYPED: usize = 7;

pub fn make(h: HWND) -> HWND {
    let e = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, BOX);
    unsafe {
        SendMessageW(e, EM_SETCUEBANNER, 1, w(texts::search_hint()).as_ptr() as isize);
        SetWindowSubclass(e, Some(proc), 1, 0);
    }
    e
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match msg {
        WM_KEYDOWN if wp as u16 == VK_RETURN => {
            let back = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
            step(!back);
            return 0;
        }
        WM_KEYDOWN if wp as u16 == VK_ESCAPE => {
            set_text(h, "");
            begin();
            unsafe { SetFocus(sheet_h()) };
            return 0;
        }
        WM_CHAR if wp == 13 || wp == 27 => return 0, // no sound
        _ => {}
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

/// Something was typed: the search begins when the typing stops.
pub fn typed(h: HWND) {
    unsafe { SetTimer(h, TYPED, 250, None) };
}

pub fn timer(h: HWND, id: usize) {
    if id == TYPED {
        unsafe { KillTimer(h, TYPED) };
        begin();
    }
}

fn begin() {
    let e = with(|a| a.find_box).unwrap_or(0) as HWND;
    let wanted = text(e);
    with(|a| {
        if a.find.wanted != wanted {
            a.find = Find::new(&wanted, a.pages().len());
            look_at_known(a);
            show_first(a);
        }
    });
    sheet::scroll_bars();
    fresh();
}

/// Searches the pages whose text is known already.
pub fn look_at_known(a: &mut App) {
    if !a.find.active() {
        return;
    }
    let left: Vec<usize> = a.find.left(0).collect();
    for i in left {
        let s = a.pages()[i].clone();
        if let Some(t) = a.known.text(&s) {
            a.find.look(i, &t);
        }
    }
}

/// While typing the first place from here on is shown.
fn show_first(a: &mut App) {
    if a.find.now.is_none() {
        let page = a.page();
        if let Some(hit) = a.find.step(true, page) {
            show(a, hit);
        }
    }
}

fn show(a: &mut App, (page, from, to): (usize, usize, usize)) {
    a.sorting = false;
    let s = a.pages()[page].clone();
    let Some(r) = a.known.text(&s).and_then(|t| t.rects(from, to).first().copied()) else {
        return a.go_to(page, 0.0);
    };
    // only when it is not seen already
    let seen = a.in_view(page, r).is_some_and(|v| v.top >= 0 && v.bottom <= a.high && v.left >= 0 && v.right <= a.wide);
    if !seen {
        a.go_to(page, 0.0);
        if let Some(v) = a.in_view(page, r) {
            a.y += v.top - a.high / 3;
            a.x += (v.right - a.wide).max(0) + v.left.min(0);
            a.settle();
        }
    }
}

pub fn step(forward: bool) {
    let e = with(|a| a.find_box).unwrap_or(0) as HWND;
    if with(|a| a.find.wanted.clone()).as_deref() != Some(&text(e)) {
        return begin();
    }
    with(|a| {
        let page = a.page();
        if let Some(hit) = a.find.step(forward, page) {
            show(a, hit);
        }
    });
    sheet::scroll_bars();
    fresh();
}

/// The text of a page is there.
pub fn read(a: &mut App, file: u64, page: usize) {
    if a.find.busy() {
        let first = a.find.now.is_none();
        for i in 0..a.pages().len() {
            let s = a.pages()[i].clone();
            if s.file.id == file && s.page == page {
                if let Some(t) = a.known.text(&s) {
                    a.find.look(i, &t);
                }
            }
        }
        if first {
            show_first(a);
        }
    }
}

/// "3 of 17", for the status line.
pub fn state(a: &App) -> String {
    if !a.find.active() {
        return String::new();
    }
    let (n, all) = (a.find.now.map_or(0, |n| n + 1), a.find.hits.len());
    let s = match all {
        0 if a.find.busy() => String::new(),
        0 => texts::not_found().into(),
        _ if n == 0 => all.to_string(),
        _ => tf!("{n} из {all}", "{n} of {all}", ja: "{all} 件中 {n}", pt: "{n} de {all}", zh: "第 {n} 个，共 {all} 个", es: "{n} de {all}", de: "{n} von {all}", fr: "{n} sur {all}", tr: "{n} / {all}", tw: "第 {n} 個，共 {all} 個", uk: "{n} з {all}", ko: "{all}개 중 {n}"),
    };
    if a.find.busy() { format!("{s} …") } else { s }
}

pub fn focus() {
    let e = with(|a| a.find_box).unwrap_or(0) as HWND;
    if let Some(s) = crate::reader::selected().filter(|s| s.chars().count() < 80 && !s.contains('\n')) {
        set_text(e, &s);
    }
    unsafe {
        SetFocus(e);
        SendMessageW(e, EM_SETSEL, 0, -1);
    }
}

/// Copy, select all and undo belong to the box while it has the keys. true: done.
pub fn takes(id: usize) -> bool {
    let e = with(|a| a.find_box).unwrap_or(0) as HWND;
    if unsafe { GetFocus() } != e {
        return false;
    }
    let (msg, wp, lp) = match id {
        texts::COPY => (WM_COPY, 0, 0),
        texts::ALL => (EM_SETSEL, 0, -1),
        texts::UNDO => (WM_UNDO, 0, 0),
        texts::DELETE => return true, // the key goes to the box by itself
        _ => return false,
    };
    unsafe { SendMessageW(e, msg, wp, lp) };
    true
}
