//! Switching an entry on or off and deleting it: what is allowed, the attempt, and the elevated attempt.
mod backup;
mod elevated;

use crate::entry::{self, Target, com, look, trust::{self, Sign}};
pub use backup::folder as backup_folder;
pub use elevated::{VERB, serve};
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_CANCELLED, HWND};
use winrust_common::{autostart::{self, Item, Source}, proc, reg, t};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    On,
    Off,
    Delete,
}

impl Action {
    pub const ALL: [Action; 3] = [Action::On, Action::Off, Action::Delete];

    fn word(self) -> &'static str {
        match self {
            Action::On => "on",
            Action::Off => "off",
            Action::Delete => "delete",
        }
    }
}

/// Why nothing was changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// The user said no to the administrator prompt.
    Cancelled,
    /// The entry is not there any more, or not as it was shown.
    Gone,
    Refused,
    /// No copy could be saved, so nothing was deleted.
    NoBackup(String),
    /// Windows accepted the change, but the entry is as before.
    Kept,
    Code(u32),
}

impl Failure {
    pub fn text(&self) -> String {
        match self {
            Failure::Cancelled => t!("Отменено", "Cancelled", ja: "キャンセルしました", pt: "Cancelado", zh: "已取消", es: "Cancelado", de: "Abgebrochen", fr: "Annulé", tr: "İptal edildi", tw: "已取消", ko: "취소됨", uk: "Скасовано").into(),
            Failure::Gone => t!("Запись изменилась или уже удалена. Список обновлён.", "The entry has changed or is gone. The list was refreshed.", ja: "項目が変更されたか、なくなりました。一覧を更新しました。", pt: "A entrada mudou ou não existe mais. A lista foi atualizada.", zh: "该条目已更改或不存在。列表已刷新。", es: "La entrada ha cambiado o ya no existe. Se actualizó la lista.", de: "Der Eintrag wurde geändert oder ist nicht mehr da. Die Liste wurde aktualisiert.", fr: "L’entrée a changé ou n’existe plus. La liste a été actualisée.", tr: "Girdi değişmiş veya kaldırılmış. Liste yenilendi.", tw: "項目已變更或不存在。清單已重新整理。", ko: "항목이 변경되었거나 없어졌습니다. 목록을 새로 고쳤습니다.", uk: "Запис змінився або його вже немає. Список оновлено.").into(),
            Failure::Refused => t!("Эту запись отсюда менять нельзя", "This entry cannot be changed from here", ja: "この項目はここから変更できません", pt: "Esta entrada não pode ser alterada aqui", zh: "无法在此处更改此条目", es: "Esta entrada no se puede cambiar desde aquí", de: "Dieser Eintrag kann hier nicht geändert werden", fr: "Cette entrée ne peut pas être modifiée ici", tr: "Bu girdi buradan değiştirilemez", tw: "無法從這裡變更此項目", ko: "이 항목은 여기에서 변경할 수 없습니다", uk: "Цей запис звідси змінити не можна").into(),
            Failure::NoBackup(e) => format!("{}\n{e}", t!("Не удалось сохранить копию, ничего не удалено.", "Could not save a copy, nothing was deleted.", ja: "コピーを保存できなかったため、何も削除していません。", pt: "Não foi possível salvar uma cópia; nada foi excluído.", zh: "无法保存副本，未删除任何内容。", es: "No se pudo guardar una copia; no se eliminó nada.", de: "Es konnte keine Kopie gespeichert werden, nichts wurde gelöscht.", fr: "Impossible d’enregistrer une copie, rien n’a été supprimé.", tr: "Kopya kaydedilemedi, hiçbir şey silinmedi.", tw: "無法儲存複本，未刪除任何項目。", ko: "복사본을 저장할 수 없어 아무것도 삭제하지 않았습니다.", uk: "Не вдалося зберегти копію, нічого не видалено.")),
            Failure::Kept => t!("Windows приняла изменение, но запись осталась прежней. Возможно, её возвращает сама программа.", "Windows accepted the change, but the entry is as before. The program may be putting it back.", ja: "Windows は変更を受け付けましたが、項目は元のままです。プログラムが戻している可能性があります。", pt: "O Windows aceitou a alteração, mas a entrada continua igual. Talvez o próprio programa a restaure.", zh: "Windows 接受了更改，但该条目仍和原来一样。可能是该程序把它改了回去。", es: "Windows aceptó el cambio, pero la entrada sigue igual. Quizá el propio programa la restaure.", de: "Windows hat die Änderung angenommen, aber der Eintrag ist unverändert. Vielleicht stellt das Programm ihn wieder her.", fr: "Windows a accepté la modification, mais l’entrée est inchangée. Le programme la rétablit peut-être.", tr: "Windows değişikliği kabul etti, ancak girdi eskisi gibi. Program onu geri koyuyor olabilir.", tw: "Windows 已接受變更，但項目仍與之前相同，可能是程式自行還原。", ko: "Windows에서 변경을 수락했지만 항목은 그대로입니다. 프로그램이 되돌려 놓는 것일 수 있습니다.", uk: "Windows прийняла зміну, але запис лишився таким самим. Можливо, його повертає сама програма.").into(),
            Failure::Code(c) => std::io::Error::from_raw_os_error(*c as i32).to_string(),
        }
    }
}

