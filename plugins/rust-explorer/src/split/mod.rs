//! The second pane ("Split view"): another folder to the right of the file list, for copying and moving between two places.
//! It is a list of its own with its own folder, order, trail and reader: the window's `State`, and the icon, picture, search
//! and folder-size workers that answer to it, know nothing of it. Both panes share the file operations, the menus, the
//! drawing of rows and drag and drop. `current()` tells which of the two a command works on.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::{cell::Cell, time::SystemTime};
use windows_sys::Win32::{Graphics::Gdi::{RDW_ALLCHILDREN, RDW_INVALIDATE, RedrawWindow}, UI::Input::KeyboardAndMouse::{GetFocus, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent}};

mod keys;
mod list;
mod nameask;
mod read;
mod send;
mod window;
pub(crate) use keys::{action, command, key, rename_first, rename_one};
pub(crate) use list::{drop_row, open_row, selected};
pub(crate) use read::Answer;
pub(crate) use send::{copy_label, move_label, send, send_selected};

const MIN_DIP: i32 = 220; // neither pane gets narrower than this; without room for both the second one is not shown
const EVEN: i32 = 500; // of 1000: half of the room each

/// The second pane. Kept while it is switched off, so that it comes back in the folder it was in.
struct Side {
    win: HWND,
    list: HWND,
    dir: PathBuf,
    rows: Vec<Row>,
    hist: Hist,
    sort: (usize, bool),
    order: Option<(usize, bool)>, // the column clicked last; until then each folder has its own order, as in the first pane
    seen: Option<SystemTime>,
    note: String, // why the last folder did not open, for the status line
}

thread_local! {
    static SIDE: RefCell<Option<Side>> = const { RefCell::new(None) };
    static ON: Cell<bool> = const { Cell::new(false) };
    static CURRENT: Cell<bool> = const { Cell::new(false) }; // the pane that had the keyboard last is the second one
    static SHARE: Cell<i32> = const { Cell::new(-1) }; // of 1000: how much of the room for both the second pane takes
    static ROOM: Cell<i32> = const { Cell::new(0) }; // px, what `pane_w` divided last
}

fn share_file() -> PathBuf { place_file().with_file_name("split-pane") }

