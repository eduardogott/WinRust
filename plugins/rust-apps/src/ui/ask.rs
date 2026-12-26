//! The one question before a removal, with every item in sight. The administrator copy shows it too.
use super::{sheet::{CLOSE, Event, Sheet}, table};
use crate::left::Item;
use winrust_common::{t, tf};
use winrust_gui::gui::*;

const YES: usize = 10;

/// True only when the user presses the button that removes.
pub fn ask(owner: HWND, label: &str, list: &[Item]) -> bool {
    let title = tf!("Удалить остатки: {label}", "Remove leftovers: {label}", ja: "残った項目の削除: {label}", pt: "Remover restos: {label}", zh: "删除残留项：{label}", es: "Quitar restos: {label}", de: "Reste entfernen: {label}", fr: "Supprimer les restes : {label}", tr: "Kalıntıları kaldır: {label}", tw: "移除殘留項目：{label}", ko: "남은 항목 제거: {label}", uk: "Видалити залишки: {label}");
    let intro = tf!("Будет удалено ({}). Папки и ярлыки уйдут в корзину, разделы реестра и задания сначала сохраняются. Службы останавливаются и удаляются.", "These will be removed ({}). Folders and shortcuts go to the Recycle Bin; registry keys and tasks are saved first. Services are stopped and deleted.", ja: "次の項目を削除します ({})。フォルダーとショートカットはごみ箱に移動し、レジストリ キーとタスクは先に保存します。サービスは停止して削除します。", pt: "Serão removidos ({}). Pastas e atalhos vão para a Lixeira; chaves do Registro e tarefas são salvas antes. Serviços são parados e excluídos.", zh: "将删除以下内容（{}）。文件夹和快捷方式移到回收站；注册表项和任务会先备份。服务将停止并删除。", es: "Se quitarán estos elementos ({}). Las carpetas y accesos directos van a la Papelera; las claves y tareas se guardan antes. Los servicios se detienen y eliminan.", de: "Folgendes wird entfernt ({}). Ordner und Verknüpfungen kommen in den Papierkorb, Registrierungsschlüssel und Aufgaben werden vorher gesichert. Dienste werden beendet und gelöscht.", fr: "Ces éléments vont être supprimés ({}). Les dossiers et raccourcis vont à la Corbeille ; les clés et tâches sont d’abord sauvegardées. Les services sont arrêtés et supprimés.", tr: "Şunlar kaldırılacak ({}). Klasörler ve kısayollar Geri Dönüşüm Kutusu'na gider; kayıt defteri anahtarları ve görevler önce kaydedilir. Hizmetler durdurulup silinir.", tw: "即將移除下列項目（{}）。資料夾與捷徑移至資源回收筒，登錄機碼與工作會先備份。服務將停止並刪除。", ko: "다음 항목을 제거합니다({}). 폴더와 바로 가기는 휴지통으로 이동하고, 레지스트리 키와 작업은 먼저 저장합니다. 서비스는 중지한 후 삭제합니다.", uk: "Буде видалено ({}). Папки та ярлики підуть у кошик, розділи реєстру й завдання спершу зберігаються. Служби зупиняються та видаляються.", list.len());
    let item = t!("Что удаляется", "Item", ja: "項目", pt: "Item", zh: "项目", es: "Elemento", de: "Element", fr: "Élément", tr: "Öğe", tw: "項目", ko: "항목", uk: "Що видаляється");
    let remove = t!("Удалить", "Remove", ja: "削除", pt: "Remover", zh: "删除", es: "Quitar", de: "Entfernen", fr: "Supprimer", tr: "Kaldır", tw: "移除", ko: "제거", uk: "Видалити");
    let cancel = t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", ko: "취소", uk: "Скасувати");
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
