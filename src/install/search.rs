//! rust-search: NTFS search service + Alt+Space launcher, next to Windows Search; switches that off (reversibly) only when the
//! user chose so in the component's settings.
use crate::*;
use super::search_mode::{self as mode, Change};

/// Where launchers before the change journal kept the originals; turned into the journal's first lines, then deleted.
pub(crate) const STATE: &str = r"HKLM\SOFTWARE\plugin-launcher\rust-search";
pub(crate) const SB_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Search";

pub(crate) const SH_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchHost.exe";

pub(crate) fn prog_dir() -> PathBuf {
    program_files().join("rs-search")
}

/// What this plugin changed in the system (journal.rs). An install by an older launcher is read from STATE: the Windows
/// defaults where it saved nothing.
pub(crate) fn journal() -> Result<Journal, String> {
    let j = Journal::open("rust-search", || {
        if run("reg", &["query", STATE]).is_err() && !prog_dir().join("rs.exe").is_file() {
            return vec![]; // never installed
        }
        let ws = svc_mode(reg_dword(STATE, "WSearchStart"), reg_dword(STATE, "WSearchDelayed")).unwrap_or("delayed-auto");
        let sb = reg_dword(STATE, "SearchboxMode").unwrap_or(2);
        vec![
            Entry::Svc { name: "WSearch".into(), mode: ws.into() },
            Entry::Reg { key: SH_KEY.into(), name: "Debugger".into(), old: None },
            Entry::Reg { key: SB_KEY.into(), name: "SearchboxTaskbarMode".into(), old: Some(("REG_DWORD".into(), sb.to_string())) },
        ]
    })?;
    let _ = run("reg", &["delete", STATE, "/f"]);
    Ok(j)
}

/// Stripped Windows builds (LTSC ISOs run through a debloater) have no WSearch service: nothing to switch off, not an error.
pub(crate) fn has_wsearch() -> bool {
    run("sc.exe", &["query", "WSearch"]).is_ok()
}

/// The switch in the component's settings: Windows' own search stays on next to ours (#1011) unless it says 0. In HKLM, where
/// only an administrator writes; a preference, so it outlives an uninstall.
const KEEP_KEY: &str = r"HKLM\SOFTWARE\plugin-launcher";
const KEEP: &str = "KeepWindowsSearch";

fn choice() -> Option<u32> {
    i18n::reg::get_dword(KEEP_KEY, KEEP)
}

/// What the switch shows.
pub(crate) fn windows_search_on() -> bool {
    mode::shown_on(choice(), i18n::reg::exists(SH_KEY, Some("Debugger")))
}

