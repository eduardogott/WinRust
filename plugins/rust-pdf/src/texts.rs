//! The commands: numbers, names and keys, and what is said.
use winrust_common::{t, tf};

pub const OPEN: usize = 1;
pub const ADD: usize = 2;
pub const SCAN: usize = 3;
pub const SAVE: usize = 4;
pub const SAVE_AS: usize = 5;
pub const SMALL: usize = 6;
pub const LOCK: usize = 7;
pub const PRINT: usize = 8;
pub const EXIT: usize = 9;
pub const UNDO: usize = 10;
pub const REDO: usize = 11;
pub const COPY: usize = 12;
pub const ALL: usize = 13;
pub const DELETE: usize = 14;
pub const FIND: usize = 15;
pub const NEXT: usize = 16;
pub const BEFORE: usize = 17;
pub const SELECT: usize = 20;
pub const HAND: usize = 21;
pub const HIGHLIGHT: usize = 22;
pub const PEN: usize = 23;
pub const LETTERS: usize = 24;
pub const BLACK: usize = 25;
pub const BOARD: usize = 30;
pub const RIGHT: usize = 31;
pub const LEFT: usize = 32;
pub const TAKE_OUT: usize = 33;
pub const EXTRACT: usize = 34;
pub const SPLIT: usize = 35;
pub const READ: usize = 36;
pub const BIGGER: usize = 40;
pub const SMALLER: usize = 41;
pub const REAL: usize = 42;
pub const WIDE: usize = 43;
pub const WHOLE: usize = 44;
pub const CONTENTS: usize = 45;
pub const NIGHT: usize = 46;
pub const GO: usize = 47;
/// Not in a menu: letters go where the mouse was.
pub const WRITE: usize = 60;

/// (name, commands); 0 is a line.
pub fn menus() -> [(&'static str, &'static [usize]); 4] {
    [
        (t!("Файл", "File", ja: "ファイル", pt: "Arquivo", zh: "文件", es: "Archivo", de: "Datei", fr: "Fichier", tr: "Dosya", tw: "檔案", uk: "Файл", ko: "파일"), &[OPEN, ADD, SCAN, 0, SAVE, SAVE_AS, SMALL, LOCK, 0, PRINT, 0, EXIT]),
        (t!("Правка", "Edit", ja: "編集", pt: "Editar", zh: "编辑", es: "Editar", de: "Bearbeiten", fr: "Édition", tr: "Düzen", tw: "編輯", uk: "Редагування", ko: "편집"), &[UNDO, REDO, 0, COPY, ALL, DELETE, 0, FIND, NEXT, BEFORE, 0, SELECT, HAND, HIGHLIGHT, PEN, LETTERS, BLACK]),
        (t!("Страницы", "Pages", ja: "ページ", pt: "Páginas", zh: "页面", es: "Páginas", de: "Seiten", fr: "Pages", tr: "Sayfalar", tw: "頁面", uk: "Сторінки", ko: "페이지"), &[BOARD, 0, RIGHT, LEFT, TAKE_OUT, 0, EXTRACT, SPLIT, 0, READ]),
        (t!("Вид", "View", ja: "表示", pt: "Exibir", zh: "查看", es: "Ver", de: "Ansicht", fr: "Affichage", tr: "Görünüm", tw: "檢視", uk: "Вигляд", ko: "보기"), &[BIGGER, SMALLER, REAL, WIDE, WHOLE, 0, GO, CONTENTS, NIGHT]),
    ]
}

