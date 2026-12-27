//! Opening, putting files together and taking them apart, saving.
mod copies;

pub use copies::{extract, lock, smaller, split};

use crate::state::*;
use crate::{busy::{self, Tell}, texts};
use pdf_core::desk::{Doc, Pictures};
use pdf_core::write::{self, Options, Photo, Sheet, replace};
use pdf_core::{Failure, File, file};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use winrust_common::{t, tf};
use winrust_gui::gui::*;

const BOTH: &str = "*.pdf;*.jpg;*.jpeg;*.png|*.pdf;*.jpg;*.jpeg;*.png|*.pdf|*.pdf|";
const PDF: &str = "*.pdf|*.pdf|";

pub fn failure(f: &Failure) -> String {
    match f {
        Failure::Password => t!("Неверный пароль", "Wrong password", ja: "パスワードが違います", pt: "Senha incorreta", zh: "密码错误", es: "Contraseña incorrecta", de: "Falsches Kennwort", fr: "Mot de passe incorrect", tr: "Yanlış parola", tw: "密碼錯誤", uk: "Неправильний пароль", ko: "잘못된 암호").into(),
        Failure::Protection => t!("Файл защищён способом, который эта программа не знает", "The file is protected in a way this program does not know", ja: "このプログラムが対応していない方法で保護されています", pt: "O arquivo está protegido de uma forma que este programa não conhece", zh: "文件使用了本程序不支持的保护方式", es: "El archivo está protegido de una forma que este programa no conoce", de: "Die Datei ist auf eine Weise geschützt, die dieses Programm nicht kennt", fr: "Le fichier est protégé d’une façon que ce programme ne connaît pas", tr: "Dosya bu programın bilmediği bir yolla korunuyor", tw: "檔案使用了本程式不支援的保護方式", uk: "Файл захищено способом, якого ця програма не знає", ko: "이 프로그램이 모르는 방식으로 보호된 파일입니다").into(),
        Failure::Broken => t!("Файл повреждён или это не PDF и не рисунок JPEG или PNG", "The file is damaged, or no PDF, JPEG or PNG", ja: "ファイルが壊れているか、PDF・JPEG・PNG ではありません", pt: "O arquivo está danificado ou não é PDF, JPEG nem PNG", zh: "文件已损坏，或不是 PDF、JPEG 或 PNG", es: "El archivo está dañado o no es PDF, JPEG ni PNG", de: "Die Datei ist beschädigt oder kein PDF, JPEG oder PNG", fr: "Le fichier est endommagé, ou n’est ni un PDF, ni un JPEG, ni un PNG", tr: "Dosya bozuk veya PDF, JPEG ya da PNG değil", tw: "檔案已損毀，或不是 PDF、JPEG 或 PNG", uk: "Файл пошкоджено або це не PDF, JPEG чи PNG", ko: "파일이 손상되었거나 PDF, JPEG, PNG가 아닙니다").into(),
        Failure::Large => t!("Файл слишком большой (больше 2 ГБ)", "The file is too large (more than 2 GB)", ja: "ファイルが大きすぎます (2 GB 超)", pt: "O arquivo é grande demais (mais de 2 GB)", zh: "文件过大（超过 2 GB）", es: "El archivo es demasiado grande (más de 2 GB)", de: "Die Datei ist zu groß (mehr als 2 GB)", fr: "Le fichier est trop volumineux (plus de 2 Go)", tr: "Dosya çok büyük (2 GB'tan fazla)", tw: "檔案過大（超過 2 GB）", uk: "Файл завеликий (понад 2 ГБ)", ko: "파일이 너무 큽니다(2GB 초과)").into(),
        Failure::System(s) => s.clone(),
    }
}

fn complain(p: &Path, f: &Failure) {
    msg_box(main_h(), &format!("{}\n\n{}", p.display(), failure(f)), MB_ICONERROR);
}

/// A PDF as it is, or a picture as a page.
fn read(p: &Path, password: &str) -> Result<Arc<File>, Failure> {
    let b = file::read(p)?;
    if file::is_pdf(&b) {
        return File::new(Arc::new(b), password).map(Arc::new);
    }
    let new = write::from_photo(&Photo { bytes: &b, ..Photo::default() }).map(Arc::new);
    // some PDF files begin with something else
    new.or_else(|_| File::new(Arc::new(b), password).map(Arc::new)).map_err(|_| Failure::Broken)
}

