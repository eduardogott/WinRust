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
        TOGGLE if on => t!("Отключить", "Turn off", pt: "Desativar", es: "Desactivar", de: "Ausschalten", fr: "Désactiver", tw: "關閉", uk: "Вимкнути"),
        TOGGLE => t!("Включить", "Turn on", pt: "Ativar", es: "Activar", de: "Einschalten", fr: "Activer", tw: "開啟", uk: "Увімкнути"),
        DELETE => t!("Удалить…", "Delete…", pt: "Excluir…", es: "Eliminar…", de: "Löschen …", fr: "Supprimer…", tw: "刪除…", uk: "Видалити…"),
        FILE => t!("Расположение файла", "Open file location", pt: "Abrir local do arquivo", es: "Abrir ubicación del archivo", de: "Dateispeicherort öffnen", fr: "Ouvrir l’emplacement du fichier", tw: "開啟檔案位置", uk: "Розташування файлу"),
        PLACE => t!("Открыть место записи", "Open where it is set", pt: "Abrir onde está definido", es: "Abrir dónde está definido", de: "Eintragsort öffnen", fr: "Ouvrir son emplacement d’origine", tw: "開啟設定位置", uk: "Відкрити місце запису"),
        COPY => t!("Копировать команду", "Copy command", pt: "Copiar comando", es: "Copiar comando", de: "Befehl kopieren", fr: "Copier la commande", tw: "複製命令", uk: "Копіювати команду"),
        BACKUPS => t!("Копии удалённого", "Saved copies", pt: "Cópias salvas", es: "Copias guardadas", de: "Gespeicherte Kopien", fr: "Copies enregistrées", tw: "已儲存的複本", uk: "Копії видаленого"),
        _ => t!("Показать всё (администратор)", "Show all (administrator)", pt: "Mostrar tudo (administrador)", es: "Mostrar todo (administrador)", de: "Alle anzeigen (Administrator)", fr: "Tout afficher (administrateur)", tw: "顯示全部（系統管理員）", uk: "Показати все (адміністратор)"),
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
        Some(t!("Это часть WinRust: без неё то, что она даёт, при следующем входе не запустится.", "This is a part of WinRust: without it, what it provides will not start at the next sign-in.", pt: "Isto faz parte do WinRust: sem ele, o que ele oferece não iniciará no próximo logon.", es: "Es parte de WinRust: sin ella, lo que ofrece no se iniciará en el próximo inicio de sesión.", de: "Das gehört zu WinRust: Ohne den Eintrag startet bei der nächsten Anmeldung nicht, was er bereitstellt.", fr: "Ceci fait partie de WinRust : sans cette entrée, ce qu’elle fournit ne démarrera pas à la prochaine ouverture de session.", tw: "這是 WinRust 的一部分：沒有它，下次登入時其功能不會啟動。", uk: "Це частина WinRust: без неї те, що вона дає, під час наступного входу не запуститься."))
    } else if e.microsoft() {
        Some(t!("Это запись Microsoft: может перестать работать часть Windows.", "This entry is from Microsoft: a part of Windows may stop working.", pt: "Esta entrada é da Microsoft: uma parte do Windows pode parar de funcionar.", es: "Esta entrada es de Microsoft: una parte de Windows puede dejar de funcionar.", de: "Dieser Eintrag stammt von Microsoft: Ein Teil von Windows kann ausfallen.", fr: "Cette entrée vient de Microsoft : une partie de Windows peut cesser de fonctionner.", tw: "此項目來自 Microsoft：部分 Windows 功能可能停止運作。", uk: "Це запис Microsoft: частина Windows може перестати працювати."))
    } else {
        None
    };
    let ask = match action {
        Action::Delete => tf!("Удалить «{name}» из автозагрузки? Копия сохранится в %LOCALAPPDATA%\\WinRust\\startup-backup.", "Delete “{name}” from startup? A copy is saved in %LOCALAPPDATA%\\WinRust\\startup-backup.", pt: "Excluir “{name}” da inicialização? Uma cópia é salva em %LOCALAPPDATA%\\WinRust\\startup-backup.", es: "¿Eliminar «{name}» del inicio? Se guarda una copia en %LOCALAPPDATA%\\WinRust\\startup-backup.", de: "„{name}“ aus dem Autostart löschen? Eine Kopie wird in %LOCALAPPDATA%\\WinRust\\startup-backup gespeichert.", fr: "Supprimer « {name} » du démarrage ? Une copie est enregistrée dans %LOCALAPPDATA%\\WinRust\\startup-backup.", tw: "要從啟動項目刪除「{name}」嗎？複本會儲存在 %LOCALAPPDATA%\\WinRust\\startup-backup。", uk: "Видалити «{name}» з автозавантаження? Копія збережеться в %LOCALAPPDATA%\\WinRust\\startup-backup."),
        _ if warning.is_some() => tf!("Отключить «{name}»?", "Turn off “{name}”?", pt: "Desativar “{name}”?", es: "¿Desactivar «{name}»?", de: "„{name}“ ausschalten?", fr: "Désactiver « {name} » ?", tw: "要關閉「{name}」嗎？", uk: "Вимкнути «{name}»?"),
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
        Ok(()) if action == Action::Delete => note(t!("Удалено, копия сохранена", "Deleted, a copy was saved", pt: "Excluído; uma cópia foi salva", es: "Eliminado; se guardó una copia", de: "Gelöscht, Kopie gespeichert", fr: "Supprimé, une copie a été enregistrée", tw: "已刪除，複本已儲存", uk: "Видалено, копію збережено")),
        Ok(()) => note(t!("Готово", "Done", pt: "Concluído", es: "Hecho", de: "Fertig", fr: "Terminé", tw: "完成", uk: "Готово")),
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
                note(t!("Путь раздела реестра скопирован", "The registry key’s path was copied", pt: "O caminho da chave do registro foi copiado", es: "Se copió la ruta de la clave del registro", de: "Der Pfad des Registrierungsschlüssels wurde kopiert", fr: "Le chemin de la clé de registre a été copié", tw: "已複製登錄機碼路徑", uk: "Шлях розділу реєстру скопійовано"));
            }
            done
        }),
        (COPY, Some(e)) => {
            let done = open::copy(h, &e.command);
            if done {
                note(t!("Команда скопирована", "Command copied", pt: "Comando copiado", es: "Comando copiado", de: "Befehl kopiert", fr: "Commande copiée", tw: "已複製命令", uk: "Команду скопійовано"));
            }
            done
        }
        (BACKUPS, _) => change::backup_folder().is_some_and(|f| open::folder(&f)),
        (ADMIN, _) => return elevate(MAIN_WINDOW.get() as HWND, crate::AGAIN),
        _ => return,
    };
    if !done {
        fail(h, t!("Не удалось открыть.", "Could not open it.", pt: "Não foi possível abrir.", es: "No se pudo abrir.", de: "Konnte nicht geöffnet werden.", fr: "Impossible à ouvrir.", tw: "無法開啟。", uk: "Не вдалося відкрити."));
    }
}