/// Name and key.
pub fn name(id: usize) -> (&'static str, &'static str) {
    match id {
        OPEN => (t!("Открыть…", "Open…", ja: "開く…", pt: "Abrir…", zh: "打开…", es: "Abrir…", de: "Öffnen…", fr: "Ouvrir…", tr: "Aç…", tw: "開啟…", uk: "Відкрити…", ko: "열기…"), "Ctrl+O"),
        ADD => (t!("Добавить PDF или рисунок…", "Add a PDF or picture…", ja: "PDF または画像を追加…", pt: "Adicionar PDF ou imagem…", zh: "添加 PDF 或图片…", es: "Añadir PDF o imagen…", de: "PDF oder Bild hinzufügen…", fr: "Ajouter un PDF ou une image…", tr: "PDF veya resim ekle…", tw: "加入 PDF 或圖片…", uk: "Додати PDF або зображення…", ko: "PDF 또는 그림 추가…"), "Ctrl+I"),
        SCAN => (t!("Сканировать…", "Scan…", ja: "スキャン…", pt: "Digitalizar…", zh: "扫描…", es: "Escanear…", de: "Scannen…", fr: "Numériser…", tr: "Tara…", tw: "掃描…", uk: "Сканувати…", ko: "스캔…"), "Ctrl+N"),
        SAVE => (t!("Сохранить", "Save", ja: "保存", pt: "Salvar", zh: "保存", es: "Guardar", de: "Speichern", fr: "Enregistrer", tr: "Kaydet", tw: "儲存", uk: "Зберегти", ko: "저장"), "Ctrl+S"),
        SAVE_AS => (t!("Сохранить как…", "Save as…", ja: "名前を付けて保存…", pt: "Salvar como…", zh: "另存为…", es: "Guardar como…", de: "Speichern unter…", fr: "Enregistrer sous…", tr: "Farklı kaydet…", tw: "另存新檔…", uk: "Зберегти як…", ko: "다른 이름으로 저장…"), "Ctrl+Shift+S"),
        SMALL => (t!("Сохранить уменьшенную копию…", "Save a smaller copy…", ja: "軽量コピーを保存…", pt: "Salvar cópia menor…", zh: "保存较小的副本…", es: "Guardar una copia más pequeña…", de: "Kleinere Kopie speichern…", fr: "Enregistrer une copie plus légère…", tr: "Daha küçük kopya kaydet…", tw: "儲存較小的副本…", uk: "Зберегти зменшену копію…", ko: "더 작은 사본 저장…"), ""),
        LOCK => (t!("Сохранить с паролем…", "Save with a password…", ja: "パスワード付きで保存…", pt: "Salvar com senha…", zh: "使用密码保存…", es: "Guardar con contraseña…", de: "Mit Kennwort speichern…", fr: "Enregistrer avec un mot de passe…", tr: "Parolayla kaydet…", tw: "使用密碼儲存…", uk: "Зберегти з паролем…", ko: "암호로 저장…"), ""),
        PRINT => (t!("Печать…", "Print…", ja: "印刷…", pt: "Imprimir…", zh: "打印…", es: "Imprimir…", de: "Drucken…", fr: "Imprimer…", tr: "Yazdır…", tw: "列印…", uk: "Друк…", ko: "인쇄…"), "Ctrl+P"),
        EXIT => (t!("Выход", "Exit", ja: "終了", pt: "Sair", zh: "退出", es: "Salir", de: "Beenden", fr: "Quitter", tr: "Çıkış", tw: "結束", uk: "Вихід", ko: "끝내기"), "Ctrl+W"),
        UNDO => (t!("Отменить", "Undo", ja: "元に戻す", pt: "Desfazer", zh: "撤销", es: "Deshacer", de: "Rückgängig", fr: "Annuler", tr: "Geri al", tw: "復原", uk: "Скасувати", ko: "실행 취소"), "Ctrl+Z"),
        REDO => (t!("Повторить", "Redo", ja: "やり直し", pt: "Refazer", zh: "重做", es: "Rehacer", de: "Wiederholen", fr: "Rétablir", tr: "Yinele", tw: "重做", uk: "Повторити", ko: "다시 실행"), "Ctrl+Y"),
        COPY => (t!("Копировать текст", "Copy text", ja: "テキストをコピー", pt: "Copiar texto", zh: "复制文本", es: "Copiar texto", de: "Text kopieren", fr: "Copier le texte", tr: "Metni kopyala", tw: "複製文字", uk: "Копіювати текст", ko: "텍스트 복사"), "Ctrl+C"),
        ALL => (t!("Выделить всё", "Select all", ja: "すべて選択", pt: "Selecionar tudo", zh: "全选", es: "Seleccionar todo", de: "Alles auswählen", fr: "Tout sélectionner", tr: "Tümünü seç", tw: "全選", uk: "Виділити все", ko: "모두 선택"), "Ctrl+A"),
        DELETE => (t!("Удалить выбранное", "Delete what is selected", ja: "選択したものを削除", pt: "Excluir o selecionado", zh: "删除所选内容", es: "Eliminar lo seleccionado", de: "Ausgewähltes löschen", fr: "Supprimer la sélection", tr: "Seçileni sil", tw: "刪除所選內容", uk: "Видалити вибране", ko: "선택한 항목 삭제"), "Del"),
        FIND => (t!("Найти", "Find", ja: "検索", pt: "Localizar", zh: "查找", es: "Buscar", de: "Suchen", fr: "Rechercher", tr: "Bul", tw: "尋找", uk: "Знайти", ko: "찾기"), "Ctrl+F"),
        NEXT => (t!("Следующее", "Find next", ja: "次を検索", pt: "Localizar próxima", zh: "查找下一个", es: "Buscar siguiente", de: "Weitersuchen", fr: "Suivant", tr: "Sonrakini bul", tw: "尋找下一個", uk: "Знайти далі", ko: "다음 찾기"), "F3"),
        BEFORE => (t!("Предыдущее", "Find previous", ja: "前を検索", pt: "Localizar anterior", zh: "查找上一个", es: "Buscar anterior", de: "Rückwärts suchen", fr: "Précédent", tr: "Öncekini bul", tw: "尋找上一個", uk: "Знайти раніше", ko: "이전 찾기"), "Shift+F3"),
        SELECT => (t!("Выбор", "Select", ja: "選択", pt: "Selecionar", zh: "选择", es: "Seleccionar", de: "Auswählen", fr: "Sélectionner", tr: "Seç", tw: "選取", uk: "Вибір", ko: "선택"), "V"),
        HAND => (t!("Двигать страницу", "Move the page", ja: "ページを動かす", pt: "Mover a página", zh: "移动页面", es: "Mover la página", de: "Seite verschieben", fr: "Déplacer la page", tr: "Sayfayı taşı", tw: "移動頁面", uk: "Рухати сторінку", ko: "페이지 이동"), "M"),
        HIGHLIGHT => (t!("Маркер", "Highlight", ja: "蛍光ペン", pt: "Marca-texto", zh: "突出显示", es: "Resaltar", de: "Hervorheben", fr: "Surligner", tr: "Vurgula", tw: "醒目提示", uk: "Маркер", ko: "강조 표시"), "H"),
        PEN => (t!("Перо", "Pen", ja: "ペン", pt: "Caneta", zh: "画笔", es: "Lápiz", de: "Stift", fr: "Stylo", tr: "Kalem", tw: "畫筆", uk: "Перо", ko: "펜"), "P"),
        LETTERS => (t!("Текст", "Text", ja: "テキスト", pt: "Texto", zh: "文本", es: "Texto", de: "Text", fr: "Texte", tr: "Metin", tw: "文字", uk: "Текст", ko: "텍스트"), "T"),
        BLACK => (t!("Закрасить чёрным", "Black out", ja: "黒塗り", pt: "Tarjar", zh: "涂黑", es: "Tachar en negro", de: "Schwärzen", fr: "Caviarder", tr: "Karart", tw: "塗黑", uk: "Зафарбувати чорним", ko: "검게 가리기"), "B"),
        BOARD => (t!("Упорядочить страницы", "Sort pages", ja: "ページの並べ替え", pt: "Organizar páginas", zh: "整理页面", es: "Ordenar páginas", de: "Seiten ordnen", fr: "Organiser les pages", tr: "Sayfaları düzenle", tw: "整理頁面", uk: "Упорядкувати сторінки", ko: "페이지 정렬"), "Ctrl+B"),
        RIGHT => (t!("Повернуть вправо", "Rotate right", ja: "右に回転", pt: "Girar à direita", zh: "向右旋转", es: "Girar a la derecha", de: "Nach rechts drehen", fr: "Pivoter à droite", tr: "Sağa döndür", tw: "向右旋轉", uk: "Повернути праворуч", ko: "오른쪽으로 회전"), "Ctrl+R"),
        LEFT => (t!("Повернуть влево", "Rotate left", ja: "左に回転", pt: "Girar à esquerda", zh: "向左旋转", es: "Girar a la izquierda", de: "Nach links drehen", fr: "Pivoter à gauche", tr: "Sola döndür", tw: "向左旋轉", uk: "Повернути ліворуч", ko: "왼쪽으로 회전"), "Ctrl+Shift+R"),
        TAKE_OUT => (t!("Удалить страницы", "Delete pages", ja: "ページを削除", pt: "Excluir páginas", zh: "删除页面", es: "Eliminar páginas", de: "Seiten löschen", fr: "Supprimer les pages", tr: "Sayfaları sil", tw: "刪除頁面", uk: "Видалити сторінки", ko: "페이지 삭제"), "Ctrl+Del"),
        EXTRACT => (t!("Страницы в новый файл…", "Pages to a new file…", ja: "ページを新しいファイルへ…", pt: "Páginas para um novo arquivo…", zh: "页面另存为新文件…", es: "Páginas a un archivo nuevo…", de: "Seiten in neue Datei…", fr: "Pages vers un nouveau fichier…", tr: "Sayfaları yeni dosyaya…", tw: "頁面另存為新檔案…", uk: "Сторінки в новий файл…", ko: "페이지를 새 파일로…"), "Ctrl+E"),
        SPLIT => (t!("Разделить на файлы…", "Split into files…", ja: "ファイルに分割…", pt: "Dividir em arquivos…", zh: "拆分为多个文件…", es: "Dividir en archivos…", de: "In Dateien aufteilen…", fr: "Diviser en fichiers…", tr: "Dosyalara böl…", tw: "分割成多個檔案…", uk: "Розділити на файли…", ko: "여러 파일로 나누기…"), ""),
        READ => (t!("Распознать текст", "Recognise text", ja: "テキストを認識", pt: "Reconhecer texto", zh: "识别文本", es: "Reconocer texto", de: "Text erkennen", fr: "Reconnaître le texte", tr: "Metni tanı", tw: "辨識文字", uk: "Розпізнати текст", ko: "텍스트 인식"), ""),
        BIGGER => (t!("Крупнее", "Zoom in", ja: "拡大", pt: "Ampliar", zh: "放大", es: "Acercar", de: "Vergrößern", fr: "Zoom avant", tr: "Yakınlaştır", tw: "放大", uk: "Збільшити", ko: "확대"), "Ctrl++"),
        SMALLER => (t!("Мельче", "Zoom out", ja: "縮小", pt: "Reduzir", zh: "缩小", es: "Alejar", de: "Verkleinern", fr: "Zoom arrière", tr: "Uzaklaştır", tw: "縮小", uk: "Зменшити", ko: "축소"), "Ctrl+-"),
        REAL => (t!("Масштаб 100%", "Actual size", ja: "実際のサイズ", pt: "Tamanho real", zh: "实际大小", es: "Tamaño real", de: "Originalgröße", fr: "Taille réelle", tr: "Gerçek boyut", tw: "實際大小", uk: "Масштаб 100%", ko: "실제 크기"), "Ctrl+0"),
        WIDE => (t!("По ширине", "Fit width", ja: "幅に合わせる", pt: "Ajustar à largura", zh: "适合宽度", es: "Ajustar al ancho", de: "Seitenbreite", fr: "Ajuster à la largeur", tr: "Genişliğe sığdır", tw: "符合寬度", uk: "За шириною", ko: "너비에 맞춤"), "Ctrl+1"),
        WHOLE => (t!("Страница целиком", "Whole page", ja: "ページ全体", pt: "Página inteira", zh: "整页", es: "Página completa", de: "Ganze Seite", fr: "Page entière", tr: "Tüm sayfa", tw: "整頁", uk: "Уся сторінка", ko: "전체 페이지"), "Ctrl+2"),
        CONTENTS => (t!("Оглавление", "Table of contents", ja: "目次", pt: "Sumário", zh: "目录", es: "Índice", de: "Inhaltsverzeichnis", fr: "Table des matières", tr: "İçindekiler", tw: "目錄", uk: "Зміст", ko: "목차"), "Ctrl+T"),
        NIGHT => (t!("Тёмные страницы", "Dark pages", ja: "ダークページ", pt: "Páginas escuras", zh: "深色页面", es: "Páginas oscuras", de: "Dunkle Seiten", fr: "Pages sombres", tr: "Koyu sayfalar", tw: "深色頁面", uk: "Темні сторінки", ko: "어두운 페이지"), "Ctrl+D"),
        GO => (t!("Перейти к странице…", "Go to page…", ja: "ページへ移動…", pt: "Ir para a página…", zh: "转到页面…", es: "Ir a la página…", de: "Gehe zu Seite…", fr: "Aller à la page…", tr: "Sayfaya git…", tw: "前往頁面…", uk: "Перейти до сторінки…", ko: "페이지로 이동…"), "Ctrl+G"),
        _ => ("", ""),
    }
}

