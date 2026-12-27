//! The controls of the window and where they sit.
use super::{options, start};
use crate::gui::*;
use winrust_common::t;

pub const PIN: usize = 1; // IDOK
pub const HIDE: usize = 2; // IDCANCEL: Esc
pub const LIST: usize = 10;
pub const SLIDER: usize = 11;
pub const OPACITY: usize = 12;
pub const FRAMES: usize = 13;
pub const LAYOUTS: usize = 20;
pub const SAVE: usize = 21;
pub const RESTORE: usize = 22;
pub const DELETE: usize = 23;
pub const MISSING: usize = 24;
pub const AUTOSTART: usize = 30;
pub const KEYS: usize = 31;
pub const STATUS: usize = 32;
pub const QUIT: usize = 33;
const HEAD_WINDOWS: usize = 40;
const HEAD_LAYOUTS: usize = 41;
const SS_NOPREFIX: u32 = 0x80;

pub fn item(h: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(h, id as i32) }
}

fn button(h: HWND, id: usize, words: &str) -> HWND {
    ctl(h, "BUTTON", words, WS_TABSTOP | WS_GROUP, 0, id)
}

fn check(h: HWND, id: usize, words: &str, on: bool) {
    let b = ctl(h, "BUTTON", words, WS_TABSTOP | WS_GROUP | BS_AUTOCHECKBOX as u32, 0, id);
    send(b, BM_SETCHECK, on as usize, 0);
}

fn label(h: HWND, id: usize, words: &str) {
    ctl(h, "STATIC", words, SS_NOPREFIX, 0, id);
}

pub fn create(h: HWND) {
    let o = options();
    label(h, HEAD_WINDOWS, t!("Открытые окна", "Open windows", pt: "Janelas abertas", es: "Ventanas abiertas", de: "Offene Fenster", fr: "Fenêtres ouvertes", tw: "開啟的視窗", uk: "Відкриті вікна"));
    list(h, LIST, &[
        (t!("Окно", "Window", pt: "Janela", es: "Ventana", de: "Fenster", fr: "Fenêtre", tw: "視窗", uk: "Вікно"), 320),
        (t!("Программа", "Program", pt: "Programa", es: "Programa", de: "Programm", fr: "Programme", tw: "程式", uk: "Програма"), 150),
        (t!("Поверх всех", "On top", pt: "No topo", es: "Encima", de: "Im Vordergrund", fr: "Au premier plan", tw: "最上層", uk: "Поверх усіх"), 100),
        (t!("Непрозрачность", "Opacity", pt: "Opacidade", es: "Opacidad", de: "Deckkraft", fr: "Opacité", tw: "不透明度", uk: "Непрозорість"), 100),
    ]);
    button(h, PIN, t!("Поверх всех: да / нет", "Pin / unpin", pt: "Fixar / soltar", es: "Fijar / soltar", de: "Anheften / lösen", fr: "Épingler / détacher", tw: "釘選／取消釘選", uk: "Поверх усіх: так / ні"));
    label(h, OPACITY, "");
    ctl(h, "msctls_trackbar32", "", WS_TABSTOP | WS_GROUP, 0, SLIDER);
    let slider = item(h, SLIDER);
    send(slider, TBM_SETRANGE, 1, (super::opacity::LEAST as isize) | ((super::opacity::FULL as isize) << 16));
    send(slider, TBM_SETLINESIZE, 0, 5);
    send(slider, TBM_SETPAGESIZE, 0, 10);
    check(h, FRAMES, t!("Рамка вокруг окон поверх всех", "Show a frame around pinned windows", pt: "Mostrar uma moldura nas janelas fixadas", es: "Marco alrededor de las ventanas fijadas", de: "Rahmen um angeheftete Fenster zeigen", fr: "Cadre autour des fenêtres épinglées", tw: "在釘選的視窗周圍顯示框線", uk: "Рамка навколо вікон поверх усіх"), o.frames);
    label(h, HEAD_LAYOUTS, t!("Расположения окон", "Window layouts", pt: "Disposições de janelas", es: "Disposiciones de ventanas", de: "Fensteranordnungen", fr: "Dispositions des fenêtres", tw: "視窗配置", uk: "Розташування вікон"));
    list(h, LAYOUTS, &[
        (t!("Название", "Name", pt: "Nome", es: "Nombre", de: "Name", fr: "Nom", tw: "名稱", uk: "Назва"), 330),
        (t!("Окон", "Windows", pt: "Janelas", es: "Ventanas", de: "Fenster", fr: "Fenêtres", tw: "視窗數", uk: "Вікон"), 90),
    ]);
    button(h, SAVE, t!("Сохранить расположение…", "Save layout…", pt: "Salvar disposição…", es: "Guardar disposición…", de: "Anordnung speichern …", fr: "Enregistrer…", tw: "儲存配置…", uk: "Зберегти розташування…"));
    button(h, RESTORE, t!("Восстановить", "Restore", pt: "Restaurar", es: "Restaurar", de: "Wiederherstellen", fr: "Restaurer", tw: "還原", uk: "Відновити"));
    button(h, DELETE, t!("Удалить", "Delete", pt: "Excluir", es: "Eliminar", de: "Löschen", fr: "Supprimer", tw: "刪除", uk: "Видалити"));
    check(h, MISSING, t!("Запускать и те программы, что не открыты", "Also start programs that are not open", pt: "Abrir também os programas que não estão abertos", es: "Iniciar también los programas no abiertos", de: "Auch nicht geöffnete Programme starten", fr: "Démarrer aussi les programmes non ouverts", tw: "同時啟動尚未開啟的程式", uk: "Запускати й ті програми, що не відкриті"), o.missing);
    check(h, AUTOSTART, t!("Запускать вместе с Windows (в трее)", "Start with Windows (in the tray)", pt: "Iniciar com o Windows (na bandeja)", es: "Iniciar con Windows (en la bandeja)", de: "Mit Windows starten (im Infobereich)", fr: "Démarrer avec Windows (zone de notification)", tw: "隨 Windows 啟動（在系統匣）", uk: "Запускати разом із Windows (у треї)"), start::on());
    label(h, KEYS, "");
    label(h, STATUS, "");
    button(h, QUIT, t!("Выход", "Quit", tw: "結束", uk: "Вихід", es: "Salir", pt: "Sair", de: "Beenden", fr: "Quitter"));
    super::view::selected_changed(h);
    layout(h);
}

