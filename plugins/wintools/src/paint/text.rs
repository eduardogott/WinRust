//! Letters: drawn by Windows, then a picture of their own that is held over the canvas until it is put down.
use super::canvas::{Area, Canvas};
use super::state::{main_h, sheet, with};
use crate::gui::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use winrust_common::t;

/// The font of the text tool; its height is in pixels of the picture.
pub fn font(chosen: Option<LOGFONTW>) -> LOGFONTW {
    chosen.unwrap_or_else(|| {
        let mut f: LOGFONTW = unsafe { std::mem::zeroed() };
        f.lfHeight = -32;
        f.lfWeight = 400;
        f.lfCharSet = DEFAULT_CHARSET;
        f.lfFaceName.iter_mut().zip("Segoe UI".encode_utf16()).for_each(|(to, c)| *to = c);
        f
    })
}

/// Windows' own window for it. It counts in pixels of the screen, the picture has 96 to the inch.
pub fn choose(owner: HWND, now: Option<LOGFONTW>) -> Option<LOGFONTW> {
    let dpi = unsafe { GetDpiForSystem() }.max(1) as i32;
    let mut f = font(now);
    f.lfHeight = f.lfHeight * dpi / 96;
    let mut c: CHOOSEFONTW = unsafe { std::mem::zeroed() };
    c.lStructSize = size_of::<CHOOSEFONTW>() as u32;
    c.hwndOwner = owner;
    c.lpLogFont = &mut f;
    c.Flags = CF_SCREENFONTS | CF_INITTOLOGFONTSTRUCT;
    if unsafe { ChooseFontW(&mut c) } == 0 {
        return None;
    }
    f.lfHeight = f.lfHeight * 96 / dpi;
    if f.lfHeight == 0 {
        f.lfHeight = -1;
    }
    Some(f)
}

/// The text in `colour` on nothing. None: nothing to see in it, or it is too large.
pub fn drawn(s: &str, font: &LOGFONTW, colour: u32) -> Option<Canvas> {
    if s.trim().is_empty() {
        return None;
    }
    let mut f = *font;
    f.lfQuality = ANTIALIASED_QUALITY; // ClearType's coloured edges are made for one screen, not for a picture
    let mut text: Vec<u16> = s.encode_utf16().collect();
    let n = i32::try_from(text.len()).ok()?;
    let format = DT_NOPREFIX | DT_EXPANDTABS;
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let hf = CreateFontIndirectW(&f);
        let old = SelectObject(dc, hf);
        let mut r: RECT = std::mem::zeroed();
        DrawTextW(dc, text.as_mut_ptr(), n, &mut r, format | DT_CALCRECT);
        let side = f.lfHeight.abs() / 3 + 2; // slanted letters reach over the ends
        let (w, h) = (r.right + 2 * side, r.bottom);
        let mut out = Canvas::new(w, h, 0);
        if let Some(c) = &mut out {
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..bi.bmiHeader };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                out = None;
            } else {
                let was = SelectObject(dc, bmp);
                SetBkMode(dc, TRANSPARENT as i32);
                SetTextColor(dc, 0x00FF_FFFF);
                DrawTextW(dc, text.as_mut_ptr(), n, &mut RECT { left: side, top: 0, right: w, bottom: h }, format | DT_NOCLIP);
                GdiFlush();
                // white on black: how bright a pixel is, is how much of it the letter covers
                for (to, p) in c.px.iter_mut().zip(std::slice::from_raw_parts(bits as *const u32, w as usize * h as usize)) {
                    let cover = p >> 8 & 0xFF;
                    if cover > 0 {
                        *to = colour & 0x00FF_FFFF | cover << 24;
                    }
                }
                SelectObject(dc, was);
                DeleteObject(bmp);
            }
        }
        SelectObject(dc, old);
        DeleteObject(hf);
        DeleteDC(dc);
        out.as_ref().and_then(tight)
    }
}

/// Without the empty edges.
fn tight(c: &Canvas) -> Option<Canvas> {
    let mut a = Area::default();
    for y in 0..c.h {
        let line = c.row(y, 0, c.w);
        if let (Some(x0), Some(x1)) = (line.iter().position(|p| *p != 0), line.iter().rposition(|p| *p != 0)) {
            a = a.with(Area::new(x0 as i32, y, (x1 - x0) as i32 + 1, 1));
        }
    }
    c.copy(a)
}

/// Asks for the text and holds it over the picture with its corner at `at`.
pub fn ask(at: (i32, i32), colour: u32) {
    let title = t!("Текст (Ctrl+Enter — готово)", "Text (Ctrl+Enter when done)", ja: "テキスト (Ctrl+Enter で完了)", pt: "Texto (Ctrl+Enter para concluir)", zh: "文本（Ctrl+Enter 完成）", es: "Texto (Ctrl+Enter para terminar)", de: "Text (fertig mit Strg+Eingabe)", fr: "Texte (Ctrl+Entrée pour terminer)", tr: "Metin (bitince Ctrl+Enter)", tw: "文字（Ctrl+Enter 完成）", uk: "Текст (Ctrl+Enter — готово)", ko: "텍스트 (Ctrl+Enter로 완료)");
    if let Some(s) = prompt_lines(main_h(), title, "") {
        put(&s, at, colour);
    }
    unsafe { SetFocus(sheet()) };
}

pub fn put(s: &str, at: (i32, i32), colour: u32) {
    let font = font(with(|a| a.font).flatten());
    if let Some(c) = drawn(s, &font, colour) {
        super::commands::hold(c, Some(at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_seen_is_kept() {
        let mut c = Canvas::new(9, 9, 0).unwrap();
        assert!(tight(&c).is_none());
        c.row_mut(3, 2, 3)[0] = 5;
        c.row_mut(5, 6, 7)[0] = 6;
        let t = tight(&c).unwrap();
        assert_eq!((t.w, t.h, t.px[0], t.px[14]), (5, 3, 5, 6));
    }
}
