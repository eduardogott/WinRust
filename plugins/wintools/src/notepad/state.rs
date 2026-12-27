use super::codec::Enc;
use crate::{draw::{self, Font}, gui::*, richedit::*, theme};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{style::pal, t, tf};

#[derive(Clone)]
pub(super) struct Doc {
    pub(super) edit: isize,
    pub(super) tab: isize,
    pub(super) path: Option<PathBuf>,
    pub(super) enc: Enc,
    pub(super) lf: bool, // the file used bare \n
    // the file's bytes when it was last opened or saved here; shared, since titles and the status line clone the tab on every keystroke
    pub(super) disk: Option<Rc<[u8]>>,
    // Immutable session payload IDs currently persisted on disk; 0 means unwritten/dirty.
    pub(super) text_id: u64,
    pub(super) base_id: u64,
    /// The control is a view of a file that is too large to edit (`big`), not a text control.
    pub(super) big: bool,
}

pub(super) const SAVE_TIMER: usize = 3;
pub(super) const WM_SESSION_SYNC: u32 = winrust_common::records::notepad::WM_SYNC; // Settings sends it too

thread_local! {
    pub(super) static DOCS: RefCell<Vec<Doc>> = const { RefCell::new(Vec::new()) };
    pub(super) static CUR: Cell<usize> = const { Cell::new(0) };
    pub(super) static MAIN_H: Cell<isize> = const { Cell::new(0) };
    pub(super) static FACE: RefCell<Option<LOGFONTW>> = const { RefCell::new(None) };
    pub(super) static ZOOM: Cell<u32> = const { Cell::new(100) };
    pub(super) static BAR: Cell<isize> = const { Cell::new(0) }; // the menus, opened from the buttons under the tabs
    pub(super) static OWNS_SESSION: Cell<bool> = const { Cell::new(false) };
    pub(super) static RESTORING: Cell<bool> = const { Cell::new(false) };
    pub(super) static NEXT_DOC_ID: Cell<u64> = const { Cell::new(1) };
}

pub(super) fn alloc_payload_id() -> u64 {
    let mut id = NEXT_DOC_ID.get();
    loop {
        if id == 0 || id == u64::MAX {
            id = 1;
        }
        let next = if id >= u64::MAX - 1 { 1 } else { id + 1 };
        let in_use = DOCS.with_borrow(|all| all.iter().any(|d| d.text_id == id || d.base_id == id));
        if !in_use {
            NEXT_DOC_ID.set(next);
            return id;
        }
        id = next;
    }
}

pub(super) fn main_h() -> HWND {
    MAIN_H.get() as HWND
}

pub(super) fn doc() -> Doc {
    DOCS.with_borrow(|d| d[CUR.get()].clone())
}

pub(super) fn edit() -> HWND {
    DOCS.with_borrow(|d| d[CUR.get()].edit) as HWND
}

pub(super) fn modified(e: HWND) -> bool {
    send(e, EM_GETMODIFY, 0, 0) != 0
}

pub(super) fn name(d: &Doc) -> String {
    d.path.as_ref().and_then(|p| p.file_name()).map_or_else(|| t!("Без имени", "Untitled", tw: "未命名", uk: "Без імені", es: "Sin título").into(), |n| n.to_string_lossy().into_owned())
}

pub(super) fn titles() {
    let docs = DOCS.with_borrow(Clone::clone);
    for d in &docs {
        let label = format!("{}{}", if modified(d.edit as HWND) { "● " } else { "" }, name(d));
        if text(d.tab as HWND) != label {
            set_text(d.tab as HWND, &label);
        }
    }
    let d = doc();
    let title = format!("{}{} — {}", if modified(d.edit as HWND) { "*" } else { "" }, name(&d), t!("Блокнот", "Notepad", tw: "記事本", uk: "Блокнот", es: "Bloc de notas"));
    if text(main_h()) != title {
        set_text(main_h(), &title); // redraws the caption and tells the taskbar: not for every key
    }
    status_redraw();
}

/// The font of the text at its size on the screen.
pub(super) fn text_font() -> Font {
    let mut lf: LOGFONTW = FACE.with_borrow(|f| *f).unwrap_or_else(|| {
        let mut lf: LOGFONTW = unsafe { std::mem::zeroed() };
        let f = Font(crate::gui::font("Consolas", 11));
        unsafe { GetObjectW(f.0, size_of::<LOGFONTW>() as i32, (&mut lf as *mut LOGFONTW).cast()) };
        lf
    });
    lf.lfHeight = lf.lfHeight * ZOOM.get() as i32 / 100;
    Font(unsafe { CreateFontIndirectW(&lf) })
}

