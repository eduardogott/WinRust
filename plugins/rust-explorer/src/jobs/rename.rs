use super::*;
use super::walk::{JobProduct, spawn};
use std::path::PathBuf;
use crate::{batch, undo::UndoAction};

/// Gives a batch of files their new names (all or none), as one step of the undo history.
pub fn rename_batch(h: isize, pairs: Vec<(PathBuf, PathBuf)>) -> bool {
    let what = t!("Переименование", "Renaming", ja: "名前を変更中", pt: "Renomeando", zh: "正在重命名", es: "Cambiando nombres", de: "Umbenennen", fr: "Changement de nom", tr: "Yeniden adlandırılıyor", tw: "正在重新命名", uk: "Перейменування").to_string();
    spawn(h, what, move |p| {
        p.total_files.store(pairs.len() as u64, Relaxed);
        let done = batch::rename_all(&pairs, |a, b| { p.set_current(a); crate::recycle::move_no_replace(a, b) }, |n| { p.files.store(n as u64, Relaxed); p.wait() });
        match done {
            Ok(true) => { p.files.store(pairs.len() as u64, Relaxed); Ok(JobProduct::Undo(UndoAction::Renames(pairs))) }
            Ok(false) => Ok(JobProduct::None),
            Err(f) if f.stuck.is_empty() => Err(f.text.into()),
            Err(f) => { let text = batch::failed_text(&f); Ok(JobProduct::Partial(UndoAction::Renames(f.stuck), text)) }
        }
    })
}
