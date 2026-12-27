//! The colours of the text of a tab, and where its lines begin (`gutter.rs` shows their numbers). Both follow the text a moment
//! after it changed or scrolled, only for the part that is seen.
use super::lines::{line_of, starts};
use super::state::*;
use super::syntax::{self, Kind, Lang};
use super::tom::Text;
use super::view::view;
use crate::{gui::*, richedit::*};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use winrust_common::style::{pal, style};

/// Longer texts have no colours, and their lines are counted a little later. In characters.
const LARGE: usize = 2_000_000;
/// A longer line has no colours: it is data, and would be thousands of pieces.
const LONG_LINE: usize = 20_000;

/// Posted to the main window (lParam: the text control).
pub(super) const WM_LOOK: u32 = WM_APP + 23;
pub(super) const LOOK_TIMER: usize = 4;

struct Track {
    text: Vec<u16>,
    starts: Vec<u32>,
    /// What each line begins with (a comment that is still open …); known up to where they were asked for.
    open: Vec<u8>,
    lang: Option<&'static Lang>,
    /// The characters that have their colours.
    done: (u32, u32),
    /// The background the colours were made for.
    on: u32,
    /// It has had colours once: they do not go by themselves.
    tinted: bool,
    dirty: bool,
}

const NEW: Track = Track { text: vec![], starts: vec![], open: vec![], lang: None, done: (0, 0), on: 0, tinted: false, dirty: true };

thread_local! {
    static TRACKS: RefCell<HashMap<isize, Track>> = RefCell::new(HashMap::new());
    static ASKED: Cell<isize> = const { Cell::new(0) };
    static COMPOSING: Cell<bool> = const { Cell::new(false) }; // an input method has text open: colours would end it
}

fn with<T>(e: HWND, f: impl FnOnce(&mut Track) -> T) -> T {
    TRACKS.with_borrow_mut(|t| f(t.entry(e as isize).or_insert(NEW)))
}

/// The control is followed from now on.
pub(super) fn follow(e: HWND) {
    unsafe { SetWindowSubclass(e, Some(edit_proc), 5, 0) };
}

/// The colours are made anew (they were lost, or are other ones now).
pub(super) fn forget(e: HWND) {
    with(e, |t| (t.on, t.done) = (u32::MAX, (0, 0)));
}

/// The text is another one.
pub(super) fn changed(e: HWND) {
    let large = with(e, |t| {
        t.dirty = true;
        t.starts.len() > 1 && t.text.is_empty()
    });
    if large {
        unsafe { SetTimer(main_h(), LOOK_TIMER, 400, None) };
    } else {
        soon(e);
    }
}

pub(super) fn soon(e: HWND) {
    if ASKED.replace(e as isize) != e as isize {
        unsafe { PostMessageW(main_h(), WM_LOOK, 0, e as isize) };
    }
}

unsafe extern "system" fn edit_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if matches!(msg, WM_SYSKEYDOWN | WM_SYSCHAR) && (wp | 32) as u8 == b'z' && unsafe { GetKeyState(VK_CONTROL.into()) } >= 0 {
        if msg == WM_SYSKEYDOWN {
            super::view::toggle(super::view::WRAP); // Alt+Z
        }
        return 0; // its letter would beep
    }
    let r = unsafe { DefSubclassProc(h, msg, wp, lp) };
    match msg {
        WM_IME_STARTCOMPOSITION => COMPOSING.set(true),
        WM_IME_ENDCOMPOSITION | WM_KILLFOCUS if COMPOSING.replace(false) => soon(h),
        WM_PAINT | WM_VSCROLL | WM_MOUSEWHEEL | WM_KEYDOWN | WM_SIZE => {
            super::gutter::redraw();
            let shown = seen(h);
            let stale = TRACKS.try_with(|t| t.try_borrow().is_ok_and(|t| t.get(&(h as isize)).is_some_and(|t| t.on != pal().bg || t.lang.is_some() && (shown.0 < t.done.0 || shown.1.min(t.text.len() as u32) > t.done.1)))).unwrap_or(false);
            if stale {
                soon(h);
            }
        }
        WM_NCDESTROY => TRACKS.with_borrow_mut(|t| drop(t.remove(&(h as isize)))),
        _ => {}
    }
    r
}

/// The text as the control counts it: a line ends with one \r.
pub(super) fn raw(e: HWND) -> Vec<u16> {
    let q = GETTEXTLENGTHEX { flags: GTL_NUMCHARS | GTL_PRECISE, codepage: 1200 };
    let n = send(e, EM_GETTEXTLENGTHEX, &q as *const _ as usize, 0).max(0) as usize;
    let mut b = vec![0u16; n + 1];
    let g = GETTEXTEX { cb: (b.len() * 2) as u32, flags: 0, codepage: 1200, lpDefaultChar: std::ptr::null(), lpUsedDefChar: std::ptr::null_mut() };
    let got = send(e, EM_GETTEXTEX, &g as *const _ as usize, b.as_mut_ptr() as isize).max(0) as usize;
    b.truncate(got.min(n));
    b
}

/// The first and the last character on the screen.
fn seen(e: HWND) -> (u32, u32) {
    let first = send(e, EM_LINEINDEX, send(e, EM_GETFIRSTVISIBLELINE, 0, 0) as usize, 0).max(0) as u32;
    let (x, y) = client(e);
    let corner = POINT { x, y };
    (first, (send(e, EM_CHARFROMPOS, 0, &corner as *const _ as isize).max(0) as u32).max(first))
}

