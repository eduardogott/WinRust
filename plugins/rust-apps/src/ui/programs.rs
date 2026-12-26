//! The programs in the list: reading them, showing those that pass the filter, their icons and sizes.
use super::{Msg, flow, icons, main_window::{FILTER, LIST, STATUS, item}, post, rows::{self, Row, Sort, Source}, table};
use crate::store;
use std::{cell::{Cell, RefCell}, sync::atomic::{AtomicUsize, Ordering}};
use windows_sys::Win32::UI::Controls::*;
use winrust_common::{programs::{self, sizes}, t, tf};
use winrust_gui::gui::*;

/// Which reading of the list is the current one: older icons are dropped.
static GENERATION: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    pub static ROWS: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    pub static SORT: Cell<Sort> = const { Cell::new(Sort { col: 0, down: false }) };
    pub static SHOW_SYSTEM: Cell<bool> = const { Cell::new(false) };
    pub static IMAGES: Cell<HIMAGELIST> = const { Cell::new(0) };
    pub static LOADING: Cell<bool> = const { Cell::new(false) };
}

/// The image list the program icons go into, given to the list view.
pub fn image_list() -> HIMAGELIST {
    let images = unsafe { ImageList_Create(px(16), px(16), ILC_COLOR32 | ILC_MASK, 0, 64) };
    IMAGES.set(images);
    plain_icon();
    images
}

/// Place 0 of the image list: what a program without an icon shows.
pub fn plain_icon() {
    let images = IMAGES.get();
    unsafe {
        ImageList_Remove(images, -1);
        let icon = icons::plain();
        if !icon.is_null() {
            ImageList_ReplaceIcon(images, -1, icon);
            DestroyIcon(icon);
        }
    }
}

pub fn reload(h: HWND) {
    LOADING.set(true);
    let window = h as isize;
    std::thread::spawn(move || {
        let apps = store::list();
        post(window, Msg::Rows(rows::all(programs::entries(), apps)));
    });
    status(h);
}

pub fn status(h: HWND) {
    if flow::busy() {
        return;
    }
    let shown = send(item(h, LIST), LVM_GETITEMCOUNT, 0, 0);
    let s = if LOADING.get() {
        t!("Читаем список программ…", "Reading the list of programs…", ja: "プログラムの一覧を読み込んでいます…", pt: "Lendo a lista de programas…", zh: "正在读取程序列表…", es: "Leyendo la lista de programas…", de: "Programmliste wird gelesen…", fr: "Lecture de la liste des programmes…", tr: "Program listesi okunuyor…", tw: "正在讀取程式清單…", ko: "프로그램 목록을 읽는 중…", uk: "Читаємо список програм…").to_string()
    } else {
        tf!("Программ: {shown}", "Programs: {shown}", ja: "プログラム: {shown}", pt: "Programas: {shown}", zh: "程序：{shown}", es: "Programas: {shown}", de: "Programme: {shown}", fr: "Programmes : {shown}", tr: "Programlar: {shown}", tw: "程式數：{shown}", ko: "프로그램: {shown}", uk: "Програм: {shown}")
    };
    set_text(item(h, STATUS), &s);
}

pub fn current(h: HWND) -> Option<Row> {
    let list = item(h, LIST);
    let i = table::param(list, selected(list)?)?;
    ROWS.with_borrow(|r| r.get(i).cloned())
}

/// Puts the rows that pass the filter into the list, keeping the selected program selected.
pub fn fill(h: HWND) {
    let was = current(h);
    fill_keeping(h, was);
}

fn fill_keeping(h: HWND, was: Option<Row>) {
    let list = item(h, LIST);
    let was = was.map(|r| (r.name, r.version));
    let sort = SORT.get();
    send(list, WM_SETREDRAW, 0, 0);
    clear(list);
    let pick = ROWS.with_borrow(|rows| {
        let mut pick = 0;
        for (at, i) in rows::shown(rows, &winrust_gui::gui::text(item(h, FILTER)), SHOW_SYSTEM.get(), sort).into_iter().enumerate() {
            let r = &rows[i];
            table::add(list, i, r.icon, &[&r.name, &r.publisher, &r.version, &programs::size_text(r.kb), &programs::date_text(&r.date)]);
            if was.as_ref().is_some_and(|w| w.0 == r.name && w.1 == r.version) {
                pick = at;
            }
        }
        pick
    });
    if send(list, LVM_GETITEMCOUNT, 0, 0) > 0 {
        table::select(list, pick);
    }
    send(list, WM_SETREDRAW, 1, 0);
    table::arrow(list, 5, sort.col, sort.down);
    status(h);
}

pub fn loaded(h: HWND, mut rows: Vec<Row>) {
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    LOADING.set(false);
    plain_icon();
    for r in rows.iter_mut().filter(|r| r.kb == 0) {
        r.kb = sizes::kb_of(&r.location).unwrap_or(0);
    }
    let sources: Vec<Source> = rows.iter().map(|r| r.source.clone()).collect();
    let unknown: Vec<String> = rows.iter().filter(|r| r.kb == 0 && !r.location.is_empty()).map(|r| r.location.clone()).collect();
    // asked while the list and the rows still belong together
    let was = current(h);
    ROWS.set(rows);
    fill_keeping(h, was);
    let (window, side) = (h as isize, px(16));
    std::thread::spawn(move || icons::load(sources, side, |i, icon| GENERATION.load(Ordering::Relaxed) == generation && post(window, Msg::Icon(generation, i, icon as isize))));
    sizes::measure(unknown.iter().map(String::as_str), move || {
        post(window, Msg::Sizes);
    });
}

pub fn icon(h: HWND, generation: usize, row: usize, icon: HICON) {
    if generation == GENERATION.load(Ordering::Relaxed) {
        let image = unsafe { ImageList_ReplaceIcon(IMAGES.get(), -1, icon) };
        if image >= 0 {
            ROWS.with_borrow_mut(|r| r.get_mut(row).map(|r| r.icon = image));
            let list = item(h, LIST);
            if let Some(at) = table::find(list, row) {
                table::set_image(list, at, image);
            }
        }
    }
    unsafe { DestroyIcon(icon) };
}

pub fn measured(h: HWND) {
    ROWS.with_borrow_mut(|rows| {
        for r in rows.iter_mut().filter(|r| r.kb == 0) {
            r.kb = sizes::kb_of(&r.location).unwrap_or(0);
        }
    });
    fill(h);
}
