//! `wintools health`: the physical drives, what they say about themselves, and a speed test. Reads only; the test writes
//! one file of its own.
mod read;
mod report;
mod run;
mod smart;
mod speed;
mod test_ui;
mod verdict;
mod warn;
#[cfg(all(test, windows))]
mod window_tests;

use crate::gui::*;
use read::{Drive, Health};
use std::cell::RefCell;
use std::sync::Mutex;
pub use warn::check;
use winrust_common::t;

const DRIVES: usize = 100;
const DETAILS: usize = 101;
const ATTRIBUTES: usize = 102;
const NOTE: usize = 103;
const WHY: usize = 104;
const REFRESH: usize = 200;
const ADMIN: usize = 201;
const DRIVE_BOX: usize = 202;
const SIZE_BOX: usize = 203;
const TEST: usize = 204;
const RESULT: usize = 205;
const LOADED: u32 = WM_APP + 1;

#[derive(Default)]
struct State {
    drives: Vec<Drive>,
    selected: usize,
    serial: bool,
    loading: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// What the loading thread found.
static FOUND: Mutex<Option<Vec<Drive>>> = Mutex::new(None);

fn ticks() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}

fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

fn title() -> &'static str {
    t!("Здоровье дисков", "Drive health", tw: "磁碟健康", uk: "Здоров'я дисків", es: "Salud de discos", pt: "Saúde dos discos", de: "Laufwerkszustand", fr: "Santé des disques")
}

fn load(h: HWND) {
    if STATE.with_borrow_mut(|s| std::mem::replace(&mut s.loading, true)) {
        return;
    }
    set_text(item(h, NOTE), t!("Читаю диски…", "Reading the drives…", tw: "正在讀取磁碟…", uk: "Читаю диски…", es: "Leyendo las unidades…", pt: "Lendo os discos…", de: "Laufwerke werden gelesen…", fr: "Lecture des disques…"));
    let owner = h as isize;
    std::thread::spawn(move || {
        let drives = read::drives();
        *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(drives);
        unsafe { PostMessageW(owner as HWND, LOADED, 0, 0) };
    });
}

