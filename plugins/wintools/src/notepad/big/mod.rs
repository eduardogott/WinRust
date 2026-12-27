//! Files too large for the text control: they are read from the disk as they are looked at, so the size does not matter.
//! One can read, search, go to a line and copy, not change them.
mod draw;
mod find;
mod input;
mod lines;
mod rows;
mod search;
mod text;

use super::codec::Enc;
use super::state::{main_h, status_redraw};
use crate::gui::*;
use rows::{Index, Row};
pub(super) use search::find;
use search::Search;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, atomic::{AtomicBool, Ordering::Relaxed}};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use winrust_common::{t, tf};

const CLASS: &str = "wintools-bigtext";
/// From the threads: more of the file was read; the search ended (lParam: a Box<Option<(u64, usize)>>).
const WM_READ: u32 = WM_APP + 40;
const WM_FOUND: u32 = WM_APP + 41;

/// A place in the text: the row and the character in it.
type Place = (u64, usize);

#[derive(Clone, Copy)]
enum Want {
    Line(u64),
    Bytes(u64, usize),
}

pub(super) struct View {
    h: Cell<isize>,
    path: PathBuf,
    file: File,
    enc: Enc,
    len: u64,
    index: Arc<Mutex<Index>>,
    stop: Arc<AtomicBool>,
    top: Cell<u64>,
    left: Cell<i32>,
    wide: Cell<i32>,
    seen: RefCell<(u64, Vec<Row>)>,
    sel: Cell<Option<(Place, Place)>>,
    drag: Cell<bool>,
    want: Cell<Option<Want>>,
    search: RefCell<Option<Search>>,
}

thread_local!(static VIEWS: RefCell<HashMap<isize, Rc<View>>> = RefCell::new(HashMap::new()));

fn of(h: HWND) -> Option<Rc<View>> {
    VIEWS.with_borrow(|v| v.get(&(h as isize)).cloned())
}

pub(super) fn is(h: HWND) -> bool {
    VIEWS.with_borrow(|v| v.contains_key(&(h as isize)))
}

/// Asked before a tab of the last session comes back: then no message is shown.
pub(super) fn readable(path: &Path) -> bool {
    let mut head = vec![];
    File::open(path).and_then(|f| f.take(1 << 16).read_to_end(&mut head)).is_ok() && rows::sniff(&head).is_some()
}

/// The control that shows `path`. Err: it cannot be read, or (None) it is no text.
pub(super) fn open(parent: HWND, path: &Path) -> Result<(HWND, Enc, bool), Option<std::io::Error>> {
    let mut file = File::open(path).map_err(Some)?;
    let len = file.metadata().map_err(Some)?.len();
    let mut head = vec![];
    file.by_ref().take(1 << 20).read_to_end(&mut head).map_err(Some)?;
    let (enc, bom) = rows::sniff(&head).ok_or(None)?;
    let lf = head.contains(&b'\n') && !head.contains(&b'\r');
    let own = File::open(path).map_err(Some)?; // a second handle: the thread moves its place in the file
    draw::register(CLASS, proc);
    let h = ctl(parent, CLASS, "", WS_VSCROLL | WS_HSCROLL | WS_TABSTOP, 0, 1);
    let (index, stop) = (Arc::new(Mutex::new(Index::default())), Arc::new(AtomicBool::new(false)));
    let view = View { h: Cell::new(h as isize), path: path.into(), file, enc, len, index: index.clone(), stop: stop.clone(), top: Cell::new(0), left: Cell::new(0), wide: Cell::new(0), seen: RefCell::default(), sel: Cell::new(None), drag: Cell::new(false), want: Cell::new(None), search: RefCell::new(None) };
    VIEWS.with_borrow_mut(|v| v.insert(h as isize, Rc::new(view)));
    let to = h as isize;
    std::thread::spawn(move || {
        let mut first = true;
        let _ = Index::build(own, enc, bom, |fresh, now| {
            index.lock().unwrap_or_else(PoisonError::into_inner).add(fresh, now);
            unsafe { PostMessageW(to as HWND, WM_READ, usize::from(std::mem::take(&mut first)), 0) };
            !stop.load(Relaxed)
        });
    });
    Ok((h, enc, lf))
}

impl View {
    fn h(&self) -> HWND {
        self.h.get() as HWND
    }
    fn index(&self) -> MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn rows(&self) -> u64 {
        self.index().rows
    }

    /// The rows from `top` on, from the disk only when others are asked for.
    fn read(&self, top: u64, n: usize) -> Vec<Row> {
        let (from, rows) = &*self.seen.borrow();
        if *from == top && rows.len() >= n {
            return rows[..n].to_vec();
        }
        self.index().rows_at(&self.file, self.enc, top, n).unwrap_or_default()
    }

    fn refresh(&self) {
        self.scroll_bars();
        unsafe { InvalidateRect(self.h(), std::ptr::null(), 0) };
        status_redraw();
    }

    fn scroll_to(&self, top: u64) {
        let last = self.rows().saturating_sub(self.page().max(1) as u64);
        self.top.set(top.min(last));
        self.refresh();
    }

    fn select(&self, from: Place, to: Place) {
        self.sel.set(Some((from, to)));
        let page = self.page() as u64;
        if to.0 < self.top.get() || to.0 >= self.top.get() + page {
            self.scroll_to(to.0.saturating_sub(page / 3));
        }
        self.show_column(from, to);
        self.refresh();
    }

