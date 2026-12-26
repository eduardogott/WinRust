//! The right-click menu: everything that can be done with the picture, with the key that does it.
use crate::{APP, compare, edit, keys::KeyAction, stage, wide, wndproc::run};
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
    let fixed = |does, text, key, on| Some(Line { does, text, key: Key::Fixed(key), on });
    if compare::active() {
        return vec![
            fixed(KeyAction::Side, t!("Другая сторона", "Other side", ja: "反対側を選択", pt: "Outro lado", zh: "切换到另一侧", es: "Otro lado", de: "Andere Seite", fr: "Autre côté", tr: "Diğer taraf", tw: "切換到另一側", uk: "Інший бік"), "Tab", true),
            line(KeyAction::Prev, t!("Предыдущее фото на этой стороне", "Previous picture on this side", ja: "この側の前の画像", pt: "Foto anterior neste lado", zh: "此侧上一张", es: "Imagen anterior en este lado", de: "Vorheriges Bild auf dieser Seite", fr: "Image précédente de ce côté", tr: "Bu taraftaki önceki resim", tw: "此側上一張", uk: "Попереднє фото з цього боку"), Action::PhotoPrev, true),
            line(KeyAction::Next, t!("Следующее фото на этой стороне", "Next picture on this side", ja: "この側の次の画像", pt: "Próxima foto neste lado", zh: "此侧下一张", es: "Imagen siguiente en este lado", de: "Nächstes Bild auf dieser Seite", fr: "Image suivante de ce côté", tr: "Bu taraftaki sonraki resim", tw: "此側下一張", uk: "Наступне фото з цього боку"), Action::PhotoNext, true),
            fixed(KeyAction::Swap, t!("Поменять местами", "Swap the sides", ja: "左右を入れ替え", pt: "Trocar os lados", zh: "交换两侧", es: "Intercambiar los lados", de: "Seiten tauschen", fr: "Échanger les côtés", tr: "Tarafları değiştir", tw: "交換兩側", uk: "Поміняти місцями"), "S", true),
            line(KeyAction::Fit, t!("По размеру окна", "Fit to window", ja: "ウィンドウに合わせる", pt: "Ajustar à janela", zh: "适应窗口", es: "Ajustar a la ventana", de: "An Fenster anpassen", fr: "Ajuster à la fenêtre", tr: "Pencereye sığdır", tw: "適應視窗", uk: "За розміром вікна"), Action::PhotoFit, true),
            line(KeyAction::ActualSize, t!("Реальный размер", "Actual size", ja: "実際のサイズ", pt: "Tamanho real", zh: "实际大小", es: "Tamaño real", de: "Originalgröße", fr: "Taille réelle", tr: "Gerçek boyut", tw: "實際大小", uk: "Справжній розмір"), Action::PhotoActualSize, true),
            None,
            line(KeyAction::Delete, t!("Удалить это фото в корзину", "Delete this one to the Recycle Bin", ja: "この画像をごみ箱に移動", pt: "Excluir esta para a Lixeira", zh: "将这张删除到回收站", es: "Enviar esta a la Papelera de reciclaje", de: "Dieses Bild in den Papierkorb", fr: "Envoyer celle-ci à la Corbeille", tr: "Bunu Geri Dönüşüm Kutusu'na gönder", tw: "將這張移至資源回收筒", uk: "Видалити це фото до кошика"), Action::PhotoDelete, true),
            fixed(KeyAction::Close, t!("Закончить сравнение", "Stop comparing", ja: "比較を終了", pt: "Sair da comparação", zh: "结束比较", es: "Dejar de comparar", de: "Vergleich beenden", fr: "Quitter la comparaison", tr: "Karşılaştırmayı bitir", tw: "結束比較", uk: "Завершити порівняння"), "Esc", true),
        ];
    }
    vec![
        line(KeyAction::Crop, t!("Обрезать", "Crop", ja: "切り抜き", pt: "Cortar", zh: "裁剪", es: "Recortar", de: "Zuschneiden", fr: "Rogner", tr: "Kırp", tw: "裁剪", uk: "Обрізати"), Action::PhotoCrop, picture && still),
        line(KeyAction::Resize, t!("Изменить размер…", "Resize…", ja: "サイズの変更…", pt: "Redimensionar…", zh: "调整大小…", es: "Cambiar tamaño…", de: "Größe ändern…", fr: "Redimensionner…", tr: "Yeniden boyutlandır…", tw: "調整大小…", uk: "Змінити розмір…"), Action::PhotoResize, picture && still),
        line(KeyAction::Rotate(true), t!("Повернуть по часовой", "Rotate clockwise", ja: "右に回転", pt: "Girar no sentido horário", zh: "顺时针旋转", es: "Girar a la derecha", de: "Im Uhrzeigersinn drehen", fr: "Faire pivoter à droite", tr: "Sağa döndür", tw: "順時針旋轉", uk: "Повернути за годинниковою"), Action::PhotoRotateCw, picture),
        Some(Line { does: KeyAction::Undo, text: t!("Отменить изменение", "Undo the change", ja: "変更を元に戻す", pt: "Desfazer a alteração", zh: "撤销更改", es: "Deshacer el cambio", de: "Änderung rückgängig machen", fr: "Annuler la modification", tr: "Değişikliği geri al", tw: "復原變更", uk: "Скасувати зміну"), key: Key::Fixed("Ctrl+Z"), on: undo }),
        line(KeyAction::Save, t!("Сохранить как…", "Save as…", ja: "名前を付けて保存…", pt: "Salvar como…", zh: "另存为…", es: "Guardar como…", de: "Speichern unter…", fr: "Enregistrer sous…", tr: "Farklı kaydet…", tw: "另存新檔…", uk: "Зберегти як…"), Action::PhotoSave, picture),
        None,
        Some(Line { does: KeyAction::Copy, text: t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", cs: "Kopírovat", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", ko: "복사", uk: "Копіювати"), key: Key::Fixed("Ctrl+C"), on: file }),
        line(KeyAction::Details, t!("Сведения", "Details", ja: "詳細", pt: "Detalhes", zh: "详细信息", cs: "Podrobnosti", es: "Detalles", de: "Details", fr: "Détails", tr: "Ayrıntılar", tw: "詳細資料", ko: "자세히", uk: "Відомості"), Action::PhotoDetails, true),
        line(KeyAction::Compare, t!("Сравнить два фото", "Compare side by side", ja: "2 枚を並べて比較", pt: "Comparar lado a lado", zh: "并排比较", es: "Comparar lado a lado", de: "Nebeneinander vergleichen", fr: "Comparer côte à côte", tr: "Yan yana karşılaştır", tw: "並排比較", uk: "Порівняти два фото"), Action::PhotoCompare, APP.with_borrow(|a| a.files.len() > 1) && picture),
        Some(Line { does: KeyAction::Location, text: t!("Удалить сведения о месте…", "Remove location data…", ja: "位置情報を削除…", pt: "Remover localização…", zh: "删除位置信息…", es: "Quitar la ubicación…", de: "Standortdaten entfernen…", fr: "Supprimer la localisation…", tr: "Konum bilgisini sil…", tw: "移除位置資訊…", uk: "Видалити відомості про місце…"), key: Key::Fixed(""), on: file }),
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
