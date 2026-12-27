//! "Warn me when a drive gets worse" at the bottom of the Drive health window, and when it last looked.
use super::task::{self, Task};
use crate::gui::*;
use std::sync::Mutex;
use winrust_common::{t, tf};

pub const SWITCH: usize = 206;
const LOOKED: usize = 207;
pub const DONE: u32 = WM_APP + 3;

/// What the thread found: the task, when the drives were last looked at, and why switching failed.
static FOUND: Mutex<Option<(Task, u64, Option<String>)>> = Mutex::new(None);

fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

/// Asks about the task, after switching it when `want` says so.
fn ask(h: HWND, want: Option<bool>) {
    unsafe { EnableWindow(item(h, SWITCH), 0) };
    let owner = h as isize;
    std::thread::spawn(move || {
        let error = want.and_then(|on| task::set(owner as HWND, on).err());
        *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some((task::state(), checked(), error));
        unsafe { PostMessageW(owner as HWND, DONE, 0, 0) };
    });
}

fn date(unix: u64) -> String {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime}};
    let ticks = unix.saturating_mul(10_000_000).saturating_add(116_444_736_000_000_000);
    let time = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut utc, mut local): (SYSTEMTIME, SYSTEMTIME) = unsafe { std::mem::zeroed() };
    if unsafe { FileTimeToSystemTime(&time, &mut utc) == 0 || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 } {
        return String::new();
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}", local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute)
}

fn looked(task: Task, checked: u64) -> String {
    if task == Task::Missing {
        return t!("Установите или обновите этот компонент WinRust, чтобы включить предупреждения.", "Install or update this WinRust component to turn warnings on.", pt: "Instale ou atualize este componente do WinRust para ativar os avisos.", es: "Instale o actualice este componente de WinRust para activar los avisos.", de: "Für Warnungen diese WinRust-Komponente installieren oder aktualisieren.", fr: "Installez ou mettez à jour ce composant WinRust pour activer les alertes.", tw: "請安裝或更新此 WinRust 元件以開啟警告。", uk: "Установіть або оновіть цей компонент WinRust, щоб увімкнути попередження.").into();
    }
    if checked == 0 {
        return t!("Фоновой проверки ещё не было.", "It has not looked yet.", pt: "Ainda não houve verificação.", es: "Aún no se ha comprobado.", de: "Noch nicht geprüft.", fr: "Aucune vérification pour l’instant.", tw: "尚未檢查過。", uk: "Фонової перевірки ще не було.").into();
    }
    let when = date(checked);
    tf!("Последняя проверка: {when}", "Last looked: {when}", pt: "Última verificação: {when}", es: "Última comprobación: {when}", de: "Zuletzt geprüft: {when}", fr: "Dernière vérification : {when}", tw: "上次檢查：{when}", uk: "Остання перевірка: {when}")
}

fn checked() -> u64 {
    super::folder().map_or(0, |f| super::load(&f).checked)
}

/// Puts a state of the task on the screen.
pub fn show(h: HWND, task: Task, checked: u64) {
    let switch = item(h, SWITCH);
    send(switch, BM_SETCHECK, if task == Task::On { BST_CHECKED as usize } else { 0 }, 0);
    unsafe { EnableWindow(switch, (task != Task::Missing) as i32) };
    set_text(item(h, LOOKED), &looked(task, checked));
}

pub fn create(h: HWND) {
    let label = t!("Предупреждать, когда диску становится хуже", "Warn me when a drive gets worse", ja: "ドライブの状態が悪化したら知らせる", pt: "Avisar quando um disco piorar", zh: "磁盘状况变差时提醒我", es: "Avisarme cuando un disco empeore", de: "Warnen, wenn ein Laufwerk schlechter wird", fr: "M’alerter quand un disque se dégrade", tw: "磁碟狀況變差時警告我", uk: "Попереджати, коли диску стає гірше");
    let switch = ctl(h, "BUTTON", label, WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, SWITCH);
    unsafe { EnableWindow(switch, 0) };
    ctl(h, "STATIC", "", 0x80, 0, LOOKED);
}

/// The window is shown: now the task is asked about (tests make the window without this).
pub fn load(h: HWND) {
    ask(h, None);
}

pub fn layout(h: HWND, y: i32) {
    let (cx, _) = client(h);
    place(item(h, SWITCH), px(10), y, px(390), px(20));
    place(item(h, LOOKED), px(410), y + px(2), cx - px(418), px(32));
}

/// The box was clicked (it shows the new wish already).
pub fn command(h: HWND) {
    let want = send(item(h, SWITCH), BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    ask(h, Some(want));
}

pub fn done(h: HWND) {
    let Some((task, checked, error)) = FOUND.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    show(h, task, checked);
    if let Some(e) = error {
        info(h, &format!("{}\n\n{e}", t!("Не удалось переключить проверку дисков.", "The drive check could not be switched.", pt: "Não foi possível alterar a verificação dos discos.", es: "No se pudo cambiar la comprobación de discos.", de: "Die Laufwerksprüfung ließ sich nicht umschalten.", fr: "Impossible de changer la vérification des disques.", tw: "無法切換磁碟檢查。", uk: "Не вдалося перемкнути перевірку дисків.")));
    }
}
