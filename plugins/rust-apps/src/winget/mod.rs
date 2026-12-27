//! winget, run hidden. Only the alias Windows makes for App Installer is started, by its full path, and every argument is
//! passed by itself: no shell, no search of PATH.
pub mod parse;

use std::{io::Read, os::windows::process::CommandExt, path::PathBuf, process::{Command, Stdio}, sync::{Arc, Mutex, mpsc}, thread, time::Duration};
use winrust_common::{t, tf};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MAX_OUTPUT: usize = 4 << 20;
/// winget's "no applicable update", which `upgrade` without an id may return for an empty list.
const NO_UPDATE: u32 = 0x8A15_002B;

/// None: App Installer is not there.
pub fn find() -> Option<PathBuf> {
    let alias = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\WindowsApps\winget.exe");
    // an app execution alias is a reparse point that cannot be followed like a link: do not ask for its target
    std::fs::symlink_metadata(&alias).is_ok().then_some(alias)
}

/// (exit code, what it wrote).
fn run(winget: &PathBuf, args: &[&str]) -> Result<(u32, String), String> {
    let mut child = Command::new(winget).args(args).creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let out = Arc::new(Mutex::new(Vec::new()));
    let (done, finished) = mpsc::channel();
    if let Some(mut pipe) = child.stdout.take() {
        let out = out.clone();
        thread::spawn(move || {
            let mut piece = [0u8; 4096];
            // past the limit it is read and dropped, or a long report would leave winget waiting for ever
            while let Ok(n @ 1..) = pipe.read(&mut piece) {
                let mut out = out.lock().unwrap_or_else(|e| e.into_inner());
                if out.len() < MAX_OUTPUT {
                    out.extend_from_slice(&piece[..n]);
                }
            }
            let _ = done.send(());
        });
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    // an installer may start the program it installed, which keeps our pipe open: winget has ended, so do not wait for it
    let _ = finished.recv_timeout(Duration::from_secs(2));
    let out = out.lock().unwrap_or_else(|e| e.into_inner());
    Ok((status.code().unwrap_or(-1) as u32, String::from_utf8_lossy(&out).into_owned()))
}

/// The last thing it said, for a failure.
fn last_words(out: &str) -> String {
    let line = out.lines().rev().map(|l| l.rsplit('\r').find(|p| !p.trim().is_empty()).unwrap_or("").trim()).find(|l| l.chars().any(char::is_alphabetic)).unwrap_or("");
    line.chars().filter(|c| !c.is_control()).take(200).collect()
}

fn failure(code: u32, out: &str) -> String {
    let words = last_words(out);
    tf!("ошибка 0x{code:08X}. {words}", "error 0x{code:08X}. {words}", ja: "エラー 0x{code:08X}。{words}", pt: "erro 0x{code:08X}. {words}", zh: "错误 0x{code:08X}。{words}", es: "error 0x{code:08X}. {words}", de: "Fehler 0x{code:08X}. {words}", fr: "erreur 0x{code:08X}. {words}", tr: "hata 0x{code:08X}. {words}", tw: "錯誤 0x{code:08X}。{words}", ko: "오류 0x{code:08X}. {words}", uk: "помилка 0x{code:08X}. {words}")
}

/// What has a newer version. The user has agreed to the sources' terms in our window.
pub fn list(winget: &PathBuf) -> Result<Vec<parse::Update>, String> {
    let (code, out) = run(winget, &["upgrade", "--accept-source-agreements", "--disable-interactivity"])?;
    match parse::upgrades(&out) {
        Some(v) => Ok(v),
        None if code == 0 || code == NO_UPDATE => Ok(Vec::new()),
        None => Err(failure(code, &out)),
    }
}

/// Updates one package. The user has agreed to its license in our window.
pub fn upgrade(winget: &PathBuf, id: &str) -> Result<(), String> {
    if !parse::valid_id(id) {
        return Err(t!("недопустимый идентификатор", "not a package id", ja: "パッケージ ID ではありません", pt: "não é um ID de pacote", zh: "不是有效的包 ID", es: "no es un ID de paquete", de: "keine gültige Paket-ID", fr: "identifiant de paquet non valide", tr: "geçerli bir paket kimliği değil", tw: "不是有效的套件識別碼", ko: "올바른 패키지 ID가 아닙니다", uk: "неприпустимий ідентифікатор").into());
    }
    let (code, out) = run(winget, &["upgrade", "--id", id, "--exact", "--silent", "--accept-source-agreements", "--accept-package-agreements", "--disable-interactivity"])?;
    if code == 0 { Ok(()) } else { Err(failure(code, &out)) }
}
