//! "Save as": the format, its quality, and whether a new file is made or the shown one replaced.
use super::{EDIT, Step, encode::{self, Format, Source}, motion, resize::cancel};
use crate::{APP, WM_STORED, dialog, loading, store::{self, Stored}, toast};
use std::{cell::Cell, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering::Relaxed}};
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;
use winrust_common::{t, tf};
use winrust_gui::gui::*;

const FORMAT: usize = 100;
const QUALITY: usize = 101;
const PERCENT: usize = 102;
const NOTE: usize = 103;
const REPLACE: usize = 104;
const TBM_GETPOS: u32 = WM_USER;
const TBM_SETPOS: u32 = WM_USER + 5;
const TBM_SETRANGE: u32 = WM_USER + 6;

static BUSY: AtomicBool = AtomicBool::new(false);

thread_local! {
    static LAST: Cell<(Option<Format>, u8)> = const { Cell::new((None, 92)) }; // chosen before, while the program runs
    static CLOSING: Cell<bool> = const { Cell::new(false) };
}

/// lparam of WM_STORED, boxed.
pub(crate) struct Finished { what: Done, steps: usize, of: u32 }

/// The file that was written, and what to say about it: the text, and whether in a box.
type Done = Result<(Stored, (String, bool)), String>;

/// A file is being written: the program must not end now.
pub(crate) fn busy() -> bool {
    BUSY.load(Relaxed)
}

/// Close when the file is written.
pub(crate) fn close_later() {
    CLOSING.set(true);
}

struct Now { source: Source, kind: Option<Format>, pages: u32, transparent: bool, size: (i32, i32), motion: bool }

fn now() -> Option<Now> {
    APP.with_borrow(|a| {
        let img = a.img.as_ref().filter(|_| !a.loading() && !super::WORKING.get() && !busy())?;
        let source = Source { path: a.files.get(a.idx)?.clone(), page: a.page, frame: a.player.as_ref().map(|p| p.at), turns: a.turns, steps: super::steps() };
        Some(Now { source, kind: Format::of(a.kind), pages: a.pages, transparent: img.alpha, size: (img.w, img.h), motion: false })
    })
}

/// What a changed picture is called: after what was done to it.
fn what_was_done(steps: &[Step], turns: u8) -> &'static str {
    if steps.iter().any(|s| matches!(s, Step::Crop(_))) {
        t!("обрезано", "cropped", ja: "切り抜き", pt: "cortado", zh: "已裁剪", es: "recortado", de: "zugeschnitten", fr: "rogné", tr: "kırpılmış", tw: "已裁剪", uk: "обрізано")
    } else if steps.iter().any(|s| matches!(s, Step::Size(..))) {
        t!("другой размер", "resized", ja: "サイズ変更", pt: "redimensionado", zh: "已调整大小", es: "redimensionado", de: "skaliert", fr: "redimensionné", tr: "yeniden boyutlandırılmış", tw: "已調整大小", uk: "інший розмір")
    } else if !steps.is_empty() || turns & 3 != 0 {
        t!("повёрнуто", "rotated", ja: "回転", pt: "girado", zh: "已旋转", es: "girado", de: "gedreht", fr: "pivoté", tr: "döndürülmüş", tw: "已旋轉", uk: "повернуто")
    } else {
        ""
    }
}