/// Reads files one after the other and asks for passwords; `then` gets those that could be read.
fn load(mut left: Vec<PathBuf>, password: String, mut got: Vec<(PathBuf, Arc<File>)>, then: Box<dyn FnOnce(Vec<(PathBuf, Arc<File>)>)>) {
    if left.is_empty() {
        return then(got);
    }
    let p = left.remove(0);
    let (path, pass) = (p.clone(), password.clone());
    let what = tf!("Открывается {}…", "Opening {}…", ja: "{} を開いています…", pt: "Abrindo {}…", zh: "正在打开 {}…", es: "Abriendo {}…", de: "{} wird geöffnet…", fr: "Ouverture de {}…", tr: "{} açılıyor…", tw: "正在開啟 {}…", uk: "Відкривається {}…", ko: "{} 여는 중…", p.file_name().unwrap_or_default().to_string_lossy());
    busy::run(&what, move |_: &Tell<()>| read(&path, &pass), |_| {}, move |r| {
        match r {
            Ok(f) => got.push((p, f)),
            Err(Failure::Password) => {
                let title = tf!("Пароль для {}", "Password for {}", ja: "{} のパスワード", pt: "Senha de {}", zh: "{} 的密码", es: "Contraseña de {}", de: "Kennwort für {}", fr: "Mot de passe de {}", tr: "{} parolası", tw: "{} 的密碼", uk: "Пароль для {}", ko: "{} 암호", p.file_name().unwrap_or_default().to_string_lossy());
                if !password.is_empty() {
                    say(failure(&Failure::Password));
                }
                return match prompt_secret(main_h(), &title).filter(|s| !s.is_empty()) {
                    Some(s) => {
                        left.insert(0, p);
                        load(left, s, got, then)
                    }
                    None => load(left, String::new(), got, then),
                };
            }
            Err(e) => complain(&p, &e),
        }
        load(left, String::new(), got, then);
    });
}

pub fn ask_open() {
    if let Some(p) = open_file(main_h(), BOTH) {
        open(vec![p]);
    }
}

/// One PDF is opened to be changed; pictures, and several files, make a new document.
pub fn open(paths: Vec<PathBuf>) {
    leave(move || load(paths, String::new(), Vec::new(), Box::new(|got| {
        if !got.is_empty() {
            show(got);
        }
    })));
}

fn show(mut got: Vec<(PathBuf, Arc<File>)>) {
    let one = got.len() == 1 && got[0].0.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    with(|a| {
        if one {
            let (p, f) = got.remove(0);
            a.password = f.password.clone();
            a.path = Some(p);
            a.doc = Doc::open(f);
        } else {
            a.password.clear();
            a.path = None;
            a.doc = Doc::default();
            a.doc.insert(0, got.iter().flat_map(|g| Sheet::all(&g.1)).collect());
        }
        a.pictures = Pictures::new(48 << 20);
        a.known = Default::default();
        a.contents.clear();
        (a.x, a.y, a.board_y, a.sorting, a.first) = (0, 0, 0, false, 0);
        a.chosen.clear();
    });
    let t = with(|a| a.tree).unwrap_or(0) as HWND;
    unsafe { SendMessageW(t, TVM_DELETEITEM, 0, TVI_ROOT) };
    crate::wnd::layout(main_h());
    changed();
}

pub fn ask_add() {
    if let Some(p) = open_file(main_h(), BOTH) {
        let at = with(|a| if a.pages().is_empty() { 0 } else { a.chosen.last().copied().filter(|_| a.sorting).unwrap_or(a.page()) + 1 }).unwrap_or(0);
        add(vec![p], at);
    }
}

/// The pages of files before the page of this number.
pub fn add(paths: Vec<PathBuf>, at: usize) {
    if with(|a| a.pages().is_empty()) == Some(true) {
        return open(paths);
    }
    load(paths, String::new(), Vec::new(), Box::new(move |got| put(at, got.iter().flat_map(|g| Sheet::all(&g.1)).collect())));
}

pub fn put(at: usize, new: Vec<Sheet>) {
    let n = new.len();
    if n == 0 {
        return;
    }
    with(|a| a.doc.insert(at, new));
    changed();
    with(|a| {
        a.chosen = (at..at + n).collect();
        a.first = at;
        let sorting = a.sorting;
        a.go_to(at, 0.0);
        if sorting {
            a.chosen = (at..at + n).collect();
        }
    });
    crate::sheet::scroll_bars();
    fresh();
}

/// Asks what to do with changes; `then` when they are saved or not wanted.
pub fn leave(then: impl FnOnce() + 'static) {
    if with(|a| a.doc.changed()) != Some(true) {
        return then();
    }
    let q = t!("Сохранить изменения?", "Save the changes?", ja: "変更を保存しますか?", pt: "Salvar as alterações?", zh: "保存更改？", es: "¿Guardar los cambios?", de: "Änderungen speichern?", fr: "Enregistrer les modifications ?", tr: "Değişiklikler kaydedilsin mi?", tw: "要儲存變更嗎？", uk: "Зберегти зміни?", ko: "변경 내용을 저장할까요?");
    match msg_box(main_h(), q, MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => save(then),
        IDNO => then(),
        _ => {}
    }
}