/// Said when something would change or print a file that is only shown.
pub(super) fn read_only() {
    info(main_h(), t!("Файл больше 50 МБ открыт только для чтения: можно искать, переходить к строке и копировать.", "Files over 50 MB are open for reading only: you can search, go to a line and copy.", tw: "超過 50 MB 的檔案僅供讀取：可以搜尋、跳至指定行及複製。", uk: "Файл понад 50 МБ відкрито лише для читання: можна шукати, переходити до рядка й копіювати.", es: "Los archivos de más de 50 MB se abren solo para lectura: puedes buscar, ir a una línea y copiar.", ja: "50 MB を超えるファイルは読み取り専用で開きます。検索、行への移動、コピーができます。", pt: "Arquivos com mais de 50 MB abrem somente para leitura: dá para pesquisar, ir para uma linha e copiar.", zh: "超过 50 MB 的文件以只读方式打开：可以搜索、转到指定行和复制。", de: "Dateien über 50 MB werden nur zum Lesen geöffnet: Suchen, Gehe zu Zeile und Kopieren sind möglich.", fr: "Les fichiers de plus de 50 Mo sont ouverts en lecture seule : recherche, accès à une ligne et copie sont possibles.", tr: "50 MB'den büyük dosyalar salt okunur açılır: arama yapabilir, satıra gidebilir ve kopyalayabilirsiniz.", ko: "50MB가 넘는 파일은 읽기 전용으로 열립니다. 검색, 줄 이동, 복사는 할 수 있습니다."));
}

pub(super) fn apply_font(e: HWND) {
    if super::big::is(e) {
        return super::big::restyle(e);
    }
    let f = FACE.with_borrow(|f| *f);
    let font = f.map_or_else(|| crate::gui::font("Consolas", 11), |lf| unsafe { CreateFontIndirectW(&lf) });
    let dirty = send(e, EM_GETMODIFY, 0, 0);
    // WM_SETFONT replaces RichEdit's default character format: the colour must be set again after it.
    crate::look_order::apply(
        || {
            send(e, WM_SETFONT, font as usize, 1);
            send(e, EM_SETZOOM, ZOOM.get() as usize, 100);
        },
        || crate::theme::colour(e),
    );
    send(e, EM_SETMODIFY, dirty as usize, 0);
}

// tabs on top, then the menu row, the text, the status line
pub(super) const STRIP: i32 = 42;
pub(super) const ROW: i32 = 34;
pub(super) const STATUS: i32 = 28;
pub(super) const MENUS: usize = 91; // 91..=93

