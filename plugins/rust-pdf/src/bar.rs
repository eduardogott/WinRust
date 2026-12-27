//! The bar with what is needed most and the status line: painted by hand.
use crate::marks::{COLOURS, Tool};
use crate::state::*;
use crate::texts::{self, *};
use crate::{commands, paint, search};
use winrust_common::{style::pal, t};
use winrust_gui::{anim::mix, draw::{self, Font}, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;

/// Heights: the row of the menus and the search, the row of the buttons, the status line.
pub const ROW: i32 = 34;
const LINE: i32 = 40;
pub const STATUS: i32 = 28;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Part { Do(usize, &'static str), Zoom, Page, Colour(usize), Gap }

const PARTS: [Part; 32] = [
    Part::Do(OPEN, "\u{E8E5}"), Part::Do(SAVE, "\u{E74E}"), Part::Do(PRINT, "\u{E749}"), Part::Do(SCAN, "\u{E8FE}"), Part::Gap,
    Part::Do(BOARD, "\u{E8A9}"), Part::Do(LEFT, "\u{E7AD}"), Part::Do(TAKE_OUT, "\u{E74D}"), Part::Gap,
    Part::Page, Part::Do(SMALLER, "\u{E71F}"), Part::Zoom, Part::Do(BIGGER, "\u{E8A3}"), Part::Do(WIDE, "\u{E799}"), Part::Do(WHOLE, "\u{E9A6}"), Part::Gap,
    Part::Do(SELECT, "\u{E8B0}"), Part::Do(HAND, "\u{E7C2}"), Part::Do(HIGHLIGHT, "\u{E7E6}"), Part::Do(PEN, "\u{ED63}"), Part::Do(LETTERS, "\u{E8D2}"), Part::Do(BLACK, "\u{E73B}"),
    Part::Colour(0), Part::Colour(1), Part::Colour(2), Part::Colour(3), Part::Colour(4), Part::Colour(5), Part::Gap,
    Part::Do(UNDO, "\u{E7A7}"), Part::Do(REDO, "\u{E7A6}"), Part::Gap,
];

fn width(p: Part) -> i32 {
    match p {
        Part::Do(..) => 32,
        Part::Zoom => 52,
        Part::Page => 84,
        Part::Colour(_) => 20,
        Part::Gap => 12,
    }
}

/// The lines of the bar in a window this wide, in 96 dpi pixels: corner and line of every part.
fn flow(wide: i32) -> (Vec<(i32, i32)>, i32) {
    let (mut x, mut line, mut out) = (8, 0, Vec::new());
    for (i, p) in PARTS.iter().enumerate() {
        // a group stays together
        let group: i32 = PARTS[i..].iter().take_while(|p| **p != Part::Gap).map(|p| width(*p) + 2).sum();
        if (i == 0 || PARTS[i - 1] == Part::Gap) && x > 8 && x + group > wide {
            x = 8;
            line += 1;
        }
        out.push((x, line));
        x += width(*p) + 2;
    }
    (out, line + 1)
}

fn small(v: i32) -> i32 {
    v * 96 / px(96).max(1)
}

/// The lower edge of the bar.
pub fn height(wide: i32) -> i32 {
    px(ROW) + flow(small(wide)).1 * px(LINE)
}

fn places(wide: i32) -> Vec<(usize, RECT)> {
    flow(small(wide)).0.into_iter().enumerate().filter(|(i, _)| PARTS[*i] != Part::Gap).map(|(i, (x, l))| {
        let top = px(ROW) + l * px(LINE) + px(4);
        (i, RECT { left: px(x), top, right: px(x + width(PARTS[i])), bottom: top + px(32) })
    }).collect()
}

fn hit(wide: i32, p: (i32, i32)) -> Option<usize> {
    places(wide).into_iter().find(|(_, r)| draw::inside(r, p)).map(|(i, _)| i)
}

pub fn hover(h: HWND, p: Option<(i32, i32)>) {
    let new = p.and_then(|p| hit(client(h).0, p));
    if with(|a| std::mem::replace(&mut a.hot, new) != new) == Some(true) {
        unsafe { InvalidateRect(h, std::ptr::null(), 0) };
    }
}

pub fn click(h: HWND, p: (i32, i32)) {
    match hit(client(h).0, p).map(|i| PARTS[i]) {
        Some(Part::Do(id, _)) => commands::command(id),
        Some(Part::Zoom) => commands::command(REAL),
        Some(Part::Page) => commands::command(GO),
        Some(Part::Colour(i)) => {
            // the colour is for the tool, and for the mark that is chosen
            with(|a| {
                a.colour = i;
                if let Some((page, n)) = a.held {
                    let m = a.pages()[page].marks[n].clone();
                    let c = if m.kind == pdf_core::mark::Kind::Highlight { COLOURS[i].0 } else { COLOURS[i].1 };
                    if !matches!(m.kind, pdf_core::mark::Kind::Black | pdf_core::mark::Kind::Picture) {
                        a.doc.remark(page, n, Some(pdf_core::Mark { colour: c, ..m }));
                    }
                }
            });
            fresh();
        }
        _ => {}
    }
    unsafe { SetFocus(sheet_h()) };
}

fn tip(p: Part) -> String {
    let named = |id: usize| { let (n, k) = texts::name(id); if k.is_empty() { n.into() } else { format!("{n}  ({k})") } };
    match p {
        Part::Do(id, _) => named(id),
        Part::Zoom => named(REAL),
        Part::Page => named(GO),
        Part::Colour(_) => t!("Цвет маркера, пера и текста", "Colour of highlights, pen and text", ja: "蛍光ペン・ペン・テキストの色", pt: "Cor do marca-texto, da caneta e do texto", zh: "突出显示、画笔和文本的颜色", es: "Color de resaltado, lápiz y texto", de: "Farbe für Hervorhebung, Stift und Text", fr: "Couleur du surligneur, du stylo et du texte", tr: "Vurgu, kalem ve metin rengi", tw: "醒目提示、畫筆和文字的色彩", uk: "Колір маркера, пера й тексту", ko: "강조 표시, 펜, 텍스트 색").into(),
        Part::Gap => String::new(),
    }
}

fn usable(a: &App, id: usize) -> bool {
    let (undo, redo) = a.doc.can();
    match id {
        OPEN | SCAN => true,
        UNDO => undo,
        REDO => redo,
        SAVE => a.doc.changed(),
        TAKE_OUT => !a.meant().is_empty(),
        _ => !a.pages().is_empty(),
    }
}

fn pressed(a: &App, id: usize) -> bool {
    match id {
        BOARD => a.sorting,
        WIDE => a.fit == Fit::Width,
        WHOLE => a.fit == Fit::Page,
        SELECT => a.tool == Tool::Select,
        HAND => a.tool == Tool::Hand,
        HIGHLIGHT => a.tool == Tool::Highlight,
        PEN => a.tool == Tool::Pen,
        LETTERS => a.tool == Tool::Text,
        BLACK => a.tool == Tool::Black,
        _ => false,
    }
}

pub fn paint(h: HWND) {
    draw::paint(h, |dc, r| {
        with(|a| {
            let p = pal();
            let bg = theme::strip();
            draw::fill(dc, &r, bg);
            let f = Font::new(theme::ui_face(), 9, 400);
            let centre = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
            for (i, c) in places(r.right) {
                let on = match PARTS[i] { Part::Do(id, _) => pressed(a, id), _ => false };
                let usable = match PARTS[i] { Part::Do(id, _) => usable(a, id), _ => !a.pages().is_empty() };
                if on || a.hot == Some(i) && usable && !matches!(PARTS[i], Part::Colour(_)) {
                    draw::round(dc, &c, px(5), mix(bg, if on { p.accent } else { p.text }, if on { 0.35 } else { 0.10 }), None);
                }
                let ink = if usable { p.text } else { mix(bg, p.text, 0.35) };
                match PARTS[i] {
                    Part::Do(_, g) => draw::glyph(dc, g, c, ink, 11),
                    Part::Zoom if !a.pages().is_empty() => draw::text(dc, &format!("{:.0}%", a.scale / real() * 100.0), c, ink, &f, centre),
                    Part::Page if !a.pages().is_empty() => draw::text(dc, &format!("{} / {}", a.page() + 1, a.pages().len()), c, ink, &f, centre),
                    Part::Colour(n) => {
                        let side = px(14);
                        let (x, y) = ((c.left + c.right - side) / 2, (c.top + c.bottom - side) / 2);
                        let b = RECT { left: x, top: y, right: x + side, bottom: y + side };
                        let both = COLOURS[n];
                        draw::round(dc, &b, px(7), paint::gdi(if a.tool == Tool::Highlight || a.tool == Tool::Select { both.0 } else { both.1 }), Some(if a.colour == n { p.text } else { p.line }));
                        if a.colour == n {
                            draw::fill(dc, &RECT { left: b.left, right: b.right, top: b.bottom + px(3), bottom: b.bottom + px(5) }, p.accent);
                        }
                    }
                    _ => {}
                }
            }
            let line = RECT { top: r.bottom - px(STATUS), left: px(12), right: r.right - px(12), bottom: r.bottom };
            draw::fill(dc, &RECT { left: 0, right: r.right, bottom: line.top + 1, ..line }, p.line);
            let found = search::state(a);
            let wide = if found.is_empty() { 0 } else { draw::width(dc, &found, &f) + px(16) };
            draw::text(dc, &found, line, p.text, &f, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            let said = match a.hot {
                Some(i) => tip(PARTS[i]),
                None if !a.notice.is_empty() => a.notice.clone(),
                None => a.over.clone(),
            };
            draw::text(dc, &said, RECT { right: line.right - wide, ..line }, p.dim, &f, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_stay_together_in_a_narrow_window() {
        assert_eq!(flow(2000).1, 1);
        let (at, lines) = flow(480);
        assert!(lines > 1);
        for (i, w) in PARTS.windows(2).enumerate() {
            if w[0] != Part::Gap && w[1] != Part::Gap {
                assert_eq!(at[i].1, at[i + 1].1);
            }
        }
        assert!(at.iter().zip(PARTS).all(|(a, p)| p == Part::Gap || a.0 + width(p) <= 480));
    }
}
