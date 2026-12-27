//! The window: `main_window.rs` (the window and its commands), `programs.rs` (the list itself), `flow.rs` (uninstalling and looking for leftovers), `found.rs`
//! (what was left), `sheet.rs` (the modal window with a list), `ask.rs` (the question before a removal), `table.rs`
//! (list view calls), `rows.rs` (what is listed, pure), `icons.rs`.
pub mod ask;
mod flow;
mod found;
mod icons;
mod main_window;
mod programs;
pub mod rows;
mod sheet;
mod table;
mod updates;

use crate::{left::{Finding, subject::Subject}, remove, uninst};
use winrust_gui::gui::*;

/// What a worker thread tells a window.
pub enum Msg {
    Rows(Vec<rows::Row>),
    /// Of which reading of the list, for which row, and the icon (the receiver's to destroy).
    Icon(usize, usize, isize),
    Sizes,
    Waiting,
    Ended(Box<Subject>, Result<uninst::End, uninst::Fail>),
    StoreRemoved(Box<Subject>, Result<(), String>),
    /// Each finding with whether only an administrator can remove it.
    Found(Box<Subject>, Vec<(Finding, bool)>),
    Removed(Result<remove::Report, String>),
    /// What winget can update; then, per row of that list, how it goes.
    Updates(Result<Vec<crate::winget::parse::Update>, String>),
    UpdateStarted(usize),
    UpdateSkipped(usize),
    UpdateDone(usize, Result<(), String>),
    UpdatesEnd,
}

pub const WM_WORK: u32 = WM_APP + 1;

/// Hands `m` to the window; false when it is gone (an icon in it is destroyed then).
pub fn post(window: isize, m: Msg) -> bool {
    let p = Box::into_raw(Box::new(m));
    if unsafe { PostMessageW(window as HWND, WM_WORK, 0, p as isize) } != 0 {
        return true;
    }
    if let Msg::Icon(.., icon) = *unsafe { Box::from_raw(p) } {
        unsafe { DestroyIcon(icon as HICON) };
    }
    false
}

/// The message of a WM_WORK.
///
/// # Safety
/// `lp` is what `post` sent, taken once.
pub unsafe fn taken(lp: LPARAM) -> Msg {
    *unsafe { Box::from_raw(lp as *mut Msg) }
}

/// A folder in the file manager. Only a folder: a file given to it would be started.
pub fn open_folder(path: &std::path::Path) {
    if path.is_absolute() && path.is_dir() {
        let _ = std::process::Command::new(winrust_common::launch::system_program("explorer.exe")).arg(path).spawn();
    }
}

pub fn open_backups(owner: HWND) {
    match remove::backup::home().filter(|d| d.is_dir()) {
        Some(d) => open_folder(&d),
        None => info(owner, winrust_common::t!("Копий пока нет.", "There are no backups yet.", ja: "バックアップはまだありません。", pt: "Ainda não há backups.", zh: "还没有备份。", es: "Aún no hay copias.", de: "Es gibt noch keine Sicherungen.", fr: "Aucune sauvegarde pour l’instant.", tr: "Henüz yedek yok.", tw: "目前尚無備份。", ko: "아직 백업이 없습니다.", uk: "Копій поки немає.")),
    }
}

pub fn run() {
    main_window::run();
}