pub(super) fn layout() {
    let h = main_h();
    let (cx, cy) = client(h);
    let docs = DOCS.with_borrow(Clone::clone);
    let (strip, row, status) = (px(STRIP), px(ROW), px(STATUS));
    let plus = px(36);
    let width = ((cx - plus - px(16)) / docs.len().max(1) as i32).min(px(220));
    let bar = if docs.is_empty() { 0 } else { super::find::arrange(strip + row + 1, cx) };
    let (top, high) = (strip + row + 1 + bar, cy - strip - row - 1 - bar - status);
    let numbers = if docs.is_empty() { 0 } else { super::gutter::arrange(top, high) };
    for (i, d) in docs.iter().enumerate() {
        place(d.tab as HWND, px(8) + i as i32 * width, px(8), width - px(2), strip - px(8));
        let left = if d.big { 0 } else { numbers };
        place(d.edit as HWND, left, top, cx - left, high);
    }
    place(unsafe { GetDlgItem(h, 90) }, px(10) + docs.len() as i32 * width, px(10), plus - px(4), strip - px(14));
    for i in 0..3 {
        place(unsafe { GetDlgItem(h, (MENUS + i) as i32) }, px(6) + i as i32 * px(72), strip + px(3), px(68), row - px(6));
    }
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

pub(super) fn drop_menu(i: usize) {
    let h = main_h();
    let mut r: RECT = unsafe { std::mem::zeroed() };
    unsafe {
        GetWindowRect(GetDlgItem(h, (MENUS + i) as i32), &mut r);
        let sub = GetSubMenu(BAR.get() as HMENU, i as i32);
        theme::menu_bg(sub);
        TrackPopupMenu(sub, TPM_LEFTALIGN | TPM_TOPALIGN, r.left, r.bottom + px(2), 0, h, std::ptr::null());
    }
}

/// (line and column, length, zoom, line ends, encoding) of the current tab.
pub(super) fn status_parts() -> Option<[String; 5]> {
    let d = DOCS.with_borrow(|v| v.get(CUR.get()).cloned())?;
    let e = d.edit as HWND;
    let mut sel: CHARRANGE = unsafe { std::mem::zeroed() };
    send(e, EM_EXGETSEL, 0, &mut sel as *mut _ as isize);
    let (line, col) = super::look::place_of(e, sel.cpMax);
    let mut q: GETTEXTLENGTHEX = unsafe { std::mem::zeroed() };
    (q.flags, q.codepage) = (GTL_NUMCHARS | GTL_PRECISE, 1200);
    let n = send(e, EM_GETTEXTLENGTHEX, &q as *const _ as usize, 0);
    let enc = match d.enc {
        Enc::Utf8 => "UTF-8",
        Enc::Utf8Bom => "UTF-8 BOM",
        Enc::Utf16Le => "UTF-16 LE",
        Enc::Utf16Be => "UTF-16 BE",
        Enc::Ansi => "ANSI",
    };
    let eol = if d.lf { "Unix (LF)" } else { "Windows (CRLF)" };
    if let Some([place, size]) = super::big::status(e) {
        return Some([place, size, format!("{}%", ZOOM.get()), eol.into(), enc.into()]);
    }
    let mut parts = [tf!("Стр {}, стлб {}", "Ln {}, Col {}", tw: "第 {} 行，第 {} 欄", uk: "Ряд {}, стп {}", es: "Lín {}, Col {}", line + 1, col + 1), tf!("Символов: {n}", "{n} characters", tw: "{n} 個字元", uk: "Символів: {n}", es: "{n} caracteres"), format!("{}%", ZOOM.get()), eol.into(), enc.into()];
    if let Some(n) = super::multi::count_label(e) {
        parts[0] = format!("{} · {n}", parts[0]);
    }
    Some(parts)
}

pub(super) fn status_redraw() {
    let h = main_h();
    let (cx, cy) = client(h);
    unsafe { InvalidateRect(h, &RECT { left: 0, top: cy - px(STATUS), right: cx, bottom: cy }, 0) };
}

pub(super) fn paint(h: HWND) {
    let parts = status_parts();
    draw::paint(h, |dc, r| {
        let p = pal();
        draw::fill(dc, &r, p.bg);
        draw::fill(dc, &RECT { bottom: px(STRIP), ..r }, theme::strip());
        let y = px(STRIP) + px(ROW);
        draw::fill(dc, &RECT { top: y, bottom: y + 1, ..r }, p.line);
        if super::find::is_open() {
            // the line under the bar
            let mut at = POINT { x: 0, y: 0 };
            let e = edit();
            unsafe { windows_sys::Win32::Graphics::Gdi::ClientToScreen(e, &mut at) };
            unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(h, &mut at) };
            draw::fill(dc, &RECT { top: at.y - 1, bottom: at.y, ..r }, p.line);
        }
        let s = RECT { top: r.bottom - px(STATUS), ..r };
        draw::fill(dc, &RECT { bottom: s.top + 1, ..s }, p.line);
        let Some([pos, count, zoom, eol, enc]) = parts else { return };
        let f = Font::new("Segoe UI", 9, 400);
        let one = DT_SINGLELINE | DT_VCENTER;
        let mut x = px(16);
        for part in [pos, count] {
            let w = draw::width(dc, &part, &f);
            draw::text(dc, &part, RECT { left: x, right: x + w + px(2), ..s }, p.dim, &f, DT_LEFT | one);
            x += w + px(32);
        }
        let mut x = s.right - px(16);
        for (i, part) in [enc, eol, zoom].iter().enumerate() {
            let w = draw::width(dc, part, &f);
            draw::text(dc, part, RECT { left: x - w - px(2), right: x, ..s }, p.dim, &f, DT_RIGHT | one);
            x -= w + px(16);
            if i < 2 {
                draw::fill(dc, &RECT { left: x, right: x + 1, top: s.top + px(8), bottom: s.bottom - px(7) }, p.line);
                x -= px(16);
            }
        }
    });
}

