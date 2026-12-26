//! "Tags…": a box to type new tags and the known ones to switch on and off for the selected files.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{apply::Change, names, store};
use crate::*;
use crate::form::{self, Form, Page, area};
use std::cell::Cell;
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::{GetFocus, SetFocus}};

const EDIT: usize = 101;
const ADD: usize = 102;
const LIST: usize = 103;
const STATUS: usize = 104;

#[derive(Clone, Copy, Debug, PartialEq)]
enum On { No, Some, All } // of the selected files

struct Item { tag: String, was: On, now: On }

impl Item {
    /// A click: on for all, off for all, and back to "some" if it was that.
    fn next(&self) -> On { match (self.now, self.was) { (On::All, _) => On::No, (On::No, On::Some) => On::Some, _ => On::All } }
}

struct Tags { files: usize, name: String, items: RefCell<Vec<Item>>, win: Cell<HWND> }

/// The known tags with how many of `files` have each; those in use first.
fn items(known: Vec<String>, files: &[Vec<String>]) -> Vec<Item> {
    let mut known = known;
    for t in files.iter().flatten() { if !names::has(&known, t) { known.push(t.clone()); } }
    let mut out: Vec<Item> = known.into_iter().map(|tag| {
        let n = files.iter().filter(|f| names::has(f, &tag)).count();
        let was = if n == 0 { On::No } else if n == files.len() { On::All } else { On::Some };
        Item { tag, was, now: was }
    }).collect();
    out.sort_by_key(|i| i.was == On::No); // stable: each part by name
    out
}

fn change(items: &[Item]) -> Option<Change> {
    let of = |on: On| items.iter().filter(|i| i.now == on && i.was != on).map(|i| i.tag.clone()).collect::<Vec<_>>();
    let c = Change { add: of(On::All), remove: of(On::No) };
    (!c.add.is_empty() || !c.remove.is_empty()).then_some(c)
}

fn head(files: usize, name: &str) -> String {
    if files == 1 { return name.to_string(); }
    tf!("Выбрано: {}", "{} items selected", ja: "{} 個の項目を選択", pt: "{} itens selecionados", zh: "已选择 {} 项", es: "{} elementos seleccionados", de: "{} Elemente ausgewählt", fr: "{} éléments sélectionnés", tr: "{} öğe seçildi", tw: "已選取 {} 個項目", uk: "Вибрано: {}", files)
}

fn cant(tag: &str) -> String {
    let tag: String = tag.chars().take(30).collect();
    tf!("Метка не подходит: {}", "Not a possible tag: {}", ja: "使えないタグ: {}", pt: "Etiqueta inválida: {}", zh: "标签无效：{}", es: "Etiqueta no válida: {}", de: "Als Tag nicht möglich: {}", fr: "Étiquette non valide : {}", tr: "Geçersiz etiket: {}", tw: "標籤無效：{}", uk: "Мітка не підходить: {}", tag)
}

impl Tags {
    fn control(&self, id: usize) -> HWND { unsafe { GetDlgItem(self.win.get(), id as i32) } }

    /// Takes over what is typed. False: a part of it is no tag, and stays in the box.
    fn add(&self) -> bool {
        let (good, bad) = names::typed(&form::text_of(self.control(EDIT)));
        let mut at = None;
        {
            let mut items = self.items.borrow_mut();
            for tag in good {
                let i = items.iter().position(|i| names::same(&i.tag, &tag)).unwrap_or_else(|| { items.insert(0, Item { tag, was: On::No, now: On::No }); 0 });
                items[i].now = On::All;
                at = Some(i);
            }
        }
        form::set_text(self.control(EDIT), bad.as_deref().unwrap_or(""));
        form::set_text(self.control(STATUS), &bad.as_deref().map_or_else(String::new, cant));
        self.show(at);
        bad.is_none()
    }

    fn show(&self, at: Option<usize>) {
        let list = self.control(LIST);
        unsafe {
            SendMessageW(list, LVM_SETITEMCOUNT, self.items.borrow().len(), 0);
            if let Some(i) = at { self.pick(list, i); SendMessageW(list, LVM_ENSUREVISIBLE, i, 0); }
            InvalidateRect(list, ptr::null(), 0);
        }
    }