/// What the user should know before saving in this format.
fn warnings(n: &Now, f: Format) -> String {
    let mut v: Vec<&str> = Vec::new();
    if n.source.frame.is_some() {
        v.push(t!("Это анимация: сохранится только показанный кадр.", "This is an animation: only the frame that is shown is saved.", ja: "これはアニメーションです。表示中のフレームだけが保存されます。", pt: "É uma animação: só o quadro exibido será salvo.", zh: "这是动画：只保存当前显示的帧。", es: "Es una animación: solo se guarda el fotograma que se ve.", de: "Dies ist eine Animation: Nur das gezeigte Einzelbild wird gespeichert.", fr: "C’est une animation : seule l’image affichée est enregistrée.", tr: "Bu bir animasyon: yalnızca görünen kare kaydedilir.", tw: "這是動畫：只會儲存目前顯示的畫面。", uk: "Це анімація: збережеться лише показаний кадр."));
    }
    if n.motion {
        v.push(motion::note());
    }
    if n.pages > 1 {
        v.push(t!("В файле несколько страниц: сохранится только показанная.", "The file has several pages: only the one that is shown is saved.", ja: "複数ページのファイルです。表示中のページだけが保存されます。", pt: "O arquivo tem várias páginas: só a exibida será salva.", zh: "文件有多页：只保存当前显示的一页。", es: "El archivo tiene varias páginas: solo se guarda la que se ve.", de: "Die Datei hat mehrere Seiten: Nur die gezeigte wird gespeichert.", fr: "Le fichier a plusieurs pages : seule celle affichée est enregistrée.", tr: "Dosyada birden çok sayfa var: yalnızca görünen kaydedilir.", tw: "檔案有多頁：只會儲存目前顯示的一頁。", uk: "У файлі кілька сторінок: збережеться лише показана."));
    }
    if n.transparent && !f.has_transparency() {
        v.push(t!("В этом формате нет прозрачности: прозрачные места станут белыми.", "This format has no transparency: transparent parts become white.", ja: "この形式は透過に対応していません。透明な部分は白になります。", pt: "Este formato não tem transparência: as partes transparentes ficam brancas.", zh: "此格式不支持透明：透明部分会变成白色。", es: "Este formato no admite transparencia: las partes transparentes quedan blancas.", de: "Dieses Format kennt keine Transparenz: Durchsichtige Stellen werden weiß.", fr: "Ce format ne gère pas la transparence : les parties transparentes deviennent blanches.", tr: "Bu biçimde saydamlık yok: saydam yerler beyaz olur.", tw: "此格式不支援透明：透明部分會變成白色。", uk: "У цьому форматі немає прозорості: прозорі місця стануть білими."));
    }
    if matches!(f, Format::Bmp | Format::WebP | Format::Heic) {
        v.push(t!("Сведения о съёмке (дата, камера, место) в новый файл не попадут.", "Details of the photo (date, camera, place) do not go into the new file.", ja: "撮影情報（日時、カメラ、場所）は新しいファイルに含まれません。", pt: "Os detalhes da foto (data, câmera, local) não vão para o novo arquivo.", zh: "照片信息（日期、相机、地点）不会写入新文件。", es: "Los datos de la foto (fecha, cámara, lugar) no pasan al archivo nuevo.", de: "Angaben zum Foto (Datum, Kamera, Ort) kommen nicht in die neue Datei.", fr: "Les détails de la photo (date, appareil, lieu) ne sont pas repris dans le nouveau fichier.", tr: "Fotoğraf bilgileri (tarih, kamera, yer) yeni dosyaya geçmez.", tw: "相片資訊（日期、相機、地點）不會寫入新檔案。", uk: "Відомості про знімок (дата, камера, місце) до нового файлу не потраплять."));
    }
    if f.has_quality() {
        v.push(t!("Каждое сохранение в этом формате немного снижает качество.", "Every save in this format loses a little quality.", ja: "この形式では保存するたびに画質が少し下がります。", pt: "Cada gravação neste formato perde um pouco de qualidade.", zh: "每次以此格式保存都会略微降低画质。", es: "Cada vez que se guarda en este formato se pierde algo de calidad.", de: "Jedes Speichern in diesem Format kostet etwas Qualität.", fr: "Chaque enregistrement dans ce format perd un peu de qualité.", tr: "Bu biçimde her kayıt biraz kalite kaybettirir.", tw: "每次以此格式儲存都會略微降低畫質。", uk: "Кожне збереження в цьому форматі трохи знижує якість."));
    }
    v.join("\r\n\r\n")
}

/// Only the same format under the same name, and nothing may get lost that was not shown.
fn can_replace(n: &Now, f: Format) -> bool {
    n.kind == Some(f) && n.source.frame.is_none() && n.pages <= 1
}

