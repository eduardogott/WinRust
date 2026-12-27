//! The names of the commands and their keys. The numbers are what menus and buttons send.
use winrust_common::t;

pub const NEW: usize = 1;
pub const NEW_FOLDER: usize = 2;
pub const NEW_BOOK: usize = 3;
pub const OPEN: usize = 4;
pub const SAVE: usize = 5;
pub const SAVE_AS: usize = 6;
pub const EXPORT: usize = 7;
pub const FOLDER: usize = 8;
pub const RENAME: usize = 9;
pub const REMOVE: usize = 10;
pub const EXIT: usize = 11;
pub const UNDO: usize = 12;
pub const REDO: usize = 13;
pub const CUT: usize = 14;
pub const COPY: usize = 15;
pub const PASTE: usize = 16;
pub const ALL: usize = 17;
pub const FIND: usize = 18;
pub const NEXT: usize = 19;
pub const BEFORE: usize = 20;
pub const SEARCH: usize = 21;
pub const H0: usize = 22;
pub const H1: usize = 23;
pub const H2: usize = 24;
pub const H3: usize = 25;
pub const H4: usize = 26;
pub const BULLETS: usize = 27;
pub const NUMBERS: usize = 28;
pub const TASKS: usize = 29;
pub const QUOTE: usize = 30;
pub const CODE_BLOCK: usize = 31;
pub const RULE: usize = 32;
pub const UP: usize = 33;
pub const DOWN: usize = 34;
pub const BOLD: usize = 35;
pub const ITALIC: usize = 36;
pub const STRIKE: usize = 37;
pub const BRIGHT: usize = 38;
pub const CODE: usize = 39;
pub const LINK: usize = 40;
pub const PICTURE: usize = 41;
pub const CLEAR: usize = 42;
pub const TABLE: usize = 43;
pub const ROW_ABOVE: usize = 44;
pub const ROW_BELOW: usize = 45;
pub const ROW_OUT: usize = 46;
pub const COL_LEFT: usize = 47;
pub const COL_RIGHT: usize = 48;
pub const COL_OUT: usize = 49;
pub const SIDE_LEFT: usize = 50;
pub const SIDE_MIDDLE: usize = 51;
pub const SIDE_RIGHT: usize = 52;
pub const SOURCE: usize = 53;
pub const CONTENTS: usize = 54;
pub const BIGGER: usize = 55;
pub const SMALLER: usize = 56;
pub const REAL: usize = 57;
pub const SHOW: usize = 58;
pub const GO_ON: usize = 59;
pub const WINDOW: usize = 60;
pub const REPLACE_ONE: usize = 61;
pub const REPLACE_ALL: usize = 62;
pub const CASE: usize = 63;
pub const WORD: usize = 64;
pub const CLOSE_FIND: usize = 65;

/// (name, commands); 0 is a line. `book`: the window with the notebooks.
pub fn menus(book: bool) -> [(&'static str, &'static [usize]); 5] {
    let file: &[usize] = if book { &[NEW, NEW_FOLDER, NEW_BOOK, 0, OPEN, SAVE, SAVE_AS, EXPORT, 0, RENAME, REMOVE, SHOW, 0, FOLDER, EXIT] } else { &[NEW, OPEN, 0, SAVE, SAVE_AS, EXPORT, 0, SHOW, EXIT] };
    let edit: &[usize] = if book { &[UNDO, REDO, 0, CUT, COPY, PASTE, ALL, 0, FIND, NEXT, BEFORE, SEARCH, 0, UP, DOWN] } else { &[UNDO, REDO, 0, CUT, COPY, PASTE, ALL, 0, FIND, NEXT, BEFORE, 0, UP, DOWN] };
    [
        (t!("Файл", "File", ja: "ファイル", pt: "Arquivo", zh: "文件", es: "Archivo", de: "Datei", fr: "Fichier", tr: "Dosya", tw: "檔案", uk: "Файл", ko: "파일"), file),
        (t!("Правка", "Edit", ja: "編集", pt: "Editar", zh: "编辑", es: "Editar", de: "Bearbeiten", fr: "Édition", tr: "Düzen", tw: "編輯", uk: "Редагування", ko: "편집"), edit),
        (t!("Абзац", "Paragraph", ja: "段落", pt: "Parágrafo", zh: "段落", es: "Párrafo", de: "Absatz", fr: "Paragraphe", tr: "Paragraf", tw: "段落", uk: "Абзац", ko: "단락"), &[H0, H1, H2, H3, H4, 0, BULLETS, NUMBERS, TASKS, QUOTE, CODE_BLOCK, RULE, 0, TABLE, ROW_ABOVE, ROW_BELOW, ROW_OUT, COL_LEFT, COL_RIGHT, COL_OUT, SIDE_LEFT, SIDE_MIDDLE, SIDE_RIGHT]),
        (t!("Формат", "Format", ja: "書式", pt: "Formatar", zh: "格式", es: "Formato", de: "Format", fr: "Format", tr: "Biçim", tw: "格式", uk: "Формат", ko: "서식"), &[BOLD, ITALIC, STRIKE, BRIGHT, CODE, 0, LINK, PICTURE, 0, CLEAR]),
        (t!("Вид", "View", ja: "表示", pt: "Exibir", zh: "查看", es: "Ver", de: "Ansicht", fr: "Affichage", tr: "Görünüm", tw: "檢視", uk: "Вигляд", ko: "보기"), &[SOURCE, CONTENTS, GO_ON, 0, BIGGER, SMALLER, REAL]),
    ]
}

