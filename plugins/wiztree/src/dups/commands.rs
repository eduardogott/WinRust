//! The commands of the "duplicates" view, as buttons and as lines of the context menu.
use super::{Phase, keep::ticked};
use crate::{layout::App, toolbar::{Cmd, Item}};
use winrust_common::{mft::human, shortcuts::{Action, get}, t, tf};

const SIZES: [u64; 6] = [100 << 10, 1 << 20, 10 << 20, 100 << 20, 1 << 30, 10 << 30];

/// The choices for the smallest file that is looked at.
pub(crate) fn sizes(now: &u64) -> Vec<Item> {
    SIZES.iter().map(|&n| Item { on: n == *now, ..Item::new(Cmd::Least(n), &from(n)) }).collect()
}

fn from(n: u64) -> String {
    let n = human(n).replace(".0", "");
    tf!("Файлы от {n}", "Files from {n}", pt: "Arquivos a partir de {n}", es: "Archivos desde {n}", de: "Dateien ab {n}", fr: "Fichiers à partir de {n}", tw: "{n} 以上的檔案", uk: "Файли від {n}")
}

fn find_text() -> &'static str { t!("Найти дубликаты", "Find duplicates", pt: "Procurar duplicados", es: "Buscar duplicados", de: "Duplikate suchen", fr: "Rechercher les doublons", tw: "尋找重複檔案", uk: "Знайти дублікати") }
fn stop_text() -> &'static str { t!("Остановить", "Stop", pt: "Parar", es: "Detener", de: "Anhalten", fr: "Arrêter", tw: "停止", uk: "Зупинити") }
fn newest_text() -> &'static str { t!("Оставить новые", "Keep the newest", pt: "Manter os mais novos", es: "Conservar los más nuevos", de: "Neueste behalten", fr: "Garder les plus récents", tw: "保留最新的", uk: "Залишити нові") }
fn oldest_text() -> &'static str { t!("Оставить старые", "Keep the oldest", pt: "Manter os mais antigos", es: "Conservar los más antiguos", de: "Älteste behalten", fr: "Garder les plus anciens", tw: "保留最舊的", uk: "Залишити старі") }
fn clear_text() -> &'static str { t!("Снять отметки", "Clear ticks", pt: "Desmarcar tudo", es: "Quitar marcas", de: "Markierungen aufheben", fr: "Tout décocher", tw: "清除勾選", uk: "Зняти позначки") }
fn again_text() -> &'static str { t!("Новый поиск", "New search", pt: "Nova busca", es: "Nueva búsqueda", de: "Neue Suche", fr: "Nouvelle recherche", tw: "重新尋找", uk: "Новий пошук") }

fn delete_text(a: &App) -> String {
    let (n, bytes) = ticked(&a.dups.sets);
    let s = t!("Удалить отмеченные", "Delete the ticked ones", pt: "Excluir os marcados", es: "Eliminar los marcados", de: "Markierte löschen", fr: "Supprimer les cochés", tw: "刪除已勾選的", uk: "Видалити позначені");
    if n == 0 { format!("{s}…") } else { format!("{s} ({n}, {})…", human(bytes)) }
}

/// The buttons above the list.
pub(crate) fn buttons(a: &App) -> Vec<(Cmd, String)> {
    match a.dups.phase {
        _ if a.tree.is_none() => vec![],
        Phase::Idle => vec![(Cmd::Find, find_text().into()), (Cmd::LeastMenu, format!("{} \u{25BC}", from(a.dups.least)))],
        Phase::Finding(_) | Phase::Deleting(_) => vec![(Cmd::Stop, stop_text().into())],
        Phase::Found if a.dups.sets.is_empty() => vec![(Cmd::Again, again_text().into())],
        Phase::Found => vec![(Cmd::Delete, delete_text(a)), (Cmd::KeepNewest, newest_text().into()), (Cmd::KeepOldest, oldest_text().into()), (Cmd::Clear, clear_text().into()), (Cmd::Again, again_text().into())],
    }
}

/// The same and a little more for the context menu.
pub(crate) fn menu(a: &App) -> Vec<Item> {
    match a.dups.phase {
        _ if a.tree.is_none() => vec![],
        Phase::Idle => [vec![Item { key: "Enter".into(), ..Item::new(Cmd::Find, find_text()) }], sizes(&a.dups.least)].into_iter().flatten().collect(),
        Phase::Finding(_) | Phase::Deleting(_) => vec![Item { key: "Esc".into(), ..Item::new(Cmd::Stop, stop_text()) }],
        Phase::Found => {
            let mut v = vec![];
            if !a.dups.sets.is_empty() {
                let del = get(Action::DiskDelete);
                v.extend([Item::new(Cmd::KeepNewest, newest_text()), Item::new(Cmd::KeepOldest, oldest_text())]);
                if a.dups.copy(a.row).is_some() {
                    v.push(Item::new(Cmd::KeepHere, t!("Во всех группах оставить копии из этой папки", "In every group keep the copies in this folder", pt: "Em todos os grupos, manter as cópias desta pasta", es: "En todos los grupos, conservar las copias de esta carpeta", de: "In allen Gruppen die Kopien aus diesem Ordner behalten", fr: "Dans tous les groupes, garder les copies de ce dossier", tw: "在所有群組中保留此資料夾內的複本", uk: "У всіх групах залишити копії з цієї папки")));
                }
                v.extend([
                    Item::new(Cmd::Clear, clear_text()),
                    Item { key: if del.is_none() { String::new() } else { del.display() }, ..Item::new(Cmd::Delete, &delete_text(a)) },
                    Item::new(Cmd::OpenAll, t!("Раскрыть все группы", "Expand all groups", pt: "Expandir todos os grupos", es: "Expandir todos los grupos", de: "Alle Gruppen aufklappen", fr: "Développer tous les groupes", tw: "展開所有群組", uk: "Розгорнути всі групи")),
                    Item::new(Cmd::CloseAll, t!("Свернуть все группы", "Collapse all groups", pt: "Recolher todos os grupos", es: "Contraer todos los grupos", de: "Alle Gruppen zuklappen", fr: "Réduire tous les groupes", tw: "摺疊所有群組", uk: "Згорнути всі групи")),
                ]);
            }
            v.push(Item::new(Cmd::Again, again_text()));
            v
        }
    }
}
