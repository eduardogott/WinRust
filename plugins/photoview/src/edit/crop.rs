//! The crop mode: a frame over the picture that mouse and arrow keys move, with the proportions to choose from below it.
mod paint;
use super::{Step, frame::{ASPECTS, Area, Grab, drag, grab, ratio, reshape}, push, ready};
use crate::{APP, buttons, stage, view};
use std::{cell::RefCell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{shortcuts::{MOD_CONTROL, MOD_SHIFT, current_mods}};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Item { Aspect(usize), Turn, Cancel, Apply }

struct Crop {
    size: (i32, i32), // of the picture
    area: Area,
    choice: usize, // of ASPECTS
    tall: bool,
    held: Option<(Grab, (i32, i32), Area)>, // what the mouse holds, since where, and the frame then
    hot: Option<Item>,
    pressed: Option<Item>,
    places: Vec<(Item, RECT)>, // as they were painted
    room: i32, // what the bar takes from the window
}
pub(crate) use paint::draw;
thread_local! { static CROP: RefCell<Option<Crop>> = const { RefCell::new(None) } }

impl Crop {
    fn ratio(&self) -> Option<f64> {
        ratio(self.choice, self.tall, self.size)
    }

    fn at(&self, (x, y): (i32, i32)) -> Option<Item> {
        self.places.iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|p| p.0)
    }
}

pub(crate) fn active() -> bool {
    CROP.with_borrow(Option::is_some)
}

/// So high is the bar below the picture.
pub(crate) fn room() -> i32 {
    CROP.with_borrow(|c| c.as_ref().map_or(0, |c| c.room))
}

pub(crate) fn leave() {
    CROP.set(None);
}

