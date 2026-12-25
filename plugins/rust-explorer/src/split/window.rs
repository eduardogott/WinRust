//! The second pane's window: the divider on its left edge, the strip with back / forward / up, the path and the close button,
//! the list, and a status line of its own.
use super::*;
use super::read::{Step, go, trail, up};
use ui::{mix, pal, sc};
use windows_sys::Win32::Graphics::Gdi::*;

const HEAD_DIP: i32 = 36; // the strip above the list
const FOOT_DIP: i32 = 24; // the status line below it
const GRIP_DIP: i32 = 6; // the divider's drag zone
const KEY: i32 = 7300; // hover easing keys: + the part
const WM_MOUSELEAVE: u32 = 0x02A3; // not exported under the enabled features
const TIMER_DRAG: usize = 1; // lays out once per 8 ms however many pointer moves come
const TIMER_TIP: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part { None, Grip, Back, Forward, Up, Close, Crumb(usize), Path }

thread_local! {
    static HOT: Cell<Part> = const { Cell::new(Part::None) };
    static DRAG: Cell<Option<(i32, i32)>> = const { Cell::new(None) }; // (screen x, pane width) where the drag started
    static CRUMBS: RefCell<Vec<(RECT, PathBuf)>> = const { RefCell::new(Vec::new()) }; // where the parts of the path were painted
    static EDIT: Cell<isize> = const { Cell::new(0) }; // the box for typing a path, shown over the parts
}

pub(super) fn dragging() -> bool { DRAG.get().is_some() }

pub(super) unsafe fn create(h: HWND) -> Option<Side> {
    let inst = GetModuleHandleW(ptr::null());
    let cls = w("RxSplit");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: cls.as_ptr(), hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() });
    let win = CreateWindowExW(0, cls.as_ptr(), w(label()).as_ptr(), WS_CHILD | WS_CLIPCHILDREN, 0, 0, 0, 0, h, ptr::null_mut(), inst, ptr::null());
    if win.is_null() { return None; }
    let edit = CreateWindowExW(0, w("EDIT").as_ptr(), ptr::null(), WS_CHILD | ES_AUTOHSCROLL as u32, 0, 0, 0, 0, win, ptr::null_mut(), inst, ptr::null());
    EDIT.set(edit as isize);
    SendMessageW(edit, WM_SETFONT, ui::list_fonts().0 as usize, 0);
    SetWindowSubclass(edit, Some(edit_sub), 1, 0);
    let list = list::create(win);
    Some(Side { win, list, dir: PathBuf::new(), rows: Vec::new(), hist: Hist::default(), sort: (0, true), order: None, seen: None, note: String::new() })
}

pub(super) unsafe fn restyle() { SendMessageW(EDIT.get() as HWND, WM_SETFONT, ui::list_fonts().0 as usize, 1); }

fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT { RECT { left: l, top: t, right: r, bottom: b } }

unsafe fn client(h: HWND) -> RECT { let mut r: RECT = std::mem::zeroed(); GetClientRect(h, &mut r); r }

/// The four buttons and the room for the path between them.
fn head(width: i32) -> [(Part, RECT); 5] {
    let (t, b, s) = (sc(4), sc(HEAD_DIP - 4), sc(28));
    let at = |i: i32| rect(sc(10) + i * (s + sc(2)), t, sc(10) + i * (s + sc(2)) + s, b);
    let close = rect(width - sc(8) - s, t, width - sc(8), b);
    [(Part::Back, at(0)), (Part::Forward, at(1)), (Part::Up, at(2)), (Part::Close, close), (Part::Path, rect(at(2).right + sc(6), t, close.left - sc(6), b))]
}

fn part_at(width: i32, x: i32, y: i32) -> Part {
    let is_in = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
    if x < sc(GRIP_DIP) { return Part::Grip; }
    match head(width).into_iter().find(|(_, r)| is_in(r)).map_or(Part::None, |p| p.0) {
        Part::Path => CRUMBS.with_borrow(|c| c.iter().position(|(r, _)| is_in(r))).map_or(Part::Path, Part::Crumb),
        p => p,
    }
}

fn key_of(p: Part) -> i32 {
    KEY + match p { Part::None => 0, Part::Grip => 1, Part::Back => 2, Part::Forward => 3, Part::Up => 4, Part::Close => 5, Part::Path => 6, Part::Crumb(i) => 10 + i as i32 }
}

unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(h, &mut ps);
    let cr = client(h);
    thread_local!(static FRAME: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
    let dc = if cr.right > 0 && cr.bottom > 0 { FRAME.with(|f| f.get(wdc, cr.right, cr.bottom)) } else { ptr::null_mut() };
    if dc.is_null() { EndPaint(h, &ps); return; }
    ui::frame_begin();
    let (head_h, foot) = (sc(HEAD_DIP), cr.bottom - sc(FOOT_DIP));
    ui::fill(dc, cr, pal().bg, 0);
    ui::fill(dc, rect(0, head_h, cr.right, foot), ui::listbg(), 0);
    SetBkMode(dc, TRANSPARENT as i32);
    let Some((dir, back, fwd, note)) = with(|s| (s.dir.clone(), s.hist.pos > 0, s.hist.pos + 1 < s.hist.v.len(), s.note.clone())) else { EndPaint(h, &ps); return };
    let (f_txt, f_glyph, f_small) = (ui::kept_font(13, 400, ui::ui_face()) as HFONT, ui::kept_font(12, 400, winrust_common::style::icon_face()) as HFONT, ui::kept_font(12, 400, ui::ui_face()) as HFONT);
    let of = SelectObject(dc, f_glyph);
    let hot = HOT.get();
    let mut path = cr;
    for (part, r) in head(cr.right) {
        let (glyph, enabled) = match part { Part::Back => ("\u{E72B}", back), Part::Forward => ("\u{E72A}", fwd), Part::Up => ("\u{E74A}", up_target(&dir).is_some()), Part::Close => ("\u{E711}", true), _ => { path = r; continue } };
        if enabled { ui::glow(dc, key_of(part), r, pal().bg, pal().hover, sc(6), hot == part); }
        ui::text(dc, glyph, r, if enabled { pal().text } else { ui::off() }, DT_CENTER);
    }
    SelectObject(dc, f_txt);
    paint_path(dc, path, &dir, hot);
    // which pane a command works on: a line under its path
    if current() && GetFocus() == list_window() { ui::fill(dc, rect(path.left, head_h - sc(3), path.right, head_h - 1), pal().accent, sc(2)); }
    SelectObject(dc, f_small);
    let (n, sel, bytes) = list::totals();
    let status = if !note.is_empty() { note } else { ui::count_text(n, sel, bytes) };
    ui::text(dc, &status, rect(sc(14), foot, cr.right - sc(10), cr.bottom), pal().dim, DT_LEFT);
    // the divider: lit in the accent while the pointer is on it, like the other panes'
    let grip = ui::hover_amt(key_of(Part::Grip), hot == Part::Grip || dragging());
    ui::fill(dc, rect(0, 0, if grip > 0.05 { sc(2).max(2) } else { 1 }, cr.bottom), mix(pal().line, pal().accent, grip), 0);
    SelectObject(dc, of);
    FRAME.with(|f| f.show(wdc, &cr));
    ui::frame_end(h);
    EndPaint(h, &ps);
}

/// The path as parts to click, the last ones when not all of them fit.
unsafe fn paint_path(dc: HDC, area: RECT, dir: &Path, hot: Part) {
    let mut parts: Vec<(String, PathBuf, i32)> = ui::crumbs_of(dir).into_iter().map(|(name, to)| { let cx = ui::label_width(dc, &name) + sc(12); (name, to, cx) }).collect();
    let gap = sc(10);
    let mut cut = false;
    while parts.len() > 1 && parts.iter().map(|p| p.2 + gap).sum::<i32>() > area.right - area.left { parts.remove(0); cut = true; }
    let mut x = area.left;
    let mut shown = Vec::new();
    let last = parts.len().saturating_sub(1);
    for (i, (name, to, cx)) in parts.into_iter().enumerate() {
        let r = rect(x, area.top, (x + cx).min(area.right), area.bottom);
        ui::glow(dc, key_of(Part::Crumb(i)), r, pal().bg, pal().hover, sc(6), hot == Part::Crumb(i));
        let text = if i == 0 && cut && !name.starts_with('\u{2026}') { format!("\u{2026} {name}") } else { name };
        ui::text(dc, &text, r, if i == last { pal().text } else { pal().dim }, DT_CENTER);
        if i < last { ui::text(dc, "\u{203A}", rect(r.right, r.top, r.right + gap, r.bottom), pal().dim, DT_CENTER); }
        x = r.right + gap;
        shown.push((r, to));
    }
    CRUMBS.set(shown);
}