/// The name without the ending, for the names of new files.
fn stem() -> (PathBuf, String) {
    let p = with(|a| a.path.clone()).flatten();
    let name = p.as_ref().and_then(|p| p.file_stem()).map_or(texts::untitled().into(), |n| n.to_string_lossy().into_owned());
    (p.and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default(), name)
}

fn ask_path(name: &str) -> Option<PathBuf> {
    let (dir, _) = stem();
    save_file(main_h(), &dir.join(format!("{name}.pdf")).to_string_lossy(), PDF)
}

/// A signature says that nothing was changed since: it does not hold after saving.
fn signed(f: &File) -> bool {
    f.bytes.windows(10).any(|w| w == b"/ByteRange")
}

pub fn save(then: impl FnOnce() + 'static) {
    let (path, main) = with(|a| (a.path.clone(), a.doc.base())).unwrap_or_default();
    let Some(path) = path.or_else(|| ask_path(&stem().1)) else { return };
    if main.is_some_and(|m| signed(&m)) && !confirm(main_h(), t!("Документ подписан. После сохранения подпись станет недействительной. Сохранить?", "The document is signed. The signature will not be valid any more once it is saved. Save it?", ja: "この文書は署名されています。保存すると署名は無効になります。保存しますか?", pt: "O documento está assinado. A assinatura deixará de ser válida ao salvar. Salvar?", zh: "文档已签名。保存后签名将失效。是否保存？", es: "El documento está firmado. La firma dejará de ser válida al guardar. ¿Guardar?", de: "Das Dokument ist signiert. Nach dem Speichern ist die Signatur ungültig. Speichern?", fr: "Le document est signé. La signature ne sera plus valable après l’enregistrement. Enregistrer ?", tr: "Belge imzalı. Kaydedilince imza geçersiz olur. Kaydedilsin mi?", tw: "文件已簽署。儲存後簽章將失效。要儲存嗎？", uk: "Документ підписано. Після збереження підпис стане недійсним. Зберегти?", ko: "서명된 문서입니다. 저장하면 서명이 무효가 됩니다. 저장할까요?")) {
        return;
    }
    let password = with(|a| a.password.clone()).unwrap_or_default();
    write_to(path, password, then);
}

pub fn save_as() {
    if let Some(p) = ask_path(&stem().1) {
        let password = with(|a| a.password.clone()).unwrap_or_default();
        write_to(p, password, || {});
    }
}

/// Saves the document there; from then on it is that file.
fn write_to(path: PathBuf, password: String, then: impl FnOnce() + 'static) {
    let Some((pages, Some(main))) = with(|a| (a.doc.now(), a.doc.base())) else { return };
    let o = Options { password: password.clone(), ..Options::default() };
    let (to, list) = (path.clone(), pages.clone());
    busy::run(saving(), move |_: &Tell<()>| write::pdf(&main, &list, &o).and_then(|b| replace(&to, &b)), |_| {}, move |r| match r {
        Ok(()) => {
            with(|a| {
                a.doc.is_saved(pages);
                a.path = Some(path);
                a.password = password;
            });
            say(saved());
            then();
        }
        Err(e) => complain(&path, &e),
    });
}

fn saving() -> &'static str {
    t!("Сохраняется…", "Saving…", ja: "保存しています…", pt: "Salvando…", zh: "正在保存…", es: "Guardando…", de: "Wird gespeichert…", fr: "Enregistrement…", tr: "Kaydediliyor…", tw: "正在儲存…", uk: "Зберігається…", ko: "저장하는 중…")
}

fn saved() -> &'static str {
    t!("Сохранено", "Saved", ja: "保存しました", pt: "Salvo", zh: "已保存", es: "Guardado", de: "Gespeichert", fr: "Enregistré", tr: "Kaydedildi", tw: "已儲存", uk: "Збережено", ko: "저장됨")
}

/// Files that were dropped on the window: on the board they go where they fell.
pub fn dropped(paths: Vec<PathBuf>, x: i32, y: i32) {
    if paths.is_empty() {
        return;
    }
    match with(|a| (a.sorting && !a.pages().is_empty()).then(|| a.board.gap(x, y + a.board_y))).flatten() {
        Some(at) => add(paths, at),
        None => open(paths),
    }
}
