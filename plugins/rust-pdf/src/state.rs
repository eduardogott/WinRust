//! What the window knows: the document, the part of it that is seen, and what is chosen in it.
use crate::{marks::Tool, options::Options, reader::Drag, texts};
use pdf_core::desk::{Board, Column, Doc, Find, Known, Pictures, Span};
use pdf_core::links::Entry;
use pdf_core::worker::{Done, Worker};
use pdf_core::{Rect, write::Sheet};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use winrust_gui::gui::*;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit { Width, Page, Free }

pub struct App {
    pub main: isize,
    pub sheet: isize,
    pub find_box: isize,
    pub tree: isize,
    pub doc: Doc,
    pub path: Option<PathBuf>,
    /// What the file was opened with; it is saved with it again.
    pub password: String,
    /// Draws, and reads texts: two threads, so that a search does not stop the pages.
    pub drawer: Worker,
    pub reader: Worker,
    pub fit: Fit,
    /// Pixels for a point.
    pub scale: f32,
    pub x: i32,
    pub y: i32,
    pub wide: i32,
    pub high: i32,
    pub column: Column,
    /// Sorting pages instead of reading them.
    pub sorting: bool,
    pub board: Board,
    pub board_y: i32,
    pub chosen: BTreeSet<usize>,
    /// Where Shift counts from.
    pub first: usize,
    pub tool: Tool,
    pub colour: usize,
    pub pictures: Pictures,
    pub known: Known,
    pub span: Option<Span>,
    /// A chosen mark: page and number.
    pub held: Option<(usize, usize)>,
    pub find: Find,
    pub drag: Option<Drag>,
    pub hot: Option<usize>,
    /// The address under the mouse.
    pub over: String,
    pub notice: String,
    pub busy: bool,
    pub contents: Vec<Entry>,
    pub options: Options,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Works on the state. Nothing in `f` may send messages: they would come back here. None: no window.
pub fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with_borrow_mut(|a| a.as_mut().map(f))
}

/// From the workers: the box of (file, what was done).
pub const WM_WORK: u32 = WM_APP + 1;

pub const WHITE_GAP: i32 = 10;

fn worker(main: HWND) -> Worker {
    let to = main as isize;
    Worker::new(Default::default(), move |id, d| {
        let b = Box::into_raw(Box::new((id, d)));
        if unsafe { PostMessageW(to as HWND, WM_WORK, 0, b as LPARAM) } == 0 {
            drop(unsafe { Box::from_raw(b) });
        }
    })
}

pub fn work(lp: LPARAM) -> (u64, Done) {
    *unsafe { Box::from_raw(lp as *mut (u64, Done)) }
}

pub fn start(main: HWND) {
    let options = Options::load();
    APP.set(Some(App {
        main: main as isize, sheet: 0, find_box: 0, tree: 0, doc: Doc::default(), path: None, password: String::new(), drawer: worker(main), reader: worker(main), fit: options.fit, scale: 1.0,
        x: 0, y: 0, wide: 1, high: 1, column: Column::default(), sorting: false, board: Board::default(), board_y: 0, chosen: BTreeSet::new(), first: 0, tool: Tool::Select, colour: 0,
        pictures: Pictures::new(48 << 20), known: Known::default(), span: None, held: None, find: Find::default(), drag: None, hot: None, over: String::new(), notice: String::new(), busy: false,
        contents: Vec::new(), options,
    }));
}

pub fn end() {
    // the state goes first: its threads end with it
    drop(APP.take());
}

pub fn main_h() -> HWND {
    with(|a| a.main).unwrap_or(0) as HWND
}

pub fn sheet_h() -> HWND {
    with(|a| a.sheet).unwrap_or(0) as HWND
}

/// 100 %.
pub fn real() -> f32 {
    px(960) as f32 / 720.0
}

impl App {
    pub fn pages(&self) -> &[Sheet] {
        self.doc.pages()
    }

    pub fn repaint(&self) {
        unsafe { InvalidateRect(self.sheet as HWND, std::ptr::null(), 0) };
    }

    /// The page being read, or the first one that is chosen.
    pub fn page(&self) -> usize {
        if self.sorting { self.chosen.first().copied().unwrap_or(0) } else { self.column.main(self.y, self.high) }
    }

    /// The pages a command is about.
    pub fn meant(&self) -> BTreeSet<usize> {
        if self.sorting { self.chosen.clone() } else if self.pages().is_empty() { BTreeSet::new() } else { BTreeSet::from([self.page()]) }
    }

