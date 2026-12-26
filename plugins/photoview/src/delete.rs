//! Del: the file goes to the Recycle Bin.
use crate::{APP, loading::load, wide};
use std::path::Path;
use windows_sys::Win32::{Foundation::HWND, UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, SHFILEOPSTRUCTW, SHFileOperationW}};

/// Moves the current file to the Recycle Bin (Explorer asks first) and shows the next picture.
pub(crate) fn current(hwnd: HWND) {
    // the previous picture stays on screen while the next one decodes: never delete what was not shown yet
    let Some(p) = APP.with_borrow(|a| a.files.get(a.idx).filter(|_| !a.loading()).cloned()) else { return };
    if ask(hwnd, &p) {
        APP.with_borrow_mut(|a| {
            a.files.remove(a.idx);
            a.idx = a.idx.min(a.files.len().saturating_sub(1));
            a.img = None;
        });
        load(hwnd);
    }
}

/// To the Recycle Bin, with Explorer's own question. True: it is gone.
pub(crate) fn ask(hwnd: HWND, p: &Path) -> bool {
    let mut from = wide(&p.to_string_lossy());
    from.push(0); // the list ends with a double NUL
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    (op.hwnd, op.wFunc, op.pFrom, op.fFlags) = (hwnd, FO_DELETE, from.as_ptr(), FOF_ALLOWUNDO as u16);
    unsafe { SHFileOperationW(&mut op) == 0 && op.fAnyOperationsAborted == 0 }
}
