//! Paints the crop mode: the frame over the picture and the bar with what there is to choose.
use super::{CROP, Item, on_screen};
use crate::{APP, buttons::{panel, round, text}, edit::{frame::ASPECTS, resize}, wide};
use std::ptr::null;
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*};
use winrust_common::{style::pal, t};

/// One colour over a rectangle, partly transparent.
fn shade(dc: HDC, r: RECT, colour: u32, opacity: u8) {
    if r.right <= r.left || r.bottom <= r.top {
        return;
    }
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, 1, 1);
        let old = SelectObject(mem, bmp as _);
        SetPixel(mem, 0, 0, colour);
        AlphaBlend(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, mem, 0, 0, 1, 1, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: opacity, AlphaFormat: 0 });
        SelectObject(mem, old);
        DeleteObject(bmp as _);
        DeleteDC(mem);
    }
}

fn label(it: Item, tall: bool) -> String {
    match it {
        Item::Aspect(0) => t!("Свободно", "Free", ja: "自由", pt: "Livre", zh: "自由", es: "Libre", de: "Frei", fr: "Libre", tr: "Serbest", tw: "自由", uk: "Вільно").into(),
        Item::Aspect(1) => t!("Как у фото", "Original", ja: "元の比率", pt: "Original", zh: "原始", es: "Original", de: "Original", fr: "Original", tr: "Özgün", tw: "原始", uk: "Як у фото").into(),
        Item::Aspect(i) => {
            let (a, b) = ASPECTS.get(i).copied().flatten().unwrap_or((1, 1));
            if tall { format!("{b}:{a}") } else { format!("{a}:{b}") }
        }
        Item::Turn => format!("{}  (R)", t!("Повернуть рамку", "Turn the frame", ja: "枠を回転", pt: "Girar a moldura", zh: "旋转裁剪框", es: "Girar el marco", de: "Rahmen drehen", fr: "Pivoter le cadre", tr: "Çerçeveyi döndür", tw: "旋轉裁剪框", uk: "Повернути рамку")),
        Item::Cancel => format!("{}  (Esc)", resize::cancel()),
        Item::Apply => format!("{}  (Enter)", t!("Обрезать", "Crop", ja: "切り抜き", pt: "Cortar", zh: "裁剪", es: "Recortar", de: "Zuschneiden", fr: "Rogner", tr: "Kırp", tw: "裁剪", uk: "Обрізати")),
    }
}

/// Places things of these widths in centred rows that end at `bottom`; None: some do not fit.
fn flow(widths: &[i32], high: i32, room: i32, middle: i32, bottom: i32) -> Option<Vec<RECT>> {
    let mut rows: Vec<Vec<i32>> = vec![Vec::new()];
    for &w in widths {
        if w > room {
            return None;
        }
        if rows.last().is_some_and(|r| r.iter().sum::<i32>() + w > room) {
            rows.push(Vec::new());
        }
        rows.last_mut()?.push(w);
    }
    let mut out = Vec::new();
    let mut top = bottom - high * rows.len() as i32;
    for r in rows {
        let mut x = middle - r.iter().sum::<i32>() / 2;
        for w in r {
            out.push(RECT { left: x, top, right: x + w, bottom: top + high });
            x += w;
        }
        top += high;
    }
    Some(out)
}

