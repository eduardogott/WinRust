//! The tree itself: filling it, what is chosen in it, its keys and its menu. The headings of a file are shown in the same one.
use super::{drag, open, search};
use crate::names::{DOWN, UP};
use crate::{commands, edit, menus, outline, state::*};
use notes_core::store::Folder;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW, DefSubclassProc, SHBrowseForFolderW, SHGetPathFromIDListW, SetWindowSubclass};
use winrust_gui::gui::*;

pub const TREE: usize = 1093;

/// What a line of the tree stands for: a folder, a page, or a place in a page that was found.
#[derive(Clone)]
pub struct Entry { pub path: PathBuf, pub folder: bool, pub item: HTREEITEM, pub at: Option<(usize, usize)> }

thread_local! {
    static ALL: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    /// The tree is being changed by the program, not by the person.
    static QUIET: Cell<bool> = const { Cell::new(false) };
    /// `OPEN` is right as it is, for the next time the tree is filled.
    static KEEP: Cell<bool> = const { Cell::new(false) };
    /// Folders the person has closed or opened.
    static OPEN: RefCell<Option<HashSet<PathBuf>>> = const { RefCell::new(None) };
}

fn tree_h() -> HWND {
    with(|a| a.tree).unwrap_or(0) as HWND
}

pub fn make(h: HWND) -> HWND {
    let t = tree(h, TREE);
    unsafe {
        let style = GetWindowLongW(t, GWL_STYLE) as u32 & !TVS_HASLINES | TVS_FULLROWSELECT;
        SetWindowLongW(t, GWL_STYLE, style as i32);
        SetWindowSubclass(t, Some(proc), 1, 0);
    }
    t
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    if (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) && key(wp as u16) { return 0 }
    if msg == WM_CHAR && matches!(wp, 13 | 27) { return 0 } // no sound
    unsafe { DefSubclassProc(h, msg, wp, lp) }
}

fn key(k: u16) -> bool {
    let book = with(|a| a.book) == Some(true);
    match k {
        VK_RETURN | VK_ESCAPE => _ = unsafe { SetFocus(sheet_h()) },
        VK_DELETE if book => super::remove(),
        VK_APPS if book => menu(),
        _ => match edit::keys::shortcut(k) {
            Some(c @ (UP | DOWN)) if book => super::shift(c == DOWN),
            // what is about letters is not for the tree
            Some(c) if c < crate::names::UNDO || c > crate::names::ALL && c < crate::names::H0 || c >= crate::names::SOURCE => commands::command(c),
            _ => return false,
        },
    }
    true
}

/// Fills a tree without a sign of life from it.
pub fn quietly(t: HWND, f: impl FnOnce()) {
    QUIET.set(true);
    send(t, WM_SETREDRAW, 0, 0);
    send(t, TVM_DELETEITEM, 0, TVI_ROOT);
    f();
    send(t, WM_SETREDRAW, 1, 0);
    unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(t, std::ptr::null(), 1) };
    QUIET.set(false);
}

fn add(t: HWND, parent: HTREEITEM, label: &str, path: &Path, folder: bool, kids: bool, at: Option<(usize, usize)>) -> HTREEITEM {
    let i = ALL.with_borrow(Vec::len);
    let item = node(t, parent, label, i as isize, kids);
    ALL.with_borrow_mut(|a| a.push(Entry { path: path.to_path_buf(), folder, item, at }));
    item
}

fn put(t: HWND, parent: HTREEITEM, f: &Folder, deep: usize) {
    for g in &f.folders {
        let n = add(t, parent, &g.name, &g.path, true, !(g.folders.is_empty() && g.pages.is_empty()), None);
        put(t, n, g, deep + 1);
        // the first time the notebooks are open and their sections closed, when there are many
        let shown = OPEN.with_borrow(|o| o.as_ref().map_or(deep == 0 || f.folders.len() < 6, |o| o.contains(&g.path)));
        if shown { expand(t, n) }
    }
    for p in &f.pages { add(t, parent, &p.title, &p.path, false, false, None); }
}

pub fn fill() {
    let (t, Some(f)) = (tree_h(), with(|a| a.folder.clone())) else { return };
    let first = ALL.with_borrow(Vec::is_empty);
    if !first && !search::on() && !KEEP.replace(false) { remember() }
    ALL.set(Vec::new());
    quietly(t, || put(t, TVI_ROOT, &f, 0));
    remember();
}

fn is_open(t: HWND, item: HTREEITEM) -> bool {
    send(t, TVM_GETITEMSTATE, item as usize, TVIS_EXPANDED as isize) as u32 & TVIS_EXPANDED != 0
}

fn remember() {
    let t = tree_h();
    let now: HashSet<PathBuf> = ALL.with_borrow(|a| a.iter().filter(|e| e.folder && is_open(t, e.item)).map(|e| e.path.clone()).collect());
    OPEN.set(Some(now));
}

