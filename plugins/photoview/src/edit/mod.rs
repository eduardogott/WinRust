//! Changing the picture: crop, resize, save in another format. The changes are a list of steps; they are done on the picture
//! on the screen, and once more on the file when it is saved (`encode`). Nothing is written before that.
mod crop;
mod encode;
pub(crate) mod frame;
mod motion;
pub(crate) mod pixels;
mod resize;
mod save;
mod size;
use crate::{APP, App, GEN, WM_EDITED, decode::Img, render, store, title, toast, wide};
use std::{
    cell::{Cell, RefCell},
    ptr::null,
    sync::{Arc, atomic::Ordering::Relaxed},
};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::InvalidateRect,
    UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MessageBoxW, PostMessageW},
};
use winrust_common::t;

pub(crate) use crop::{active as cropping, begin as crop, draw, message, room};
pub(crate) use resize::ask as resize;
pub(crate) use resize::cancel;
pub(crate) use save::{Finished, ask as save, busy, finished, in_background};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Step { Crop(frame::Area), Size(i32, i32), Turn(u8) }

#[derive(Default)]
struct Edit {
    base: Option<Arc<Img>>, // the picture before the first step: undo starts from it again
    steps: Vec<Step>,
    saved: usize, // so many of the steps are in a file
}
thread_local! {
    static EDIT: RefCell<Edit> = RefCell::new(Edit::default());
    static WORKING: Cell<bool> = const { Cell::new(false) };
}

/// lparam of WM_EDITED, boxed: the picture it was for (as in GEN), all the steps now, the result.
pub(crate) struct Edited(u32, Vec<Step>, Option<Img>);

/// Another picture is on the screen.
pub(crate) fn forget() {
    EDIT.set(Edit::default());
    crop::leave();
}

pub(crate) fn steps() -> Vec<Step> {
    EDIT.with_borrow(|e| e.steps.clone())
}

pub(crate) fn changed() -> bool {
    EDIT.with_borrow(|e| !e.steps.is_empty())
}

pub(crate) fn unsaved() -> bool {
    EDIT.with_borrow(|e| e.steps.len() != e.saved)
}

/// The steps in a row on `img`, for the clipboard. None: no memory.
pub(crate) fn applied(img: &Img, steps: &[Step]) -> Option<Img> {
    let mut now: Option<Img> = None;
    for s in steps {
        let i = now.as_ref().unwrap_or(img);
        let p = pixels::step(pixels::View { w: i.w, h: i.h, px: &i.bgra, deep: false }, s)?;
        now = Some(Img { w: p.w, h: p.h, bgra: p.px, alpha: img.alpha });
    }
    now
}

/// The picture that can be changed now: one that is loaded and stands still.
fn ready(hwnd: HWND, a: &App) -> Option<Arc<Img>> {
    if a.loading() || WORKING.get() || save::busy() {
        return None;
    }
    if a.player.is_some() {
        toast::show(hwnd, t!("Анимацию нельзя обрезать или изменить её размер. «Сохранить как» сохранит показанный кадр.", "An animation cannot be cropped or resized. “Save as” saves the frame that is shown.", ja: "アニメーションは切り抜きやサイズ変更ができません。「名前を付けて保存」で表示中のフレームを保存できます。", pt: "Uma animação não pode ser cortada nem redimensionada. “Salvar como” salva o quadro exibido.", zh: "动画不能裁剪或调整大小。“另存为”会保存当前显示的帧。", es: "Una animación no se puede recortar ni cambiar de tamaño. «Guardar como» guarda el fotograma que se ve.", de: "Animationen lassen sich nicht zuschneiden oder skalieren. „Speichern unter“ speichert das gezeigte Einzelbild.", fr: "Une animation ne peut être ni rognée ni redimensionnée. « Enregistrer sous » enregistre l’image affichée.", tr: "Animasyon kırpılamaz veya yeniden boyutlandırılamaz. “Farklı kaydet” görünen kareyi kaydeder.", tw: "動畫無法裁剪或調整大小。「另存新檔」會儲存目前顯示的畫面。", uk: "Анімацію не можна обрізати чи змінити її розмір. «Зберегти як» збереже показаний кадр."));
        return None;
    }
    a.img.clone()
}

/// Does one more step; the picture changes when it is ready.
fn push(hwnd: HWND, s: Step) {
    let Some(img) = APP.with_borrow(|a| ready(hwnd, a)) else { return };
    let all = EDIT.with_borrow_mut(|e| {
        e.base.get_or_insert_with(|| img.clone());
        let mut all = e.steps.clone();
        all.push(s);
        all
    });
    work(hwnd, img, all.clone(), vec![s]);
}

/// Without the last step: all the others again from the picture as it was.
pub(crate) fn undo(hwnd: HWND) {
    if APP.with_borrow(|a| ready(hwnd, a)).is_none() {
        return;
    }
    let Some((base, mut all)) = EDIT.with_borrow(|e| Some((e.base.clone()?, e.steps.clone()))) else { return };
    if all.pop().is_some() {
        work(hwnd, base, all.clone(), all);
    }
}

/// R while there are changes: one of them too, so that undo takes it back.
pub(crate) fn turn(hwnd: HWND, cw: bool) {
    push(hwnd, Step::Turn(if cw { 1 } else { 3 }));
}