/// What was chosen: format, quality, replace the file.
fn choose(hwnd: HWND, n: &Now) -> Option<(Format, u8, bool)> {
    let formats = Format::available();
    let (last, quality) = LAST.get();
    let first = n.kind.or(last).filter(|f| formats.contains(f)).unwrap_or(if n.transparent { Format::Png } else { Format::Jpeg });
    let chosen = Cell::new((first, quality));
    let refresh = |h: HWND| {
        let (f, q) = chosen.get();
        let get = |id: usize| unsafe { GetDlgItem(h, id as i32) };
        set_text(get(NOTE), &warnings(n, f));
        set_text(get(PERCENT), &if f.has_quality() { q.to_string() } else { "\u{2013}".into() });
        unsafe {
            EnableWindow(get(QUALITY), i32::from(f.has_quality()));
            EnableWindow(get(REPLACE), i32::from(can_replace(n, f)));
        }
    };
    let on = |h: HWND, id: usize, code: u32| -> Option<usize> {
        let read = |id: usize, msg| send(unsafe { GetDlgItem(h, id as i32) }, msg, 0, 0);
        match id {
            FORMAT if code == CBN_SELCHANGE => {
                if let Some(&f) = usize::try_from(read(FORMAT, CB_GETCURSEL)).ok().and_then(|i| formats.get(i)) {
                    chosen.set((f, chosen.get().1));
                    refresh(h);
                }
                None
            }
            QUALITY => {
                chosen.set((chosen.get().0, read(QUALITY, TBM_GETPOS).clamp(1, 100) as u8));
                set_text(unsafe { GetDlgItem(h, PERCENT as i32) }, &chosen.get().1.to_string());
                None
            }
            REPLACE => can_replace(n, chosen.get().0).then_some(id),
            id if id == IDOK as usize => Some(id),
            _ => None,
        }
    };
    let title = t!("Сохранить как", "Save as", ja: "名前を付けて保存", pt: "Salvar como", zh: "另存为", es: "Guardar como", de: "Speichern unter", fr: "Enregistrer sous", tr: "Farklı kaydet", tw: "另存新檔", uk: "Зберегти як");
    let build = |h: HWND, wide: i32| {
        let side = px(16);
        let texts = [
            t!("Формат", "Format", ja: "形式", pt: "Formato", zh: "格式", es: "Formato", de: "Format", fr: "Format", tr: "Biçim", tw: "格式", uk: "Формат"),
            t!("Качество", "Quality", ja: "画質", pt: "Qualidade", zh: "质量", es: "Calidad", de: "Qualität", fr: "Qualité", tr: "Kalite", tw: "品質", uk: "Якість"),
        ];
        let column = side + texts.iter().map(|s| dialog::text_width(h, s)).max().unwrap_or(0) + px(12);
        let mut y = side;
        y += dialog::note(h, 0, &format!("{}  \u{B7}  {} \u{D7} {}", n.source.path.file_name().unwrap_or_default().to_string_lossy(), n.size.0, n.size.1), side, y, wide - 2 * side) + px(14);
        place(ctl(h, "STATIC", texts[0], 0, 0, 0), side, y + px(4), column - side, px(20));
        let list = ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, FORMAT);
        for f in &formats {
            send(list, CB_ADDSTRING, 0, w(f.name()).as_ptr() as isize);
        }
        send(list, CB_SETCURSEL, formats.iter().position(|f| *f == first).unwrap_or(0), 0);
        place(list, column, y, wide - column - side, px(200));
        y += px(36);
        place(ctl(h, "STATIC", texts[1], 0, 0, 0), side, y + px(4), column - side, px(20));
        let slider = ctl(h, "msctls_trackbar32", "", WS_TABSTOP, 0, QUALITY);
        send(slider, TBM_SETRANGE, 0, 1 | 100 << 16);
        send(slider, TBM_SETPOS, 1, quality as isize);
        place(slider, column - px(8), y, wide - column - side - px(28), px(28));
        place(ctl(h, "STATIC", "", 0, 0, PERCENT), wide - side - px(28), y + px(4), px(28), px(20));
        y += px(40);
        // room for the longest there can be: the format changes while the window is open
        let longest = formats.iter().map(|f| warnings(n, *f)).max_by_key(|s| s.chars().count() + 80 * s.matches('\n').count()).unwrap_or_default();
        y += dialog::note(h, NOTE, &longest, side, y, wide - 2 * side) + px(16);
        let copy = t!("Сохранить новый файл…", "Save a new file…", ja: "新しいファイルに保存…", pt: "Salvar novo arquivo…", zh: "保存为新文件…", es: "Guardar archivo nuevo…", de: "Neue Datei speichern…", fr: "Enregistrer un nouveau fichier…", tr: "Yeni dosya kaydet…", tw: "儲存為新檔案…", uk: "Зберегти новий файл…");
        let replace = t!("Заменить этот файл", "Replace this file", ja: "このファイルを置き換え", pt: "Substituir este arquivo", zh: "替换此文件", es: "Reemplazar este archivo", de: "Diese Datei ersetzen", fr: "Remplacer ce fichier", tr: "Bu dosyayı değiştir", tw: "取代此檔案", uk: "Замінити цей файл");
        let end = dialog::buttons(h, &[(IDOK as usize, copy), (REPLACE, replace), (IDCANCEL as usize, cancel())], y, wide);
        refresh(h);
        (end + side, list)
    };
    let answer = dialog::run(hwnd, title, 480, build, &on);
    if answer == IDCANCEL as usize {
        return None;
    }
    let (f, q) = chosen.get();
    LAST.set((Some(f), q));
    Some((f, q, answer == REPLACE))
}

