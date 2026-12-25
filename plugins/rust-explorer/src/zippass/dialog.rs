//! The two password boxes: for opening an archive and for making one.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use form::{CANCEL, Form, Look, OK, Page, area};
use std::cell::Cell;

const EDIT: usize = 101;
const AGAIN: usize = 102;
const SHOW: usize = 103;
const NOTE: usize = 104;
const EM_SETPASSWORDCHAR: u32 = 0x00CC;
const DOT: usize = 0x25CF;

struct Asking<'a> {
    text: &'a str, // what is asked, or the promise under a new password
    wrong: bool,
    new: bool,
    shown: Cell<bool>,
    edits: Cell<[HWND; 2]>,
    note: Cell<HWND>,
    answer: Cell<Option<Zeroizing<String>>>,
}

/// The text of an edit box, read into memory that is wiped.
fn secret_text(c: HWND) -> Zeroizing<String> {
    unsafe {
        let mut buf = Zeroizing::new(vec![0u16; GetWindowTextLengthW(c).max(0) as usize + 1]);
        let n = GetWindowTextW(c, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        let mut s = Zeroizing::new(String::with_capacity(n * 3)); // never grows: no copy is left behind
        s.extend(char::decode_utf16(buf[..n].iter().copied()).map(|c| c.unwrap_or('\u{FFFD}')));
        s
    }
}

fn wrong_label() -> &'static str { t!("Неверный пароль или архив повреждён", "Wrong password, or the archive is damaged", ja: "パスワードが違うか、アーカイブが破損しています", pt: "Senha incorreta ou arquivo danificado", zh: "密码错误，或压缩文件已损坏", es: "Contraseña incorrecta o archivo dañado", de: "Falsches Passwort oder beschädigtes Archiv", fr: "Mot de passe incorrect ou archive endommagée", tr: "Parola yanlış ya da arşiv bozuk", tw: "密碼錯誤，或壓縮檔已損毀", uk: "Хибний пароль або архів пошкоджено") }
fn differ_label() -> &'static str { t!("Пароли не совпадают", "The passwords don't match", ja: "パスワードが一致しません", pt: "As senhas não coincidem", zh: "两次输入的密码不一致", es: "Las contraseñas no coinciden", de: "Die Passwörter stimmen nicht überein", fr: "Les mots de passe ne correspondent pas", tr: "Parolalar eşleşmiyor", tw: "兩次輸入的密碼不一致", uk: "Паролі не збігаються") }

impl Page for Asking<'_> {
    fn build(&self, f: &Form, _w: i32, _h: i32) -> HWND {
        let password = t!("Пароль", "Password", ja: "パスワード", pt: "Senha", zh: "密码", es: "Contraseña", de: "Passwort", fr: "Mot de passe", tr: "Parola", tw: "密碼", uk: "Пароль");
        let mut y = 14;
        if !self.new { f.label(area(16, y, 408, 18), self.text, 0); y += 24; }
        f.label(area(16, y, 300, 18), password, 0);
        let first = f.edit(area(16, y + 20, 300, 32), EDIT, "", "", ES_PASSWORD);
        f.button(area(324, y + 20, 100, 32), SHOW, t!("Показать", "Show", ja: "表示", pt: "Mostrar", zh: "显示", es: "Mostrar", de: "Anzeigen", fr: "Afficher", tr: "Göster", tw: "顯示", uk: "Показати"));
        y += 60;
        let mut second = ptr::null_mut();
        if self.new {
            f.label(area(16, y, 300, 18), t!("Ещё раз", "Once more", ja: "もう一度入力", pt: "Mais uma vez", zh: "再次输入", es: "Otra vez", de: "Noch einmal", fr: "Encore une fois", tr: "Bir kez daha", tw: "再輸入一次", uk: "Ще раз"), 0);
            second = f.edit(area(16, y + 20, 300, 32), AGAIN, "", "", ES_PASSWORD);
            y += 60;
            for line in self.text.split('\n') { f.label(area(16, y, 408, 18), line, 0); y += 18; }
            y += 4;
        }
        self.note.set(f.label(area(16, y, 408, 18), if self.wrong { wrong_label() } else { "" }, NOTE));
        y += 26;
        f.button(area(216, y, 100, 32), OK, "OK");
        f.button(area(324, y, 100, 32), CANCEL, newfile::dialog::cancel_label());
        self.edits.set([first, second]);
        first
    }

    fn command(&self, f: &Form, id: usize, code: u32) {
        let [first, second] = self.edits.get();
        match id {
            EDIT | AGAIN if code == EN_CHANGE => form::set_text(self.note.get(), ""),
            SHOW => unsafe {
                let on = !self.shown.replace(!self.shown.get());
                for e in [first, second].into_iter().filter(|e| !e.is_null()) {
                    SendMessageW(e, EM_SETPASSWORDCHAR, if on { 0 } else { DOT }, 0);
                    InvalidateRect(e, ptr::null(), 1);
                }
                InvalidateRect(GetDlgItem(f.win, SHOW as i32), ptr::null(), 0);
            },
            OK => {
                let typed = secret_text(first);
                if typed.is_empty() { return; }
                if self.new && *secret_text(second) != *typed { return form::set_text(self.note.get(), differ_label()); }
                self.answer.set(Some(typed));
                // the boxes keep their own copy: overwrite it before they go
                for e in [first, second].into_iter().filter(|e| !e.is_null()) { unsafe { SetWindowTextW(e, w("").as_ptr()) }; }
                f.close(OK);
            }
            _ => {}
        }
    }

    fn look(&self, id: usize) -> Look { match id { OK => Look::Main, SHOW if self.shown.get() => Look::On, _ => Look::Plain } }
}

