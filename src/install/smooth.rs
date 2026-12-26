//! Smooth (`plugins/smooth`): the floating bar, its pill, Start and the panels, with the capture tool of topbar next to it
//! as `rust-snip.exe`. It hides the Windows taskbar itself, only while it runs, and never touches Explorer. Outside its
//! folder there are a Run value (the user may switch it off in Smooth) and a Start menu shortcut.
use crate::*;
use winrust_common::{launch, proc};

pub(crate) const SNIP_EXE: &str = "rust-snip.exe";

pub(crate) fn smooth_dir() -> PathBuf {
    program_files().join("smooth")
}

fn smooth_exe() -> PathBuf {
    smooth_dir().join("smooth.exe")
}

pub(crate) fn smooth_installed() -> bool {
    smooth_exe().is_file()
}

/// Two bars would hide the taskbar from each other and fight over the Win key.
pub(crate) fn one_bar(other: &str, there: bool) -> Result<(), String> {
    if !there {
        return Ok(());
    }
    Err(tf!(
        "сначала удалите {other}: две панели задач вместе не работают",
        "uninstall {other} first: two bars do not work together",
        ja: "先に {other} をアンインストールしてください: 2 つのバーは同時に使えません",
        pt: "desinstale {other} primeiro: duas barras não funcionam juntas",
        zh: "请先卸载 {other}：两个任务栏不能同时使用",
        es: "desinstala primero {other}: dos barras no funcionan juntas",
        de: "zuerst {other} deinstallieren: zwei Leisten arbeiten nicht zusammen",
        fr: "désinstallez d’abord {other} : deux barres ne fonctionnent pas ensemble",
        tr: "önce {other} bileşenini kaldırın: iki çubuk birlikte çalışmaz",
        tw: "請先解除安裝 {other}：兩個工作列無法同時使用",
        ko: "먼저 {other}을(를) 제거하세요: 두 개의 표시줄은 함께 작동하지 않습니다",
        uk: "спершу видаліть {other}: дві панелі разом не працюють"
    ))
}

pub(crate) fn smooth_install() -> Result<(), String> {
    if !winrust_common::win11() {
        return Err(t!("Smooth работает только в Windows 11", "Smooth needs Windows 11", ja: "Smooth には Windows 11 が必要です", pt: "O Smooth precisa do Windows 11", zh: "Smooth 需要 Windows 11", es: "Smooth necesita Windows 11", de: "Smooth braucht Windows 11", fr: "Smooth nécessite Windows 11", tr: "Smooth, Windows 11 gerektirir", tw: "Smooth 需要 Windows 11", ko: "Smooth에는 Windows 11이 필요합니다", uk: "Smooth потребує Windows 11").into());
    }
    one_bar("topbar", bar_dir().join("topbar.exe").is_file())?;
    with_payload(&["smooth.exe", "topbar.exe"], |d| {
        let (new, dst) = (d.join("smooth.exe"), smooth_exe());
        let fresh = !dst.is_file();
        let _ = run(&new.to_string_lossy(), &["--quit"]); // also a copy the user has from elsewhere: only one can run
        proc::kill_exe(&dst);
        fs::create_dir_all(smooth_dir()).map_err(|e| e.to_string())?;
        put(&new, &dst)?;
        let snip = smooth_dir().join(SNIP_EXE);
        proc::kill_exe(&snip);
        put(&d.join("topbar.exe"), &snip)?;
        if fresh {
            // an update keeps the user's choice in Smooth's own settings
            run("reg", &["add", RUN_KEY, "/v", "Smooth", "/t", "REG_SZ", "/d", &format!("\"{}\"", dst.display()), "/f"])?;
        }
        soft("Smooth", shortcut(&start_lnk("Smooth"), &dst, ""));
        let _ = launch::executable_args(&dst, &[]); // with the user's rights, never ours
        Ok(())
    })
}

/// Smooth takes back what it wrote for the user (`--leave`), with that user's rights; what it does not manage in time is
/// done from here. Its settings and lists stay in the user's folder.
pub(crate) fn smooth_uninstall() -> Result<(), String> {
    let exe = smooth_exe();
    if exe.is_file() {
        let _ = launch::executable_args(&exe, &["--leave"]);
        std::thread::sleep(std::time::Duration::from_secs(1));
        for _ in 0..70 {
            if !running(&exe) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        proc::kill_exe(&exe);
        run(&exe.to_string_lossy(), &["--restore"])?; // a failure keeps the exe, so the uninstall can be repeated
    }
    let _ = run("reg", &["delete", RUN_KEY, "/v", "Smooth", "/f"]);
    proc::kill_exe(&smooth_dir().join(SNIP_EXE));
    tool_remove("smooth.exe", &smooth_dir(), Some("Smooth"));
    Ok(())
}

fn running(exe: &Path) -> bool {
    let want = exe.to_string_lossy();
    proc::pids("smooth.exe").into_iter().any(|p| proc::exe_path(p).is_some_and(|e| e.eq_ignore_ascii_case(&want)))
}
