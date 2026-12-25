//! The dialog of "Rename several…".
#![allow(unsafe_op_in_unsafe_fn)]
use super::{plan::{Case, Item, Mark, Rules, check, key, new_name}, *};
use crate::form::{self, Form, Look, Page, area};
use std::{cell::{Cell, RefCell}, collections::HashSet};

const PATTERN: usize = 101;
const START: usize = 102;
const FIND: usize = 103;
const WITH: usize = 104;
const EXT: usize = 105;
const MATCH: usize = 106;
const CASE: usize = 107;
const EXT_CASE: usize = 108;
const LIST: usize = 109;
const STATUS: usize = 110;
const FIRST: usize = 111;

pub(super) enum Answer { Names(Vec<(PathBuf, PathBuf)>), First, Cancel }

struct Source { path: PathBuf, dir: String, name: String, folder: bool }

struct Rename {
    items: Vec<Source>,
    names: RefCell<Vec<(String, Mark)>>,
    taken: RefCell<HashSet<(String, String)>>, // the names in the folders, once they are read
    match_case: Cell<bool>,
    case: Cell<Case>,
    ext_case: Cell<Case>,
    ok: Cell<bool>,
}

/// Every name in the folders of the selection, read away from the window: a preview cannot ask the disk at each key.
pub(crate) type Names = HashSet<(String, String)>;

fn read_names(dirs: Vec<PathBuf>, to: isize) {
    std::thread::spawn(move || {
        let mut all = Names::new();
        for d in &dirs {
            let shown = d.to_string_lossy();
            for e in exact::read_dir(d).into_iter().flatten().flatten() { all.insert(key(&shown, &e.file_name().to_string_lossy())); }
        }
        let _ = wm::NAMES.post(to, all);
    });
}

fn case_label(c: Case) -> &'static str {
    match c {
        Case::Keep => t!("Регистр: как есть", "Case: unchanged", ja: "大/小文字: そのまま", pt: "Letras: como estão", zh: "大小写：不变", es: "Letras: sin cambios", de: "Schreibung: unverändert", fr: "Casse : inchangée", tr: "Harfler: aynı", tw: "大小寫：不變", uk: "Регістр: без змін"),
        Case::Lower => t!("регистр: строчные", "case: lower", ja: "小文字", pt: "letras: minúsculas", zh: "大小写：小写", es: "letras: minúsculas", de: "schreibung: klein", fr: "casse : minuscules", tr: "harfler: küçük", tw: "大小寫：小寫", uk: "регістр: малі"),
        Case::Upper => t!("РЕГИСТР: ПРОПИСНЫЕ", "CASE: UPPER", ja: "大文字", pt: "LETRAS: MAIÚSCULAS", zh: "大小写：大写", es: "LETRAS: MAYÚSCULAS", de: "SCHREIBUNG: GROSS", fr: "CASSE : MAJUSCULES", tr: "HARFLER: BÜYÜK", tw: "大小寫：大寫", uk: "РЕГІСТР: ВЕЛИКІ"),
        Case::Title => t!("Регистр: Каждое Слово", "Case: Each Word", ja: "単語の先頭を大文字", pt: "Letras: Cada Palavra", zh: "大小写：单词首字母大写", es: "Letras: Cada Palabra", de: "Schreibung: Jedes Wort", fr: "Casse : Chaque Mot", tr: "Harfler: Her Sözcük", tw: "大小寫：字首大寫", uk: "Регістр: Кожне Слово"),
    }
}

fn ext_label(c: Case) -> &'static str {
    match c {
        Case::Lower => ".txt",
        Case::Upper => ".TXT",
        _ => t!("Расширение как есть", "Extension as it is", ja: "拡張子はそのまま", pt: "Extensão como está", zh: "扩展名不变", es: "Extensión sin cambios", de: "Endung unverändert", fr: "Extension inchangée", tr: "Uzantı aynı", tw: "副檔名不變", uk: "Розширення без змін"),
    }
}

fn mark_label(m: Mark) -> &'static str {
    match m {
        Mark::New => "",
        Mark::Same => t!("без изменений", "unchanged", ja: "変更なし", pt: "sem alteração", zh: "不变", es: "sin cambios", de: "unverändert", fr: "inchangé", tr: "değişmedi", tw: "不變", uk: "без змін"),
        Mark::Taken => t!("имя занято", "name is taken", ja: "名前が重複", pt: "nome já usado", zh: "名称已被占用", es: "nombre ya usado", de: "Name vergeben", fr: "nom déjà pris", tr: "ad kullanılıyor", tw: "名稱已被使用", uk: "ім'я зайняте"),
        Mark::Illegal => t!("недопустимое имя", "not allowed", ja: "使えない名前", pt: "nome inválido", zh: "名称无效", es: "nombre no válido", de: "nicht erlaubt", fr: "nom non valide", tr: "geçersiz ad", tw: "名稱無效", uk: "неприпустиме ім'я"),
    }
}

