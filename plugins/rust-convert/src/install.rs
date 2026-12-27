//! Getting FFmpeg with winget, after the user agreed.
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// None: App Installer is not there.
pub fn winget() -> Option<PathBuf> {
    let alias = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WindowsApps\winget.exe");
    // an app execution alias is a reparse point that cannot be followed like a link: do not ask for its target
    std::fs::symlink_metadata(&alias).is_ok().then_some(alias)
}

pub const PAGE: &str = "https://www.gyan.dev/ffmpeg/builds/";

/// Takes minutes: for a thread. winget checks the hash of what it downloads.
pub fn install(winget: &PathBuf) -> Result<(), String> {
    let args = ["install", "--id", "Gyan.FFmpeg", "--exact", "--source", "winget", "--silent", "--accept-source-agreements", "--accept-package-agreements", "--disable-interactivity"];
    let o = Command::new(winget).args(args).creation_flags(0x0800_0000).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&o.stdout);
    let last = text.lines().rev().filter_map(|l| l.rsplit('\r').map(str::trim).find(|p| !p.is_empty())).find(|l| l.chars().any(char::is_alphabetic)).unwrap_or("");
    Err(format!("0x{:08X} {}", o.status.code().unwrap_or(-1), last.chars().filter(|c| !c.is_control()).take(200).collect::<String>()))
}
