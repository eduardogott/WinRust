//! The resize window: width and height that follow each other, percent, usual sizes.
use super::{Step, push, ready, size::{self, PRESETS, Preset}};
use crate::{APP, dialog};
use std::cell::Cell;
use winrust_common::t;
use winrust_gui::gui::*;

const WIDTH: usize = 100;
const HEIGHT: usize = 101;
const PERCENT: usize = 102;
const LINK: usize = 103;
const PRESET: usize = 104;
const BST_CHECKED: isize = 1;

fn typed(h: HWND, id: usize) -> String {
    text(unsafe { GetDlgItem(h, id as i32) })
}

fn numbers(h: HWND) -> Option<(i32, i32)> {
    let n = |id| typed(h, id).trim().parse::<i32>().ok();
    Some((n(WIDTH)?, n(HEIGHT)?)).filter(|&s| size::possible(s))
}

pub(crate) fn ask(hwnd: HWND) {
    let Some(old) = APP.with_borrow(|a| ready(hwnd, a)).map(|i| (i.w, i.h)) else { return };
    let quiet = Cell::new(true); // a field changed by the window itself, not by the user
    let set = |h: HWND, id: usize, s: &str| {
        let was = quiet.replace(true);
        set_text(unsafe { GetDlgItem(h, id as i32) }, s);
        quiet.set(was);
    };
    let show = |h: HWND, (nw, nh): (i32, i32), but: usize| {
        for (id, s) in [(WIDTH, nw.to_string()), (HEIGHT, nh.to_string()), (PERCENT, size::percent_text(nw, old.0))] {
            if id != but {
                set(h, id, &s);
            }
        }
    };
    let answer = Cell::new(old);
    let on = |h: HWND, id: usize, code: u32| -> Option<usize> {
        let linked = send(unsafe { GetDlgItem(h, LINK as i32) }, BM_GETCHECK, 0, 0) == BST_CHECKED;
        let number = |id| typed(h, id).trim().parse::<i32>().ok().filter(|&n| n > 0);
        match id {
            WIDTH if code == EN_CHANGE && !quiet.get() => {
                if let Some(n) = number(WIDTH) {
                    set(h, PERCENT, &size::percent_text(n, old.0));
                    if linked { set(h, HEIGHT, &size::linked(n, old.0, old.1).to_string()); }
                }
            }
            HEIGHT if code == EN_CHANGE && !quiet.get() => {
                if let Some(n) = number(HEIGHT).filter(|_| linked) {
                    show(h, (size::linked(n, old.1, old.0), n), HEIGHT);
                }
            }
            PERCENT if code == EN_CHANGE && !quiet.get() => {
                if let Some(p) = size::parse_percent(&typed(h, PERCENT)) {
                    show(h, size::percent(old, p), PERCENT);
                }
            }
            LINK if linked => {
                if let Some(n) = number(WIDTH) {
                    set(h, HEIGHT, &size::linked(n, old.0, old.1).to_string());
                }
            }
            PRESET if code == CBN_SELCHANGE => {
                let i = send(unsafe { GetDlgItem(h, PRESET as i32) }, CB_GETCURSEL, 0, 0);
                if let Some(&p) = usize::try_from(i).ok().and_then(|i| PRESETS.get(i)) {
                    show(h, size::preset(old, p), 0);
                }
            }
            id if id == IDOK as usize => {
                if let Some(s) = numbers(h) {
                    answer.set(s);
                    return Some(id);
                }
                return None;
            }
            _ => return None,
        }
        unsafe { EnableWindow(GetDlgItem(h, IDOK), i32::from(numbers(h).is_some())) };
        None
    };
    let title = t!("Изменить размер", "Resize", ja: "サイズの変更", pt: "Redimensionar", zh: "调整大小", es: "Cambiar tamaño", de: "Größe ändern", fr: "Redimensionner", tr: "Yeniden boyutlandır", tw: "調整大小", uk: "Змінити розмір");
    let build = |h: HWND, wide: i32| {
        let side = px(16);
        let label = |s: &str, x: i32, y: i32, w: i32| place(ctl(h, "STATIC", s, 0, 0, 0), x, y + px(4), w, px(20));
        let texts = [
            t!("Ширина, пикселей", "Width, pixels", ja: "幅 (ピクセル)", pt: "Largura, pixels", zh: "宽度（像素）", es: "Ancho, píxeles", de: "Breite, Pixel", fr: "Largeur, pixels", tr: "Genişlik, piksel", tw: "寬度（像素）", uk: "Ширина, пікселів"),
            t!("Высота, пикселей", "Height, pixels", ja: "高さ (ピクセル)", pt: "Altura, pixels", zh: "高度（像素）", es: "Alto, píxeles", de: "Höhe, Pixel", fr: "Hauteur, pixels", tr: "Yükseklik, piksel", tw: "高度（像素）", uk: "Висота, пікселів"),
            t!("Процент", "Percent", ja: "パーセント", pt: "Porcentagem", zh: "百分比", es: "Porcentaje", de: "Prozent", fr: "Pourcentage", tr: "Yüzde", tw: "百分比", uk: "Відсоток"),
            t!("Готовые размеры", "Presets", ja: "プリセット", pt: "Tamanhos prontos", zh: "预设", es: "Tamaños predefinidos", de: "Vorgaben", fr: "Tailles prédéfinies", tr: "Hazır boyutlar", tw: "預設大小", uk: "Готові розміри"),
        ];
        let column = side + texts.iter().map(|s| dialog::text_width(h, s)).max().unwrap_or(0) + px(12);
        let mut y = side;
        let first = [(WIDTH, ES_NUMBER, 0), (HEIGHT, ES_NUMBER, 1), (PERCENT, 0, 2)].map(|(id, style, i)| {
            label(texts[i], side, y, column - side);
            let c = ctl(h, "EDIT", "", WS_TABSTOP | (ES_AUTOHSCROLL | style) as u32, WS_EX_CLIENTEDGE, id);
            send(c, EM_SETLIMITTEXT, 6, 0);
            place(c, column, y, wide - column - side, px(24));
            y += px(32);
            c
        })[0];
        label(texts[3], side, y, column - side);
        let list = ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, PRESET);
        for p in PRESETS {
            let long = t!("длинная сторона", "long side", ja: "長辺", pt: "lado maior", zh: "长边", es: "lado mayor", de: "lange Seite", fr: "grand côté", tr: "uzun kenar", tw: "長邊", uk: "довга сторона");
            let s = match p {
                Preset::Percent(p) => format!("{p} %"),
                Preset::Long(n) => format!("{n} px, {long}"),
            };
            send(list, CB_ADDSTRING, 0, w(&s).as_ptr() as isize);
        }
        place(list, column, y, wide - column - side, px(300));
        y += px(36);
        let link = ctl(h, "BUTTON", t!("Сохранять пропорции", "Keep the proportions", ja: "縦横比を維持", pt: "Manter as proporções", zh: "保持纵横比", es: "Mantener las proporciones", de: "Seitenverhältnis beibehalten", fr: "Conserver les proportions", tr: "Oranları koru", tw: "維持長寬比", uk: "Зберігати пропорції"), WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, LINK);
        send(link, BM_SETCHECK, BST_CHECKED as usize, 0);
        place(link, side, y, wide - 2 * side, px(22));
        y += px(34);
        show(h, old, 0);
        let end = dialog::buttons(h, &[(IDOK as usize, "OK"), (IDCANCEL as usize, cancel())], y, wide);
        send(first, EM_SETSEL, 0, -1);
        quiet.set(false);
        (end + side, first)
    };
    if dialog::run(hwnd, title, 380, build, &on) == IDOK as usize && answer.get() != old {
        push(hwnd, Step::Size(answer.get().0, answer.get().1));
    }
}

pub(crate) fn cancel() -> &'static str {
    t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消", cs: "Zrušit", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", ko: "취소", uk: "Скасувати")
}
