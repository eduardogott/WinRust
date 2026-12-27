//! The window: which page is open, the mouse, the keys and scrolling.
use crate::{apps::{self, APPS}, page::{self, Box4}, paint, texts::{self, Line, Texts}};
use std::cell::RefCell;
use windows_sys::Win32::Graphics::Gdi::{HDC, InvalidateRect};
use winrust_common::{Lang, lang};
use winrust_gui::{draw, gui::*, theme};

pub const CLASS: &str = "winrust-manual";

/// What can be clicked.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// 0: the apps, else a topic.
    Page(usize),
    /// A tile or button: the app's name in the texts, or `install`.
    Open(&'static str),
}

pub struct State {
    pub lang: Lang,
    pub texts: Texts,
    /// 0: the apps, else the topic before it.
    pub page: usize,
    pub scroll: i32,
    pub hot: Option<Hit>,
    /// The tile chosen with the arrow keys; None: they move through the pages.
    pub tile: Option<usize>,
    /// The apps in the order of the tiles: the installed ones by group, then the others.
    pub order: Vec<usize>,
    pub installed: Vec<bool>,
    /// Filled by painting: what lies where in the window, the tiles on their page, and the page's height.
    pub hits: Vec<(Box4, Hit)>,
    pub tiles: Vec<Box4>,
    pub height: i32,
    pub icons: Vec<HICON>,
    /// The scroll bar is being dragged: where the pointer took it, and the position then.
    drag: Option<(i32, i32)>,
}

thread_local!(pub static STATE: RefCell<Option<State>> = const { RefCell::new(None) });

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with_borrow_mut(|s| s.as_mut().map(f))
}

/// Which programs are there now: the installer may have run in between.
fn look(s: &mut State) {
    s.installed = APPS.iter().map(apps::App::installed).collect();
    let group = |i: &usize| if s.installed[*i] { apps::GROUPS.iter().position(|g| *g == APPS[*i].group) } else { Some(9) };
    let mut order: Vec<usize> = (0..APPS.len()).collect();
    order.sort_by_key(group);
    s.order = order;
}

fn free_icons(s: &mut State) {
    for i in s.icons.drain(..).filter(|i| !i.is_null()) {
        unsafe { DestroyIcon(i) };
    }
}

fn load_icons(s: &mut State) {
    free_icons(s);
    s.icons = APPS.iter().map(|a| a.icon(px(paint::ICON))).collect();
}

pub fn create(topic: &str) -> HWND {
    let l = lang();
    let texts = texts::load(l);
    let page = texts.topics.iter().position(|t| t.id == topic).map_or(0, |i| i + 1);
    let title = texts.word("title");
    let mut s = State {
        lang: l, texts, page, scroll: 0, hot: None, tile: None, order: vec![], installed: vec![], hits: vec![], tiles: vec![], height: 0, icons: vec![], drag: None,
    };
    look(&mut s);
    load_icons(&mut s);
    STATE.set(Some(s));
    let h = window(CLASS, title, 1040, 720, proc, WS_OVERLAPPEDWINDOW, 0);
    theme::attach(h);
    unsafe { SetTimer(h, 1, 2000, None) };
    h
}