fn share() -> i32 {
    if SHARE.get() < 0 { SHARE.set(fs::read_to_string(share_file()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(EVEN).clamp(100, 900)); }
    SHARE.get()
}

/// `share` of `room` pixels, with at least `min` for either side; 0 when both do not fit.
fn fit(room: i32, share: i32, min: i32) -> i32 {
    if room < 2 * min { 0 } else { ((i64::from(room) * i64::from(share) / 1000) as i32).clamp(min, room - min) }
}

/// The width of the second pane when it and the file list share `room` pixels.
pub(crate) fn pane_w(room: i32) -> i32 {
    ROOM.set(room);
    if on() { fit(room, share(), ui::sc(MIN_DIP)) } else { 0 }
}

/// The user drags the divider: the second pane is `px` wide now.
fn set_width(px: i32) {
    let room = ROOM.get();
    if room > 0 { SHARE.set((i64::from(px) * 1000 / i64::from(room)).clamp(100, 900) as i32); }
}

fn save_width() {
    let f = share_file();
    let _ = fs::create_dir_all(f.parent().unwrap_or(&f));
    let _ = fs::write(f, share().to_string());
}

pub(crate) fn on() -> bool { ON.get() }
/// Whether commands (toolbar, menus, "New") are meant for the second pane.
pub(crate) fn current() -> bool { ON.get() && CURRENT.get() }
pub(crate) fn dragging() -> bool { window::dragging() }

fn with<T>(f: impl FnOnce(&Side) -> T) -> Option<T> { SIDE.with(|s| s.try_borrow().ok()?.as_ref().map(f)) }
fn with_mut<T>(f: impl FnOnce(&mut Side) -> T) -> Option<T> { SIDE.with(|s| s.try_borrow_mut().ok()?.as_mut().map(f)) }

/// The pane's window, for the layout (null: never switched on).
pub(crate) fn window() -> HWND { with(|s| s.win).unwrap_or(ptr::null_mut()) }
pub(crate) fn list_window() -> HWND { with(|s| s.list).unwrap_or(ptr::null_mut()) }
pub(crate) fn is_list(h: isize) -> bool { h != 0 && list_window() as isize == h }
/// The folder in the second pane.
pub(crate) fn dir() -> PathBuf { with(|s| s.dir.clone()).unwrap_or_default() }
/// The folder a command works in.
pub(crate) fn work_dir() -> PathBuf { if current() { dir() } else { cur_dir() } }
/// The list the keyboard belongs to: the second pane's while it is the current one, else `list`.
pub(crate) fn focus_or(list: HWND) -> HWND { if current() { list_window() } else { list } }

/// The keyboard went to a list: the second pane's or the first one's.
pub(crate) fn set_current(yes: bool) {
    if CURRENT.replace(yes) != yes { redraw(); }
}

fn main_window() -> HWND { unsafe { GetParent(window()) } }

/// The clipboard cue or the keyboard's place changed: paint again, the rows are the same.
pub(crate) fn redraw() {
    if let Some((win, list)) = with(|s| (s.win, s.list)).filter(|_| on()) { unsafe { InvalidateRect(win, ptr::null(), 0); InvalidateRect(list, ptr::null(), 0); } }
}

/// The toolbar button, the folder menu and the shortcut.
pub(crate) unsafe fn toggle(h: HWND) {
    if desk() { return; }
    let (list, chrome) = ST.with_borrow(|st| (st.list, st.tab));
    if on() {
        ON.set(false);
        CURRENT.set(false);
        read::stop();
        ShowWindow(window(), SW_HIDE);
        SetFocus(list);
    } else {
        if window().is_null() {
            let Some(side) = window::create(h) else { return };
            SIDE.set(Some(side));
        }
        ON.set(true);
        ShowWindow(window(), SW_SHOWNA);
    }
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(h, &mut cr);
    ui::layout_children(cr.right, cr.bottom);
    InvalidateRect(h, ptr::null(), 0);
    InvalidateRect(chrome, ptr::null(), 0); // its button lights up or goes dark
    if on() {
        let dir = Some(dir()).filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(cur_dir);
        read::go(if sh::is_portable(&dir) { THIS_PC.into() } else { dir }, read::Step::Visit, Vec::new());
        focus();
    }
}

/// Puts the keyboard into the second pane, if the window is wide enough to show it.
pub(crate) unsafe fn focus() {
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(window(), &mut r);
    if on() && r.right > 0 { SetFocus(list_window()); }
}

/// F6: from one pane to the other. False: there is only one.
unsafe fn other_pane() -> bool {
    if !on() { return false; }
    if GetFocus() == list_window() { SetFocus(ST.with_borrow(|st| st.list)); } else { focus(); }
    true
}

/// Files changed (a job ended, a paste, a reload of the first pane): read the folder again.
pub(crate) fn refresh() { if on() { read::again(Vec::new()); } }

/// The folder in the second pane changed outside: asked by the same timer as the first pane's.
pub(crate) unsafe fn poll(h: HWND) { if on() && IsIconic(h) == 0 { read::poll(); } }

/// Reads again and selects those of `paths` that are in the second pane's folder.
pub(crate) fn pick(paths: &[PathBuf]) {
    let here = dir();
    let names: Vec<String> = paths.iter().filter(|p| p.parent() == Some(here.as_path())).filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned())).collect();
    if on() && !names.is_empty() { read::again(names); }
}

/// A new item was made in the second pane: select it and ask for its name.
pub(crate) fn made(name: String) {
    if on() { read::rename_next(name.clone()); read::again(vec![name]); }
}

/// Opens a folder in the current pane, for the navigation pane. False: the first pane is the current one.
pub(crate) fn open_here(p: &Path) -> bool {
    let mine = current() && !sh::is_portable(&p.to_path_buf());
    if mine { read::go(p.to_path_buf(), read::Step::Visit, Vec::new()); }
    mine
}

pub(crate) unsafe fn answered(wp: WPARAM) { read::answered(wm::SPLIT.take(wp)); }

/// The style, font or DPI changed.
pub(crate) unsafe fn restyle() {
    if let Some(list) = with(|s| s.list) { list::look(list); window::restyle(); }
}

pub(crate) fn label() -> &'static str {
    t!("Две панели", "Split view", ja: "分割表示", pt: "Exibição dividida", zh: "双窗格视图", es: "Vista dividida", de: "Geteilte Ansicht", fr: "Vue fractionnée", tr: "Bölünmüş görünüm", tw: "雙窗格檢視", ko: "분할 보기", uk: "Дві панелі")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_panes_keep_their_smallest_width() {
        assert_eq!(fit(1000, 500, 220), 500);
        assert_eq!(fit(1000, 900, 220), 780); // the file list keeps 220
        assert_eq!(fit(1000, 100, 220), 220);
        assert_eq!(fit(440, 900, 220), 220); // just enough for both
        assert_eq!(fit(439, 500, 220), 0); // no room: one pane
        assert_eq!(fit(0, 500, 220), 0);
        assert_eq!(fit(-5, 500, 220), 0);
    }

    #[test]
    fn a_dragged_width_is_kept_as_a_share_of_the_room() {
        ROOM.set(1200);
        set_width(300);
        assert_eq!(SHARE.get(), 250);
        assert_eq!(fit(800, SHARE.get(), 100), 200); // a smaller window keeps the proportion
        set_width(5000);
        assert_eq!(SHARE.get(), 900);
        ROOM.set(0); // never laid out
        set_width(10);
        assert_eq!(SHARE.get(), 900);
    }
}
