//! The tags in the left pane: one row per tag, a click lists its files on all drives, a right click renames or deletes it.

use super::{names, store};
use crate::*;
use crate::form::{self, Form, Page, area};
use crate::ui::NavItem;
use std::cell::Cell;

const ROW: &str = "::tag:"; // before the tag, as the path of its row
const MOST: usize = 40; // rows; the rest is behind the search
const OPEN: usize = 1;
const RENAME: usize = 2;
const DELETE: usize = 3;

thread_local!(static SCOPE: Cell<Option<finding::SearchScope>> = const { Cell::new(None) }); // the user's, while the files of a tag are listed

fn tag_of(p: &Path) -> Option<&str> { p.to_str()?.strip_prefix(ROW) }
pub(crate) fn is_row(p: &Path) -> bool { tag_of(p).is_some() }

pub(crate) fn rows() -> Vec<NavItem> {
    let tags = store::now().all_tags();
    if tags.is_empty() { return Vec::new(); }
    let more = tags.len() > MOST;
    let row = |title: String, tag: &str| NavItem { title, path: format!("{ROW}{tag}").into(), glyph: "\u{E8EC}", cap: None };
    let mut out = vec![NavItem { title: super::caption().into(), path: PathBuf::new(), glyph: "", cap: None }];
    out.extend(tags.iter().take(MOST).map(|t| row(t.clone(), t)));
    if more { out.push(row(t!("Все файлы с метками", "All files with tags", ja: "タグ付きのすべてのファイル", pt: "Todos os arquivos com etiquetas", zh: "所有带标签的文件", es: "Todos los archivos con etiquetas", de: "Alle Dateien mit Tags", fr: "Tous les fichiers étiquetés", tr: "Etiketli tüm dosyalar", tw: "所有加上標籤的檔案", uk: "Усі файли з мітками").into(), "")); }
    out
}

/// The row of the tag whose files are on screen, in lower case as the pane compares it.
pub(crate) fn current_row() -> Option<String> { ui::search_query().as_deref().and_then(names::asked).map(|t| format!("{ROW}{t}").to_lowercase()) }

/// A row of the pane was clicked. False: it is none of ours.
pub(crate) fn row_clicked(h: HWND, row: Option<PathBuf>) -> bool {
    let Some(tag) = row.as_deref().and_then(tag_of) else { return false };
    if in_zip() || sh::is_portable(&cur_dir()) { load(h, THIS_PC.into()); } // there every row is taken for a part of the archive or phone
    wm::NETWORK_NAV.bump();
    if SCOPE.get().is_none() { SCOPE.set(Some(ui::search_scope())); }
    ui::set_search_scope(finding::SearchScope::All);
    super::search(h, &if tag.is_empty() { "tag:*".to_string() } else { names::asks_for(tag) });
    ui::place_edit(ST.with_borrow(|st| st.tab));
    ui::nav_dirty(); // the pane highlights where we are
    true
}

/// The search is over: the next one looks where the user had chosen.
pub(crate) fn put_scope_back() { if let Some(s) = SCOPE.take() { ui::set_search_scope(s); } }

fn files_with(tag: &str) -> usize { store::now().iter().filter(|e| names::has(&e.tags, tag)).count() }

fn delete_label() -> &'static str { t!("Удалить метку…", "Delete tag…", ja: "タグを削除…", pt: "Excluir etiqueta…", zh: "删除标签…", es: "Eliminar etiqueta…", de: "Tag löschen…", fr: "Supprimer l'étiquette…", tr: "Etiketi sil…", tw: "刪除標籤…", uk: "Видалити мітку…") }
fn rename_label() -> &'static str { t!("Переименовать метку…", "Rename tag…", ja: "タグの名前を変更…", pt: "Renomear etiqueta…", zh: "重命名标签…", es: "Cambiar nombre de la etiqueta…", de: "Tag umbenennen…", fr: "Renommer l'étiquette…", tr: "Etiketi yeniden adlandır…", tw: "重新命名標籤…", uk: "Перейменувати мітку…") }

/// The menu of a tag's row. False: the row is none of ours.
pub(crate) fn row_menu(h: HWND, row: &Path, at: POINT) -> bool {
    let Some(tag) = tag_of(row) else { return false };
    if tag.is_empty() { row_clicked(h, Some(row.to_path_buf())); return true; }
    let picked = unsafe {
        let m = CreatePopupMenu();
        menu::item(m, OPEN, "\u{E838}", actions_open(), false);
        menu::sep(m);
        menu::item(m, RENAME, "\u{E8AC}", rename_label(), false);
        menu::item(m, DELETE, "\u{E74D}", delete_label(), false);
        menu::track_at(h, m, Some(at)) as usize
    };
    match picked {
        OPEN => _ = row_clicked(h, Some(row.to_path_buf())),
        RENAME => if let Some(new) = ask(h, tag) { jobs::rename_tag(h as isize, tag.to_string(), Some(new), files_with(tag)); },
        DELETE => {
            let n = files_with(tag);
            let text = tf!("Удалить метку «{}»? Она будет снята с файлов и папок: {}. Сами файлы останутся. Отменить это нельзя.", "Delete the tag \"{}\"? It is taken off {} files and folders. The files themselves stay. This can't be undone.", ja: "タグ「{}」を削除しますか? {} 個のファイルやフォルダーから外されます。ファイル自体は残ります。この操作は元に戻せません。", pt: "Excluir a etiqueta \"{}\"? Ela será retirada de {} arquivos e pastas. Os arquivos continuam. Isso não pode ser desfeito.", zh: "删除标签“{}”？它将从 {} 个文件和文件夹中移除。文件本身会保留。此操作无法撤销。", es: "¿Eliminar la etiqueta \"{}\"? Se quitará de {} archivos y carpetas. Los archivos no se borran. No se puede deshacer.", de: "Tag „{}“ löschen? Er wird von {} Dateien und Ordnern entfernt. Die Dateien selbst bleiben. Das lässt sich nicht rückgängig machen.", fr: "Supprimer l'étiquette « {} » ? Elle sera retirée de {} fichiers et dossiers. Les fichiers restent. Cette action est irréversible.", tr: "\"{}\" etiketi silinsin mi? {} dosya ve klasörden kaldırılacak. Dosyalar kalır. Bu geri alınamaz.", tw: "要刪除標籤「{}」嗎？它將從 {} 個檔案和資料夾中移除。檔案本身會保留。此動作無法復原。", uk: "Видалити мітку «{}»? Її буде знято з файлів і папок: {}. Самі файли залишаться. Скасувати це не можна.", tag, n);
            if unsafe { MessageBoxW(h, w(&text).as_ptr(), w("WinRust Explorer").as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) } == IDYES { jobs::rename_tag(h as isize, tag.to_string(), None, n); }
        }
        _ => {}
    }
    true
}