/// Starts with the whole picture in the frame.
pub(crate) fn begin(hwnd: HWND) {
    let Some(size) = APP.with_borrow(|a| ready(hwnd, a)).map(|i| (i.w, i.h)) else { return };
    buttons::hide(hwnd);
    let area = Area { x: 0, y: 0, w: size.0, h: size.1 };
    CROP.set(Some(Crop { size, area, choice: 0, tall: false, held: None, hot: None, pressed: None, places: Vec::new(), room: 0 }));
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

fn run(hwnd: HWND, it: Item) {
    let done = CROP.with_borrow_mut(|c| {
        let c = c.as_mut()?;
        match it {
            Item::Aspect(i) => c.choice = i,
            Item::Turn => c.tall = !c.tall,
            Item::Cancel => return Some(None),
            Item::Apply => return Some(Some(c.area).filter(|a| (a.w, a.h) != c.size)),
        }
        c.area = reshape(c.area, c.ratio(), c.size);
        None
    });
    if let Some(area) = done {
        leave();
        if let Some(a) = area {
            push(hwnd, Step::Crop(a));
        }
    }
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

/// The frame on the screen, and pixels of the picture for one of the screen.
fn on_screen(hwnd: HWND, area: Area) -> Option<((i32, i32, i32, i32), f64)> {
    APP.with_borrow(|a| {
        let (cw, ch) = stage(hwnd, a);
        let (z, x, y) = view(a, cw as f64, ch as f64)?;
        let p = |o: f64, v: i32| (o + v as f64 * z).round().clamp(-1e6, 1e6) as i32;
        Some(((p(x, area.x), p(y, area.y), p(x, area.x + area.w), p(y, area.y + area.h)), z))
    })
}

fn held_at(hwnd: HWND, p: (i32, i32)) -> Option<Grab> {
    let area = CROP.with_borrow(|c| c.as_ref().filter(|c| c.at(p).is_none()).map(|c| c.area))?;
    let reach = APP.with_borrow(|a| 10 * a.dpi / 96);
    grab(on_screen(hwnd, area)?.0, p, reach)
}

fn key(hwnd: HWND, vk: u32) {
    let mods = current_mods();
    let choice = CROP.with_borrow(|c| c.as_ref().map_or(0, |c| c.choice));
    let count = ASPECTS.len();
    match vk as u16 {
        VK_RETURN => return run(hwnd, Item::Apply),
        VK_ESCAPE => return run(hwnd, Item::Cancel),
        VK_TAB => return run(hwnd, Item::Aspect(if mods == MOD_SHIFT { (choice + count - 1) % count } else { (choice + 1) % count })),
        k if mods == 0 && k == b'R' as u16 => return run(hwnd, Item::Turn),
        k if mods == 0 && (b'1' as u16..b'1' as u16 + count as u16).contains(&k) => return run(hwnd, Item::Aspect((k - b'1' as u16) as usize)),
        _ => {}
    }
    let step = if mods & MOD_CONTROL != 0 { 10 } else { 1 };
    let by = match vk as u16 {
        VK_LEFT => (-step, 0),
        VK_RIGHT => (step, 0),
        VK_UP => (0, -step),
        VK_DOWN => (0, step),
        _ => return,
    };
    CROP.with_borrow_mut(|c| {
        let Some(c) = c else { return };
        let what = if mods & MOD_SHIFT == 0 { Grab::Move } else { Grab::Edges((by.0 != 0) as i32, (by.1 != 0) as i32) };
        c.area = drag(c.area, what, by, c.ratio(), c.size);
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

fn cursor(hwnd: HWND) {
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p);
        ScreenToClient(hwnd, &mut p);
    }
    let held = CROP.with_borrow(|c| c.as_ref().and_then(|c| c.held)).map(|h| h.0);
    let id = match held.or_else(|| held_at(hwnd, (p.x, p.y))) {
        Some(Grab::Move) => IDC_SIZEALL,
        Some(Grab::Edges(_, 0)) => IDC_SIZEWE,
        Some(Grab::Edges(0, _)) => IDC_SIZENS,
        Some(Grab::Edges(x, y)) if x == y => IDC_SIZENWSE,
        Some(Grab::Edges(..)) => IDC_SIZENESW,
        None => IDC_ARROW,
    };
    unsafe { SetCursor(LoadCursorW(null_mut(), id)) };
}

/// Sees every message before the viewer does; Some = it was for the frame.
pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !active() {
        return None;
    }
    let p = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
    let repaint = || unsafe { InvalidateRect(hwnd, null(), 0) };
    match msg {
        WM_KEYDOWN => {
            key(hwnd, wp as u32);
            Some(0)
        }
        WM_SYSKEYDOWN => Some(unsafe { DefWindowProcW(hwnd, msg, wp, lp) }),
        WM_CONTEXTMENU => Some(0),
        WM_SETCURSOR if lp & 0xFFFF == HTCLIENT as isize => {
            cursor(hwnd);
            Some(1)
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            let grabbed = held_at(hwnd, p);
            let mine = CROP.with_borrow_mut(|c| {
                let Some(c) = c else { return false };
                c.pressed = c.at(p);
                c.held = grabbed.map(|g| (g, p, c.area));
                c.pressed.is_some() || c.held.is_some()
            });
            if !mine {
                return (msg == WM_LBUTTONDBLCLK).then_some(0); // beside the frame the picture itself is moved
            }
            unsafe { SetCapture(hwnd) };
            repaint();
            Some(0)
        }
        WM_MOUSEMOVE if APP.with_borrow(|a| a.drag.is_none()) => {
            let z = on_screen(hwnd, Area { x: 0, y: 0, w: 1, h: 1 }).map_or(1.0, |s| s.1);
            let changed = CROP.with_borrow_mut(|c| {
                let Some(c) = c else { return false };
                let was = (c.hot, c.area);
                c.hot = c.at(p);
                if let Some((what, from, area)) = c.held {
                    let by = |v: i32| (v as f64 / z).round() as i32;
                    c.area = drag(area, what, (by(p.0 - from.0), by(p.1 - from.1)), c.ratio(), c.size);
                }
                was != (c.hot, c.area)
            });
            if changed {
                repaint();
            }
            Some(0)
        }
        WM_LBUTTONUP if APP.with_borrow(|a| a.drag.is_none()) => {
            let hit = CROP.with_borrow_mut(|c| {
                let c = c.as_mut()?;
                c.held = None;
                let it = c.at(p);
                c.pressed.take().filter(|x| it == Some(*x))
            });
            unsafe { ReleaseCapture() };
            repaint();
            if let Some(it) = hit {
                run(hwnd, it);
            }
            Some(0)
        }
        WM_CAPTURECHANGED => {
            CROP.with_borrow_mut(|c| if let Some(c) = c { (c.held, c.pressed) = (None, None) });
            None
        }
        _ => None,
    }
}
