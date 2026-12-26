//! The controls and their texts.
use super::*;

// windows-sys has them in a feature of its own
const SS_NOPREFIX: u32 = 0x80;
const SS_ENDELLIPSIS: u32 = 0x4000;

pub fn clear_label() -> &'static str {
    t!("Очистить историю…", "Clear the history…", ja: "履歴を消去…", pt: "Limpar o histórico…", zh: "清除历史记录…", cs: "Vymazat historii…", es: "Borrar el historial…", de: "Verlauf löschen…", fr: "Effacer l’historique…", tr: "Geçmişi temizle…", tw: "清除記錄…", ko: "기록 지우기…", uk: "Очистити історію…")
}

pub fn stay_label() -> String {
    let key = resident::shortcut();
    if key.is_none() {
        return t!("Работать в фоне (сочетание клавиш отключено)", "Keep running in the background (the shortcut is off)", ja: "バックグラウンドで実行を続ける（ショートカットは無効）", pt: "Continuar em segundo plano (o atalho está desativado)", zh: "在后台保持运行（快捷键已禁用）", es: "Seguir en segundo plano (el atajo está desactivado)", de: "Im Hintergrund weiterlaufen (Tastenkombination ist aus)", fr: "Rester en arrière-plan (le raccourci est désactivé)", tr: "Arka planda çalış (kısayol kapalı)", tw: "在背景持續執行（快速鍵已停用）", uk: "Працювати у фоні (сполучення клавіш вимкнено)").into();
    }
    let key = key.display();
    tf!("Работать в фоне, чтобы {key} действовало всегда", "Keep running in the background, so that {key} always works", ja: "バックグラウンドで実行を続け、{key} をいつでも使えるようにする", pt: "Continuar em segundo plano, para que {key} sempre funcione", zh: "在后台保持运行，使 {key} 始终可用", es: "Seguir en segundo plano, para que {key} funcione siempre", de: "Im Hintergrund weiterlaufen, damit {key} immer geht", fr: "Rester en arrière-plan, pour que {key} marche toujours", tr: "Arka planda çalış, {key} her zaman kullanılabilsin", tw: "在背景持續執行，讓 {key} 隨時可用", uk: "Працювати у фоні, щоб {key} діяло завжди")
}

pub fn hint() -> &'static str {
    t!("При выборе: колесо — масштаб, стрелки — на пиксель, Shift+щелчок — несколько", "While picking: wheel zooms, arrows move by a pixel, Shift+click picks several", ja: "取得中: ホイールで拡大、矢印キーで 1 ピクセル移動、Shift+クリックで複数取得", pt: "Ao capturar: a roda amplia, as setas movem um pixel, Shift+clique captura várias", zh: "取色时：滚轮缩放，方向键移动一个像素，Shift+单击可取多个", es: "Al capturar: la rueda amplía, las flechas mueven un píxel, Mayús+clic captura varios", de: "Beim Aufnehmen: Rad zoomt, Pfeile bewegen um ein Pixel, Umschalt+Klick nimmt mehrere", fr: "En prélevant : molette = zoom, flèches = un pixel, Maj+clic = plusieurs", tr: "Seçerken: tekerlek yakınlaştırır, oklar bir piksel kaydırır, Shift+tıklama birden çok seçer", tw: "取色時：滾輪縮放，方向鍵移動一個像素，Shift+按一下可取多個", uk: "Під час вибору: коліщатко — масштаб, стрілки — на піксель, Shift+клацання — кілька")
}

