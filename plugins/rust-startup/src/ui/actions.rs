//! The buttons under the list and what they do. A change runs on a thread of its own: Windows may ask for an administrator.
use super::{MAIN_WINDOW, NOTE, STATE, ctl_h, load, open, repaint, wanted};
use crate::{change::{self, Action, Failure}, entry::{Entry, com::Apartment}, post, watch};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use winrust_common::{proc::elevated, t, tf};
use winrust_gui::gui::*;

pub const TOGGLE: usize = 20;
pub const DELETE: usize = 21;
pub const FILE: usize = 22;
pub const PLACE: usize = 23;
pub const COPY: usize = 24;
pub const BACKUPS: usize = 25;
pub const ADMIN: usize = 26;
pub const BUTTONS: [usize; 7] = [TOGGLE, DELETE, FILE, PLACE, COPY, BACKUPS, ADMIN];
/// lParam: Box<(Action, Result<(), Failure>)>.
pub const CHANGED: u32 = WM_APP + 10;

thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });

pub fn label(id: usize, on: bool) -> &'static str {
    match id {
        TOGGLE if on => t!("Отключить", "Turn off", ja: "無効にする", pt: "Desativar", zh: "禁用", es: "Desactivar", de: "Ausschalten", fr: "Désactiver", tr: "Devre dışı bırak", tw: "關閉", ko: "사용 안 함", uk: "Вимкнути"),
        TOGGLE => t!("Включить", "Turn on", ja: "有効にする", pt: "Ativar", zh: "启用", es: "Activar", de: "Einschalten", fr: "Activer", tr: "Etkinleştir", tw: "開啟", ko: "사용", uk: "Увімкнути"),
        DELETE => t!("Удалить…", "Delete…", ja: "削除…", pt: "Excluir…", zh: "删除…", es: "Eliminar…", de: "Löschen …", fr: "Supprimer…", tr: "Sil…", tw: "刪除…", ko: "삭제…", uk: "Видалити…"),
        FILE => t!("Расположение файла", "Open file location", ja: "ファイルの場所を開く", pt: "Abrir local do arquivo", zh: "打开文件所在的位置", es: "Abrir ubicación del archivo", de: "Dateispeicherort öffnen", fr: "Ouvrir l’emplacement du fichier", tr: "Dosya konumunu aç", tw: "開啟檔案位置", ko: "파일 위치 열기", uk: "Розташування файлу"),
        PLACE => t!("Открыть место записи", "Open where it is set", ja: "設定されている場所を開く", pt: "Abrir onde está definido", zh: "打开设置所在位置", es: "Abrir dónde está definido", de: "Eintragsort öffnen", fr: "Ouvrir son emplacement d’origine", tr: "Ayarlandığı yeri aç", tw: "開啟設定位置", ko: "설정된 위치 열기", uk: "Відкрити місце запису"),
        COPY => t!("Копировать команду", "Copy command", ja: "コマンドをコピー", pt: "Copiar comando", zh: "复制命令", es: "Copiar comando", de: "Befehl kopieren", fr: "Copier la commande", tr: "Komutu kopyala", tw: "複製命令", ko: "명령 복사", uk: "Копіювати команду"),
        BACKUPS => t!("Копии удалённого", "Saved copies", ja: "保存したコピー", pt: "Cópias salvas", zh: "已保存的副本", es: "Copias guardadas", de: "Gespeicherte Kopien", fr: "Copies enregistrées", tr: "Kaydedilen kopyalar", tw: "已儲存的複本", ko: "저장한 복사본", uk: "Копії видаленого"),
        _ => t!("Показать всё (администратор)", "Show all (administrator)", ja: "すべて表示 (管理者)", pt: "Mostrar tudo (administrador)", zh: "全部显示（管理员）", es: "Mostrar todo (administrador)", de: "Alle anzeigen (Administrator)", fr: "Tout afficher (administrateur)", tr: "Tümünü göster (yönetici)", tw: "顯示全部（系統管理員）", ko: "모두 표시(관리자)", uk: "Показати все (адміністратор)"),
    }
}

