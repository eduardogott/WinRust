//! Passwords of archives: asked for once per archive and kept in memory while the window lives, never written anywhere.
use crate::*;
use crate::zipx::Secret;
use std::sync::{Mutex, atomic::AtomicIsize};
use windows_sys::Win32::{Globalization::{CP_ACP, CP_OEMCP, WC_NO_BEST_FIT_CHARS, WideCharToMultiByte}, System::Threading::GetCurrentThreadId};
use zeroize::Zeroizing;

mod dialog;
pub(crate) use dialog::{Format, choose, label};

static MAIN: AtomicIsize = AtomicIsize::new(0); // the window that asks
static KNOWN: Mutex<Vec<(PathBuf, Secret)>> = Mutex::new(Vec::new()); // which password opened which archive
static TURN: Mutex<()> = Mutex::new(()); // one question at a time
static QUESTION: Mutex<Option<Question>> = Mutex::new(None);
static REPLY: Mutex<Option<Zeroizing<String>>> = Mutex::new(None);

struct Question { archive: PathBuf, name: String, wrong: bool }

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

pub(crate) fn init(h: HWND) { MAIN.store(h as isize, Relaxed); }

/// The window closes: the passwords are wiped with it.
pub(crate) fn clear() { lock(&KNOWN).clear(); }

/// It opened the archive's lock and yet the data came out broken.
pub(crate) fn forget(archive: &Path, secret: &Secret) { lock(&KNOWN).retain(|(a, s)| a != archive || s != secret); }

fn remember(archive: &Path, secret: &Secret) {
    let mut known = lock(&KNOWN);
    if !known.iter().any(|(a, s)| a == archive && s == secret) { known.push((archive.to_path_buf(), secret.clone())); }
}

/// The password `opens` agrees with for the entry `name`: one that is known for this archive, or the user is asked until one
/// fits. An empty error: the user gave up, which needs no message. `wrong`: the last one turned out wrong only at the end.
pub(crate) fn find(archive: &Path, name: &str, mut wrong: bool, mut opens: impl FnMut(&Secret) -> bool) -> Result<Secret, String> {
    let known: Vec<Secret> = lock(&KNOWN).iter().filter(|(a, _)| a == archive).map(|(_, s)| s.clone()).collect();
    if let Some(s) = known.into_iter().find(|s| opens(s)) { return Ok(s); }
    if MAIN.load(Relaxed) == 0 { return Err(format!("{name}: {}", t!("Нужен пароль", "a password is needed", ja: "パスワードが必要です", pt: "é necessária uma senha", zh: "需要密码", es: "se necesita una contraseña", de: "ein Passwort ist nötig", fr: "un mot de passe est nécessaire", tr: "parola gerekli", tw: "需要密碼", uk: "потрібен пароль"))); }
    loop {
        let typed = ask(Question { archive: archive.to_path_buf(), name: name.to_string(), wrong }).ok_or_else(String::new)?;
        if let Some(s) = spellings(&typed).into_iter().find(|s| opens(s)) {
            remember(archive, &s);
            return Ok(s);
        }
        wrong = true;
    }
}

/// Asks on the window's own thread; unpacking runs on another one and waits here.
fn ask(q: Question) -> Option<Zeroizing<String>> {
    let h = MAIN.load(Relaxed) as HWND;
    unsafe {
        if GetWindowThreadProcessId(h, ptr::null_mut()) == GetCurrentThreadId() { return dialog::ask(h, &q); }
        let _turn = lock(&TURN);
        *lock(&REPLY) = None;
        *lock(&QUESTION) = Some(q);
        SendMessageW(h, wm::WM_PASSWORD, 0, 0); // back at once, without a reply, when the window is gone
        lock(&REPLY).take()
    }
}

/// WM_PASSWORD, on the window's thread.
pub(crate) fn answer(h: HWND) {
    let Some(q) = lock(&QUESTION).take() else { return };
    let typed = dialog::ask(h, &q);
    *lock(&REPLY) = typed;
}

/// The bytes a typed password can stand for: today's programs take UTF-8, older ones took a code page of the system.
fn spellings(typed: &str) -> Vec<Secret> {
    let mut all = vec![Secret::new(typed.as_bytes().to_vec())];
    if typed.is_ascii() { return all; }
    let wide = Zeroizing::new(typed.encode_utf16().collect::<Vec<u16>>());
    for page in [CP_ACP, CP_OEMCP] {
        let mut out = vec![0u8; wide.len() * 4];
        let mut lost = 0;
        let n = unsafe { WideCharToMultiByte(page, WC_NO_BEST_FIT_CHARS, wide.as_ptr(), wide.len() as i32, out.as_mut_ptr(), out.len() as i32, ptr::null(), &mut lost) };
        out.truncate(n.max(0) as usize);
        let s = Secret::new(out);
        if n > 0 && lost == 0 && !all.contains(&s) { all.push(s); }
    }
    all
}

#[cfg(test)]
pub(crate) fn know(archive: &Path, password: &str) { remember(archive, &Secret::text(password)); }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_password_is_used_for_its_own_archive_only() {
        let (a, b) = (Path::new(r"C:\pass-test\a.zip"), Path::new(r"C:\pass-test\b.zip"));
        know(a, "one");
        know(a, "two");
        let is = |want: &'static str| move |s: &Secret| *s == Secret::text(want);
        assert!(find(a, "x", false, is("two")).is_ok_and(|s| s == Secret::text("two"))); // an archive can hold several
        assert!(find(b, "x", false, is("two")).is_err_and(|e| e.contains("Нужен пароль"))); // no window to ask in
        forget(a, &Secret::text("two"));
        assert!(find(a, "x", false, is("two")).is_err());
        assert!(find(a, "x", false, is("one")).is_ok());
    }

    #[test]
    fn plain_letters_have_one_spelling_and_utf8_is_tried_first() {
        assert_eq!(spellings("abc 123").len(), 1);
        let all = spellings("пароль");
        assert!(all[0] == Secret::text("пароль"));
    }
}