pub fn label(id: usize) -> String {
    let (n, k) = name(id);
    if k.is_empty() { n.into() } else { format!("{n}\t{k}") }
}

pub fn program() -> &'static str {
    "WinRust PDF"
}

pub fn untitled() -> &'static str {
    t!("Без имени", "Untitled", ja: "無題", pt: "Sem título", zh: "无标题", es: "Sin título", de: "Unbenannt", fr: "Sans titre", tr: "Adsız", tw: "未命名", uk: "Без назви", ko: "제목 없음")
}

pub fn welcome() -> &'static str {
    t!("Откройте PDF (Ctrl+O), перетащите его сюда\nили отсканируйте документ (Ctrl+N)", "Open a PDF (Ctrl+O), drop one here\nor scan a document (Ctrl+N)", ja: "PDF を開く (Ctrl+O)、ここにドロップする、\nまたは文書をスキャンする (Ctrl+N)", pt: "Abra um PDF (Ctrl+O), solte-o aqui\nou digitalize um documento (Ctrl+N)", zh: "打开 PDF (Ctrl+O)、将其拖到此处，\n或扫描文档 (Ctrl+N)", es: "Abra un PDF (Ctrl+O), suéltelo aquí\no escanee un documento (Ctrl+N)", de: "Öffnen Sie eine PDF-Datei (Strg+O), ziehen Sie sie hierher\noder scannen Sie ein Dokument (Strg+N)", fr: "Ouvrez un PDF (Ctrl+O), déposez-le ici\nou numérisez un document (Ctrl+N)", tr: "Bir PDF açın (Ctrl+O), buraya bırakın\nveya bir belge tarayın (Ctrl+N)", tw: "開啟 PDF (Ctrl+O)、將其拖曳到這裡，\n或掃描文件 (Ctrl+N)", uk: "Відкрийте PDF (Ctrl+O), перетягніть його сюди\nабо відскануйте документ (Ctrl+N)", ko: "PDF를 열거나(Ctrl+O) 여기로 끌어 놓거나\n문서를 스캔하세요(Ctrl+N)")
}

