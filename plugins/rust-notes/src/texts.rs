//! What is said besides the names of the commands.
use winrust_common::{t, tf};

pub fn program_notes() -> &'static str {
    t!("Заметки WinRust", "WinRust Notes", ja: "WinRust ノート", pt: "Notas WinRust", zh: "WinRust 笔记", es: "Notas WinRust", de: "WinRust Notizen", fr: "Notes WinRust", tr: "WinRust Notlar", tw: "WinRust 筆記", uk: "Нотатки WinRust", ko: "WinRust 메모")
}

pub fn program_markdown() -> &'static str {
    t!("Markdown WinRust", "WinRust Markdown", ja: "WinRust Markdown", pt: "WinRust Markdown", zh: "WinRust Markdown", es: "WinRust Markdown", de: "WinRust Markdown", fr: "WinRust Markdown", tr: "WinRust Markdown", tw: "WinRust Markdown", uk: "WinRust Markdown", ko: "WinRust Markdown")
}

pub fn untitled() -> &'static str {
    t!("Без названия", "Untitled", ja: "無題", pt: "Sem título", zh: "无标题", es: "Sin título", de: "Ohne Titel", fr: "Sans titre", tr: "Adsız", tw: "未命名", uk: "Без назви", ko: "제목 없음")
}

pub fn hint() -> &'static str {
    t!("Пишите здесь. # в начале строки — заголовок, - — список, [ ] — дело", "Write here. # at the start of a line makes a heading, - a list, [ ] a to-do", ja: "ここに入力。行頭の # は見出し、- はリスト、[ ] はタスク", pt: "Escreva aqui. # no início da linha cria um título, - uma lista, [ ] uma tarefa", zh: "在此书写。行首的 # 为标题，- 为列表，[ ] 为待办", es: "Escriba aquí. # al inicio crea un título, - una lista, [ ] una tarea", de: "Hier schreiben. # am Zeilenanfang macht eine Überschrift, - eine Liste, [ ] eine Aufgabe", fr: "Écrivez ici. # en début de ligne fait un titre, - une liste, [ ] une tâche", tr: "Buraya yazın. Satır başında # başlık, - liste, [ ] görev yapar", tw: "在此書寫。行首的 # 為標題，- 為清單，[ ] 為待辦", uk: "Пишіть тут. # на початку рядка — заголовок, - — список, [ ] — справа", ko: "여기에 쓰세요. 줄 처음의 #은 제목, -은 목록, [ ]은 할 일")
}

pub fn no_page() -> &'static str {
    t!("Выберите страницу слева или нажмите Ctrl+N", "Choose a page on the left, or press Ctrl+N", ja: "左でページを選ぶか、Ctrl+N を押してください", pt: "Escolha uma página à esquerda ou pressione Ctrl+N", zh: "请在左侧选择页面，或按 Ctrl+N", es: "Elija una página a la izquierda o pulse Ctrl+N", de: "Links eine Seite wählen oder Strg+N drücken", fr: "Choisissez une page à gauche ou appuyez sur Ctrl+N", tr: "Soldan bir sayfa seçin veya Ctrl+N’ye basın", tw: "請在左側選擇頁面，或按 Ctrl+N", uk: "Виберіть сторінку ліворуч або натисніть Ctrl+N", ko: "왼쪽에서 페이지를 선택하거나 Ctrl+N을 누르세요")
}

pub fn search_hint() -> &'static str {
    t!("Поиск по страницам", "Search the pages", ja: "ページを検索", pt: "Pesquisar nas páginas", zh: "搜索页面", es: "Buscar en las páginas", de: "Seiten durchsuchen", fr: "Rechercher dans les pages", tr: "Sayfalarda ara", tw: "搜尋頁面", uk: "Пошук по сторінках", ko: "페이지 검색")
}

pub fn find_hint() -> &'static str {
    t!("Найти", "Find", ja: "検索", pt: "Localizar", zh: "查找", es: "Buscar", de: "Suchen", fr: "Rechercher", tr: "Bul", tw: "尋找", uk: "Знайти", ko: "찾기")
}