pub fn make(parent: HWND) {
    for id in BUTTONS {
        let b = ctl(parent, "BUTTON", label(id, true), WS_TABSTOP, 0, id);
        if id == ADMIN && elevated() {
            unsafe { ShowWindow(b, SW_HIDE) };
        }
    }
    update();
}

fn chosen() -> Option<Entry> {
    STATE.with_borrow(|s| s.chosen().map(|r| r.entry.clone()))
}

fn may(e: &Entry, action: Action) -> bool {
    change::allowed(e.item.source, action, e.locked, e.windows_own())
}

/// Whether the button or menu item can do something with the chosen entry.
pub fn can(id: usize, e: Option<&Entry>) -> bool {
    match (id, e) {
        (BACKUPS, _) => change::backup_folder().is_some_and(|f| f.is_dir()),
        (ADMIN, _) => true,
        (_, None) => false,
        (TOGGLE, Some(e)) => !BUSY.get() && may(e, if e.item.enabled { Action::Off } else { Action::On }),
        (DELETE, Some(e)) => !BUSY.get() && may(e, Action::Delete),
        (FILE, Some(e)) => e.file().is_some() && !e.missing(),
        (PLACE, Some(e)) => open::way(e).is_some(),
        (_, Some(e)) => !e.command.is_empty(),
    }
}

/// Titles and greying after the choice or the list changed.
pub fn update() {
    let e = chosen();
    for id in BUTTONS {
        let b = ctl_h(id);
        if !wanted(b) {
            continue;
        }
        let title = label(id, e.as_ref().is_none_or(|e| e.item.enabled));
        if text(b) != title {
            set_text(b, title);
        }
        unsafe {
            EnableWindow(b, can(id, e.as_ref()) as i32);
            InvalidateRect(b, std::ptr::null(), 0);
        }
    }
}

fn note(s: &str) {
    NOTE.set(s.to_string());
    repaint();
}

pub fn fail(h: HWND, s: &str) {
    note(s);
    info(h, s);
}