pub fn cannot_draw() -> &'static str {
    t!("Страницу не удалось показать", "This page cannot be shown", ja: "このページは表示できません", pt: "Não é possível mostrar esta página", zh: "无法显示此页面", es: "No se puede mostrar esta página", de: "Diese Seite kann nicht angezeigt werden", fr: "Impossible d’afficher cette page", tr: "Bu sayfa gösterilemiyor", tw: "無法顯示此頁面", uk: "Не вдалося показати сторінку", ko: "이 페이지를 표시할 수 없습니다")
}

pub fn search_hint() -> &'static str {
    t!("Поиск", "Search", ja: "検索", pt: "Pesquisar", zh: "搜索", es: "Buscar", de: "Suchen", fr: "Rechercher", tr: "Ara", tw: "搜尋", uk: "Пошук", ko: "검색")
}

pub fn not_found() -> &'static str {
    t!("Не найдено", "Not found", ja: "見つかりません", pt: "Não encontrado", zh: "未找到", es: "No encontrado", de: "Nicht gefunden", fr: "Introuvable", tr: "Bulunamadı", tw: "找不到", uk: "Не знайдено", ko: "찾을 수 없음")
}

pub fn page_number(n: usize) -> String {
    tf!("Страница {n}", "Page {n}", ja: "{n} ページ", pt: "Página {n}", zh: "第 {n} 页", es: "Página {n}", de: "Seite {n}", fr: "Page {n}", tr: "Sayfa {n}", tw: "第 {n} 頁", uk: "Сторінка {n}", ko: "{n}페이지")
}

