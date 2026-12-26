//! The still screen and the magnifier over it.
use super::{Pick, frame::Picture, lens::{Rect, scale}};
use crate::colour::{Format, nearest};
use std::cell::RefCell;
use winrust_common::{style::pal, t};
use winrust_gui::{draw::{self, Font}, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;

/// Made for the scale of the monitor the magnifier is on.
pub struct Fonts {
    value: Font,
    small: Font,
}

/// `size` in pixels at 100 %. (`Font::new` follows the main monitor only.)
pub fn font(size: i32, weight: i32, dpi: u32) -> Font {
    Font(unsafe { CreateFontW(-scale(size, dpi), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, w(theme::ui_face()).as_ptr()) })
}

impl Fonts {
    pub fn new(dpi: u32) -> Self {
        Fonts { value: font(15, 600, dpi), small: font(12, 400, dpi) }
    }
}

fn rect(r: Rect) -> RECT {
    RECT { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
}

pub fn paint(h: HWND, p: &mut Pick) {
    thread_local!(static LENS: RefCell<Option<Picture>> = const { RefCell::new(None) });
    let r = p.shown;
    let (cx, cy) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut ps);
        LENS.with_borrow_mut(|l| {
            if l.as_ref().is_none_or(|l| (l.w, l.h) != (cx, cy)) {
                *l = Picture::new(cx, cy);
            }
            if let Some(l) = l {
                magnifier(l, p);
                BitBlt(dc, r.left, r.top, cx, cy, l.dc, 0, 0, SRCCOPY);
                ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom); // it never flickers: the screen goes around it
            }
        });
        let c = ps.rcPaint;
        BitBlt(dc, c.left, c.top, c.right - c.left, c.bottom - c.top, p.frame.picture.dc, c.left, c.top, SRCCOPY);
        EndPaint(h, &ps);
    }
}

fn magnifier(out: &mut Picture, p: &Pick) {
    let (lens, pal) = (p.lens(), pal());
    let px = |v| scale(v, p.dpi);
    let all = Rect { left: 0, top: 0, right: out.w, bottom: out.h };
    // copied (Shift+click): the border says so too
    draw::fill(out.dc, &rect(all), if p.taken == Some(true) { pal.accent } else { pal.line });
    let mut view = vec![0; (lens.view * lens.view) as usize];
    lens.draw(&mut view, p.at, |x, y| p.frame.picture.get(x, y));
    let (w, line) = (out.w as usize, lens.line as usize);
    let pixels = out.pixels();
    for (y, row) in view.chunks_exact(lens.view as usize).enumerate() {
        let at = (y + line) * w + line;
        pixels[at..at + row.len()].copy_from_slice(row);
    }
    let info = RECT { left: lens.line, top: lens.line + lens.view, right: out.w - lens.line, bottom: out.h - lens.line };
    draw::fill(out.dc, &info, pal.bg);
    let Some(c) = p.colour() else { return };
    let side = info.bottom - info.top - px(20);
    let chip = RECT { left: info.left + px(10), top: info.top + px(10), right: info.left + px(10) + side, bottom: info.top + px(10) + side };
    draw::round(out.dc, &chip, px(6), c.colorref(), Some(pal.line));
    let text = RECT { left: chip.right + px(10), right: info.right - px(6), ..info };
    let mid = info.top + (info.bottom - info.top) / 2;
    let one = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
    draw::text(out.dc, &Format::Hex.text(c), RECT { top: info.top + px(6), bottom: mid + px(3), ..text }, pal.text, &p.fonts.value, one);
    // what will be copied, when that is not the line above
    let below = match (p.taken, p.format) {
        (Some(true), _) => t!("Скопировано", "Copied", ja: "コピーしました", pt: "Copiado", zh: "已复制", cs: "Zkopírováno", es: "Copiado", de: "Kopiert", fr: "Copié", tr: "Kopyalandı", tw: "已複製", ko: "복사됨", uk: "Скопійовано").to_string(),
        (Some(false), _) => t!("Не скопировано", "Not copied", ja: "コピーできませんでした", pt: "Não copiado", zh: "未复制", cs: "Nezkopírováno", es: "No copiado", de: "Nicht kopiert", fr: "Non copié", tr: "Kopyalanamadı", tw: "未複製", ko: "복사 안 됨", uk: "Не скопійовано").to_string(),
        (None, Format::Hex | Format::HexBare) => nearest(c).0.to_string(),
        (None, f) => f.shown(c),
    };
    draw::text(out.dc, &below, RECT { top: mid + px(1), bottom: info.bottom - px(6), ..text }, pal.dim, &p.fonts.small, one);
}
