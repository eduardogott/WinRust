//! topbar flyouts: the volume of each program, in the place of the quick settings' tiles while the button beside the
//! volume slider is on (the panel keeps its size, so it fits every screen it fitted before).

use super::*;
use crate::mixer::{self, Ask, Row};

const HEAD: i32 = 36;
const ROW: i32 = 48;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static TOP: Cell<usize> = const { Cell::new(0) }; // the first row on screen
    static LIST: RefCell<Option<Vec<Row>>> = const { RefCell::new(None) }; // what is drawn and clicked; None until the first answer
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

/// The slider under the button: by program, as rows come and go while it is dragged.
struct Held {
    key: String,
    level: i32,
    rect: RECT,
}

pub(super) fn on() -> bool {
    ON.get()
}

/// The tiles again; also when the panel closes.
pub(super) fn close() {
    if ON.replace(false) {
        mixer::ask(Ask::Close);
    }
    LIST.set(None);
    HELD.set(None);
    TOP.set(0);
}

pub(super) fn toggle() {
    if on() {
        close();
    } else {
        ON.set(true);
        mixer::open(sc(20));
    }
}

/// MIXER_CHANGED: takes the new rows.
pub(super) fn refresh() {
    if on() {
        LIST.set(mixer::rows());
        TOP.set(TOP.get().min(last_top()));
    }
}

fn count() -> usize {
    LIST.with_borrow(|l| l.as_ref().map_or(0, Vec::len))
}

/// The list's top and how many rows fit over the sliders.
fn place() -> (i32, usize) {
    let top = if crate::mac() { QM } else { 16 };
    (top, ((sl_top() - 8 - top - HEAD) / ROW).max(1) as usize)
}

fn last_top() -> usize {
    count().saturating_sub(place().1)
}

pub(super) fn wheel(up: bool) {
    step(if up { -1 } else { 1 });
}

fn step(by: isize) {
    TOP.set(TOP.get().saturating_add_signed(by).min(last_top()));
}

/// The rows on screen: index and top edge.
fn shown() -> Vec<(usize, i32)> {
    let (top, fit) = place();
    (TOP.get()..count()).take(fit).enumerate().map(|(j, i)| (i, top + HEAD + ROW * j as i32)).collect()
}

/// The slider's row, as `slide` and `track` read one.
fn slider(w: i32, t: i32) -> RECT {
    r(52, t + 17, w - 56, t + 47)
}

pub(super) fn rects(w: i32) -> Vec<(RECT, Act)> {
    let (top, _) = place();
    let mut v = vec![(r(w - 54, top, w - 22, top + 32), Act::Mixer)];
    if last_top() > 0 {
        v.push((r(w - 122, top, w - 90, top + 32), Act::MixPage(false)));
        v.push((r(w - 90, top, w - 58, top + 32), Act::MixPage(true)));
    }
    for (i, t) in shown() {
        v.push((slider(w, t), Act::MixSlide(i)));
        v.push((r(w - 54, t + 15, w - 22, t + 47), Act::MixMute(i)));
    }
    v
}

pub(super) unsafe fn act(a: Act, rect: RECT, x: i32) {
    match a {
        Act::MixToggle => toggle(),
        Act::MixPage(down) => step(if down { place().1 as isize } else { -(place().1 as isize) }),
        Act::MixMute(i) => LIST.with_borrow_mut(|l| {
            if let Some(row) = l.as_mut().and_then(|l| l.get_mut(i)) {
                row.muted = !row.muted;
                mixer::ask(Ask::Mute(row.key.clone(), row.muted));
            }
        }),
        Act::MixSlide(i) => {
            let Some((key, level)) = LIST.with_borrow(|l| l.as_ref()?.get(i).map(|r| (r.key.clone(), r.level))) else { return };
            HELD.set(Some(Held { key, level, rect }));
            DRAG.set(3);
            SetCapture(FH.get());
            drag(x);
        }
        _ => {}
    }
}

/// The pointer moved with a program's slider held; whether anything changed.
pub(super) fn drag(x: i32) -> bool {
    HELD.with_borrow_mut(|h| {
        let Some(h) = h else { return false };
        let (left, len) = (h.rect.left + sc(8), h.rect.right - h.rect.left - sc(16 + SL_PCT_W));
        let (level, write) = crate::slider::volume_at(h.level, x, left, len);
        h.level = level;
        let Some(v) = write else { return false };
        mixer::ask(Ask::Level(h.key.clone(), v));
        true
    })
}

/// The slider was let go: the row keeps its level until the sessions tell theirs.
pub(super) fn drop_slider() {
    let Some(h) = HELD.take() else { return };
    LIST.with_borrow_mut(|l| {
        if let Some(row) = l.iter_mut().flatten().find(|r| r.key == h.key) {
            row.muted &= row.level == h.level || h.level == 0; // a moved slider also unmutes (mixer/work.rs)
            row.level = h.level;
        }
    });
}