pub fn write_title() -> &'static str {
    t!("Текст на странице", "Text on the page", ja: "ページ上のテキスト", pt: "Texto na página", zh: "页面上的文本", es: "Texto en la página", de: "Text auf der Seite", fr: "Texte sur la page", tr: "Sayfadaki metin", tw: "頁面上的文字", uk: "Текст на сторінці", ko: "페이지의 텍스트")
}

pub fn black_hint() -> &'static str {
    t!("Закрашенное убирается из файла при сохранении", "What is blacked out is removed from the file when it is saved", ja: "黒塗りした内容は保存時にファイルから削除されます", pt: "O que for tarjado é removido do arquivo ao salvar", zh: "涂黑的内容会在保存时从文件中移除", es: "Lo tachado se elimina del archivo al guardar", de: "Geschwärztes wird beim Speichern aus der Datei entfernt", fr: "Ce qui est caviardé est retiré du fichier à l’enregistrement", tr: "Karartılanlar kaydedilirken dosyadan çıkarılır", tw: "塗黑的內容會在儲存時從檔案中移除", uk: "Зафарбоване вилучається з файлу під час збереження", ko: "검게 가린 내용은 저장할 때 파일에서 제거됩니다")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_its_own_name_and_key() {
        let all: Vec<usize> = menus().iter().flat_map(|m| m.1).copied().filter(|i| *i != 0).collect();
        let mut names: Vec<_> = all.iter().map(|i| name(*i).0).collect();
        let mut keys: Vec<_> = all.iter().map(|i| name(*i).1).filter(|k| !k.is_empty()).collect();
        let n = (names.len(), keys.len());
        names.sort();
        names.dedup();
        keys.sort();
        keys.dedup();
        assert_eq!((names.len(), keys.len()), n);
        assert!(!names.contains(&""));
    }
}
