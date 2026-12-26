//! The on-screen buttons (#1743): previous, rotate, next and what the picture has besides. They come up over the bottom of the picture when the mouse moves
//! and go again once it rests elsewhere. Each does what its key does.
use crate::{APP, App, edit, keys::KeyAction, stage, wide, wndproc::run};
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{shortcuts::{self, Action}, style::{icon_face, mix, pal, style}, t};

const WM_MOUSELEAVE: u32 = 0x02A3;
const TIMER_HIDE: usize = 2;
const HIDE_MS: u32 = 2000;
const OPACITY: u8 = 235;

struct Button { does: KeyAction, key: Option<Action>, glyph: &'static str, on: bool }

/// What the buttons depend on.
#[derive(Clone, Copy, Default)]
struct Now { idx: usize, count: usize, picture: bool, page: u32, pages: u32, playing: Option<bool> }

impl Now {
    fn of(a: &App) -> Now {
        Now { idx: a.idx, count: a.files.len(), picture: a.img.is_some(), page: a.page, pages: a.pages, playing: a.player.as_ref().map(|p| p.playing()) }
    }
}

/// From left to right; one with nothing to do is greyed out. The glyphs are in Segoe Fluent Icons and Segoe MDL2 Assets.
/// `all` = false leaves those for a narrow window.
fn buttons(n: Now, all: bool) -> Vec<Button> {
    let b = |does, key: Action, glyph, on| Button { does, key: Some(key), glyph, on };
    let mut v = vec![b(KeyAction::Prev, Action::PhotoPrev, "\u{E76B}", n.idx > 0)];
    if all && n.pages > 1 {
        v.push(b(KeyAction::Page(false), Action::PhotoPrevPage, "\u{E70E}", n.page > 0));
        v.push(b(KeyAction::Page(true), Action::PhotoNextPage, "\u{E70D}", n.page + 1 < n.pages));
    }
    if let Some(playing) = n.playing.filter(|_| all) {
        v.push(b(KeyAction::Play, Action::PhotoPlay, if playing { "\u{E769}" } else { "\u{E768}" }, true));
    }
    v.push(b(KeyAction::Rotate(true), Action::PhotoRotateCw, "\u{E7AD}", n.picture));
    if all {
        v.push(b(KeyAction::Crop, Action::PhotoCrop, "\u{E7A8}", n.picture && n.playing.is_none()));
        v.push(Button { does: KeyAction::Copy, key: None, glyph: "\u{E8C8}", on: n.picture });
        v.push(b(KeyAction::Details, Action::PhotoDetails, "\u{E946}", n.count > 0));
        v.push(Button { does: KeyAction::Menu, key: None, glyph: "\u{E712}", on: true });
    }
    v.push(b(KeyAction::Next, Action::PhotoNext, "\u{E76C}", n.idx + 1 < n.count));
    v
}

#[derive(Clone, Copy, Default)]
struct Bar {
    shown: bool,
    hot: Option<KeyAction>,
    pressed: Option<KeyAction>,
    at: (i32, i32), // where the mouse was last: Windows also sends WM_MOUSEMOVE for a mouse that did not move
}
thread_local! { static BAR: Cell<Bar> = const { Cell::new(Bar { shown: false, hot: None, pressed: None, at: (-1, -1) }) } }

/// `n` buttons side by side at the bottom centre; None when the window is too small for them.
fn layout(cw: i32, ch: i32, dpi: i32, n: usize) -> Option<Vec<RECT>> {
    let (side, margin, n) = (44 * dpi / 96, 16 * dpi / 96, n as i32);
    let (left, top) = ((cw - side * n) / 2, ch - margin - side);
    // the hint needs its room above them
    (left >= margin && top >= side + margin).then(|| (0..n).map(|i| RECT { left: left + side * i, top, right: left + side * (i + 1), bottom: top + side }).collect())
}

/// The buttons that fit, and where they are.
fn placed(n: Now, cw: i32, ch: i32, dpi: i32) -> Option<(Vec<Button>, Vec<RECT>)> {
    [true, false].into_iter().find_map(|all| {
        let v = buttons(n, all);
        let r = layout(cw, ch, dpi, v.len())?;
        Some((v, r))
    })
}

fn hit(rects: &[RECT], (x, y): (i32, i32)) -> Option<usize> {
    rects.iter().position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
}

/// The button at a client point; none in an empty window, which shows no buttons.
fn at(hwnd: HWND, p: (i32, i32)) -> Option<KeyAction> {
    let (v, rects) = APP.with_borrow(|a| {
        let (cw, ch) = stage(hwnd, a);
        (!a.files.is_empty()).then(|| placed(Now::of(a), cw, ch, a.dpi))
    })??;
    Some(v[hit(&rects, p)?].does)
}

fn set(hwnd: HWND, b: Bar) {
    let old = BAR.replace(b);
    if (old.shown, old.hot, old.pressed) != (b.shown, b.hot, b.pressed) {
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

pub(crate) fn hide(hwnd: HWND) {
    set(hwnd, Bar { at: BAR.get().at, ..Bar::default() });
}

/// Sees every message before the viewer does; Some = it was for the buttons.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if edit::cropping() {
        return None; // it has buttons of its own
    }
    let p = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
    let b = BAR.get();
    match msg {
        WM_MOUSEMOVE if p != b.at => {
            if APP.with_borrow(|a| a.drag.is_some()) {
                return None; // the picture is being moved
            }
            set(hwnd, Bar { shown: true, hot: at(hwnd, p), at: p, ..b });
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            unsafe {
                TrackMouseEvent(&mut t);
                SetTimer(hwnd, TIMER_HIDE, HIDE_MS, None);
            }
            None
        }
        WM_MOUSELEAVE => {
            set(hwnd, Bar { hot: None, at: (-1, -1), ..b });
            Some(0)
        }
        WM_TIMER if wp == TIMER_HIDE => {
            // asked again, not taken from `hot`: a resized window has moved its buttons
            let hot = at(hwnd, b.at);
            let shown = hot.is_some() || b.pressed.is_some();
            set(hwnd, Bar { shown, hot, ..b });
            if !shown {
                unsafe { KillTimer(hwnd, TIMER_HIDE) };
            }
            Some(0)
        }
        // the second of two quick clicks comes as a double click
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if b.shown => {
            let i = at(hwnd, p)?;
            unsafe { SetCapture(hwnd) };
            set(hwnd, Bar { hot: Some(i), pressed: Some(i), ..b });
            Some(0)
        }
        WM_LBUTTONUP => {
            let i = b.pressed?;
            set(hwnd, Bar { pressed: None, ..b });
            unsafe { ReleaseCapture() };
            if at(hwnd, p) == Some(i) {
                run(hwnd, i);
            }
            Some(0)
        }
        WM_CAPTURECHANGED => {
            set(hwnd, Bar { pressed: None, ..b });
            None
        }
        _ => None,
    }
}

/// What the button does and its key.
fn hint(b: &Button) -> String {
    let text = match b.does {
        KeyAction::Prev => t!("Предыдущее фото", "Previous picture", ja: "前の画像", pt: "Foto anterior", zh: "上一张", es: "Imagen anterior", de: "Vorheriges Bild", fr: "Image précédente", tr: "Önceki resim", tw: "上一張相片", ko: "이전 사진", uk: "Попереднє фото"),
        KeyAction::Next => t!("Следующее фото", "Next picture", ja: "次の画像", pt: "Próxima foto", zh: "下一张", es: "Imagen siguiente", de: "Nächstes Bild", fr: "Image suivante", tr: "Sonraki resim", tw: "下一張相片", ko: "다음 사진", uk: "Наступне фото"),
        KeyAction::Page(false) => t!("Предыдущая страница", "Previous page", ja: "前のページ", pt: "Página anterior", zh: "上一页", es: "Página anterior", de: "Vorherige Seite", fr: "Page précédente", tr: "Önceki sayfa", tw: "上一頁", ko: "이전 페이지", uk: "Попередня сторінка"),
        KeyAction::Page(true) => t!("Следующая страница", "Next page", ja: "次のページ", pt: "Próxima página", zh: "下一页", es: "Página siguiente", de: "Nächste Seite", fr: "Page suivante", tr: "Sonraki sayfa", tw: "下一頁", ko: "다음 페이지", uk: "Наступна сторінка"),
        KeyAction::Play => t!("Анимация: пауза / дальше", "Pause / play the animation", ja: "アニメーションの一時停止 / 再生", pt: "Pausar / reproduzir a animação", zh: "暂停 / 播放动画", es: "Pausar / reproducir la animación", de: "Animation anhalten / abspielen", fr: "Suspendre / lire l’animation", tr: "Animasyonu duraklat / oynat", tw: "暫停 / 播放動畫", ko: "애니메이션 일시 정지 / 재생", uk: "Анімація: пауза / далі"),
        KeyAction::Copy => t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", cs: "Kopírovat", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", ko: "복사", uk: "Копіювати"),
        KeyAction::Details => t!("Сведения", "Details", ja: "詳細", pt: "Detalhes", zh: "详细信息", cs: "Podrobnosti", es: "Detalles", de: "Details", fr: "Détails", tr: "Ayrıntılar", tw: "詳細資料", ko: "자세히", uk: "Відомості"),
        KeyAction::Crop => t!("Обрезать", "Crop", ja: "切り抜き", pt: "Cortar", zh: "裁剪", es: "Recortar", de: "Zuschneiden", fr: "Rogner", tr: "Kırp", tw: "裁剪", uk: "Обрізати"),
        KeyAction::Menu => return t!("Ещё", "More", ja: "その他", pt: "Mais", zh: "更多", es: "Más", de: "Mehr", fr: "Plus", tr: "Diğer", tw: "更多", uk: "Ще").into(),
        _ => t!("Повернуть по часовой", "Rotate clockwise", ja: "右に回転", pt: "Girar no sentido horário", zh: "顺时针旋转", es: "Girar a la derecha", de: "Im Uhrzeigersinn drehen", fr: "Faire pivoter à droite", tr: "Sağa döndür", tw: "順時針旋轉", ko: "시계 방향으로 회전", uk: "Повернути за годинниковою"),
    };
    let key = match b.key.map(shortcuts::get) {
        None => "Ctrl+C".into(), // the clipboard's keys are not configurable
        Some(k) if k.is_none() => return text.into(),
        Some(k) => k.format(),
    };
    format!("{text}  ({key})")
}

