use super::*;
use winrust_common::assoc::{MARKDOWN, Opens, PDF, PHOTO};

pub(crate) fn st_install() -> Result<(), String> {
    let r = tool_install("rust-settings.exe", &st_dir(), Some("WinRust Settings")).and_then(|_| tool_install("rs-wallpaper.exe", &st_dir(), None));
    // the update ended a playing video wallpaper: start it again (it exits at once when none is chosen)
    let player = st_dir().join("rs-wallpaper.exe");
    if player.is_file() {
        let _ = winrust_common::launch::executable_args(&player, &[]);
    }
    // replacing the exe ended the night-light helper (same exe), and the filter then went away for good at the next game or
    // sleep. Only while it is on: a helper started with the filter off puts neutral colours over a calibrated screen.
    let exe = st_dir().join("rust-settings.exe");
    if exe.is_file() && reg_dword(r"HKCU\Software\WinRust\NightLight", "Kelvin").is_some_and(|k| k > 0) {
        let _ = winrust_common::launch::executable_args(&exe, &["--nightlight"]);
    }
    r
}

pub(crate) fn st_uninstall() -> Result<(), String> {
    i18n::proc::kill_exe(&st_dir().join("rs-wallpaper.exe"));
    let _ = run("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "WinRustWallpaper", "/f"]);
    tool_remove("rust-settings.exe", &st_dir(), Some("WinRust Settings")); // also ends the night-light helper (same exe)
    // what the night-light switch left for the user: its autostart value and its setting
    let _ = run("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "WinRustNightLight", "/f"]);
    let _ = run("reg", &["delete", r"HKCU\Software\WinRust\NightLight", "/f"]);
    // right-click menu entries turned off in Settings (data "WinRust") come back; the user's own blocks stay
    let blocked = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Shell Extensions\Blocked";
    if let Ok(list) = out("reg", &["query", blocked, "/f", "WinRust", "/d", "/e"]) {
        for id in list.lines().filter_map(|l| l.split_whitespace().next()).filter(|id| id.starts_with('{')) {
            let _ = run("reg", &["delete", blocked, "/v", id, "/f"]);
        }
    }
    Ok(())
}

pub(crate) fn ks_install() -> Result<(), String> {
    tool_install("rust-shortcuts.exe", &ks_dir(), Some("WinRust Shortcuts"))
}

pub(crate) fn ks_uninstall() -> Result<(), String> {
    tool_remove("rust-shortcuts.exe", &ks_dir(), Some("WinRust Shortcuts"));
    Ok(())
}

/// rust-notes has a second entry: a blank Markdown file in a window of its own.
const MD_LNK: &str = "WinRust Markdown";

/// The manual is for the first days: its icon lies on the desktop, too.
const MANUAL_LNK: &str = "WinRust Manual";

/// The desktop of all users: nobody has to be signed in for an install, and an administrator may do it for somebody else.
fn on_desktop(name: &str) -> PathBuf {
    let all = i18n::reg::get_text(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", "Common Desktop").filter(|d| !d.is_empty()).map(PathBuf::from);
    let folder = all.or_else(|| Some(PathBuf::from(env::var_os("PUBLIC")?).join("Desktop"))).unwrap_or_else(|| PathBuf::from(r"C:\Users\Public\Desktop"));
    folder.join(format!("{name}.lnk"))
}

/// The Start menu name of a small tool.
fn small_lnk(name: &str) -> &'static str {
    match name {
        "rust-network" => "WinRust Network",
        "rust-apps" => "WinRust Uninstaller",
        "rust-startup" => "WinRust Startup",
        "rust-pdf" => "WinRust PDF",
        "rust-notes" => "WinRust Notes",
        "rust-convert" => "WinRust Converter",
        "rust-manual" => MANUAL_LNK,
        _ => "WinRust Color Picker",
    }
}

pub(crate) fn small_install(name: &str) -> Result<(), String> {
    let (file, dir) = (format!("{name}.exe"), small_dir(name));
    let first = !small_installed(name);
    tool_install(&file, &dir, Some(small_lnk(name)))?;
    match name {
        "rust-pdf" => opens(&PDF, &dir, &file),
        "rust-manual" => {
            if first { // an update does not bring back an icon somebody has deleted
                soft(MANUAL_LNK, shortcut(&on_desktop(MANUAL_LNK), &dir.join(&file), ""));
            }
            Ok(())
        }
        "rust-notes" => {
            soft(MD_LNK, shortcut(&start_lnk(MD_LNK), &dir.join(&file), "--markdown"));
            opens(&MARKDOWN, &dir, &file)
        }
        _ => Ok(()),
    }
}

/// Takes back what the tool itself left in Windows (its firewall blocks, its autostart entry), then the tool.
pub(crate) fn small_uninstall(name: &str) -> Result<(), String> {
    let exe = small_dir(name).join(format!("{name}.exe"));
    let autostart = |value| _ = run("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", value, "/f"]);
    match name {
        // without the tool nobody would know why a program is offline: a failure keeps it, so it can be repeated
        "rust-network" => {
            if exe.is_file() {
                out(&exe.display().to_string(), &["--unblock-all"])?;
            }
            autostart("WinRustNetwork"); // the note about new programs
        }
        "rust-startup" => autostart("WinRustStartup"),
        "rust-color" => autostart("WinRustColor"),
        "rust-pdf" => opens_no_more(&PDF),
        "rust-manual" => _ = fs::remove_file(on_desktop(MANUAL_LNK)),
        "rust-notes" => {
            _ = fs::remove_file(start_lnk(MD_LNK));
            opens_no_more(&MARKDOWN); // the notebooks in Documents are the user's and stay
        }
        _ => {}
    }
    tool_remove(&format!("{name}.exe"), &small_dir(name), Some(small_lnk(name)));
    Ok(())
}

/// rust-explorer as a plain file manager next to the Windows taskbar (#196): nothing replaced, no topbar needed.
/// The copy has its own name: installing or removing it must not end the rust-explorer that is the shell.
pub(crate) fn files_dir() -> PathBuf {
    program_files().join("winrust-files")
}

pub(crate) const FILES_EXE: &str = "rs-files.exe";

pub(crate) fn files_install() -> Result<(), String> {
    with_payload(&["rust-explorer.exe"], |d| {
        let dst = files_dir().join(FILES_EXE);
        i18n::proc::kill_exe(&dst);
        fs::create_dir_all(files_dir()).map_err(|e| e.to_string())?;
        put(&d.join("rust-explorer.exe"), &dst)?;
        soft("WinRust Explorer", shortcut(&start_lnk("WinRust Explorer"), &dst, ""));
        Ok(())
    })
}

pub(crate) fn files_uninstall() -> Result<(), String> {
    tool_remove(FILES_EXE, &files_dir(), Some("WinRust Explorer"));
    Ok(())
}

/// Also moves an old install out of the real WizTree's folder: the shortcut then points at the new place.
pub(crate) fn wz_install() -> Result<(), String> {
    tool_install("wiztree.exe", &wz_dir(), Some("WinRust Disk"))?;
    wz_drop_old();
    Ok(())
}

pub(crate) fn wz_uninstall() -> Result<(), String> {
    tool_remove("wiztree.exe", &wz_dir(), Some("WinRust Disk"));
    wz_drop_old();
    Ok(())
}

/// "Open with" entry and a Default apps entry; the default itself stays the user's choice (Windows does not allow setting it from code).
fn opens(o: &Opens, dir: &Path, file: &str) -> Result<(), String> {
    let exe = dir.join(file).display().to_string().replace('\\', r"\\");
    let Opens { prog, app, key, what, about, exts } = o;
    let mut reg = format!(
        "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\{prog}]\r\n@=\"{what}\"\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\{prog}\\shell\\open\\command]\r\n@=\"\\\"{exe}\\\" \\\"%1\\\"\"\r\n\r\n\
         [HKEY_LOCAL_MACHINE\\SOFTWARE\\WinRust\\{key}\\Capabilities]\r\n\"ApplicationName\"=\"{app}\"\r\n\"ApplicationDescription\"=\"{about}\"\r\n\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\WinRust\\{key}\\Capabilities\\FileAssociations]\r\n"
    );
    for e in *exts {
        reg += &format!("\".{e}\"=\"{prog}\"\r\n");
    }
    reg += &format!("\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\RegisteredApplications]\r\n\"{app}\"=\"SOFTWARE\\\\WinRust\\\\{key}\\\\Capabilities\"\r\n");
    for e in *exts {
        reg += &format!("\r\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Classes\\.{e}\\OpenWithProgids]\r\n\"{prog}\"=hex(0):\r\n");
    }
    // the .reg lives in Program Files (admin-only), not %TEMP%
    let f = dir.join("register.reg");
    fs::write(&f, reg).map_err(|e| format!("{}: {e}", f.display()))?;
    let r = run("reg", &["import", &f.display().to_string()]);
    let _ = fs::remove_file(&f);
    r
}

fn opens_no_more(o: &Opens) {
    for e in o.exts {
        let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\.{e}\OpenWithProgids"), "/v", o.prog, "/f"]);
    }
    let _ = run("reg", &["delete", r"HKLM\SOFTWARE\RegisteredApplications", "/v", o.app, "/f"]);
    let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\Classes\{}", o.prog), "/f"]);
    let _ = run("reg", &["delete", &format!(r"HKLM\SOFTWARE\WinRust\{}", o.key), "/f"]);
}

pub(crate) fn pv_install() -> Result<(), String> {
    tool_install("photoview.exe", &pv_dir(), Some("Photo viewer"))?;
    opens(&PHOTO, &pv_dir(), "photoview.exe")
}

pub(crate) fn pv_uninstall() -> Result<(), String> {
    opens_no_more(&PHOTO);
    tool_remove("photoview.exe", &pv_dir(), Some("Photo viewer"));
    Ok(())
}

/// Installing = applying: debloat.exe --apply writes an undo file first, uninstalling plays it back.
pub(crate) fn db_install() -> Result<(), String> {
    tool_install("debloat.exe", &db_dir(), None)?;
    out(&db_dir().join("debloat.exe").display().to_string(), &["--apply"]).map(|_| ())
}

pub(crate) fn db_uninstall() -> Result<(), String> {
    let exe = db_dir().join("debloat.exe");
    if exe.is_file() {
        out(&exe.display().to_string(), &["--undo"])?; // on failure the exe and the undo file stay, so it can be repeated
    }
    tool_remove("debloat.exe", &db_dir(), None);
    Ok(())
}

/// Installing = removing: purge.exe --apply deletes the bundled apps and telemetry tasks FOR GOOD. Uninstalling only deletes
/// purge.exe itself; there is nothing to put back. OneDrive and Edge are not part of it (`purge.exe --apply --onedrive --edge`).
pub(crate) fn pu_install() -> Result<(), String> {
    let update = pu_dir().join("purge.exe").is_file();
    tool_install("purge.exe", &pu_dir(), None)?;
    // an update only replaces the exe: removing apps again would take the ones the person has reinstalled since
    if !update {
        // Windows refuses some apps on some builds (#296). What is gone is gone: a rollback would only take purge.exe away
        soft("purge", out(&pu_dir().join("purge.exe").display().to_string(), &["--apply"]).map(|_| ()));
    }
    Ok(())
}

pub(crate) fn pu_uninstall() -> Result<(), String> {
    tool_remove("purge.exe", &pu_dir(), None);
    Ok(())
}
