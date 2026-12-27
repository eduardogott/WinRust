//! Pages and sections pulled to another place in the tree: onto a folder, or a page before another one.
use super::tree::{entry, names};
use crate::{files, state::*};
use notes_core::store::{arrange, move_to};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use winrust_gui::gui::*;

thread_local!(static WHAT: Cell<HTREEITEM> = const { Cell::new(0) });

pub fn begin(item: HTREEITEM) {
    WHAT.set(item);
    unsafe { SetCapture(main_h()) };
}

fn below(h: HWND, at: (i32, i32)) -> HTREEITEM {
    let t = with(|a| a.tree).unwrap_or(0) as HWND;
    let mut p = POINT { x: at.0, y: at.1 };
    unsafe {
        ClientToScreen(h, &mut p);
        windows_sys::Win32::Graphics::Gdi::ScreenToClient(t, &mut p);
    }
    let mut i = TVHITTESTINFO { pt: p, flags: 0, hItem: 0 };
    send(t, TVM_HITTEST, 0, &mut i as *mut _ as isize)
}

/// true: something is being pulled.
pub fn moved(h: HWND, at: (i32, i32)) -> bool {
    if WHAT.get() == 0 { return false }
    let t = with(|a| a.tree).unwrap_or(0) as HWND;
    send(t, TVM_SELECTITEM, TVGN_DROPHILITE as usize, below(h, at));
    unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND)) };
    // on towards what is out of sight
    let (_, high) = client(t);
    let mut p = POINT { x: at.0, y: at.1 };
    unsafe {
        ClientToScreen(h, &mut p);
        windows_sys::Win32::Graphics::Gdi::ScreenToClient(t, &mut p);
    }
    if p.y < px(12) { send(t, WM_VSCROLL, SB_LINEUP as usize, 0); } else if p.y > high - px(12) { send(t, WM_VSCROLL, SB_LINEDOWN as usize, 0); }
    true
}

pub fn done(h: HWND, at: (i32, i32), dropped: bool) {
    let what = WHAT.replace(0);
    if what == 0 { return }
    let t = with(|a| a.tree).unwrap_or(0) as HWND;
    send(t, TVM_SELECTITEM, TVGN_DROPHILITE as usize, 0);
    let to = below(h, at);
    let (Some(this), Some(to)) = (entry(what), entry(to)) else { return };
    if !dropped || this.path == to.path || !files::store() { return }
    let dir = if to.folder { to.path.clone() } else { to.path.parent().map(Into::into).unwrap_or_default() };
    let r = move_to(&this.path, &dir).and_then(|new| {
        super::moved(&this.path, &new);
        if !this.folder && !to.folder {
            let name = |p: &std::path::Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            // pulled down it comes after the page it is dropped on, else before
            let (all, this, that) = (names(&dir, false), name(&this.path), name(&to.path));
            let at = |n: &String| all.iter().position(|x| x == n);
            let before = match (at(&this), at(&that)) { (Some(a), Some(b)) if a < b => all.get(b + 1), _ => Some(&that) };
            arrange(&dir, &all, &name(&new), before.map(String::as_str))?;
        }
        Ok(new)
    });
    match r {
        Ok(new) => {
            super::now();
            super::tree::choose(&new);
            fresh();
        }
        Err(e) => super::failed(e),
    }
}
