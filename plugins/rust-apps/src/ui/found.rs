//! What a removed program left behind: tick, look, remove.
use super::{Msg, ask, open_backups, open_folder, post, sheet::{CLOSE, Event, Sheet}, table};
use crate::{left::{Finding, Item, Kind}, remove};
use std::path::{Path, PathBuf};
use winrust_common::{programs::size_text, proc, t, tf};
use winrust_gui::gui::*;

const REMOVE: usize = 10;
const FOLDER: usize = 11;
const BACKUP: usize = 12;

fn size(bytes: Option<u64>) -> String {
    bytes.map_or(String::new(), |b| if b == 0 { "0 KB".into() } else { size_text(b.div_ceil(1024).min(u32::MAX as u64) as u32) })
}

fn sureness(sure: bool) -> &'static str {
    if sure {
        t!("точно", "sure", pt: "certo", es: "seguro", de: "sicher", fr: "sûr", tw: "確定", uk: "точно")
    } else {
        t!("возможно", "maybe", pt: "talvez", es: "quizá", de: "vielleicht", fr: "peut-être", tw: "可能", uk: "можливо")
    }
}

/// The folder to show for an item; None for what is in the registry or the scheduler.
fn place_of(item: &Item) -> Option<PathBuf> {
    match item.kind {
        Kind::Folder | Kind::Menu => Some(item.path.clone().into()),
        Kind::Link => Path::new(&item.path).parent().map(Path::to_path_buf),
        _ => None,
    }
}