/// The extension must tell the format: "a.png" typed for a JPEG becomes "a.png.jpg".
fn with_extension(p: PathBuf, f: Format) -> PathBuf {
    if p.extension().is_some_and(|e| f.extensions().iter().any(|x| e.eq_ignore_ascii_case(x))) {
        return p;
    }
    let mut name = p.into_os_string();
    name.push(format!(".{}", f.extensions()[0]));
    name.into()
}

/// Asks where to, in Windows' own window, which also asks before a file is overwritten.
fn target(hwnd: HWND, n: &Now, f: Format) -> Option<PathBuf> {
    let own = n.source.path.extension().and_then(|e| e.to_str()).filter(|e| f.extensions().iter().any(|x| e.eq_ignore_ascii_case(x)));
    let free = store::beside(&n.source.path, what_was_done(&n.source.steps, n.source.turns), own.unwrap_or(f.extensions()[0]));
    let mask = f.extensions().iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
    let typed = save_file(hwnd, &free.to_string_lossy(), &format!("{}|{mask}|", f.name()))?;
    let p = with_extension(typed.clone(), f);
    if p != typed && p.exists() && !confirm(hwnd, &tf!("«{}» уже есть. Заменить?", "“{}” already exists. Replace it?", ja: "「{}」は既に存在します。置き換えますか？", pt: "“{}” já existe. Substituir?", zh: "“{}”已存在。要替换吗？", es: "«{}» ya existe. ¿Reemplazarlo?", de: "„{}“ ist schon vorhanden. Ersetzen?", fr: "« {} » existe déjà. Le remplacer ?", tr: "“{}” zaten var. Değiştirilsin mi?", tw: "「{}」已存在。要取代嗎？", uk: "«{}» уже є. Замінити?", p.file_name().unwrap_or_default().to_string_lossy())) {
        return None;
    }
    Some(p)
}

pub(crate) fn ask(hwnd: HWND) {
    let Some(mut n) = now() else { return };
    n.motion = motion::has(&n.source.path);
    let of = crate::GEN.load(Relaxed);
    let Some((format, quality, replace)) = choose(hwnd, &n) else { return };
    let Some(to) = (if replace { Some(n.source.path.clone()) } else { target(hwnd, &n, format) }) else { return };
    // the file that gets replaced, this one or another, may hold a video
    if motion::has(&to) && !motion::may_drop(hwnd, &to) {
        return;
    }
    let steps = n.source.steps.len();
    start(hwnd, of, steps, move |h| {
        let written = encode::make(&n.source, format, quality).and_then(|(file, size)| store::put(h, &to, &file, true, |b| encode::check(b, size)));
        let stored = written.map_err(|e| tf!("Не удалось сохранить: {}", "Could not save: {}", ja: "保存できませんでした: {}", pt: "Não foi possível salvar: {}", zh: "无法保存：{}", es: "No se pudo guardar: {}", de: "Speichern nicht möglich: {}", fr: "Enregistrement impossible : {}", tr: "Kaydedilemedi: {}", tw: "無法儲存：{}", uk: "Не вдалося зберегти: {}", e))?;
        let said = tf!("Сохранено: {}", "Saved: {}", ja: "保存しました: {}", pt: "Salvo: {}", zh: "已保存：{}", es: "Guardado: {}", de: "Gespeichert: {}", fr: "Enregistré : {}", tr: "Kaydedildi: {}", tw: "已儲存：{}", uk: "Збережено: {}", stored.path.file_name().unwrap_or_default().to_string_lossy());
        Ok((stored, (said, false)))
    });
}