fn fill_list(h: HWND, drives: Vec<Drive>) {
    let list = item(h, DRIVES);
    let rows: Vec<[String; 5]> = drives.iter().map(|d| {
        let temperature = report::temperature(d).map_or_else(String::new, |c| format!("{c} °C"));
        [d.number.to_string(), d.about.model.clone(), d.bytes.map_or_else(String::new, |b| report::size_text(b as u128)), temperature, report::level_text(report::assess(d).0).into()]
    }).collect();
    let selected = STATE.with_borrow_mut(|s| {
        s.drives = drives;
        s.loading = false;
        s.selected = s.selected.min(s.drives.len().saturating_sub(1));
        s.selected
    });
    clear(list);
    for r in &rows {
        row(list, &r.each_ref().map(String::as_str));
    }
    let mut state: LVITEMW = unsafe { std::mem::zeroed() };
    (state.state, state.stateMask) = (LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
    send(list, LVM_SETITEMSTATE, selected, &state as *const _ as isize);
    show(h);
}

/// The details and attributes of the picked drive.
fn show(h: HWND) {
    let details = item(h, DETAILS);
    let attributes = item(h, ATTRIBUTES);
    // taken out first: filling the lists sends messages
    let (rows, table, needs_admin) = STATE.with_borrow(|s| {
        let d = s.drives.get(s.selected);
        let rows = d.map(|d| report::rows(d, s.serial)).unwrap_or_default();
        let table: Vec<[String; 6]> = match d.map(|d| &d.health) {
            Some(Health::Ata(list)) => list.iter().map(|a| {
                let name = format!("{}{}", if a.failed() { "! " } else { "" }, report::attribute_name(a.id));
                [format!("{:02X}", a.id), name, format!("{} / {} / {}", a.current, a.worst, a.threshold), a.raw.to_string(), report::attribute_meaning(a.id).into(), String::new()]
            }).collect(),
            _ => vec![],
        };
        let needs = s.drives.iter().any(|d| matches!(d.health, Health::None(read::Missing::Rights)));
        (rows, table, needs)
    });
    // the reasons are sentences: above the lists, where they have the whole width
    let why: Vec<&str> = rows.iter().filter(|r| r.0.is_empty()).map(|r| r.1.as_str()).collect();
    set_text(item(h, WHY), &why.join("\r\n"));
    clear(details);
    for (name, value) in rows.iter().filter(|r| !r.0.is_empty()) {
        row(details, &[name, value]);
    }
    clear(attributes);
    for r in &table {
        row(attributes, &r[..5].iter().map(String::as_str).collect::<Vec<_>>());
    }
    let none = STATE.with_borrow(|s| s.drives.is_empty() && !s.loading);
    set_text(item(h, NOTE), if none {
        t!("Физические диски не найдены.", "No physical drives were found.", tw: "找不到實體磁碟。", uk: "Фізичні диски не знайдені.", es: "No se encontraron unidades físicas.", pt: "Nenhum disco físico encontrado.", de: "Keine physischen Laufwerke gefunden.", fr: "Aucun disque physique trouvé.")
    } else {
        ""
    });
    unsafe {
        ShowWindow(item(h, ADMIN), if needs_admin && !winrust_common::proc::elevated() { SW_SHOW } else { SW_HIDE });
        ShowWindow(attributes, if table.is_empty() { SW_HIDE } else { SW_SHOW });
    }
    layout(h);
}

fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let table = STATE.with_borrow(|s| matches!(s.drives.get(s.selected).map(|d| &d.health), Some(Health::Ata(_))));
    let drives = px(130);
    place(item(h, DRIVES), px(8), px(8), cx - px(16), drives);
    let reasons = text(item(h, WHY)).lines().count().min(5) as i32 * px(17);
    place(item(h, WHY), px(10), drives + px(14), cx - px(20), reasons);
    let top = drives + px(18) + reasons;
    let low = cy - px(142);
    let width = if table { px(400) } else { cx - px(16) };
    place(item(h, DETAILS), px(8), top, width, low - top);
    place(item(h, ATTRIBUTES), width + px(16), top, cx - width - px(24), low - top);
    send(item(h, DETAILS), LVM_SETCOLUMNWIDTH, 1, (width - px(194)) as isize);
    place(item(h, NOTE), px(10), low + px(4), cx - px(20), px(18));
    test_ui::layout(h, low + px(28));
    warn::ui::layout(h, cy - px(72));
    let bottom = cy - px(38);
    place(item(h, REFRESH), cx - px(128), bottom, px(120), px(30));
    place(item(h, ADMIN), cx - px(424), bottom, px(288), px(30));
}

fn create(h: HWND) {
    let number = "№";
    let model = t!("Модель", "Model", tw: "型號", uk: "Модель", es: "Modelo", pt: "Modelo", de: "Modell", fr: "Modèle");
    let size = t!("Объём", "Size", tw: "容量", uk: "Обсяг", es: "Tamaño", pt: "Tamanho", de: "Größe", fr: "Taille");
    let heat = t!("Темп.", "Temp.", tw: "溫度", uk: "Темп.", es: "Temp.", pt: "Temp.", de: "Temp.", fr: "Temp.");
    let health = t!("Здоровье", "Health", tw: "健康狀態", uk: "Здоров'я", es: "Salud", pt: "Saúde", de: "Zustand", fr: "Santé");
    list(h, DRIVES, &[(number, 40), (model, 420), (size, 100), (heat, 80), (health, 180)]);
    let what = t!("Что", "Property", tw: "項目", uk: "Що", es: "Dato", pt: "Item", de: "Eigenschaft", fr: "Propriété");
    let value = t!("Значение", "Value", tw: "值", uk: "Значення", es: "Valor", pt: "Valor", de: "Wert", fr: "Valeur");
    list(h, DETAILS, &[(what, 170), (value, 620)]);
    let name = t!("Атрибут", "Attribute", tw: "屬性", uk: "Атрибут", es: "Atributo", pt: "Atributo", de: "Attribut", fr: "Attribut");
    let numbers = t!("Сейчас / худш. / порог", "Now / worst / limit", tw: "目前 / 最差 / 門檻", uk: "Зараз / гірше / поріг", es: "Actual / peor / límite", pt: "Atual / pior / limite", de: "Jetzt / tiefst / Grenze", fr: "Actuel / pire / seuil");
    let meaning = t!("Что значит", "What it means", tw: "意義", uk: "Що означає", es: "Qué significa", pt: "O que significa", de: "Bedeutung", fr: "Signification");
    list(h, ATTRIBUTES, &[("ID", 36), (name, 160), (numbers, 130), ("Raw", 90), (meaning, 420)]);
    ctl(h, "STATIC", "", 0x80, 0, NOTE);
    ctl(h, "STATIC", "", 0x80, 0, WHY);
    ctl(h, "BUTTON", t!("Обновить (F5)", "Refresh (F5)", tw: "重新整理 (F5)", uk: "Оновити (F5)", es: "Actualizar (F5)", pt: "Atualizar (F5)", de: "Neu lesen (F5)", fr: "Actualiser (F5)"), WS_TABSTOP, 0, REFRESH);
    ctl(h, "BUTTON", t!("🛡 Прочитать от администратора", "🛡 Read as administrator", tw: "🛡 以系統管理員身分讀取", uk: "🛡 Прочитати від адміністратора", es: "🛡 Leer como administrador", pt: "🛡 Ler como administrador", de: "🛡 Als Administrator lesen", fr: "🛡 Lire en administrateur"), WS_TABSTOP, 0, ADMIN);
    test_ui::create(h);
    warn::ui::create(h);
}

