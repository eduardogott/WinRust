//! The commands: numbers, names and keys, and the menus made of them.
use winrust_common::t;

pub const NEW: usize = 1;
pub const OPEN: usize = 2;
pub const SAVE: usize = 3;
pub const SAVE_AS: usize = 4;
pub const EXIT: usize = 5;
pub const UNDO: usize = 10;
pub const REDO: usize = 11;
pub const CUT: usize = 12;
pub const COPY: usize = 13;
pub const PASTE: usize = 14;
pub const DELETE: usize = 15;
pub const ALL: usize = 16;
pub const CROP: usize = 17;
pub const BIGGER: usize = 20;
pub const SMALLER: usize = 21;
pub const REAL: usize = 22;
pub const FIT: usize = 23;
pub const GRID: usize = 24;
pub const RESIZE: usize = 30;
pub const FRAME: usize = 31;
pub const RIGHT: usize = 32;
pub const LEFT: usize = 33;
pub const HALF: usize = 34;
pub const MIRROR: usize = 35;
pub const FLIP: usize = 36;
pub const INVERT: usize = 37;
pub const GREY: usize = 38;
pub const CLEAR: usize = 39;

/// (name, commands); 0 is a line.
pub fn menus() -> [(&'static str, &'static [usize]); 4] {
    [
        (t!("Файл", "File", ja: "ファイル", pt: "Arquivo", zh: "文件", es: "Archivo", de: "Datei", fr: "Fichier", tr: "Dosya", tw: "檔案", uk: "Файл", ko: "파일"), &[NEW, OPEN, SAVE, SAVE_AS, 0, EXIT]),
        (t!("Правка", "Edit", ja: "編集", pt: "Editar", zh: "编辑", es: "Editar", de: "Bearbeiten", fr: "Édition", tr: "Düzen", tw: "編輯", uk: "Редагування", ko: "편집"), &[UNDO, REDO, 0, CUT, COPY, PASTE, DELETE, 0, ALL, CROP]),
        (t!("Рисунок", "Image", ja: "イメージ", pt: "Imagem", zh: "图像", es: "Imagen", de: "Bild", fr: "Image", tr: "Resim", tw: "影像", uk: "Малюнок", ko: "이미지"), &[RESIZE, FRAME, 0, RIGHT, LEFT, HALF, MIRROR, FLIP, 0, INVERT, GREY, CLEAR]),
        (t!("Вид", "View", ja: "表示", pt: "Exibir", zh: "查看", es: "Ver", de: "Ansicht", fr: "Affichage", tr: "Görünüm", tw: "檢視", uk: "Вигляд", ko: "보기"), &[BIGGER, SMALLER, REAL, FIT, 0, GRID]),
    ]
}