fn repaint(h: HWND) {
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

fn scroll_to(h: HWND, s: &mut State, y: i32) {
    s.scroll = y.min(s.height - client(h).1).max(0);
    s.hot = None;
    repaint(h);
}

fn go(h: HWND, s: &mut State, page: usize) {
    s.page = page.min(s.texts.topics.len());
    (s.tile, s.height) = (None, 0);
    scroll_to(h, s, 0);
}

fn hit(s: &State, at: (i32, i32)) -> Option<Hit> {
    let inside = |b: &Box4| at.0 >= b.x && at.0 < b.x + b.w && at.1 >= b.y && at.1 < b.y + b.h;
    s.hits.iter().find(|h| inside(&h.0)).map(|h| h.1)
}

/// Runs outside of `with`: a message box paints the window again.
fn open(h: HWND, id: &'static str) {
    // a missing app leads to the installer, where it can be added
    let id = if apps::can(id) { id } else { "install" };
    if !apps::open(id) {
        let what = with(|s| (s.texts.word("failed"), s.texts.app(id).0)).unwrap_or_default();
        info(h, &format!("{} {}", what.0, if what.1.is_empty() { "WinRust.exe" } else { what.1 }));
    }
}

fn press(h: HWND, hit: Hit) {
    match hit {
        Hit::Page(p) => _ = with(|s| go(h, s, p)),
        Hit::Open(id) => open(h, id),
    }
}

fn key(h: HWND, vk: u16) {
    let view = client(h).1;
    let todo = with(|s| {
        let (dx, dy) = match vk {
            VK_LEFT => (-1, 0),
            VK_RIGHT => (1, 0),
            VK_UP => (0, -1),
            VK_DOWN => (0, 1),
            _ => (0, 0),
        };
        match (vk, s.tile) {
            (VK_PRIOR, _) => scroll_to(h, s, s.scroll - view * 9 / 10),
            (VK_NEXT, _) => scroll_to(h, s, s.scroll + view * 9 / 10),
            (VK_HOME, _) => scroll_to(h, s, 0),
            (VK_END, _) => scroll_to(h, s, s.height),
            (VK_ESCAPE, None) => return Some(Hit::Page(0)),
            (VK_ESCAPE, _) => (s.tile = None, repaint(h)).1,
            (VK_TAB, _) => (s.tile = if s.page == 0 && s.tile.is_none() { Some(0) } else { None }, repaint(h)).1,
            (VK_RIGHT, None) if s.page == 0 => (s.tile = Some(0), repaint(h)).1,
            (VK_RETURN | VK_SPACE, Some(i)) => return s.order.get(i).map(|a| Hit::Open(APPS[*a].id)),
            (VK_RETURN, None) => {
                // the button of the page
                let lines = s.page.checked_sub(1).map_or(&[][..], |i| &s.texts.topics[i].lines);
                return lines.iter().find_map(|l| if let Line::Button(id, _) = l { Some(Hit::Open(id)) } else { None });
            }
            (VK_LEFT, Some(0)) => (s.tile = None, repaint(h)).1,
            (_, Some(i)) if (dx, dy) != (0, 0) => {
                let to = page::step(&s.tiles, i, dx, dy);
                s.tile = Some(to);
                let y = s.tiles.get(to).map_or(s.scroll, |b| if to == 0 { 0 } else { page::show(s.scroll, *b, view - px(16)) });
                scroll_to(h, s, y);
            }
            (_, None) if dy != 0 => return Some(Hit::Page((s.page as i32 + dy).max(0) as usize)),
            _ => {}
        }
        None
    });
    if let Some(Some(hit)) = todo {
        press(h, hit);
    }
}

fn mouse_move(h: HWND, at: (i32, i32)) {
    let view = client(h).1;
    with(|s| {
        if let Some((from, was)) = s.drag {
            let room = view - page::thumb(0, s.height, view, px(40)).map_or(0, |t| t.1);
            scroll_to(h, s, was + ((at.1 - from) as i64 * (s.height - view) as i64 / room.max(1) as i64) as i32);
            return;
        }
        let hot = hit(s, at);
        if hot.is_some() {
            draw::hand();
        }
        if s.hot != hot {
            s.hot = hot;
            repaint(h);
        }
        draw::track_leave(h);
    });
}

fn mouse_down(h: HWND, at: (i32, i32)) {
    let (cx, view) = client(h);
    with(|s| {
        s.tile = None;
        let Some((top, high)) = page::thumb(s.scroll, s.height, view, px(40)).filter(|_| at.0 >= cx - px(14)) else { return };
        if at.1 >= top && at.1 < top + high {
            s.drag = Some((at.1, s.scroll));
            unsafe { SetCapture(h) };
        } else {
            scroll_to(h, s, s.scroll + if at.1 < top { -view } else { view } * 9 / 10);
        }
    });
}

/// Every two seconds, only while the window is in front: another language, programs that came or went.
fn tick(h: HWND) {
    if unsafe { GetForegroundWindow() } != h {
        return;
    }
    let l = lang();
    with(|s| {
        let before = s.installed.clone();
        look(s);
        if s.installed != before {
            load_icons(s);
            repaint(h);
        }
        if s.lang != l {
            (s.lang, s.texts) = (l, texts::load(l));
            set_text(h, s.texts.word("title"));
            repaint(h);
        }
    });
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => draw::paint(h, |dc: HDC, r| _ = with(|s| paint::all(dc, r, s))),
        WM_ERASEBKGND => return 1,
        WM_SIZE => _ = with(|s| scroll_to(h, s, s.scroll)),
        WM_GETMINMAXINFO => unsafe { (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: px(620), y: px(420) } },
        WM_MOUSEMOVE => mouse_move(h, draw::point(lp)),
        WM_MOUSELEAVE => _ = with(|s| (s.hot = None, repaint(h))),
        WM_LBUTTONDOWN => mouse_down(h, draw::point(lp)),
        WM_LBUTTONUP => {
            let hit = with(|s| if s.drag.take().is_some() { None } else { hit(s, draw::point(lp)) }).flatten();
            unsafe { ReleaseCapture() };
            if let Some(hit) = hit {
                press(h, hit);
            }
        }
        WM_CAPTURECHANGED => _ = with(|s| s.drag = None),
        WM_MOUSEWHEEL => {
            let by = (wp >> 16) as u16 as i16 as i32;
            with(|s| scroll_to(h, s, s.scroll - by * px(90) / 120));
        }
        WM_KEYDOWN => key(h, wp as u16),
        WM_TIMER => tick(h),
        WM_DESTROY => {
            with(free_icons);
            unsafe { PostQuitMessage(0) };
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
