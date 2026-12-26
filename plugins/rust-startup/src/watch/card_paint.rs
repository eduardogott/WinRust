//! The note's size and its picture.
use crate::entry::Entry;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{style::pal, t, tf};
use winrust_gui::{anim, draw::{self, Font}, gui::*, theme};

pub const WIDTH: i32 = 380;
const PAD: i32 = 18;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hot {
    None,
    Close,
    Off,
    Show,
    Card,
}

pub struct Look {
    pub title: String,
    pub body: String,
    pub icon: isize,
    /// "Turn off" is offered; `admin` puts the shield in front of it.
    pub off: bool,
    pub admin: bool,
    pub show: bool,
}

#[derive(Clone, Copy)]
pub struct Geo {
    pub close: RECT,
    title: RECT,
    body: RECT,
    pub off: RECT,
    pub show: RECT,
    pub height: i32,
}

fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.into() } else { s.chars().take(max).chain(['…']).collect() }
}

pub fn describe(entries: &[Entry]) -> Look {
    let off = entries.iter().any(|e| e.item.source.switchable() && !e.locked);
    let admin = entries.iter().any(|e| e.item.source.needs_admin());
    let names: Vec<String> = entries.iter().map(|e| short(&e.title, 60)).collect();
    let (title, body) = match entries {
        [e] if e.item.source.unusual() => (
            tf!("«{}» добавлено в необычное место", "\"{}\" was added in an unusual place", pt: "\"{}\" foi adicionado em um local incomum", es: "«{}» se añadió en un lugar inusual", de: "„{}“ wurde an einem ungewöhnlichen Ort eingetragen", fr: "« {} » a été ajouté à un emplacement inhabituel", tw: "「{}」已新增至不尋常的位置", uk: "«{}» додано в незвичне місце", names[0]),
            format!("{}\n{}", e.item.source_label(), short(&e.command, 160)),
        ),
        [e] => (
            tf!("«{}» теперь запускается вместе с Windows", "\"{}\" will now start with Windows", pt: "\"{}\" agora iniciará com o Windows", es: "«{}» se iniciará ahora con Windows", de: "„{}“ startet jetzt mit Windows", fr: "« {} » démarrera désormais avec Windows", tw: "「{}」現在會隨 Windows 啟動", uk: "«{}» тепер запускається разом із Windows", names[0]),
            short(&e.command, 160),
        ),
        _ => (
            tf!("Новых программ в автозапуске: {}", "New programs that start with Windows: {}", pt: "Novos programas que iniciam com o Windows: {}", es: "Programas nuevos que se inician con Windows: {}", de: "Neue Programme, die mit Windows starten: {}", fr: "Nouveaux programmes qui démarrent avec Windows : {}", tw: "隨 Windows 啟動的新程式：{}", uk: "Нових програм в автозапуску: {}", entries.len()),
            short(&names.join(", "), 200),
        ),
    };
    let icon = entries[0].file().map_or(0, |f| crate::entry::info::about(f).large);
    Look { title, body, icon, off, admin, show: true }
}

fn fonts() -> (Font, Font, Font) {
    let face = theme::ui_face();
    (Font::new(face, 11, 600), Font::new(face, 9, 400), Font::new(face, 10, 600))
}

pub fn geometry(l: &Look) -> Geo {
    let (cx, pad) = (px(WIDTH), px(PAD));
    let (tf, bf, _) = fonts();
    let left = if l.icon != 0 { pad + px(44) } else { pad };
    let dc = unsafe { GetDC(std::ptr::null_mut()) };
    let line = draw::height(dc, "Ag", cx, &tf, DT_SINGLELINE);
    let th = draw::height(dc, &l.title, cx - left - pad, &tf, DT_WORDBREAK).min(line * 3);
    let bh = if l.body.is_empty() { 0 } else { draw::height(dc, &l.body, cx - left - pad, &bf, DT_WORDBREAK | DT_EDITCONTROL).min(px(76)) };
    unsafe { ReleaseDC(std::ptr::null_mut(), dc) };
    let close = RECT { left: cx - px(42), top: px(8), right: cx - px(8), bottom: px(40) };
    let title = RECT { left, top: px(46), right: cx - pad, bottom: px(46) + th };
    let body = RECT { left, top: title.bottom + px(4), right: cx - pad, bottom: title.bottom + px(4) + bh };
    let mut bottom = body.bottom.max(if l.icon != 0 { px(46 + 32) } else { 0 }) + px(14);
    let (mut off, mut show) = (RECT::default(), RECT::default());
    if l.off || l.show {
        let row = RECT { left: pad, top: bottom, right: cx - pad, bottom: bottom + px(34) };
        let middle = cx / 2;
        (off, show) = match (l.off, l.show) {
            (true, true) => (RECT { right: middle - px(4), ..row }, RECT { left: middle + px(4), ..row }),
            (true, false) => (row, show),
            _ => (off, row),
        };
        bottom = row.bottom + px(16);
    }
    Geo { close, title, body, off, show, height: bottom + px(3) }
}

