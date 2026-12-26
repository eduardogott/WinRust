//! Two pictures side by side (C): the shown one and the next. They zoom and pan together; the arrows step the chosen side,
//! Del sends it to the Recycle Bin. The files are shown as they are on the disk.
mod input;
mod paint;
mod view;
use crate::{APP, WM_COMPARE, anim, buttons, decode::{self, Img}, delete, edit, keys::KeyAction, loading, menu, toast, wide};
use std::{cell::RefCell, path::PathBuf, sync::{Arc, atomic::{AtomicU32, Ordering::Relaxed}}};
use view::{FIT, Look};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::InvalidateRect, UI::WindowsAndMessaging::*};
use winrust_common::{t, tf};

pub(crate) use input::message;
pub(crate) use paint::draw;

/// A large picture is shown from a smaller copy until it is zoomed past it.
const SMALL: i32 = 2048;

struct Shot { img: Img, small: Option<(i32, i32, Vec<u8>)>, bytes: String }

#[derive(Default)]
struct Pane {
    idx: usize, // in the files of the folder
    path: PathBuf,
    shot: Option<Arc<Shot>>, // of `path`
    error: String,
    decoding: u32, // the number of the decode that runs for this side, 0 for none
}

struct State {
    panes: [Pane; 2],
    active: usize,
    look: Look,
    drag: Option<(i32, i32)>,
}
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) } }

/// lparam of WM_COMPARE, boxed.
pub(crate) struct Arrival {
    ticket: u32,
    path: PathBuf,
    what: Result<Shot, String>,
}

pub(crate) fn active() -> bool {
    STATE.with_borrow(Option::is_some)
}

pub(crate) fn leave() {
    STATE.set(None);
}

pub(crate) fn begin(hwnd: HWND) {
    let Some((idx, count)) = APP.with_borrow(|a| (!a.loading() && a.img.is_some()).then_some((a.idx, a.files.len()))) else { return };
    if count < 2 {
        toast::show(hwnd, t!("Сравнить не с чем: в папке только одно фото.", "Nothing to compare with: the folder has only one picture.", ja: "比較する画像がありません。フォルダー内の画像は 1 枚だけです。", pt: "Nada para comparar: a pasta tem só uma foto.", zh: "没有可比较的图片：文件夹中只有一张。", es: "No hay con qué comparar: la carpeta solo tiene una imagen.", de: "Nichts zu vergleichen: Der Ordner enthält nur ein Bild.", fr: "Rien à comparer : le dossier ne contient qu’une image.", tr: "Karşılaştıracak bir şey yok: klasörde yalnızca bir resim var.", tw: "沒有可比較的相片：資料夾中只有一張。", uk: "Нема з чим порівняти: у теці лише одне фото."));
        return;
    }
    if edit::busy() || !edit::leave(hwnd) {
        return;
    }
    // the last of the folder is compared with the one before it
    let (left, right) = if idx + 1 < count { (idx, idx + 1) } else { (idx - 1, idx) };
    let pane = |i| Pane { idx: i, ..Pane::default() };
    STATE.set(Some(State { panes: [pane(left), pane(right)], active: usize::from(left == idx), look: FIT, drag: None }));
    buttons::hide(hwnd);
    toast::hide(hwnd);
    APP.with_borrow_mut(|a| a.player = None);
    unsafe { KillTimer(hwnd, anim::TIMER) };
    changed(hwnd);
}

/// Back to one picture: the one of the chosen side.
fn end(hwnd: HWND) {
    let Some(s) = STATE.take() else { return };
    APP.with_borrow_mut(|a| {
        a.idx = s.panes[s.active].idx.min(a.files.len().saturating_sub(1));
        a.img = None;
    });
    loading::load(hwnd);
}

