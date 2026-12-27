//! What the window knows: the text that is open, the part of it that is seen, and the notebooks around it.
use crate::edit::view::View;
use crate::options::Options;
use crate::{edit, outline, texts};
use notes_core::doc::Doc;
use notes_core::find::How;
use notes_core::store::{Folder, Stored};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use winrust_gui::gui::*;

pub struct App {
    pub main: isize,
    pub sheet: isize,
    pub tree: isize,
    pub search_box: isize,
    pub find_box: isize,
    pub replace_box: isize,
    /// The window with the notebooks; else it has one file.
    pub book: bool,
    pub doc: Doc,
    /// Something is there to write in: always with a file, and with notebooks when a page is chosen.
    pub open: bool,
    pub path: Option<PathBuf>,
    pub stored: Stored,
    pub view: View,
    pub root: PathBuf,
    pub folder: Folder,
    pub options: Options,
    pub hot: Option<usize>,
    pub notice: String,
    pub finding: bool,
    pub how: How,
    /// The `rev` of the text that the hits belong to.
    pub found_in: u64,
    pub count: (u64, (usize, usize), (usize, usize)),
    pub drag: edit::mouse::Drag,
    /// The first half of a letter that comes in two messages.
    pub half: u16,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// None while the window is being made or gone, or when something is asked within something else.
pub fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn start(main: HWND, book: bool) -> bool {
    let Some(mut view) = View::new() else { return false };
    let options = Options::load();
    view.zoom = options.zoom;
    view.pictures.window = main as isize;
    APP.set(Some(App {
        main: main as isize, sheet: 0, tree: 0, search_box: 0, find_box: 0, replace_box: 0, book, doc: Doc::default(), open: !book, path: None, stored: Stored::default(),
        view, root: PathBuf::new(), folder: Folder::default(), options, hot: None, notice: String::new(), finding: false, how: How::default(), found_in: u64::MAX, count: (u64::MAX, (0, 0), (0, 0)),
        drag: Default::default(), half: 0,
    }));
    true
}

pub fn end() {
    APP.set(None);
}

pub fn main_h() -> HWND {
    with(|a| a.main).unwrap_or(0) as HWND
}

pub fn sheet_h() -> HWND {
    with(|a| a.sheet).unwrap_or(0) as HWND
}

impl App {
    pub fn pane(&self) -> bool {
        if self.book { self.options.book_pane } else { self.options.file_pane }
    }

    /// The folder the addresses in the page start from.
    pub fn base(&self) -> Option<&Path> {
        self.path.as_deref().and_then(Path::parent)
    }

    pub fn name(&self) -> String {
        match &self.path {
            Some(p) if self.book => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            Some(p) => p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            None => texts::untitled().into(),
        }
    }

    fn title(&self) -> String {
        let program = if self.book { texts::program_notes() } else { texts::program_markdown() };
        if !self.open { return program.into() }
        format!("{}{} — {program}", if self.doc.changed() && !self.book { "*" } else { "" }, self.name())
    }

    /// Another text is open now.
    pub fn show(&mut self, doc: Doc, path: Option<PathBuf>, stored: Stored) {
        let source = self.doc.source;
        (self.doc, self.path, self.stored, self.open) = (doc, path, stored, true);
        self.doc.source = source;
        self.notice.clear();
        self.view.base = self.base().map(Path::to_path_buf);
        self.view.pictures.forget();
        self.view.other();
        self.found_in = u64::MAX;
        self.half = 0;
    }

    /// Words and letters: counted again only for another text or selection.
    pub fn counted(&mut self) -> (usize, usize) {
        let now = (self.doc.rev(), self.doc.selection());
        // a large selection is counted when it is there, not at each step of the mouse
        if (self.count.0, self.count.1) != now && self.view.still.is_none() { self.count = (now.0, now.1, self.doc.count()) }
        self.count.2
    }
}

/// Anything done to the text goes through here: what comes after it is the same for all.
pub fn edit(f: impl FnOnce(&mut Doc)) {
    let changed = with(|a| {
        if !a.open { return false }
        let rev = a.doc.rev();
        f(&mut a.doc);
        a.view.goal = None;
        a.view.follow(&a.doc);
        a.notice.clear();
        rev != a.doc.rev()
    }) == Some(true);
    if changed {
        crate::files::soon();
        outline::soon();
        crate::finder::again();
    }
    fresh();
}

/// The page and the texts around it.
pub fn fresh() {
    edit::settled();
    with(|a| unsafe { InvalidateRect(a.sheet as HWND, std::ptr::null(), 0) });
    titles();
}

/// The caption and the bars.
pub fn titles() {
    let Some((h, title)) = with(|a| (a.main as HWND, a.title())) else { return };
    if text(h) != title { set_text(h, &title) }
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

/// Says something in the status line, until something else happens.
pub fn say(s: impl Into<String>) {
    let s = s.into();
    with(|a| a.notice = s);
    titles();
}
