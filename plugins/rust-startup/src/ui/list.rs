//! The list. It asks for the text of a cell when it paints it, so new icons and signatures cost nothing out of sight.
use super::{LIST, STATE, ctl_h, state::{COLS, Col}};
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::Graphics::Gdi::{InvalidateRect};
use winrust_common::{style::{BAD, pal}, t};
use winrust_gui::{anim::mix, gui::*};

thread_local! {
    /// Set while we choose a row ourselves: the list reports that like a click.
    static OURS: Cell<bool> = const { Cell::new(false) };
    static IMAGES: Cell<HIMAGELIST> = const { Cell::new(0) };
}

/// The "no picture" of a list view item (commctrl.h).
const NO_IMAGE: i32 = -2;

pub fn make(parent: HWND) -> HWND {
    let style = WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | LVS_OWNERDATA | LVS_SHAREIMAGELISTS;
    let h = ctl(parent, "SysListView32", "", style, WS_EX_CLIENTEDGE, LIST);
    send(h, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as isize);
    unsafe {
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let list = ImageList_Create(cx, cy, ILC_COLOR32 | ILC_MASK, 32, 64);
        ImageList_ReplaceIcon(list, -1, LoadIconW(null_mut(), IDI_APPLICATION)); // 0: nothing better is known
        IMAGES.set(list);
        send(h, LVM_SETIMAGELIST, LVSIL_SMALL as usize, list);
    }
    h
}

/// The place of an icon in the list's pictures. The icon stays the caller's.
pub fn add_icon(icon: isize) -> Option<i32> {
    let at = if icon == 0 { -1 } else { unsafe { ImageList_ReplaceIcon(IMAGES.get(), -1, icon as HICON) } };
    (at >= 0).then_some(at)
}

fn title(col: Col) -> (&'static str, i32) {
    match col {
        Col::Name => (t!("Имя", "Name", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", ko: "이름", uk: "Ім’я"), 200),
        Col::State => (t!("Состояние", "State", ja: "状態", pt: "Estado", zh: "状态", es: "Estado", de: "Zustand", fr: "État", tr: "Durum", tw: "狀態", ko: "상태", uk: "Стан"), 130),
        Col::Publisher => (t!("Издатель", "Publisher", ja: "発行元", pt: "Editor", zh: "发布者", es: "Editor", de: "Herausgeber", fr: "Éditeur", tr: "Yayımcı", tw: "發行者", ko: "게시자", uk: "Видавець"), 170),
        Col::Place => (t!("Откуда", "Started from", ja: "起動元", pt: "Origem", zh: "启动来源", es: "Origen", de: "Herkunft", fr: "Origine", tr: "Başlatıldığı yer", tw: "來源", ko: "시작 위치", uk: "Звідки"), 220),
        Col::Command => (t!("Команда", "Command", ja: "コマンド", pt: "Comando", zh: "命令", es: "Comando", de: "Befehl", fr: "Commande", tr: "Komut", tw: "命令", ko: "명령", uk: "Команда"), 0),
    }
}

/// Makes the columns, or gives them their titles again with the arrow of the sorted one; a width the user dragged stays.
pub fn titles() {
    let (by, down) = STATE.with_borrow(|s| s.sort);
    for (i, col) in COLS.into_iter().enumerate() {
        let (name, width) = title(col);
        let mut t = w(&if col == by { format!("{name} {}", if down { "▼" } else { "▲" }) } else { name.to_string() });
        let mut c: LVCOLUMNW = unsafe { std::mem::zeroed() };
        c.mask = LVCF_TEXT;
        c.pszText = t.as_mut_ptr();
        if send(ctl_h(LIST), LVM_SETCOLUMNW, i, &c as *const _ as isize) == 0 {
            c.mask |= LVCF_WIDTH;
            c.cx = px(width);
            send(ctl_h(LIST), LVM_INSERTCOLUMNW, i, &c as *const _ as isize);
        }
    }
}

/// The last column takes what the others leave.
pub fn stretch() {
    let h = ctl_h(LIST);
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe { GetWindowRect(h, &mut r) };
    let last = COLS.len() - 1;
    let used: i32 = (0..last).map(|i| send(h, LVM_GETCOLUMNWIDTH, i, 0) as i32).sum();
    let room = r.right - r.left - unsafe { GetSystemMetrics(SM_CXVSCROLL) } - px(6) - used;
    send(h, LVM_SETCOLUMNWIDTH, last, room.max(px(240)) as isize);
}

/// After `State::arrange`: the number of rows and the chosen one.
pub fn fill() {
    let h = ctl_h(LIST);
    let (count, chosen) = STATE.with_borrow(|s| (s.count(), s.chosen_at()));
    OURS.set(true);
    send(h, LVM_SETITEMCOUNT, count, (LVSICF_NOINVALIDATEALL | LVSICF_NOSCROLL) as isize);
    if selected(h) != chosen {
        set_state(h, usize::MAX, 0);
        if let Some(i) = chosen {
            set_state(h, i, LVIS_SELECTED | LVIS_FOCUSED);
        }
    }
    OURS.set(false);
    unsafe { InvalidateRect(h, null(), 0) };
}

fn set_state(h: HWND, row: usize, state: u32) {
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    it.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
    it.state = state;
    send(h, LVM_SETITEMSTATE, row, &it as *const _ as isize);
}

/// Chooses a row as a click would and scrolls to it.
pub fn choose(row: usize) {
    set_state(ctl_h(LIST), row, LVIS_SELECTED | LVIS_FOCUSED);
    send(ctl_h(LIST), LVM_ENSUREVISIBLE, row, 0);
}

/// LVN_GETDISPINFO: text and icon of one cell.
unsafe fn give(item: &mut LVITEMW) {
    let (row, col) = (item.iItem.max(0) as usize, item.iSubItem.max(0) as usize);
    let cell = STATE.with_borrow(|s| s.row(row).zip(COLS.get(col)).map(|(r, &c)| (r.cell(c), r.image)));
    let (text, image) = cell.unwrap_or_default();
    if item.mask & LVIF_TEXT != 0 && !item.pszText.is_null() && item.cchTextMax > 0 {
        let text: Vec<u16> = text.encode_utf16().take(item.cchTextMax as usize - 1).chain([0]).collect();
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), item.pszText, text.len()) };
    }
    if item.mask & LVIF_IMAGE != 0 {
        item.iImage = if col == 0 { image.unwrap_or(0) } else { NO_IMAGE };
    }
}