/// Starts what has to be decoded, and repaints.
fn changed(hwnd: HWND) {
    static TICKET: AtomicU32 = AtomicU32::new(1);
    let jobs: Vec<(u32, PathBuf)> = STATE.with_borrow_mut(|s| {
        let Some(s) = s else { return Vec::new() };
        APP.with_borrow(|a| {
            s.panes.iter_mut().filter_map(|p| {
                let path = a.files.get(p.idx)?;
                if *path != p.path {
                    (p.path, p.shot) = (path.clone(), None);
                    p.error.clear();
                } else if p.shot.is_some() || !p.error.is_empty() {
                    return None;
                }
                // one decoder a side: holding an arrow key must not pile them up
                (p.decoding == 0).then(|| {
                    p.decoding = TICKET.fetch_add(1, Relaxed);
                    (p.decoding, p.path.clone())
                })
            }).collect()
        })
    });
    for (ticket, path) in jobs {
        let h = hwnd as isize;
        std::thread::spawn(move || {
            decode::com_init();
            let what = decode::load(&path, 0, crate::BG).map(|l| {
                let img = l.img;
                let long = img.w.max(img.h);
                let fit = |v: i32| ((v as i64 * SMALL as i64 / long as i64) as i32).max(1);
                let small = (long > SMALL).then(|| (fit(img.w), fit(img.h))).and_then(|(w, h)| Some((w, h, decode::scaled_rect(&img, 0, 0, img.w, img.h, w, h)?)));
                let bytes = std::fs::metadata(&path).map_or(String::new(), |m| format!("  \u{B7}  {}", winrust_common::mft::human(m.len())));
                Shot { img, small, bytes }
            });
            let p = Box::into_raw(Box::new(Arrival { ticket, path, what: what.map_err(|e| e.message()) }));
            if unsafe { PostMessageW(h as HWND, WM_COMPARE, 0, p as isize) } == 0 {
                drop(unsafe { Box::from_raw(p) });
            }
        });
    }
    title(hwnd);
    unsafe { InvalidateRect(hwnd, std::ptr::null(), 0) };
}

/// WM_COMPARE: a picture is decoded. The sides may have moved on, or swapped, meanwhile.
pub(crate) fn arrived(hwnd: HWND, got: Arrival) {
    STATE.with_borrow_mut(|s| {
        let Some(s) = s else { return };
        // none has the number when the comparison was left and begun again meanwhile
        let Some(p) = s.panes.iter_mut().find(|p| p.decoding == got.ticket) else { return };
        p.decoding = 0;
        if p.path != got.path {
            return; // stepped on while it was decoded
        }
        match got.what {
            Ok(shot) => p.shot = Some(Arc::new(shot)),
            Err(e) => p.error = tf!("Не удалось открыть это изображение: {}", "Cannot open this picture: {}", ja: "この画像を開けません: {}", pt: "Não foi possível abrir esta imagem: {}", zh: "无法打开这张图片：{}", es: "No se puede abrir esta imagen: {}", de: "Dieses Bild kann nicht geöffnet werden: {}", fr: "Impossible d’ouvrir cette image : {}", tr: "Bu resim açılamadı: {}", tw: "無法開啟此圖片：{}", uk: "Не вдалося відкрити це зображення: {}", e),
        }
    });
    if active() {
        changed(hwnd);
    }
}