fn status_text(changed: usize, bad: usize) -> String {
    if bad > 0 { return tf!("Нельзя использовать имён: {}", "{} names cannot be used", ja: "使えない名前: {} 個", pt: "{} nomes não podem ser usados", zh: "{} 个名称无法使用", es: "{} nombres no se pueden usar", de: "{} Namen sind nicht möglich", fr: "{} noms ne peuvent pas être utilisés", tr: "{} ad kullanılamaz", tw: "{} 個名稱無法使用", uk: "Не можна використати імен: {}", bad); }
    tf!("Будет переименовано: {}", "{} will be renamed", ja: "{} 個の名前を変更します", pt: "{} serão renomeados", zh: "将重命名 {} 个", es: "Se cambiarán {} nombres", de: "{} werden umbenannt", fr: "{} seront renommés", tr: "{} öğe yeniden adlandırılacak", tw: "將重新命名 {} 個", uk: "Буде перейменовано: {}", changed)
}

impl Rename {
    unsafe fn rules(&self, win: HWND) -> Rules {
        let text = |id: usize| form::text_of(GetDlgItem(win, id as i32));
        Rules {
            pattern: text(PATTERN), start: text(START).trim().parse().unwrap_or(1), find: text(FIND), with: text(WITH), ext: text(EXT),
            match_case: self.match_case.get(), case: self.case.get(), ext_case: self.ext_case.get(),
        }
    }

    /// Makes the names again after a field changed.
    unsafe fn update(&self, f: &Form) {
        let rules = self.rules(f.win);
        let new: Vec<String> = self.items.iter().enumerate().map(|(i, s)| new_name(&rules, &s.name, s.folder, i)).collect();
        let items: Vec<Item> = self.items.iter().zip(&new).map(|(s, new)| Item { dir: &s.dir, old: &s.name, new }).collect();
        let marks = check(&items, &self.taken.borrow());
        let bad = marks.iter().filter(|m| matches!(m, Mark::Taken | Mark::Illegal)).count();
        let changed = marks.iter().filter(|m| **m != Mark::Same).count();
        *self.names.borrow_mut() = new.into_iter().zip(marks).collect();
        self.ok.set(bad == 0 && changed > 0);
        form::set_text(GetDlgItem(f.win, STATUS as i32), &status_text(changed, bad));
        windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(GetDlgItem(f.win, form::OK as i32), self.ok.get() as i32);
        InvalidateRect(GetDlgItem(f.win, LIST as i32), ptr::null(), 0);
    }

    /// The text of a cell of the preview: old name, new name, what is wrong.
    unsafe fn cell(&self, it: &mut LVITEMW) {
        if it.mask & LVIF_TEXT == 0 || it.cchTextMax < 1 { return; }
        let (Some(s), names) = (self.items.get(it.iItem as usize), self.names.borrow()) else { return };
        let Some((new, mark)) = names.get(it.iItem as usize) else { return };
        let text = match it.iSubItem { 0 => &s.name, 1 => new, _ => mark_label(*mark) };
        let wide: Vec<u16> = text.encode_utf16().take(it.cchTextMax as usize - 1).chain([0]).collect();
        ptr::copy_nonoverlapping(wide.as_ptr(), it.pszText, wide.len());
    }

    unsafe fn color(&self, cd: &mut NMLVCUSTOMDRAW) -> LRESULT {
        match cd.nmcd.dwDrawStage {
            CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as isize,
            CDDS_ITEMPREPAINT => {
                let mark = self.names.borrow().get(cd.nmcd.dwItemSpec).map_or(Mark::Same, |n| n.1);
                cd.clrTextBk = ui::pill();
                cd.clrText = match mark { Mark::New => ui::pal().text, Mark::Same => ui::pal().dim, _ => winrust_common::style::mix(newfile::dialog::ERROR_RED, ui::pal().text, 0.25) };
                CDRF_DODEFAULT as isize
            }
            _ => CDRF_DODEFAULT as isize,
        }
    }
}