    fn fitting(&self) -> f32 {
        let gap = px(WHITE_GAP);
        let most = self.pages().iter().map(|s| s.size().0).fold(1.0, f32::max);
        let wide = (self.wide - 2 * gap).max(20) as f32 / most;
        match self.fit {
            Fit::Free => self.scale,
            Fit::Width => wide.min(real() * 2.0), // a small page is not blown up to the whole screen
            Fit::Page => {
                let s = self.pages().get(self.column.main(self.y, self.high)).map_or((1.0, 1.0), |s| s.size());
                ((self.wide - 2 * gap).max(20) as f32 / s.0).min((self.high - 2 * gap).max(20) as f32 / s.1)
            }
        }.clamp(0.02, 40.0)
    }

    /// After a change of the pages, the window or the zoom. What is at `at` in the view stays there.
    pub fn place_again(&mut self, scale: Option<f32>, at: (i32, i32)) {
        let old = self.column.at(self.y + at.1).and_then(|i| {
            let (x, y, ..) = self.column.page(i, self.wide)?;
            Some((i, (self.x + at.0 - x) as f32 / self.scale, (self.y + at.1 - y) as f32 / self.scale))
        });
        let scale = scale.unwrap_or_else(|| self.fitting());
        self.column = Column::new(self.pages().iter().map(|s| s.size()), scale, px(WHITE_GAP));
        self.scale = scale;
        let new = old.and_then(|(i, x, y)| self.column.page(i, self.wide).map(|p| (p.0 + (x * scale) as i32 - at.0, p.1 + (y * scale) as i32 - at.1)));
        if let Some((x, y)) = new {
            (self.x, self.y) = (x, y);
        }
        self.board = Board::new(self.pages().len(), (px(170), px(214)), self.wide);
        self.settle();
    }

    /// Keeps the view within the pages.
    pub fn settle(&mut self) {
        self.x = self.x.clamp(0, (self.column.width - self.wide).max(0));
        self.y = self.y.clamp(0, (self.column.height - self.high).max(0));
        self.board_y = self.board_y.clamp(0, (self.board.height() - self.high).max(0));
    }

    /// The page under a point of the view and the point on it, before the page was turned by hand. The nearest one beside it.
    pub fn on_page(&self, x: i32, y: i32) -> Option<(usize, f32, f32)> {
        let i = self.column.at(self.y + y)?;
        let (left, top, ..) = self.column.page(i, self.wide)?;
        let s = &self.pages()[i];
        let p = ((self.x + x - left) as f32 / self.scale, (self.y + y - top) as f32 / self.scale);
        let p = s.turn.back().point(p, s.size());
        Some((i, p.0, p.1))
    }

    /// A part of a page in the view.
    pub fn in_view(&self, page: usize, r: Rect) -> Option<RECT> {
        let (left, top, ..) = self.column.page(page, self.wide)?;
        let s = &self.pages()[page];
        let r = s.turn.rect(r, s.file.sizes[s.page]);
        let at = |v: f32, o: i32| (v * self.scale).round() as i32 + o;
        Some(RECT { left: at(r.x0, left - self.x), top: at(r.y0, top - self.y), right: at(r.x1, left - self.x), bottom: at(r.y1, top - self.y) })
    }

    pub fn go_to(&mut self, page: usize, down: f32) {
        if self.sorting {
            self.chosen = BTreeSet::from([page]);
            self.board_y = self.board.corner(page).1 - self.high / 3;
        } else if let Some((_, y, ..)) = self.column.page(page, self.wide) {
            self.y = y - px(WHITE_GAP) + (down * self.scale) as i32;
        }
        self.settle();
    }

    fn title(&self) -> String {
        let name = self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        let name = name.or_else(|| (!self.pages().is_empty()).then(|| texts::untitled().into()));
        match name {
            Some(n) => format!("{}{n} — {}", if self.doc.changed() { "*" } else { "" }, texts::program()),
            None => texts::program().into(),
        }
    }
}

/// After any change of the pages: what pointed into them is let go.
pub fn changed() {
    with(|a| {
        let n = a.pages().len();
        a.span = None;
        a.held = None;
        a.chosen.retain(|i| *i < n);
        a.find = Find::new(&a.find.wanted, n);
        let mid = (a.wide / 2, 0);
        a.place_again(None, mid);
        crate::search::look_at_known(a);
    });
    crate::sheet::scroll_bars();
    fresh();
}

/// The picture and the texts around it.
pub fn fresh() {
    with(|a| a.repaint());
    titles();
}

/// The caption and the bars, after anything that may have changed them.
pub fn titles() {
    let Some((h, title)) = with(|a| (a.main as HWND, a.title())) else { return };
    if text(h) != title {
        set_text(h, &title);
    }
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

/// Says something in the status line, until something else happens.
pub fn say(s: impl Into<String>) {
    let s = s.into();
    with(|a| a.notice = s);
    titles();
}