fn work(hwnd: HWND, from: Arc<Img>, all: Vec<Step>, todo: Vec<Step>) {
    WORKING.set(true);
    let (h, of) = (hwnd as isize, GEN.load(Relaxed));
    if todo.is_empty() {
        // back at the start: no copy of it is needed
        done(hwnd, of, all, Some(from));
        return;
    }
    std::thread::spawn(move || {
        crate::decode::com_init();
        let p = Box::into_raw(Box::new(Edited(of, all, applied(&from, &todo))));
        drop(from);
        if unsafe { PostMessageW(h as HWND, WM_EDITED, 0, p as isize) } == 0 {
            drop(unsafe { Box::from_raw(p) });
        }
    });
}

/// WM_EDITED: the changed picture is there.
pub(crate) fn arrived(hwnd: HWND, Edited(of, all, img): Edited) {
    done(hwnd, of, all, img.map(Arc::new));
}

fn done(hwnd: HWND, of: u32, all: Vec<Step>, img: Option<Arc<Img>>) {
    WORKING.set(false);
    if of != GEN.load(Relaxed) {
        return; // another picture was opened meanwhile
    }
    let Some(img) = img else {
        store::complain(hwnd, t!("Не удалось изменить изображение: недостаточно памяти.", "The picture could not be changed: not enough memory.", ja: "メモリ不足のため画像を変更できませんでした。", pt: "Não foi possível alterar a imagem: memória insuficiente.", zh: "内存不足，无法更改图片。", es: "No se pudo modificar la imagen: memoria insuficiente.", de: "Das Bild konnte nicht geändert werden: zu wenig Speicher.", fr: "Impossible de modifier l’image : mémoire insuffisante.", tr: "Resim değiştirilemedi: yetersiz bellek.", tw: "記憶體不足，無法變更圖片。", uk: "Не вдалося змінити зображення: не вистачає пам’яті."));
        return;
    };
    EDIT.with_borrow_mut(|e| {
        // steps taken back and done anew are not the ones in the file
        if all.len() < e.saved {
            e.saved = usize::MAX;
        }
        if all.is_empty() {
            *e = Edit::default();
        } else {
            e.steps = all;
        }
    });
    render::cancel_hq(hwnd);
    APP.with_borrow_mut(|a| {
        a.img = Some(img);
        a.img_gen = a.img_gen.wrapping_add(1);
        a.small.clear();
        (a.zoom, a.off, a.immediate_hq) = (None, (0.0, 0.0), true);
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
    title(hwnd);
}

/// WM_CLOSE: may the window go now? A file that is being written is finished first.
pub(crate) fn may_close(hwnd: HWND) -> bool {
    if save::busy() {
        save::close_later();
        return false;
    }
    leave(hwnd)
}

/// A question before something is lost; No is the answer that Enter gives.
fn really(hwnd: HWND, text: &str) -> bool {
    let title = t!("Просмотр фото", "Photo viewer", ja: "フォト ビューアー", pt: "Visualizador de fotos", zh: "图片查看器", es: "Visor de fotos", de: "Fotoanzeige", fr: "Visionneuse de photos", tr: "Fotoğraf görüntüleyici", tw: "相片檢視器", uk: "Перегляд фото", ko: "사진 뷰어");
    unsafe { MessageBoxW(hwnd, wide(text).as_ptr(), wide(title).as_ptr(), MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES }
}

/// Before the picture goes: may its changes be lost? True when there are none.
pub(crate) fn leave(hwnd: HWND) -> bool {
    if !unsaved() {
        return true;
    }
    let text = t!("Изменения этого изображения не сохранены.\n\nОтказаться от них?", "The changes to this picture are not saved.\n\nDiscard them?", ja: "この画像の変更は保存されていません。\n\n破棄しますか？", pt: "As alterações desta imagem não foram salvas.\n\nDescartá-las?", zh: "这张图片的更改尚未保存。\n\n要放弃更改吗？", es: "Los cambios de esta imagen no se han guardado.\n\n¿Descartarlos?", de: "Die Änderungen an diesem Bild sind nicht gespeichert.\n\nVerwerfen?", fr: "Les modifications de cette image ne sont pas enregistrées.\n\nLes abandonner ?", tr: "Bu resimdeki değişiklikler kaydedilmedi.\n\nVazgeçilsin mi?", tw: "此圖片的變更尚未儲存。\n\n要捨棄嗎？", uk: "Зміни цього зображення не збережено.\n\nВідмовитися від них?");
    let yes = really(hwnd, text);
    if yes {
        EDIT.with_borrow_mut(|e| e.saved = e.steps.len()); // not asked twice
    }
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_follow_one_another() {
        let img = Img { w: 3, h: 2, bgra: (0..6u8).flat_map(|i| [i, i, i, 255]).collect(), alpha: false }; // 0 1 2 / 3 4 5
        let out = applied(&img, &[Step::Turn(1), Step::Crop(frame::Area { x: 0, y: 1, w: 2, h: 2 }), Step::Turn(3)]).unwrap();
        assert_eq!((out.w, out.h, out.bgra.chunks_exact(4).map(|p| p[0]).collect::<Vec<_>>()), (2, 2, vec![1, 2, 4, 5]));
        assert!(applied(&img, &[Step::Crop(frame::Area { x: 0, y: 0, w: 4, h: 1 })]).is_none());
        assert!(applied(&img, &[]).is_none(), "nothing to copy");
    }
}