/// What to say before something that a careless click should not do. None: nothing, go on.
fn question(e: &Entry, action: Action) -> Option<String> {
    let name = &e.title;
    let warning = if action == Action::On {
        None
    } else if e.ours {
        Some(t!("Это часть WinRust: без неё то, что она даёт, при следующем входе не запустится.", "This is a part of WinRust: without it, what it provides will not start at the next sign-in.", ja: "これは WinRust の一部です。無効にすると、次のサインイン時にその機能が起動しません。", pt: "Isto faz parte do WinRust: sem ele, o que ele oferece não iniciará no próximo logon.", zh: "这是 WinRust 的一部分：没有它，下次登录时它提供的功能不会启动。", es: "Es parte de WinRust: sin ella, lo que ofrece no se iniciará en el próximo inicio de sesión.", de: "Das gehört zu WinRust: Ohne den Eintrag startet bei der nächsten Anmeldung nicht, was er bereitstellt.", fr: "Ceci fait partie de WinRust : sans cette entrée, ce qu’elle fournit ne démarrera pas à la prochaine ouverture de session.", tr: "Bu, WinRust'un bir parçası: o olmadan sağladığı şey bir sonraki oturum açışta başlamaz.", tw: "這是 WinRust 的一部分：沒有它，下次登入時其功能不會啟動。", ko: "WinRust의 일부입니다. 이 항목이 없으면 다음 로그인 때 해당 기능이 시작되지 않습니다.", uk: "Це частина WinRust: без неї те, що вона дає, під час наступного входу не запуститься."))
    } else if e.microsoft() {
        Some(t!("Это запись Microsoft: может перестать работать часть Windows.", "This entry is from Microsoft: a part of Windows may stop working.", ja: "これは Microsoft の項目です。Windows の一部が動作しなくなる可能性があります。", pt: "Esta entrada é da Microsoft: uma parte do Windows pode parar de funcionar.", zh: "此条目来自 Microsoft：Windows 的某个部分可能会停止工作。", es: "Esta entrada es de Microsoft: una parte de Windows puede dejar de funcionar.", de: "Dieser Eintrag stammt von Microsoft: Ein Teil von Windows kann ausfallen.", fr: "Cette entrée vient de Microsoft : une partie de Windows peut cesser de fonctionner.", tr: "Bu girdi Microsoft'a ait: Windows'un bir bölümü çalışmayabilir.", tw: "此項目來自 Microsoft：部分 Windows 功能可能停止運作。", ko: "Microsoft의 항목입니다. Windows의 일부 기능이 작동하지 않을 수 있습니다.", uk: "Це запис Microsoft: частина Windows може перестати працювати."))
    } else {
        None
    };
    let ask = match action {
        Action::Delete => tf!("Удалить «{name}» из автозагрузки? Копия сохранится в %LOCALAPPDATA%\\WinRust\\startup-backup.", "Delete “{name}” from startup? A copy is saved in %LOCALAPPDATA%\\WinRust\\startup-backup.", ja: "「{name}」をスタートアップから削除しますか? コピーは %LOCALAPPDATA%\\WinRust\\startup-backup に保存されます。", pt: "Excluir “{name}” da inicialização? Uma cópia é salva em %LOCALAPPDATA%\\WinRust\\startup-backup.", zh: "要从启动项中删除“{name}”吗？副本将保存在 %LOCALAPPDATA%\\WinRust\\startup-backup。", es: "¿Eliminar «{name}» del inicio? Se guarda una copia en %LOCALAPPDATA%\\WinRust\\startup-backup.", de: "„{name}“ aus dem Autostart löschen? Eine Kopie wird in %LOCALAPPDATA%\\WinRust\\startup-backup gespeichert.", fr: "Supprimer « {name} » du démarrage ? Une copie est enregistrée dans %LOCALAPPDATA%\\WinRust\\startup-backup.", tr: "“{name}” başlangıçtan silinsin mi? Bir kopyası %LOCALAPPDATA%\\WinRust\\startup-backup klasörüne kaydedilir.", tw: "要從啟動項目刪除「{name}」嗎？複本會儲存在 %LOCALAPPDATA%\\WinRust\\startup-backup。", ko: "시작 프로그램에서 “{name}”을(를) 삭제하시겠습니까? 복사본은 %LOCALAPPDATA%\\WinRust\\startup-backup에 저장됩니다.", uk: "Видалити «{name}» з автозавантаження? Копія збережеться в %LOCALAPPDATA%\\WinRust\\startup-backup."),
        _ if warning.is_some() => tf!("Отключить «{name}»?", "Turn off “{name}”?", ja: "「{name}」を無効にしますか?", pt: "Desativar “{name}”?", zh: "要禁用“{name}”吗？", es: "¿Desactivar «{name}»?", de: "„{name}“ ausschalten?", fr: "Désactiver « {name} » ?", tr: "“{name}” devre dışı bırakılsın mı?", tw: "要關閉「{name}」嗎？", ko: "“{name}”을(를) 사용 안 함으로 설정하시겠습니까?", uk: "Вимкнути «{name}»?"),
        _ => return None,
    };
    Some(match warning {
        Some(w) => format!("{ask}\n\n{w}"),
        None => ask,
    })
}

fn start_change(h: HWND, action: Action) {
    let Some(e) = chosen().filter(|e| !BUSY.get() && may(e, action)) else { return };
    let (id, source) = (e.id(), e.item.source);
    if question(&e, action).is_some_and(|q| !confirm(h, &q)) {
        return;
    }
    BUSY.set(true);
    update();
    note("");
    let window = h as isize;
    std::thread::spawn(move || {
        let _com = Apartment::new();
        let result = change::run(window as HWND, source, &id, action);
        post(window, CHANGED, 0, (action, result));
    });
}

