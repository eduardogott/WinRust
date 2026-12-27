//! Several carets and selections. The control has one of its own: the main one. The others are kept here, painted over the
//! text (`paint.rs`), and the keys are done for all of them at once (`keys.rs`), each with one write and so one Undo step.
mod keys;
mod paint;
pub(super) mod ranges;
mod words;

use super::look::raw;
use super::state::*;
use crate::{gui::*, richedit::*};
use ranges::{Cursor, Edit, Lines, Set};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Shell::SetWindowSubclass;
use winrust_common::tf;

thread_local! {
    /// Only controls with two cursors or more are in here.
    static SETS: RefCell<HashMap<isize, Set>> = RefCell::default();
    /// This code is moving or writing: what the control hears then is not the user.
    static OWN: Cell<bool> = const { Cell::new(false) };
    /// The selection that Ctrl+D made from a bare caret: only whole words go with it.
    static WORD: Cell<(isize, u32, u32)> = const { Cell::new((0, 0, 0)) };
}

pub(super) fn follow(e: HWND) {
    unsafe { SetWindowSubclass(e, Some(keys::proc), 7, 0) };
}

fn current(e: HWND) -> Option<Set> {
    SETS.with_borrow(|s| s.get(&(e as isize)).cloned())
}

fn active(e: HWND) -> bool {
    SETS.try_with(|s| s.try_borrow().is_ok_and(|s| s.contains_key(&(e as isize)))).unwrap_or(false)
}

/// Back to the control's own selection alone, without moving it.
fn drop_others(e: HWND) {
    if SETS.try_with(|s| s.try_borrow_mut().is_ok_and(|mut s| s.remove(&(e as isize)).is_some())).unwrap_or(false) {
        unsafe { InvalidateRect(e, std::ptr::null(), 0) };
        status_redraw();
    }
}

/// The text was changed by something else than the cursors: their places are void.
pub(super) fn changed(e: HWND) {
    if !OWN.get() {
        drop_others(e);
    }
}

fn own<T>(f: impl FnOnce() -> T) -> T {
    let was = OWN.replace(true);
    let r = f();
    OWN.set(was);
    r
}

fn select(e: HWND, c: Cursor) {
    let (a, b) = c.range();
    let r = CHARRANGE { cpMin: a as i32, cpMax: b as i32 };
    send(e, EM_EXSETSEL, 0, &r as *const _ as isize);
}

/// The cursors, or the control's own selection as the only one.
fn set_of(e: HWND) -> Set {
    current(e).unwrap_or_else(|| {
        let (a, b) = super::find::selection(e);
        // past the end: the control counts an end of line that the text does not have
        let n = raw(e).len() as u32;
        Set::new(vec![Cursor::new(a.min(n), b.min(n))], 0)
    })
}

/// Takes over a new set: the main one is the control's, and it stays in sight.
fn keep(e: HWND, set: Set) {
    let main = set.list.get(set.main).copied();
    SETS.with_borrow_mut(|s| if set.list.len() > 1 { s.insert(e as isize, set) } else { s.remove(&(e as isize)) });
    if let Some(c) = main {
        own(|| {
            select(e, c);
            send(e, EM_SCROLLCARET, 0, 0);
        });
    }
    unsafe { InvalidateRect(e, std::ptr::null(), 0) };
    super::gutter::redraw();
    status_redraw();
}

/// Esc.
fn single(e: HWND) {
    if let Some(mut s) = current(e) {
        s.list = vec![s.list[s.main]];
        s.main = 0;
        keep(e, s);
    }
}

/// The lines as the control breaks them.
struct Visual<'a> {
    e: HWND,
    text: &'a [u16],
}

impl Lines for Visual<'_> {
    fn count(&self) -> u32 {
        send(self.e, EM_GETLINECOUNT, 0, 0).max(1) as u32
    }
    fn of(&self, at: u32) -> u32 {
        send(self.e, EM_EXLINEFROMCHAR, 0, at as isize).max(0) as u32
    }
    fn span(&self, line: u32) -> (u32, u32) {
        let start = |l: u32| send(self.e, EM_LINEINDEX, l as usize, 0);
        let a = start(line).max(0) as u32;
        let next = start(line + 1);
        // before the \r, or before the space where the window broke the line
        let b = if next > a as isize { next as u32 - 1 } else { self.text.len() as u32 };
        (a, b.min(self.text.len() as u32))
    }
}