pub fn replace_hint() -> &'static str {
    t!("Заменить на", "Replace with", ja: "置換後の文字列", pt: "Substituir por", zh: "替换为", es: "Reemplazar por", de: "Ersetzen durch", fr: "Remplacer par", tr: "Yeni metin", tw: "取代為", uk: "Замінити на", ko: "바꿀 내용")
}

pub fn nothing_found() -> &'static str {
    t!("Ничего не найдено", "Nothing found", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Bulunamadı", tw: "找不到", uk: "Нічого не знайдено", ko: "찾을 수 없음")
}

pub fn ask_link() -> &'static str {
    t!("Адрес ссылки или название страницы (пусто — убрать)", "Address of the link, or the name of a page (empty: remove it)", ja: "リンク先のアドレスまたはページ名 (空白: 削除)", pt: "Endereço do link ou nome de uma página (vazio: remover)", zh: "链接地址或页面名称（留空：移除）", es: "Dirección del enlace o nombre de una página (vacío: quitarlo)", de: "Adresse des Links oder Name einer Seite (leer: entfernen)", fr: "Adresse du lien ou nom d’une page (vide : l’enlever)", tr: "Bağlantı adresi veya sayfa adı (boş: kaldır)", tw: "連結位址或頁面名稱（留空：移除）", uk: "Адреса посилання або назва сторінки (порожньо — прибрати)", ko: "링크 주소 또는 페이지 이름(비우면 제거)")
}

pub fn ask_name() -> &'static str {
    t!("Название", "Name", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", de: "Name", fr: "Nom", tr: "Ad", tw: "名稱", uk: "Назва", ko: "이름")
}

pub fn saved() -> &'static str {
    t!("Сохранено", "Saved", ja: "保存しました", pt: "Salvo", zh: "已保存", es: "Guardado", de: "Gespeichert", fr: "Enregistré", tr: "Kaydedildi", tw: "已儲存", uk: "Збережено", ko: "저장됨")
}

pub fn changed_there() -> &'static str {
    t!("Файл изменила другая программа.\n\nЗаменить его вашим текстом? «Нет» — прочитать файл заново: ваши правки можно вернуть через Ctrl+Z.", "Another program has changed the file.\n\nReplace it with your text? “No” reads the file again: Ctrl+Z brings your text back.", ja: "別のプログラムがファイルを変更しました。\n\n自分のテキストで置き換えますか？「いいえ」ではファイルを読み直します。Ctrl+Z で自分のテキストに戻せます。", pt: "Outro programa alterou o arquivo.\n\nSubstituí-lo pelo seu texto? “Não” lê o arquivo de novo: Ctrl+Z traz seu texto de volta.", zh: "另一个程序更改了该文件。\n\n用您的文本替换它吗？“否”将重新读取文件：按 Ctrl+Z 可恢复您的文本。", es: "Otro programa cambió el archivo.\n\n¿Reemplazarlo por su texto? «No» vuelve a leer el archivo: Ctrl+Z recupera su texto.", de: "Ein anderes Programm hat die Datei geändert.\n\nDurch Ihren Text ersetzen? „Nein“ liest die Datei neu ein: Strg+Z holt Ihren Text zurück.", fr: "Un autre programme a modifié le fichier.\n\nLe remplacer par votre texte ? « Non » relit le fichier : Ctrl+Z ramène votre texte.", tr: "Başka bir program dosyayı değiştirdi.\n\nMetninizle değiştirilsin mi? “Hayır” dosyayı yeniden okur: Ctrl+Z metninizi geri getirir.", tw: "其他程式已變更此檔案。\n\n要以您的文字取代嗎？「否」會重新讀取檔案：按 Ctrl+Z 可還原您的文字。", uk: "Файл змінила інша програма.\n\nЗамінити його вашим текстом? «Ні» — прочитати файл заново: ваш текст поверне Ctrl+Z.", ko: "다른 프로그램이 파일을 변경했습니다.\n\n내 텍스트로 바꿀까요? “아니요”는 파일을 다시 읽습니다. Ctrl+Z로 내 텍스트를 되돌릴 수 있습니다.")
}