fn run(h: HWND, title: &str, height: i32, page: &Asking) -> Option<Zeroizing<String>> {
    if form::run(h, title, 440, height, page) == OK { page.answer.take() } else { None }
}

fn asking(text: &str, wrong: bool, new: bool) -> Asking<'_> {
    Asking { text, wrong, new, shown: Cell::new(false), edits: Cell::new([ptr::null_mut(); 2]), note: Cell::new(ptr::null_mut()), answer: Cell::new(None) }
}

/// The password of an archive that is being opened (None: called off).
pub(super) fn ask(h: HWND, q: &Question) -> Option<Zeroizing<String>> {
    let arc = q.archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let text = tf!("Файл «{}» зашифрован.", "\"{}\" is encrypted.", ja: "「{}」は暗号化されています。", pt: "\"{}\" está criptografado.", zh: "“{}”已加密。", es: "«{}» está cifrado.", de: "„{}“ ist verschlüsselt.", fr: "« {} » est chiffré.", tr: "\"{}\" şifrelenmiş.", tw: "「{}」已加密。", uk: "Файл «{}» зашифровано.", q.name);
    run(h, &arc, 188, &asking(&text, q.wrong, false))
}

/// A password for a new archive, typed twice (None: called off).
pub(crate) fn choose(h: HWND) -> Option<Secret> {
    let text = t!("Шифрование AES-256. Имена файлов в архиве остаются видны.\nЗабытый пароль восстановить нельзя.", "AES-256 encryption. The names of the files stay visible.\nA forgotten password can't be recovered.", ja: "AES-256 で暗号化します。ファイル名は見えたままです。\n忘れたパスワードは復元できません。", pt: "Criptografia AES-256. Os nomes dos arquivos continuam visíveis.\nNão é possível recuperar uma senha esquecida.", zh: "AES-256 加密。文件名仍然可见。\n忘记的密码无法找回。", es: "Cifrado AES-256. Los nombres de los archivos siguen visibles.\nUna contraseña olvidada no se puede recuperar.", de: "AES-256-Verschlüsselung. Die Dateinamen bleiben sichtbar.\nEin vergessenes Passwort lässt sich nicht wiederherstellen.", fr: "Chiffrement AES-256. Les noms des fichiers restent visibles.\nUn mot de passe oublié ne peut pas être récupéré.", tr: "AES-256 şifreleme. Dosya adları görünür kalır.\nUnutulan parola kurtarılamaz.", tw: "AES-256 加密。檔案名稱仍然可見。\n忘記的密碼無法找回。", uk: "Шифрування AES-256. Імена файлів в архіві лишаються видимими.\nЗабутий пароль відновити неможливо.");
    run(h, label(), 268, &asking(text, false, true)).map(|s| Secret::new(s.as_bytes().to_vec()))
}

/// The menu item.
pub(crate) fn label() -> &'static str {
    t!("Сжать в ZIP с паролем…", "Compress with password…", ja: "パスワード付きで圧縮…", pt: "Compactar com senha…", zh: "加密压缩…", es: "Comprimir con contraseña…", de: "Mit Passwort komprimieren…", fr: "Compresser avec un mot de passe…", tr: "Parolayla sıkıştır…", tw: "加密壓縮…", uk: "Стиснути з паролем…")
}