/// What may be done to an entry. `locked`: a policy holds it; `windows`: it belongs to Windows itself.
pub fn allowed(source: Source, action: Action, locked: bool, windows: bool) -> bool {
    !locked && !windows && match action {
        Action::Delete => source.deletable(),
        Action::On | Action::Off => source.switchable(),
    }
}

#[derive(Debug, PartialEq)]
enum Next {
    Done,
    Elevate,
    Fail(u32),
}

/// After an attempt with our own rights: only a refusal of an entry of the whole machine is worth asking an administrator for.
fn next(result: Result<(), u32>, needs_admin: bool, elevated: bool) -> Next {
    match result {
        Ok(()) => Next::Done,
        Err(ERROR_ACCESS_DENIED) if needs_admin && !elevated => Next::Elevate,
        Err(e) => Next::Fail(e),
    }
}

/// The attempt with the rights this process has. COM must be on.
fn attempt(item: &Item, action: Action) -> Result<(), u32> {
    let on = match action {
        Action::Delete => return delete(item),
        a => a == Action::On,
    };
    match item.source {
        Source::Task => com::set_task(&item.name, on),
        _ => autostart::set_enabled(item, on),
    }
}

fn delete(item: &Item) -> Result<(), u32> {
    if let Some(key) = item.source.run_key() {
        return if reg::delete_value(&key, &item.name) { Ok(()) } else { Err(ERROR_ACCESS_DENIED) };
    }
    match item.source {
        Source::Task => com::delete_task(&item.name),
        Source::UserFolder | Source::CommonFolder if look(&item.command) == entry::Seen::File => {
            std::fs::remove_file(&item.command).map_err(|e| e.raw_os_error().unwrap_or(1) as u32)
        }
        _ => Err(50),
    }
}

/// The present state of the entry: None when it is gone, or is another one now (`id` covers name and command).
fn lookup(source: Source, id: &str) -> Option<Item> {
    entry::items(source)?.into_iter().find(|i| entry::id(i) == id)
}

/// A service of Windows itself. Looked at anew each time: the list may have been wrong, or old.
fn windows_own(item: &Item) -> bool {
    if item.source != Source::Service || autostart::third_party_image(&item.command) {
        return false;
    }
    match entry::find(&autostart::service_command(&item.command)) {
        Target::File(f) => matches!(trust::check(&f), Sign::By(n) if trust::microsoft(&n)),
        _ => false,
    }
}

fn permitted(item: &Item, action: Action) -> bool {
    let locked = item.source == Source::Package && !autostart::packages::changeable(&item.name);
    allowed(item.source, action, locked, windows_own(item))
}