/// The name in the menu, with its key.
pub fn label(id: usize) -> String {
    let (name, key) = match id {
        NEW => (t!("Создать…", "New…", ja: "新規…", pt: "Novo…", zh: "新建…", es: "Nuevo…", de: "Neu…", fr: "Nouveau…", tr: "Yeni…", tw: "新增…", uk: "Створити…", ko: "새로 만들기…"), "Ctrl+N"),
        OPEN => (t!("Открыть…", "Open…", ja: "開く…", pt: "Abrir…", zh: "打开…", es: "Abrir…", de: "Öffnen…", fr: "Ouvrir…", tr: "Aç…", tw: "開啟…", uk: "Відкрити…", ko: "열기…"), "Ctrl+O"),
        SAVE => (t!("Сохранить", "Save", ja: "保存", pt: "Salvar", zh: "保存", es: "Guardar", de: "Speichern", fr: "Enregistrer", tr: "Kaydet", tw: "儲存", uk: "Зберегти", ko: "저장"), "Ctrl+S"),
        SAVE_AS => (t!("Сохранить как…", "Save as…", ja: "名前を付けて保存…", pt: "Salvar como…", zh: "另存为…", es: "Guardar como…", de: "Speichern unter…", fr: "Enregistrer sous…", tr: "Farklı kaydet…", tw: "另存新檔…", uk: "Зберегти як…", ko: "다른 이름으로 저장…"), "Ctrl+Shift+S"),
        EXIT => (t!("Выход", "Exit", ja: "終了", pt: "Sair", zh: "退出", es: "Salir", de: "Beenden", fr: "Quitter", tr: "Çıkış", tw: "結束", uk: "Вихід", ko: "끝내기"), "Ctrl+W"),
        UNDO => (t!("Отменить", "Undo", ja: "元に戻す", pt: "Desfazer", zh: "撤销", es: "Deshacer", de: "Rückgängig", fr: "Annuler", tr: "Geri al", tw: "復原", uk: "Скасувати", ko: "실행 취소"), "Ctrl+Z"),
        REDO => (t!("Повторить", "Redo", ja: "やり直し", pt: "Refazer", zh: "重做", es: "Rehacer", de: "Wiederholen", fr: "Rétablir", tr: "Yinele", tw: "重做", uk: "Повторити", ko: "다시 실행"), "Ctrl+Y"),
        CUT => (t!("Вырезать", "Cut", ja: "切り取り", pt: "Recortar", zh: "剪切", es: "Cortar", de: "Ausschneiden", fr: "Couper", tr: "Kes", tw: "剪下", uk: "Вирізати", ko: "잘라내기"), "Ctrl+X"),
        COPY => (t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", uk: "Копіювати", ko: "복사"), "Ctrl+C"),
        PASTE => (t!("Вставить", "Paste", ja: "貼り付け", pt: "Colar", zh: "粘贴", es: "Pegar", de: "Einfügen", fr: "Coller", tr: "Yapıştır", tw: "貼上", uk: "Вставити", ko: "붙여넣기"), "Ctrl+V"),
        DELETE => (t!("Удалить", "Delete", ja: "削除", pt: "Excluir", zh: "删除", es: "Eliminar", de: "Löschen", fr: "Supprimer", tr: "Sil", tw: "刪除", uk: "Видалити", ko: "삭제"), "Del"),
        ALL => (t!("Выделить всё", "Select all", ja: "すべて選択", pt: "Selecionar tudo", zh: "全选", es: "Seleccionar todo", de: "Alles auswählen", fr: "Tout sélectionner", tr: "Tümünü seç", tw: "全選", uk: "Виділити все", ko: "모두 선택"), "Ctrl+A"),
        CROP => (t!("Обрезать по выделению", "Crop to selection", ja: "選択範囲で切り抜き", pt: "Cortar para a seleção", zh: "裁剪到选区", es: "Recortar a la selección", de: "Auf Auswahl zuschneiden", fr: "Rogner à la sélection", tr: "Seçime göre kırp", tw: "裁剪至選取範圍", uk: "Обрізати за виділенням", ko: "선택 영역으로 자르기"), ""),
        BIGGER => (t!("Крупнее", "Zoom in", ja: "拡大", pt: "Ampliar", zh: "放大", es: "Acercar", de: "Vergrößern", fr: "Zoom avant", tr: "Yakınlaştır", tw: "放大", uk: "Збільшити", ko: "확대"), "Ctrl++"),
        SMALLER => (t!("Мельче", "Zoom out", ja: "縮小", pt: "Reduzir", zh: "缩小", es: "Alejar", de: "Verkleinern", fr: "Zoom arrière", tr: "Uzaklaştır", tw: "縮小", uk: "Зменшити", ko: "축소"), "Ctrl+-"),
        REAL => (t!("Масштаб 100%", "Actual size", ja: "実際のサイズ", pt: "Tamanho real", zh: "实际大小", es: "Tamaño real", de: "Originalgröße", fr: "Taille réelle", tr: "Gerçek boyut", tw: "實際大小", uk: "Масштаб 100%", ko: "실제 크기"), "Ctrl+0"),
        FIT => (t!("Рисунок целиком", "Fit to window", ja: "ウィンドウに合わせる", pt: "Ajustar à janela", zh: "适应窗口", es: "Ajustar a la ventana", de: "An Fenster anpassen", fr: "Ajuster à la fenêtre", tr: "Pencereye sığdır", tw: "符合視窗大小", uk: "Малюнок повністю", ko: "창에 맞춤"), ""),
        GRID => (t!("Сетка (от 400%)", "Grid (from 400%)", ja: "グリッド (400% 以上)", pt: "Grade (a partir de 400%)", zh: "网格（400% 起）", es: "Cuadrícula (desde 400%)", de: "Raster (ab 400 %)", fr: "Grille (dès 400 %)", tr: "Izgara (%400'den itibaren)", tw: "格線（400% 起）", uk: "Сітка (від 400%)", ko: "눈금(400%부터)"), "Ctrl+G"),
        RESIZE => (t!("Изменить размер…", "Resize…", ja: "サイズ変更…", pt: "Redimensionar…", zh: "调整大小…", es: "Cambiar tamaño…", de: "Größe ändern…", fr: "Redimensionner…", tr: "Yeniden boyutlandır…", tw: "調整大小…", uk: "Змінити розмір…", ko: "크기 조정…"), "Ctrl+E"),
        FRAME => (t!("Размер холста…", "Canvas size…", ja: "キャンバスのサイズ…", pt: "Tamanho da tela…", zh: "画布大小…", es: "Tamaño del lienzo…", de: "Leinwandgröße…", fr: "Taille de la zone de dessin…", tr: "Tuval boyutu…", tw: "畫布大小…", uk: "Розмір полотна…", ko: "캔버스 크기…"), ""),
        RIGHT => (t!("Повернуть вправо", "Rotate right", ja: "右に回転", pt: "Girar à direita", zh: "向右旋转", es: "Girar a la derecha", de: "Nach rechts drehen", fr: "Pivoter à droite", tr: "Sağa döndür", tw: "向右旋轉", uk: "Повернути праворуч", ko: "오른쪽으로 회전"), ""),
        LEFT => (t!("Повернуть влево", "Rotate left", ja: "左に回転", pt: "Girar à esquerda", zh: "向左旋转", es: "Girar a la izquierda", de: "Nach links drehen", fr: "Pivoter à gauche", tr: "Sola döndür", tw: "向左旋轉", uk: "Повернути ліворуч", ko: "왼쪽으로 회전"), ""),
        HALF => (t!("Повернуть на 180°", "Rotate 180°", ja: "180° 回転", pt: "Girar 180°", zh: "旋转 180°", es: "Girar 180°", de: "Um 180° drehen", fr: "Pivoter de 180°", tr: "180° döndür", tw: "旋轉 180°", uk: "Повернути на 180°", ko: "180° 회전"), ""),
        MIRROR => (t!("Отразить слева направо", "Flip horizontally", ja: "左右反転", pt: "Inverter horizontalmente", zh: "水平翻转", es: "Voltear horizontalmente", de: "Horizontal spiegeln", fr: "Retourner horizontalement", tr: "Yatay çevir", tw: "水平翻轉", uk: "Віддзеркалити зліва направо", ko: "좌우 대칭"), ""),
        FLIP => (t!("Отразить сверху вниз", "Flip vertically", ja: "上下反転", pt: "Inverter verticalmente", zh: "垂直翻转", es: "Voltear verticalmente", de: "Vertikal spiegeln", fr: "Retourner verticalement", tr: "Dikey çevir", tw: "垂直翻轉", uk: "Віддзеркалити згори вниз", ko: "상하 대칭"), ""),
        INVERT => (t!("Обратить цвета", "Invert colours", ja: "色の反転", pt: "Inverter cores", zh: "反转颜色", es: "Invertir colores", de: "Farben umkehren", fr: "Inverser les couleurs", tr: "Renkleri tersine çevir", tw: "反轉色彩", uk: "Обернути кольори", ko: "색 반전"), ""),
        GREY => (t!("Чёрно-белый", "Black and white", ja: "白黒", pt: "Preto e branco", zh: "黑白", es: "Blanco y negro", de: "Schwarzweiß", fr: "Noir et blanc", tr: "Siyah beyaz", tw: "黑白", uk: "Чорно-білий", ko: "흑백"), ""),
        CLEAR => (t!("Очистить", "Clear", ja: "クリア", pt: "Limpar", zh: "清除", es: "Borrar todo", de: "Leeren", fr: "Effacer tout", tr: "Temizle", tw: "清除", uk: "Очистити", ko: "지우기"), ""),
        _ => ("", ""),
    };
    if key.is_empty() { name.into() } else { format!("{name}\t{key}") }
}

pub fn untitled() -> &'static str {
    t!("Без имени", "Untitled", ja: "無題", pt: "Sem título", zh: "无标题", es: "Sin título", de: "Unbenannt", fr: "Sans titre", tr: "Adsız", tw: "未命名", uk: "Без імені", ko: "제목 없음")
}

