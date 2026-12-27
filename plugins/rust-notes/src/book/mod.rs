//! The notebooks in the pane on the left: folders with pages. What is shown is what is on the disk.
pub mod drag;
pub mod search;
mod tree;

use crate::{files, names, outline, state::*, texts};
use notes_core::store::{self, Folder};
use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_WANTNUKEWARNING, FOLDERID_Documents, SHFILEOPSTRUCTW, SHFileOperationW};
use winrust_gui::gui::*;

pub use tree::{make, notified, quietly};
pub const SEARCH_BOX: usize = 1092;

fn home() -> PathBuf {
    with(|a| a.options.folder.clone()).filter(|f| !f.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        winrust_common::folders::known(&FOLDERID_Documents).or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from)).unwrap_or_default().join("WinRust Notes")
    })
}

/// The window has come up: the notebooks, and the page that was open last.
pub fn begin() {
    let root = home();
    // the very first time there is one notebook to begin with
    if !root.exists() { _ = std::fs::create_dir_all(root.join(texts::first_book()).join(texts::first_section())) }
    let Some(last) = with(|a| {
        a.root = root.clone();
        a.options.last.clone()
    }) else { return };
    match Folder::read(&root) {
        Ok(f) => with(|a| a.folder = f),
        Err(e) => return say(format!("{}: {e}", root.display())),
    };
    tree::fill();
    let last = root.join(&last);
    let to = if last.is_file() && store::is_page(&last) { Some(last) } else { with(|a| a.folder.all_pages().first().map(|p| p.path.clone())).flatten() };
    if let Some(p) = to { open(&p, None) }
}

pub fn end() {
    with(|a| {
        if let Some(p) = a.path.as_ref().filter(|_| a.book).and_then(|p| p.strip_prefix(&a.root).ok()) { a.options.last = p.to_string_lossy().into_owned() }
        // another window may have changed what this one does not know: only what is its own is written
        let mut o = crate::options::Options::load();
        o.last = if a.book { a.options.last.clone() } else { o.last };
        (o.side, o.zoom) = (a.options.side, a.options.zoom);
        if a.book { o.book_pane = a.options.book_pane } else { o.file_pane = a.options.file_pane }
        o.save();
    });
}

/// Opens a page and shows it in the tree. `at`: what is to be seen in it.
pub fn open(p: &Path, at: Option<(usize, usize)>) {
    if with(|a| a.path.as_deref() == Some(p) && a.open) != Some(true) {
        if !files::leave() { return }
        // the page that is left may have got its name just now, and be the one that is asked for
        if !p.exists() { return again() }
        if !files::load(p) { return }
    }
    if let Some((a, z)) = at {
        with(|s| {
            s.doc.select(a, z);
            s.view.follow(&s.doc);
        });
        fresh();
    }
    tree::mark();
}

/// Reads the folders again; the tree changes only where something is new.
pub fn again() {
    if with(|a| a.book && !a.root.as_os_str().is_empty()) != Some(true) { return }
    let root = with(|a| a.root.clone()).unwrap_or_default();
    crate::later::run(move || Folder::read(&root), |f| {
        let Ok(f) = f else { return };
        // while a search is shown, the tree comes later
        if with(|a| if a.folder != f { a.folder = f; true } else { false }) == Some(true) && !search::on() {
            tree::fill();
            tree::mark();
        }
    });
}

/// The same at once: after something the person did here.
fn now() {
    if let Some(Ok(f)) = with(|a| Folder::read(&a.root)) { with(|a| a.folder = f); }
    search::end();
    tree::fill();
    tree::mark();
}

/// What a command of the tree is about: the page or folder that is chosen there, else the page that is open.
pub fn meant() -> Option<PathBuf> {
    tree::chosen().or_else(|| with(|a| a.path.clone()).flatten())
}

/// The folder for something new.
fn here() -> PathBuf {
    let p = meant().map(|p| if p.is_dir() { p } else { p.parent().map(Path::to_path_buf).unwrap_or_default() });
    let root = with(|a| a.root.clone()).unwrap_or_default();
    match p.filter(|p| p.is_dir() && p.starts_with(&root)) {
        // a page lies in a section, or at least in a notebook
        Some(p) if p != root => p,
        _ => with(|a| a.folder.folders.first().map(|b| b.folders.first().unwrap_or(b).path.clone())).flatten().unwrap_or(root),
    }
}

fn failed(e: std::io::Error) {
    info(main_h(), &format!("{}: {e}", texts::failed()));
}

pub fn new_page() {
    if !files::leave() { return }
    match std::fs::create_dir_all(here()).and_then(|_| store::new_page(&here(), texts::page_name())) {
        Ok(p) => {
            now();
            open(&p, None);
            unsafe { SetFocus(sheet_h()) };
        }
        Err(e) => failed(e),
    }
}