/// Colours: what is off is dim, the state of a new or broken entry stands out.
fn colour(c: &mut NMLVCUSTOMDRAW) -> LRESULT {
    match c.nmcd.dwDrawStage {
        CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as LRESULT,
        CDDS_ITEMPREPAINT => CDRF_NOTIFYSUBITEMDRAW as LRESULT,
        stage if stage == CDDS_ITEMPREPAINT | CDDS_SUBITEM => {
            let (p, light) = (pal(), winrust_common::style::style().light());
            let col = COLS.get(c.iSubItem.max(0) as usize).copied();
            c.clrText = STATE.with_borrow(|s| s.row(c.nmcd.dwItemSpec).map_or(p.text, |r| match col {
                Some(Col::State) if r.entry.missing() => mix(BAD, p.text, if light { 0.35 } else { 0.15 }),
                Some(Col::Name | Col::State) if r.fresh => mix(p.accent, p.text, 0.2),
                _ if !r.entry.item.enabled => p.dim,
                _ => p.text,
            }));
            c.clrTextBk = p.bg;
            CDRF_NEWFONT as LRESULT
        }
        _ => CDRF_DODEFAULT as LRESULT,
    }
}

pub enum Event {
    Chosen(Option<usize>),
    Column(usize),
    Open,
    Key(u16),
}

/// WM_NOTIFY of the list: Ok is its result, Err something for the window to do.
pub unsafe fn notify(lp: LPARAM) -> Result<LRESULT, Event> {
    unsafe {
        match (*(lp as *const NMHDR)).code {
            LVN_GETDISPINFOW => give(&mut (*(lp as *mut NMLVDISPINFOW)).item),
            NM_CUSTOMDRAW => return Ok(colour(&mut *(lp as *mut NMLVCUSTOMDRAW))),
            LVN_ITEMCHANGED if !OURS.get() && (*(lp as *const NMLISTVIEW)).uChanged & LVIF_STATE != 0 => return Err(Event::Chosen(selected(ctl_h(LIST)))),
            LVN_COLUMNCLICK => return Err(Event::Column((*(lp as *const NMLISTVIEW)).iSubItem.max(0) as usize)),
            NM_DBLCLK => return Err(Event::Open),
            LVN_KEYDOWN => return Err(Event::Key({ (*(lp as *const NMLVKEYDOWN)).wVKey })),
            LVN_ODFINDITEMW => {
                let f = &*(lp as *const NMLVFINDITEMW);
                if f.lvfi.flags & LVFI_STRING == 0 || f.lvfi.psz.is_null() {
                    return Ok(-1);
                }
                let text = windows::core::PCWSTR(f.lvfi.psz).to_string().unwrap_or_default();
                return Ok(STATE.with_borrow(|s| s.starting_with(&text, f.iStart.max(0) as usize)).map_or(-1, |i| i as LRESULT));
            }
            _ => {}
        }
    }
    Ok(0)
}