    unsafe fn pick(&self, list: HWND, i: usize) {
        let mut it: LVITEMW = std::mem::zeroed();
        (it.state, it.stateMask) = (LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
        SendMessageW(list, LVM_SETITEMSTATE, i, &it as *const _ as isize);
    }

    fn toggle(&self, i: isize) {
        let Some(i) = usize::try_from(i).ok().filter(|&i| i < self.items.borrow().len()) else { return };
        { let item = &mut self.items.borrow_mut()[i]; item.now = item.next(); }
        unsafe { SendMessageW(self.control(LIST), LVM_REDRAWITEMS, i, i as isize) };
    }

    /// The text screen readers get; the row itself is painted by `draw`.
    unsafe fn cell(&self, it: &mut LVITEMW) {
        if it.mask & LVIF_TEXT == 0 || it.cchTextMax < 1 { return; }
        let items = self.items.borrow();
        let Some(i) = items.get(it.iItem as usize) else { return };
        let text = format!("{} {}", match i.now { On::All => "\u{2611}", On::Some => "\u{25EA}", On::No => "\u{2610}" }, i.tag);
        let wide: Vec<u16> = text.encode_utf16().take(it.cchTextMax as usize - 1).chain([0]).collect();
        ptr::copy_nonoverlapping(wide.as_ptr(), it.pszText, wide.len());
    }

    unsafe fn draw(&self, cd: &NMLVCUSTOMDRAW) -> LRESULT {
        match cd.nmcd.dwDrawStage {
            CDDS_PREPAINT => return CDRF_NOTIFYITEMDRAW as isize,
            CDDS_ITEMPREPAINT => {}
            _ => return CDRF_DODEFAULT as isize,
        }
        let (list, dc, i) = (self.control(LIST), cd.nmcd.hdc, cd.nmcd.dwItemSpec);
        let items = self.items.borrow();
        let Some(item) = items.get(i) else { return CDRF_SKIPDEFAULT as isize };
        let (p, sc) = (ui::pal(), ui::sc);
        let mut r = RECT { left: LVIR_BOUNDS as i32, ..std::mem::zeroed() };
        SendMessageW(list, LVM_GETITEMRECT, i, &mut r as *mut _ as isize);
        let selected = SendMessageW(list, LVM_GETITEMSTATE, i, LVIS_SELECTED as isize) as u32 & LVIS_SELECTED != 0;
        let mix = winrust_common::style::mix;
        ui::fill(dc, r, if !selected { ui::pill() } else if GetFocus() == list { mix(ui::pill(), p.accent, 0.26) } else { mix(ui::pill(), p.text, 0.10) }, 0);
        let side = sc(16);
        let top = (r.top + r.bottom - side) / 2;
        let b = RECT { left: r.left + sc(8), top, right: r.left + sc(8) + side, bottom: top + side };
        let inner = |n: i32| RECT { left: b.left + n, top: b.top + n, right: b.right - n, bottom: b.bottom - n };
        ui::fill(dc, b, if item.now == On::No { p.dim } else { p.accent }, sc(4));
        if item.now == On::No { ui::fill(dc, inner(sc(1).max(1)), ui::pill(), sc(3)); }
        SetBkMode(dc, TRANSPARENT as i32);
        let on = if ((p.accent & 0xFF) * 3 + ((p.accent >> 8) & 0xFF) * 6 + ((p.accent >> 16) & 0xFF)) / 10 > 150 { 0x0000_0000 } else { 0x00FF_FFFF };
        match item.now {
            On::All => {
                let pen = CreatePen(PS_SOLID, sc(2), on);
                let old = SelectObject(dc, pen as HGDIOBJ);
                let at = |x: i32, y: i32| (b.left + side * x / 16, b.top + side * y / 16);
                let ((x0, y0), (x1, y1), (x2, y2)) = (at(4, 8), at(7, 11), at(12, 5));
                MoveToEx(dc, x0, y0, ptr::null_mut());
                LineTo(dc, x1, y1);
                LineTo(dc, x2, y2);
                SelectObject(dc, old);
                DeleteObject(pen as HGDIOBJ);
            }
            On::Some => ui::fill(dc, RECT { top: b.top + side / 2 - sc(1), bottom: b.top + side / 2 + sc(1), ..inner(sc(4)) }, on, 0),
            On::No => {}
        }
        ui::text(dc, &item.tag, RECT { left: b.right + sc(10), right: r.right - sc(8), ..r }, p.text, DT_LEFT);
        CDRF_SKIPDEFAULT as isize
    }
}

impl Page for Tags {
    fn build(&self, f: &Form, w: i32, h: i32) -> HWND {
        let sc = ui::sc;
        self.win.set(f.win);
        f.label(RECT { right: w - sc(20), ..area(20, 12, 400, 20) }, &head(self.files, &self.name), 0);
        let hint = t!("Новая метка; несколько через запятую", "New tag; several with commas", ja: "新しいタグ (複数はコンマ区切り)", pt: "Nova etiqueta; várias com vírgulas", zh: "新标签；多个用逗号分隔", es: "Nueva etiqueta; varias con comas", de: "Neuer Tag; mehrere mit Komma", fr: "Nouvelle étiquette ; plusieurs avec des virgules", tr: "Yeni etiket; birden çoksa virgülle", tw: "新標籤；多個以逗號分隔", uk: "Нова мітка; кілька через кому");
        let edit = f.edit(RECT { right: w - sc(128), ..area(20, 38, 272, 32) }, EDIT, "", hint, 0);
        f.button(RECT { left: w - sc(120), right: w - sc(20), ..area(0, 38, 0, 32) }, ADD, t!("Добавить", "Add", ja: "追加", pt: "Adicionar", zh: "添加", es: "Añadir", de: "Hinzufügen", fr: "Ajouter", tr: "Ekle", tw: "新增", uk: "Додати"));
        let list = RECT { left: sc(20), top: sc(82), right: w - sc(20), bottom: h - sc(84) };
        f.list(list, LIST, &[list.right - list.left - unsafe { GetSystemMetrics(SM_CXVSCROLL) }]);
        f.label(RECT { left: sc(20), top: h - sc(78), right: w - sc(20), bottom: h - sc(58) }, "", STATUS);
        let row = |l: i32, r: i32| RECT { left: l, top: h - sc(48), right: r, bottom: h - sc(16) };
        f.button(row(w - sc(228), w - sc(128)), form::OK, "OK");
        f.button(row(w - sc(120), w - sc(20)), form::CANCEL, newfile::dialog::cancel_label());
        self.show(None);
        if !self.items.borrow().is_empty() { unsafe { self.pick(self.control(LIST), 0) }; }
        edit
    }

