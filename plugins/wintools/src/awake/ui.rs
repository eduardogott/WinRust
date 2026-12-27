//! The controls: what the radio buttons, boxes and the list of programs say, and where they sit.
use super::hold::Process;
use super::plan::{self, Choices, MODES, Mode, RATE_MOST};
use super::{MORE, START};
use crate::gui::*;
use std::cell::RefCell;
use winrust_common::t;

const RADIO: usize = 10; // ..=16, in the order of plan::MODES
pub const TIME: usize = 20;
pub const PROGRAMS: usize = 21;
pub const RATE: usize = 22;
pub const SCREEN: usize = 30;
pub const BATTERY: usize = 31;
pub const STATUS: usize = 40;
const HEAD: usize = 41;
const UNIT: usize = 42;
const SS_NOPREFIX: u32 = 0x80;

thread_local! {
    /// The programs as the list shows them.
    static RUNNING: RefCell<Vec<(u32, String)>> = const { RefCell::new(Vec::new()) };
}

pub fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

fn radio(mode: Mode) -> usize {
    RADIO + MODES.iter().position(|m| m.0 == mode).unwrap_or(0)
}

fn checked(h: HWND, id: usize) -> bool {
    send(item(h, id), BM_GETCHECK, 0, 0) == 1
}

fn choose(h: HWND, mode: Mode) {
    unsafe { CheckRadioButton(h, RADIO as i32, (RADIO + MODES.len() - 1) as i32, radio(mode) as i32) };
}

fn mode_label(m: Mode) -> &'static str {
    match m {
        Mode::Half => t!("30 минут", "30 minutes", tw: "30 分鐘", uk: "30 хвилин", es: "30 minutos", pt: "30 minutos", de: "30 Minuten", fr: "30 minutes"),
        Mode::Hour => t!("1 час", "1 hour", tw: "1 小時", uk: "1 година", es: "1 hora", pt: "1 hora", de: "1 Stunde", fr: "1 heure"),
        Mode::TwoHours => t!("2 часа", "2 hours", tw: "2 小時", uk: "2 години", es: "2 horas", pt: "2 horas", de: "2 Stunden", fr: "2 heures"),
        Mode::Clock => t!("До времени (чч:мм)", "Until (hh:mm)", tw: "直到（時:分）", uk: "До часу (гг:хх)", es: "Hasta las (hh:mm)", pt: "Até (hh:mm)", de: "Bis (hh:mm)", fr: "Jusqu’à (hh:mm)"),
        Mode::Program => t!("Пока работает программа", "While a program runs", tw: "程式執行期間", uk: "Поки працює програма", es: "Mientras funcione un programa", pt: "Enquanto um programa roda", de: "Solange ein Programm läuft", fr: "Tant qu’un programme fonctionne"),
        Mode::Download => t!("Пока идёт загрузка, не меньше", "While downloading, at least", tw: "下載期間，至少", uk: "Поки триває завантаження, від", es: "Mientras se descarga, mínimo", pt: "Durante download, no mínimo", de: "Beim Herunterladen, mindestens", fr: "Pendant un téléchargement, min."),
        Mode::Forever => t!("Пока не выключу", "Until I switch it off", tw: "直到我關閉為止", uk: "Доки не вимкну", es: "Hasta que lo apague", pt: "Até eu desligar", de: "Bis ich es ausschalte", fr: "Jusqu’à ce que je l’arrête"),
    }
}

