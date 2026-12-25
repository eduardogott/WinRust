//! What the menu, the buttons and the keys do.
use super::{STATE, note};
use crate::{
    data::{self, Order},
    firewall::{self, Health, ask::{self, Outcome}, rules::{self, Action}},
};
use std::{cell::Cell, path::Path, ptr::null_mut, sync::Mutex};
use windows_sys::Win32::{
    Foundation::GlobalFree,
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
};
use winrust_common::{t, tf};
use winrust_gui::gui::*;

/// To the window: the elevated copy is done (`finished`).
pub const WM_DONE: u32 = WM_APP + 3;

thread_local!(static BUSY: Cell<bool> = const { Cell::new(false) });
static RESULT: Mutex<Option<Outcome>> = Mutex::new(None);

pub fn health_text(h: Health) -> &'static str {
    match h {
        Health::Works => "",
        Health::Off => t!("⚠ Брандмауэр Windows выключен: блокировка не действует.", "⚠ Windows Firewall is switched off: blocking has no effect.", pt: "⚠ O Firewall do Windows está desativado: bloquear não tem efeito.", es: "⚠ El Firewall de Windows está desactivado: bloquear no tiene efecto.", de: "⚠ Die Windows-Firewall ist ausgeschaltet: Blockieren hat keine Wirkung.", fr: "⚠ Le Pare-feu Windows est désactivé : le blocage est sans effet.", tw: "⚠ Windows 防火牆已關閉：封鎖不會生效。", uk: "⚠ Брандмауер Windows вимкнено: блокування не діє."),
        Health::Policy => t!("⚠ Политика организации отменяет местные правила брандмауэра: блокировка не действует.", "⚠ A policy of your organization overrides local firewall rules: blocking has no effect.", pt: "⚠ Uma política da organização ignora as regras locais do firewall: bloquear não tem efeito.", es: "⚠ Una directiva de la organización anula las reglas locales del firewall: bloquear no tiene efecto.", de: "⚠ Eine Richtlinie Ihrer Organisation setzt lokale Firewallregeln außer Kraft: Blockieren hat keine Wirkung.", fr: "⚠ Une stratégie de votre organisation annule les règles locales du pare-feu : le blocage est sans effet.", tw: "⚠ 組織原則會覆寫本機防火牆規則：封鎖不會生效。", uk: "⚠ Політика організації скасовує місцеві правила брандмауера: блокування не діє."),
        Health::Unknown => t!("⚠ Брандмауэр Windows не отвечает: заблокировать программу нельзя.", "⚠ Windows Firewall does not answer: programs cannot be blocked.", pt: "⚠ O Firewall do Windows não responde: não é possível bloquear programas.", es: "⚠ El Firewall de Windows no responde: no se pueden bloquear programas.", de: "⚠ Die Windows-Firewall antwortet nicht: Programme lassen sich nicht blockieren.", fr: "⚠ Le Pare-feu Windows ne répond pas : impossible de bloquer un programme.", tw: "⚠ Windows 防火牆沒有回應：無法封鎖程式。", uk: "⚠ Брандмауер Windows не відповідає: заблокувати програму не можна."),
    }
}

/// Blocks `path` after the user agreed. It is what was chosen when the question came up, whatever the list does meanwhile.
pub fn block(h: HWND, path: &str) {
    if !rules::valid_path(path) {
        return info(h, &ask::reason(rules::BAD_ARGUMENT));
    }
    let (name, windows) = (rules::file_name(path), rules::part_of_windows(path, &firewall::windows_dir()));
    let mut question = if windows {
        tf!("«{name}» — часть Windows. Без сети могут перестать работать обновления, вход, поиск имён или весь интернет; svchost.exe — это сразу все службы.\n\n{path}\n\nВсё равно заблокировать?", "\"{name}\" is a part of Windows. Without the network, updates, sign-in, name lookup or the whole internet connection may stop working; svchost.exe is all services at once.\n\n{path}\n\nBlock it anyway?", pt: "\"{name}\" faz parte do Windows. Sem a rede, as atualizações, a entrada, a resolução de nomes ou toda a conexão com a internet podem parar; svchost.exe são todos os serviços de uma vez.\n\n{path}\n\nBloquear mesmo assim?", es: "«{name}» es una parte de Windows. Sin la red pueden dejar de funcionar las actualizaciones, el inicio de sesión, la resolución de nombres o toda la conexión a internet; svchost.exe son todos los servicios a la vez.\n\n{path}\n\n¿Bloquearlo de todos modos?", de: "„{name}“ ist ein Teil von Windows. Ohne Netzwerk können Updates, Anmeldung, Namensauflösung oder die ganze Internetverbindung ausfallen; svchost.exe steht für alle Dienste zugleich.\n\n{path}\n\nTrotzdem blockieren?", fr: "« {name} » fait partie de Windows. Sans le réseau, les mises à jour, la connexion au compte, la résolution des noms ou tout l’accès à Internet peuvent cesser de fonctionner ; svchost.exe regroupe tous les services.\n\n{path}\n\nLe bloquer quand même ?", tw: "「{name}」是 Windows 的一部分。沒有網路時，更新、登入、名稱解析或整個網際網路連線可能停止運作；svchost.exe 代表所有服務。\n\n{path}\n\n仍要封鎖嗎？", uk: "«{name}» — частина Windows. Без мережі можуть перестати працювати оновлення, вхід, пошук імен або весь інтернет; svchost.exe — це одразу всі служби.\n\n{path}\n\nУсе одно заблокувати?")
    } else {
        tf!("Заблокировать «{name}»?\n\n{path}\n\nПрограмма не сможет выходить в сеть, и к ней нельзя будет подключиться, пока вы не разблокируете её здесь.", "Block \"{name}\"?\n\n{path}\n\nIt will not reach the network, and nothing can connect to it, until you unblock it here.", pt: "Bloquear \"{name}\"?\n\n{path}\n\nEle não terá acesso à rede, e nada poderá se conectar a ele, até você desbloqueá-lo aqui.", es: "¿Bloquear «{name}»?\n\n{path}\n\nNo tendrá acceso a la red, y nada podrá conectarse a él, hasta que lo desbloquee aquí.", de: "„{name}“ blockieren?\n\n{path}\n\nDas Programm erreicht das Netzwerk nicht mehr und ist nicht mehr erreichbar, bis Sie die Blockierung hier aufheben.", fr: "Bloquer « {name} » ?\n\n{path}\n\nIl n’aura plus accès au réseau, et rien ne pourra s’y connecter, tant que vous ne l’aurez pas débloqué ici.", tw: "要封鎖「{name}」嗎？\n\n{path}\n\n在您於此處解除封鎖之前，它無法使用網路，也無法被連線。", uk: "Заблокувати «{name}»?\n\n{path}\n\nПрограма не зможе виходити в мережу, і до неї не можна буде підключитися, доки ви не розблокуєте її тут.")
    };
    let health = STATE.with_borrow(|s| s.firewall.health);
    if health != Health::Works {
        question += &format!("\n\n{}", health_text(health));
    }
    if confirm(h, &question) {
        start(h, Action::Block { path: path.into(), windows });
    }
}

