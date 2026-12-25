use super::*;
use super::walk::{JobProduct, spawn};
use crate::tags::apply::{self, Change};
use std::path::PathBuf;

const MOST_SHOWN: usize = 12; // files a message names

fn what() -> String { t!("Запись меток", "Saving tags", ja: "タグを保存中", pt: "Salvando etiquetas", zh: "正在保存标签", es: "Guardando etiquetas", de: "Tags werden gespeichert", fr: "Enregistrement des étiquettes", tr: "Etiketler kaydediliyor", tw: "正在儲存標籤", uk: "Запис міток").into() }

fn failed_text(all: &[String]) -> String {
    let mut text = all.iter().take(MOST_SHOWN).cloned().collect::<Vec<_>>().join("\n");
    if all.len() > MOST_SHOWN { text += &format!("\n… +{}", all.len() - MOST_SHOWN); }
    tf!("Не удалось изменить метки:\n{}", "Couldn't change the tags of:\n{}", ja: "タグを変更できませんでした:\n{}", pt: "Não foi possível alterar as etiquetas de:\n{}", zh: "无法更改以下项目的标签：\n{}", es: "No se pudieron cambiar las etiquetas de:\n{}", de: "Die Tags konnten nicht geändert werden:\n{}", fr: "Impossible de modifier les étiquettes de :\n{}", tr: "Şunların etiketleri değiştirilemedi:\n{}", tw: "無法變更下列項目的標籤：\n{}", uk: "Не вдалося змінити мітки:\n{}", text)
}

/// Adds and removes tags of `paths`.
pub fn set_tags(h: isize, paths: Vec<PathBuf>, change: Change) -> bool {
    spawn(h, what(), move |p| {
        p.total_files.store(paths.len() as u64, Relaxed);
        let failed = apply::set(&paths, &change, |f, n| { p.set_current(f); p.files.store(n, Relaxed); p.wait() }).map_err(|e| failed_text(&[e]))?;
        if !failed.is_empty() { return Err(failed_text(&failed).into()); }
        if !p.cancelled() { p.files.store(paths.len() as u64, Relaxed); }
        Ok(JobProduct::None)
    })
}

/// Renames a tag on every file that has it (`count` of them), or takes it off them all.
pub fn rename_tag(h: isize, from: String, to: Option<String>, count: usize) -> bool {
    spawn(h, what(), move |p| {
        p.total_files.store(count as u64, Relaxed);
        apply::rename(&from, to.as_deref(), |f, n| { p.set_current(f); p.files.store(n, Relaxed); p.wait() }).map_err(|e| failed_text(&[e]))?;
        if !p.cancelled() { p.files.store(count as u64, Relaxed); }
        Ok(JobProduct::None)
    })
}
