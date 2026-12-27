//! "Restore Windows": takes out every component, looks at what is left, and says what could not be put back.
use crate::*;
use super::sweep;

/// The Speed page's and debloat's saved values: while a list is there, something in Windows is still switched off.
fn undo_lists() -> Vec<String> {
    let Ok(dir) = fs::read_dir(program_data().join("winrust-debloat")) else { return vec![] };
    let names = dir.filter_map(|f| f.ok()?.file_name().into_string().ok());
    names.filter_map(|n| Some(n.strip_prefix("undo")?.strip_suffix(".txt")?.trim_start_matches('-').to_string())).collect()
}

/// The tools do this when they are removed. A list is still there when one of them was deleted by hand or by an antivirus.
fn undo_debloat() -> Result<(), String> {
    let groups = undo_lists();
    if groups.is_empty() {
        return Ok(());
    }
    with_payload(&["debloat.exe"], |d| {
        let exe = d.join("debloat.exe").display().to_string();
        let errs: Vec<String> = groups.iter().filter_map(|g| if g.is_empty() { out(&exe, &["--undo"]) } else { out(&exe, &["--undo", g]) }.err()).collect();
        if errs.is_empty() { Ok(()) } else { Err(errs.join("; ")) }
    })
}

/// Reverse install order: rust-explorer (which switched Explorer off) goes before topbar, else the session is left with no
/// panel and no shell.
fn remove_all() -> Vec<String> {
    let there = PLUGINS.iter().rev().filter(|p| (p.installed)() || leftovers(p.name));
    there.filter_map(|p| p.actions.and_then(|a| a.1().err().map(|e| format!("{}: {e}", p.name)))).collect()
}

pub(crate) fn rollback() -> Result<String, String> {
    WARN.lock().unwrap().clear();
    init_soft();
    log("restore: start");
    let mut errs = remove_all();
    if !errs.is_empty() {
        // a file in use or a service that was just stopping: the second time it usually works
        log(&format!("restore, once more: {}", errs.join("; ")));
        thread::sleep(std::time::Duration::from_secs(2));
        errs = remove_all();
    }
    if let Err(e) = undo_debloat() {
        errs.push(e);
    }
    updater_sync(); // nothing left: the update task and the installer copy go too
    // a component that would not go keeps what it needs; it is repeated from this window
    if errs.is_empty() {
        errs = sweep::after_removal();
    }
    let still = sweep::folders_left();
    if errs.is_empty() && !still.is_empty() {
        WARN.lock().unwrap().push(still.join(", "));
    }
    log(&format!("restore: {}", if errs.is_empty() { "done, nothing of WinRust left in Windows".into() } else { errs.join("; ") }));
    let warnings = WARN.lock().unwrap().join(" | ");
    let note = if warnings.is_empty() { "" } else {
        log(&format!("rollback: {warnings}"));
        t!(" Есть предупреждения (см. %ProgramData%\\plugin-launcher\\install.log).", " See warnings in %ProgramData%\\plugin-launcher\\install.log.", ja: " 警告は %ProgramData%\\plugin-launcher\\install.log を参照してください。", pt: " Veja os avisos em %ProgramData%\\plugin-launcher\\install.log.", zh: " 警告请见 %ProgramData%\\plugin-launcher\\install.log。", es: " Consulta las advertencias en %ProgramData%\\plugin-launcher\\install.log.", de: " Warnungen siehe %ProgramData%\\plugin-launcher\\install.log.", fr: " Voir les avertissements dans %ProgramData%\\plugin-launcher\\install.log.", tr: " %ProgramData%\\plugin-launcher\\install.log dosyasındaki uyarıları inceleyin.", tw: " 請參閱 %ProgramData%\\plugin-launcher\\install.log 中的警告。", uk: " Див. попередження у %ProgramData%\\plugin-launcher\\install.log.")
    };
    if errs.is_empty() {
        Ok(tf!("Windows снова как раньше: все компоненты удалены, проверено.{note}", "Windows is as it was: all components are removed, and this was checked.{note}", ja: "Windows は元の状態に戻りました。すべてのコンポーネントを削除し、確認しました。{note}", pt: "O Windows está como antes: todos os componentes foram removidos, e isso foi verificado.{note}", zh: "Windows 已恢复原样：所有组件均已移除并经过检查。{note}", es: "Windows está como antes: se quitaron todos los componentes y se ha comprobado.{note}", de: "Windows ist wie zuvor: Alle Komponenten sind entfernt, und das wurde geprüft.{note}", fr: "Windows est comme avant : tous les composants ont été supprimés, et cela a été vérifié.{note}", tr: "Windows eskisi gibi: tüm bileşenler kaldırıldı ve bu denetlendi.{note}", tw: "Windows 已恢復原狀：所有元件均已移除並經過檢查。{note}", ko: "Windows가 이전 상태로 돌아왔습니다. 모든 구성 요소를 제거하고 확인했습니다.{note}", uk: "Windows знову як раніше: усі компоненти видалено, це перевірено.{note}"))
    } else {
        Err(format!("{}{note}", errs.join("; ")))
    }
}