/// What the component says instead of its usual text (and warning) while the switch says off.
pub(crate) fn off_text(plugin: &str) -> Option<&'static str> {
    (plugin == "rust-search" && !mode::keeps(choice())).then(|| t!("Быстрый поиск файлов по NTFS (Alt+Space). Поиск Windows выключен: служба WSearch ОТКЛЮЧЕНА, SearchHost.exe заблокирован, строка поиска на панели задач скрыта, поэтому поиск в Пуске, Проводнике и Outlook не работает. Включить его обратно можно в настройках компонента.", "Fast NTFS file search (Alt+Space). Windows Search is switched off: the WSearch service is DISABLED, SearchHost.exe blocked and the taskbar search box hidden, so search in Start, Explorer and Outlook stops working. It can be switched back on in the component's settings.", ja: "NTFS の高速ファイル検索 (Alt+Space)。Windows 検索はオフです: WSearch サービスは無効、SearchHost.exe はブロック、タスクバーの検索ボックスは非表示になり、スタート、エクスプローラー、Outlook での検索は動作しません。コンポーネントの設定でオンに戻せます。", pt: "Pesquisa rápida de arquivos em NTFS (Alt+Espaço). A Pesquisa do Windows está desligada: o serviço WSearch fica DESATIVADO, o SearchHost.exe bloqueado e a caixa de pesquisa da barra de tarefas oculta, por isso a pesquisa no Iniciar, no Explorer e no Outlook deixa de funcionar. Ela pode ser religada nas configurações do componente.", zh: "基于 NTFS 的快速文件搜索（Alt+Space）。Windows 搜索已关闭：WSearch 服务被停用，SearchHost.exe 被拦截，任务栏搜索框被隐藏，因此开始菜单、资源管理器和 Outlook 里的搜索不可用。可在组件设置中重新开启。", es: "Búsqueda rápida de archivos en NTFS (Alt+Espacio). La Búsqueda de Windows está desactivada: el servicio WSearch queda DESACTIVADO, SearchHost.exe bloqueado y el cuadro de búsqueda de la barra de tareas oculto, así que no funciona la búsqueda en Inicio, el Explorador ni Outlook. Se puede volver a activar en la configuración del componente.", de: "Schnelle NTFS-Dateisuche (Alt+Space). Die Windows-Suche ist ausgeschaltet: Der Dienst WSearch ist DEAKTIVIERT, SearchHost.exe blockiert und das Suchfeld der Taskleiste ausgeblendet, daher funktioniert die Suche in Start, Explorer und Outlook nicht. In den Einstellungen der Komponente lässt sie sich wieder einschalten.", fr: "Recherche rapide de fichiers NTFS (Alt+Espace). La recherche Windows est désactivée : le service WSearch est DÉSACTIVÉ, SearchHost.exe bloqué et la zone de recherche de la barre des tâches masquée ; la recherche dans Démarrer, l’Explorateur et Outlook ne fonctionne donc plus. Vous pouvez la réactiver dans les paramètres du composant.", tr: "Hızlı NTFS dosya araması (Alt+Space). Windows Arama kapalı: WSearch hizmeti DEVRE DIŞI, SearchHost.exe engelli ve görev çubuğundaki arama kutusu gizli; bu yüzden Başlat, Dosya Gezgini ve Outlook içindeki arama çalışmaz. Bileşenin ayarlarından yeniden açılabilir.", tw: "基於 NTFS 的快速檔案搜尋（Alt+Space）。Windows 搜尋已關閉：WSearch 服務已停用，SearchHost.exe 遭到封鎖，工作列搜尋方塊已隱藏，因此開始功能表、檔案總管與 Outlook 中的搜尋無法運作。可在元件設定中重新開啟。", ko: "빠른 NTFS 파일 검색(Alt+Space). Windows 검색이 꺼져 있습니다. WSearch 서비스는 사용 안 함, SearchHost.exe는 차단, 작업 표시줄 검색 상자는 숨김 상태이므로 시작 메뉴, 파일 탐색기, Outlook 검색이 작동하지 않습니다. 구성 요소 설정에서 다시 켤 수 있습니다.", uk: "Швидкий пошук файлів по NTFS (Alt+Space). Пошук Windows вимкнено: службу WSearch ВИМКНЕНО, SearchHost.exe заблоковано, рядок пошуку на панелі завдань приховано, тому пошук у меню «Пуск», Провіднику та Outlook не працює. Увімкнути його знову можна в налаштуваннях компонента."))
}

/// Turns the switch. With the search installed Windows changes at once; else the next install reads it. The choice is stored
/// last: after an error the switch stands where it was and the same click tries again.
pub(crate) fn set_keep_windows_search(keep: bool) -> Result<(), String> {
    WARN.lock().unwrap().clear();
    let change = mode::change(Some(keep as u32), prog_dir().join("rs.exe").is_file());
    if change != Change::Nothing {
        init()?; // whose taskbar setting it is
        let j = journal()?;
        // the launcher looks for the SearchHost block only when it starts, and from then on ends SearchHost
        let running = run("taskkill", &["/f", "/im", "rs-launcher.exe"]).is_ok();
        let r = if change == Change::Block { block_windows_search(&j) } else { give_back_windows_search(&j) };
        if running {
            let _ = winrust_common::launch::program(&prog_dir().join("rs-launcher.exe").to_string_lossy());
        }
        r?;
    }
    run("reg", &["add", KEEP_KEY, "/v", KEEP, "/t", "REG_DWORD", "/d", if keep { "1" } else { "0" }, "/f"])?;
    log(&format!("rust-search: {KEEP}={} {}", keep as u8, WARN.lock().unwrap().join(" | ")));
    Ok(())
}