fn title(hwnd: HWND) {
    let Some(names) = STATE.with_borrow(|s| s.as_ref().map(|s| s.panes.iter().map(|p| p.path.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect::<Vec<_>>())) else { return };
    let text = format!("{}  |  {}", names[0], names[1]);
    APP.with_borrow_mut(|a| a.last_title = text.clone());
    unsafe { SetWindowTextW(hwnd, wide(&text).as_ptr()) };
}

/// The next file on a side, skipping the one the other side shows.
fn stepped(idx: usize, other: usize, count: usize, forward: bool) -> usize {
    let next = |i: usize| if forward { (i + 1 < count).then_some(i + 1) } else { i.checked_sub(1) };
    match next(idx) {
        Some(n) if n == other => next(n).unwrap_or(idx),
        Some(n) => n,
        None => idx,
    }
}

/// Where the two files are after `gone` left the list, and `count` remain. None: fewer than two, nothing to compare.
fn after_delete(at: [usize; 2], gone: usize, count: usize) -> Option<[usize; 2]> {
    if count < 2 {
        return None;
    }
    let mut new = at.map(|i| i - usize::from(i > at[gone]));
    let other = new[1 - gone];
    let mut n = at[gone].min(count - 1);
    if n == other {
        n = if n + 1 < count { n + 1 } else { n - 1 };
    }
    new[gone] = n;
    Some(new)
}

fn delete(hwnd: HWND) {
    // never what has not been seen
    let Some((side, at, path)) = STATE.with_borrow(|s| {
        let s = s.as_ref()?;
        let p = &s.panes[s.active];
        p.shot.as_ref().map(|_| (s.active, [s.panes[0].idx, s.panes[1].idx], p.path.clone()))
    }) else { return };
    if !delete::ask(hwnd, &path) {
        return;
    }
    let count = APP.with_borrow_mut(|a| {
        a.files.remove(at[side]);
        a.files.len()
    });
    match after_delete(at, side, count) {
        Some(new) => {
            STATE.with_borrow_mut(|s| if let Some(s) = s {
                (s.panes[0].idx, s.panes[1].idx, s.look) = (new[0], new[1], FIT);
            });
            changed(hwnd);
        }
        None => {
            STATE.set(None);
            APP.with_borrow_mut(|a| (a.idx, a.img) = (0, None));
            loading::load(hwnd);
        }
    }
}

/// What a key or the menu asks for while two pictures are shown. False: there is only one.
pub(crate) fn run(hwnd: HWND, act: KeyAction) -> bool {
    if !active() {
        return false;
    }
    match act {
        KeyAction::Close | KeyAction::Compare => end(hwnd),
        KeyAction::Delete => delete(hwnd),
        KeyAction::Menu => menu::show(hwnd, false),
        _ => {
            let count = APP.with_borrow(|a| a.files.len());
            let pane = paint::pane_size(hwnd);
            STATE.with_borrow_mut(|s| {
                let Some(s) = s else { return };
                let i = s.active;
                let other = s.panes[1 - i].idx;
                match act {
                    KeyAction::Next | KeyAction::Prev => s.panes[i].idx = stepped(s.panes[i].idx, other, count, act == KeyAction::Next),
                    KeyAction::First => s.panes[i].idx = if other == 0 { 1 } else { 0 },
                    KeyAction::Last => s.panes[i].idx = count.saturating_sub(if other + 1 == count { 2 } else { 1 }),
                    KeyAction::Side => s.active = 1 - i,
                    KeyAction::Swap => {
                        s.panes.swap(0, 1);
                        s.active = 1 - i; // the choice goes with its picture
                    }
                    KeyAction::Fit => s.look = FIT,
                    KeyAction::ActualSize => {
                        if let Some(shot) = &s.panes[i].shot {
                            s.look.zoom = view::one_to_one((shot.img.w, shot.img.h), pane).max(1.0);
                        }
                    }
                    _ => {} // changing a picture is for the single view
                }
            });
            changed(hwnd);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_a_side_skips_the_other_and_stops_at_the_ends() {
        assert_eq!([stepped(0, 1, 4, true), stepped(2, 1, 4, false), stepped(3, 1, 4, true), stepped(1, 0, 4, false), stepped(2, 3, 4, true)], [2, 0, 3, 1, 2]);
    }

    #[test]
    fn after_a_delete_the_other_side_keeps_its_picture() {
        // [a b c d]: left b deleted, right c stays, the gap is filled with another file
        assert_eq!(after_delete([1, 2], 0, 3), Some([2, 1]));
        assert_eq!(after_delete([1, 2], 1, 3), Some([1, 2]));
        assert_eq!(after_delete([2, 3], 1, 3), Some([2, 1]));
        assert_eq!(after_delete([0, 1], 0, 1), None);
        for count in 2..5 {
            for l in 0..=count {
                for r in (0..=count).filter(|&r| r != l) {
                    for side in 0..2 {
                        let new = after_delete([l, r], side, count).unwrap();
                        assert!(new[0] != new[1] && new[0] < count && new[1] < count, "{l} {r} {side} {count}");
                    }
                }
            }
        }
    }
}