pub fn read_again() -> &'static str {
    t!("Файл изменился на диске и прочитан заново", "The file has changed on the disk and was read again", ja: "ディスク上で変更されたため読み直しました", pt: "O arquivo mudou no disco e foi lido de novo", zh: "文件在磁盘上已更改，已重新读取", es: "El archivo cambió en el disco y se leyó de nuevo", de: "Die Datei wurde auf dem Datenträger geändert und neu gelesen", fr: "Le fichier a changé sur le disque et a été relu", tr: "Dosya diskte değişti ve yeniden okundu", tw: "檔案在磁碟上已變更，已重新讀取", uk: "Файл змінився на диску і прочитаний заново", ko: "파일이 디스크에서 변경되어 다시 읽었습니다")
}

pub fn ask_save() -> &'static str {
    t!("Сохранить изменения?", "Save the changes?", ja: "変更を保存しますか？", pt: "Salvar as alterações?", zh: "保存更改吗？", es: "¿Guardar los cambios?", de: "Änderungen speichern?", fr: "Enregistrer les modifications ?", tr: "Değişiklikler kaydedilsin mi?", tw: "要儲存變更嗎？", uk: "Зберегти зміни?", ko: "변경 내용을 저장할까요?")
}

pub fn ask_remove() -> &'static str {
    t!("Переместить в корзину?", "Move to the Recycle Bin?", ja: "ごみ箱に移動しますか？", pt: "Mover para a Lixeira?", zh: "移到回收站吗？", es: "¿Enviar a la papelera?", de: "In den Papierkorb verschieben?", fr: "Mettre à la corbeille ?", tr: "Geri Dönüşüm Kutusu’na taşınsın mı?", tw: "要移至資源回收筒嗎？", uk: "Перемістити в кошик?", ko: "휴지통으로 옮길까요?")
}

pub fn rescued() -> &'static str {
    t!("В прошлый раз окно закрылось, не сохранив этот текст. Открыть его?", "Last time the window closed without saving this text. Open it?", ja: "前回、このテキストを保存せずにウィンドウが閉じました。開きますか？", pt: "Da última vez a janela fechou sem salvar este texto. Abri-lo?", zh: "上次窗口关闭时未保存此文本。要打开吗？", es: "La última vez la ventana se cerró sin guardar este texto. ¿Abrirlo?", de: "Beim letzten Mal wurde das Fenster geschlossen, ohne diesen Text zu speichern. Öffnen?", fr: "La dernière fois, la fenêtre s’est fermée sans enregistrer ce texte. L’ouvrir ?", tr: "Geçen sefer pencere bu metni kaydetmeden kapandı. Açılsın mı?", tw: "上次視窗關閉時未儲存此文字。要開啟嗎？", uk: "Минулого разу вікно закрилося, не зберігши цей текст. Відкрити його?", ko: "지난번에 이 텍스트를 저장하지 않고 창이 닫혔습니다. 열까요?")
}

pub fn too_large() -> &'static str {
    t!("Файл больше 20 МБ: его откроет Блокнот WinRust", "The file is larger than 20 MB: WinRust Notepad opens it", ja: "20 MB を超えるファイルです。WinRust メモ帳で開けます", pt: "O arquivo tem mais de 20 MB: o Bloco de Notas WinRust o abre", zh: "文件超过 20 MB：可用 WinRust 记事本打开", es: "El archivo supera los 20 MB: el Bloc de notas WinRust lo abre", de: "Die Datei ist größer als 20 MB: Der WinRust-Editor öffnet sie", fr: "Le fichier dépasse 20 Mo : le Bloc-notes WinRust l’ouvre", tr: "Dosya 20 MB’tan büyük: WinRust Not Defteri açar", tw: "檔案超過 20 MB：可用 WinRust 記事本開啟", uk: "Файл більший за 20 МБ: його відкриє Блокнот WinRust", ko: "파일이 20MB보다 큽니다. WinRust 메모장으로 열 수 있습니다")
}