/// Picks an exe that has no connection now.
pub fn block_file(h: HWND) {
    let Some(file) = open_file(h, "*.exe|*.exe|") else { return };
    // the firewall compares the real file, not a link to its folder
    let real = std::fs::canonicalize(&file).unwrap_or(file).to_string_lossy().into_owned();
    block(h, real.strip_prefix(r"\\?\").unwrap_or(&real));
}

pub fn unblock(h: HWND, path: &str) {
    if !rules::valid_path(path) {
        return info(h, &ask::reason(rules::BAD_ARGUMENT));
    }
    start(h, Action::Unblock(path.into()));
}

pub fn unblock_all(h: HWND) {
    let n = STATE.with_borrow(|s| s.firewall.blocks.len());
    if n == 0 {
        return info(h, super::nothing_blocked());
    }
    if confirm(h, &tf!("Снять блокировку со всех программ ({n})?", "Unblock all programs ({n})?", pt: "Desbloquear todos os programas ({n})?", es: "¿Desbloquear todos los programas ({n})?", de: "Alle Programme ({n}) wieder freigeben?", fr: "Débloquer tous les programmes ({n}) ?", tw: "要解除封鎖所有程式 ({n}) 嗎？", uk: "Розблокувати всі програми ({n})?")) {
        start(h, Action::UnblockAll);
    }
}

/// One change at a time: the UAC prompt of the first is still open when somebody asks for a second.
fn start(h: HWND, action: Action) {
    if BUSY.replace(true) {
        return;
    }
    note(h, t!("Ждём разрешения Windows…", "Waiting for permission from Windows…", pt: "Aguardando a permissão do Windows…", es: "Esperando el permiso de Windows…", de: "Warten auf die Bestätigung von Windows…", fr: "En attente de l’autorisation de Windows…", tw: "正在等候 Windows 授權…", uk: "Чекаємо дозволу Windows…"));
    let owner = h as isize;
    std::thread::spawn(move || {
        let done = ask::run(owner as HWND, &action);
        *RESULT.lock().unwrap() = Some(done);
        unsafe { PostMessageW(owner as HWND, WM_DONE, 0, 0) };
    });
}

/// WM_DONE.
pub fn finished(h: HWND) {
    BUSY.set(false);
    note(h, "");
    data::order(Order::Refresh); // the lists show what Windows has now, not what we asked for
    let result = RESULT.lock().unwrap().take();
    if let Some(Outcome::Failed(why)) = result {
        info(h, &format!("{}\n\n{why}", t!("Не удалось изменить правила брандмауэра.", "The firewall rules could not be changed.", pt: "Não foi possível alterar as regras do firewall.", es: "No se pudieron cambiar las reglas del firewall.", de: "Die Firewallregeln konnten nicht geändert werden.", fr: "Impossible de modifier les règles du pare-feu.", tw: "無法變更防火牆規則。", uk: "Не вдалося змінити правила брандмауера.")));
    }
}

/// "Show in folder"; from an elevated window the file manager still starts with the user's own rights.
pub fn folder(path: &str) {
    if !winrust_common::proc::elevated() {
        return winrust_common::reveal(path);
    }
    let explorer = winrust_common::file_manager().unwrap_or_else(|| winrust_common::launch::system_program("explorer.exe").into());
    winrust_common::launch::executable_cmdline(Path::new(&explorer), &format!("/select,\"{path}\""));
}

pub fn copy(h: HWND, text: &str) {
    if text.is_empty() {
        return;
    }
    let text = w(text);
    unsafe {
        if OpenClipboard(h) == 0 {
            return;
        }
        EmptyClipboard();
        let g = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let p = if g.is_null() { null_mut() } else { GlobalLock(g) };
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr(), p.cast(), text.len());
            GlobalUnlock(g);
            if SetClipboardData(13, g).is_null() { // CF_UNICODETEXT; the clipboard owns the memory from here
                GlobalFree(g);
            }
        }
        CloseClipboard();
    }
}

/// Asks the DNS server for the name of the chosen connection's other end.
pub fn look_up() {
    let Some(ip) = STATE.with_borrow(|s| s.chosen_conn().and_then(|c| c.remote)).map(|r| r.ip()) else { return };
    std::thread::spawn(move || {
        data::hosts::ask(ip);
        data::order(Order::Refresh);
    });
}