/// Reads the text again after a change; what stands before the change keeps its lines and colours.
fn read(e: HWND) {
    let new = raw(e);
    with(e, |t| {
        t.dirty = false;
        if new.len() > LARGE {
            t.starts = starts(&new);
            (t.text, t.open, t.done) = (vec![], vec![], (0, 0));
            return;
        }
        let same = t.text.iter().zip(&new).take_while(|(a, b)| a == b).count() as u32;
        let line = if t.starts.is_empty() { 0 } else { line_of(&t.starts, same) };
        let from = t.starts.get(line).copied().unwrap_or(0);
        t.starts.truncate(line);
        t.starts.extend(starts(&new[from as usize..]).into_iter().map(|s| s + from));
        t.open.truncate(line + 1);
        t.done = if t.done.0 < from { (t.done.0, t.done.1.min(from)) } else { (0, 0) };
        t.text = new;
    });
}

impl Track {
    fn line(&self, i: usize) -> &[u16] {
        let end = self.starts.get(i + 1).map_or(self.text.len(), |&s| s as usize - 1);
        &self.text[self.starts[i] as usize..end]
    }

    /// The pieces to colour among the lines that hold `seen`, and the characters they stand for. None: all is done.
    fn pieces(&mut self, seen: (u32, u32)) -> Option<((u32, u32), Vec<(u32, u32, Kind)>)> {
        let lang = self.lang?;
        let (mut a, mut b) = (line_of(&self.starts, seen.0), line_of(&self.starts, seen.1));
        // lines that have their colours already
        let done = |i: usize| self.starts[i] >= self.done.0 && self.starts.get(i + 1).map_or(self.text.len() as u32, |&s| s) <= self.done.1;
        while a <= b && done(a) {
            a += 1;
        }
        while b > a && done(b) {
            b -= 1;
        }
        if a > b {
            return None;
        }
        if self.open.is_empty() {
            self.open.push(0);
        }
        while self.open.len() <= a {
            let i = self.open.len() - 1;
            let next = lang.line(self.line(i), self.open[i], false, &mut |_, _, _| {});
            self.open.push(next);
        }
        let mut out = vec![];
        for i in a..=b {
            let (at, s) = (self.starts[i], self.line(i));
            let long = s.len() > LONG_LINE;
            let next = lang.line(s, self.open[i], !long, &mut |x, y, k| if !long { out.push((at + x as u32, at + y as u32, k)); });
            if self.open.len() == i + 1 {
                self.open.push(next);
            }
        }
        let range = (self.starts[a], self.starts.get(b + 1).map_or(self.text.len() as u32, |&s| s));
        // one stretch is remembered: the new one joins it, or takes its place
        self.done = if self.done.1 >= range.0 && self.done.0 <= range.1 { (self.done.0.min(range.0), self.done.1.max(range.1)) } else { range };
        Some((range, out))
    }
}

/// WM_LOOK, and the timer of large texts.
pub(super) fn look(e: HWND) {
    ASKED.set(0);
    if COMPOSING.get() {
        return;
    }
    let Some((path, false)) = DOCS.with_borrow(|d| d.iter().find(|d| d.edit == e as isize).map(|d| (d.path.clone(), d.big))) else { return };
    if with(e, |t| t.dirty) {
        read(e);
    }
    let light = style().light();
    let lang = path.as_deref().filter(|_| view().colours).and_then(syntax::of);
    let fresh = with(e, |t| {
        let lang = lang.filter(|_| !t.text.is_empty());
        let name = |l: Option<&Lang>| l.map(Lang::name);
        let other = name(t.lang) != name(lang);
        if other {
            t.open.clear();
        }
        let fresh = other || t.on != pal().bg;
        if fresh {
            (t.lang, t.done, t.on) = (lang, (0, 0), pal().bg);
        }
        fresh && t.tinted
    });
    let all = with(e, |t| t.text.len() as u32);
    let seen = seen(e);
    let work = with(e, |t| if t.starts.is_empty() { None } else { t.pieces(seen) });
    if work.is_some() || fresh {
        with(e, |t| t.tinted = true);
        if let Some(t) = Text::of(e) {
            t.quietly(|t| {
                if fresh {
                    t.paint(0, all, pal().text);
                }
                if let Some(((from, to), pieces)) = work {
                    t.paint(from, to, pal().text);
                    for (a, b, k) in pieces {
                        t.paint(a, b, k.colour(light));
                    }
                }
            });
        }
    }
    super::gutter::widen();
    status_redraw();
}

/// The line (from 0) and the column of a character, as the file counts them.
pub(super) fn place_of(e: HWND, at: i32) -> (usize, usize) {
    with(e, |t| {
        let line = line_of(&t.starts, at.max(0) as u32);
        (line, at.max(0) as usize - t.starts.get(line).map_or(0, |&s| s as usize))
    })
}

/// How many lines the text has, read again if it has changed.
pub(super) fn count(e: HWND) -> usize {
    if with(e, |t| t.dirty) {
        read(e);
    }
    with(e, |t| t.starts.len())
}

/// The caret goes to the beginning of a line (from 0).
pub(super) fn go_to(e: HWND, line: usize) {
    let at = with(e, |t| t.starts.get(line).copied()).unwrap_or(0) as i32;
    let r = CHARRANGE { cpMin: at, cpMax: at };
    send(e, EM_EXSETSEL, 0, &r as *const _ as isize);
    send(e, EM_SCROLLCARET, 0, 0);
}

/// The characters of a line (from 0) with its end; the last one has none (-1).
pub(super) fn line_range(e: HWND, line: usize) -> CHARRANGE {
    with(e, |t| CHARRANGE { cpMin: t.starts.get(line).map_or(0, |&s| s as i32), cpMax: t.starts.get(line + 1).map_or(-1, |&s| s as i32) })
}

/// How many lines were counted last.
pub(super) fn known(e: HWND) -> usize {
    with(e, |t| t.starts.len())
}