fn actions_open() -> &'static str { t!("Показать файлы", "Show its files", ja: "ファイルを表示", pt: "Mostrar os arquivos", zh: "显示文件", es: "Mostrar los archivos", de: "Dateien anzeigen", fr: "Afficher les fichiers", tr: "Dosyalarını göster", tw: "顯示檔案", uk: "Показати файли") }

const EDIT: usize = 101;
const ERROR: usize = 102;

struct Ask<'a> { old: &'a str, new: RefCell<Option<String>>, edit: Cell<HWND>, error: Cell<HWND> }

impl Page for Ask<'_> {
    fn build(&self, f: &Form, _w: i32, _h: i32) -> HWND {
        f.label(area(16, 12, 388, 18), t!("Новое имя метки", "New name of the tag", ja: "タグの新しい名前", pt: "Novo nome da etiqueta", zh: "标签的新名称", es: "Nuevo nombre de la etiqueta", de: "Neuer Name des Tags", fr: "Nouveau nom de l'étiquette", tr: "Etiketin yeni adı", tw: "標籤的新名稱", uk: "Нова назва мітки"), 0);
        let edit = f.edit(area(16, 34, 388, 32), EDIT, self.old, "", 0);
        self.error.set(f.label(area(16, 72, 388, 18), "", ERROR));
        f.button(area(176, 98, 120, 32), form::OK, t!("Переименовать", "Rename", ja: "名前の変更", pt: "Renomear", zh: "重命名", es: "Renombrar", de: "Umbenennen", fr: "Renommer", tr: "Adlandır", tw: "重新命名", uk: "Перейменувати"));
        f.button(area(304, 98, 100, 32), form::CANCEL, newfile::dialog::cancel_label());
        self.edit.set(edit);
        unsafe { SendMessageW(edit, EM_SETSEL, 0, -1) };
        edit
    }

    fn command(&self, f: &Form, id: usize, code: u32) {
        if id == EDIT && code == EN_CHANGE {
            // giving a tag the name of another one joins them: said before it is done
            let known = names::clean(&form::text_of(self.edit.get())).filter(|t| !names::same(t, self.old) && names::has(&store::now().all_tags(), t));
            form::set_text(self.error.get(), if known.is_some() { t!("Такая метка уже есть: они станут одной", "There is such a tag: the two become one", ja: "同じタグがあります: 1 つにまとめられます", pt: "Essa etiqueta já existe: as duas viram uma", zh: "该标签已存在：两者将合并", es: "Esa etiqueta ya existe: se unirán en una", de: "Diesen Tag gibt es schon: beide werden einer", fr: "Cette étiquette existe : les deux n'en feront qu'une", tr: "Bu etiket zaten var: ikisi birleşecek", tw: "此標籤已存在：兩者將合併", uk: "Така мітка вже є: вони стануть однією") } else { "" });
        }
        if id != form::OK { return; }
        match names::clean(&form::text_of(self.edit.get())) {
            Some(new) => { *self.new.borrow_mut() = (new != self.old).then_some(new); f.close(form::OK); }
            None => form::set_text(self.error.get(), &tf!("До {} знаков, без , ; \" * ?", "Up to {} characters, without , ; \" * ?", ja: "{} 文字まで、, ; \" * ? は使えません", pt: "Até {} caracteres, sem , ; \" * ?", zh: "最多 {} 个字符，不能包含 , ; \" * ?", es: "Hasta {} caracteres, sin , ; \" * ?", de: "Bis zu {} Zeichen, ohne , ; \" * ?", fr: "Jusqu'à {} caractères, sans , ; \" * ?", tr: "En çok {} karakter, , ; \" * ? olmadan", tw: "最多 {} 個字元，不能包含 , ; \" * ?", uk: "До {} знаків, без , ; \" * ?", names::MAX_LEN)),
        }
    }
}

/// Another name for `old`. None: called off, or the same.
fn ask(h: HWND, old: &str) -> Option<String> {
    let page = Ask { old, new: RefCell::default(), edit: Cell::new(ptr::null_mut()), error: Cell::new(ptr::null_mut()) };
    if form::run(h, rename_label().trim_end_matches('…'), 420, 142, &page) == form::OK { page.new.take() } else { None }
}