pub fn changed(h: HWND, lp: LPARAM) {
    let (action, result) = *unsafe { Box::from_raw(lp as *mut (Action, Result<(), Failure>)) };
    BUSY.set(false);
    watch::sync(); // its own entry may be the one that was changed
    unsafe { InvalidateRect(ctl_h(super::TELL), std::ptr::null(), 0) };
    load::start(h);
    update();
    match result {
        Ok(()) if action == Action::Delete => note(t!("Удалено, копия сохранена", "Deleted, a copy was saved", ja: "削除しました。コピーを保存しました", pt: "Excluído; uma cópia foi salva", zh: "已删除，并保存了副本", es: "Eliminado; se guardó una copia", de: "Gelöscht, Kopie gespeichert", fr: "Supprimé, une copie a été enregistrée", tr: "Silindi, bir kopyası kaydedildi", tw: "已刪除，複本已儲存", ko: "삭제했으며 복사본을 저장했습니다", uk: "Видалено, копію збережено")),
        Ok(()) => note(t!("Готово", "Done", ja: "完了", pt: "Concluído", zh: "完成", es: "Hecho", de: "Fertig", fr: "Terminé", tr: "Tamamlandı", tw: "完成", ko: "완료", uk: "Готово")),
        Err(Failure::Cancelled) => note(&Failure::Cancelled.text()),
        Err(e) => fail(h, &e.text()),
    }
}

pub fn command(h: HWND, id: usize) {
    let e = chosen();
    if !can(id, e.as_ref()) {
        return;
    }
    let done = match (id, e) {
        (TOGGLE, Some(e)) => return start_change(h, if e.item.enabled { Action::Off } else { Action::On }),
        (DELETE, _) => return start_change(h, Action::Delete),
        (FILE, Some(e)) => e.file().map(winrust_common::reveal).is_some(),
        (PLACE, Some(e)) => open::way(&e).is_some_and(|w| {
            let done = open::go(h, &w);
            if done && matches!(w, open::Way::Key(_)) {
                note(t!("Путь раздела реестра скопирован", "The registry key’s path was copied", ja: "レジストリ キーのパスをコピーしました", pt: "O caminho da chave do registro foi copiado", zh: "已复制注册表项路径", es: "Se copió la ruta de la clave del registro", de: "Der Pfad des Registrierungsschlüssels wurde kopiert", fr: "Le chemin de la clé de registre a été copié", tr: "Kayıt defteri anahtarının yolu kopyalandı", tw: "已複製登錄機碼路徑", ko: "레지스트리 키 경로를 복사했습니다", uk: "Шлях розділу реєстру скопійовано"));
            }
            done
        }),
        (COPY, Some(e)) => {
            let done = open::copy(h, &e.command);
            if done {
                note(t!("Команда скопирована", "Command copied", ja: "コマンドをコピーしました", pt: "Comando copiado", zh: "已复制命令", es: "Comando copiado", de: "Befehl kopiert", fr: "Commande copiée", tr: "Komut kopyalandı", tw: "已複製命令", ko: "명령을 복사했습니다", uk: "Команду скопійовано"));
            }
            done
        }
        (BACKUPS, _) => change::backup_folder().is_some_and(|f| open::folder(&f)),
        (ADMIN, _) => return elevate(MAIN_WINDOW.get() as HWND, crate::AGAIN),
        _ => return,
    };
    if !done {
        fail(h, t!("Не удалось открыть.", "Could not open it.", ja: "開けませんでした。", pt: "Não foi possível abrir.", zh: "无法打开。", es: "No se pudo abrir.", de: "Konnte nicht geöffnet werden.", fr: "Impossible à ouvrir.", tr: "Açılamadı.", tw: "無法開啟。", ko: "열 수 없습니다.", uk: "Не вдалося відкрити."));
    }
}