/// One edit at every cursor, written at once.
fn edit_all(e: HWND, edit: &Edit) {
    let Some(set) = current(e) else { return };
    let text = raw(e);
    let Some(change) = ranges::apply(&text, &set, edit) else { return };
    let mut new = change.text;
    new.push(0);
    let mut scroll = POINT { x: 0, y: 0 };
    send(e, EM_GETSCROLLPOS, 0, &mut scroll as *mut _ as isize);
    own(|| {
        send(e, WM_SETREDRAW, 0, 0);
        let r = CHARRANGE { cpMin: change.from as i32, cpMax: change.to as i32 };
        send(e, EM_EXSETSEL, 0, &r as *const _ as isize);
        send(e, EM_REPLACESEL, 1, new.as_ptr() as isize);
        send(e, EM_SETSCROLLPOS, 0, &scroll as *const _ as isize);
        send(e, WM_SETREDRAW, 1, 0);
    });
    keep(e, change.after);
}

/// Ctrl+D: the word under a bare caret first, then each next place of what is selected.
pub(super) fn add_next(e: HWND) {
    let text = raw(e);
    let set = set_of(e);
    let (a, b) = set.list[set.main].range();
    if a == b {
        if let Some((a, b)) = words::word_at(&text, a) {
            WORD.set((e as isize, a, b));
            let mut list = set.list;
            list[set.main] = Cursor::new(a, b);
            keep(e, Set::new(list, set.main));
        }
        return;
    }
    let words = of_words(e, &set, &text);
    if let Some(more) = words::add_next(&text, &set, words) {
        keep(e, more);
    }
}

/// Did these selections start from a bare caret (and are still that word)?
fn of_words(e: HWND, set: &Set, text: &[u16]) -> bool {
    let (edit, a, b) = WORD.get();
    let word = text.get(a as usize..b as usize);
    edit == e as isize && set.list.iter().any(|c| c.range() == (a, b)) && set.list.iter().all(|c| text.get(c.range().0 as usize..c.range().1 as usize) == word)
}

/// Ctrl+Shift+L.
pub(super) fn select_all_matches(e: HWND) {
    let text = raw(e);
    let mut set = set_of(e);
    let c = set.list[set.main];
    let mut whole = of_words(e, &set, &text);
    if c.anchor == c.caret {
        let Some((a, b)) = words::word_at(&text, c.caret) else { return };
        set.list[set.main] = Cursor::new(a, b);
        whole = true;
    }
    if let Some(all) = words::all(&text, &set, whole) {
        keep(e, all);
    }
}

/// Ctrl+Alt+Up and Down.
pub(super) fn add_vertical(e: HWND, up: bool) {
    let text = raw(e);
    let set = set_of(e);
    keep(e, ranges::add_vertical(&text, &set, &Visual { e, text: &text }, up));
}

/// Alt+click: a caret where the mouse is, or away with the one that is there.
fn toggle_at(e: HWND, x: i32, y: i32) {
    let point = POINT { x, y };
    let at = send(e, EM_CHARFROMPOS, 0, &point as *const _ as isize).max(0) as u32;
    let mut set = set_of(e);
    let there = set.list.iter().position(|c| {
        let (a, b) = c.range();
        a == at || b == at || (a..b).contains(&at)
    });
    match there {
        Some(i) if set.list.len() > 1 => {
            set.list.remove(i);
            let main = set.main.saturating_sub(usize::from(i < set.main)).min(set.list.len() - 1);
            keep(e, Set::new(set.list, main));
        }
        Some(_) => {}
        None if set.list.len() < ranges::MOST => {
            set.list.push(Cursor::new(at, at));
            let last = set.list.len() - 1;
            keep(e, Set::new(set.list, last));
        }
        None => {}
    }
}

/// For the status line.
pub(super) fn count_label(e: HWND) -> Option<String> {
    let n = SETS.with_borrow(|s| s.get(&(e as isize)).map(|s| s.list.len()))?;
    Some(tf!("Курсоров: {n}", "{n} cursors", tw: "{n} 個游標", uk: "Курсорів: {n}", es: "{n} cursores", ja: "カーソル: {n}", pt: "{n} cursores", zh: "{n} 个光标", de: "{n} Cursor", fr: "{n} curseurs", tr: "{n} imleç", ko: "커서 {n}개"))
}

#[cfg(test)]
pub(super) fn pairs_for_test(e: HWND) -> Vec<(u32, u32)> {
    set_of(e).list.iter().map(|c| (c.anchor, c.caret)).collect()
}