/// A click or Enter on the serial number's line shows it, or hides it again.
fn serial_line(h: HWND, at: i32) {
    let details = item(h, DETAILS);
    let mut name = [0u16; 64];
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    (it.iSubItem, it.pszText, it.cchTextMax) = (0, name.as_mut_ptr(), name.len() as i32);
    if at < 0 || send(details, LVM_GETITEMTEXTW, at as usize, &mut it as *mut _ as isize) == 0 || from_w(&name) != report::serial_label() {
        return;
    }
    STATE.with_borrow_mut(|s| s.serial = !s.serial);
    show(h);
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => create(h),
        WM_SIZE => layout(h),
        WM_GETMINMAXINFO => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(820), y: px(480) } },
        LOADED => {
            if let Some(found) = FOUND.lock().unwrap_or_else(|e| e.into_inner()).take() {
                fill_list(h, found);
            }
        }
        WM_NOTIFY => {
            let (id, code) = notification(lp);
            if id == DRIVES && code == LVN_ITEMCHANGED {
                let now = selected(item(h, DRIVES));
                let changed = STATE.with_borrow_mut(|s| {
                    let changed = now.is_some_and(|n| n != s.selected);
                    if changed {
                        (s.selected, s.serial) = (now.unwrap_or(0), false);
                    }
                    changed
                });
                if changed {
                    show(h);
                }
            }
            if id == DETAILS && code == NM_CLICK {
                serial_line(h, unsafe { (*(lp as *const NMITEMACTIVATE)).iItem });
            }
        }
        WM_COMMAND => match wp & 0xffff {
            REFRESH => load(h),
            ADMIN => elevate(h, "health"),
            // Enter
            1 => {
                let focus = unsafe { GetDlgCtrlID(GetFocus()) } as usize;
                match focus {
                    DETAILS => serial_line(h, selected(item(h, DETAILS)).map_or(-1, |i| i as i32)),
                    REFRESH => load(h),
                    ADMIN => elevate(h, "health"),
                    TEST => test_ui::command(h, TEST),
                    warn::ui::SWITCH => drop(send(item(h, warn::ui::SWITCH), BM_CLICK, 0, 0)),
                    _ => {}
                }
            }
            warn::ui::SWITCH => warn::ui::command(h),
            id => test_ui::command(h, id),
        },
        WM_TIMER => test_ui::tick(h),
        test_ui::DONE => test_ui::done(h),
        warn::ui::DONE => warn::ui::done(h),
        WM_DESTROY => {
            test_ui::stop();
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

fn make() -> HWND {
    let h = window("wintools-health", title(), 1080, 660, proc, MAIN, 0);
    prepare(h);
    layout(h);
    h
}

pub fn run() {
    let h = make();
    load(h);
    warn::ui::load(h);
    crate::anim::open(h);
    unsafe {
        ShowWindow(h, SW_SHOW);
        SetFocus(item(h, DRIVES));
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            if m.message == WM_KEYDOWN && m.wParam == VK_F5 as usize && GetAncestor(m.hwnd, GA_ROOT) == h {
                load(h);
            } else if IsDialogMessageW(h, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
    test_ui::wait();
}
