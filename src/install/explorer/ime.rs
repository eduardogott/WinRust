//! With Explorer replaced on Windows 10 the list of Microsoft Pinyin never opens (docs/known-issues.md). Its older engine draws
//! the list itself: it is turned on for the user, and the choice goes back with the uninstall.
use super::ime_rule::needed;
use crate::*;

const POLICY: &str = r"HKCU\Software\Policies\Microsoft\InputMethod\Settings\CHS";
const VALUE: &str = "ConfigureImeVersion";
const METHODS: &str = r"HKCU\Control Panel\International\User Profile";

fn journal() -> Result<Journal, String> {
    Journal::open("rust-explorer-ime", Vec::new)
}

pub(super) fn use_older_pinyin(sid: &str) -> Result<(), String> {
    let key = i18n::reg::for_user(POLICY, sid);
    let methods = out("reg", &["query", &i18n::reg::for_user(METHODS, sid), "/s"]).unwrap_or_default();
    if !needed(winrust_common::windows_build(), &methods, reg_get(&key, VALUE)?.is_some()) {
        return Ok(());
    }
    journal()?.set_reg(&key, VALUE, "REG_DWORD", "1")?;
    restart();
    WARN.lock().unwrap().push(t!(
        "Microsoft Pinyin переведён на прежнюю версию: с новой список вариантов не открывается без Проводника. Если его всё ещё нет, выйдите из системы и войдите снова.",
        "Microsoft Pinyin was switched to its previous version: the list of the new one does not open without Explorer. If it is still missing, sign out and in again.",
        ja: "Microsoft Pinyin を以前のバージョンに切り替えました。新しいバージョンの候補一覧はエクスプローラーなしでは開きません。まだ表示されない場合は、サインアウトしてからサインインし直してください。",
        pt: "O Microsoft Pinyin passou para a versão anterior: a lista da nova não abre sem o Explorer. Se ela ainda não aparecer, saia e entre novamente.",
        zh: "已将微软拼音切换到以前的版本：没有资源管理器时，新版本的候选窗口无法打开。如果仍然不显示，请注销后重新登录。",
        es: "Microsoft Pinyin pasó a su versión anterior: la lista de la nueva no se abre sin el Explorador. Si sigue sin aparecer, cierra la sesión y vuelve a iniciarla.",
        de: "Microsoft Pinyin wurde auf die vorherige Version umgestellt: Die Liste der neuen öffnet sich ohne den Explorer nicht. Fehlt sie weiterhin, ab- und wieder anmelden.",
        fr: "Microsoft Pinyin est passé à sa version précédente : la liste de la nouvelle ne s’ouvre pas sans l’Explorateur. Si elle manque encore, déconnectez-vous puis reconnectez-vous.",
        tr: "Microsoft Pinyin önceki sürümüne geçirildi: yeni sürümün listesi Explorer olmadan açılmıyor. Hâlâ görünmüyorsa oturumu kapatıp yeniden açın.",
        tw: "已將微軟拼音切換為先前的版本：沒有檔案總管時，新版本的候選字視窗無法開啟。若仍未顯示，請登出後再重新登入。",
        ko: "Microsoft Pinyin을 이전 버전으로 바꿨습니다. 새 버전의 후보 목록은 탐색기 없이는 열리지 않습니다. 그래도 보이지 않으면 로그아웃했다가 다시 로그인하세요.",
        uk: "Microsoft Pinyin переведено на попередню версію: список нової не відкривається без Провідника. Якщо його досі немає, вийдіть із системи й увійдіть знову."
    ).into());
    Ok(())
}

pub(super) fn give_back() -> Result<(), String> {
    let j = journal()?;
    let changed = j.has_entries()?;
    j.undo()?;
    if changed {
        restart();
    }
    Ok(())
}

/// The next key typed starts it again, with the engine of the policy.
fn restart() {
    let _ = run("taskkill", &["/f", "/im", "ChsIME.exe"]);
}
