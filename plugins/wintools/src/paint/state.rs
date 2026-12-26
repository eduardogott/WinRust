//! The open picture and what the window knows about it, and the ways every change goes: undo, screen, title.
use super::canvas::{Area, BLACK, Canvas, WHITE};
use super::history::{CAP, Change, History};
use super::input::Drag;
use super::selection::Selection;
use super::shapes::Look;
use super::tools::Tool;
use super::view::View;
use super::{bar, texts};
use crate::gui::*;
use std::cell::RefCell;
use std::path::PathBuf;
use windows_sys::Win32::Graphics::Gdi::{InvalidateRect, LOGFONTW};

pub const FIRST: (i32, i32) = (1152, 648);

/// What a closed shape shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Parts { Outline, Inside, Both }

pub struct App {
    pub main: isize,
    pub sheet: isize,
    pub canvas: Canvas,
    pub history: History,
    pub sel: Selection,
    pub view: View,
    pub tool: Tool,
    /// The tool to go back to once a colour is picked.
    pub before: Tool,
    /// Of the left and the right mouse button.
    pub colours: [u32; 2],
    pub custom: [u32; 16],
    pub sizes: [i32; 3],
    pub parts: Parts,
    pub tolerance: i32, // percent
    pub font: Option<LOGFONTW>,
    pub grid: bool,
    pub path: Option<PathBuf>,
    pub drag: Option<Drag>,
    pub mouse: Option<(i32, i32)>,
    pub hot: Option<bar::Hit>,
    pub buf: Vec<u32>,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Works on the state. Nothing in `f` may send messages: they would come back here. None: no window.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with_borrow_mut(|a| a.as_mut().map(f))
}

pub fn main_h() -> HWND {
    with(|a| a.main).unwrap_or(0) as HWND
}

pub fn sheet() -> HWND {
    with(|a| a.sheet).unwrap_or(0) as HWND
}

/// false: no memory for an empty picture.
pub fn start(main: HWND) -> bool {
    let Some(canvas) = Canvas::new(FIRST.0, FIRST.1, WHITE) else { return false };
    let view = View { zoom: 100, x: 0, y: 0, wide: 1, high: 1, margin: px(12) };
    let app = App {
        main: main as isize, sheet: 0, canvas, history: History::new(CAP), sel: Selection::None, view, tool: Tool::Brush, before: Tool::Brush, colours: [BLACK, WHITE],
        custom: [0x00FF_FFFF; 16], sizes: [5, 20, 3], parts: Parts::Outline, tolerance: 10, font: None, grid: false, path: None, drag: None, mouse: None, hot: None, buf: Vec::new(),
    };
    APP.set(Some(app));
    true
}

pub fn end() {
    APP.set(None);
}

impl App {
    pub fn size(&self) -> i32 {
        if self.tool.sized() { self.sizes[self.tool.slot()] } else { 1 }
    }

    /// The colours of a shape drawn with this button (0 left, 1 right).
    pub fn look(&self, button: usize) -> Look {
        let (own, other) = (self.colours[button], self.colours[1 - button]);
        let (line, fill) = match self.parts {
            _ if !self.tool.closed() => (Some(own), None),
            Parts::Outline => (Some(own), None),
            Parts::Inside => (None, Some(own)),
            Parts::Both => (Some(own), Some(other)),
        };
        Look { line, fill, width: self.size() }
    }

    /// Has this part of the picture painted again.
    pub fn refresh(&self, a: Area) {
        if a.is_empty() {
            return;
        }
        let window = Area::new(0, 0, self.view.wide, self.view.high);
        let s = self.view.on_screen(a).grown(2).cut(window);
        if !s.is_empty() {
            unsafe { InvalidateRect(self.sheet as HWND, &RECT { left: s.x, top: s.y, right: s.right(), bottom: s.bottom() }, 0) };
        }
    }

    pub fn refresh_all(&self) {
        unsafe { InvalidateRect(self.sheet as HWND, std::ptr::null(), 0) };
    }

    /// Different from the file.
    pub fn changed(&self) -> bool {
        self.history.changed() || self.sel.pending()
    }

    /// Puts a held selection down and takes the frame away.
    pub fn settle(&mut self) {
        self.refresh(self.sel.area());
        let patch = self.sel.drop_on(&mut self.canvas);
        patch.iter().for_each(|(a, _)| self.refresh(*a));
        self.history.push(Change::Patch(patch));
    }

    /// Another picture in place of this one, as a step that can be undone.
    pub fn replace(&mut self, new: Canvas) {
        let old = std::mem::replace(&mut self.canvas, new);
        self.history.push(Change::Whole(old));
    }

    /// Does a change that is its own way back. false: no memory.
    pub fn apply(&mut self, c: Change) -> bool {
        match c.apply(&mut self.canvas) {
            Ok((back, _)) => {
                self.history.push(back);
                true
            }
            Err(_) => false,
        }
    }

    /// The picture or its size is another one: from the start, with nothing to undo.
    pub fn load(&mut self, c: Canvas, path: Option<PathBuf>) {
        self.canvas = c;
        self.history = History::new(CAP);
        self.sel = Selection::None;
        self.drag = None;
        self.path = path;
        self.view.zoom = self.view.fitting((self.canvas.w, self.canvas.h));
        (self.view.x, self.view.y) = (0, 0);
    }

    fn title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_name()).map_or_else(|| texts::untitled().into(), |n| n.to_string_lossy().into_owned());
        format!("{}{name} — {}", if self.changed() { "*" } else { "" }, texts::program())
    }
}

/// The caption and the status line, after anything that may have changed them.
pub fn titles() {
    let Some((h, title)) = with(|a| (a.main as HWND, a.title())) else { return };
    if text(h) != title {
        set_text(h, &title);
    }
    status();
}

pub fn status() {
    let h = main_h();
    let (cx, cy) = client(h);
    unsafe { InvalidateRect(h, &RECT { left: 0, top: cy - px(bar::STATUS), right: cx, bottom: cy }, 0) };
}

pub fn tools_redraw() {
    let h = main_h();
    let r = RECT { left: 0, top: px(bar::ROW), right: client(h).0, bottom: bar::height(client(h).0) };
    unsafe { InvalidateRect(h, &r, 0) };
}

/// The scroll bars as the picture and the zoom ask for. Showing one changes the size of the sheet, which comes back here.
pub fn scroll_bars() {
    let Some((h, v, all)) = with(|a| {
        let size = (a.canvas.w, a.canvas.h);
        a.view.scroll_to(a.view.x, a.view.y, size);
        (a.sheet as HWND, a.view, a.view.extent(size.0, size.1))
    }) else { return };
    for (bar, all, page, at) in [(SB_HORZ, all.0, v.wide, v.x), (SB_VERT, all.1, v.high, v.y)] {
        let i = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, nMin: 0, nMax: all - 1, nPage: page.max(0) as u32, nPos: at, nTrackPos: 0 };
        unsafe { SetScrollInfo(h, bar, &i, 1) };
    }
}

/// After a change of the whole picture, its size or the zoom.
pub fn all_new() {
    scroll_bars();
    with(|a| a.refresh_all());
    titles();
}

/// The size of the sheet is another one.
pub fn sheet_sized(wide: i32, high: i32) {
    let same = with(|a| (a.view.wide, a.view.high) == (wide, high) || {
        (a.view.wide, a.view.high) = (wide, high);
        false
    });
    if same == Some(false) {
        scroll_bars();
        with(|a| a.refresh_all());
    }
}
