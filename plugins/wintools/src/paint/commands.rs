//! What the menus, the keys and the bar do.
use super::canvas::Canvas;
use super::files::{self, Format};
use super::history::Change;
use super::selection::Selection;
use super::state::*;
use super::texts::{self, label, no_memory};
use super::tools::Tool;
use super::{clipboard, input, options, sheet, sizes, transform};
use crate::gui::*;
use std::path::PathBuf;
use winrust_common::{t, tf};

const READS: &str = "*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.webp|*.png;*.jpg;*.jpeg;*.jpe;*.jfif;*.bmp;*.dib;*.gif;*.tif;*.tiff;*.webp;*.ico;*.heic;*.avif|*.*|*.*|";
const WRITES: &str = "*.png|*.png|*.jpg|*.jpg;*.jpeg|*.bmp|*.bmp|";

fn wait<R>(f: impl FnOnce() -> R) -> R {
    unsafe {
        let old = SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_WAIT));
        let r = f();
        SetCursor(old);
        r
    }
}

/// true = the picture may be thrown away (saved, or the user said so).
pub fn may_discard() -> bool {
    let Some((true, name)) = with(|a| (a.changed(), a.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()))) else { return true };
    let name = name.unwrap_or_else(|| texts::untitled().into());
    let ask = tf!("Сохранить изменения в «{}»?", "Save changes to '{}'?", ja: "「{}」への変更を保存しますか？", pt: "Salvar as alterações em “{}”?", zh: "要保存对“{}”的更改吗？", es: "¿Guardar los cambios en «{}»?", de: "Änderungen an „{}“ speichern?", fr: "Enregistrer les modifications de « {} » ?", tr: "“{}” dosyasındaki değişiklikler kaydedilsin mi?", tw: "要儲存對「{}」所做的變更嗎？", uk: "Зберегти зміни в «{}»?", ko: "‘{}’의 변경 내용을 저장할까요?", name);
    match msg_box(main_h(), &ask, MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => save(false),
        IDNO => true,
        _ => false,
    }
}

/// Opens a file; the picture that is there has been taken care of.
pub fn load(p: PathBuf) -> bool {
    match wait(|| files::read(&p)) {
        Ok(c) => {
            with(|a| a.load(c, Some(p)));
            all_new();
            true
        }
        Err(e) => {
            info(main_h(), &tf!("Не удалось открыть «{}»: {}", "Could not open '{}': {}", ja: "「{}」を開けませんでした: {}", pt: "Não foi possível abrir “{}”: {}", zh: "无法打开“{}”：{}", es: "No se pudo abrir «{}»: {}", de: "„{}“ konnte nicht geöffnet werden: {}", fr: "Impossible d’ouvrir « {} » : {}", tr: "“{}” açılamadı: {}", tw: "無法開啟「{}」：{}", uk: "Не вдалося відкрити «{}»: {}", ko: "‘{}’을(를) 열 수 없습니다: {}", p.file_name().unwrap_or_default().to_string_lossy(), e));
            false
        }
    }
}

pub fn open(p: PathBuf) {
    if may_discard() {
        load(p);
    }
}

/// Where to: the file itself when its format can be written, else what the user picks.
fn target(as_new: bool) -> Option<PathBuf> {
    let path = with(|a| a.path.clone())?;
    if let Some(p) = path.as_ref().filter(|p| !as_new && Format::of(p).is_some()) {
        return Some(p.clone());
    }
    let first = path.map_or_else(|| PathBuf::from(format!("{}.png", texts::untitled())), |p| if Format::of(&p).is_some() { p } else { p.with_extension("png") });
    let typed = save_file(main_h(), &first.to_string_lossy(), WRITES)?;
    if Format::of(&typed).is_some() {
        return Some(typed);
    }
    let mut full = typed.into_os_string();
    full.push(".png");
    let full = PathBuf::from(full);
    let over = tf!("«{}» уже есть. Заменить?", "“{}” already exists. Replace it?", ja: "「{}」は既に存在します。置き換えますか？", pt: "“{}” já existe. Substituir?", zh: "“{}”已存在。要替换吗？", es: "«{}» ya existe. ¿Reemplazarlo?", de: "„{}“ ist schon vorhanden. Ersetzen?", fr: "« {} » existe déjà. Le remplacer ?", tr: "“{}” zaten var. Değiştirilsin mi?", tw: "「{}」已存在。要取代嗎？", uk: "«{}» уже є. Замінити?", ko: "‘{}’이(가) 이미 있습니다. 바꿀까요?", full.file_name().unwrap_or_default().to_string_lossy());
    (!full.exists() || confirm(main_h(), &over)).then_some(full)
}