pub fn create(h: HWND, c: &Choices) {
    ctl(h, "STATIC", t!("Не давать компьютеру засыпать", "Keep this PC from sleeping", tw: "防止電腦進入睡眠", uk: "Не давати комп'ютеру засинати", es: "Impedir que el equipo se suspenda", pt: "Impedir que o PC durma", de: "Den PC am Schlafen hindern", fr: "Empêcher la mise en veille"), SS_NOPREFIX, 0, HEAD);
    // one group of radio buttons: they are made one after another
    for (i, (mode, _)) in MODES.iter().enumerate() {
        let tab = if *mode == c.mode { WS_TABSTOP } else { 0 };
        ctl(h, "BUTTON", mode_label(*mode), BS_AUTORADIOBUTTON as u32 | if i == 0 { WS_GROUP } else { 0 } | tab, 0, RADIO + i);
    }
    let edit = WS_TABSTOP | ES_AUTOHSCROLL as u32;
    let time = ctl(h, "EDIT", &plan::time_text(c.until), edit | WS_GROUP, WS_EX_CLIENTEDGE, TIME);
    send(time, EM_SETLIMITTEXT, 5, 0);
    ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, PROGRAMS);
    let rate = ctl(h, "EDIT", &c.rate.to_string(), edit | ES_NUMBER as u32, WS_EX_CLIENTEDGE, RATE);
    send(rate, EM_SETLIMITTEXT, 7, 0);
    ctl(h, "STATIC", t!("КБ/с (2 мин тише — всё)", "KB/s (ends after 2 quiet minutes)", tw: "KB/s（低於此速度 2 分鐘即結束）", uk: "КБ/с (кінець після 2 тихих хв)", es: "KB/s (acaba tras 2 min por debajo)", pt: "KB/s (acaba após 2 min abaixo)", de: "KB/s (endet nach 2 ruhigen Min.)", fr: "Ko/s (fin après 2 min en dessous)"), SS_NOPREFIX, 0, UNIT);
    for (id, label, on) in [
        (SCREEN, t!("Не выключать и экран", "Keep the screen on too", tw: "同時保持螢幕開啟", uk: "Не вимикати й екран", es: "Mantener también la pantalla encendida", pt: "Manter também a tela ligada", de: "Auch den Bildschirm anlassen", fr: "Garder aussi l’écran allumé"), c.screen),
        (BATTERY, t!("Прекратить при заряде ниже 20 %", "Stop below 20 % battery", tw: "電池低於 20 % 時停止", uk: "Припинити при заряді нижче 20 %", es: "Parar con menos del 20 % de batería", pt: "Parar com bateria abaixo de 20 %", de: "Unter 20 % Akku beenden", fr: "Arrêter sous 20 % de batterie"), c.battery),
    ] {
        let b = ctl(h, "BUTTON", label, WS_TABSTOP | WS_GROUP | BS_AUTOCHECKBOX as u32, 0, id);
        send(b, BM_SETCHECK, on as usize, 0);
    }
    ctl(h, "STATIC", "", SS_NOPREFIX, 0, STATUS);
    ctl(h, "BUTTON", "", WS_TABSTOP | WS_GROUP | BS_DEFPUSHBUTTON as u32, 0, START);
    set_kind(item(h, START), KIND_ACCENT);
    ctl(h, "BUTTON", t!("+30 мин", "+30 min", tw: "+30 分鐘", uk: "+30 хв"), WS_TABSTOP, 0, MORE);
    choose(h, c.mode);
    fill_programs(h);
    layout(h);
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let (x, mid) = (px(16), px(272));
    let at = |id, x, y, w, hi| place(item(h, id), x, px(y), w, px(hi));
    at(HEAD, x, 12, cx - 2 * x, 20);
    for i in 0..3 {
        at(RADIO + i, x + px(152) * i as i32, 40, px(148), 24);
    }
    for (i, y) in (3..MODES.len()).zip([74, 108, 142, 176]) {
        at(RADIO + i, x, y, if i < 6 { mid - x - px(8) } else { cx - 2 * x }, 24);
    }
    at(TIME, mid, 74, px(70), 24);
    at(PROGRAMS, mid, 108, cx - mid - x, 300);
    at(RATE, mid, 142, px(70), 24);
    at(UNIT, x + px(24), 166, cx - 2 * x - px(24), 18);
    at(RADIO + 6, x, 188, cx - 2 * x, 24);
    at(SCREEN, x, 226, cx - 2 * x, 24);
    at(BATTERY, x, 254, cx - 2 * x, 24);
    at(STATUS, x, 290, cx - 2 * x, 40);
    let low = cy - px(44);
    place(item(h, START), cx - px(316), low, px(150), px(30));
    place(item(h, MORE), cx - px(158), low, px(142), px(30));
}

fn fill_programs(h: HWND) {
    let combo = item(h, PROGRAMS);
    let before = send(combo, CB_GETCURSEL, 0, 0);
    let before = RUNNING.with_borrow(|r| r.get(before.max(-1) as usize).map(|p| p.0));
    let own = std::process::id();
    let mut all: Vec<(u32, String)> = winrust_common::proc::list().into_iter().filter(|p| p.0 > 4 && p.0 != own).collect();
    all.sort_by_key(|p| (p.1.to_lowercase(), p.0));
    send(combo, CB_RESETCONTENT, 0, 0);
    for (pid, name) in &all {
        send(combo, CB_ADDSTRING, 0, w(&format!("{name}  ({pid})")).as_ptr() as isize);
    }
    if let Some(i) = before.and_then(|pid| all.iter().position(|p| p.0 == pid)) {
        send(combo, CB_SETCURSEL, i, 0);
    }
    RUNNING.set(all);
}

/// Choosing a time, program or rate also chooses its radio button.
pub fn command(h: HWND, id: usize, code: u32) {
    match (id, code) {
        (TIME, EN_SETFOCUS) => choose(h, Mode::Clock),
        (RATE, EN_SETFOCUS) => choose(h, Mode::Download),
        (PROGRAMS, CBN_DROPDOWN) => fill_programs(h),
        (PROGRAMS, CBN_SELCHANGE) => choose(h, Mode::Program),
        _ => {}
    }
}

