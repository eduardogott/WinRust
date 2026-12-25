//! "Go back to the previous version": which files are kept, the hold on the version left behind, and the way back.
use super::{previous, swap};
use super::*;

fn dir() -> PathBuf {
    home().join("previous")
}

fn held_file() -> PathBuf {
    home().join("held.txt")
}

/// The version the user went back from. The hourly update leaves it alone; a newer one is installed as usual.
pub(super) fn held() -> Option<String> {
    fs::read_to_string(held_file()).ok().map(|s| s.trim().to_string()).filter(|s| ver(s).is_some())
}

/// The user asked for an update by hand: also the version on hold may come again.
pub(crate) fn release_hold() {
    let _ = fs::remove_file(held_file());
}

/// Before an update from `from` to `to` replaces the first file: a copy of every installed program. A failure (a full disk) only
/// costs the way back, never the update.
pub(crate) fn keep_previous(from: &str, to: &str) {
    let mut files: Vec<PathBuf> = PAYLOAD.iter().flat_map(|(n, _)| targets(n)).filter(|t| t.is_file()).collect();
    files.sort();
    files.dedup();
    if let Err(e) = previous::keep(&dir(), from, to, &files) {
        log(&format!("previous version not kept: {e}"));
    }
}

/// Puts the programs back as they were before the last update and restarts the running ones.
pub(crate) fn go_back() -> Result<String, String> {
    let Some(lock) = UpdateLock::acquire() else {
        return Err(t!("обновление уже выполняется", "an update is running, try again in a minute", pt: "uma atualização está em andamento, tente de novo em um minuto", es: "hay una actualización en curso, inténtelo de nuevo en un minuto", de: "ein Update läuft gerade, versuchen Sie es in einer Minute erneut", fr: "une mise à jour est en cours, réessayez dans une minute", tw: "更新正在進行中，請稍後再試", uk: "триває оновлення, спробуйте за хвилину").into());
    };
    let Some(k) = i18n::install::previous_version().and_then(|_| previous::kept(&dir())) else {
        return Err(t!("предыдущая версия не сохранена", "no previous version is kept", pt: "nenhuma versão anterior foi guardada", es: "no se guardó ninguna versión anterior", de: "es ist keine vorherige Version gespeichert", fr: "aucune version précédente n’est conservée", tw: "沒有保留上一個版本", uk: "попередню версію не збережено").into());
    };
    previous::restore(&dir(), &k, &|new, t| swap::swap_all(new, t)).inspect_err(|e| log(&format!("go back to {}: {e}", k.from)))?;
    // under the lock: the updater must not bring the version back in between. After a failure above it can be tried again
    fs::write(held_file(), &k.to).map_err(|e| format!("{}: {e}", held_file().display()))?;
    let plugins = home().join("plugins.txt");
    fs::write(&plugins, &k.from).map_err(|e| format!("{}: {e}", plugins.display()))?; // the installed version from now on
    sync_arp_version(&k.from);
    save_state(None, "");
    drop(lock);
    let restarted = updater_ui::restart_all_stale();
    log(&format!("went back from {} to {}{}", k.to, k.from, restarted.err().map(|e| format!("; restart: {e}")).unwrap_or_default()));
    Ok(tf!("Возвращена версия {}. {} не установится снова, пока вы не обновите сами.", "Back at {}. {} will not be installed again until you update by hand.", pt: "De volta à versão {}. A {} só será instalada de novo se você atualizar manualmente.", es: "De vuelta en {}. {} no se instalará de nuevo hasta que actualice a mano.", de: "Wieder bei {}. {} wird erst wieder installiert, wenn Sie von Hand aktualisieren.", fr: "Retour à {}. {} ne sera pas réinstallée tant que vous n’aurez pas fait la mise à jour vous-même.", tw: "已回到 {}。除非您手動更新，否則不會再次安裝 {}。", uk: "Повернуто версію {}. {} не встановиться знову, доки ви не оновите самі.", k.from, k.to))
}