pub fn not_text() -> &'static str {
    t!("Это не текстовый файл", "This is not a text file", ja: "テキスト ファイルではありません", pt: "Este não é um arquivo de texto", zh: "这不是文本文件", es: "No es un archivo de texto", de: "Das ist keine Textdatei", fr: "Ce n’est pas un fichier texte", tr: "Bu bir metin dosyası değil", tw: "這不是文字檔", uk: "Це не текстовий файл", ko: "텍스트 파일이 아닙니다")
}

pub fn failed() -> &'static str {
    t!("Не удалось", "That did not work", ja: "失敗しました", pt: "Não funcionou", zh: "操作失败", es: "No se pudo", de: "Das hat nicht geklappt", fr: "Échec", tr: "Olmadı", tw: "作業失敗", uk: "Не вдалося", ko: "실패했습니다")
}

pub fn kept_both() -> &'static str {
    t!("Страницу изменили в другом месте. Ваш текст сохранён рядом, новой страницей", "The page was changed elsewhere. Your text is kept beside it as a new page", ja: "ページは別の場所で変更されました。あなたのテキストは新しいページとして隣に保存しました", pt: "A página foi alterada em outro lugar. Seu texto foi salvo ao lado, em uma nova página", zh: "该页面在别处被更改。您的文本已另存为旁边的新页面", es: "La página cambió en otro lugar. Su texto se guardó al lado, en una página nueva", de: "Die Seite wurde anderswo geändert. Ihr Text liegt daneben als neue Seite", fr: "La page a été modifiée ailleurs. Votre texte est gardé à côté, dans une nouvelle page", tr: "Sayfa başka yerde değişti. Metniniz yanında yeni sayfa olarak saklandı", tw: "頁面已在別處變更。您的文字已另存為旁邊的新頁面", uk: "Сторінку змінили в іншому місці. Ваш текст збережено поруч, новою сторінкою", ko: "페이지가 다른 곳에서 변경되었습니다. 내 텍스트는 옆에 새 페이지로 저장했습니다")
}

pub fn not_opened() -> &'static str {
    t!("Такая ссылка не открывается: она запускает программу", "This link is not opened: it would start a program", ja: "このリンクは開きません: プログラムを起動するためです", pt: "Este link não é aberto: ele iniciaria um programa", zh: "不会打开此链接：它会启动程序", es: "Este enlace no se abre: iniciaría un programa", de: "Dieser Link wird nicht geöffnet: Er würde ein Programm starten", fr: "Ce lien n’est pas ouvert : il lancerait un programme", tr: "Bu bağlantı açılmaz: bir program başlatırdı", tw: "不會開啟此連結：它會啟動程式", uk: "Таке посилання не відкривається: воно запускає програму", ko: "이 링크는 열지 않습니다. 프로그램을 실행합니다")
}

pub fn no_file() -> &'static str {
    t!("Такого файла нет", "There is no such file", ja: "ファイルがありません", pt: "Esse arquivo não existe", zh: "没有该文件", es: "No existe ese archivo", de: "Diese Datei gibt es nicht", fr: "Ce fichier n’existe pas", tr: "Böyle bir dosya yok", tw: "沒有這個檔案", uk: "Такого файлу немає", ko: "해당 파일이 없습니다")
}

pub fn first_book() -> &'static str {
    t!("Записная книжка", "Notebook", ja: "ノートブック", pt: "Caderno", zh: "笔记本", es: "Cuaderno", de: "Notizbuch", fr: "Carnet", tr: "Not defteri", tw: "筆記本", uk: "Записник", ko: "전자 필기장")
}