impl Page for Rename {
    fn build(&self, f: &Form, w: i32, h: i32) -> HWND {
        let sc = ui::sc;
        let right = |mut r: RECT| { r.right = w - sc(24); r };
        let half = (w - sc(60)) / 2;
        f.label(area(24, 14, 400, 20), t!("Новое имя: {name} = прежнее имя, {n} = номер, {n:3} = 001", "New name: {name} = old name, {n} = number, {n:3} = 001", ja: "新しい名前: {name} = 元の名前、{n} = 番号、{n:3} = 001", pt: "Novo nome: {name} = nome atual, {n} = número, {n:3} = 001", zh: "新名称：{name} = 原名称，{n} = 序号，{n:3} = 001", es: "Nombre nuevo: {name} = nombre actual, {n} = número, {n:3} = 001", de: "Neuer Name: {name} = alter Name, {n} = Nummer, {n:3} = 001", fr: "Nouveau nom : {name} = nom actuel, {n} = numéro, {n:3} = 001", tr: "Yeni ad: {name} = eski ad, {n} = sayı, {n:3} = 001", tw: "新名稱：{name} = 原名稱，{n} = 序號，{n:3} = 001", uk: "Нове ім'я: {name} = старе ім'я, {n} = номер, {n:3} = 001"), 0);
        let pattern = f.edit(area(24, 36, 456, 32), PATTERN, "{name}", "{name}", 0);
        f.label(area(492, 14, 124, 20), t!("Начать с", "Start at", ja: "開始番号", pt: "Começar em", zh: "起始编号", es: "Empezar en", de: "Beginnen bei", fr: "Commencer à", tr: "Başlangıç", tw: "起始編號", uk: "Почати з"), 0);
        f.edit(right(area(492, 36, 124, 32)), START, "1", "1", ES_NUMBER);
        let second = |mut r: RECT| { r.left = sc(36) + half; r.right = w - sc(24); r };
        let first = |mut r: RECT| { r.right = sc(24) + half; r };
        f.label(first(area(24, 78, 280, 20)), t!("Найти", "Find", ja: "検索する文字列", pt: "Localizar", zh: "查找", es: "Buscar", de: "Suchen", fr: "Rechercher", tr: "Bul", tw: "尋找", uk: "Знайти"), 0);
        f.edit(first(area(24, 100, 280, 32)), FIND, "", "", 0);
        f.label(second(area(24, 78, 280, 20)), t!("Заменить на", "Replace with", ja: "置換後の文字列", pt: "Substituir por", zh: "替换为", es: "Reemplazar por", de: "Ersetzen durch", fr: "Remplacer par", tr: "Şununla değiştir", tw: "取代為", uk: "Замінити на"), 0);
        f.edit(second(area(24, 100, 280, 32)), WITH, "", "", 0);
        f.label(area(24, 142, 110, 20), t!("Расширение", "Extension", ja: "拡張子", pt: "Extensão", zh: "扩展名", es: "Extensión", de: "Endung", fr: "Extension", tr: "Uzantı", tw: "副檔名", uk: "Розширення"), 0);
        f.edit(area(24, 164, 110, 32), EXT, "", t!("как есть", "as it is", ja: "そのまま", pt: "como está", zh: "不变", es: "sin cambios", de: "unverändert", fr: "inchangée", tr: "aynı", tw: "不變", uk: "без змін"), 0);
        f.button(area(146, 164, 140, 32), EXT_CASE, ext_label(self.ext_case.get()));
        f.button(area(294, 164, 170, 32), CASE, case_label(self.case.get()));
        f.button(right(area(472, 164, 144, 32)), MATCH, t!("Учитывать регистр", "Match case", ja: "大/小文字を区別", pt: "Diferenciar letras", zh: "区分大小写", es: "Distinguir letras", de: "Groß-/Kleinschr.", fr: "Respecter la casse", tr: "Harf duyarlı", tw: "區分大小寫", uk: "Зважати на регістр"));
        let bottom = h - sc(16);
        let list = RECT { left: sc(24), top: sc(208), right: w - sc(24), bottom: (bottom - sc(44)).max(sc(260)) };
        let wide = list.right - list.left - unsafe { GetSystemMetrics(SM_CXVSCROLL) };
        f.list(list, LIST, &[wide * 2 / 5, wide * 2 / 5, wide / 5]);
        let row = |l: i32, r: i32| RECT { left: l, top: bottom - sc(32), right: r, bottom };
        f.button(row(sc(24), sc(204)), FIRST, t!("Только первый файл…", "Only the first one…", ja: "最初の項目だけ…", pt: "Só o primeiro…", zh: "仅第一个…", es: "Solo el primero…", de: "Nur das erste…", fr: "Seulement le premier…", tr: "Yalnızca ilki…", tw: "僅第一個…", uk: "Лише перший…"));
        f.label(RECT { left: sc(216), top: bottom - sc(25), right: w - sc(260), bottom: bottom - sc(5) }, "", STATUS);
        f.button(row(w - sc(252), w - sc(156)), form::CANCEL, newfile::dialog::cancel_label());
        f.button(row(w - sc(148), w - sc(24)), form::OK, t!("Переименовать", "Rename", ja: "名前の変更", pt: "Renomear", zh: "重命名", es: "Cambiar", de: "Umbenennen", fr: "Renommer", tr: "Yeniden adlandır", tw: "重新命名", ko: "이름 바꾸기", uk: "Перейменувати"));
        unsafe {
            self.update(f);
            SendMessageW(GetDlgItem(f.win, LIST as i32), LVM_SETITEMCOUNT, self.items.len(), 0);
            SendMessageW(pattern, EM_SETSEL, 0, -1);
        }
        let mut dirs: Vec<PathBuf> = self.items.iter().filter_map(|s| s.path.parent().map(Path::to_path_buf)).collect();
        dirs.sort();
        dirs.dedup();
        read_names(dirs, f.win as isize);
        pattern
    }

