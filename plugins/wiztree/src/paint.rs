//! Draws the window: the path and the two tabs above, the map or a list, the hint line below.
use crate::{layout::{APP, App, OTHER, View, color, other, page, rgb, squarify}, list, texts::{footer_hint, footer_text}, wide};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::GetClientRect};
use winrust_common::{backbuf::BackBuffer, mft::{human, path_of}, shortcuts::{Action, get}, style::pal, t};

pub(crate) const ONE: u32 = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;

/// The off-screen frame being drawn.
pub(crate) struct Canvas { dc: HDC, screen: HDC, pub(crate) w: i32, pub(crate) h: i32 }

impl Canvas {
    pub(crate) fn fill(&self, r: &RECT, c: u32) {
        unsafe {
            let b = CreateSolidBrush(c);
            FillRect(self.dc, r, b);
            DeleteObject(b as _);
        }
    }

    pub(crate) fn frame(&self, r: &RECT, c: u32) {
        unsafe {
            let b = CreateSolidBrush(c);
            FrameRect(self.dc, r, b);
            DeleteObject(b as _);
        }
    }

    pub(crate) fn text(&self, s: &str, mut r: RECT, c: u32, fmt: u32) {
        unsafe {
            SetTextColor(self.dc, c);
            DrawTextW(self.dc, wide(s).as_ptr(), -1, &mut r, fmt);
        }
    }

    /// False outside the update region: a hover repaints two cells, not the whole map.
    fn visible(&self, r: &RECT) -> bool { unsafe { RectVisible(self.screen, r) != 0 } }
}

pub(crate) unsafe fn paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        thread_local!(static FRAME: BackBuffer = const { BackBuffer::new() });
        let mem = FRAME.with(|f| f.get(dc, rc.right, rc.bottom));
        APP.with_borrow_mut(|a| draw(a, mem, dc, rc));
        FRAME.with(|f| f.show(dc, &rc));
        EndPaint(hwnd, &ps);
    }
}

/// The whole window on `mem`; `screen` only says what needs drawing.
pub(crate) unsafe fn draw(a: &mut App, mem: HDC, screen: HDC, rc: RECT) {
    let c = Canvas { dc: mem, screen, w: rc.right, h: rc.bottom };
    let (k, (top, bot)) = (a.k(), a.bars());
    c.fill(&rc, pal().bg);
    unsafe {
        SelectObject(mem, a.font as _);
        SetBkMode(mem, TRANSPARENT as _);
    }
    a.cells.clear();
    let (head, foot) = match (&a.tree, a.view) {
        (None, _) => (format!("{}:", a.drive), a.status.clone()),
        (_, View::Map) => map(a, &c),
        _ => list::draw(a, &c),
    };
    let tabs = a.tabs(c.w);
    c.text(&head, RECT { left: (12.0 * k) as i32, top: 0, right: tabs[0].left - (8.0 * k) as i32, bottom: top }, pal().accent, ONE);
    for (n, (r, name)) in tabs.iter().zip([t!("Карта", "Map", ja: "マップ", pt: "Mapa", zh: "地图", es: "Mapa", de: "Karte", fr: "Carte", tr: "Harita", tw: "地圖", ko: "지도", uk: "Карта"),
        t!("Типы файлов", "File types", ja: "ファイルの種類", pt: "Tipos de arquivo", zh: "文件类型", es: "Tipos de archivo", de: "Dateitypen", fr: "Types de fichiers", tr: "Dosya türleri", tw: "檔案類型", ko: "파일 형식", uk: "Типи файлів")]).enumerate() {
        let on = (a.view != View::Map) == (n == 1);
        if on { c.fill(r, pal().active); }
        c.text(name, *r, if on { pal().text } else { pal().dim }, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
    }
    c.text(&foot, RECT { left: (12.0 * k) as i32, top: c.h - bot, right: c.w - 12, bottom: c.h }, pal().dim, ONE);
}

/// The treemap. Returns the texts above and below it.
fn map(a: &mut App, c: &Canvas) -> (String, String) {
    let (k, (top, bot)) = (a.k(), a.bars());
    let Some(t) = &a.tree else { return Default::default() };
    let mut head = path_of(&t.recs, a.cur, a.drive).0;
    let view = a.page.get_or_insert_with(|| page(t, a.cur, a.offset));
    let label = other(view.count);
    let pad = 8.0 * k;
    for (id, r) in squarify(&view.items, (pad, top as f64, c.w as f64 - 2.0 * pad, (c.h - top - bot) as f64 - pad)) {
        a.cells.push((RECT { left: r[0] as i32, top: r[1] as i32, right: r[2] as i32, bottom: r[3] as i32 }, id));
    }
    for (n, (cell, id)) in a.cells.iter().enumerate() {
        if !c.visible(cell) { continue; }
        let (name, size, tint) = if *id == OTHER {
            (&label, view.rest, rgb(86, 99, 121))
        } else {
            let rec = &t.recs[id];
            (&rec.name, t.tot[id], color(&rec.name, rec.dir))
        };
        let inner = RECT { left: cell.left + 1, top: cell.top + 1, right: cell.right - 1, bottom: cell.bottom - 1 };
        c.fill(&inner, tint);
        if a.hot == Some(n) { c.frame(&inner, rgb(255, 255, 255)); }
        if inner.right - inner.left > (70.0 * k) as i32 && inner.bottom - inner.top > (34.0 * k) as i32 {
            let r = RECT { left: inner.left + 6, top: inner.top + 4, right: inner.right - 4, bottom: inner.bottom - 2 };
            c.text(&format!("{}\n{}", name, human(size)), r, rgb(255, 255, 255), DT_LEFT | DT_TOP | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX);
        }
    }
    if a.offset != 0 {
        let bytes: u64 = view.items.iter().map(|i| i.1).sum();
        head = format!("{head}    {}    {}", other(t.shown(a.cur).len() - a.offset), human(bytes));
    } else {
        head = format!("{head}    {}", human(t.size(a.cur))); // ROOT has its total too: no walk on every repaint
    }
    let hover = a.hot.and_then(|n| a.cells.get(n)).map(|(_, id)| {
        if *id == OTHER { format!("{label}    {}", human(view.rest)) }
        else { format!("{}    {}", path_of(&t.recs, *id, a.drive).0, human(t.tot[id])) }
    });
    let foot = footer_text(&a.status, hover, || {
        footer_hint(get(Action::DiskUp), get(Action::DiskNextDrive), get(Action::DiskRefresh), get(Action::DiskDelete), get(Action::DiskTypes))
    });
    (head, foot)
}
