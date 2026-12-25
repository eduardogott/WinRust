//! The two password boxes: for opening an archive and for making one.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use form::{CANCEL, Form, Look, OK, Page, area};
use std::cell::Cell;

const EDIT: usize = 101;
const AGAIN: usize = 102;
const SHOW: usize = 103;
const NOTE: usize = 104;
const ZIP: usize = 105;
const SEVEN: usize = 106;
const HIDE: usize = 107;
const EM_SETPASSWORDCHAR: u32 = 0x00CC;
const DOT: usize = 0x25CF;

/// What a new archive is to be: a .zip, or a .7z whose list can be locked too.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Format { Zip, Seven { hide: bool } }

struct Asking<'a> {
    text: &'a str, // what is asked
    wrong: bool,
    new: bool,
    shown: Cell<bool>,
    format: Cell<Format>,
    promise: Cell<HWND>,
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
            for (x, w, id, text) in [(16, 70, ZIP, "ZIP"), (94, 70, SEVEN, "7z"), (172, 252, HIDE, hide_label())] { f.button(area(x, y, w, 32), id, text); }
            y += 42;
            self.promise.set(f.label(area(16, y, 408, 18), promise(self.format.get()), 0));
            f.label(area(16, y + 18, 408, 18), t!("Забытый пароль восстановить нельзя.", "A forgotten password can't be recovered.", ja: "忘れたパスワードは復元できません。", pt: "Não é possível recuperar uma senha esquecida.", zh: "忘记的密码无法找回。", es: "Una contraseña olvidada no se puede recuperar.", de: "Ein vergessenes Passwort lässt sich nicht wiederherstellen.", fr: "Un mot de passe oublié ne peut pas être récupéré.", tr: "Unutulan parola kurtarılamaz.", tw: "忘記的密碼無法找回。", uk: "Забутий пароль відновити неможливо."), 0);
            y += 40;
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
            ZIP | SEVEN | HIDE => {
                self.format.set(chosen(self.format.get(), id));
                form::set_text(self.promise.get(), promise(self.format.get()));
                for id in [ZIP, SEVEN, HIDE] { unsafe { InvalidateRect(GetDlgItem(f.win, id as i32), ptr::null(), 0) }; }
            }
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

    fn look(&self, id: usize) -> Look { 
        let on = match id { OK => return Look::Main, SHOW => self.shown.get(), ZIP => self.format.get() == Format::Zip, SEVEN => self.format.get() != Format::Zip, HIDE => self.format.get() == Format::Seven { hide: true }, _ => false };
        if on { Look::On } else { Look::Plain }
    }
}

fn run(h: HWND, title: &str, height: i32, page: &Asking) -> Option<Zeroizing<String>> {
    if form::run(h, title, 440, height, page) == OK { page.answer.take() } else { None }
}

fn asking(text: &str, wrong: bool, new: bool) -> Asking<'_> {
    Asking { text, wrong, new, shown: Cell::new(false), format: Cell::new(Format::Zip), promise: Cell::new(ptr::null_mut()), edits: Cell::new([ptr::null_mut(); 2]), note: Cell::new(ptr::null_mut()), answer: Cell::new(None) }
}

/// The password of an archive that is being opened (None: called off).
pub(super) fn ask(h: HWND, q: &Question) -> Option<Zeroizing<String>> {
    let arc = q.archive.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let text = tf!("Файл «{}» зашифрован.", "\"{}\" is encrypted.", ja: "「{}」は暗号化されています。", pt: "\"{}\" está criptografado.", zh: "“{}”已加密。", es: "«{}» está cifrado.", de: "„{}“ ist verschlüsselt.", fr: "« {} » est chiffré.", tr: "\"{}\" şifrelenmiş.", tw: "「{}」已加密。", uk: "Файл «{}» зашифровано.", q.name);
    run(h, &arc, 188, &asking(&text, q.wrong, false))
}

/// The format after a click on one of its buttons: hiding the names is only to be had in a .7z.
fn chosen(now: Format, id: usize) -> Format {
    match id { ZIP => Format::Zip, HIDE => Format::Seven { hide: now != Format::Seven { hide: true } }, _ => Format::Seven { hide: now == Format::Seven { hide: true } } }
}

fn hide_label() -> &'static str { t!("Скрыть имена файлов", "Hide the file names", ja: "ファイル名を隠す", pt: "Ocultar nomes dos arquivos", zh: "隐藏文件名", es: "Ocultar nombres de archivo", de: "Dateinamen verbergen", fr: "Masquer les noms des fichiers", tr: "Dosya adlarını gizle", tw: "隱藏檔案名稱", uk: "Приховати імена файлів") }

fn promise(f: Format) -> &'static str {
    if f == (Format::Seven { hide: true }) {
        return t!("AES-256. Имена файлов без пароля не видны.", "AES-256. Without the password even the names are hidden.", ja: "AES-256 で暗号化します。パスワードなしではファイル名も見えません。", pt: "AES-256. Sem a senha, nem os nomes ficam visíveis.", zh: "AES-256 加密。没有密码连文件名也看不到。", es: "AES-256. Sin la contraseña no se ven ni los nombres.", de: "AES-256. Ohne Passwort sind auch die Namen verborgen.", fr: "AES-256. Sans le mot de passe, même les noms sont masqués.", tr: "AES-256. Parola olmadan adlar da görünmez.", tw: "AES-256 加密。沒有密碼連檔案名稱也看不到。", uk: "AES-256. Без пароля не видно навіть імен файлів.");
    }
    t!("Шифрование AES-256. Имена файлов в архиве остаются видны.", "AES-256 encryption. The names of the files stay visible.", ja: "AES-256 で暗号化します。ファイル名は見えたままです。", pt: "Criptografia AES-256. Os nomes dos arquivos continuam visíveis.", zh: "AES-256 加密。文件名仍然可见。", es: "Cifrado AES-256. Los nombres de los archivos siguen visibles.", de: "AES-256-Verschlüsselung. Die Dateinamen bleiben sichtbar.", fr: "Chiffrement AES-256. Les noms des fichiers restent visibles.", tr: "AES-256 şifreleme. Dosya adları görünür kalır.", tw: "AES-256 加密。檔案名稱仍然可見。", uk: "Шифрування AES-256. Імена файлів в архіві лишаються видимими.")
}

/// A password for a new archive, typed twice, and the kind of archive (None: called off).
pub(crate) fn choose(h: HWND) -> Option<(Secret, Format)> {
    let page = asking("", false, true);
    run(h, label(), 306, &page).map(|s| (Secret::new(s.as_bytes().to_vec()), page.format.get()))
}

/// The menu item.
pub(crate) fn label() -> &'static str {
    t!("Сжать с паролем…", "Compress with password…", ja: "パスワード付きで圧縮…", pt: "Compactar com senha…", zh: "加密压缩…", es: "Comprimir con contraseña…", de: "Mit Passwort komprimieren…", fr: "Compresser avec un mot de passe…", tr: "Parolayla sıkıştır…", tw: "加密壓縮…", uk: "Стиснути з паролем…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_names_means_7z() {
        let (plain, hidden) = (Format::Seven { hide: false }, Format::Seven { hide: true });
        assert_eq!(chosen(Format::Zip, HIDE), hidden);
        assert_eq!(chosen(hidden, HIDE), plain);
        assert_eq!(chosen(hidden, SEVEN), hidden);
        assert_eq!(chosen(Format::Zip, SEVEN), plain);
        assert_eq!(chosen(hidden, ZIP), Format::Zip);
        assert!(promise(hidden) != promise(plain) && promise(plain) == promise(Format::Zip));
    }
}
