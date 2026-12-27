//! Draws the window: the list of pages on the left, the apps or a topic on the right. Notes where things can be clicked.
use crate::{apps::{self, APPS, GROUPS}, page::{self, Box4}, texts::{self, Line}, wnd::{Hit, State}};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::pal;
use winrust_gui::{anim::mix, draw::{self, Font}, gui::*, theme::ui_face};

const SIDE: i32 = 232;
pub const ICON: i32 = 40;
const WRAP: u32 = DT_LEFT | DT_WORDBREAK;
const LINE: u32 = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;

struct Fonts {
    title: Font,
    head: Font,
    bold: Font,
    text: Font,
}

fn rect(b: Box4) -> RECT {
    RECT { left: b.x, top: b.y, right: b.x + b.w, bottom: b.y + b.h }
}

pub fn all(dc: HDC, r: RECT, s: &mut State) {
    let face = ui_face();
    let f = Fonts { title: Font::new(face, 19, 600), head: Font::new(face, 12, 600), bold: Font::new(face, 10, 600), text: Font::new(face, 10, 400) };
    draw::fill(dc, &r, pal().bg);
    s.hits.clear();
    let left = px(SIDE);
    let width = (r.right - left - px(56)).max(px(120));
    let clip = unsafe { SaveDC(dc) };
    unsafe { IntersectClipRect(dc, left, 0, r.right, r.bottom) };
    let from = Box4 { x: left + px(28), y: px(26) - s.scroll, w: width, h: r.bottom };
    let end = if s.page == 0 { tiles(dc, from, s, &f) } else { topic(dc, from, s, &f) };
    unsafe { RestoreDC(dc, clip) };
    s.height = end + s.scroll + px(24);
    if let Some((top, high)) = page::thumb(s.scroll, s.height, r.bottom, px(40)) {
        let b = RECT { left: r.right - px(9), top: top + px(2), right: r.right - px(3), bottom: top + high - px(2) };
        draw::round(dc, &b, px(6), mix(pal().bg, pal().text, 0.3), None);
    }
    side(dc, r.bottom, s, &f);
}

fn side(dc: HDC, bottom: i32, s: &mut State, f: &Fonts) {
    let p = pal();
    let back = mix(p.bg, p.text, 0.03);
    draw::fill(dc, &RECT { left: 0, top: 0, right: px(SIDE), bottom }, back);
    draw::icon(dc, px(18), px(18), px(28));
    draw::text(dc, s.texts.word("title"), RECT { left: px(56), top: px(18), right: px(SIDE - 10), bottom: px(46) }, p.text, &f.head, LINE);
    // in a low window the rows move closer together
    let rows = s.texts.topics.len() as i32 + 1;
    let high = ((bottom - px(100)) / rows.max(1)).clamp(px(22), px(34));
    let mut y = px(60);
    for i in 0..rows as usize {
        let (title, there) = match i.checked_sub(1).map(|i| &s.texts.topics[i]) {
            Some(t) => (t.title, apps::has(t.id)),
            None => (s.texts.word("apps"), true),
        };
        let (b, hit) = (Box4 { x: px(10), y, w: px(SIDE - 20), h: high - px(2) }, Hit::Page(i));
        if s.page == i || s.hot == Some(hit) {
            draw::round(dc, &rect(b), px(8), mix(back, p.text, if s.page == i { 0.13 } else { 0.06 }), None);
        }
        if s.page == i {
            draw::round(dc, &RECT { left: b.x, top: b.y + b.h / 4, right: b.x + px(3), bottom: b.y + b.h * 3 / 4 }, px(3), p.accent, None);
        }
        let colour = if there { p.text } else { p.dim };
        draw::text(dc, title, RECT { left: b.x + px(12), right: b.x + b.w - px(6), ..rect(b) }, colour, if s.page == i { &f.bold } else { &f.text }, LINE);
        s.hits.push((b, hit));
        y += high;
        if i == 0 {
            y += px(8);
            draw::text(dc, s.texts.word("manual"), RECT { left: px(22), top: y, right: px(SIDE - 10), bottom: y + px(24) }, p.dim, &f.text, LINE);
            y += px(26);
        }
    }
}

