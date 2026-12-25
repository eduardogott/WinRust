use crate::{keys, menu, texts::{footer_hint, footer_text, issue_status}, trash, wide};
use crate::layout::{APP, App, OTHER, Tree, build, color, other, page, rgb, squarify};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
    UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{backbuf::BackBuffer, mft::*};
use winrust_common::tf;

const WM_DONE: u32 = WM_APP + 1; // lparam = Box<Result<(Tree, Vec<ScanIssue>), String>>, wparam = the scan it answers
pub(crate) const WM_DELETED: u32 = WM_APP + 2; // lparam = Box<trash::Done>, wparam = the scan the item was shown from
const DRIVE_FIXED: u32 = 3;

pub(crate) fn fixed_drives() -> Vec<char> {
    let mask = unsafe { GetLogicalDrives() };
    ('A'..='Z').filter(|c| mask & (1 << (*c as u8 - b'A')) != 0 && unsafe { GetDriveTypeW(wide(&format!("{c}:\\")).as_ptr()) } == DRIVE_FIXED).collect()
}

pub(crate) fn rescan(hwnd: HWND, drive: char) {
    let n = APP.with_borrow_mut(|a| {
        a.history.clear();
        a.navigate(ROOT, 0);
        (a.tree, a.drive) = (None, drive);
        a.status = tf!("Чтение диска {drive}: ...", "Reading drive {drive}: ...", ja: "ドライブ {drive}: を読み込んでいます...", pt: "Lendo a unidade {drive}: ...", zh: "正在读取 {drive}: 驱动器…", cs: "Čtení disku {drive}: ...", es: "Leyendo la unidad {drive}: ...", de: "Laufwerk {drive}: wird gelesen: ...", fr: "Lecture du lecteur {drive}…", tr: "{drive} sürücüsü okunuyor: ...", tw: "正在讀取磁碟機 {drive}:…", ko: "드라이브 {drive}: 읽는 중...", uk: "Читання диска {drive}: ...");
        a.scan += 1;
        a.scan
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
    let h = hwnd as isize;
    std::thread::spawn(move || {
        let r: Result<(Tree, Vec<ScanIssue>), String> = scan_detailed(drive).map(|o| (build(o.recs), o.issues));
        unsafe { PostMessageW(h as HWND, WM_DONE, n, Box::into_raw(Box::new(r)) as isize) };
    });
}

/// A dark caption on the dark styles (#301).
pub(crate) unsafe fn title_bar(hwnd: HWND) {
    let dark = !winrust_common::style::style().light() as i32;
    unsafe { DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &dark as *const _ as _, 4) };
    menu::theme();
}

unsafe fn paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let (w, h) = (rc.right, rc.bottom);
        thread_local!(static FRAME: BackBuffer = const { BackBuffer::new() });
        let mem = FRAME.with(|f| f.get(dc, w, h));
        APP.with_borrow_mut(|a| {
            let k = a.dpi as f64 / 96.0;
            let (top, bot) = a.bars();
            let fill = |r: &RECT, c: u32| {
                let b = CreateSolidBrush(c);
                FillRect(mem, r, b);
                DeleteObject(b as _);
            };
            let pal = winrust_common::style::pal();
            fill(&rc, pal.bg);
            SelectObject(mem, a.font as _);
            SetBkMode(mem, TRANSPARENT as _);
            let text = |s: &str, mut r: RECT, c: u32, fmt: u32| {
                SetTextColor(mem, c);
                let t = wide(s);
                DrawTextW(mem, t.as_ptr(), -1, &mut r, fmt);
            };
            let one = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;
            a.cells.clear();
            let mut head = format!("{}:", a.drive);
            let mut foot = a.status.clone();
            if let Some(t) = &a.tree {
                head = path_of(&t.recs, a.cur, a.drive).0;
                let view = a.page.get_or_insert_with(|| page(t, a.cur, a.offset));
                let label = other(view.count);
                let pad = 8.0 * k;
                for (id, r) in squarify(&view.items, (pad, top as f64, w as f64 - 2.0 * pad, (h - top - bot) as f64 - pad)) {
                    a.cells.push((RECT { left: r[0] as i32, top: r[1] as i32, right: r[2] as i32, bottom: r[3] as i32 }, id));
                }
                for (n, (c, id)) in a.cells.iter().enumerate() {
                    if RectVisible(dc, c) == 0 {
                        continue; // outside the update region: a hover repaints two cells, not the whole map
                    }
                    let (name, size, tint) = if *id == OTHER {
                        (&label, view.rest, rgb(86, 99, 121))
                    } else {
                        let rec = &t.recs[id];
                        (&rec.name, t.tot[id], color(&rec.name, rec.dir))
                    };
                    let inner = RECT { left: c.left + 1, top: c.top + 1, right: c.right - 1, bottom: c.bottom - 1 };
                    fill(&inner, tint);
                    if a.hot == Some(n) {
                        let b = CreateSolidBrush(rgb(255, 255, 255));
                        FrameRect(mem, &inner, b);
                        DeleteObject(b as _);
                    }
                    if inner.right - inner.left > (70.0 * k) as i32 && inner.bottom - inner.top > (34.0 * k) as i32 {
                        let r = RECT { left: inner.left + 6, top: inner.top + 4, right: inner.right - 4, bottom: inner.bottom - 2 };
                        text(&format!("{}\n{}", name, human(size)), r, rgb(255, 255, 255), DT_LEFT | DT_TOP | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
                    }
                }
                let size = t.tot.get(&a.cur).copied().unwrap_or(0); // ROOT has its total too: no walk on every repaint
                if a.offset != 0 {
                    let bytes: u64 = view.items.iter().map(|i| i.1).sum();
                    head = format!("{head}    {}    {}", other(t.shown(a.cur).len() - a.offset), human(bytes));
                } else {
                    head = format!("{head}    {}", human(size));
                }
                let hover = a.hot.and_then(|n| a.cells.get(n)).map(|(_, id)| {
                    if *id == OTHER { format!("{label}    {}", human(view.rest)) }
                    else { format!("{}    {}", path_of(&t.recs, *id, a.drive).0, human(t.tot[id])) }
                });
                foot = footer_text(&a.status, hover, || {
                    use winrust_common::shortcuts::{get, Action};
                    footer_hint(get(Action::DiskUp), get(Action::DiskNextDrive), get(Action::DiskRefresh), get(Action::DiskDelete))
                });
            }
            text(&head, RECT { left: (12.0 * k) as i32, top: 0, right: w - 12, bottom: top }, pal.accent, one);
            text(&foot, RECT { left: (12.0 * k) as i32, top: h - bot, right: w - 12, bottom: h }, pal.dim, one);
        });
        FRAME.with(|f| f.show(dc, &rc));
        EndPaint(hwnd, &ps);
    }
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
        a.deleted(d.id, fate);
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
                let r = *Box::from_raw(lp as *mut Result<(Tree, Vec<ScanIssue>), String>);
                if wp != APP.with_borrow(|a| a.scan) {
                    return 0;
                }
                match r {
                    Ok((t, issues)) => APP.with_borrow_mut(|a| {
                        a.status = issue_status(&issues);
                        a.tree = Some(t);
                    }),
                    Err(e) => APP.with_borrow_mut(|a| a.status = e),
                }
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_MOUSEMOVE => {
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                for r in APP.with_borrow_mut(|a| if std::mem::replace(&mut a.mouse, lp) == lp { vec![] } else { a.hover(lp, rc) }) {
                    InvalidateRect(hwnd, &r, 0);
                }
                0
            }
            WM_LBUTTONDOWN => {
                APP.with_borrow_mut(|a| a.hot = a.hit(lp));
                menu::activate(hwnd, GetKeyState(VK_CONTROL as i32) < 0);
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
            WM_CLOSE if APP.with_borrow(|a| a.deleting) => 0, // never in the middle of a deletion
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