/// true = the picture is in a file now.
pub fn save(as_new: bool) -> bool {
    with(|a| a.settle());
    let Some(p) = target(as_new) else { return false };
    write(p)
}

pub fn write(p: PathBuf) -> bool {
    let Some(format) = Format::of(&p) else { return false };
    let made = wait(|| with(|a| files::encode(&a.canvas, format)));
    let Some(made) = made else { return false };
    match made.map_err(|e| e.message()).and_then(|b| crate::notepad::write_atomic(&p, &b).map_err(|e| e.to_string())) {
        Ok(()) => {
            with(|a| {
                a.path = Some(p);
                a.history.saved();
            });
            titles();
            true
        }
        Err(e) => {
            info(main_h(), &tf!("Не удалось сохранить: {}", "Could not save: {}", ja: "保存できませんでした: {}", pt: "Não foi possível salvar: {}", zh: "无法保存：{}", es: "No se pudo guardar: {}", de: "Speichern nicht möglich: {}", fr: "Enregistrement impossible : {}", tr: "Kaydedilemedi: {}", tw: "無法儲存：{}", uk: "Не вдалося зберегти: {}", ko: "저장할 수 없습니다: {}", e));
            false
        }
    }
}

/// Asks for a size, starting from the picture's own.
fn ask_size(id: usize) -> Option<(i32, i32)> {
    let now = with(|a| (a.canvas.w, a.canvas.h))?;
    let name = label(id);
    let title = format!("{}  (800 x 600, 800 x, 50%)", name.split('\t').next().unwrap_or_default().trim_end_matches('…'));
    let typed = prompt(main_h(), &title, &format!("{} x {}", now.0, now.1))?;
    let size = sizes::parse(&typed, now);
    if size.is_none() {
        info(main_h(), texts::bad_size());
    }
    size
}

/// Puts a new picture in the place of this one as one step, or says that there is no memory.
fn become_(make: impl FnOnce(&App) -> Option<Canvas>) {
    let done = wait(|| with(|a| {
        a.settle();
        make(a).map(|new| a.replace(new)).is_some()
    }));
    if done == Some(false) {
        info(main_h(), no_memory());
    }
    all_new();
}

fn turn(c: Change) {
    let done = with(|a| {
        a.settle();
        a.apply(c)
    });
    if done == Some(false) {
        info(main_h(), no_memory());
    }
    all_new();
}

/// Holds `c` over the picture at `at`, or in the corner that is seen. A larger one makes the picture larger.
pub fn hold(c: Canvas, at: Option<(i32, i32)>) {
    let done = with(|a| {
        a.settle();
        let (w, h) = (a.canvas.w.max(c.w), a.canvas.h.max(c.h));
        if at.is_none() && (w, h) != (a.canvas.w, a.canvas.h) {
            let Some(wider) = a.canvas.framed(w, h, a.colours[1]) else { return false };
            a.replace(wider);
        }
        let seen = a.view.pixel(0, 0);
        let (x, y) = at.unwrap_or((seen.0.clamp(0, a.canvas.w - c.w), seen.1.clamp(0, a.canvas.h - c.h)));
        a.sel = Selection::held(c, x, y);
        true
    });
    if done == Some(false) {
        info(main_h(), no_memory());
    }
    all_new();
}

fn copy() -> bool {
    let c = with(|a| if a.sel.area().is_empty() { a.canvas.copy(a.canvas.whole()) } else { a.sel.pixels(&a.canvas) }).flatten();
    let done = wait(|| c.is_some_and(|c| clipboard::copy(main_h(), &c)));
    if !done {
        info(main_h(), t!("Не удалось скопировать: буфер обмена занят или рисунок слишком большой.", "Could not copy: the clipboard is busy or the picture is too large.", ja: "コピーできませんでした。クリップボードが使用中か、画像が大きすぎます。", pt: "Não foi possível copiar: a área de transferência está ocupada ou a imagem é grande demais.", zh: "无法复制：剪贴板正忙或图片太大。", es: "No se pudo copiar: el portapapeles está ocupado o la imagen es demasiado grande.", de: "Kopieren nicht möglich: Die Zwischenablage ist belegt oder das Bild zu groß.", fr: "Copie impossible : le Presse-papiers est occupé ou l’image est trop grande.", tr: "Kopyalanamadı: pano meşgul ya da resim çok büyük.", tw: "無法複製：剪貼簿忙碌中或圖片太大。", uk: "Не вдалося скопіювати: буфер обміну зайнятий або малюнок завеликий.", ko: "복사할 수 없습니다. 클립보드가 사용 중이거나 그림이 너무 큽니다."));
    }
    done
}