/// What is chosen; None after saying what is wrong with it.
pub fn read(h: HWND) -> Option<(Choices, Option<Process>)> {
    let mode = MODES.iter().map(|m| m.0).find(|&m| checked(h, radio(m))).unwrap_or_default();
    let mut c = Choices { mode, screen: checked(h, SCREEN), battery: checked(h, BATTERY), ..super::load() };
    let until = plan::clock(&text(item(h, TIME)));
    let rate = text(item(h, RATE)).trim().parse().ok().filter(|r| (1..=RATE_MOST).contains(r));
    c.until = until.unwrap_or(c.until);
    c.rate = rate.unwrap_or(c.rate);
    let wrong = |id, words: &str| {
        info(h, words);
        unsafe { SetFocus(item(h, id)) };
        None
    };
    if mode == Mode::Clock && until.is_none() {
        return wrong(TIME, t!("Введите время, например 18:30.", "Type a time, such as 18:30.", tw: "請輸入時間，例如 18:30。", uk: "Введіть час, наприклад 18:30.", es: "Escriba una hora, por ejemplo 18:30.", pt: "Digite um horário, como 18:30.", de: "Geben Sie eine Uhrzeit ein, z. B. 18:30.", fr: "Saisissez une heure, par exemple 18:30."));
    }
    if mode == Mode::Download && rate.is_none() {
        return wrong(RATE, t!("Введите скорость в КБ/с, например 100.", "Type a rate in KB/s, such as 100.", tw: "請輸入速度（KB/s），例如 100。", uk: "Введіть швидкість у КБ/с, наприклад 100.", es: "Escriba una velocidad en KB/s, por ejemplo 100.", pt: "Digite uma taxa em KB/s, como 100.", de: "Geben Sie eine Rate in KB/s ein, z. B. 100.", fr: "Saisissez un débit en Ko/s, par exemple 100."));
    }
    let mut program = None;
    if mode == Mode::Program {
        let at = send(item(h, PROGRAMS), CB_GETCURSEL, 0, 0);
        let Some((pid, name)) = RUNNING.with_borrow(|r| r.get(at.max(-1) as usize).cloned()) else {
            return wrong(PROGRAMS, t!("Выберите программу в списке.", "Choose a program from the list.", tw: "請從清單選擇程式。", uk: "Виберіть програму зі списку.", es: "Elija un programa de la lista.", pt: "Escolha um programa na lista.", de: "Wählen Sie ein Programm aus der Liste.", fr: "Choisissez un programme dans la liste."));
        };
        program = Process::open(pid, name);
        if program.is_none() {
            return wrong(PROGRAMS, t!("За этой программой нельзя следить: она уже закрыта или запущена с большими правами.", "This program cannot be watched: it has closed, or runs with more rights.", tw: "無法監看此程式：它已關閉，或以較高權限執行。", uk: "За цією програмою не можна стежити: вона вже закрита або має більше прав.", es: "No se puede vigilar este programa: se cerró o tiene más permisos.", pt: "Não é possível vigiar este programa: ele fechou ou tem mais privilégios.", de: "Dieses Programm lässt sich nicht beobachten: beendet oder mit mehr Rechten.", fr: "Impossible de surveiller ce programme : fermé ou plus privilégié."));
        }
    }
    Some((c, program))
}

pub fn focus(h: HWND) {
    unsafe { SetFocus(item(h, START)) };
}

fn put(h: HWND, id: usize, words: &str) {
    let c = item(h, id);
    if text(c) != words {
        set_text(c, words);
    }
}

pub fn show(h: HWND, status: &str, on: bool, timed: bool) {
    put(h, STATUS, status);
    let start = if on {
        t!("Остановить", "Stop", tw: "停止", uk: "Зупинити", es: "Detener", pt: "Parar", de: "Ausschalten", fr: "Arrêter")
    } else {
        t!("Не засыпать", "Start", tw: "開始", uk: "Почати", es: "Iniciar", pt: "Iniciar", de: "Starten", fr: "Démarrer")
    };
    put(h, START, start);
    let enable = |id: usize, yes: bool| unsafe {
        let c = item(h, id);
        if (IsWindowEnabled(c) != 0) != yes {
            EnableWindow(c, yes as i32);
            windows_sys::Win32::Graphics::Gdi::InvalidateRect(c, std::ptr::null(), 1);
        }
    };
    // what runs is what was chosen: it is stopped before anything else is chosen
    for id in (RADIO..RADIO + MODES.len()).chain([TIME, PROGRAMS, RATE, SCREEN, BATTERY]) {
        enable(id, !on);
    }
    enable(MORE, timed);
}