/// In the order of the Tab key; each text comes before its control, so screen readers name it.
pub fn controls(h: HWND) {
    let label = |i: usize, s: &str| ctl(h, "STATIC", s, SS_NOPREFIX | SS_ENDELLIPSIS, 0, LABELS + i);
    let button = |id, s: &str| ctl(h, "BUTTON", s, WS_TABSTOP, 0, id);
    let pick = button(PICK, t!("Взять цвет с экрана", "Pick from the screen", ja: "画面から取得", pt: "Capturar da tela", zh: "从屏幕取色", cs: "Vybrat z obrazovky", es: "Capturar de la pantalla", de: "Vom Bildschirm aufnehmen", fr: "Prélever à l’écran", tr: "Ekrandan seç", tw: "從螢幕取色", ko: "화면에서 선택", uk: "Узяти колір з екрана"));
    set_kind(pick, KIND_ACCENT);
    label(0, t!("Цвет в любом виде", "Type a colour in any format", ja: "色を入力（形式は自由）", pt: "Digite uma cor em qualquer formato", zh: "输入颜色（任意格式）", cs: "Zadejte barvu v libovolném formátu", es: "Escribe un color en cualquier formato", de: "Farbe in beliebigem Format eingeben", fr: "Saisir une couleur, tout format", tr: "Herhangi bir biçimde renk yazın", tw: "輸入色彩（任何格式）", ko: "색 입력(모든 형식)", uk: "Колір у будь-якому вигляді"));
    let edit = ctl(h, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, EDIT);
    send(edit, EM_SETLIMITTEXT, 200, 0);
    let light = t!("Светлота", "Lightness", ja: "明度", pt: "Luminosidade", zh: "亮度", cs: "Světlost", es: "Luminosidad", de: "Helligkeit", fr: "Luminosité", tr: "Açıklık", tw: "亮度", ko: "밝기", uk: "Світлість");
    label(1, light);
    button(LESS, "−");
    let slider = ctl(h, "msctls_trackbar32", light, WS_TABSTOP | TBS_NOTICKS, 0, SLIDER);
    send(slider, TBM_SETRANGE, 0, 100 << 16);
    send(slider, TBM_SETPAGESIZE, 0, 10);
    button(MORE, "+");
    swatches::create(h, SHADE, true, "");
    label(2, t!("Копировать взятый цвет как", "Copy picked colours as", ja: "取得した色のコピー形式", pt: "Copiar cores capturadas como", zh: "取色时复制为", cs: "Kopírovat vybrané barvy jako", es: "Copiar los colores capturados como", de: "Aufgenommene Farben kopieren als", fr: "Copier les couleurs prélevées en", tr: "Seçilen renkleri şu biçimde kopyala", tw: "取色時複製為", ko: "선택한 색 복사 형식", uk: "Копіювати взятий колір як"));
    let combo = ctl(h, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, FORMAT);
    for f in FORMATS {
        send(combo, CB_ADDSTRING, 0, w(f.label()).as_ptr() as isize);
    }
    let l = list(h, LIST, &[("", 120), ("", 200)]);
    unsafe { SetWindowLongPtrW(l, GWL_STYLE, GetWindowLongPtrW(l, GWL_STYLE) | LVS_NOCOLUMNHEADER as isize) };
    for f in FORMATS {
        row(l, &[f.label(), ""]);
    }
    let clear = button(CLEAR, clear_label());
    set_kind(clear, KIND_FLAT);
    label(3, t!("История", "History", ja: "履歴", pt: "Histórico", zh: "历史记录", cs: "Historie", es: "Historial", de: "Verlauf", fr: "Historique", tr: "Geçmiş", tw: "記錄", ko: "기록", uk: "Історія"));
    swatches::create(h, HISTORY, false, t!("Здесь появятся взятые и скопированные цвета", "Colours you pick or copy appear here", ja: "取得またはコピーした色がここに表示されます", pt: "As cores capturadas ou copiadas aparecem aqui", zh: "取色或复制的颜色会显示在这里", es: "Aquí aparecen los colores capturados o copiados", de: "Hier erscheinen aufgenommene und kopierte Farben", fr: "Les couleurs prélevées ou copiées apparaissent ici", tr: "Seçilen veya kopyalanan renkler burada görünür", tw: "取色或複製的色彩會顯示在這裡", uk: "Тут з’являться взяті та скопійовані кольори"));
    ctl(h, "BUTTON", "", WS_TABSTOP | BS_OWNERDRAW as u32, 0, STAY);
    if sc::tool_exe().is_some() {
        let keys = button(KEYS, t!("Сочетание клавиш…", "Shortcut…", ja: "ショートカット…", pt: "Atalho…", zh: "快捷键…", es: "Atajo…", de: "Tastenkombination…", fr: "Raccourci…", tr: "Kısayol…", tw: "快速鍵…", uk: "Сполучення клавіш…"));
        set_kind(keys, KIND_FLAT);
    }
    ctl(h, "STATIC", "", SS_NOPREFIX | SS_ENDELLIPSIS, 0, STATUS);
}
