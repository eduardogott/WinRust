//! Making two folders alike, as agreed in the comparison. Each step looks at both sides again first and leaves what changed
//! since; a new file is written beside its place and moved there whole; what is replaced or deleted goes to the Recycle Bin.

use super::*;
use super::volume::{copy_file, long_path};
use super::walk::{JobError, JobProduct, spawn};
use crate::exact;
use crate::sync::plan::{Act, Item, Meta};
use crate::undo::UndoAction;
use std::{io, path::{Path, PathBuf}, sync::Arc};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumePathNameW, MOVEFILE_REPLACE_EXISTING, MoveFileExW};

const MOST_SHOWN: usize = 15; // files a message names

pub(crate) struct Sync { pub(crate) left: PathBuf, pub(crate) right: PathBuf, pub(crate) items: Vec<Item>, pub(crate) bin_left: bool, pub(crate) bin_right: bool }

/// The drive of `p` keeps deleted files: a fixed disk of this computer with a Recycle Bin.
pub(crate) fn has_bin(p: &Path) -> bool {
    use windows_sys::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
    let (path, mut root) = (long_path(p), [0u16; 261]);
    unsafe {
        if GetVolumePathNameW(path.as_ptr(), root.as_mut_ptr(), root.len() as u32) == 0 { return false; }
        // the \\?\ form long paths take is not one the shell knows
        let plain: Vec<u16> = String::from_utf16_lossy(&root).trim_end_matches('\0').trim_start_matches(r"\\?\").encode_utf16().chain([0]).collect();
        let mut info: SHQUERYRBINFO = std::mem::zeroed();
        info.cbSize = size_of::<SHQUERYRBINFO>() as u32;
        GetDriveTypeW(plain.as_ptr()) == 3 && SHQueryRecycleBinW(plain.as_ptr(), &mut info) >= 0 // DRIVE_FIXED
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Left { Changed, Error(String) }

impl From<io::Error> for Left { fn from(e: io::Error) -> Self { Left::Error(e.to_string()) } }

/// `rel` under `root` is still as it was seen (None: not there), and no folder on the way has become a link.
fn stands(root: &Path, rel: &Path, was: Option<Meta>) -> Result<(), Left> {
    // a drive that went away must not look like a folder without the file
    exact::read_dir(root)?;
    let mut path = root.to_path_buf();
    let mut parts = rel.components().peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        match exact::symlink_metadata(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return if was.is_none() { Ok(()) } else { Err(Left::Changed) },
            Err(e) => return Err(e.into()),
            Ok(m) if m.file_type().is_symlink() => return Err(Left::Changed),
            Ok(m) if parts.peek().is_none() => return if was == Some(crate::sync::scan::meta(&m)) { Ok(()) } else { Err(Left::Changed) },
            Ok(m) if !m.is_dir() => return Err(Left::Changed),
            Ok(_) => {}
        }
    }
    Err(Left::Changed)
}

fn move_to(from: &Path, to: &Path, replace: bool) -> io::Result<()> {
    let ok = unsafe { MoveFileExW(long_path(from).as_ptr(), long_path(to).as_ptr(), if replace { MOVEFILE_REPLACE_EXISTING } else { 0 }) };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}

/// One side of a step: the folder, what stood there when compared, whether its drive has a bin.
#[derive(Clone, Copy)]
struct Side<'a> { root: &'a Path, was: Option<Meta>, bin: bool }

fn put(from: Side, to: Side, rel: &Path, n: usize, p: &Progress, recycle: &mut dyn FnMut(&Path) -> Result<(), Left>) -> Result<(), Left> {
    let (src, dst) = (from.root.join(rel), to.root.join(rel));
    let both = || stands(from.root, rel, from.was).and_then(|()| stands(to.root, rel, to.was));
    both()?;
    let Some(meta) = from.was else { return Err(Left::Changed) };
    if meta.dir { return Ok(exact::create_dir_all(&dst)?); }
    let dir = dst.parent().ok_or(Left::Changed)?;
    exact::create_dir_all(dir)?;
    let temp = dir.join(format!(".winrust-sync-{}-{n}.tmp", std::process::id()));
    let done = (|| {
        copy_file(&src, &temp, meta.size, false, p)?;
        both()?;
        if to.was.is_some() && to.bin {
            recycle(&dst)?;
            return Ok(move_to(&temp, &dst, false)?);
        }
        Ok(move_to(&temp, &dst, to.was.is_some())?)
    })();
    if done.is_err() { discard(&temp); } // ours: no half file stays
    done
}

/// The copy takes over a read-only mark, which would keep it from being removed.
fn discard(temp: &Path) {
    if let Ok(m) = exact::symlink_metadata(temp) {
        let mut marks = m.permissions();
        #[allow(clippy::permissions_set_readonly_false)] // Windows only: it is the read-only mark
        marks.set_readonly(false);
        let _ = exact::set_permissions(temp, marks);
    }
    let _ = exact::remove_file(temp);
}

/// Deletes the file at `rel` on the side `gone`, while the other side still has none.
fn delete(gone: Side, other: Side, rel: &Path, recycle: &mut dyn FnMut(&Path) -> Result<(), Left>) -> Result<(), Left> {
    stands(other.root, rel, None)?;
    stands(gone.root, rel, gone.was)?;
    let path = gone.root.join(rel);
    // a folder goes only when nothing is left in it: there is nothing to keep then
    if gone.was.is_some_and(|m| m.dir) { return Ok(exact::remove_dir(&path)?); }
    if gone.bin { recycle(&path) } else { Ok(exact::remove_file(&path)?) }
}

#[derive(Default)]
pub(super) struct Report { pub(super) done: usize, pub(super) copied: Vec<(PathBuf, PathBuf)>, pub(super) removed: bool, pub(super) left: Vec<(PathBuf, Left)> }

/// Copies first, then deletions of files, then of the folders they leave empty, the deepest first.
pub(super) fn run(s: &Sync, p: &Progress, recycle: &mut dyn FnMut(&Path) -> Result<(), Left>) -> Report {
    let order = |i: &Item| match (i.act, i.left.or(i.right).is_some_and(|m| m.dir)) {
        (Act::CopyLeft | Act::CopyRight, _) => 0,
        (Act::DeleteLeft | Act::DeleteRight, false) => 1,
        _ => 2,
    };
    let mut steps: Vec<&Item> = s.items.iter().filter(|i| i.act != Act::Nothing).collect();
    steps.sort_by_key(|i| (order(i), if order(i) == 2 { usize::MAX - i.rel.components().count() } else { 0 }));
    p.total_files.store(steps.len() as u64, Relaxed);
    let mut r = Report::default();
    for (n, i) in steps.into_iter().enumerate() {
        if !p.wait() { break; }
        p.set_current(&i.rel);
        let l = Side { root: &s.left, was: i.left, bin: s.bin_left };
        let right = Side { root: &s.right, was: i.right, bin: s.bin_right };
        let (from, to) = if matches!(i.act, Act::CopyLeft | Act::DeleteRight) { (right, l) } else { (l, right) };
        let result = match i.act {
            Act::CopyLeft | Act::CopyRight => put(from, to, &i.rel, n, p, recycle),
            // `from` is the side that lacks the file here
            _ => delete(to_delete(i.act, l, right).0, to_delete(i.act, l, right).1, &i.rel, recycle),
        };
        match result {
            Ok(()) => {
                r.done += 1;
                if matches!(i.act, Act::CopyLeft | Act::CopyRight) && to.was.is_none() && from.was.is_some_and(|m| !m.dir) { r.copied.push((from.root.join(&i.rel), to.root.join(&i.rel))); } else if !from.was.is_some_and(|m| m.dir && to.was.is_none() && matches!(i.act, Act::CopyLeft | Act::CopyRight)) { r.removed = true; }
            }
            Err(_) if p.cancelled() => break,
            Err(e) => r.left.push((i.rel.clone(), e)),
        }
        p.files.fetch_add(1, Relaxed);
    }
    r
}

/// (the side that loses the file, the side that lacks it)
fn to_delete<'a>(act: Act, left: Side<'a>, right: Side<'a>) -> (Side<'a>, Side<'a>) { if act == Act::DeleteLeft { (left, right) } else { (right, left) } }

fn message(r: &Report, total: usize, cancelled: bool) -> Option<String> {
    let mut text = Vec::new();
    if cancelled { text.push(tf!("Остановлено. Сделано: {} из {}.", "Stopped. Done: {} of {}.", ja: "中止しました。完了: {} / {}。", pt: "Interrompido. Feito: {} de {}.", zh: "已停止。完成：{} / {}。", es: "Detenido. Hecho: {} de {}.", de: "Abgebrochen. Erledigt: {} von {}.", fr: "Arrêté. Fait : {} sur {}.", tw: "已停止。完成：{} / {}。", uk: "Зупинено. Виконано: {} з {}.", r.done, total)); }
    if !r.left.is_empty() {
        text.push(tf!("Пропущено: {}.", "Left as they were: {}.", ja: "変更しなかった項目: {}。", pt: "Não alterados: {}.", zh: "未处理：{}。", es: "Sin cambiar: {}.", de: "Unverändert gelassen: {}.", fr: "Laissés tels quels : {}.", tw: "未處理：{}。", uk: "Пропущено: {}.", r.left.len()));
        let changed = t!("изменился после сравнения", "changed since the comparison", ja: "比較後に変更されました", pt: "mudou depois da comparação", zh: "比较后已更改", es: "cambió después de la comparación", de: "seit dem Vergleich geändert", fr: "modifié depuis la comparaison", tw: "比較後已變更", uk: "змінився після порівняння");
        text.extend(r.left.iter().take(MOST_SHOWN).map(|(rel, why)| format!("{}: {}", rel.display(), match why { Left::Changed => changed.to_string(), Left::Error(e) => e.clone() })));
        if r.left.len() > MOST_SHOWN { text.push(format!("… +{}", r.left.len() - MOST_SHOWN)); }
    }
    (!text.is_empty()).then(|| text.join("\n"))
}

pub fn sync(h: isize, s: Sync) -> bool {
    let what = t!("Синхронизация папок", "Synchronizing folders", ja: "フォルダーを同期中", pt: "Sincronizando pastas", zh: "正在同步文件夹", es: "Sincronizando carpetas", de: "Ordner werden synchronisiert", fr: "Synchronisation des dossiers", tw: "正在同步資料夾", uk: "Синхронізація тек").to_string();
    spawn(h, what, move |p: &Arc<Progress>| {
        crate::sh::init();
        let mut recycle = |path: &Path| -> Result<(), Left> {
            // the shell would take another file for a name it cannot say
            if exact::beyond_shell(path) { return Err(Left::Error(t!("это имя нельзя переместить в Корзину", "a file of this name can't go to the Recycle Bin", ja: "この名前のファイルはごみ箱に移動できません", pt: "um arquivo com este nome não pode ir para a Lixeira", zh: "此名称的文件无法移至回收站", es: "un archivo con este nombre no puede ir a la Papelera", de: "eine Datei dieses Namens kann nicht in den Papierkorb", fr: "un fichier de ce nom ne peut pas aller à la Corbeille", tw: "此名稱的檔案無法移至資源回收筒", uk: "файл із такою назвою не можна перемістити до Кошика").into())); }
            let done = crate::sh::delete_recycle(h as *mut _, &path.to_path_buf(), true, p.clone());
            match done.outcome {
                crate::sh::Outcome::Failed(e) => Err(Left::Error(e)),
                _ if exact::symlink_metadata(path).is_ok() => Err(Left::Error(t!("не перемещено в Корзину", "not moved to the Recycle Bin", ja: "ごみ箱に移動されませんでした", pt: "não foi para a Lixeira", zh: "未移至回收站", es: "no se movió a la Papelera", de: "nicht in den Papierkorb verschoben", fr: "non déplacé vers la Corbeille", tw: "未移至資源回收筒", uk: "не переміщено до Кошика").into())),
                _ => Ok(()),
            }
        };
        let sizes = s.items.iter().filter_map(|i| match i.act { Act::CopyRight => i.left, Act::CopyLeft => i.right, _ => None });
        p.total_bytes.store(sizes.map(|m| m.size).sum(), Relaxed);
        let r = run(&s, p, &mut recycle);
        let text = message(&r, s.items.iter().filter(|i| i.act != Act::Nothing).count(), p.cancelled());
        // only new files can be taken back as one; what was replaced or deleted is in the bin
        let undo = (!r.removed && !r.copied.is_empty()).then_some(UndoAction::Copy(r.copied));
        match (undo, text) {
            (Some(undo), Some(text)) => Ok(JobProduct::Partial(undo, text)),
            (Some(undo), None) => Ok(JobProduct::Undo(undo)),
            (None, Some(message)) => Err(JobError { message, invalidate_undo: r.removed }),
            (None, None) if r.removed => Ok(JobProduct::Invalidate),
            (None, None) => Ok(JobProduct::None),
        }
    })
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
