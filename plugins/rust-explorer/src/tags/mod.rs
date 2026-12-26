//! Tags: the user's own words on files and folders.
//!
//! Where they are kept. The truth is an NTFS stream of the file (`stream.rs`): it goes along with every rename, move and copy on
//! NTFS, whatever program does it, and the content and the date stay the same. But no drive can be asked "which files have the
//! tag X", FAT and many shares have no streams, and a read-only file takes none. So there is also a list of all tagged files
//! (`index.rs`, `store.rs`) with the number Windows gives each file: it answers searches, fills the left pane, draws the tags
//! beside the names without opening files, and holds the tags alone where the file cannot. A list alone would lose files that
//! are moved to another drive; streams alone could not be listed. The two are brought together when a folder is shown and when
//! a tag is searched (`find.rs`).

pub(crate) mod names;
pub(crate) mod dots;
pub(crate) mod index;
mod store;
mod stream;
mod find;
pub(crate) mod apply;
mod dialog;
mod nav;

use crate::*;
use std::sync::{OnceLock, mpsc};
pub(crate) use dialog::{can, start};
pub(crate) use find::{folder_shown, search};
pub(crate) use nav::{current_row, is_row, put_scope_back, row_clicked, row_menu, rows};
pub(crate) use store::changed_msg;

pub(crate) fn label() -> &'static str { t!("Метки…", "Tags…", ja: "タグ…", pt: "Etiquetas…", zh: "标签…", es: "Etiquetas…", de: "Tags…", fr: "Étiquettes…", tr: "Etiketler…", tw: "標籤…", ko: "태그…", uk: "Мітки…", cs: "Štítky…") }
pub(crate) fn caption() -> &'static str { label().trim_end_matches('…') }

type Work = Box<dyn FnOnce() + Send>;

/// Does `work` after what was asked for before it, away from the window.
fn later(work: impl FnOnce() + Send + 'static) {
    static LINE: OnceLock<mpsc::Sender<Work>> = OnceLock::new();
    let line = LINE.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Work>();
        std::thread::spawn(move || for work in rx { work() });
        tx
    });
    let _ = line.send(Box::new(work));
}

/// The window is made: reads the list.
pub(crate) fn init() { if !desk() { later(find::first_look); } }

/// The list has changed, here or (`from`) in another window's process.
pub(crate) unsafe fn changed(h: HWND, from: usize) {
    if from != store::me() {
        let h = h as isize;
        return later(move || { store::reload(); unsafe { PostMessageW(h as HWND, changed_msg(), store::me(), 0) }; });
    }
    ui::nav_tags(nav::rows);
    unsafe {
        let (list, other) = (ST.with_borrow(|st| st.list), split::list_window());
        for l in [list, other] { if !l.is_null() { InvalidateRect(l, ptr::null(), 0); } }
    }
    details::refresh();
    if let Some(text) = store::notice() { warn(h, &text); }
}

/// The tags of a row, from the list in memory; no file is opened.
pub(crate) fn of(dir: &Path, name: &str) -> Vec<String> {
    let index = store::now();
    if index.len() == 0 { return Vec::new(); }
    dir.join(name).to_str().map_or_else(Vec::new, |p| index.tags(p).to_vec()) // a search hit's name is its whole path
}

/// The tags of a row, for its name's cell and the details pane; "" for none.
pub(crate) fn shown(dir: &Path, name: &str) -> String { of(dir, name).join(" \u{00B7} ") }

/// A file operation is done: the list follows it. `back`: it was undone.
pub(crate) fn followed(action: &undo::UndoAction, back: bool) {
    use undo::UndoAction as A;
    let (pairs, copy) = match action {
        A::Rename { from, to } => (vec![(from.clone(), to.clone())], false),
        A::Move(p) | A::Renames(p) => (p.clone(), false),
        A::Copy(p) if !back => (p.clone(), true),
        _ => return,
    };
    let pairs = if back { pairs.into_iter().map(|(a, b)| (b, a)).collect() } else { pairs };
    later(move || if copy { apply::copied(&pairs) } else { apply::moved(&pairs) });
}