pub(crate) fn round(dc: HDC, r: RECT, radius: i32, back: u32, border: u32) {
    let radius = if style().square() { 0 } else { radius };
    unsafe {
        let (pen, brush) = (CreatePen(PS_SOLID, 1, border), CreateSolidBrush(back));
        let (op, ob) = (SelectObject(dc, pen as _), SelectObject(dc, brush as _));
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, op);
        SelectObject(dc, ob);
        DeleteObject(pen as _);
        DeleteObject(brush as _);
    }
}

pub(crate) fn text(dc: HDC, s: &str, mut r: RECT, colour: u32, font: HFONT) {
    unsafe {
        let old = SelectObject(dc, font as _);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, colour);
        DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

/// A surface in the style's colours that lets the picture through a little; `f` draws on it in client coordinates.
pub(crate) fn panel(dc: HDC, r: RECT, radius: i32, f: impl FnOnce(HDC)) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(mem, bmp as _);
        BitBlt(mem, 0, 0, w, h, dc, r.left, r.top, SRCCOPY); // stays in the round corners
        SetViewportOrgEx(mem, -r.left, -r.top, null_mut());
        round(mem, r, radius, pal().bg, pal().line);
        f(mem);
        SetViewportOrgEx(mem, 0, 0, null_mut());
        AlphaBlend(dc, r.left, r.top, w, h, mem, 0, 0, w, h, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: OPACITY, AlphaFormat: 0 });
        SelectObject(mem, old);
        DeleteObject(bmp as _);
        DeleteDC(mem);
    }
}