/// `book`: a notebook, at the top; else a section in the chosen one.
pub fn new_folder(book: bool) {
    if with(|a| a.book) != Some(true) { return }
    let root = with(|a| a.root.clone()).unwrap_or_default();
    let title = names::name(if book { names::NEW_BOOK } else { names::NEW_FOLDER }).0;
    let Some(name) = prompt(main_h(), title, "").filter(|n| !n.trim().is_empty()) else { return };
    // sections stand beside each other in their notebook
    let dir = if book { root } else {
        let h = here();
        let first = h.strip_prefix(&root).ok().and_then(|p| p.components().next()).map(|c| root.join(c));
        first.unwrap_or(h)
    };
    match store::new_folder(&dir, &name) {
        Ok(p) => {
            now();
            tree::choose(&p);
        }
        Err(e) => failed(e),
    }
}

/// The page that is open has gone to another place with its folder, or alone.
fn moved(old: &Path, new: &Path) {
    tree::moved(old, new);
    with(|a| {
        let Some(rest) = a.path.as_ref().and_then(|p| p.strip_prefix(old).ok().map(Path::to_path_buf)) else { return };
        a.path = Some(if rest.as_os_str().is_empty() { new.to_path_buf() } else { new.join(rest) });
        a.view.base = a.base().map(Path::to_path_buf);
        a.view.pictures.forget();
        a.view.again();
    });
}

pub fn rename() {
    if with(|a| a.book) != Some(true) { return }
    let Some(p) = meant() else { return };
    let old = if p.is_dir() { p.file_name() } else { p.file_stem() }.unwrap_or_default().to_string_lossy().into_owned();
    let Some(name) = prompt(main_h(), texts::ask_name(), &old).filter(|n| !n.trim().is_empty() && *n != old) else { return };
    if !files::store() { return }
    match store::rename(&p, &name) {
        Ok(n) => {
            moved(&p, &n);
            now();
            if n.is_dir() { tree::choose(&n) }
            fresh();
        }
        Err(e) => failed(e),
    }
}

/// A page that still has the name it was made with takes its first line.
pub fn name_itself() {
    let Some((p, title)) = with(|a| {
        let p = a.path.clone().filter(|_| a.book && a.open)?;
        let stem = p.file_stem()?.to_string_lossy().into_owned();
        let plain = stem.strip_prefix(texts::page_name())?.trim();
        if !(plain.is_empty() || plain.starts_with('(') && plain.ends_with(')') && plain[1..plain.len() - 1].bytes().all(|b| b.is_ascii_digit())) { return None }
        Some((p, store::title_from(a.doc.text())?))
    }).flatten() else { return };
    if let Ok(n) = store::rename(&p, &title) {
        moved(&p, &n);
        now();
        fresh();
    }
}

pub fn remove() {
    if with(|a| a.book) != Some(true) { return }
    let Some(p) = meant().filter(|p| with(|a| *p != a.root) == Some(true)) else { return };
    if !confirm(main_h(), &format!("{}\n\n{}", texts::ask_remove(), p.file_stem().unwrap_or_default().to_string_lossy())) { return }
    if !files::store() { return }
    let mut from = w(&p.to_string_lossy());
    from.push(0); // the list ends with a double NUL
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    (op.hwnd, op.wFunc, op.pFrom, op.fFlags) = (main_h(), FO_DELETE, from.as_ptr(), (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING) as u16);
    unsafe { SHFileOperationW(&mut op) };
    if p.exists() { return now() }
    let gone = with(|a| {
        let gone = a.path.as_ref().is_some_and(|q| q.starts_with(&p));
        if gone {
            a.show(Default::default(), None, Default::default());
            a.open = false;
        }
        gone
    }) == Some(true);
    now();
    if gone { fresh() }
}

/// Up or down among its like.
pub fn shift(down: bool) {
    let Some(p) = tree::chosen() else { return };
    let (Some(dir), folder) = (p.parent(), p.is_dir()) else { return };
    let all = tree::names(dir, folder);
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let Some(i) = all.iter().position(|n| *n == name) else { return };
    let before = if down { if i + 1 >= all.len() { return } all.get(i + 2) } else { let Some(k) = i.checked_sub(1) else { return }; all.get(k) };
    if let Err(e) = store::arrange(dir, &all, &name, before.map(String::as_str)) { return failed(e) }
    now();
    tree::choose(&p);
}

/// Another folder for the notebooks, from now on.
pub fn move_home() {
    if with(|a| a.book) != Some(true) { return }
    let Some(p) = tree::ask_folder(texts::choose_folder()) else { return };
    if !files::leave() { return }
    with(|a| {
        a.options.folder = p.to_string_lossy().into_owned();
        a.options.last.clear();
        a.options.save();
        a.show(Default::default(), None, Default::default());
        a.open = false;
    });
    search::end();
    begin();
    fresh();
}

pub fn to_search() {
    let Some(b) = with(|a| (a.book, a.pane(), a.search_box as HWND)).filter(|b| b.0) else { return };
    if !b.1 { outline::toggle() }
    unsafe { SetFocus(b.2) };
    send(b.2, EM_SETSEL, 0, -1);
}