fn tip(p: Part) -> &'static str {
    match p {
        Part::Back => ui::tip_text(ui::BACK),
        Part::Forward => ui::tip_text(ui::FWD),
        Part::Up => ui::tip_text(ui::UP),
        Part::Close => close_label(),
        _ => "",
    }
}

pub(super) fn close_label() -> &'static str {
    t!("Закрыть вторую панель", "Close the second pane", ja: "2 番目のウィンドウを閉じる", pt: "Fechar o segundo painel", zh: "关闭第二个窗格", es: "Cerrar el segundo panel", de: "Zweiten Bereich schließen", fr: "Fermer le deuxième volet", tr: "İkinci bölmeyi kapat", tw: "關閉第二個窗格", ko: "두 번째 창 닫기", uk: "Закрити другу панель")
}

pub(super) unsafe fn status_dirty() {
    let win = window();
    let cr = client(win);
    InvalidateRect(win, &rect(0, cr.bottom - sc(FOOT_DIP), cr.right, cr.bottom), 0);
}

/// Shows the box for typing a path (F4, Ctrl+L, a click beside the parts).
pub(super) unsafe fn ask_path() {
    let (win, edit) = (window(), EDIT.get() as HWND);
    let Some((_, r)) = head(client(win).right).into_iter().find(|p| p.0 == Part::Path) else { return };
    MoveWindow(edit, r.left + sc(4), r.top + sc(4), (r.right - r.left - sc(8)).max(sc(40)), r.bottom - r.top - sc(6), 1);
    SetWindowTextW(edit, w(&address_text(&dir())).as_ptr());
    ShowWindow(edit, SW_SHOW);
    SetFocus(edit);
    SendMessageW(edit, EM_SETSEL, 0, -1);
}

/// Enter goes to the typed folder; Esc and a click elsewhere leave it.
unsafe extern "system" fn edit_sub(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match m {
        WM_KEYDOWN if wp == 0x0D => {
            let text = form::text_of(h);
            let text = text.trim().trim_matches('"');
            if is_this_pc_address(text) || text.eq_ignore_ascii_case(pc_label()) { go(THIS_PC.into(), Step::Visit, Vec::new()); }
            else if !text.is_empty() { go(address_path(text), Step::Visit, Vec::new()); }
            focus();
            return 0;
        }
        WM_KEYDOWN if wp == 0x1B => { focus(); return 0; }
        WM_CHAR if wp == 0x0D || wp == 0x1B => return 0, // no beep
        WM_KILLFOCUS => _ = ShowWindow(h, SW_HIDE),
        _ => {}
    }
    DefSubclassProc(h, m, wp, lp)
}

unsafe fn lay(h: HWND) {
    let cr = client(h);
    let Some(list) = with(|s| s.list) else { return };
    let x = sc(GRIP_DIP);
    MoveWindow(list, x, sc(HEAD_DIP), (cr.right - x).max(0), (cr.bottom - sc(HEAD_DIP) - sc(FOOT_DIP)).max(0), 1);
    list::fit(list);
    ShowWindow(EDIT.get() as HWND, SW_HIDE);
    // the window got too narrow for two panes: the keyboard must not stay in the one that is not seen
    if cr.right == 0 && current() { set_current(false); if IsChild(h, GetFocus()) != 0 { SetFocus(ST.with_borrow(|st| st.list)); } }
    InvalidateRect(h, ptr::null(), 0);
}

unsafe fn drag_to_pointer(h: HWND) {
    let Some((x0, w0)) = DRAG.get() else { return };
    let mut pt: POINT = std::mem::zeroed();
    GetCursorPos(&mut pt);
    let before = share();
    set_width(w0 + x0 - pt.x);
    if share() != before { ui::relayout_pane(h); }
}

unsafe fn end_drag(h: HWND) {
    drag_to_pointer(h);
    if DRAG.take().is_none() { return; }
    KillTimer(h, TIMER_DRAG);
    ui::timer_precise(false);
    save_width();
    InvalidateRect(h, ptr::null(), 0);
}