/// Another kind of writing that goes the same way: the window waits for it and shows the result.
pub(crate) fn in_background(hwnd: HWND, job: impl FnOnce(isize) -> Done + Send + 'static) {
    start(hwnd, crate::GEN.load(Relaxed), usize::MAX, job);
}

fn start(hwnd: HWND, of: u32, steps: usize, job: impl FnOnce(isize) -> Done + Send + 'static) {
    if BUSY.swap(true, Relaxed) {
        return;
    }
    toast::stay(hwnd, t!("Сохранение…", "Saving…", ja: "保存中…", pt: "Salvando…", zh: "正在保存…", es: "Guardando…", de: "Wird gespeichert…", fr: "Enregistrement…", tr: "Kaydediliyor…", tw: "正在儲存…", uk: "Збереження…"));
    let h = hwnd as isize;
    std::thread::spawn(move || {
        crate::decode::com_init();
        let p = Box::into_raw(Box::new(Finished { what: job(h), steps, of }));
        if unsafe { PostMessageW(h as HWND, WM_STORED, 0, p as isize) } == 0 {
            drop(unsafe { Box::from_raw(p) });
        }
    });
}

/// WM_STORED: the file is written, or not.
pub(crate) fn finished(hwnd: HWND, f: Finished) {
    BUSY.store(false, Relaxed);
    toast::hide(hwnd);
    let here = f.of == crate::GEN.load(Relaxed);
    let (stored, (said, in_box)) = match f.what {
        Ok(s) => s,
        Err(e) => {
            CLOSING.set(false); // the changes are still there
            store::complain(hwnd, &e);
            return;
        }
    };
    if here {
        EDIT.with_borrow_mut(|e| if e.steps.len() == f.steps { e.saved = f.steps });
    }
    if let Some(old) = &stored.old {
        store::tell_kept(hwnd, old);
    }
    if CLOSING.get() {
        unsafe { DestroyWindow(hwnd) };
        return;
    }
    let same_folder = |a: Option<&Path>, b: Option<&Path>| a == b;
    let shown = APP.with_borrow(|a| a.files.get(a.idx).cloned());
    if here && loading::is_pic(&stored.path) && same_folder(stored.path.parent(), shown.as_deref().and_then(Path::parent)) {
        loading::open(hwnd, &stored.path);
    }
    if in_box {
        store::complain(hwnd, &said);
    } else {
        toast::show(hwnd, &said);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::frame::Area;

    #[test]
    fn the_name_tells_the_format_and_what_was_done() {
        let p = |s: &str| PathBuf::from(s);
        assert_eq!(with_extension(p("a.JPEG"), Format::Jpeg), p("a.JPEG"));
        assert_eq!(with_extension(p("a.png"), Format::Jpeg), p("a.png.jpg"));
        assert_eq!(with_extension(p("a.b"), Format::Tiff), p("a.b.tif"));
        let crop = Step::Crop(Area { x: 0, y: 0, w: 1, h: 1 });
        assert_eq!([what_was_done(&[Step::Size(1, 1), crop], 0), what_was_done(&[Step::Turn(1), Step::Size(1, 1)], 0), what_was_done(&[], 3), what_was_done(&[], 0)], ["обрезано", "другой размер", "повёрнуто", ""]);
    }

    #[test]
    fn a_file_with_more_than_what_is_shown_is_not_replaced() {
        let n = |kind, pages, frame| Now { source: Source { path: "a.tif".into(), page: 0, frame, turns: 0, steps: Vec::new() }, kind: Some(kind), pages, transparent: true, size: (1, 1), motion: false };
        assert!(can_replace(&n(Format::Tiff, 1, None), Format::Tiff));
        assert!(!can_replace(&n(Format::Tiff, 2, None), Format::Tiff));
        assert!(!can_replace(&n(Format::Png, 1, None), Format::Tiff));
        assert!(!can_replace(&n(Format::WebP, 1, Some(0)), Format::WebP));
        assert!(warnings(&Now { motion: true, ..n(Format::Jpeg, 1, None) }, Format::Jpeg).contains("видео"));
        assert!(warnings(&n(Format::Png, 1, None), Format::Jpeg).contains("белыми") && warnings(&n(Format::Png, 1, None), Format::Png).is_empty());
    }
}
