//! Paints the panel and remembers where its rows went.
use super::{CLOSE, PANEL, REMOVE, Row, width};
use crate::{APP, buttons::round, wide};
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
use winrust_common::{style::{icon_face, pal, sans_face}, t};

/// Long names and folders have no spaces to break at: DT_EDITCONTROL breaks them anywhere.
const WRAP: u32 = DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX;

struct Font(HFONT);

impl Font {
    fn new(face: &str, size: i32, weight: i32) -> Font {
        Font(unsafe { CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr()) })
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.0 as _) };
    }
}

fn write(dc: HDC, s: &str, mut r: RECT, font: &Font, colour: u32, how: u32) -> i32 {
    unsafe {
        let old = SelectObject(dc, font.0 as _);
        SetTextColor(dc, colour);
        DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, how);
        SelectObject(dc, old);
    }
    r.bottom - r.top
}

/// The panel right of a client area `cw` x `ch`, over what the picture left there.
pub(crate) fn draw(dc: HDC, cw: i32, ch: i32) {
    let dpi = APP.with_borrow(|a| a.dpi);
    let w = width(cw, dpi);
    if w == 0 {
        return;
    }
    let (p, px) = (pal(), |v: i32| v * dpi / 96);
    let area = RECT { left: cw - w, top: 0, right: cw, bottom: ch };
    let (label, value, head, icons) = (Font::new(sans_face(), px(12), 400), Font::new(sans_face(), px(15), 400), Font::new(sans_face(), px(18), 600), Font::new(icon_face(), px(14), 400));
    unsafe {
        for (r, colour) in [(area, p.bg), (RECT { right: area.left + 1, ..area }, p.line)] {
            let b = CreateSolidBrush(colour);
            FillRect(dc, &r, b);
            DeleteObject(b as _);
        }
        SetBkMode(dc, TRANSPARENT as _);
        IntersectClipRect(dc, area.left + 1, area.top, area.right, area.bottom);
    }
    let inner = RECT { left: area.left + px(16), right: area.right - px(16), top: 0, bottom: 0 };
    PANEL.with_borrow_mut(|d| {
        let top = px(16);
        let title = t!("Сведения", "Details", ja: "詳細", pt: "Detalhes", zh: "详细信息", cs: "Podrobnosti", es: "Detalles", de: "Details", fr: "Détails", tr: "Ayrıntılar", tw: "詳細資料", ko: "자세히", uk: "Відомості");
        let title_h = write(dc, title, inner, &head, p.text, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        let measure = |s: &str, f: &Font, how| write(dc, s, inner, f, p.text, how | DT_CALCRECT);
        let label_h = measure("I", &label, DT_SINGLELINE);
        let heights: Vec<i32> = d.rows.iter().map(|r| label_h + measure(&r.value, &value, WRAP) + px(12)).collect();
        let button = t!("Удалить сведения о месте…", "Remove location data…", ja: "位置情報を削除…", pt: "Remover localização…", zh: "删除位置信息…", es: "Quitar la ubicación…", de: "Standortdaten entfernen…", fr: "Supprimer la localisation…", tr: "Konum bilgisini sil…", tw: "移除位置資訊…", uk: "Видалити відомості про місце…");
        let button_h = if d.located { measure(button, &value, WRAP) + px(16) } else { 0 };
        let whole = top + title_h + px(10) + heights.iter().sum::<i32>() + button_h + px(20);
        d.longest = (whole - ch).max(0);
        d.scroll = d.scroll.min(d.longest); // the window grew
        let mut y = top - d.scroll;
        write(dc, title, RECT { top: y, bottom: y + title_h, ..inner }, &head, p.text, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        d.close = RECT { left: area.right - px(40), top: y - px(4), right: area.right - px(8), bottom: y + title_h + px(4) };
        if d.hot == Some(CLOSE) {
            let back = if d.pressed == d.hot { p.active } else { p.hover };
            round(dc, d.close, px(10), back, back);
        }
        write(dc, "\u{E711}", d.close, &icons, p.dim, DT_SINGLELINE | DT_NOPREFIX | DT_CENTER | DT_VCENTER);
        y += title_h + px(10);
        d.remove = RECT::default();
        if d.located {
            d.remove = RECT { left: area.left + px(12), top: y, right: area.right - px(12), bottom: y + button_h };
            let back = if d.hot != Some(REMOVE) { p.bg } else if d.pressed == d.hot { p.active } else { p.hover };
            round(dc, d.remove, px(10), back, p.accent);
            write(dc, button, RECT { top: y + px(8), bottom: y + button_h, ..inner }, &value, p.text, WRAP | DT_CENTER);
            y += button_h + px(8);
        }
        d.places.clear();
        for (i, (Row { label: name, value: text }, h)) in d.rows.iter().zip(heights).enumerate() {
            let r = RECT { left: area.left + px(8), top: y, right: area.right - px(8), bottom: y + h };
            if d.hot == Some(i) {
                let back = if d.pressed == Some(i) { p.active } else { p.hover };
                round(dc, r, px(10), back, back);
                write(dc, "\u{E8C8}", RECT { left: inner.right - px(8), top: y + px(6), ..r }, &icons, p.dim, DT_SINGLELINE | DT_NOPREFIX); // a click copies
            }
            write(dc, name, RECT { top: y + px(6), bottom: y + px(6) + label_h, right: inner.right - px(12), ..inner }, &label, p.dim, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
            write(dc, text, RECT { top: y + px(6) + label_h, bottom: y + h, ..inner }, &value, p.text, WRAP);
            d.places.push(r);
            y += h;
        }
    });
    unsafe { SelectClipRgn(dc, null_mut()) };
}
