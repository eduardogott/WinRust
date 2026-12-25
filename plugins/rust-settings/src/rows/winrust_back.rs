//! "Go back to the previous version" on the updates page.
use super::winrust_apply::{ElevatedErr, run_elevated_hidden};
use super::winrust_updates::{WR_CHECK, WrCheck};
use super::*;

/// Asks, then lets the elevated installer put the version before the last update back. It restarts the running programs,
/// this window among them, so usually only a failure is still seen here.
pub(crate) fn run_winrust_back() {
    let Some(from) = winrust_common::install::previous_version() else { return };
    if WR_CHECK.lock().unwrap().as_ref().is_some_and(|c| c.busy) {
        return;
    }
    std::thread::spawn(move || {
        let label = winrust_common::install::go_back_label(&from);
        let ask = winrust_common::install::go_back_text(&from);
        if unsafe { MessageBoxW(std::ptr::null_mut(), wide(&ask).as_ptr(), wide(&label).as_ptr(), MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONQUESTION) } != IDOK {
            return;
        }
        *WR_CHECK.lock().unwrap() = Some(WrCheck { busy: true, prog_label: Some(label.clone()), prog_pct: 40, note: label.clone(), ..Default::default() });
        ping();
        let code = run_elevated_hidden(&winrust_common::install::self_exe(), "previous --yes");
        let note = match code {
            Ok(0) => String::new(),
            Err(ElevatedErr::Canceled) => t!("Отменено.", "Canceled.", ja: "キャンセルされました。", pt: "Cancelado.", zh: "已取消。", es: "Cancelado.", de: "Abgebrochen.", fr: "Annulé.", tr: "İptal edildi.", tw: "已取消。", uk: "Скасовано.").into(),
            _ => tf!("{label}: не получилось, см. %ProgramData%\\plugin-launcher\\install.log", "{label}: failed, see %ProgramData%\\plugin-launcher\\install.log", pt: "{label}: falhou, veja %ProgramData%\\plugin-launcher\\install.log", es: "{label}: falló, consulte %ProgramData%\\plugin-launcher\\install.log", de: "{label}: fehlgeschlagen, siehe %ProgramData%\\plugin-launcher\\install.log", fr: "{label} : échec, voir %ProgramData%\\plugin-launcher\\install.log", tw: "{label}：失敗，請參閱 %ProgramData%\\plugin-launcher\\install.log", uk: "{label}: не вдалося, див. %ProgramData%\\plugin-launcher\\install.log"),
        };
        *WR_CHECK.lock().unwrap() = Some(WrCheck { is_error: !note.is_empty(), note, ..Default::default() });
        ping();
    });
}