/// The whole action, for a worker thread with COM. `owner` gets the administrator prompt.
pub fn run(owner: HWND, source: Source, id: &str, action: Action) -> Result<(), Failure> {
    let item = lookup(source, id).ok_or(Failure::Gone)?;
    if !permitted(&item, action) {
        return Err(Failure::Refused);
    }
    if action == Action::Delete {
        backup::save(&item).map_err(Failure::NoBackup)?; // here, not in the elevated copy: that one may be another user
    }
    match next(attempt(&item, action), source.needs_admin(), proc::elevated()) {
        Next::Done => {}
        Next::Elevate => elevated::ask(owner, source, id, action)?,
        Next::Fail(ERROR_CANCELLED) => return Err(Failure::Cancelled),
        Next::Fail(e) => return Err(Failure::Code(e)),
    }
    let now = lookup(source, id);
    let as_asked = match action {
        Action::Delete => now.is_none(),
        a => now.is_none_or(|i| i.enabled == (a == Action::On)),
    };
    if as_asked { Ok(()) } else { Err(Failure::Kept) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_may_be_done() {
        use {Action::*, Source::*};
        let ok = |s, a| allowed(s, a, false, false);
        assert!(ok(HkcuRun, On) && ok(HkcuRun, Off) && ok(HkcuRun, Delete) && ok(Task, Delete) && ok(CommonFolder, Delete));
        assert!(ok(Service, Off) && !ok(Service, Delete) && ok(Package, Off) && !ok(Package, Delete));
        assert!(!ok(HklmRunOnce, Off) && ok(HklmRunOnce, Delete));
        for s in [Winlogon, AppInit, Debugger, HkcuPolicyRun, HklmPolicyRun] {
            assert!(Action::ALL.into_iter().all(|a| !ok(s, a)), "{s:?}");
        }
        assert!(!allowed(Package, Off, true, false) && !allowed(Service, Off, false, true));
    }

    #[test]
    fn administrator_rights_are_asked_for_once_and_only_when_they_help() {
        assert_eq!(next(Ok(()), true, false), Next::Done);
        assert_eq!(next(Err(5), true, false), Next::Elevate);
        assert_eq!(next(Err(5), true, true), Next::Fail(5), "already elevated: no loop");
        assert_eq!(next(Err(5), false, false), Next::Fail(5), "the user's own entry: another account would not see it");
        assert_eq!(next(Err(2), true, false), Next::Fail(2));
    }

    #[test]
    fn off_on_and_delete_with_a_copy() {
        let _com = com::Apartment::new();
        let (key, name) = (Source::HkcuRunOnce.run_key().unwrap(), "winrust-change-test");
        let run_key = Source::HkcuRun.run_key().unwrap();
        assert!(reg::set_text(&key, name, "x.exe") && reg::set_text(&run_key, name, r#""C:\q\y.exe" "a\b""#));
        let find = |s| entry::items(s).unwrap().into_iter().find(|i: &Item| i.name == name);
        let id = entry::id(&find(Source::HkcuRun).unwrap());
        let go = |a| run(std::ptr::null_mut(), Source::HkcuRun, &id, a);
        assert_eq!(go(Action::Off), Ok(()));
        assert!(!find(Source::HkcuRun).unwrap().enabled);
        assert_eq!((go(Action::On), find(Source::HkcuRun).unwrap().enabled), (Ok(()), true));
        assert_eq!(run(std::ptr::null_mut(), Source::HkcuRunOnce, &id, Action::Delete), Err(Failure::Gone), "the same name elsewhere is another entry");
        reg::set_text(&run_key, name, "changed.exe");
        assert_eq!(go(Action::Delete), Err(Failure::Gone), "not what the user saw");
        reg::set_text(&run_key, name, r#""C:\q\y.exe" "a\b""#);
        assert_eq!((go(Action::Delete), find(Source::HkcuRun)), (Ok(()), None));
        let once = entry::id(&find(Source::HkcuRunOnce).unwrap());
        assert_eq!(run(std::ptr::null_mut(), Source::HkcuRunOnce, &once, Action::Off), Err(Failure::Refused));
        assert_eq!(run(std::ptr::null_mut(), Source::HkcuRunOnce, &once, Action::Delete), Ok(()));
        let copies: Vec<_> = std::fs::read_dir(backup_folder().unwrap()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(name)).collect();
        assert_eq!(copies.len(), 2);
        copies.iter().for_each(|c| std::fs::remove_file(c.path()).unwrap());
        reg::delete_value(&winrust_common::startup::Scope::HkcuRun.approved_path(), name);
    }
}