pub fn hit(g: &Geo, at: (i32, i32)) -> Hot {
    [(g.close, Hot::Close), (g.off, Hot::Off), (g.show, Hot::Show)].into_iter().find(|(r, _)| draw::inside(r, at)).map_or(Hot::Card, |x| x.1)
}

/// `left`: the part of the time that remains. `busy`: the change is being made.
pub fn paint(dc: HDC, r: RECT, l: &Look, g: &Geo, hot: Hot, left: f32, busy: bool, rounded: bool) {
    let p = pal();
    let (tf, bf, sf) = fonts();
    let back = draw::card();
    draw::fill(dc, &r, back);
    if !rounded {
        for edge in [RECT { right: r.left + 1, ..r }, RECT { left: r.right - 1, ..r }, RECT { bottom: r.top + 1, ..r }] {
            draw::fill(dc, &edge, p.line);
        }
    }
    draw::icon(dc, px(PAD), px(16), px(16));
    let head = RECT { left: px(42), top: px(12), right: g.close.left, bottom: px(36) };
    draw::text(dc, winrust_common::install::component_label("rust-startup"), head, p.dim, &bf, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    if hot == Hot::Close {
        draw::round(dc, &g.close, px(10), anim::mix(back, p.text, 0.1), None);
    }
    draw::glyph(dc, "\u{E8BB}", g.close, p.dim, 8);
    if l.icon != 0 {
        unsafe { DrawIconEx(dc, px(PAD), g.title.top, l.icon as HICON, px(32), px(32), 0, std::ptr::null_mut(), DI_NORMAL) };
    }
    draw::text(dc, &l.title, g.title, p.text, &tf, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);
    draw::text(dc, &l.body, g.body, anim::mix(p.text, back, 0.25), &bf, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
    if l.off {
        let ink = draw::on(p.accent);
        let fill = if busy { anim::mix(back, p.accent, 0.4) } else if hot == Hot::Off { anim::mix(p.accent, ink, 0.14) } else { p.accent };
        draw::round(dc, &g.off, px(10), fill, None);
        let label = if busy { t!("Отключаем…", "Turning off…", pt: "Desativando…", es: "Desactivando…", de: "Wird ausgeschaltet …", fr: "Désactivation…", tw: "正在關閉…", uk: "Вимикаємо…") } else { t!("Отключить", "Turn off", pt: "Desativar", es: "Desactivar", de: "Ausschalten", fr: "Désactiver", tw: "關閉", uk: "Вимкнути") };
        if l.admin {
            let wide = draw::width(dc, label, &sf);
            let x = (g.off.left + g.off.right - wide - px(22)) / 2;
            draw::glyph(dc, "\u{E83D}", RECT { left: x, right: x + px(16), ..g.off }, ink, 9);
            draw::text(dc, label, RECT { left: x + px(22), ..g.off }, ink, &sf, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        } else {
            draw::text(dc, label, g.off, ink, &sf, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }
    }
    if l.show {
        draw::round(dc, &g.show, px(10), if hot == Hot::Show { anim::mix(back, p.text, 0.12) } else { back }, Some(p.line));
        draw::text(dc, t!("Показать", "Show", pt: "Mostrar", es: "Mostrar", de: "Anzeigen", fr: "Afficher", tw: "顯示", uk: "Показати"), g.show, p.text, &sf, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
    let bar = RECT { top: r.bottom - px(3), ..r };
    draw::fill(dc, &bar, anim::mix(back, p.accent, 0.18));
    draw::fill(dc, &RECT { right: r.left + ((r.right - r.left) as f32 * left) as i32, ..bar }, p.accent);
}
