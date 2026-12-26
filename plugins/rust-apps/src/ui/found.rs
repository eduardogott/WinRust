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
        t!("точно", "sure", ja: "確実", pt: "certo", zh: "确定", es: "seguro", de: "sicher", fr: "sûr", tr: "kesin", tw: "確定", ko: "확실", uk: "точно")
    } else {
        t!("возможно", "maybe", ja: "可能性あり", pt: "talvez", zh: "可能", es: "quizá", de: "vielleicht", fr: "peut-être", tr: "olabilir", tw: "可能", ko: "가능성", uk: "можливо")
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
    let title = tf!("Остатки: {label}", "Leftovers: {label}", ja: "残った項目: {label}", pt: "Restos: {label}", zh: "残留项：{label}", es: "Restos: {label}", de: "Reste: {label}", fr: "Restes : {label}", tr: "Kalıntılar: {label}", tw: "殘留項目：{label}", ko: "남은 항목: {label}", uk: "Залишки: {label}");
    let intro = t!("Отмечено то, что точно принадлежит программе. Остальное проверьте сами, прежде чем отмечать. Папки и ярлыки уйдут в корзину, разделы реестра сначала сохраняются.", "Ticked: what certainly belongs to the program. Check the rest yourself before ticking it. Folders and shortcuts go to the Recycle Bin; registry keys are saved first.", ja: "チェック済み: プログラムのものと確実にわかる項目。その他はチェックする前にご自身で確認してください。フォルダーとショートカットはごみ箱に移動し、レジストリ キーは先に保存します。", pt: "Marcado: o que certamente é do programa. Confira o resto antes de marcar. Pastas e atalhos vão para a Lixeira; chaves do Registro são salvas antes.", zh: "已勾选：确定属于该程序的项目。其余项目请自行确认后再勾选。文件夹和快捷方式移到回收站；注册表项会先备份。", es: "Marcado: lo que seguro es del programa. Revise el resto antes de marcarlo. Las carpetas y accesos directos van a la Papelera; las claves se guardan antes.", de: "Angehakt ist, was sicher zum Programm gehört. Prüfen Sie den Rest, bevor Sie ihn anhaken. Ordner und Verknüpfungen kommen in den Papierkorb, Schlüssel werden vorher gesichert.", fr: "Coché : ce qui appartient sûrement au programme. Vérifiez le reste avant de le cocher. Dossiers et raccourcis vont à la Corbeille ; les clés sont d’abord sauvegardées.", tr: "İşaretliler: kesinlikle programa ait olanlar. Diğerlerini işaretlemeden önce kendiniz denetleyin. Klasörler ve kısayollar Geri Dönüşüm Kutusu'na gider; kayıt defteri anahtarları önce kaydedilir.", tw: "已勾選確定屬於該程式的項目。其他項目請自行確認後再勾選。資料夾與捷徑移至資源回收筒，登錄機碼會先備份。", ko: "선택됨: 프로그램의 것이 확실한 항목입니다. 나머지는 선택하기 전에 직접 확인하세요. 폴더와 바로 가기는 휴지통으로 이동하고, 레지스트리 키는 먼저 저장합니다.", uk: "Позначено те, що точно належить програмі. Решту перевірте самі, перш ніж позначати. Папки та ярлики підуть у кошик, розділи реєстру спершу зберігаються.");
    let cols = [
        (t!("Что найдено", "Found", ja: "見つかった項目", pt: "Encontrado", zh: "找到的内容", es: "Encontrado", de: "Gefunden", fr: "Trouvé", tr: "Bulunan", tw: "找到的項目", ko: "찾은 항목", uk: "Що знайдено"), 440),
        (t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір"), 80),
        (t!("Почему", "Why", ja: "理由", pt: "Por quê", zh: "原因", es: "Motivo", de: "Warum", fr: "Raison", tr: "Neden", tw: "原因", ko: "이유", uk: "Чому"), 230),
        (t!("Уверенность", "Confidence", ja: "確実性", pt: "Certeza", zh: "可信度", es: "Certeza", de: "Sicherheit", fr: "Certitude", tr: "Güven", tw: "把握程度", ko: "신뢰도", uk: "Впевненість"), 100),
    ];
    let buttons = [
        (REMOVE, t!("Удалить отмеченное…", "Remove ticked…", ja: "チェックした項目を削除…", pt: "Remover marcados…", zh: "删除已勾选项…", es: "Quitar marcados…", de: "Angehakte entfernen…", fr: "Supprimer les éléments cochés…", tr: "İşaretlileri kaldır…", tw: "移除勾選項目…", ko: "선택한 항목 제거…", uk: "Видалити позначене…")),
        (FOLDER, t!("Открыть папку", "Open folder", ja: "フォルダーを開く", pt: "Abrir pasta", zh: "打开文件夹", es: "Abrir carpeta", de: "Ordner öffnen", fr: "Ouvrir le dossier", tr: "Klasörü aç", tw: "開啟資料夾", ko: "폴더 열기", uk: "Відкрити папку")),
        (BACKUP, t!("Открыть папку копий", "Open backup folder", ja: "バックアップ フォルダーを開く", pt: "Abrir pasta de backup", zh: "打开备份文件夹", es: "Abrir carpeta de copias", de: "Sicherungsordner öffnen", fr: "Ouvrir les sauvegardes", tr: "Yedek klasörünü aç", tw: "開啟備份資料夾", ko: "백업 폴더 열기", uk: "Відкрити папку копій")),
        (CLOSE, t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", ko: "닫기", uk: "Закрити")),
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
                    info(sheet.h, t!("Ничего не отмечено.", "Nothing is ticked.", ja: "何もチェックされていません。", pt: "Nada está marcado.", zh: "未勾选任何项。", es: "No hay nada marcado.", de: "Nichts ist angehakt.", fr: "Rien n’est coché.", tr: "Hiçbir şey işaretlenmedi.", tw: "尚未勾選任何項目。", ko: "선택한 항목이 없습니다.", uk: "Нічого не позначено."));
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
                            let done = t!("Удалено", "Removed", ja: "削除しました", pt: "Removido", zh: "已删除", es: "Quitado", de: "Entfernt", fr: "Supprimé", tr: "Kaldırıldı", tw: "已移除", ko: "제거됨", uk: "Видалено");
                            table::set_cell(sheet.list, i, 2, r.as_ref().err().map_or(done, |e| e.as_str()));
                            table::set_cell(sheet.list, i, 3, if r.is_ok() { "✓" } else { "✗" });
                            table::set_checked(sheet.list, i, false);
                        }
                        let n = asked.len() - failed;
                        info(sheet.h, &tf!("Удалено: {n}. Не удалено: {failed} (причина в столбце «Почему»).", "Removed: {n}. Not removed: {failed} (the reason is in the \"Why\" column).", ja: "削除: {n}。削除できなかった項目: {failed} (理由は「理由」列にあります)。", pt: "Removidos: {n}. Não removidos: {failed} (o motivo está na coluna \"Por quê\").", zh: "已删除：{n}。未删除：{failed}（原因见“原因”列）。", es: "Quitados: {n}. No quitados: {failed} (el motivo está en la columna «Motivo»).", de: "Entfernt: {n}. Nicht entfernt: {failed} (Grund in der Spalte „Warum“).", fr: "Supprimés : {n}. Non supprimés : {failed} (raison dans la colonne « Raison »).", tr: "Kaldırılan: {n}. Kaldırılamayan: {failed} (nedeni “Neden” sütununda).", tw: "已移除：{n}。未移除：{failed}（原因請見「原因」欄）。", ko: "제거됨: {n}. 제거하지 못함: {failed}(이유는 “이유” 열에 있습니다).", uk: "Видалено: {n}. Не видалено: {failed} (причина в стовпці «Чому»)."));
                    }
                }
            }
            _ => {}
        }
    }
}
