//! The table of contents on the left.
use crate::sheet;
use crate::state::*;
use pdf_core::links::{Entry, Target};
use winrust_gui::gui::*;

pub const TREE: usize = 91;

pub fn make(h: HWND) -> HWND {
    let t = tree(h, TREE);
    unsafe { ShowWindow(t, SW_HIDE) };
    t
}

pub fn shown() -> bool {
    with(|a| a.options.contents && a.contents.iter().any(|e| !e.title.is_empty())).unwrap_or(false)
}

pub fn fill(all: Vec<Entry>) {
    let Some(t) = with(|a| {
        // an empty one is remembered as such: it is not asked for again
        a.contents = if all.is_empty() { vec![Entry { title: String::new(), depth: 0, to: None }] } else { all.clone() };
        a.tree as HWND
    }) else { return };
    unsafe {
        SendMessageW(t, WM_SETREDRAW, 0, 0);
        SendMessageW(t, TVM_DELETEITEM, 0, TVI_ROOT);
    }
    // the last entry of each depth so far
    let mut above: Vec<HTREEITEM> = vec![TVI_ROOT];
    for (i, e) in all.iter().enumerate() {
        above.truncate(e.depth + 1);
        let parent = above.last().copied().unwrap_or(TVI_ROOT);
        let kids = all.get(i + 1).is_some_and(|n| n.depth > e.depth);
        let n = node(t, parent, if e.title.is_empty() { "—" } else { &e.title }, i as isize, kids);
        above.push(n);
    }
    unsafe { SendMessageW(t, WM_SETREDRAW, 1, 0) };
    crate::wnd::layout(main_h());
}

pub fn chosen(item: HTREEITEM) {
    let i = with(|a| a.tree).and_then(|t| tree_param(t as HWND, item));
    if let Some(Target::Page(p, down)) = i.and_then(|i| with(|a| a.contents.get(i as usize)?.to.clone()).flatten()) {
        go(p, down);
    }
}

/// To a page of the file as it was opened: it may stand elsewhere by now, or be gone.
pub fn go(page: usize, down: f32) {
    with(|a| {
        let main = a.doc.base().map(|m| m.id);
        let at = a.pages().iter().position(|s| Some(s.file.id) == main && s.page == page);
        if let Some(i) = at {
            a.sorting = false;
            a.go_to(i, down);
        }
    });
    sheet::scroll_bars();
    fresh();
}
