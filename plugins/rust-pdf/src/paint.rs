//! Pixels on the screen: pictures of pages, colours that let through what is under them.
use crate::texts;
use pdf_core::desk::Tile;
use pdf_core::draw::Image;
use winrust_common::style::pal;
use winrust_gui::{draw::{self, Font}, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;

/// A picture in a rectangle; of the same size it goes on the screen one to one.
pub fn image(dc: HDC, i: &Image, to: &RECT) {
    let (w, h) = (to.right - to.left, to.bottom - to.top);
    if w <= 0 || h <= 0 || i.px.len() < (i.w * i.h) as usize {
        return;
    }
    let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: i.w, biHeight: -i.h, biPlanes: 1, biBitCount: 32, ..bi.bmiHeader };
    unsafe {
        SetStretchBltMode(dc, if (w, h) == (i.w, i.h) { COLORONCOLOR } else { HALFTONE });
        StretchDIBits(dc, to.left, to.top, w, h, 0, 0, i.w, i.h, i.px.as_ptr().cast(), &bi, DIB_RGB_COLORS, SRCCOPY);
    }
}

/// A picture of a page at its place, or until it is there something like it. `corner`: that of the page.
pub fn tile(a: &mut crate::state::App, dc: HDC, t: &Tile, corner: (i32, i32), whole: &RECT) {
    let v = &t.view;
    let own = RECT { left: corner.0 + v.x, top: corner.1 + v.y, right: corner.0 + v.x + v.w, bottom: corner.1 + v.y + v.h };
    match a.pictures.get(t) {
        Some(Some(i)) => image(dc, &i, &own),
        Some(None) => {
            let f = Font::new(theme::ui_face(), 9, 400);
            draw::fill(dc, &own, 0x00FF_FFFF);
            draw::text(dc, texts::cannot_draw(), own, 0x0060_6060, &f, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        None => match a.pictures.instead(t) {
            Some((_, i)) => unsafe {
                let saved = SaveDC(dc);
                IntersectClipRect(dc, own.left, own.top, own.right, own.bottom);
                image(dc, &i, whole);
                RestoreDC(dc, saved);
            },
            None => draw::fill(dc, &own, 0x00FF_FFFF),
        },
    }
}

/// `alpha` of 255 parts of a colour over what is there.
pub fn veil(dc: HDC, r: &RECT, colour: u32, alpha: u8) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, 1, 1);
        let old = SelectObject(mem, bmp);
        SetPixel(mem, 0, 0, colour);
        let how = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: 0 };
        AlphaBlend(dc, r.left, r.top, w, h, mem, 0, 0, 1, 1, how);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
    }
}

pub fn frame(dc: HDC, r: &RECT, colour: u32, by: i32) {
    let o = RECT { left: r.left - by, top: r.top - by, right: r.right + by, bottom: r.bottom + by };
    for e in [RECT { bottom: r.top, ..o }, RECT { top: r.bottom, ..o }, RECT { right: r.left, ..o }, RECT { left: r.right, ..o }] {
        draw::fill(dc, &e, colour);
    }
}

/// 0xRRGGBB as GDI wants it.
pub fn gdi(c: u32) -> u32 {
    (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF
}

/// No document: what can be done.
pub fn nothing(dc: HDC, r: &RECT) {
    let p = pal();
    draw::fill(dc, r, theme::strip());
    let f = Font::new(theme::ui_face(), 11, 400);
    let h = draw::height(dc, texts::welcome(), r.right - px(80), &f, DT_CENTER | DT_WORDBREAK);
    draw::text(dc, texts::welcome(), RECT { left: px(40), right: r.right - px(40), top: (r.bottom - h) / 2, bottom: r.bottom }, p.dim, &f, DT_CENTER | DT_WORDBREAK);
}
