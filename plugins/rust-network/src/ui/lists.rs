//! Lists that ask for the text of a cell when they paint it: a refresh every two seconds keeps the place, the choice
//! and costs nothing for the rows out of sight.
use super::{BLOCKS, CONNS, PROGRAMS, STATE, USAGE, cells::{self, Column}, ctl_h, usage};
use crate::data::model::starts_descending;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use winrust_gui::gui::*;

thread_local! {
    /// Set while we choose a row ourselves: the list reports that like a click.
    static OURS: Cell<bool> = const { Cell::new(false) };
    static SPEED: Cell<bool> = const { Cell::new(false) };
    static IMAGES: Cell<HIMAGELIST> = const { Cell::new(0) };
}

/// The "no picture" of a list view item (commctrl.h).
const NO_IMAGE: i32 = -2;

pub fn make(parent: HWND, id: usize) -> HWND {
    let style = WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | LVS_OWNERDATA | LVS_SHAREIMAGELISTS;
    let h = ctl(parent, "SysListView32", "", style, WS_EX_CLIENTEDGE, id);
    send(h, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as isize);
    if id != CONNS {
        send(h, LVM_SETIMAGELIST, LVSIL_SMALL as usize, images());
    }
    h
}

fn images() -> isize {
    if IMAGES.get() == 0 {
        unsafe {
            let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let list = ImageList_Create(cx, cy, ILC_COLOR32 | ILC_MASK, 32, 64);
            ImageList_ReplaceIcon(list, -1, LoadIconW(null_mut(), IDI_APPLICATION)); // 0: a program without an icon
            IMAGES.set(list);
        }
    }
    IMAGES.get()
}

/// Takes the icons the worker found.
pub fn add_icons() {
    for (path, icon) in crate::data::take_icons() {
        let at = unsafe {
            let at = ImageList_ReplaceIcon(images(), -1, icon as HICON);
            DestroyIcon(icon as HICON);
            at
        };
        if at >= 0 {
            STATE.with_borrow_mut(|s| s.icons.insert(path, at));
        }
    }
    for id in [PROGRAMS, BLOCKS, USAGE] {
        repaint(ctl_h(id));
    }
}

fn repaint(h: HWND) {
    unsafe { InvalidateRect(h, null(), 0) };
}

/// (title, width) of a list's columns, with the arrow of the sorted one.
fn columns(id: usize) -> Vec<(String, i32)> {
    fn with<T: PartialEq + Copy>(cols: Vec<Column<T>>, (by, down): (T, bool)) -> Vec<(String, i32)> {
        cols.iter().map(|c| (if c.0 == by { format!("{} {}", c.1, if down { "▼" } else { "▲" }) } else { c.1.to_string() }, c.2)).collect()
    }
    STATE.with_borrow(|s| match id {
        PROGRAMS => with(cells::programs(SPEED.get()), s.sort),
        CONNS => with(cells::conns(), s.conn_sort),
        USAGE => with(usage::columns(), s.usage.sort_of()),
        _ => with(cells::blocks(), s.block_sort),
    })
}

/// Makes the columns, or gives them their titles again; a width the user dragged stays.
pub fn titles(id: usize) {
    let h = ctl_h(id);
    for (i, (title, width)) in columns(id).iter().enumerate() {
        let mut t = w(title);
        let mut c: LVCOLUMNW = unsafe { std::mem::zeroed() };
        c.mask = LVCF_TEXT;
        c.pszText = t.as_mut_ptr();
        if send(h, LVM_SETCOLUMNW, i, &c as *const _ as isize) == 0 {
            c.mask |= LVCF_WIDTH;
            c.cx = px(*width);
            send(h, LVM_INSERTCOLUMNW, i, &c as *const _ as isize);
        }
    }
}

/// A click on a column's title: sorts by it, a second click turns the order round.
pub fn sort(id: usize, col: usize) {
    fn turn<T: PartialEq + Copy>(cols: Vec<Column<T>>, col: usize, sort: &mut (T, bool), down: impl Fn(T) -> bool) {
        if let Some(c) = cols.get(col) {
            *sort = if sort.0 == c.0 { (c.0, !sort.1) } else { (c.0, down(c.0)) };
        }
    }
    STATE.with_borrow_mut(|s| match id {
        PROGRAMS => turn(cells::programs(SPEED.get()), col, &mut s.sort, starts_descending),
        CONNS => turn(cells::conns(), col, &mut s.conn_sort, |_| false),
        USAGE => {
            let mut sort = s.usage.sort_of();
            turn(usage::columns(), col, &mut sort, |c| c != usage::Col::Program);
            s.usage.sort = Some(sort);
        }
        _ => turn(cells::blocks(), col, &mut s.block_sort, |_| false),
    });
    titles(id);
}

/// Shows the speed columns once Windows lets us count.
pub fn show_speed(on: bool) {
    if SPEED.replace(on) != on {
        let h = ctl_h(PROGRAMS);
        while send(h, LVM_DELETECOLUMN, 0, 0) != 0 {}
        titles(PROGRAMS);
        stretch(PROGRAMS);
    }
}