    fn command(&self, f: &Form, id: usize, code: u32) {
        match id {
            EDIT if code == EN_CHANGE => form::set_text(self.control(STATUS), ""),
            ADD => { self.add(); unsafe { SetFocus(self.control(EDIT)) }; }
            form::OK => {
                // Enter in the box adds what is typed; the button and an empty box are the end
                let (typed, typing) = (!form::text_of(self.control(EDIT)).trim().is_empty(), unsafe { GetFocus() } == self.control(EDIT));
                if typed && (!self.add() || typing) { return; }
                f.close(form::OK);
            }
            _ => {}
        }
    }

    fn message(&self, _f: &Form, msg: u32, _wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        if msg != WM_NOTIFY { return None; }
        unsafe {
            let n = &*(lp as *const NMHDR);
            if n.idFrom != LIST { return None; }
            match n.code {
                LVN_GETDISPINFOW => { self.cell(&mut (*(lp as *mut NMLVDISPINFOW)).item); Some(0) }
                NM_CUSTOMDRAW => Some(self.draw(&*(lp as *const NMLVCUSTOMDRAW))),
                NM_CLICK | NM_DBLCLK => { self.toggle((*(lp as *const NMITEMACTIVATE)).iItem as isize); Some(0) }
                LVN_KEYDOWN if (*(lp as *const NMLVKEYDOWN)).wVKey == 0x20 => { self.toggle(SendMessageW(n.hwndFrom, LVM_GETNEXTITEM, usize::MAX, LVNI_FOCUSED as isize)); Some(1) }
                NM_SETFOCUS | NM_KILLFOCUS => { InvalidateRect(n.hwndFrom, ptr::null(), 0); None }
                _ => None,
            }
        }
    }
}

/// These can have tags: files and folders of a drive, not parts of an archive or a phone.
pub(crate) fn can(paths: &[PathBuf]) -> bool {
    !desk() && !paths.is_empty() && !paths.iter().any(|p| !p.is_absolute() || p.parent().is_none() || sh::is_portable(p) || arc::split(p).is_some())
}

/// Shows the dialog for `paths` and changes their tags in the background.
pub(crate) fn start(h: HWND, paths: Vec<PathBuf>) {
    if !can(&paths) { return; }
    let index = store::now();
    let files: Vec<Vec<String>> = paths.iter().map(|p| p.to_str().map_or(Vec::new(), |p| index.tags(p).to_vec())).collect();
    let name = paths[0].file_name().unwrap_or_default().to_string_lossy().into_owned();
    let page = Tags { files: paths.len(), name, items: RefCell::new(items(index.all_tags(), &files)), win: Cell::new(ptr::null_mut()) };
    if form::run(h, super::caption(), 440, 460, &page) != form::OK { return; }
    if let Some(c) = change(&page.items.borrow()) { jobs::set_tags(h as isize, paths, c); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_walks_through_the_states_a_tag_can_have() {
        let v = |t: &[&str]| t.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        let mut all = items(v(&["a", "b", "c"]), &[v(&["C", "b"]), v(&["c", "new"])]);
        assert_eq!(all.iter().map(|i| (i.tag.as_str(), i.was)).collect::<Vec<_>>(), [("b", On::Some), ("c", On::All), ("new", On::Some), ("a", On::No)]);
        assert!(change(&all).is_none());
        let mut seen = Vec::new();
        for _ in 0..3 { all[0].now = all[0].next(); seen.push(all[0].now); }
        assert_eq!(seen, [On::All, On::No, On::Some]);
        assert!(change(&all).is_none()); // back where it was
        (all[1].now, all[3].now) = (all[1].next(), all[3].next());
        let c = change(&all).unwrap();
        assert_eq!((c.add, c.remove), (v(&["a"]), v(&["c"])));
    }
}
