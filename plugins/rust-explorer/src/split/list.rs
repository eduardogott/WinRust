//! The second pane's list: its columns, rows and notifications.
use super::*;
use super::read::{Step, go, named, sort_by, up};

const WM_MOUSELEAVE: u32 = 0x02A3; // not exported under the enabled features
const HDS_NOSIZING: isize = 0x0800;

thread_local! { static HOT: Cell<isize> = const { Cell::new(-1) }; } // the row under the pointer

pub(super) unsafe fn create(win: HWND) -> HWND {
    let list = CreateWindowExW(0, w("SysListView32").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | LVS_REPORT | LVS_OWNERDATA | LVS_SHOWSELALWAYS | LVS_SHAREIMAGELISTS, 0, 0, 0, 0, win, ptr::null_mut(), GetModuleHandleW(ptr::null()), ptr::null());
    put(list, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize);
    if single_click() { put(list, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_ONECLICKACTIVATE as usize, LVS_EX_ONECLICKACTIVATE as isize); }
    put(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, ui::small_icons());
    let titles = [
        t!("Имя", "Name", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім'я"),
        "", // the date's and the size's follow what is shown (`drive_columns`)
        t!("Тип", "Type", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", tr: "Tür", tw: "類型", ko: "유형", uk: "Тип"),
        "",
    ];
    for (i, title) in titles.into_iter().enumerate() { col(list, i as i32, title, 0); }
    look(list);
    SetWindowSubclass(list, Some(sub), 1, 0);
    let _ = sh::register_drop(list as _, GetParent(win) as isize);
    list
}

pub(super) unsafe fn look(list: HWND) {
    ui::list_look(list, ui::list_fonts().0);
    let hdr = put(list, LVM_GETHEADER, 0, 0) as HWND;
    SetWindowLongPtrW(hdr, GWL_STYLE, GetWindowLongPtrW(hdr, GWL_STYLE) | HDS_NOSIZING); // the widths follow the pane
    fit(list);
}

/// Widths of name, date, type and size (DIP) for `w`: the least telling columns go first when the pane gets narrow.
fn widths(w: i32) -> [i32; 4] {
    let (date, kind, size) = (140, 120, 90);
    let least = 170; // of the name
    let (date, kind, size) = match w - least {
        r if r >= date + kind + size => (date, kind, size),
        r if r >= date + size => (date, 0, size),
        r if r >= size => (0, 0, size),
        _ => (0, 0, 0),
    };
    [(w - date - kind - size).max(0), date, kind, size]
}

pub(super) unsafe fn fit(list: HWND) {
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    if cr.right <= 0 { return; }
    let room = ui::columns_right(cr.right);
    let mut px = widths(room * 96 / ui::sc(96)).map(ui::sc);
    px[0] = (room - px[1] - px[2] - px[3]).max(0);
    SendMessageW(list, WM_SETREDRAW, 0, 0);
    for (k, cx) in px.into_iter().enumerate() { put(list, LVM_SETCOLUMNWIDTH, k, cx as isize); }
    SendMessageW(list, WM_SETREDRAW, 1, 0);
    RedrawWindow(list, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}

/// Shows the pane's new rows and selects `keep`. `same`: the folder read again, so the list stays where it was scrolled to.
pub(super) fn fill(same: bool, keep: &[String]) {
    let Some((list, n, picked, drives)) = with(|s| (s.list, s.rows.len(), named(&s.rows, keep), this_pc(&s.dir))) else { return };
    unsafe {
        let mut it: LVITEMW = std::mem::zeroed();
        it.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        put(list, LVM_SETITEMSTATE, usize::MAX, &it as *const _ as isize);
        HOT.set(-1);
        ui::drive_columns(list, drives);
        put(list, LVM_SETITEMCOUNT, n, if same { 2 } else { 0 }); // LVSICF_NOSCROLL
        for (k, &i) in picked.iter().enumerate() {
            it.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
            it.state = LVIS_SELECTED | if k == 0 { LVIS_FOCUSED } else { 0 };
            put(list, LVM_SETITEMSTATE, i, &it as *const _ as isize);
        }
        if let Some(&i) = picked.first() { if !same { put(list, LVM_SETSELECTIONMARK, 0, i as isize); put(list, LVM_ENSUREVISIBLE, i, 0); } }
        else if !same && n > 0 {
            put(list, LVM_ENSUREVISIBLE, 0, 0);
            it.stateMask = LVIS_FOCUSED;
            it.state = LVIS_FOCUSED;
            put(list, LVM_SETITEMSTATE, 0, &it as *const _ as isize); // the arrow keys start here
        }
        fit(list); // the scroll bar may have come or gone
        redraw();
    }
}

fn selected_rows(list: HWND) -> Vec<usize> {
    let (mut v, mut i) = (Vec::new(), -1isize);
    loop {
        i = put(list, LVM_GETNEXTITEM, i as usize, LVNI_SELECTED as isize);
        let Ok(k) = usize::try_from(i) else { return v };
        v.push(k);
    }
}

pub(super) fn selected_names() -> Vec<String> {
    let sel = selected_rows(list_window());
    with(|s| sel.iter().filter_map(|&i| s.rows.get(i)).map(|r| r.name.clone()).collect()).unwrap_or_default()
}

/// Full paths of the selected rows; none in This PC, whose drives cannot be copied, renamed or deleted.
pub(crate) fn selected() -> Vec<PathBuf> {
    let here = dir();
    if this_pc(&here) { return Vec::new(); }
    selected_names().iter().map(|n| exact::row_path(&here, n)).collect()
}

/// How many rows, how many of them selected and their size.
pub(super) fn totals() -> (usize, usize, u64) {
    let sel = selected_rows(list_window());
    with(|s| (s.rows.len(), sel.len(), sel.iter().filter_map(|&i| s.rows.get(i)).filter(|r| r.size != SIZE_UNKNOWN).fold(0u64, |a, r| a.saturating_add(r.size)))).unwrap_or_default()
}

pub(super) fn row(i: isize) -> Option<(PathBuf, bool)> {
    let i = usize::try_from(i).ok()?;
    with(|s| s.rows.get(i).map(|r| (exact::row_path(&s.dir, &r.name), r.dir))).flatten()
}

/// The folder or program a drop on row `i` goes to.
pub(crate) fn drop_row(i: isize) -> Option<(PathBuf, bool)> { row(i).filter(|(p, is_dir)| *is_dir || sh::takes_files(p)) }

/// "Open" of a menu, in the pane the menu belongs to.
pub(crate) unsafe fn open_row(h: HWND, p: &Path) {
    let is = |dir: &Path, rows: &[Row]| rows.iter().any(|r| r.dir && exact::row_path(dir, &r.name) == p);
    if current() { return open(p.to_path_buf(), with(|s| is(&s.dir, &s.rows)).unwrap_or(false)); }
    activate(h, p.to_path_buf(), p.is_dir() || ST.with_borrow(|st| is(&st.dir, &st.rows)));
}

/// Opens a row: folders and archives in this pane, everything else as the first pane does.
pub(super) unsafe fn open(p: PathBuf, is_dir: bool) {
    let h = main_window();
    if is_dir { return go(p, Step::Visit, Vec::new()); }
    let p = match real_paths(std::slice::from_ref(&p)) { Ok(mut v) if v.len() == 1 => v.remove(0), Ok(_) => return, Err(e) => return warn(h, &e) };
    if opens_as_folder(&p) { go(p, Step::Visit, Vec::new()) } else { activate(h, p, false) }
}

pub(super) unsafe fn notify(lp: LPARAM) -> LRESULT {
    let nm = &*(lp as *const NMHDR);
    let list = list_window();
    if nm.hwndFrom != list { return 0; }
    match nm.code {
        NM_CUSTOMDRAW => return draw(lp),
        LVN_GETDISPINFOW => {
            let it = &mut (*(lp as *mut NMLVDISPINFOW)).item;
            let known = with(|s| usize::try_from(it.iItem).ok().and_then(|i| s.rows.get(i)).map(|r| {
                let text = if this_pc(&s.dir) { ui::drive_text(&r.name, it.iSubItem) } else {
                    match it.iSubItem { 0 => shown_name(&r.name, false), 1 => date_text(r.time), 2 => type_text(&r.name, r.dir), _ if r.size == SIZE_UNKNOWN => String::new(), _ => size_text(r.size) }
                };
                (text, r.icon, r.name.clone(), r.dir)
            })).flatten();
            let Some((text, icon, name, is_dir)) = known else { return 0 };
            if it.mask & LVIF_TEXT != 0 && it.cchTextMax > 0 {
                let u: Vec<u16> = text.encode_utf16().take(handlers::utf16_prefix_len(&text, it.cchTextMax as usize - 1)).collect();
                ptr::copy_nonoverlapping(u.as_ptr(), it.pszText, u.len());
                *it.pszText.add(u.len()) = 0;
            }
            if it.mask & LVIF_IMAGE != 0 { it.iImage = if icon >= 0 { icon } else { type_icon(&name, is_dir) }; }
        }
        LVN_ODFINDITEMW => {
            let f = &*(lp as *const NMLVFINDITEMW);
            if f.lvfi.flags & (LVFI_STRING | LVFI_PARTIAL) == 0 || f.lvfi.psz.is_null() { return -1; }
            let typed = wstr(f.lvfi.psz);
            let start = usize::try_from(f.iStart).unwrap_or(0);
            let hit = with(|s| {
                let drives = this_pc(&s.dir);
                find_row(s.rows.len(), start, &typed, |i| s.rows.get(i).into_iter().flat_map(move |r| [Some(shown_name(&r.name, false)), drives.then(|| ui::drive_text(&r.name, 0))]).flatten())
            }).flatten();
            return hit.map_or(-1, |i| i as LRESULT);
        }
        LVN_ITEMACTIVATE => {
            let a = &*(lp as *const NMITEMACTIVATE);
            if a.uKeyFlags & 6 != 0 && single_click() { return 0; } // Ctrl / Shift clicks only extend the selection
            if let Some((p, is_dir)) = row(a.iItem as isize) { open(p, is_dir); }
        }
        NM_CLICK | NM_DBLCLK => {
            let a = &*(lp as *const NMITEMACTIVATE);
            if a.iItem < 0 && (nm.code == NM_CLICK) == single_click() { up(); } // on empty space: one folder up, as in the first pane
        }
        NM_RCLICK => {
            let a = &*(lp as *const NMITEMACTIVATE);
            let mut at = a.ptAction;
            ClientToScreen(list, &mut at);
            keys::menu(a.iItem as isize, at);
            return 1; // else WM_CONTEXTMENU opens a second menu
        }
        LVN_COLUMNCLICK => sort_by((*(lp as *const NMLISTVIEW)).iSubItem.max(0) as usize),
        LVN_BEGINDRAG => {
            let h = main_window();
            let paths = match real_paths(&selected()) { Ok(p) => p, Err(e) => { warn(h, &e); return 0; } };
            if !paths.is_empty() {
                let _ = sh::drag(h, list as _, &paths);
                reload(h); // both panes: the files may have left this one or arrived in the other
            }
        }
        LVN_ITEMCHANGED | LVN_ODSTATECHANGED => window::status_dirty(),
        _ => {}
    }
    0
}

unsafe fn draw(lp: LPARAM) -> LRESULT {
    let cd = &*(lp as *const NMLVCUSTOMDRAW);
    let (list, dc) = (cd.nmcd.hdr.hwndFrom, cd.nmcd.hdc);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize,
        CDDS_POSTPAINT => {
            let mut hr: RECT = std::mem::zeroed();
            GetClientRect(put(list, LVM_GETHEADER, 0, 0) as HWND, &mut hr);
            ui::draw_rest(list, dc, cr, hr.bottom, ui::empty_text);
            CDRF_DODEFAULT as isize
        }
        CDDS_ITEMPREPAINT => {
            let i = cd.nmcd.dwItemSpec;
            let Some((r, path, drives)) = with(|s| s.rows.get(i).map(|r| (r.clone(), s.dir.join(&r.name), this_pc(&s.dir)))).flatten() else { return CDRF_DODEFAULT as isize };
            let mut at = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
            put(list, LVM_GETITEMRECT, i, &mut at as *mut _ as isize);
            ui::fill(dc, RECT { left: 0, right: cr.right, ..at }, ui::listbg(), 0);
            let icon = if r.icon >= 0 { r.icon } else { type_icon(&r.name, r.dir) };
            let clip = if clipcue::any() { clipcue::state(&path) } else { clipcue::NONE };
            let tags = if drives { String::new() } else { path.parent().map_or_else(String::new, |d| crate::tags::shown(d, &r.name)) };
            let look = ui::RowLook { tags, name: &r.name, is_dir: r.dir, time: r.time, size: r.size, icon, clip, drives, hot: HOT.get() == i as isize, edit: false };
            ui::draw_row(list, dc, at, ui::columns_right(cr.right), &look, ui::sel_focus(list, i));
            CDRF_SKIPDEFAULT as isize
        }
        _ => CDRF_DODEFAULT as isize,
    }
}

/// The header (drawn by the same hand as the first pane's), the row under the pointer and which pane has the keyboard.
unsafe extern "system" fn sub(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match m {
        WM_NOTIFY => {
            let nm = &*(lp as *const NMCUSTOMDRAW);
            let hdr = SendMessageW(h, LVM_GETHEADER, 0, 0) as HWND;
            if nm.hdr.hwndFrom == hdr && nm.hdr.code == NM_CUSTOMDRAW { return ui::header_draw(hdr, nm, with(|s| (!this_pc(&s.dir)).then_some(s.sort)).flatten()); }
        }
        WM_MOUSEMOVE => {
            let mut ht: LVHITTESTINFO = std::mem::zeroed();
            ht.pt = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
            let i = SendMessageW(h, LVM_HITTEST, 0, &mut ht as *mut _ as isize);
            let old = HOT.replace(i);
            if old != i {
                ui::redraw_row(h, old);
                ui::redraw_row(h, i);
                TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
            }
        }
        WM_MOUSELEAVE => ui::redraw_row(h, HOT.replace(-1)),
        WM_SETFOCUS => { set_current(true); redraw(); }
        WM_KILLFOCUS => redraw(), // the selection is accent-coloured only while the list has the focus
        _ => {}
    }
    DefSubclassProc(h, m, wp, lp)
}

#[cfg(test)]
mod tests {
    use super::widths;

    #[test]
    fn a_narrow_pane_drops_the_least_telling_columns_first() {
        assert_eq!(widths(700), [350, 140, 120, 90]);
        assert_eq!(widths(520), [170, 140, 120, 90]);
        assert_eq!(widths(519), [289, 140, 0, 90]); // no room for the type
        assert_eq!(widths(400), [170, 140, 0, 90]);
        assert_eq!(widths(399), [309, 0, 0, 90]);
        assert_eq!(widths(200), [200, 0, 0, 0]);
        for w in 0..900 { assert_eq!(widths(w).iter().sum::<i32>(), w); } // never wider than the pane
    }
}
