//! The right-click menu: everything that can be done with the picture, with the key that does it.
use crate::{APP, edit, keys::KeyAction, stage, wide, wndproc::run};
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{ClientToScreen, PtInRect},
    UI::WindowsAndMessaging::*,
};
use winrust_common::{shortcuts::{self, Action}, t};

enum Key { Of(Action), Fixed(&'static str) }

struct Line { does: KeyAction, text: &'static str, key: Key, on: bool }

fn lines() -> Vec<Option<Line>> {
    let (file, picture, still, undo) = APP.with_borrow(|a| (!a.files.is_empty() && !a.loading(), a.img.is_some() && !a.loading(), a.player.is_none(), edit::changed()));
    let line = |does, text, key, on| Some(Line { does, text, key: Key::Of(key), on });
    vec![
        line(KeyAction::Crop, t!("Обрезать", "Crop", ja: "切り抜き", pt: "Cortar", zh: "裁剪", es: "Recortar", de: "Zuschneiden", fr: "Rogner", tr: "Kırp", tw: "裁剪", uk: "Обрізати"), Action::PhotoCrop, picture && still),
        line(KeyAction::Resize, t!("Изменить размер…", "Resize…", ja: "サイズの変更…", pt: "Redimensionar…", zh: "调整大小…", es: "Cambiar tamaño…", de: "Größe ändern…", fr: "Redimensionner…", tr: "Yeniden boyutlandır…", tw: "調整大小…", uk: "Змінити розмір…"), Action::PhotoResize, picture && still),
        line(KeyAction::Rotate(true), t!("Повернуть по часовой", "Rotate clockwise", ja: "右に回転", pt: "Girar no sentido horário", zh: "顺时针旋转", es: "Girar a la derecha", de: "Im Uhrzeigersinn drehen", fr: "Faire pivoter à droite", tr: "Sağa döndür", tw: "順時針旋轉", uk: "Повернути за годинниковою"), Action::PhotoRotateCw, picture),
        Some(Line { does: KeyAction::Undo, text: t!("Отменить изменение", "Undo the change", ja: "変更を元に戻す", pt: "Desfazer a alteração", zh: "撤销更改", es: "Deshacer el cambio", de: "Änderung rückgängig machen", fr: "Annuler la modification", tr: "Değişikliği geri al", tw: "復原變更", uk: "Скасувати зміну"), key: Key::Fixed("Ctrl+Z"), on: undo }),
        line(KeyAction::Save, t!("Сохранить как…", "Save as…", ja: "名前を付けて保存…", pt: "Salvar como…", zh: "另存为…", es: "Guardar como…", de: "Speichern unter…", fr: "Enregistrer sous…", tr: "Farklı kaydet…", tw: "另存新檔…", uk: "Зберегти як…"), Action::PhotoSave, picture),
        None,
        Some(Line { does: KeyAction::Copy, text: t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", cs: "Kopírovat", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", ko: "복사", uk: "Копіювати"), key: Key::Fixed("Ctrl+C"), on: file }),
        line(KeyAction::Details, t!("Сведения", "Details", ja: "詳細", pt: "Detalhes", zh: "详细信息", cs: "Podrobnosti", es: "Detalles", de: "Details", fr: "Détails", tr: "Ayrıntılar", tw: "詳細資料", ko: "자세히", uk: "Відомості"), Action::PhotoDetails, true),
        None,
        line(KeyAction::Delete, t!("Удалить в корзину", "Delete to the Recycle Bin", ja: "ごみ箱に移動", pt: "Excluir para a Lixeira", zh: "删除到回收站", es: "Enviar a la Papelera de reciclaje", de: "In den Papierkorb verschieben", fr: "Envoyer à la Corbeille", tr: "Geri Dönüşüm Kutusu'na gönder", tw: "移至資源回收筒", uk: "Видалити до кошика"), Action::PhotoDelete, file),
    ]
}

/// Opens it at the mouse; for a key press over the middle of the picture when the mouse is elsewhere.
pub(crate) fn show(hwnd: HWND, by_key: bool) {
    let lines = lines();
    let mut at = POINT::default();
    unsafe {
        let (cw, ch) = APP.with_borrow(|a| stage(hwnd, a));
        let mut corner = POINT::default();
        ClientToScreen(hwnd, &mut corner);
        GetCursorPos(&mut at);
        let inside = PtInRect(&RECT { left: corner.x, top: corner.y, right: corner.x + cw, bottom: corner.y + ch }, at) != 0;
        if by_key && !inside {
            at = POINT { x: corner.x + cw / 2, y: corner.y + ch / 2 };
        }
        let m = CreatePopupMenu();
        for (i, l) in lines.iter().enumerate() {
            let Some(l) = l else {
                AppendMenuW(m, MF_SEPARATOR, 0, null());
                continue;
            };
            let key = match l.key {
                Key::Fixed(s) => s.to_string(),
                Key::Of(a) => Some(shortcuts::get(a)).filter(|k| !k.is_none()).map(|k| k.display()).unwrap_or_default(),
            };
            let s = if key.is_empty() { l.text.to_string() } else { format!("{}\t{key}", l.text) };
            AppendMenuW(m, if l.on { MF_STRING } else { MF_STRING | MF_GRAYED }, i + 1, wide(&s).as_ptr());
        }
        let picked = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, 0, hwnd, null());
        DestroyMenu(m);
        if let Some(l) = usize::try_from(picked - 1).ok().and_then(|i| lines.get(i)?.as_ref()) {
            run(hwnd, l.does);
        }
    }
}