/// A folder that goes somewhere else stays open there.
pub fn moved(old: &Path, new: &Path) {
    if !search::on() { remember() }
    OPEN.with_borrow_mut(|o| if let Some(o) = o {
        *o = o.drain().map(|p| p.strip_prefix(old).map(|r| if r.as_os_str().is_empty() { new.to_path_buf() } else { new.join(r) }).unwrap_or(p)).collect();
    });
    KEEP.set(true);
}

/// Pages that were found, in place of the notebooks.
pub fn found(all: Vec<notes_core::store::Hit>, none: &str) {
    if !search::on() { remember() }
    let t = tree_h();
    ALL.set(Vec::new());
    quietly(t, || {
        if all.is_empty() { node(t, TVI_ROOT, none, -1, false); }
        for h in &all {
            let n = add(t, TVI_ROOT, &h.title, &h.path, false, !h.piece.is_empty(), Some(h.at));
            if !h.piece.is_empty() {
                add(t, n, &h.piece, &h.path, false, false, Some(h.at));
                expand(t, n);
            }
        }
    });
}

pub fn chosen() -> Option<PathBuf> {
    let t = tree_h();
    let i = tree_param(t, tree_next(t, TVGN_CARET, 0))?;
    ALL.with_borrow(|a| a.get(usize::try_from(i).ok()?).map(|e| e.path.clone()))
}

pub fn choose(p: &Path) {
    let Some(item) = ALL.with_borrow(|a| a.iter().find(|e| e.path == p).map(|e| e.item)) else { return };
    QUIET.set(true);
    send(tree_h(), TVM_SELECTITEM, TVGN_CARET as usize, item);
    QUIET.set(false);
}

/// The page that is open is the one that is chosen.
pub fn mark() {
    if search::on() { return }
    if let Some(p) = with(|a| a.path.clone()).flatten() { choose(&p) }
}

/// The names in a folder in the order they are shown.
pub fn names(dir: &Path, folder: bool) -> Vec<String> {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    with(|a| a.folder.find(dir).map(|f| if folder { f.folders.iter().map(|g| name(&g.path)).collect() } else { f.pages.iter().map(|p| name(&p.path)).collect() })).flatten().unwrap_or_default()
}

pub fn entry(item: HTREEITEM) -> Option<Entry> {
    ALL.with_borrow(|a| a.iter().find(|e| e.item == item).cloned())
}

fn menu() {
    let page = chosen().is_some_and(|p| p.is_file());
    match menus::tree(page) {
        0 => {}
        c @ (UP | DOWN) => super::shift(c == DOWN),
        c => commands::command(c),
    }
}

pub fn notified(lp: LPARAM) -> LRESULT {
    let (id, code) = notification(lp);
    if id != TREE || QUIET.get() { return 0 }
    match code {
        TVN_SELCHANGEDW => {
            let n = unsafe { &*(lp as *const NMTREEVIEWW) };
            // only what the person chose, not what filling the tree does
            if n.action == TVC_UNKNOWN { return 0 }
            let i = n.itemNew.lParam;
            if with(|a| a.book) != Some(true) { outline::chosen(i as usize) } else if let Some(e) = usize::try_from(i).ok().and_then(|i| ALL.with_borrow(|a| a.get(i).cloned())).filter(|e| !e.folder) { open(&e.path, e.at) }
        }
        NM_RCLICK if with(|a| a.book) == Some(true) => {
            let t = tree_h();
            let mut p = TVHITTESTINFO { pt: POINT { x: 0, y: 0 }, flags: 0, hItem: 0 };
            unsafe {
                GetCursorPos(&mut p.pt);
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(t, &mut p.pt);
            }
            let item = send(t, TVM_HITTEST, 0, &mut p as *mut _ as isize);
            QUIET.set(true);
            send(t, TVM_SELECTITEM, TVGN_CARET as usize, item);
            QUIET.set(false);
            menu();
            mark();
            return 1;
        }
        TVN_BEGINDRAGW if !search::on() && with(|a| a.book) == Some(true) => drag::begin(unsafe { (*(lp as *const NMTREEVIEWW)).itemNew.hItem }),
        _ => {}
    }
    0
}

pub fn ask_folder(title: &str) -> Option<PathBuf> {
    let title = w(title);
    let info = BROWSEINFOW { hwndOwner: main_h(), lpszTitle: title.as_ptr(), ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE, ..unsafe { std::mem::zeroed() } };
    unsafe {
        let item = SHBrowseForFolderW(&info);
        if item.is_null() { return None }
        let mut b = [0u16; 1024];
        let ok = SHGetPathFromIDListW(item, b.as_mut_ptr()) != 0;
        CoTaskMemFree(item.cast());
        ok.then(|| from_w(&b).into())
    }
}
