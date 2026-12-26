//! The one question before a removal, with every item in sight. The administrator copy shows it too.
use super::{sheet::{CLOSE, Event, Sheet}, table};
use crate::left::Item;
use winrust_common::{t, tf};
use winrust_gui::gui::*;

const YES: usize = 10;

/// True only when the user presses the button that removes.
pub fn ask(owner: HWND, label: &str, list: &[Item]) -> bool {
    let title = tf!("Удалить остатки: {label}", "Remove leftovers: {label}", pt: "Remover restos: {label}", es: "Quitar restos: {label}", de: "Reste entfernen: {label}", fr: "Supprimer les restes : {label}", tw: "移除殘留項目：{label}", uk: "Видалити залишки: {label}");
    let intro = tf!("Будет удалено ({}). Папки и ярлыки уйдут в корзину, разделы реестра и задания сначала сохраняются. Службы останавливаются и удаляются.", "These will be removed ({}). Folders and shortcuts go to the Recycle Bin; registry keys and tasks are saved first. Services are stopped and deleted.", pt: "Serão removidos ({}). Pastas e atalhos vão para a Lixeira; chaves do Registro e tarefas são salvas antes. Serviços são parados e excluídos.", es: "Se quitarán estos elementos ({}). Las carpetas y accesos directos van a la Papelera; las claves y tareas se guardan antes. Los servicios se detienen y eliminan.", de: "Folgendes wird entfernt ({}). Ordner und Verknüpfungen kommen in den Papierkorb, Registrierungsschlüssel und Aufgaben werden vorher gesichert. Dienste werden beendet und gelöscht.", fr: "Ces éléments vont être supprimés ({}). Les dossiers et raccourcis vont à la Corbeille ; les clés et tâches sont d’abord sauvegardées. Les services sont arrêtés et supprimés.", tw: "即將移除下列項目（{}）。資料夾與捷徑移至資源回收筒，登錄機碼與工作會先備份。服務將停止並刪除。", uk: "Буде видалено ({}). Папки та ярлики підуть у кошик, розділи реєстру й завдання спершу зберігаються. Служби зупиняються та видаляються.", list.len());
    let item = t!("Что удаляется", "Item", pt: "Item", es: "Elemento", de: "Element", fr: "Élément", tw: "項目", uk: "Що видаляється");
    let remove = t!("Удалить", "Remove", pt: "Remover", es: "Quitar", de: "Entfernen", fr: "Supprimer", tw: "移除", uk: "Видалити");
    let cancel = t!("Отмена", "Cancel", pt: "Cancelar", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tw: "取消", uk: "Скасувати");
    let sheet = Sheet::open(owner, &title, &intro, &[(item, 1400)], &[(YES, remove), (CLOSE, cancel)]);
    for (i, it) in list.iter().enumerate() {
        table::add(sheet.list, i, 0, &[&it.text()]);
    }
    loop {
        match sheet.next() {
            Event::Click(YES) => return true,
            Event::Click(CLOSE) | Event::Quit => return false,
            _ => {}
        }
    }
}
