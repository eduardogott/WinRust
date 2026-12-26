//! The bar with the tools, the size, the two colours and the palette, and the status line: painted by hand.
use super::canvas::Canvas;
use super::state::{App, Parts, with};
use super::tools::{TOOLS, Tool};
use crate::{anim::mix, draw::{self, Font}, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{style::pal, t, tf};

/// Heights: the row of the menus, one row of tools, the status line.
pub const ROW: i32 = 34;
const LINE: i32 = 40;
pub const STATUS: i32 = 28;

pub const PALETTE: [u32; 20] = [
    0xFF00_0000, 0xFF7F_7F7F, 0xFF88_0015, 0xFFED_1C24, 0xFFFF_7F27, 0xFFFF_F200, 0xFF22_B14C, 0xFF00_A2E8, 0xFF3F_48CC, 0xFFA3_49A4,
    0xFFFF_FFFF, 0xFFC3_C3C3, 0xFFB9_7A57, 0xFFFF_AEC9, 0xFFFF_C90E, 0xFFEF_E4B0, 0xFFB5_E61D, 0xFF99_D9EA, 0xFF70_92BE, 0xFFC8_BFE7,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit { Tool(usize), Size, Option, Colour(usize), Palette(usize), More }

/// Places boxes one after the other and starts a new line where the width ends. Returns their corners and the lines.
fn flow(widths: &[i32], width: i32, edge: i32, gap: i32) -> (Vec<(i32, i32)>, i32) {
    let (mut x, mut line, mut out) = (edge, 0, Vec::new());
    for w in widths {
        if x > edge && x + w + edge > width {
            x = edge;
            line += 1;
        }
        out.push((x, line));
        x += w + gap;
    }
    (out, line + 1)
}

/// The groups: tools, size, option, the two colours, palette.
fn groups() -> [i32; 5] {
    [TOOLS.len() as i32 * px(34), px(72), px(150), px(44), px(10 * 18 + 30)]
}

/// The lower edge of the bar in a window this wide.
pub fn height(width: i32) -> i32 {
    px(ROW) + flow(&groups(), width, px(8), px(10)).1 * px(LINE)
}

pub fn places(width: i32) -> Vec<(Hit, RECT)> {
    let at: Vec<(i32, i32)> = flow(&groups(), width, px(8), px(10)).0.into_iter().map(|(x, l)| (x, px(ROW) + l * px(LINE))).collect();
    let rect = |(x, y): (i32, i32), dx: i32, dy: i32, w: i32, h: i32| RECT { left: x + px(dx), top: y + px(dy), right: x + px(dx) + px(w), bottom: y + px(dy) + px(h) };
    let mut v: Vec<(Hit, RECT)> = (0..TOOLS.len()).map(|i| (Hit::Tool(i), rect((at[0].0 + i as i32 * px(34), at[0].1), 0, 4, 32, 32))).collect();
    v.push((Hit::Size, rect(at[1], 0, 5, 72, 30)));
    v.push((Hit::Option, rect(at[2], 0, 5, 150, 30)));
    // the first colour lies over the second one: it is asked first
    v.push((Hit::Colour(0), rect(at[3], 2, 3, 24, 24)));
    v.push((Hit::Colour(1), rect(at[3], 14, 13, 24, 24)));
    v.extend((0..PALETTE.len()).map(|i| (Hit::Palette(i), rect((at[4].0 + (i as i32 % 10) * px(18), at[4].1 + (i as i32 / 10) * px(18)), 0, 2, 17, 17))));
    v.push((Hit::More, rect((at[4].0 + px(184), at[4].1), 0, 6, 28, 28)));
    v
}

pub fn hit(width: i32, p: (i32, i32)) -> Option<Hit> {
    places(width).into_iter().find(|(_, r)| draw::inside(r, p)).map(|(h, _)| h)
}

/// A colour of the picture as GDI wants it.
pub fn gdi(c: u32) -> u32 {
    (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF
}

pub fn from_gdi(c: u32) -> u32 {
    gdi(c) | 0xFF00_0000
}

/// The text of the button that depends on the tool.
pub fn option_text(a: &App) -> String {
    match a.tool {
        Tool::Fill => tf!("Допуск {}%", "Tolerance {}%", ja: "許容値 {}%", pt: "Tolerância {}%", zh: "容差 {}%", es: "Tolerancia {}%", de: "Toleranz {} %", fr: "Tolérance {} %", tr: "Tolerans %{}", tw: "容許度 {}%", uk: "Допуск {}%", ko: "허용치 {}%", a.tolerance),
        Tool::Text => {
            let f = super::text::font(a.font);
            format!("{} {}", from_w(&f.lfFaceName), f.lfHeight.abs() * 72 / 96)
        }
        t if t.closed() => part_name(a.parts).into(),
        _ => String::new(),
    }
}

pub fn part_name(p: Parts) -> &'static str {
    match p {
        Parts::Outline => t!("Контур", "Outline", ja: "輪郭", pt: "Contorno", zh: "轮廓", es: "Contorno", de: "Umriss", fr: "Contour", tr: "Dış çizgi", tw: "外框", uk: "Контур", ko: "윤곽선"),
        Parts::Inside => t!("Заливка", "Filled", ja: "塗りつぶし", pt: "Preenchido", zh: "填充", es: "Relleno", de: "Gefüllt", fr: "Rempli", tr: "Dolu", tw: "填滿", uk: "Заливка", ko: "채움"),
        Parts::Both => t!("Контур и заливка", "Outline and fill", ja: "輪郭と塗りつぶし", pt: "Contorno e preenchimento", zh: "轮廓和填充", es: "Contorno y relleno", de: "Umriss und Füllung", fr: "Contour et remplissage", tr: "Dış çizgi ve dolgu", tw: "外框和填滿", uk: "Контур і заливка", ko: "윤곽선과 채우기"),
    }
}

/// Said in the status line while the mouse is over a part of the bar.
fn tip(h: Hit) -> String {
    match h {
        Hit::Tool(i) => format!("{}  ({})", TOOLS[i].0.name(), TOOLS[i].1 as char),
        Hit::Size => t!("Толщина  ([ и ])", "Size  ([ and ])", ja: "太さ  ([ と ])", pt: "Espessura  ([ e ])", zh: "粗细  ([ 和 ])", es: "Grosor  ([ y ])", de: "Stärke  ([ und ])", fr: "Épaisseur  ([ et ])", tr: "Kalınlık  ([ ve ])", tw: "粗細  ([ 和 ])", uk: "Товщина  ([ і ])", ko: "굵기  ([ 와 ])").into(),
        Hit::Option => String::new(),
        Hit::Colour(0) => t!("Цвет левой кнопки мыши", "Colour of the left mouse button", ja: "マウスの左ボタンの色", pt: "Cor do botão esquerdo do mouse", zh: "鼠标左键的颜色", es: "Color del botón izquierdo del ratón", de: "Farbe der linken Maustaste", fr: "Couleur du bouton gauche de la souris", tr: "Sol fare düğmesinin rengi", tw: "滑鼠左鍵的色彩", uk: "Колір лівої кнопки миші", ko: "마우스 왼쪽 단추의 색").into(),
        Hit::Colour(_) => t!("Цвет правой кнопки мыши и фона", "Colour of the right mouse button and the background", ja: "マウスの右ボタンと背景の色", pt: "Cor do botão direito do mouse e do fundo", zh: "鼠标右键和背景的颜色", es: "Color del botón derecho del ratón y del fondo", de: "Farbe der rechten Maustaste und des Hintergrunds", fr: "Couleur du bouton droit de la souris et du fond", tr: "Sağ fare düğmesinin ve arka planın rengi", tw: "滑鼠右鍵和背景的色彩", uk: "Колір правої кнопки миші й тла", ko: "마우스 오른쪽 단추와 배경의 색").into(),
        Hit::Palette(_) => t!("Левая кнопка: основной цвет, правая: второй", "Left button: main colour, right button: second colour", ja: "左ボタン: メインの色、右ボタン: 2 番目の色", pt: "Botão esquerdo: cor principal; direito: segunda cor", zh: "左键：主颜色，右键：第二种颜色", es: "Botón izquierdo: color principal; derecho: segundo color", de: "Linke Taste: Hauptfarbe, rechte Taste: zweite Farbe", fr: "Bouton gauche : couleur principale, droit : seconde couleur", tr: "Sol düğme: ana renk, sağ düğme: ikinci renk", tw: "左鍵：主要色彩，右鍵：第二種色彩", uk: "Ліва кнопка: основний колір, права: другий", ko: "왼쪽 단추: 기본 색, 오른쪽 단추: 두 번째 색").into(),
        Hit::More => t!("Изменить цвета", "Edit colours", ja: "色の編集", pt: "Editar cores", zh: "编辑颜色", es: "Editar colores", de: "Farben bearbeiten", fr: "Modifier les couleurs", tr: "Renkleri düzenle", tw: "編輯色彩", uk: "Змінити кольори", ko: "색 편집").into(),
    }
}

/// (position or hint, selection, size of the picture, zoom)
fn status_parts(a: &App) -> [String; 4] {
    let s = a.sel.area();
    let first = match (a.hot, a.mouse) {
        (Some(h), _) => tip(h),
        (_, Some((x, y))) => format!("{x}, {y}"),
        _ => String::new(),
    };
    let chosen = if s.is_empty() { String::new() } else { format!("{} × {}", s.w, s.h) };
    [first, chosen, format!("{} × {}", a.canvas.w, a.canvas.h), format!("{}%", a.view.zoom)]
}

/// Puts pixels on the screen one to one.
pub fn show(dc: HDC, x: i32, y: i32, w: i32, h: i32, px: &[u32]) {
    if w <= 0 || h <= 0 || px.len() < w as usize * h as usize {
        return;
    }
    let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..bi.bmiHeader };
    unsafe { StretchDIBits(dc, x, y, w, h, 0, 0, w, h, px.as_ptr().cast(), &bi, DIB_RGB_COLORS, SRCCOPY) };
}

fn icon(t: Tool, side: i32, back: u32) -> Option<Canvas> {
    let p = pal();
    t.icon(side, from_gdi(back), from_gdi(p.text), from_gdi(p.accent))
}

pub fn paint(h: HWND) {
    let Some((tool, size, option, colours, hot, status)) = with(|a| (a.tool, a.size(), option_text(a), a.colours, a.hot, status_parts(a))) else { return };
    draw::paint(h, |dc, r| {
        let p = pal();
        draw::fill(dc, &r, p.bg);
        let bottom = height(r.right);
        draw::fill(dc, &RECT { top: bottom - 1, bottom, ..r }, p.line);
        let f = Font::new(theme::ui_face(), 9, 400);
        let one = DT_SINGLELINE | DT_VCENTER;
        for (what, b) in places(r.right) {
            if unsafe { RectVisible(dc, &b) } == 0 {
                continue;
            }
            let over = hot == Some(what);
            let border = |b: &RECT, colour: u32| {
                draw::fill(dc, b, if over { p.accent } else { p.line });
                draw::fill(dc, &RECT { left: b.left + 1, top: b.top + 1, right: b.right - 1, bottom: b.bottom - 1 }, colour);
            };
            match what {
                Hit::Tool(i) => {
                    let on = TOOLS[i].0 == tool;
                    let back = if on { mix(p.bg, p.accent, 0.28) } else if over { p.hover } else { p.bg };
                    draw::fill(dc, &b, back);
                    if on {
                        draw::fill(dc, &RECT { top: b.bottom - px(2), ..b }, p.accent);
                    }
                    let side = px(20);
                    if let Some(c) = icon(TOOLS[i].0, side, back) {
                        show(dc, b.left + (b.right - b.left - side) / 2, b.top + (b.bottom - b.top - side) / 2, side, side, &c.px);
                    }
                }
                Hit::Size | Hit::Option => {
                    let text = if what == Hit::Size { if tool.sized() { format!("{size} px") } else { String::new() } } else { option.clone() };
                    if text.is_empty() {
                        continue;
                    }
                    border(&b, if over { p.hover } else { p.bg });
                    draw::text(dc, &text, RECT { left: b.left + px(8), right: b.right - px(20), ..b }, p.text, &f, DT_LEFT | DT_END_ELLIPSIS | one);
                    draw::glyph(dc, "\u{E70D}", RECT { left: b.right - px(20), ..b }, p.dim, 7);
                }
                Hit::Colour(_) => {} // below: the second one first
                Hit::Palette(i) => border(&b, gdi(PALETTE[i])),
                Hit::More => {
                    border(&b, if over { p.hover } else { p.bg });
                    draw::text(dc, "+", b, p.text, &f, DT_CENTER | one);
                }
            }
        }
        for i in [1, 0] {
            let Some((_, b)) = places(r.right).into_iter().find(|(w, _)| *w == Hit::Colour(i)) else { continue };
            draw::fill(dc, &b, if hot == Some(Hit::Colour(i)) { p.accent } else { p.text });
            let inner = |by: i32| RECT { left: b.left + by, top: b.top + by, right: b.right - by, bottom: b.bottom - by };
            draw::fill(dc, &inner(1), p.bg);
            draw::fill(dc, &inner(px(2)), gdi(colours[i]));
        }
        let s = RECT { top: r.bottom - px(STATUS), ..r };
        draw::fill(dc, &RECT { bottom: s.top + 1, ..s }, p.line);
        let [first, chosen, whole, zoom] = status;
        let mut right = s.right - px(16);
        for part in [zoom, whole, chosen].iter().filter(|s| !s.is_empty()) {
            let w = draw::width(dc, part, &f) + px(2);
            draw::text(dc, part, RECT { left: right - w, right, ..s }, p.dim, &f, DT_RIGHT | one);
            right -= w + px(28);
        }
        draw::text(dc, &first, RECT { left: px(16), right, ..s }, p.dim, &f, DT_LEFT | DT_END_ELLIPSIS | one);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_breaks_into_lines_in_a_narrow_window() {
        assert_eq!(flow(&[50, 20, 30], 200, 5, 10), (vec![(5, 0), (65, 0), (95, 0)], 1));
        assert_eq!(flow(&[50, 20, 30], 100, 5, 10), (vec![(5, 0), (65, 0), (5, 1)], 2));
        assert_eq!(flow(&[50, 20], 10, 5, 10), (vec![(5, 0), (5, 1)], 2), "wider than the window: alone on its line");
    }

    #[test]
    fn colours_there_and_back() {
        assert_eq!((gdi(0xFF11_2233), from_gdi(0x0033_2211)), (0x0033_2211, 0xFF11_2233));
        assert!(PALETTE.iter().all(|c| from_gdi(gdi(*c)) == *c));
    }
}
