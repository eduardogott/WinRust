//! What the window paints itself: the colour, its contrast, and the switch at the bottom.
use crate::{app, colour::{self, BLACK, Format, Level, Rgb, WHITE, nearest}, layout::Layout};
use winrust_common::{style::{self, pal}, t};
use winrust_gui::{draw::{self, Font}, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;

const ONE: u32 = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;

pub fn window(dc: HDC, r: RECT, l: &Layout) {
    draw::fill(dc, &r, pal().bg);
    let Some((c, before)) = app::with(|a| (a.colour, a.before)) else { return };
    swatch(dc, l, c, before);
    let small = Font::new(theme::ui_face(), 9, 400);
    let on_white = t!("На белом", "On white", ja: "白地に", pt: "No branco", zh: "白底", cs: "Na bílé", es: "Sobre blanco", de: "Auf Weiß", fr: "Sur blanc", tr: "Beyazda", tw: "白底", ko: "흰색 위", uk: "На білому");
    let on_black = t!("На чёрном", "On black", ja: "黒地に", pt: "No preto", zh: "黑底", cs: "Na černé", es: "Sobre negro", de: "Auf Schwarz", fr: "Sur noir", tr: "Siyahta", tw: "黑底", ko: "검은색 위", uk: "На чорному");
    let on_before = t!("На прежнем", "On the previous", ja: "前の色に", pt: "Na anterior", zh: "前一颜色", cs: "Na předchozí", es: "Sobre el anterior", de: "Auf der vorigen", fr: "Sur l’ancienne", tr: "Öncekinde", tw: "前一色彩", ko: "이전 색 위", uk: "На попередньому");
    for (at, (back, name)) in l.contrast.iter().zip([(WHITE, on_white), (BLACK, on_black), (before, on_before)]) {
        contrast(dc, *at, c, back, name, &small);
    }
}

fn swatch(dc: HDC, l: &Layout, c: Rgb, before: Rgb) {
    let radius = if style::style().square() { 0 } else { px(10) };
    draw::round(dc, &l.swatch, radius, before.colorref(), Some(pal().line));
    draw::round(dc, &RECT { right: l.before.left, ..l.swatch }, radius, c.colorref(), Some(c.colorref()));
    let ink = draw::on(c.colorref());
    let text = RECT { left: l.swatch.left + px(12), right: l.before.left - px(8), ..l.swatch };
    let mid = (l.swatch.top + l.swatch.bottom) / 2;
    let big = Font::new(theme::ui_face(), 15, 600);
    // a window squeezed onto a small screen at a large scale has no room for the name
    if l.swatch.bottom - l.swatch.top < px(52) {
        draw::text(dc, &Format::Hex.text(c), RECT { top: l.swatch.top, bottom: l.swatch.bottom, ..text }, ink, &big, ONE);
        return;
    }
    draw::text(dc, &Format::Hex.text(c), RECT { bottom: mid + px(6), top: mid - px(26), ..text }, ink, &big, ONE);
    draw::text(dc, &Format::Name.shown(c), RECT { top: mid + px(4), bottom: mid + px(22), ..text }, ink, &Font::new(theme::ui_face(), 9, 400), ONE);
}

/// The level in words short enough for the narrow column.
fn level_text(l: Level) -> &'static str {
    match l {
        Level::Aaa => "AAA",
        Level::Aa => "AA",
        Level::Large => t!("AA: крупный", "AA if large", ja: "大きな文字のみ AA", pt: "AA: grande", zh: "仅大字 AA", cs: "AA jen velké", es: "AA: grande", de: "AA nur groß", fr: "AA en grand", tr: "Büyükse AA", tw: "僅大字 AA", ko: "큰 글자만 AA", uk: "AA: великий"),
        Level::Fail => t!("мало", "too low", ja: "不足", pt: "baixo", zh: "过低", cs: "málo", es: "bajo", de: "zu gering", fr: "trop faible", tr: "düşük", tw: "過低", ko: "부족", uk: "замало"),
    }
}

fn contrast(dc: HDC, r: RECT, c: Rgb, back: Rgb, name: &str, f: &Font) {
    let p = pal();
    let chip = RECT { left: r.left, top: r.top + px(2), right: r.left + px(40), bottom: r.bottom - px(2) };
    draw::round(dc, &chip, if style::style().square() { 0 } else { px(6) }, back.colorref(), Some(p.line));
    draw::text(dc, "Aa", chip, c.colorref(), &Font::new(theme::ui_face(), 9, 700), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    let ratio = colour::ratio(c, back);
    let (left, width) = (chip.right + px(8), r.right - chip.right - px(8));
    // the ratio is never wider than 21.00:1; the two texts share the rest
    let a = left + (width - px(48)) * 54 / 100;
    let b = a + px(48);
    let part = |from, to| RECT { left: from, right: to - px(4), ..r };
    draw::text(dc, name, part(left, a), p.dim, f, ONE);
    draw::text(dc, &colour::ratio_text(ratio), part(a, b), p.text, f, ONE);
    let level = colour::level(ratio);
    draw::text(dc, level_text(level), part(b, r.right + px(4)), if level == Level::Fail { p.dim } else { p.text }, f, ONE);
}

/// The switch "keep running", an owner-drawn button.
pub fn switch(d: &DRAWITEMSTRUCT, on: bool) {
    let p = pal();
    draw::buffered(d.hDC, d.rcItem, |dc, r| {
        draw::fill(dc, &r, p.bg);
        let side = px(16);
        let top = (r.top + r.bottom - side) / 2;
        let bx = RECT { left: r.left + px(2), top, right: r.left + px(2) + side, bottom: top + side };
        let focus = d.itemState & ODS_FOCUS != 0;
        let (back, border) = if on { (p.accent, p.accent) } else { (p.bg, if focus { p.accent } else { p.dim }) };
        draw::round(dc, &bx, if style::style().square() { 0 } else { px(5) }, back, Some(border));
        let f = Font::new(theme::ui_face(), 9, 400);
        if on {
            draw::text(dc, "✓", bx, draw::on(p.accent), &f, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        let label = RECT { left: bx.right + px(8), right: r.right - px(4), ..r };
        let label_text = text(d.hwndItem);
        draw::text(dc, &label_text, label, p.text, &f, ONE);
        if focus {
            let under = RECT { left: label.left, top: r.bottom - px(3), right: (label.left + draw::width(dc, &label_text, &f)).min(label.right), bottom: r.bottom - px(2) };
            draw::fill(dc, &under, p.accent);
        }
    });
}

/// The name of a colour for the status line.
pub fn describe(c: Rgb) -> String {
    let (name, exact) = nearest(c);
    format!("{}  {}{name}", Format::Hex.text(c), if exact { "" } else { "≈ " })
}
