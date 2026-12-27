//! Finding and replacing in the page: a row of the bar with two boxes.
use crate::names::{BEFORE, CASE, NEXT, WORD};
use crate::{bar, commands, state::*, texts};
use notes_core::find::find;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use winrust_gui::gui::*;

pub const FIND_BOX: usize = 1090;
pub const REPLACE_BOX: usize = 1091;

pub fn make(h: HWND) -> [HWND; 2] {
    [(FIND_BOX, texts::find_hint()), (REPLACE_BOX, texts::replace_hint())].map(|(id, hint)| {
        let e = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, id);
        unsafe {
            SendMessageW(e, EM_SETCUEBANNER, 1, w(hint).as_ptr() as isize);
            SetWindowSubclass(e, Some(proc), id, 0);
            ShowWindow(e, SW_HIDE);
        }
        e
    })
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, _: usize) -> LRESULT {
    let held = |k: u16| unsafe { GetKeyState(k as i32) } < 0;
    match msg {
        WM_KEYDOWN => match wp as u16 {
            VK_RETURN if id == REPLACE_BOX => return { replace(held(VK_CONTROL)); 0 },
            VK_RETURN => return { step(!held(VK_SHIFT)); 0 },
            VK_ESCAPE => return { close(); 0 },
            VK_TAB => {
                let to = with(|a| if id == FIND_BOX { a.replace_box } else { a.find_box }).unwrap_or(0) as HWND;
                unsafe { SetFocus(to) };
                return 0;
            }
            k => if let Some(c) = crate::edit::keys::shortcut(k).filter(|c| [NEXT, BEFORE, crate::names::FIND, crate::names::SAVE, crate::names::EXIT].contains(c)) {
                commands::command(c);
                return 0;
            },
        },
        WM_CHAR if matches!(wp, 9 | 10 | 13 | 27) => return 0, // no sound
        _ => {}
    }
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

fn boxes() -> (HWND, HWND) {
    with(|a| (a.find_box as HWND, a.replace_box as HWND)).unwrap_or((std::ptr::null_mut(), std::ptr::null_mut()))
}

pub fn show() {
    let Some(first) = with(|a| {
        if !a.open { return None }
        a.finding = true;
        Some(a.doc.selected().to_string()).filter(|s| !s.contains('\n'))
    }).flatten() else { return if with(|a| a.finding) == Some(true) { focus() } };
    if !first.is_empty() { set_text(boxes().0, &first) }
    crate::wnd::layout(main_h());
    look();
    focus();
}

fn focus() {
    let e = boxes().0;
    unsafe { SetFocus(e) };
    send(e, EM_SETSEL, 0, -1);
}

pub fn close() {
    if with(|a| {
        a.view.hits.clear();
        std::mem::replace(&mut a.finding, false)
    }) == Some(true) { crate::wnd::layout(main_h()) }
    unsafe { SetFocus(sheet_h()) };
    fresh();
}

pub fn toggle(id: usize) {
    with(|a| if id == CASE { a.how.case ^= true } else if id == WORD { a.how.word ^= true });
    look();
}

fn look() {
    let wanted = text(boxes().0);
    with(|a| {
        if !a.finding { return }
        a.view.hits = find(a.doc.text(), &wanted, a.how);
        a.found_in = a.doc.rev();
        let from = a.doc.selection().0;
        a.view.hit = a.view.hits.iter().position(|h| h.0 >= from).unwrap_or(0);
    });
    fresh();
}

/// The text is another one now.
pub fn again() {
    if with(|a| a.finding && a.found_in != a.doc.rev()) == Some(true) { look() }
}

/// While typing, the first place from the caret on is shown.
pub fn typed() {
    look();
    with(|a| if let Some(h) = a.view.hits.get(a.view.hit).copied() {
        a.doc.select(h.0, h.1);
        a.view.follow(&a.doc);
    });
    fresh();
}

pub fn step(forward: bool) {
    if with(|a| a.finding) != Some(true) { return show() }
    with(|a| {
        let n = a.view.hits.len();
        if n == 0 { return }
        let (from, to) = a.doc.selection();
        a.view.hit = if forward { a.view.hits.iter().position(|h| h.0 >= to.max(from + 1)).unwrap_or(0) } else { a.view.hits.iter().rposition(|h| h.1 <= from).unwrap_or(n - 1) };
        let h = a.view.hits[a.view.hit];
        a.doc.select(h.0, h.1);
        a.view.follow(&a.doc);
    });
    fresh();
}

pub fn replace(all: bool) {
    let (_, r) = boxes();
    let new = text(r);
    if with(|a| a.finding) != Some(true) { return }
    let Some((hits, now)) = with(|a| (a.view.hits.clone(), a.doc.selection())) else { return };
    if all {
        if hits.is_empty() { return }
        let n = hits.len();
        edit(|d| d.replace(&hits, &new));
        return say(texts::replaced(n));
    }
    // the first time only shows what would go
    if !hits.contains(&now) { return step(true) }
    edit(|d| d.replace(&[now], &new));
    step(true);
}

/// "3 of 17"
pub fn state(a: &App) -> String {
    if !a.finding { return String::new() }
    match a.view.hits.len() {
        0 if send(a.find_box as HWND, WM_GETTEXTLENGTH, 0, 0) == 0 => String::new(),
        0 => texts::nothing_found().into(),
        n => texts::found(a.view.hit + 1, n),
    }
}

/// Places of the boxes in a window `cx` wide whose bar ends at `top`.
pub fn layout(cx: i32, top: i32) {
    let on = with(|a| a.finding) == Some(true);
    let (f, r) = boxes();
    let (a, b) = bar::find_boxes(cx, top);
    for (e, at) in [(f, a), (r, b)] {
        place(e, at.left, at.top, at.right - at.left, at.bottom - at.top);
        unsafe { ShowWindow(e, if on { SW_SHOWNA } else { SW_HIDE }) };
    }
}