pub fn program() -> &'static str {
    t!("Рисование", "Paint", ja: "ペイント", pt: "Paint", zh: "画图", es: "Paint", de: "Paint", fr: "Paint", tr: "Paint", tw: "小畫家", uk: "Малювання", ko: "그림판")
}

pub fn no_memory() -> &'static str {
    t!("Недостаточно памяти для этого рисунка, или он больше 200 мегапикселей.", "Not enough memory for this picture, or it is larger than 200 megapixels.", ja: "この画像を処理するメモリが足りないか、2 億画素を超えています。", pt: "Não há memória suficiente para esta imagem ou ela tem mais de 200 megapixels.", zh: "内存不足，或图片超过 2 亿像素。", es: "No hay memoria suficiente para esta imagen o tiene más de 200 megapíxeles.", de: "Der Speicher reicht für dieses Bild nicht, oder es hat mehr als 200 Megapixel.", fr: "Mémoire insuffisante pour cette image, ou elle dépasse 200 mégapixels.", tr: "Bu resim için bellek yetersiz ya da resim 200 megapikselden büyük.", tw: "記憶體不足，或圖片超過 2 億像素。", uk: "Не вистачає пам’яті для цього малюнка, або він більший за 200 мегапікселів.", ko: "이 그림을 처리할 메모리가 부족하거나 그림이 2억 화소를 넘습니다.")
}

