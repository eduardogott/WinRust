//! The small dialog that asks for a new name in the second pane.
use super::*;
use form::{CANCEL, Form, OK, Page, area};

const EDIT: usize = 101;
const ERROR: usize = 102;

struct Ask<'a> { old: &'a str, is_dir: bool, answer: RefCell<Option<String>>, edit: Cell<HWND>, error: Cell<HWND> }

impl Page for Ask<'_> {
    fn build(&self, f: &Form, _w: i32, _h: i32) -> HWND {
        f.label(area(16, 12, 388, 18), t!("Новое имя", "New name", ja: "新しい名前", pt: "Novo nome", zh: "新名称", es: "Nuevo nombre", de: "Neuer Name", fr: "Nouveau nom", tr: "Yeni ad", tw: "新名稱", uk: "Нове ім'я"), 0);
        let edit = f.edit(area(16, 34, 388, 32), EDIT, self.old, "", 0);
        self.error.set(f.label(area(16, 72, 388, 18), "", ERROR));
        f.button(area(196, 98, 100, 32), OK, t!("Переименовать", "Rename", ja: "名前の変更", pt: "Renomear", zh: "重命名", es: "Renombrar", de: "Umbenennen", fr: "Renommer", tr: "Adlandır", tw: "重新命名", uk: "Перейменувати"));
        f.button(area(304, 98, 100, 32), CANCEL, newfile::dialog::cancel_label());
        self.edit.set(edit);
        unsafe { ui::select_rename_stem(edit, self.is_dir, self.old) }; // the extension stays unless the user reaches for it
        edit
    }
    fn command(&self, f: &Form, id: usize, code: u32) {
        if id == EDIT && code == EN_CHANGE { form::set_text(self.error.get(), ""); }
        if id != OK { return; }
        let name = form::text_of(self.edit.get());
        let name = name.trim_end_matches(['.', ' ']).trim_start();
        if name.is_empty() { return; }
        if ui::has_invalid_name_chars(name) {
            let text = t!("В имени нельзя использовать \\ / : * ? \" < > |", "A name can't contain \\ / : * ? \" < > |", ja: "名前に \\ / : * ? \" < > | は使えません", pt: "O nome não pode conter \\ / : * ? \" < > |", zh: "名称不能包含 \\ / : * ? \" < > |", es: "El nombre no puede contener \\ / : * ? \" < > |", de: "Der Name darf \\ / : * ? \" < > | nicht enthalten", fr: "Le nom ne peut pas contenir \\ / : * ? \" < > |", tr: "Ad \\ / : * ? \" < > | içeremez", tw: "名稱不能包含 \\ / : * ? \" < > |", uk: "В імені не можна використовувати \\ / : * ? \" < > |");
            return form::set_text(self.error.get(), text);
        }
        *self.answer.borrow_mut() = Some(name.to_string());
        f.close(OK);
    }
}

/// The name typed for `old` (None: called off).
pub(super) fn ask(h: HWND, old: &str, is_dir: bool) -> Option<String> {
    let page = Ask { old, is_dir, answer: RefCell::default(), edit: Cell::new(ptr::null_mut()), error: Cell::new(ptr::null_mut()) };
    let title = t!("Переименовать", "Rename", ja: "名前の変更", pt: "Renomear", zh: "重命名", es: "Renombrar", de: "Umbenennen", fr: "Renommer", tr: "Yeniden adlandır", tw: "重新命名", uk: "Перейменувати");
    if form::run(h, title, 420, 142, &page) == OK { page.answer.take() } else { None }
}