fn delete() {
    with(|a| {
        a.refresh(a.sel.area());
        let colour = a.colours[1];
        let patch = a.sel.delete(&mut a.canvas, colour);
        a.history.push(Change::Patch(patch));
    });
    titles();
}

fn step_back(redo: bool) {
    let new_size = with(|a| {
        a.refresh(a.sel.area());
        if !redo && a.sel.cancel(&mut a.canvas) {
            a.refresh_all();
            return false;
        }
        a.settle();
        let size = (a.canvas.w, a.canvas.h);
        let part = if redo { a.history.redo(&mut a.canvas) } else { a.history.undo(&mut a.canvas) };
        a.refresh(part.unwrap_or_default());
        size != (a.canvas.w, a.canvas.h)
    });
    if new_size == Some(true) { all_new() } else { titles() }
}

/// Any command. What the mouse is doing ends first.
pub fn command(id: usize) {
    with(input::up);
    unsafe { ReleaseCapture() };
    let shift = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    let middle = with(|a| (a.view.wide / 2, a.view.high / 2)).unwrap_or_default();
    match id {
        texts::NEW => {
            if may_discard() {
                if let Some((w, h)) = ask_size(id) {
                    match with(|a| Canvas::new(w, h, a.colours[1])).flatten() {
                        Some(c) => with(|a| a.load(c, None)).unwrap_or_default(),
                        None => info(main_h(), no_memory()),
                    }
                    all_new();
                }
            }
        }
        texts::OPEN => {
            if may_discard() {
                if let Some(p) = open_file(main_h(), READS) {
                    load(p);
                }
            }
        }
        texts::SAVE | texts::SAVE_AS => {
            save(id == texts::SAVE_AS || shift);
        }
        texts::EXIT => {
            send(main_h(), WM_CLOSE, 0, 0);
        }
        texts::UNDO => step_back(shift), // Ctrl+Shift+Z is redo
        texts::REDO => step_back(true),
        texts::COPY => {
            copy();
        }
        texts::CUT => {
            if with(|a| !a.sel.area().is_empty()) == Some(true) && copy() {
                delete();
            }
        }
        texts::PASTE => match wait(|| clipboard::paste(main_h())) {
            Some(Ok(c)) => hold(c, None),
            Some(Err(e)) => info(main_h(), &e),
            None => info(main_h(), t!("В буфере обмена нет рисунка.", "There is no picture on the clipboard.", ja: "クリップボードに画像がありません。", pt: "Não há imagem na área de transferência.", zh: "剪贴板中没有图片。", es: "No hay ninguna imagen en el portapapeles.", de: "In der Zwischenablage ist kein Bild.", fr: "Le Presse-papiers ne contient pas d’image.", tr: "Panoda resim yok.", tw: "剪貼簿中沒有圖片。", uk: "У буфері обміну немає малюнка.", ko: "클립보드에 그림이 없습니다.")),
        },
        texts::DELETE => delete(),
        texts::ALL => {
            sheet::set_tool(Tool::Select);
            with(|a| {
                a.settle();
                a.sel = Selection::Frame(a.canvas.whole());
                a.refresh_all();
            });
            titles();
        }
        texts::CROP => {
            let area = with(|a| a.sel.area().cut(a.canvas.whole())).unwrap_or_default();
            if !area.is_empty() {
                become_(|a| a.canvas.copy(area));
            }
        }
        texts::BIGGER | texts::SMALLER => sheet::zoom_step(id == texts::BIGGER, middle),
        texts::REAL => sheet::zoom_to(100, middle),
        texts::FIT => sheet::zoom_to(with(|a| a.view.fitting((a.canvas.w, a.canvas.h))).unwrap_or(100), middle),
        texts::GRID => {
            with(|a| {
                a.grid = !a.grid;
                a.refresh_all();
            });
        }
        texts::RESIZE => {
            if let Some((w, h)) = ask_size(id) {
                become_(|a| transform::resized(&a.canvas, w, h));
            }
        }
        texts::FRAME => {
            if let Some((w, h)) = ask_size(id) {
                become_(|a| a.canvas.framed(w, h, a.colours[1]));
            }
        }
        texts::RIGHT => turn(Change::Turn(1)),
        texts::LEFT => turn(Change::Turn(3)),
        texts::HALF => turn(Change::Turn(2)),
        texts::MIRROR => turn(Change::Mirror),
        texts::FLIP => turn(Change::UpsideDown),
        texts::INVERT => turn(Change::Invert),
        texts::GREY => become_(|a| {
            let mut c = a.canvas.copy(a.canvas.whole())?;
            c.grey();
            Some(c)
        }),
        texts::CLEAR => become_(|a| Canvas::new(a.canvas.w, a.canvas.h, a.colours[1])),
        _ => options::choice(id),
    }
}