/// `track` is the panel's slider, `glow` its highlight under the pointer: both styles bring their own.
pub(super) unsafe fn paint(dc: HDC, w: i32, [f_small, f_glyph, f_gs, f_semi]: [HFONT; 4], track: &dyn Fn(RECT, f32), glow: &dyn Fn(Act, RECT)) {
    let (top, _) = place();
    let left = if crate::mac() { QM + 6 } else { 28 };
    SelectObject(dc, f_semi);
    text(dc, t!("Громкость приложений", "App volume", ja: "アプリの音量", pt: "Volume dos aplicativos", zh: "应用音量", cs: "Hlasitost aplikací", es: "Volumen de las aplicaciones", de: "App-Lautstärke", fr: "Volume des applications", tr: "Uygulama ses düzeyi", tw: "應用程式音量", ko: "앱 볼륨", uk: "Гучність програм"), r(left, top, w - 124, top + 32), pal().text, DT_LEFT);
    let soft = mix(pal().dim, pal().text, 0.5);
    let list = rects(w);
    SelectObject(dc, f_gs);
    for &(rc, a) in &list {
        let glyph = match a { Act::Mixer => "\u{E8A7}", Act::MixPage(false) => "\u{E70E}", Act::MixPage(true) => "\u{E70D}", _ => continue };
        let dead = matches!(a, Act::MixPage(down) if if down { TOP.get() >= last_top() } else { TOP.get() == 0 });
        if !dead {
            glow(a, rc);
        }
        text(dc, glyph, rc, if dead { mix(pal().dim, pal().bg, 0.5) } else { soft }, DT_CENTER);
    }
    LIST.with_borrow(|l| HELD.with_borrow(|held| {
        let Some(l) = l else { return };
        if l.is_empty() {
            SelectObject(dc, f_small);
            text(dc, t!("Ни одно приложение не воспроизводит звук", "No app is playing sound", ja: "音を再生しているアプリはありません", pt: "Nenhum aplicativo está reproduzindo som", zh: "没有应用在播放声音", cs: "Žádná aplikace nepřehrává zvuk", es: "Ninguna aplicación reproduce sonido", de: "Keine App gibt Ton wieder", fr: "Aucune application n’émet de son", tr: "Ses çalan uygulama yok", tw: "沒有應用程式在播放聲音", ko: "소리를 재생하는 앱이 없습니다", uk: "Жодна програма не відтворює звук"), r(left, top + HEAD, w - 24, top + HEAD + ROW), pal().dim, DT_LEFT);
        }
        for (i, t) in shown() {
            let Some(row) = l.get(i) else { continue };
            let drag = held.as_ref().filter(|h| h.key == row.key);
            let level = drag.map_or(row.level, |h| h.level);
            let muted = row.muted && drag.is_none();
            let at = r(left, t + 15, left + 20, t + 35);
            match &row.icon {
                Some(ic) => {
                    let s = at.right - at.left;
                    if !crate::mac::draw_icon_temp(dc, ic.handle(), at.left as f32, at.top as f32, s as f32) {
                        DrawIconEx(dc, at.left, at.top, ic.handle(), s, s, 0, null_mut(), DI_NORMAL);
                    }
                }
                None => {
                    SelectObject(dc, f_glyph);
                    text(dc, if row.key.is_empty() { "\u{E7F5}" } else { "\u{E737}" }, at, soft, DT_CENTER);
                }
            }
            SelectObject(dc, f_small);
            text(dc, &row.name, r(62, t + 2, w - 60, t + 20), pal().text, DT_LEFT);
            let rc = slider(w, t);
            let level = if muted { 0 } else { level };
            track(rc, level as f32 / 100.0);
            text(dc, &format!("{level}%"), RECT { left: rc.right - sc(SL_PCT_W), right: rc.right - sc(4), ..rc }, pal().dim, DT_RIGHT);
            if let Some(&(rc, a)) = list.iter().find(|(_, a)| *a == Act::MixMute(i)) {
                glow(a, rc);
                SelectObject(dc, f_glyph);
                text(dc, if muted { "\u{E74F}" } else { "\u{E767}" }, rc, if muted { BAD } else { soft }, DT_CENTER);
            }
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_page_to_the_end_and_stay_above_the_sliders() {
        let row = |i: usize| Row { key: i.to_string(), name: i.to_string(), icon: None, level: 50, muted: false };
        LIST.set(Some((0..20).map(row).collect()));
        let fit = place().1;
        assert_eq!(shown().iter().map(|s| s.0).collect::<Vec<_>>(), (0..fit).collect::<Vec<_>>());
        step(1000);
        let last = shown();
        assert_eq!((last.len(), last[fit - 1].0), (fit, 19));
        assert!(last[fit - 1].1 + ROW <= sl_top());
        step(-1000);
        assert_eq!(shown()[0].0, 0);
        LIST.set(Some(vec![row(0)]));
        step(1); // nothing to page through
        assert_eq!(shown().len(), 1);
        LIST.set(None);
        assert!(shown().is_empty());
    }

    #[test]
    fn a_let_go_slider_keeps_its_level_until_the_sessions_answer() {
        LIST.set(Some(vec![Row { key: "a".into(), name: "a".into(), icon: None, level: 20, muted: true }]));
        HELD.set(Some(Held { key: "a".into(), level: 20, rect: r(52, 0, 300, 30) }));
        assert!(drag(sc(1000))); // past the end
        drop_slider();
        assert_eq!(LIST.take().map(|l| (l[0].level, l[0].muted)), Some((100, false)));
        assert!(!drag(0)); // nothing is held any more
    }
}