    /// Goes to what was asked for as soon as the reading has come that far.
    fn arrive(&self) {
        let Some(want) = self.want.get() else { return };
        let i = self.index().clone_head();
        let ready = i.whole || match want {
            Want::Line(n) => i.lines > n + 1,
            Want::Bytes(at, n) => i.done > at + n as u64,
        };
        if !ready {
            return;
        }
        self.want.set(None);
        let row = {
            let index = self.index();
            match want {
                Want::Line(n) => index.row_of_line(&self.file, self.enc, n.min(i.lines.saturating_sub(1))),
                Want::Bytes(at, _) => index.row_of_byte(&self.file, self.enc, at),
            }
        };
        let Some(row) = row.ok().flatten() else { return };
        match want {
            Want::Line(_) => self.select((row, 0), (row, 0)),
            Want::Bytes(at, n) => {
                let rows = self.read(row, 2);
                let Some(first) = rows.first() else { return };
                let col = |r: &Row, b: u64| text::units(&r.bytes[..((b - r.at) as usize).min(r.bytes.len())], self.enc).len();
                let end = at + n as u64;
                // a match may go on in the next row of a long line
                let to = match rows.get(1) {
                    Some(next) if end > next.at => (row + 1, col(next, end)),
                    _ => (row, col(first, end)),
                };
                self.select((row, col(first, at)), to);
            }
        }
    }

    /// The byte of a place.
    fn byte(&self, p: Place) -> Option<u64> {
        let r = self.read(p.0, 1);
        r.first().map(|r| r.at + text::byte_of(&r.bytes, self.enc, p.1) as u64)
    }
}

pub(super) fn go_to(h: HWND, line: u64) {
    if let Some(v) = of(h) {
        v.want.set(Some(Want::Line(line)));
        v.arrive();
        status_redraw();
    }
}

/// How many lines there are (so far).
pub(super) fn lines(h: HWND) -> u64 {
    of(h).map_or(0, |v| v.index().lines)
}

pub(super) fn select_all(h: HWND) {
    if let Some(v) = of(h) {
        v.sel.set(Some(((0, 0), (v.rows().saturating_sub(1), rows::ROW))));
        v.refresh();
    }
}

/// The font or the zoom is another one.
pub(super) fn restyle(h: HWND) {
    if let Some(v) = of(h) {
        v.wide.set(0);
        v.scroll_to(v.top.get());
    }
}

/// The first two parts of the status line: the place, and the size or what is going on.
pub(super) fn status(h: HWND) -> Option<[String; 2]> {
    let v = of(h)?;
    let at = v.sel.get().map_or((v.top.get(), 0), |s| s.1);
    let line = v.read(at.0, 1).first().map_or(0, |r| r.line) + 1;
    let place = tf!("Стр {}, стлб {}", "Ln {}, Col {}", tw: "第 {} 行，第 {} 欄", uk: "Ряд {}, стп {}", es: "Lín {}, Col {}", line, at.1 + 1);
    let percent = |n: u64| (n * 100 / v.len.max(1)).min(100);
    let i = v.index().clone_head();
    let second = if let Some(s) = &*v.search.borrow() {
        tf!("Поиск: {}% (Esc — отмена)", "Searching: {}% (Esc to stop)", tw: "搜尋中：{}%（按 Esc 停止）", uk: "Пошук: {}% (Esc — скасувати)", es: "Buscando: {}% (Esc para parar)", percent(s.at.load(Relaxed)))
    } else if !i.whole {
        tf!("Чтение: {}%", "Reading: {}%", tw: "讀取中：{}%", uk: "Читання: {}%", es: "Leyendo: {}%", percent(i.done))
    } else {
        format!("{}, {}", winrust_common::mft::human(v.len), t!("только чтение", "read-only", tw: "唯讀", uk: "лише читання", es: "solo lectura"))
    };
    Some([place, second])
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(v) = of(h) else { return unsafe { DefWindowProcW(h, msg, wp, lp) } };
    match msg {
        WM_READ => {
            v.arrive();
            if wp != 0 || v.seen.borrow().1.len() < v.page() + 1 {
                v.seen.take(); // the first rows have come
                v.refresh();
            } else {
                v.scroll_bars();
                status_redraw();
            }
        }
        WM_FOUND => {
            let found = unsafe { Box::from_raw(lp as *mut Option<(u64, usize)>) };
            v.search.take();
            match *found {
                Some((at, n)) => {
                    v.want.set(Some(Want::Bytes(at, n)));
                    v.arrive();
                }
                None => {
                    status_redraw();
                    super::find::say(super::find::not_found());
                }
            }
            status_redraw();
        }
        WM_NCDESTROY => {
            v.stop.store(true, Relaxed);
            v.stop_search();
            VIEWS.with_borrow_mut(|all| all.remove(&(h as isize)));
            return unsafe { DefWindowProcW(h, msg, wp, lp) };
        }
        WM_PAINT => v.paint(),
        WM_ERASEBKGND => return 1,
        WM_SIZE => v.scroll_to(v.top.get()),
        _ => return v.input(msg, wp, lp).unwrap_or_else(|| unsafe { DefWindowProcW(h, msg, wp, lp) }),
    }
    0
}

#[cfg(test)]
pub(super) fn selected_for_test(h: HWND) -> String {
    String::from_utf16(&of(h).unwrap().selected().unwrap()).unwrap()
}
