//! Choosing several files or a folder, dropped files, the clipboard.
use std::path::PathBuf;
use windows_sys::Win32::UI::{Controls::Dialogs::*, Shell::*};
use winrust_gui::gui::*;

pub fn choose_files(owner: HWND) -> Vec<PathBuf> {
    let mut buf = vec![0u16; 65536];
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = owner;
    o.lpstrFile = buf.as_mut_ptr();
    o.nMaxFile = buf.len() as u32;
    o.Flags = OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT | OFN_EXPLORER;
    if unsafe { GetOpenFileNameW(&mut o) } == 0 {
        return vec![];
    }
    // one file: its path; several: the folder, then the names
    let mut parts = buf.split(|c| *c == 0).take_while(|p| !p.is_empty()).map(|p| PathBuf::from(String::from_utf16_lossy(p)));
    let Some(first) = parts.next() else { return vec![] };
    let rest: Vec<PathBuf> = parts.map(|n| first.join(n)).collect();
    if rest.is_empty() { vec![first] } else { rest }
}

pub fn choose_folder(owner: HWND) -> Option<PathBuf> {
    let mut info: BROWSEINFOW = unsafe { std::mem::zeroed() };
    info.hwndOwner = owner;
    info.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
    let mut path = [0u16; 260];
    unsafe {
        let item = SHBrowseForFolderW(&info);
        if item.is_null() {
            return None;
        }
        let ok = SHGetPathFromIDListW(item, path.as_mut_ptr()) != 0;
        windows_sys::Win32::System::Com::CoTaskMemFree(item as _);
        ok.then(|| from_w(&path).into())
    }
}

pub fn dropped(d: HDROP) -> Vec<PathBuf> {
    unsafe {
        let n = DragQueryFileW(d, u32::MAX, std::ptr::null_mut(), 0);
        let v = (0..n).map(|i| {
            let mut b = vec![0u16; DragQueryFileW(d, i, std::ptr::null_mut(), 0) as usize + 1];
            DragQueryFileW(d, i, b.as_mut_ptr(), b.len() as u32);
            PathBuf::from(from_w(&b))
        });
        let v = v.collect();
        DragFinish(d);
        v
    }
}

pub fn copy(owner: HWND, s: &str) {
    use windows_sys::Win32::{Foundation::GlobalFree, System::{DataExchange::*, Memory::*}};
    let s = w(s);
    unsafe {
        if OpenClipboard(owner) == 0 {
            return;
        }
        EmptyClipboard();
        let g = GlobalAlloc(GMEM_MOVEABLE, s.len() * 2);
        if !g.is_null() {
            std::ptr::copy_nonoverlapping(s.as_ptr(), GlobalLock(g) as *mut u16, s.len());
            GlobalUnlock(g);
            // CF_UNICODETEXT; the clipboard owns the memory from here
            if SetClipboardData(13, g).is_null() {
                GlobalFree(g);
            }
        }
        CloseClipboard();
    }
}