/// Shows the findings until the window is closed. `list`: each with whether only an administrator can remove it.
pub fn show(owner: HWND, label: &str, list: Vec<(Finding, bool)>) {
    let title = tf!("Остатки: {label}", "Leftovers: {label}", pt: "Restos: {label}", es: "Restos: {label}", de: "Reste: {label}", fr: "Restes : {label}", tw: "殘留項目：{label}", uk: "Залишки: {label}");
    let intro = t!("Отмечено то, что точно принадлежит программе. Остальное проверьте сами, прежде чем отмечать. Папки и ярлыки уйдут в корзину, разделы реестра сначала сохраняются.", "Ticked: what certainly belongs to the program. Check the rest yourself before ticking it. Folders and shortcuts go to the Recycle Bin; registry keys are saved first.", pt: "Marcado: o que certamente é do programa. Confira o resto antes de marcar. Pastas e atalhos vão para a Lixeira; chaves do Registro são salvas antes.", es: "Marcado: lo que seguro es del programa. Revise el resto antes de marcarlo. Las carpetas y accesos directos van a la Papelera; las claves se guardan antes.", de: "Angehakt ist, was sicher zum Programm gehört. Prüfen Sie den Rest, bevor Sie ihn anhaken. Ordner und Verknüpfungen kommen in den Papierkorb, Schlüssel werden vorher gesichert.", fr: "Coché : ce qui appartient sûrement au programme. Vérifiez le reste avant de le cocher. Dossiers et raccourcis vont à la Corbeille ; les clés sont d’abord sauvegardées.", tw: "已勾選確定屬於該程式的項目。其他項目請自行確認後再勾選。資料夾與捷徑移至資源回收筒，登錄機碼會先備份。", uk: "Позначено те, що точно належить програмі. Решту перевірте самі, перш ніж позначати. Папки та ярлики підуть у кошик, розділи реєстру спершу зберігаються.");
    let cols = [
        (t!("Что найдено", "Found", pt: "Encontrado", es: "Encontrado", de: "Gefunden", fr: "Trouvé", tw: "找到的項目", uk: "Що знайдено"), 440),
        (t!("Размер", "Size", pt: "Tamanho", es: "Tamaño", de: "Größe", fr: "Taille", tw: "大小", uk: "Розмір"), 80),
        (t!("Почему", "Why", pt: "Por quê", es: "Motivo", de: "Warum", fr: "Raison", tw: "原因", uk: "Чому"), 230),
        (t!("Уверенность", "Confidence", pt: "Certeza", es: "Certeza", de: "Sicherheit", fr: "Certitude", tw: "把握程度", uk: "Впевненість"), 100),
    ];
    let buttons = [
        (REMOVE, t!("Удалить отмеченное…", "Remove ticked…", pt: "Remover marcados…", es: "Quitar marcados…", de: "Angehakte entfernen…", fr: "Supprimer les éléments cochés…", tw: "移除勾選項目…", uk: "Видалити позначене…")),
        (FOLDER, t!("Открыть папку", "Open folder", pt: "Abrir pasta", es: "Abrir carpeta", de: "Ordner öffnen", fr: "Ouvrir le dossier", tw: "開啟資料夾", uk: "Відкрити папку")),
        (BACKUP, t!("Открыть папку копий", "Open backup folder", pt: "Abrir pasta de backup", es: "Abrir carpeta de copias", de: "Sicherungsordner öffnen", fr: "Ouvrir les sauvegardes", tw: "開啟備份資料夾", uk: "Відкрити папку копій")),
        (CLOSE, t!("Закрыть", "Close", pt: "Fechar", es: "Cerrar", de: "Schließen", fr: "Fermer", tw: "關閉", uk: "Закрити")),
    ];
    let sheet = Sheet::open(owner, &title, intro, &cols, &buttons);
    table::checkboxes(sheet.list);
    for (i, (f, _)) in list.iter().enumerate() {
        table::add(sheet.list, i, 0, &[&f.item.text(), &size(f.bytes), f.why.text(), sureness(f.sure)]);
        table::set_checked(sheet.list, i, f.sure);
    }
    table::select(sheet.list, 0);
    unsafe { SetFocus(sheet.list) };
    let mut gone = vec![false; list.len()];
    let mut backup: Option<PathBuf> = None;
    let mut sent: Vec<usize> = vec![];
    let admin = proc::elevated();
    loop {
        match sheet.next() {
            Event::Click(REMOVE) if sent.is_empty() => {
                let ticked: Vec<usize> = (0..list.len()).filter(|&i| !gone[i] && table::checked(sheet.list, i)).collect();
                if ticked.is_empty() {
                    info(sheet.h, t!("Ничего не отмечено.", "Nothing is ticked.", pt: "Nada está marcado.", es: "No hay nada marcado.", de: "Nichts ist angehakt.", fr: "Rien n’est coché.", tw: "尚未勾選任何項目。", uk: "Нічого не позначено."));
                    continue;
                }
                let items: Vec<Item> = ticked.iter().map(|&i| list[i].0.item.clone()).collect();
                // the administrator copy asks in its own window: once is enough
                let theirs = !admin && ticked.iter().any(|&i| list[i].1);
                if !theirs && !ask::ask(sheet.h, label, &items) {
                    continue;
                }
                sent = ticked;
                sheet.enable(false);
                let (window, label) = (sheet.h as isize, label.to_string());
                std::thread::spawn(move || {
                    post(window, Msg::Removed(remove::run(window, &label, &items, !theirs)));
                });
            }
            Event::Click(FOLDER) => {
                if let Some(p) = sheet.selected().and_then(|i| place_of(&list[i].0.item)) {
                    open_folder(&p);
                }
            }
            Event::Click(BACKUP) => match &backup {
                Some(d) => open_folder(d),
                None => open_backups(sheet.h),
            },
            Event::Click(CLOSE) if sent.is_empty() => return,
            Event::Quit => return,
            Event::Work(Msg::Removed(r)) => {
                let asked = std::mem::take(&mut sent);
                sheet.enable(true);
                match r {
                    Err(e) if e.is_empty() => {}
                    Err(e) => info(sheet.h, &e),
                    Ok(report) => {
                        backup = report.backup.or(backup);
                        let mut failed = 0;
                        for (&i, r) in asked.iter().zip(&report.results) {
                            gone[i] = r.is_ok();
                            failed += r.is_err() as usize;
                            let done = t!("Удалено", "Removed", pt: "Removido", es: "Quitado", de: "Entfernt", fr: "Supprimé", tw: "已移除", uk: "Видалено");
                            table::set_cell(sheet.list, i, 2, r.as_ref().err().map_or(done, |e| e.as_str()));
                            table::set_cell(sheet.list, i, 3, if r.is_ok() { "✓" } else { "✗" });
                            table::set_checked(sheet.list, i, false);
                        }
                        let n = asked.len() - failed;
                        info(sheet.h, &tf!("Удалено: {n}. Не удалено: {failed} (причина в столбце «Почему»).", "Removed: {n}. Not removed: {failed} (the reason is in the \"Why\" column).", pt: "Removidos: {n}. Não removidos: {failed} (o motivo está na coluna \"Por quê\").", es: "Quitados: {n}. No quitados: {failed} (el motivo está en la columna «Motivo»).", de: "Entfernt: {n}. Nicht entfernt: {failed} (Grund in der Spalte „Warum“).", fr: "Supprimés : {n}. Non supprimés : {failed} (raison dans la colonne « Raison »).", tw: "已移除：{n}。未移除：{failed}（原因請見「原因」欄）。", uk: "Видалено: {n}. Не видалено: {failed} (причина в стовпці «Чому»)."));
                    }
                }
            }
            _ => {}
        }
    }
}
