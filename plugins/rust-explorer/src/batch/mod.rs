//! rust-explorer: "Rename several…": new names for the whole selection by a pattern, find and replace, letter case and
//! extension, with a preview (`dialog.rs`). `plan.rs` makes the names, `run.rs` gives them.

use super::*;

mod dialog;
mod plan;
mod run;
pub(crate) use dialog::Names;
pub(super) use run::{Failed, rename_all};

pub(super) fn label() -> &'static str {
    t!("Переименовать несколько…", "Rename several…", ja: "まとめて名前を変更…", pt: "Renomear vários…", zh: "批量重命名…", es: "Cambiar varios nombres…", de: "Mehrere umbenennen…", fr: "Renommer plusieurs…", tr: "Birden çoğunu yeniden adlandır…", tw: "批次重新命名…", ko: "여러 항목 이름 바꾸기…", uk: "Перейменувати кілька…")
}

fn error_text(from: &Path, to: &Path, e: &std::io::Error) -> String {
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    tf!("Ничего не переименовано: «{}» → «{}»\n{}", "Nothing was renamed: \"{}\" → \"{}\"\n{}", ja: "名前は変更されませんでした: 「{}」 → 「{}」\n{}", pt: "Nada foi renomeado: \"{}\" → \"{}\"\n{}", zh: "未重命名任何项目：“{}” → “{}”\n{}", es: "No se cambió ningún nombre: \"{}\" → \"{}\"\n{}", de: "Es wurde nichts umbenannt: „{}“ → „{}“\n{}", fr: "Rien n’a été renommé : « {} » → « {} »\n{}", tr: "Hiçbir şey yeniden adlandırılmadı: \"{}\" → \"{}\"\n{}", tw: "未重新命名任何項目：「{}」 → 「{}」\n{}", uk: "Нічого не перейменовано: «{}» → «{}»\n{}", name(from), name(to), e)
}

fn taken_text(to: &Path) -> String { undo::already_exists_text(to) }

/// The message for a batch that failed, with the files that did not get their old name back.
pub(super) fn failed_text(f: &Failed) -> String {
    if f.stuck.is_empty() { return f.text.clone(); }
    let list: Vec<String> = f.stuck.iter().take(10).map(|(old, now)| format!("{} → {}", old.display(), now.file_name().unwrap_or_default().to_string_lossy())).collect();
    let more = tf!("Этим файлам не удалось вернуть прежнее имя:\n{}", "These files could not get their old name back:\n{}", ja: "次のファイルは元の名前に戻せませんでした:\n{}", pt: "Estes arquivos não puderam voltar ao nome antigo:\n{}", zh: "以下文件无法恢复原来的名称：\n{}", es: "Estos archivos no pudieron recuperar su nombre anterior:\n{}", de: "Diese Dateien konnten ihren alten Namen nicht zurückbekommen:\n{}", fr: "Ces fichiers n’ont pas pu reprendre leur ancien nom :\n{}", tr: "Bu dosyalar eski adlarını geri alamadı:\n{}", tw: "下列檔案無法恢復原本的名稱：\n{}", uk: "Цим файлам не вдалося повернути попереднє ім'я:\n{}", list.join("\n"));
    if f.text.is_empty() { more } else { format!("{}\n\n{more}", f.text) }
}

/// Whether the selection can be renamed as a batch here. The desktop is left out: its icon places go by name.
pub(super) fn can(dir: &Path, paths: &[PathBuf]) -> bool {
    paths.len() > 1 && !desk() && zipx::split_zip(dir).is_none() && (ui::searching() || !this_pc(dir)) && !paths.iter().any(sh::is_portable) && paths.iter().all(|p| p.is_absolute() && p.file_name().is_some())
}

/// F2 and the Rename button: the dialog for several items, the box in the row for one.
pub(super) fn rename_selected(h: HWND) {
    let (_, dir, paths) = selected();
    if can(&dir, &paths) { start(h, paths) } else { rename_in_row() }
}

/// Opens the name box on the first selected row.
pub(super) fn rename_in_row() {
    if split::current() { return split::rename_first(); }
    let list = ST.with_borrow(|st| st.list);
    let i = put(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
    if i < 0 { return; }
    unsafe { SetFocus(list) };
    put(list, LVM_EDITLABELW, i as usize, 0);
}

/// Asks for the new names and starts the job that gives them.
pub(super) fn start(h: HWND, paths: Vec<PathBuf>) {
    if jobs::busy() { return undo::warn_busy(h); }
    match dialog::ask(h, jobs::outermost(&paths)) { // a search can find a folder and what is in it: its path changes with the folder's
        dialog::Answer::Names(pairs) => if !pairs.is_empty() { jobs::rename_batch(h as isize, pairs); },
        dialog::Answer::First => rename_in_row(),
        dialog::Answer::Cancel => {}
    }
}

/// The names a finished batch gave, to select them after the reload.
pub(super) fn renamed(action: Option<&UndoAction>) -> Vec<PathBuf> {
    match action { Some(UndoAction::Renames(pairs)) => pairs.iter().map(|p| p.1.clone()).collect(), _ => Vec::new() }
}