    fn command(&self, f: &Form, id: usize, code: u32) {
        unsafe {
            match id {
                PATTERN | START | FIND | WITH | EXT if code == EN_CHANGE => self.update(f),
                MATCH if code == BN_CLICKED => { self.match_case.set(!self.match_case.get()); InvalidateRect(GetDlgItem(f.win, id as i32), ptr::null(), 0); self.update(f); }
                CASE if code == BN_CLICKED => { self.case.set(self.case.get().next(true)); form::set_text(GetDlgItem(f.win, id as i32), case_label(self.case.get())); self.update(f); }
                EXT_CASE if code == BN_CLICKED => { self.ext_case.set(self.ext_case.get().next(false)); form::set_text(GetDlgItem(f.win, id as i32), ext_label(self.ext_case.get())); self.update(f); }
                FIRST if code == BN_CLICKED => f.close(FIRST),
                form::OK if self.ok.get() => f.close(form::OK),
                _ => {}
            }
        }
    }

    fn look(&self, id: usize) -> Look {
        match id {
            form::OK => Look::Main,
            MATCH if self.match_case.get() => Look::On,
            CASE if self.case.get() != Case::Keep => Look::On,
            EXT_CASE if self.ext_case.get() != Case::Keep => Look::On,
            _ => Look::Plain,
        }
    }

    fn message(&self, f: &Form, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        unsafe {
            match msg {
                wm::WM_NAMES => { *self.taken.borrow_mut() = wm::NAMES.take(wp); self.update(f); Some(0) }
                WM_NOTIFY if (*(lp as *const NMHDR)).idFrom == LIST => match (*(lp as *const NMHDR)).code {
                    LVN_GETDISPINFOW => { self.cell(&mut (*(lp as *mut NMLVDISPINFOW)).item); Some(0) }
                    NM_CUSTOMDRAW => Some(self.color(&mut *(lp as *mut NMLVCUSTOMDRAW))),
                    _ => None,
                },
                _ => None,
            }
        }
    }
}

/// Shows the dialog for `paths`, in the order of the list: the counter follows it.
pub(super) fn ask(h: HWND, paths: Vec<PathBuf>) -> Answer {
    let folders: HashSet<PathBuf> = ST.with_borrow(|st| st.rows.iter().filter(|r| r.dir).map(|r| exact::row_path(&st.dir, &r.name)).collect());
    let items = paths.into_iter().filter_map(|path| Some(Source {
        dir: path.parent()?.to_string_lossy().into_owned(), name: path.file_name()?.to_string_lossy().into_owned(), folder: folders.contains(&path), path,
    })).collect();
    let page = Rename { items, names: RefCell::default(), taken: RefCell::default(), match_case: Cell::new(false), case: Cell::default(), ext_case: Cell::default(), ok: Cell::new(false) };
    match form::run(h, label().trim_end_matches('…'), 640, 560, &page) {
        form::OK => Answer::Names(page.items.iter().zip(page.names.borrow().iter()).filter(|(_, n)| n.1 != Mark::Same).map(|(s, n)| (s.path.clone(), s.path.with_file_name(&n.0))).collect()),
        FIRST => Answer::First,
        _ => Answer::Cancel,
    }
}