unsafe fn press(h: HWND, p: Part) {
    ui::press(key_of(p));
    ui::hide_tip(h);
    match p {
        Part::Grip => {
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            DRAG.set(Some((pt.x, client(h).right)));
            ui::timer_precise(true);
            SetTimer(h, TIMER_DRAG, 8, None);
            SetCapture(h);
        }
        Part::Close => { PostMessageW(main_window(), wm::WM_UI, 30, 0); return; } // posted: this window is still in its message
        Part::Path => return ask_path(),
        Part::Back => trail(true),
        Part::Forward => trail(false),
        Part::Up => up(),
        Part::Crumb(i) => if let Some(to) = CRUMBS.with_borrow(|c| c.get(i).map(|c| c.1.clone())) { go(to, Step::Visit, Vec::new()) },
        Part::None => {}
    }
    focus();
    InvalidateRect(h, ptr::null(), 0);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    match m {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_SIZE => lay(h),
        WM_SETFOCUS => focus(),
        WM_NOTIFY => return list::notify(lp),
        wm::WM_SPLIT => answered(wp),
        WM_TIMER if wp == TIMER_DRAG => drag_to_pointer(h),
        WM_TIMER if wp == 4 => _ = InvalidateRect(h, ptr::null(), 0), // the easing's next frame
        WM_TIMER if wp == TIMER_TIP => {
            KillTimer(h, TIMER_TIP);
            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            ScreenToClient(h, &mut pt);
            if !tip(HOT.get()).is_empty() { ui::show_drag_hint(h, pt.x, pt.y, tip(HOT.get())); }
        }
        WM_MOUSEMOVE => {
            if dragging() { return 0; } // the timer follows the pointer
            let p = part_at(client(h).right, x, y);
            if HOT.replace(p) != p {
                ui::hide_tip(h);
                KillTimer(h, TIMER_TIP);
                if !tip(p).is_empty() { SetTimer(h, TIMER_TIP, ui::TIP_DELAY, None); }
                InvalidateRect(h, ptr::null(), 0);
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
        }
        WM_MOUSELEAVE => { HOT.set(Part::None); KillTimer(h, TIMER_TIP); ui::hide_tip(h); InvalidateRect(h, ptr::null(), 0); }
        WM_SETCURSOR if dragging() || HOT.get() == Part::Grip && wp == h as usize => { SetCursor(LoadCursorW(ptr::null_mut(), IDC_SIZEWE)); return 1; }
        WM_LBUTTONDOWN => press(h, part_at(client(h).right, x, y)),
        WM_LBUTTONUP if dragging() => { end_drag(h); ReleaseCapture(); }
        WM_CAPTURECHANGED => end_drag(h), // the capture went elsewhere: the last width stays
        // middle click on a folder row: a new tab, as in the first pane
        WM_PARENTNOTIFY if (wp & 0xFFFF) as u32 == WM_MBUTTONDOWN => {
            let mut ht: LVHITTESTINFO = std::mem::zeroed();
            ht.pt = POINT { x, y };
            MapWindowPoints(h, list_window(), &mut ht.pt, 1);
            if let Some((p, true)) = list::row(put(list_window(), LVM_SUBITEMHITTEST, 0, &mut ht as *mut _ as isize)) { tab_open(p); }
        }
        0x0319 if matches!((lp >> 16) & 0x7FF, 1 | 2) => { trail((lp >> 16) & 0x7FF == 1); return 1; } // the mouse's own back / forward buttons
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, pal().text);
            SetBkColor(wp as HDC, pal().bg);
            SetDCBrushColor(wp as HDC, pal().bg);
            return GetStockObject(DC_BRUSH) as LRESULT;
        }
        WM_DESTROY => { read::stop(); if DRAG.take().is_some() { ui::timer_precise(false); } }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_of_the_strip_is_found_where_it_is_painted() {
        CRUMBS.set(Vec::new());
        for (part, r) in head(sc(400)) { assert_eq!(part_at(sc(400), (r.left + r.right) / 2, (r.top + r.bottom) / 2), part); }
        assert_eq!(part_at(sc(400), 1, sc(200)), Part::Grip);
        assert_eq!(part_at(sc(400), sc(200), sc(200)), Part::None);
        let [.., (_, path)] = head(sc(400));
        CRUMBS.set(vec![(rect(path.left, path.top, path.left + 20, path.bottom), PathBuf::from(r"C:\"))]);
        assert_eq!(part_at(sc(400), path.left + 5, path.top + 5), Part::Crumb(0));
        assert_eq!(part_at(sc(400), path.left + 30, path.top + 5), Part::Path); // beside the parts: type a path
    }
}
