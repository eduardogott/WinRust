//! Marks made of characters: labels and numbered steps. The overlay and the finished picture draw them with the same
//! calls at whole pixels, so what is saved is what was seen.
use super::*;

const LABEL: f32 = 20.0; // text height, unscaled px

/// Grey antialiasing: a picture is looked at on other screens, where ClearType's colours are fringes.
unsafe fn font(px: f32) -> HFONT {
    CreateFontW(-(px.round() as i32), 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, ANTIALIASED_QUALITY as _, 0, crate::wide(ui_face()).as_ptr())
}

/// Measures labels as `text` draws them.
pub(super) struct Ruler {
    dc: HDC,
    font: HFONT,
    pub(super) line: i32,
}

impl Ruler {
    pub(super) unsafe fn new(scale: f32) -> Self {
        let (dc, font) = (CreateCompatibleDC(null_mut()), font(LABEL * scale));
        SelectObject(dc, font);
        let mut m: TEXTMETRICW = zeroed();
        GetTextMetricsW(dc, &mut m);
        Self { dc, font, line: m.tmHeight.max(1) }
    }

    unsafe fn width(&self, s: &str) -> i32 {
        let (w, mut size) = (crate::wide(s), SIZE { cx: 0, cy: 0 });
        GetTextExtentPoint32W(self.dc, w.as_ptr(), w.len() as i32 - 1, &mut size);
        size.cx
    }

    pub(super) unsafe fn size(&self, s: &str) -> (i32, i32) {
        s.split('\n').fold((0, 0), |(w, h), l| (w.max(self.width(l)), h + self.line))
    }

    /// Byte `i` of `s`: its x, and the number of its line.
    pub(super) unsafe fn place(&self, s: &str, i: usize) -> (i32, i32) {
        let before = &s[..i];
        (self.width(before.rsplit('\n').next().unwrap_or("")), before.matches('\n').count() as i32)
    }

    /// The gap between two characters closest to a point.
    pub(super) unsafe fn hit(&self, s: &str, pt: (i32, i32)) -> usize {
        let row = (pt.1 / self.line).clamp(0, s.matches('\n').count() as i32) as usize;
        let from = s.split('\n').take(row).map(|l| l.len() + 1).sum::<usize>();
        let line = s[from..].split('\n').next().unwrap_or("");
        let ends = line.char_indices().map(|(i, _)| i).chain([line.len()]);
        from + ends.min_by_key(|&i| (self.width(&line[..i]) - pt.0).abs()).unwrap_or(0)
    }
}

impl Drop for Ruler {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.dc); // before the font it holds
            DeleteObject(self.font);
        }
    }
}

pub(super) unsafe fn text(dc: HDC, at: (i32, i32), s: &str, scale: f32) {
    let font = font(LABEL * scale);
    let old = SelectObject(dc, font);
    let mut m: TEXTMETRICW = zeroed();
    GetTextMetricsW(dc, &mut m);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, STROKE_COLOR);
    for (i, line) in s.split('\n').enumerate() {
        let w = crate::wide(line);
        TextOutW(dc, at.0, at.1 + i as i32 * m.tmHeight.max(1), w.as_ptr(), w.len() as i32 - 1);
    }
    SelectObject(dc, old);
    DeleteObject(font);
}