/// Name and key.
pub fn name(id: usize) -> (&'static str, &'static str) {
    match id {
        NEW => (t!("Новая страница", "New page", ja: "新しいページ", pt: "Nova página", zh: "新建页面", es: "Página nueva", de: "Neue Seite", fr: "Nouvelle page", tr: "Yeni sayfa", tw: "新增頁面", uk: "Нова сторінка", ko: "새 페이지"), "Ctrl+N"),
        NEW_FOLDER => (t!("Новый раздел…", "New section…", ja: "新しいセクション…", pt: "Nova seção…", zh: "新建分区…", es: "Sección nueva…", de: "Neuer Abschnitt…", fr: "Nouvelle section…", tr: "Yeni bölüm…", tw: "新增章節…", uk: "Новий розділ…", ko: "새 섹션…"), ""),
        NEW_BOOK => (t!("Новая записная книжка…", "New notebook…", ja: "新しいノートブック…", pt: "Novo caderno…", zh: "新建笔记本…", es: "Cuaderno nuevo…", de: "Neues Notizbuch…", fr: "Nouveau carnet…", tr: "Yeni not defteri…", tw: "新增筆記本…", uk: "Новий записник…", ko: "새 전자 필기장…"), ""),
        OPEN => (t!("Открыть файл…", "Open a file…", ja: "ファイルを開く…", pt: "Abrir arquivo…", zh: "打开文件…", es: "Abrir archivo…", de: "Datei öffnen…", fr: "Ouvrir un fichier…", tr: "Dosya aç…", tw: "開啟檔案…", uk: "Відкрити файл…", ko: "파일 열기…"), "Ctrl+O"),
        SAVE => (t!("Сохранить", "Save", ja: "保存", pt: "Salvar", zh: "保存", es: "Guardar", de: "Speichern", fr: "Enregistrer", tr: "Kaydet", tw: "儲存", uk: "Зберегти", ko: "저장"), "Ctrl+S"),
        SAVE_AS => (t!("Сохранить как…", "Save as…", ja: "名前を付けて保存…", pt: "Salvar como…", zh: "另存为…", es: "Guardar como…", de: "Speichern unter…", fr: "Enregistrer sous…", tr: "Farklı kaydet…", tw: "另存新檔…", uk: "Зберегти як…", ko: "다른 이름으로 저장…"), "Ctrl+Shift+S"),
        EXPORT => (t!("Сохранить как веб-страницу (HTML)…", "Save as a web page (HTML)…", ja: "Web ページ (HTML) として保存…", pt: "Salvar como página da Web (HTML)…", zh: "另存为网页 (HTML)…", es: "Guardar como página web (HTML)…", de: "Als Webseite (HTML) speichern…", fr: "Enregistrer en page web (HTML)…", tr: "Web sayfası (HTML) olarak kaydet…", tw: "另存為網頁 (HTML)…", uk: "Зберегти як вебсторінку (HTML)…", ko: "웹 페이지(HTML)로 저장…"), ""),
        FOLDER => (t!("Где хранить заметки…", "Where notes are kept…", ja: "ノートの保存場所…", pt: "Onde as notas ficam…", zh: "笔记保存位置…", es: "Dónde se guardan las notas…", de: "Speicherort der Notizen…", fr: "Emplacement des notes…", tr: "Notların saklandığı yer…", tw: "筆記存放位置…", uk: "Де зберігати нотатки…", ko: "메모 저장 위치…"), ""),
        RENAME => (t!("Переименовать…", "Rename…", ja: "名前の変更…", pt: "Renomear…", zh: "重命名…", es: "Cambiar nombre…", de: "Umbenennen…", fr: "Renommer…", tr: "Yeniden adlandır…", tw: "重新命名…", uk: "Перейменувати…", ko: "이름 바꾸기…"), "F2"),
        REMOVE => (t!("Удалить в корзину…", "Delete to the Recycle Bin…", ja: "ごみ箱に移動…", pt: "Mover para a Lixeira…", zh: "删除到回收站…", es: "Enviar a la papelera…", de: "In den Papierkorb…", fr: "Mettre à la corbeille…", tr: "Geri Dönüşüm Kutusu’na gönder…", tw: "移至資源回收筒…", uk: "Видалити в кошик…", ko: "휴지통으로 이동…"), ""),
        EXIT => (t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", uk: "Закрити", ko: "닫기"), "Ctrl+W"),
        UNDO => (t!("Отменить", "Undo", ja: "元に戻す", pt: "Desfazer", zh: "撤销", es: "Deshacer", de: "Rückgängig", fr: "Annuler", tr: "Geri al", tw: "復原", uk: "Скасувати", ko: "실행 취소"), "Ctrl+Z"),
        REDO => (t!("Повторить", "Redo", ja: "やり直し", pt: "Refazer", zh: "重做", es: "Rehacer", de: "Wiederholen", fr: "Rétablir", tr: "Yinele", tw: "重做", uk: "Повторити", ko: "다시 실행"), "Ctrl+Y"),
        CUT => (t!("Вырезать", "Cut", ja: "切り取り", pt: "Recortar", zh: "剪切", es: "Cortar", de: "Ausschneiden", fr: "Couper", tr: "Kes", tw: "剪下", uk: "Вирізати", ko: "잘라내기"), "Ctrl+X"),
        COPY => (t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", uk: "Копіювати", ko: "복사"), "Ctrl+C"),
        PASTE => (t!("Вставить", "Paste", ja: "貼り付け", pt: "Colar", zh: "粘贴", es: "Pegar", de: "Einfügen", fr: "Coller", tr: "Yapıştır", tw: "貼上", uk: "Вставити", ko: "붙여넣기"), "Ctrl+V"),
        ALL => (t!("Выделить всё", "Select all", ja: "すべて選択", pt: "Selecionar tudo", zh: "全选", es: "Seleccionar todo", de: "Alles auswählen", fr: "Tout sélectionner", tr: "Tümünü seç", tw: "全選", uk: "Виділити все", ko: "모두 선택"), "Ctrl+A"),
        FIND => (t!("Найти и заменить…", "Find and replace…", ja: "検索と置換…", pt: "Localizar e substituir…", zh: "查找和替换…", es: "Buscar y reemplazar…", de: "Suchen und ersetzen…", fr: "Rechercher et remplacer…", tr: "Bul ve değiştir…", tw: "尋找與取代…", uk: "Знайти й замінити…", ko: "찾기 및 바꾸기…"), "Ctrl+F"),
        NEXT => (t!("Найти дальше", "Find next", ja: "次を検索", pt: "Localizar próximo", zh: "查找下一个", es: "Buscar siguiente", de: "Weitersuchen", fr: "Rechercher le suivant", tr: "Sonrakini bul", tw: "尋找下一個", uk: "Знайти далі", ko: "다음 찾기"), "F3"),
        BEFORE => (t!("Найти предыдущее", "Find previous", ja: "前を検索", pt: "Localizar anterior", zh: "查找上一个", es: "Buscar anterior", de: "Rückwärts suchen", fr: "Rechercher le précédent", tr: "Öncekini bul", tw: "尋找上一個", uk: "Знайти попереднє", ko: "이전 찾기"), "Shift+F3"),
        SEARCH => (t!("Искать во всех страницах", "Search all pages", ja: "すべてのページを検索", pt: "Pesquisar em todas as páginas", zh: "搜索所有页面", es: "Buscar en todas las páginas", de: "Alle Seiten durchsuchen", fr: "Rechercher dans toutes les pages", tr: "Tüm sayfalarda ara", tw: "搜尋所有頁面", uk: "Шукати в усіх сторінках", ko: "모든 페이지 검색"), "Ctrl+Shift+F"),
        H0 => (t!("Обычный текст", "Plain text", ja: "標準テキスト", pt: "Texto normal", zh: "正文", es: "Texto normal", de: "Normaler Text", fr: "Texte normal", tr: "Düz metin", tw: "一般文字", uk: "Звичайний текст", ko: "일반 텍스트"), "Ctrl+0"),
        H1 => (t!("Заголовок 1", "Heading 1", ja: "見出し 1", pt: "Título 1", zh: "标题 1", es: "Título 1", de: "Überschrift 1", fr: "Titre 1", tr: "Başlık 1", tw: "標題 1", uk: "Заголовок 1", ko: "제목 1"), "Ctrl+1"),
        H2 => (t!("Заголовок 2", "Heading 2", ja: "見出し 2", pt: "Título 2", zh: "标题 2", es: "Título 2", de: "Überschrift 2", fr: "Titre 2", tr: "Başlık 2", tw: "標題 2", uk: "Заголовок 2", ko: "제목 2"), "Ctrl+2"),
        H3 => (t!("Заголовок 3", "Heading 3", ja: "見出し 3", pt: "Título 3", zh: "标题 3", es: "Título 3", de: "Überschrift 3", fr: "Titre 3", tr: "Başlık 3", tw: "標題 3", uk: "Заголовок 3", ko: "제목 3"), "Ctrl+3"),
        H4 => (t!("Заголовок 4", "Heading 4", ja: "見出し 4", pt: "Título 4", zh: "标题 4", es: "Título 4", de: "Überschrift 4", fr: "Titre 4", tr: "Başlık 4", tw: "標題 4", uk: "Заголовок 4", ko: "제목 4"), "Ctrl+4"),
        BULLETS => (t!("Список", "List", ja: "箇条書き", pt: "Lista", zh: "项目符号列表", es: "Lista", de: "Liste", fr: "Liste", tr: "Liste", tw: "項目符號清單", uk: "Список", ko: "목록"), "Ctrl+Shift+8"),
        NUMBERS => (t!("Нумерованный список", "Numbered list", ja: "番号付きリスト", pt: "Lista numerada", zh: "编号列表", es: "Lista numerada", de: "Nummerierte Liste", fr: "Liste numérotée", tr: "Numaralı liste", tw: "編號清單", uk: "Нумерований список", ko: "번호 매기기 목록"), "Ctrl+Shift+7"),
        TASKS => (t!("Список дел", "To-do list", ja: "チェックリスト", pt: "Lista de tarefas", zh: "待办列表", es: "Lista de tareas", de: "Aufgabenliste", fr: "Liste de tâches", tr: "Yapılacaklar listesi", tw: "待辦清單", uk: "Список справ", ko: "할 일 목록"), "Ctrl+Shift+9"),
        QUOTE => (t!("Цитата", "Quote", ja: "引用", pt: "Citação", zh: "引用", es: "Cita", de: "Zitat", fr: "Citation", tr: "Alıntı", tw: "引述", uk: "Цитата", ko: "인용"), "Ctrl+Shift+Q"),
        CODE_BLOCK => (t!("Блок кода", "Code block", ja: "コード ブロック", pt: "Bloco de código", zh: "代码块", es: "Bloque de código", de: "Codeblock", fr: "Bloc de code", tr: "Kod bloğu", tw: "程式碼區塊", uk: "Блок коду", ko: "코드 블록"), "Ctrl+Shift+K"),
        RULE => (t!("Черта", "Line across", ja: "区切り線", pt: "Linha horizontal", zh: "分隔线", es: "Línea horizontal", de: "Trennlinie", fr: "Ligne horizontale", tr: "Yatay çizgi", tw: "分隔線", uk: "Лінія", ko: "가로줄"), ""),
        UP => (t!("Строку выше", "Move the line up", ja: "行を上へ", pt: "Mover linha para cima", zh: "上移一行", es: "Subir la línea", de: "Zeile nach oben", fr: "Monter la ligne", tr: "Satırı yukarı taşı", tw: "上移一行", uk: "Рядок вище", ko: "줄을 위로"), "Alt+Up"),
        DOWN => (t!("Строку ниже", "Move the line down", ja: "行を下へ", pt: "Mover linha para baixo", zh: "下移一行", es: "Bajar la línea", de: "Zeile nach unten", fr: "Descendre la ligne", tr: "Satırı aşağı taşı", tw: "下移一行", uk: "Рядок нижче", ko: "줄을 아래로"), "Alt+Down"),
        BOLD => (t!("Полужирный", "Bold", ja: "太字", pt: "Negrito", zh: "粗体", es: "Negrita", de: "Fett", fr: "Gras", tr: "Kalın", tw: "粗體", uk: "Жирний", ko: "굵게"), "Ctrl+B"),
        ITALIC => (t!("Курсив", "Italic", ja: "斜体", pt: "Itálico", zh: "斜体", es: "Cursiva", de: "Kursiv", fr: "Italique", tr: "İtalik", tw: "斜體", uk: "Курсив", ko: "기울임꼴"), "Ctrl+I"),
        STRIKE => (t!("Зачёркнутый", "Struck through", ja: "取り消し線", pt: "Tachado", zh: "删除线", es: "Tachado", de: "Durchgestrichen", fr: "Barré", tr: "Üstü çizili", tw: "刪除線", uk: "Закреслений", ko: "취소선"), "Ctrl+Shift+X"),
        BRIGHT => (t!("Выделить маркером", "Highlight", ja: "蛍光ペン", pt: "Realçar", zh: "突出显示", es: "Resaltar", de: "Hervorheben", fr: "Surligner", tr: "Vurgula", tw: "醒目提示", uk: "Виділити маркером", ko: "강조 표시"), "Ctrl+Shift+H"),
        CODE => (t!("Код", "Code", ja: "コード", pt: "Código", zh: "代码", es: "Código", de: "Code", fr: "Code", tr: "Kod", tw: "程式碼", uk: "Код", ko: "코드"), "Ctrl+E"),
        LINK => (t!("Ссылка…", "Link…", ja: "リンク…", pt: "Link…", zh: "链接…", es: "Enlace…", de: "Link…", fr: "Lien…", tr: "Bağlantı…", tw: "連結…", uk: "Посилання…", ko: "링크…"), "Ctrl+K"),
        PICTURE => (t!("Рисунок…", "Picture…", ja: "画像…", pt: "Imagem…", zh: "图片…", es: "Imagen…", de: "Bild…", fr: "Image…", tr: "Resim…", tw: "圖片…", uk: "Зображення…", ko: "그림…"), ""),
        CLEAR => (t!("Убрать оформление", "Clear formatting", ja: "書式をクリア", pt: "Limpar formatação", zh: "清除格式", es: "Quitar formato", de: "Formatierung entfernen", fr: "Effacer la mise en forme", tr: "Biçimlendirmeyi temizle", tw: "清除格式", uk: "Прибрати оформлення", ko: "서식 지우기"), "Ctrl+Space"),
        TABLE => (t!("Таблица", "Table", ja: "表", pt: "Tabela", zh: "表格", es: "Tabla", de: "Tabelle", fr: "Tableau", tr: "Tablo", tw: "表格", uk: "Таблиця", ko: "표"), "Ctrl+T"),
        ROW_ABOVE => (t!("Строка таблицы выше", "Table row above", ja: "上に行を挿入", pt: "Linha da tabela acima", zh: "在上方插入行", es: "Fila encima", de: "Tabellenzeile oberhalb", fr: "Ligne de tableau au-dessus", tr: "Üste tablo satırı", tw: "在上方插入列", uk: "Рядок таблиці вище", ko: "위에 행 삽입"), ""),
        ROW_BELOW => (t!("Строка таблицы ниже", "Table row below", ja: "下に行を挿入", pt: "Linha da tabela abaixo", zh: "在下方插入行", es: "Fila debajo", de: "Tabellenzeile unterhalb", fr: "Ligne de tableau en dessous", tr: "Alta tablo satırı", tw: "在下方插入列", uk: "Рядок таблиці нижче", ko: "아래에 행 삽입"), "Ctrl+Enter"),
        ROW_OUT => (t!("Убрать строку таблицы", "Remove the table row", ja: "行を削除", pt: "Remover linha da tabela", zh: "删除行", es: "Quitar la fila", de: "Tabellenzeile entfernen", fr: "Supprimer la ligne du tableau", tr: "Tablo satırını sil", tw: "刪除列", uk: "Прибрати рядок таблиці", ko: "행 삭제"), ""),
        COL_LEFT => (t!("Столбец слева", "Column to the left", ja: "左に列を挿入", pt: "Coluna à esquerda", zh: "在左侧插入列", es: "Columna a la izquierda", de: "Spalte links", fr: "Colonne à gauche", tr: "Sola sütun", tw: "在左側插入欄", uk: "Стовпець ліворуч", ko: "왼쪽에 열 삽입"), ""),
        COL_RIGHT => (t!("Столбец справа", "Column to the right", ja: "右に列を挿入", pt: "Coluna à direita", zh: "在右侧插入列", es: "Columna a la derecha", de: "Spalte rechts", fr: "Colonne à droite", tr: "Sağa sütun", tw: "在右側插入欄", uk: "Стовпець праворуч", ko: "오른쪽에 열 삽입"), ""),
        COL_OUT => (t!("Убрать столбец", "Remove the column", ja: "列を削除", pt: "Remover coluna", zh: "删除列", es: "Quitar la columna", de: "Spalte entfernen", fr: "Supprimer la colonne", tr: "Sütunu sil", tw: "刪除欄", uk: "Прибрати стовпець", ko: "열 삭제"), ""),
        SIDE_LEFT => (t!("Столбец: по левому краю", "Column: left", ja: "列: 左揃え", pt: "Coluna: à esquerda", zh: "列：左对齐", es: "Columna: a la izquierda", de: "Spalte: linksbündig", fr: "Colonne : à gauche", tr: "Sütun: sola", tw: "欄：靠左", uk: "Стовпець: ліворуч", ko: "열: 왼쪽 맞춤"), ""),
        SIDE_MIDDLE => (t!("Столбец: по центру", "Column: centred", ja: "列: 中央揃え", pt: "Coluna: centralizada", zh: "列：居中", es: "Columna: centrada", de: "Spalte: zentriert", fr: "Colonne : centrée", tr: "Sütun: ortala", tw: "欄：置中", uk: "Стовпець: по центру", ko: "열: 가운데 맞춤"), ""),
        SIDE_RIGHT => (t!("Столбец: по правому краю", "Column: right", ja: "列: 右揃え", pt: "Coluna: à direita", zh: "列：右对齐", es: "Columna: a la derecha", de: "Spalte: rechtsbündig", fr: "Colonne : à droite", tr: "Sütun: sağa", tw: "欄：靠右", uk: "Стовпець: праворуч", ko: "열: 오른쪽 맞춤"), ""),
        SOURCE => (t!("Показать разметку Markdown", "Show the Markdown itself", ja: "Markdown 記法を表示", pt: "Mostrar o Markdown", zh: "显示 Markdown 源码", es: "Mostrar el Markdown", de: "Markdown-Quelltext zeigen", fr: "Afficher le code Markdown", tr: "Markdown kaynağını göster", tw: "顯示 Markdown 原始碼", uk: "Показати розмітку Markdown", ko: "Markdown 원본 표시"), "Ctrl+/"),
        CONTENTS => (t!("Панель слева", "Pane on the left", ja: "左側のウィンドウ", pt: "Painel à esquerda", zh: "左侧窗格", es: "Panel izquierdo", de: "Leiste links", fr: "Volet gauche", tr: "Sol bölme", tw: "左側窗格", uk: "Панель ліворуч", ko: "왼쪽 창"), "Ctrl+\\"),
        BIGGER => (t!("Крупнее", "Larger", ja: "拡大", pt: "Aumentar", zh: "放大", es: "Ampliar", de: "Größer", fr: "Agrandir", tr: "Büyüt", tw: "放大", uk: "Більше", ko: "확대"), "Ctrl++"),
        SMALLER => (t!("Мельче", "Smaller", ja: "縮小", pt: "Diminuir", zh: "缩小", es: "Reducir", de: "Kleiner", fr: "Réduire", tr: "Küçült", tw: "縮小", uk: "Менше", ko: "축소"), "Ctrl+-"),
        REAL => (t!("Обычный размер", "Usual size", ja: "標準サイズ", pt: "Tamanho normal", zh: "默认大小", es: "Tamaño normal", de: "Normale Größe", fr: "Taille normale", tr: "Normal boyut", tw: "預設大小", uk: "Звичайний розмір", ko: "기본 크기"), ""),
        SHOW => (t!("Показать в папке", "Show in its folder", ja: "フォルダーで表示", pt: "Mostrar na pasta", zh: "在文件夹中显示", es: "Mostrar en la carpeta", de: "Im Ordner zeigen", fr: "Afficher dans le dossier", tr: "Klasöründe göster", tw: "在資料夾中顯示", uk: "Показати в папці", ko: "폴더에서 보기"), ""),
        GO_ON => (t!("К заголовку…", "Go to a heading…", ja: "見出しへ移動…", pt: "Ir para um título…", zh: "转到标题…", es: "Ir a un título…", de: "Zu einer Überschrift…", fr: "Aller à un titre…", tr: "Başlığa git…", tw: "移至標題…", uk: "До заголовка…", ko: "제목으로 이동…"), "Ctrl+G"),
        WINDOW => (t!("Открыть в своём окне", "Open in a window of its own", ja: "別のウィンドウで開く", pt: "Abrir em outra janela", zh: "在独立窗口中打开", es: "Abrir en su propia ventana", de: "In eigenem Fenster öffnen", fr: "Ouvrir dans sa propre fenêtre", tr: "Kendi penceresinde aç", tw: "在獨立視窗中開啟", uk: "Відкрити у власному вікні", ko: "별도 창에서 열기"), ""),
        REPLACE_ONE => (t!("Заменить", "Replace", ja: "置換", pt: "Substituir", zh: "替换", es: "Reemplazar", de: "Ersetzen", fr: "Remplacer", tr: "Değiştir", tw: "取代", uk: "Замінити", ko: "바꾸기"), ""),
        REPLACE_ALL => (t!("Заменить все", "Replace all", ja: "すべて置換", pt: "Substituir tudo", zh: "全部替换", es: "Reemplazar todo", de: "Alle ersetzen", fr: "Tout remplacer", tr: "Tümünü değiştir", tw: "全部取代", uk: "Замінити все", ko: "모두 바꾸기"), ""),
        CASE => (t!("С учётом регистра", "Match case", ja: "大文字と小文字を区別", pt: "Diferenciar maiúsculas", zh: "区分大小写", es: "Distinguir mayúsculas", de: "Groß-/Kleinschreibung", fr: "Respecter la casse", tr: "Büyük/küçük harf", tw: "大小寫須相符", uk: "З урахуванням регістру", ko: "대/소문자 구분"), ""),
        WORD => (t!("Слово целиком", "Whole words", ja: "単語単位", pt: "Palavras inteiras", zh: "全字匹配", es: "Palabras completas", de: "Ganze Wörter", fr: "Mots entiers", tr: "Tam sözcükler", tw: "全字拼寫須相符", uk: "Слово цілком", ko: "단어 단위로"), ""),
        CLOSE_FIND => (t!("Закрыть поиск", "Close the search", ja: "検索を閉じる", pt: "Fechar a busca", zh: "关闭查找", es: "Cerrar la búsqueda", de: "Suche schließen", fr: "Fermer la recherche", tr: "Aramayı kapat", tw: "關閉尋找", uk: "Закрити пошук", ko: "찾기 닫기"), "Esc"),
        _ => ("", ""),
    }
}

/// In the tree of the notebooks.
pub fn moving(down: bool) -> &'static str {
    if down { t!("Ниже", "Move down", ja: "下へ移動", pt: "Mover para baixo", zh: "下移", es: "Bajar", de: "Nach unten", fr: "Descendre", tr: "Aşağı taşı", tw: "下移", uk: "Нижче", ko: "아래로 이동") } else { t!("Выше", "Move up", ja: "上へ移動", pt: "Mover para cima", zh: "上移", es: "Subir", de: "Nach oben", fr: "Monter", tr: "Yukarı taşı", tw: "上移", uk: "Вище", ko: "위로 이동") }
}

/// As it stands in a menu.
pub fn label(id: usize) -> String {
    let (n, k) = name(id);
    if k.is_empty() { n.into() } else { format!("{n}\t{k}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_of_a_menu_has_a_name() {
        for book in [false, true] {
            for (n, all) in menus(book) {
                assert!(!n.is_empty() && all.iter().all(|i| *i == 0 || !name(*i).0.is_empty()));
            }
        }
    }
}