pub fn bad_size() -> &'static str {
    t!("Нужен размер вида 800 x 600 или 50%, не больше 200 мегапикселей.", "Type a size such as 800 x 600 or 50%, at most 200 megapixels.", ja: "800 x 600 や 50% のように、2 億画素以内で入力してください。", pt: "Digite um tamanho como 800 x 600 ou 50%, de no máximo 200 megapixels.", zh: "请输入 800 x 600 或 50% 这样的大小，最多 2 亿像素。", es: "Escribe un tamaño como 800 x 600 o 50%, de 200 megapíxeles como máximo.", de: "Geben Sie eine Größe wie 800 x 600 oder 50% ein, höchstens 200 Megapixel.", fr: "Saisissez une taille comme 800 x 600 ou 50%, 200 mégapixels au plus.", tr: "800 x 600 veya 50% gibi, en çok 200 megapiksellik bir boyut yazın.", tw: "請輸入 800 x 600 或 50% 這樣的大小，最多 2 億像素。", uk: "Потрібен розмір на зразок 800 x 600 або 50%, не більше 200 мегапікселів.", ko: "800 x 600 또는 50%처럼 2억 화소 이하의 크기를 입력하세요.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_of_the_menus_has_a_name_of_its_own() {
        let mut names: Vec<String> = menus().iter().flat_map(|m| m.1).filter(|id| **id != 0).map(|id| label(*id)).collect();
        let n = names.len();
        assert!(names.iter().all(|s| !s.is_empty()));
        names.sort();
        names.dedup();
        assert_eq!((names.len(), n), (n, 28));
    }
}