/// The column without a width of its own takes what the others leave.
pub fn stretch(id: usize) {
    let h = ctl_h(id);
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(h, &mut r) };
    let mut room = r.right - r.left - unsafe { GetSystemMetrics(SM_CXVSCROLL) } - px(6);
    let cols = columns(id);
    for (i, c) in cols.iter().enumerate() {
        room -= if c.1 == 0 { 0 } else { send(h, LVM_GETCOLUMNWIDTH, i, 0) as i32 };
    }
    if let Some(i) = cols.iter().position(|c| c.1 == 0) {
        send(h, LVM_SETCOLUMNWIDTH, i, room.max(px(140)) as isize);
    }
}

/// `rows`: how many, and the chosen one.
pub fn fill(id: usize, (count, chosen): (usize, Option<usize>)) {
    let h = ctl_h(id);
    OURS.set(true);
    send(h, LVM_SETITEMCOUNT, count, (LVSICF_NOINVALIDATEALL | LVSICF_NOSCROLL) as isize);
    if selected(h) != chosen {
        set_state(h, usize::MAX, 0);
        if let Some(i) = chosen {
            set_state(h, i, LVIS_SELECTED | LVIS_FOCUSED);
        }
    }
    OURS.set(false);
    repaint(h);
}

fn set_state(h: HWND, row: usize, state: u32) {
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    it.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
    it.state = state;
    send(h, LVM_SETITEMSTATE, row, &it as *const _ as isize);
}

/// The first row of a list the keyboard just came to.
pub fn choose_first(id: usize) {
    let h = ctl_h(id);
    if selected(h).is_none() && send(h, LVM_GETITEMCOUNT, 0, 0) > 0 {
        set_state(h, 0, LVIS_SELECTED | LVIS_FOCUSED);
    }
}

fn cell(id: usize, row: usize, col: usize) -> String {
    STATE.with_borrow(|s| match id {
        PROGRAMS => cells::programs(SPEED.get()).get(col).map(|c| cells::program_cell(s, row, c.0)),
        CONNS => cells::conns().get(col).map(|c| cells::conn_cell(s, row, c.0)),
        USAGE => usage::columns().get(col).map(|c| s.usage.cell(row, c.0)),
        _ => cells::blocks().get(col).map(|c| cells::block_cell(s, row, c.0)),
    })
    .unwrap_or_default()
}

fn image(id: usize, row: usize) -> i32 {
    STATE.with_borrow(|s| {
        let path = match id {
            PROGRAMS => s.row(row).and_then(|r| r.1.path.as_deref()),
            USAGE => s.usage.line(row).map(|l| l.program.as_str()),
            _ => s.block_at(row).map(|b| b.path.as_str()),
        };
        path.and_then(|p| s.icons.get(&p.to_lowercase()).copied()).unwrap_or(0)
    })
}

/// LVN_GETDISPINFO: text and icon of one cell.
unsafe fn give(id: usize, item: &mut LVITEMW) {
    let (row, col) = (item.iItem.max(0) as usize, item.iSubItem.max(0) as usize);
    if item.mask & LVIF_TEXT != 0 && !item.pszText.is_null() && item.cchTextMax > 0 {
        let text: Vec<u16> = cell(id, row, col).encode_utf16().take(item.cchTextMax as usize - 1).chain([0]).collect();
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), item.pszText, text.len()) };
    }
    if item.mask & LVIF_IMAGE != 0 {
        item.iImage = if col == 0 && id != CONNS { image(id, row) } else { NO_IMAGE };
    }
}

pub enum Event {
    /// Another row was chosen, by mouse or keyboard.
    Chosen(Option<usize>),
    Column(usize),
    Key(u16),
    Open,
}

/// WM_NOTIFY of one of the lists: Ok is its result, Err something for the window to do.
pub unsafe fn notify(id: usize, lp: LPARAM) -> Result<LRESULT, Event> {
    unsafe {
        match (*(lp as *const NMHDR)).code {
            LVN_GETDISPINFOW => give(id, &mut (*(lp as *mut NMLVDISPINFOW)).item),
            LVN_ITEMCHANGED if !OURS.get() && (*(lp as *const NMLISTVIEW)).uChanged & LVIF_STATE != 0 => return Err(Event::Chosen(selected(ctl_h(id)))),
            LVN_COLUMNCLICK => return Err(Event::Column((*(lp as *const NMLISTVIEW)).iSubItem.max(0) as usize)),
            LVN_KEYDOWN => return Err(Event::Key((*(lp as *const NMLVKEYDOWN)).wVKey)),
            NM_DBLCLK => return Err(Event::Open),
            LVN_ODFINDITEMW => {
                let f = &*(lp as *const NMLVFINDITEMW);
                if id == CONNS || id == USAGE || f.lvfi.flags & LVFI_STRING == 0 || f.lvfi.psz.is_null() {
                    return Ok(-1);
                }
                let text = windows::core::PCWSTR(f.lvfi.psz).to_string().unwrap_or_default();
                return Ok(STATE.with_borrow(|s| s.starting_with(&text, f.iStart.max(0) as usize, id == BLOCKS)).map_or(-1, |i| i as LRESULT));
            }
            _ => {}
        }
    }
    Ok(0)
}