/// White, or black on a colour too light for it: 3:1 is what large bold characters need to be read.
fn digits_on(fill: u32) -> u32 {
    let part = |shift: u32, weight: f32| {
        let c = (fill >> shift & 255) as f32 / 255.0;
        weight * if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let light = part(0, 0.2126) + part(8, 0.7152) + part(16, 0.0722); // relative luminance of a COLORREF
    if 1.05 / (light + 0.05) >= 3.0 { rgb(255, 255, 255) } else { 0 }
}

/// A step: its number in a filled circle, with a thin ring that keeps it apart from a background of the same colour.
pub(super) unsafe fn number(dc: HDC, at: (i32, i32), n: u32, scale: f32) {
    let ink = digits_on(STROKE_COLOR);
    let (d, ring) = ((26.0 * scale).round(), (1.5 * scale).max(1.0));
    let mut g: *mut GpGraphics = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 || g.is_null() {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    for (color, d) in [(ink, d), (STROKE_COLOR, d - 2.0 * ring)] {
        let mut br: *mut GpSolidFill = null_mut();
        if GdipCreateSolidFill(argb(color, 255), &mut br) == 0 && !br.is_null() {
            GdipFillEllipse(g, br as *mut GpBrush, at.0 as f32 - d / 2.0, at.1 as f32 - d / 2.0, d, d);
            GdipDeleteBrush(br as *mut GpBrush);
        }
    }
    GdipDeleteGraphics(g);
    let digits = n.to_string();
    let font = font(match digits.len() { 1 => 16.0, 2 => 14.0, _ => 10.0 } * scale);
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, ink);
    let half = (d / 2.0) as i32;
    let mut r = RECT { left: at.0 - half, top: at.1 - half, right: at.0 + half, bottom: at.1 + half };
    DrawTextW(dc, crate::wide(&digits).as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_NOCLIP);
    SelectObject(dc, old);
    DeleteObject(font);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws on a dark `w` x `h` picture whose top left corner is `org` of the screen, and gives its pixels.
    unsafe fn picture(w: i32, h: i32, org: (i32, i32), draw: impl FnOnce(HDC)) -> Vec<u32> {
        let dc = CreateCompatibleDC(null_mut());
        let (bmp, bits) = crate::mac::dib(dc, w, h);
        let old = SelectObject(dc, bmp);
        std::slice::from_raw_parts_mut(bits, (w * h) as usize).fill(0x20_20_20);
        SetWindowOrgEx(dc, org.0, org.1, null_mut());
        draw(dc);
        GdiFlush();
        let px = std::slice::from_raw_parts(bits, (w * h) as usize).iter().map(|p| p & 0xFF_FFFF).collect();
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        px
    }

    /// The overlay paints a part of the screen in overlay coordinates, the saved picture is drawn from its own corner.
    #[test]
    fn a_label_is_saved_as_it_was_shown() {
        unsafe {
            let mark = Stroke::Text((540, 330), "Надпись 中文\nSecond".into());
            let shown = picture(200, 90, (520, 310), |dc| draw::draw_stroke(dc, null_mut(), &mark, 0, 0, 1.5));
            let saved = picture(200, 90, (0, 0), |dc| draw::draw_stroke(dc, null_mut(), &mark, 520, 310, 1.5));
            assert_eq!(shown, saved);
            let red = |rows: std::ops::Range<usize>| shown[rows.start * 200..rows.end * 200].iter().filter(|p| **p >> 16 > 200).count();
            let line = Ruler::new(1.5).line as usize;
            assert!(red(20..20 + line) > 20 && red(20 + line..90) > 20, "both lines are there");
            assert_eq!(red(0..19), 0);
        }
    }

    #[test]
    fn digits_can_be_read_on_any_colour() {
        for (fill, ink) in [(STROKE_COLOR, 0xFF_FFFF), (rgb(0, 90, 200), 0xFF_FFFF), (rgb(255, 220, 0), 0), (rgb(255, 255, 255), 0), (0, 0xFF_FFFF)] {
            assert_eq!(digits_on(fill), ink, "{fill:06x}");
        }
    }

    #[test]
    fn a_click_finds_the_character_it_was_measured_at() {
        unsafe {
            let (r, s) = (Ruler::new(1.0), "Wider\nбуква");
            for (i, _) in s.char_indices().chain([(s.len(), ' ')]) {
                let (x, line) = r.place(s, i);
                assert_eq!(r.hit(s, (x, line * r.line + 3)), i);
            }
            assert_eq!(r.size(s).1, 2 * r.line);
            assert_eq!((r.hit(s, (9999, -5)), r.hit(s, (9999, 9999)), r.hit("", (5, 5))), (5, s.len(), 0));
        }
    }
}
