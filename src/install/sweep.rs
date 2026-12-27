//! Looks at the places in Windows that name one of our programs and takes our name out: after "Remove WinRust" everywhere,
//! and at every sign-in where the program is gone (an antivirus took it), as Notepad or Task Manager would not start at all.
use crate::*;
use super::sweep_rule::{FOLDERS, exe_of, ours};
use i18n::reg::{delete_value, get_dword, get_text, set_dword, subkeys, valid_sid, values};

const IFEO: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";
/// Looks after the redirects at sign-in: `WinRust.exe mend`.
const TASK: &str = "WinRust-check";
/// Every task this installer has ever made.
const TASKS: [&str; 9] = ["topbar", "reshell", "rs-overlay", "rs-launcher", "rs-search", "rtaskmgr", "WinRust-update", "WinRust drive check", TASK];

/// `gone` decides which of our programs count: after a removal all, else only the ones that are not there.
fn mine(command: &str, gone: fn(&Path) -> bool) -> bool {
    exe_of(command).is_some_and(|e| ours(&e, &program_files()) && gone(&e))
}

/// Takes the redirects back; what was found, and whether it could be taken out.
fn redirects(gone: fn(&Path) -> bool) -> Vec<(String, bool)> {
    let mut found = vec![];
    for name in subkeys(IFEO) {
        let key = format!(r"{IFEO}\{name}");
        if !get_text(&key, "Debugger").is_some_and(|d| mine(&d, gone)) {
            continue;
        }
        let ok = delete_value(&key, "Debugger");
        // Windows 11 sends notepad.exe to its Store app through this filter, which the install had switched off
        if ok && get_dword(&key, "WinRustUseFilter") == Some(1) && set_dword(&key, "UseFilter", 1) {
            delete_value(&key, "WinRustUseFilter");
        }
        found.push((format!("{name} (Image File Execution Options)"), ok));
    }
    found
}

/// Programs started at sign-in, and the shell, of all users and of each one that is signed in.
fn starts(gone: fn(&Path) -> bool) -> Vec<(String, bool)> {
    let run = |root: &str| format!(r"{root}\Software\Microsoft\Windows\CurrentVersion\Run");
    let users: Vec<String> = subkeys("HKU").into_iter().filter(|s| valid_sid(s)).map(|s| format!(r"HKU\{s}")).collect();
    let mut found = vec![];
    for key in users.iter().map(|u| run(u)).chain([run("HKLM")]) {
        for (name, ty, data) in values(&key) {
            if i18n::reg::text(ty, &data).is_some_and(|c| mine(&c, gone)) {
                found.push((format!(r"{key}\{name}"), delete_value(&key, &name)));
            }
        }
    }
    for u in &users {
        let key = format!(r"{u}\Software\Microsoft\Windows NT\CurrentVersion\Winlogon");
        if get_text(&key, "Shell").is_some_and(|c| mine(&c, gone)) {
            found.push((format!(r"{key}\Shell"), delete_value(&key, "Shell")));
        }
    }
    found
}

/// After everything was removed: takes out what still names us and says what could not be.
pub(crate) fn after_removal() -> Vec<String> {
    let all = |_: &Path| true;
    let mut found = redirects(all);
    found.extend(starts(all));
    for t in TASKS.into_iter().filter(|t| crate::task::enabled(t).is_some()) {
        // the search's service task runs from its folder; any task of these names was made here
        found.push((format!("{t} (Task Scheduler)"), crate::task::delete(t).is_ok()));
    }
    if let Err(e) = super::explorer::clear_folders() {
        found.push((e, false));
    }
    for (what, ok) in &found {
        log(&format!("restore: {what}: {}", if *ok { "taken out" } else { "FAILED" }));
    }
    found.into_iter().filter(|f| !f.1).map(|f| f.0).collect()
}

/// Our folders that are still there: a file in use goes with the next restart.
pub(crate) fn folders_left() -> Vec<String> {
    let me = env::current_exe().unwrap_or_default();
    let dirs = FOLDERS.iter().map(|f| program_files().join(f));
    dirs.filter(|d| d.is_dir() && !me.starts_with(d)).map(|d| d.display().to_string()).collect()
}

/// `WinRust.exe mend`, at every sign-in as SYSTEM and with the hourly update check: Windows' own program opens again where
/// ours is gone. The component shows as damaged in the window and can be installed again.
pub(crate) fn mend() -> Result<String, String> {
    let gone = |e: &Path| fs::symlink_metadata(e).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    let mut found = redirects(gone);
    found.extend(starts(gone));
    if rx_dir().is_dir() && gone(&rx_dir().join("rust-explorer.exe")) {
        found.push(("rust-explorer".into(), super::explorer::clear_folders().is_ok()));
    }
    for (what, ok) in &found {
        log(&format!("mend: {what}: {}", if *ok { "its program is gone, Windows' own is back" } else { "FAILED" }));
    }
    Ok(format!("mend: {}", found.len()))
}

/// The task that runs `mend`, there as long as a component is.
pub(crate) fn watch_over() -> Result<(), String> {
    crate::task::Task { name: TASK, exe: &i18n::install::self_exe(), args: "mend", user: None, highest: true, when: crate::task::When::Logon }.register()
}

pub(crate) fn watch_over_no_more() {
    let _ = crate::task::delete(TASK);
}