/// Draws the buttons over the painted picture, and the hint of the one under the mouse.
pub(crate) fn draw(dc: HDC, cw: i32, ch: i32) {
    if edit::cropping() {
        return;
    }
    let b = BAR.get();
    let Some((now, dpi, font)) = APP.with_borrow(|a| (b.shown && !a.files.is_empty()).then(|| (Now::of(a), a.dpi, a.font as HFONT))) else { return };
    let Some((v, rects)) = placed(now, cw, ch, dpi) else { return };
    let (p, px) = (pal(), |v: i32| v * dpi / 96);
    let bar = RECT { right: rects[rects.len() - 1].right, ..rects[0] };
    let icons = unsafe { CreateFontW(-px(18), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(icon_face()).as_ptr()) };
    panel(dc, bar, px(16), |dc| {
        for (it, &r) in v.iter().zip(&rects) {
            if it.on && b.hot == Some(it.does) {
                let back = if b.pressed == b.hot { p.active } else { p.hover };
                round(dc, RECT { left: r.left + px(4), top: r.top + px(4), right: r.right - px(4), bottom: r.bottom - px(4) }, px(10), back, back);
            }
            text(dc, it.glyph, r, if it.on { p.text } else { mix(p.bg, p.text, 0.3) }, icons);
        }
    });
    unsafe { DeleteObject(icons as _) };
    if let Some(i) = v.iter().position(|it| it.on && b.hot == Some(it.does)) {
        let s = hint(&v[i]);
        let mut m = RECT::default();
        unsafe {
            let old = SelectObject(dc, font as _);
            DrawTextW(dc, wide(&s).as_ptr(), -1, &mut m, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
        }
        let (w, bottom) = (m.right + px(20), bar.top - px(8));
        let left = ((rects[i].left + rects[i].right - w) / 2).min(cw - w).max(0);
        let r = RECT { left, top: bottom - m.bottom - px(8), right: left + w, bottom };
        panel(dc, r, px(10), |dc| text(dc, &s, r, p.text, font));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_sit_centred_at_the_bottom_and_grow_with_the_dpi() {
        for (dpi, side, margin) in [(96, 44, 16), (144, 66, 24), (192, 88, 32)] {
            let r = layout(1280, 800, dpi, 3).expect("room for the buttons");
            assert_eq!((r[0].left, r[2].right), ((1280 - side * 3) / 2, (1280 + side * 3) / 2));
            assert!(r.iter().all(|r| (r.right - r.left, r.bottom - r.top, r.bottom) == (side, side, 800 - margin)));
        }
    }

    #[test]
    fn a_window_too_small_for_them_has_no_buttons() {
        assert!(layout(120, 800, 96, 3).is_none());
        assert!(layout(1280, 80, 96, 3).is_none());
        assert!(layout(0, 0, 96, 3).is_none()); // minimised
    }

    #[test]
    fn a_click_finds_its_button_and_nothing_beside_them() {
        let r = layout(1280, 800, 96, 3).unwrap();
        for (i, b) in r.iter().enumerate() {
            assert_eq!(hit(&r, (b.left, b.top)), Some(i));
            assert_eq!(hit(&r, (b.right - 1, b.bottom - 1)), Some(i));
        }
        assert_eq!(hit(&r, (r[0].left - 1, r[0].top)), None);
        assert_eq!(hit(&r, (r[2].right, r[2].top)), None);
        assert_eq!(hit(&r, (r[1].left, r[1].top - 1)), None);
        assert_eq!(hit(&r, (r[1].left, r[1].bottom)), None);
    }

    #[test]
    fn a_button_with_nothing_to_do_is_greyed_out() {
        let on = |idx, count, picture| buttons(Now { idx, count, picture, ..Now::default() }, false).iter().map(|b| b.on).collect::<Vec<_>>();
        assert_eq!(on(0, 1, true), [false, true, false]); // the only picture of its folder
        assert_eq!(on(0, 3, true), [false, true, true]);
        assert_eq!(on(1, 3, true), [true, true, true]);
        assert_eq!(on(2, 3, true), [true, true, false]);
        assert_eq!(on(1, 3, false), [true, false, true]); // a file that cannot be shown
    }

    #[test]
    fn pages_and_animations_bring_their_buttons_when_there_is_room() {
        let n = Now { count: 1, picture: true, pages: 3, page: 2, playing: Some(true), ..Now::default() };
        let (v, r) = placed(n, 1280, 800, 96).unwrap();
        assert_eq!(v.len(), r.len());
        assert!(v.iter().any(|b| b.does == KeyAction::Page(false) && b.on) && v.iter().any(|b| b.does == KeyAction::Page(true) && !b.on));
        assert!(v.iter().any(|b| b.does == KeyAction::Play));
        let (v, _) = placed(n, 170, 800, 96).unwrap();
        assert_eq!(v.iter().map(|b| b.does).collect::<Vec<_>>(), [KeyAction::Prev, KeyAction::Rotate(true), KeyAction::Next]);
    }
}