/// The apps. Returns where the page ends in the window.
fn tiles(dc: HDC, at: Box4, s: &mut State, f: &Fonts) -> i32 {
    let p = pal();
    let missing = s.installed.iter().filter(|i| !**i).count();
    let mut sizes: Vec<usize> = GROUPS.iter().map(|g| APPS.iter().zip(&s.installed).filter(|(a, there)| a.group == *g && **there).count()).collect();
    sizes.push(missing);
    let (heads, boxes, high) = page::tiles(&sizes, at.w, px(230), px(78), px(10), px(38));
    for (i, y) in heads.iter().enumerate().filter_map(|(i, y)| Some((i, (*y)?))) {
        let word = s.texts.word(GROUPS.get(i).copied().unwrap_or("missing"));
        draw::text(dc, word, RECT { left: at.x, top: at.y + y, right: at.x + at.w, bottom: at.y + y + px(28) }, p.text, &f.head, LINE);
    }
    for (n, (b, &i)) in boxes.iter().zip(&s.order).enumerate() {
        let b = Box4 { x: b.x + at.x, y: b.y + at.y, ..*b };
        let (app, there) = (&APPS[i], s.installed[i]);
        let (hot, chosen) = (s.hot == Some(Hit::Open(app.id)), s.tile == Some(n));
        draw::round(dc, &rect(b), px(12), if hot { mix(p.bg, p.text, 0.12) } else { draw::card() }, chosen.then_some(p.accent));
        let (name, what) = s.texts.app(app.id);
        let icon = s.icons.get(i).copied().unwrap_or(std::ptr::null_mut());
        let (x, size) = (b.x + px(14), px(ICON));
        if !icon.is_null() {
            unsafe { DrawIconEx(dc, x, b.y + (b.h - size) / 2, icon, size, size, 0, std::ptr::null_mut(), DI_NORMAL) };
        } else {
            let c = RECT { left: x, top: b.y + (b.h - size) / 2, right: x + size, bottom: b.y + (b.h + size) / 2 };
            draw::round(dc, &c, px(10), mix(p.bg, p.text, 0.1), None);
            let first: String = name.chars().take(1).collect();
            draw::text(dc, &first, c, p.dim, &f.head, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        let t = RECT { left: x + size + px(12), top: b.y + px(9), right: b.x + b.w - px(10), bottom: b.y + px(29) };
        draw::text(dc, name, t, if there { p.text } else { p.dim }, &f.bold, LINE);
        draw::text(dc, what, RECT { top: b.y + px(31), bottom: b.y + b.h - px(6), ..t }, p.dim, &f.text, WRAP | DT_END_ELLIPSIS);
        s.hits.push((b, Hit::Open(app.id)));
    }
    s.tiles = boxes.into_iter().map(|b| Box4 { y: b.y + px(26), ..b }).collect();
    let mut end = at.y + high;
    if missing > 0 {
        end = button(dc, Box4 { y: end, ..at }, s, "install", s.texts.word("install"), f);
    }
    end
}

/// A button; returns its lower edge.
fn button(dc: HDC, at: Box4, s: &mut State, id: &'static str, label: &str, f: &Fonts) -> i32 {
    if !apps::can(id) {
        return at.y;
    }
    let p = pal();
    let b = Box4 { w: (draw::width(dc, label, &f.bold) + px(36)).min(at.w), h: px(34), ..at };
    let back = if s.hot == Some(Hit::Open(id)) { mix(p.accent, p.text, 0.15) } else { p.accent };
    draw::round(dc, &rect(b), px(10), back, None);
    draw::text(dc, label, rect(b), draw::on(back), &f.bold, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    s.hits.push((b, Hit::Open(id)));
    b.y + b.h
}

/// One text, wrapped; returns its lower edge.
fn block(dc: HDC, words: &str, x: i32, y: i32, w: i32, colour: u32, f: &Font) -> i32 {
    let h = draw::height(dc, words, w, f, WRAP);
    draw::text(dc, words, RECT { left: x, top: y, right: x + w, bottom: y + h }, colour, f, WRAP);
    y + h
}

/// The key combination as it is set on this PC.
fn shortcut(id: &str) -> Option<String> {
    use winrust_common::shortcuts as sc;
    sc::ALL.iter().find(|a| a.id() == id).map(|a| sc::get(*a).display())
}

/// A topic. Returns where the page ends in the window.
fn topic(dc: HDC, at: Box4, s: &mut State, f: &Fonts) -> i32 {
    let p = pal();
    let Some(t) = s.texts.topics.get(s.page - 1) else { return at.y };
    let (id, title, lines) = (t.id, t.title, t.lines.clone());
    let w = at.w.min(px(760)); // longer lines are hard to read
    let mut y = block(dc, title, at.x, at.y, w, p.text, &f.title) + px(12);
    if !apps::has(id) {
        let words = s.texts.word("absent");
        let h = draw::height(dc, words, w - px(28), &f.text, WRAP) + px(18);
        draw::round(dc, &rect(Box4 { x: at.x, y, w, h }), px(10), mix(p.bg, p.accent, 0.18), None);
        block(dc, words, at.x + px(14), y + px(9), w - px(28), p.text, &f.text);
        y += h + px(12);
    }
    let keys = (w * 2 / 5).min(px(230));
    for l in lines {
        y = match l {
            Line::Head(h) => block(dc, h, at.x, y + px(10), w, p.text, &f.head) + px(6),
            Line::Text(t) => block(dc, &texts::fill(t, shortcut), at.x, y, w, p.text, &f.text) + px(8),
            Line::Point(t) => {
                let dot = Box4 { x: at.x + px(4), y: y + px(7), w: px(5), h: px(5) };
                draw::round(dc, &rect(dot), px(5), p.accent, None);
                block(dc, &texts::fill(t, shortcut), at.x + px(20), y, w - px(20), p.text, &f.text) + px(6)
            }
            Line::Keys(k, what) => {
                let k = texts::fill(k, shortcut);
                let (inner, pad) = (keys - px(20), px(6));
                let h = draw::height(dc, &k, inner, &f.bold, WRAP).max(draw::height(dc, what, w - keys - px(14), &f.text, WRAP));
                draw::round(dc, &rect(Box4 { x: at.x, y, w: keys, h: h + 2 * pad }), px(8), draw::card(), None);
                block(dc, &k, at.x + px(10), y + pad, inner, p.text, &f.bold);
                block(dc, what, at.x + keys + px(14), y + pad, w - keys - px(14), p.text, &f.text);
                y + h + 2 * pad + px(4)
            }
            Line::Button(id, label) => button(dc, Box4 { y: y + px(10), w, ..at }, s, id, label, f) + px(8),
        };
    }
    y
}