pub fn first_section() -> &'static str {
    t!("Заметки", "Notes", ja: "ノート", pt: "Notas", zh: "笔记", es: "Notas", de: "Notizen", fr: "Notes", tr: "Notlar", tw: "筆記", uk: "Нотатки", ko: "메모")
}

pub fn page_name() -> &'static str {
    t!("Новая страница", "New page", ja: "新しいページ", pt: "Nova página", zh: "新页面", es: "Página nueva", de: "Neue Seite", fr: "Nouvelle page", tr: "Yeni sayfa", tw: "新頁面", uk: "Нова сторінка", ko: "새 페이지")
}

pub fn save_first() -> &'static str {
    t!("Сначала сохраните файл: рисунки лежат рядом с ним", "Save the file first: its pictures lie beside it", ja: "先にファイルを保存してください。画像はその隣に置かれます", pt: "Salve o arquivo primeiro: as imagens ficam ao lado dele", zh: "请先保存文件：图片存放在它旁边", es: "Guarde primero el archivo: las imágenes van a su lado", de: "Speichern Sie die Datei zuerst: Ihre Bilder liegen daneben", fr: "Enregistrez d’abord le fichier : ses images sont à côté", tr: "Önce dosyayı kaydedin: resimler yanında durur", tw: "請先儲存檔案：圖片存放在它旁邊", uk: "Спершу збережіть файл: зображення лежать поруч", ko: "먼저 파일을 저장하세요. 그림은 그 옆에 저장됩니다")
}

pub fn choose_folder() -> &'static str {
    t!("Папка для записных книжек. Уже написанное остаётся на старом месте", "Folder for the notebooks. What is written already stays where it is", ja: "ノートブックのフォルダー。既存のノートは元の場所に残ります", pt: "Pasta dos cadernos. O que já foi escrito fica onde está", zh: "笔记本文件夹。已写内容留在原处", es: "Carpeta de los cuadernos. Lo ya escrito se queda donde está", de: "Ordner für die Notizbücher. Bereits Geschriebenes bleibt, wo es ist", fr: "Dossier des carnets. Ce qui est déjà écrit reste à sa place", tr: "Not defterleri klasörü. Yazılmış olanlar yerinde kalır", tw: "筆記本資料夾。已寫內容留在原處", uk: "Папка для записників. Уже написане лишається на старому місці", ko: "전자 필기장 폴더. 이미 쓴 내용은 그대로 있습니다")
}

pub fn count(words: usize, letters: usize) -> String {
    tf!("Слов: {words}, знаков: {letters}", "Words: {words}, characters: {letters}", ja: "単語: {words}、文字: {letters}", pt: "Palavras: {words}, caracteres: {letters}", zh: "字数：{words}，字符：{letters}", es: "Palabras: {words}, caracteres: {letters}", de: "Wörter: {words}, Zeichen: {letters}", fr: "Mots : {words}, caractères : {letters}", tr: "Sözcük: {words}, karakter: {letters}", tw: "字數：{words}，字元：{letters}", uk: "Слів: {words}, знаків: {letters}", ko: "단어: {words}, 문자: {letters}")
}

pub fn found(n: usize, all: usize) -> String {
    tf!("{n} из {all}", "{n} of {all}", ja: "{n} / {all}", pt: "{n} de {all}", zh: "{n} / {all}", es: "{n} de {all}", de: "{n} von {all}", fr: "{n} sur {all}", tr: "{n} / {all}", tw: "{n} / {all}", uk: "{n} з {all}", ko: "{n} / {all}")
}

pub fn replaced(n: usize) -> String {
    tf!("Замен: {n}", "Replaced: {n}", ja: "置換: {n}", pt: "Substituições: {n}", zh: "已替换：{n}", es: "Reemplazos: {n}", de: "Ersetzt: {n}", fr: "Remplacements : {n}", tr: "Değiştirilen: {n}", tw: "已取代：{n}", uk: "Замін: {n}", ko: "바꿈: {n}")
}