/// Draws the frame, and what there is to choose, over the painted picture.
pub(crate) fn draw(hwnd: HWND, dc: HDC, cw: i32, ch: i32) {
    let Some((area, choice, tall, hot, pressed)) = CROP.with_borrow(|c| c.as_ref().map(|c| (c.area, c.choice, c.tall, c.hot, c.pressed))) else { return };
    let Some(((l, t, r, b), _)) = on_screen(hwnd, area) else { return };
    let (dpi, font) = APP.with_borrow(|a| (a.dpi, a.font as HFONT));
    let (p, px) = (pal(), |v: i32| v * dpi / 96);
    let clip = |left: i32, top: i32, right: i32, bottom: i32| RECT { left: left.clamp(0, cw), top: top.clamp(0, ch), right: right.clamp(0, cw), bottom: bottom.clamp(0, ch) };
    for part in [clip(0, 0, cw, t), clip(0, b, cw, ch), clip(0, t, l, b), clip(r, t, cw, b)] {
        shade(dc, part, 0, 150);
    }
    let (white, line) = (0xFF_FFFF, px(1).max(1));
    for i in 1..3 {
        let (x, y) = (l + (r - l) * i / 3, t + (b - t) * i / 3);
        shade(dc, clip(x, t, x + line, b), white, 110);
        shade(dc, clip(l, y, r, y + line), white, 110);
    }
    for edge in [clip(l, t, r, t + line), clip(l, b - line, r, b), clip(l, t, l + line, b), clip(r - line, t, r, b)] {
        shade(dc, edge, white, 255);
    }
    let half = px(5);
    for (x, y) in [(l, t), ((l + r) / 2, t), (r, t), (l, (t + b) / 2), (r, (t + b) / 2), (l, b), ((l + r) / 2, b), (r, b)] {
        round(dc, RECT { left: x - half, top: y - half, right: x + half, bottom: y + half }, half * 2, white, p.accent);
    }
    let items: Vec<Item> = (0..ASPECTS.len()).map(Item::Aspect).chain([Item::Turn, Item::Cancel, Item::Apply]).collect();
    let words: Vec<String> = items.iter().map(|&i| label(i, tall)).collect();
    let measure = |s: &str| {
        let mut m = RECT::default();
        unsafe {
            let old = SelectObject(dc, font as _);
            DrawTextW(dc, wide(s).as_ptr(), -1, &mut m, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
        }
        (m.right, m.bottom)
    };
    let widths: Vec<i32> = words.iter().map(|s| measure(s).0 + px(24)).collect();
    // in a tiny window the keys are left
    let places = flow(&widths, px(40), cw - px(32), cw / 2, ch - px(16)).filter(|v| v.first().is_some_and(|r| r.top > px(60))).unwrap_or_default();
    if let Some(first) = places.first() {
        let bar = places.iter().fold(*first, |a, r| RECT { left: a.left.min(r.left), top: a.top.min(r.top), right: a.right.max(r.right), bottom: a.bottom.max(r.bottom) });
        panel(dc, bar, px(16), |dc| {
            for ((it, s), r) in items.iter().zip(&words).zip(&places) {
                let inner = RECT { left: r.left + px(4), top: r.top + px(4), right: r.right - px(4), bottom: r.bottom - px(4) };
                if *it == Item::Aspect(choice) || pressed == Some(*it) {
                    round(dc, inner, px(10), p.active, p.accent);
                } else if hot == Some(*it) {
                    round(dc, inner, px(10), p.hover, p.hover);
                }
                text(dc, s, *r, p.text, font);
            }
        });
    }
    let s = format!("{} \u{D7} {}", area.w, area.h);
    let (w, h) = measure(&s);
    let bottom = places.first().map_or(ch - px(16), |r| r.top - px(8));
    let r = RECT { left: (cw - w) / 2 - px(12), top: bottom - h - px(8), right: (cw + w) / 2 + px(12), bottom };
    if cw > w + px(24) {
        panel(dc, r, px(10), |dc| text(dc, &s, r, p.text, font));
    }
    // the picture makes room for the bar; how high that is depends on the width and the language
    let room = places.first().map_or(0, |_| ch - r.top + px(8));
    let moved = CROP.with_borrow_mut(|c| {
        let Some(c) = c else { return false };
        c.places = items.into_iter().zip(places).collect();
        std::mem::replace(&mut c.room, room) != room
    });
    if moved {
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choices_break_into_rows_that_fit() {
        let r = flow(&[100, 100, 100], 40, 250, 200, 400).unwrap();
        assert_eq!(r.iter().map(|r| (r.left, r.top)).collect::<Vec<_>>(), [(100, 320), (200, 320), (150, 360)]);
        assert!(flow(&[100, 300], 40, 250, 200, 400).is_none());
        assert_eq!((label(Item::Aspect(3), false), label(Item::Aspect(3), true)), ("4:3".into(), "3:4".into()));
    }
}
