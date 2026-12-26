use crate::{dups, grew, keys, layout::{APP, App, Tree, View, build}, menu, mouse, paint::paint, texts::issue_status, trash, types, wide};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
    UI::{HiDpi::GetDpiForSystem, WindowsAndMessaging::*},
};
use winrust_common::mft::*;
use winrust_common::tf;

const WM_DONE: u32 = WM_APP + 1; // lparam = Box<Scan>, wparam = the scan it answers
pub(crate) const WM_DELETED: u32 = WM_APP + 2; // lparam = Box<trash::Done>, wparam = the scan the item was shown from
pub(crate) const WM_DUPS: u32 = WM_APP + 3; // lparam = Box<dups::Msg>, wparam = the search it answers
pub(crate) const WM_GREW: u32 = WM_APP + 4; // lparam = Box<grew::Msg>, wparam = the scan that was on screen
const DRIVE_FIXED: u32 = 3;

/// A scan: the tree, what it skipped, and the comparison with an earlier one.
type Scan = Result<(Tree, Vec<ScanIssue>, grew::State), String>;

pub(crate) fn fixed_drives() -> Vec<char> {
    let mask = unsafe { GetLogicalDrives() };
    ('A'..='Z').filter(|c| mask & (1 << (*c as u8 - b'A')) != 0 && unsafe { GetDriveTypeW(wide(&format!("{c}:\\")).as_ptr()) } == DRIVE_FIXED).collect()
}

pub(crate) fn rescan(hwnd: HWND, drive: char) {
    let n = APP.with_borrow_mut(|a| {
        a.history.clear();
        a.navigate(ROOT, 0);
        if a.view == View::Files { a.view = View::Types; }
        (a.row, a.top) = (0, 0);
        a.dups.reset();
        a.grew = Default::default();
        (a.tree, a.drive) = (None, drive);
        a.status = tf!("Чтение диска {drive}: ...", "Reading drive {drive}: ...", ja: "ドライブ {drive}: を読み込んでいます...", pt: "Lendo a unidade {drive}: ...", zh: "正在读取 {drive}: 驱动器…", cs: "Čtení disku {drive}: ...", es: "Leyendo la unidad {drive}: ...", de: "Laufwerk {drive}: wird gelesen: ...", fr: "Lecture du lecteur {drive}…", tr: "{drive} sürücüsü okunuyor: ...", tw: "正在讀取磁碟機 {drive}:…", ko: "드라이브 {drive}: 읽는 중...", uk: "Читання диска {drive}: ...");
        a.scan += 1;
        a.scan
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
    let h = hwnd as isize;
    std::thread::spawn(move || {
        let r: Scan = scan_detailed(drive).map(|o| {
            let mut t = build(o.recs);
            types::name_types(&mut t.types);
            let grew = grew::State::of(drive, &t);
            (t, o.issues, grew)
        });
        unsafe { PostMessageW(h as HWND, WM_DONE, n, Box::into_raw(Box::new(r)) as isize) };
    });
}

/// A dark caption on the dark styles (#301).
pub(crate) unsafe fn title_bar(hwnd: HWND) {
    let dark = !winrust_common::style::style().light() as i32;
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &dark as *const _ as _, 4) };
    menu::theme();
}

pub(crate) fn up(hwnd: HWND) {
    APP.with_borrow_mut(App::back);
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

/// The deletion thread is done. After a rescan in the meantime the map is read again: that scan may have seen the item still.
fn deleted(hwnd: HWND, scan: usize, d: trash::Done) {
    let again = APP.with_borrow_mut(|a| {
        a.deleting = false;
        a.status = d.status;
        let fate = d.fate?;
        if a.scan != scan { return Some(a.drive); }
        a.deleted(vec![(d.id, fate)]);
        None
    });
    match again { Some(drive) => rescan(hwnd, drive), None => unsafe { InvalidateRect(hwnd, null(), 0); } }
}

pub(crate) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == winrust_common::style::msg() {
            winrust_common::style::reload(); // the style changed in the bar's menu
            title_bar(hwnd);
            winrust_common::icons::apply(hwnd, 1);
            InvalidateRect(hwnd, null(), 0);
            return 0;
        }
        match msg {
            WM_CREATE => {
                let dpi = GetDpiForSystem() as i32;
                let f = CreateFontW(-(15 * dpi / 96), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::sans_face()).as_ptr());
                APP.with_borrow_mut(|a| (a.dpi, a.font) = (dpi, f as isize));
                0
            }
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_ERASEBKGND => 1,
            WM_DONE => {
                let r = *Box::from_raw(lp as *mut Scan);
                if wp != APP.with_borrow(|a| a.scan) {
                    return 0;
                }
                match r {
                    Ok((t, issues, grew)) => APP.with_borrow_mut(|a| {
                        a.status = issue_status(&issues);
                        (a.tree, a.grew) = (Some(t), grew);
                    }),
                    Err(e) => APP.with_borrow_mut(|a| a.status = e),
                }
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_MOUSEMOVE => {
                mouse::moved(hwnd, wp, lp);
                0
            }
            WM_LBUTTONDOWN => {
                mouse::click(hwnd, lp);
                0
            }
            WM_MOUSEWHEEL => {
                mouse::wheel(hwnd, wp);
                0
            }
            WM_CONTEXTMENU => {
                menu::context(hwnd, lp);
                0
            }
            WM_XBUTTONDOWN if wp >> 16 == 1 => {
                up(hwnd); // the mouse's Back button
                1
            }
            WM_DELETED => {
                deleted(hwnd, wp, *Box::from_raw(lp as *mut trash::Done));
                0
            }
            WM_DUPS => {
                dups::done(hwnd, wp, *Box::from_raw(lp as *mut dups::Msg));
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_GREW => {
                grew::done(wp, *Box::from_raw(lp as *mut grew::Msg));
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_TIMER => {
                dups::tick_timer(hwnd, wp);
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_CLOSE if APP.with_borrow_mut(|a| dups::close_later(a) || a.deleting) => 0, // never in the middle of a deletion
            m if m == winrust_common::shortcuts::msg() => {
                winrust_common::shortcuts::reload();
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if keys::down(hwnd, wp as u32) { 0 } else { DefWindowProcW(hwnd, msg, wp, lp) }
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