pub fn layout(h: HWND) {
    let (cx, cy) = client(h);
    let (x, wide) = (px(14), cx - px(28));
    let at = |id, x, y, w, hi| place(item(h, id), x, y, w, hi);
    // the lower part has a fixed height, the list of windows takes the rest
    let low = cy - px(356);
    at(HEAD_WINDOWS, x, px(8), wide, px(20));
    at(LIST, x, px(30), wide, low - px(30));
    at(PIN, x, low + px(8), px(180), px(30));
    at(OPACITY, x + px(194), low + px(14), px(160), px(20));
    at(SLIDER, x + px(358), low + px(8), wide - px(358), px(30));
    at(FRAMES, x, low + px(44), wide, px(22));
    at(HEAD_LAYOUTS, x, low + px(74), wide, px(20));
    let side = px(210);
    at(LAYOUTS, x, low + px(96), wide - side - px(8), px(106));
    for (i, id) in [SAVE, RESTORE, DELETE].into_iter().enumerate() {
        at(id, cx - x - side, low + px(96 + 37 * i as i32), side, px(32));
    }
    at(MISSING, x, low + px(208), wide, px(22));
    at(AUTOSTART, x, low + px(232), wide, px(22));
    at(KEYS, x, low + px(260), wide, px(50));
    at(STATUS, x, cy - px(42), wide - px(128), px(40));
    at(QUIT, cx - x - px(120), cy - px(40), px(120), px(30));
}

/// The button Enter presses: the one that has the focus, or the list's own action.
pub fn default_button() -> usize {
    match unsafe { GetDlgCtrlID(GetFocus()) } as usize {
        LAYOUTS => RESTORE,
        id @ (PIN | SAVE | RESTORE | DELETE | QUIT) => id,
        LIST => PIN,
        _ => 0xFFFF, // Enter on a box or the slider does nothing
    }
}

pub fn focus(h: HWND) {
    unsafe { SetFocus(item(h, LIST)) };
}