/// Windows Search off, every old value in the journal first.
fn block_windows_search(j: &Journal) -> Result<(), String> {
    if has_wsearch() {
        j.set_svc("WSearch", "disabled")?;
        let _ = run("sc.exe", &["stop", "WSearch"]);
    } else {
        WARN.lock().unwrap().push(t!("службы Windows Search (WSearch) нет в этой системе: шаг пропущен", "the Windows Search service (WSearch) does not exist on this system: step skipped", ja: "Windows Search サービス (WSearch) がこのシステムに存在しません: 手順をスキップしました", pt: "o serviço Pesquisa do Windows (WSearch) não existe neste sistema: etapa ignorada", zh: "此系统上不存在 Windows Search 服务（WSearch）：已跳过该步骤", es: "el servicio Búsqueda de Windows (WSearch) no existe en este sistema: paso omitido", de: "Der Windows-Suchdienst (WSearch) existiert auf diesem System nicht: Schritt übersprungen", fr: "le service Windows Search (WSearch) n’existe pas sur ce système : étape ignorée", tr: "Bu sistemde Windows Arama hizmeti (WSearch) mevcut değil: adım atlandı", tw: "此系統上不存在 Windows Search 服務（WSearch）：已略過此步驟", uk: "служби Windows Search (WSearch) немає в цій системі: крок пропущено").into());
    }
    // SearchHost.exe (the Start/Win+S search UI) is not a service, so it gets the same IFEO trick as taskmgr: Windows runs `cmd /c exit` instead.
    j.set_reg(SH_KEY, "Debugger", "REG_SZ", "cmd.exe /c exit")?;
    let _ = run("taskkill", &["/f", "/im", "SearchHost.exe"]);
    // cosmetic, and UCPD may deny it (#299)
    soft("SearchboxTaskbarMode", j.set_reg(SB_KEY, "SearchboxTaskbarMode", "REG_DWORD", "0"));
    Ok(())
}

/// Windows Search as it was before the install (one that was off stays off).
fn give_back_windows_search(j: &Journal) -> Result<(), String> {
    let ours = j.changed_svc("WSearch")?; // else there is nothing to start: a stopped one stays stopped
    j.give_back()?;
    if ours {
        start_wsearch();
    }
    Ok(())
}

fn start_wsearch() {
    let k = svc_key("WSearch");
    if svc_mode(reg_dword(&k, "Start"), reg_dword(&k, "DelayedAutostart")).is_some_and(|m| m.ends_with("auto")) {
        let _ = run("sc.exe", &["start", "WSearch"]);
    }
}

pub(crate) fn install() -> Result<(), String> {
    let j = journal()?; // before anything changes: a failed install is rolled back from it
    let change = mode::change(choice(), true);
    if change == Change::GiveBack {
        give_back_windows_search(&j)?; // an update; before the launcher starts, which ends SearchHost while the block is there
    }
    with_payload(&["rs.exe", "rs-launcher.exe"], |src| {
        run(src.join("rs.exe").to_str().unwrap(), &["--install"])?; // copies itself to Program Files, registers boot tasks
        let dst = prog_dir().join("rs-launcher.exe"); // must live somewhere stable: --autostart registers its own path
        let _ = run("taskkill", &["/f", "/im", "rs-launcher.exe"]);
        put(&src.join("rs-launcher.exe"), &dst)?;
        if logon_task("rs-launcher", &dst) {
            let _ = run("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "rs-launcher", "/f"]);
        } else {
            run(dst.to_str().unwrap(), &["--autostart"])?; // fallback: Run key
        }
        // with the desktop user's normal token (launch::program): started from here it would inherit admin rights, and
        // every file opened from search would run elevated too.
        let _ = winrust_common::launch::program(&dst.to_string_lossy());
        if change == Change::Block {
            block_windows_search(&j)?;
        }
        Ok(())
    })
}

pub(crate) fn uninstall() -> Result<(), String> {
    // Restore Windows Search before removing the launcher. An error leaves the plugin available for a retry.
    let j = journal()?;
    let ours = j.changed_svc("WSearch")?;
    j.undo()?;
    let _ = run("taskkill", &["/f", "/im", "rs-launcher.exe"]);
    let _ = run("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "rs-launcher", "/f"]);
    let _ = crate::task::delete("rs-launcher");
    if ours {
        start_wsearch();
    }
    // run the unpacked copy: an exe cannot delete itself, so the installed one would leave its folder behind
    let files = with_payload(&["rs.exe"], |src| run(src.join("rs.exe").to_str().unwrap(), &["--uninstall"]));
    let _ = fs::remove_dir_all(prog_dir());
    // what the text search remembered about the user's files (the registry backups next to it stay)
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let _ = fs::remove_file(std::path::Path::new(&local).join(r"rs-search\content.bin"));
    }
    // the names of all files of each drive: the service writes them into the profile of its account, SYSTEM
    if let Some(windows) = std::env::var_os("SystemRoot") {
        let dir = std::path::Path::new(&windows).join(r"System32\config\systemprofile\AppData\Local\rs-search");
        ('A'..='Z').for_each(|d| _ = fs::remove_file(dir.join(format!("index-{d}.bin"))));
        ('A'..='Z').for_each(|d| _ = fs::remove_file(dir.join(format!("index-{d}.tmp"))));
        let _ = fs::remove_dir(dir);
    }
    files
}
