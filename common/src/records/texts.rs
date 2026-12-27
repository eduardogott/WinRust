//! What each record is called and what is in it, in the user's language.
use super::table::{Group, Record};
use crate::t;

impl Group {
    pub fn name(self) -> &'static str {
        match self {
            Group::Bar => t!("Панель и «Пуск»", "Bar and Start", pt: "Barra e Iniciar", es: "Barra e Inicio", de: "Leiste und Start", fr: "Barre et Démarrer", tw: "工作列與開始功能表", uk: "Панель і «Пуск»"),
            Group::Search => t!("Поиск", "Search", pt: "Pesquisa", es: "Búsqueda", de: "Suche", fr: "Recherche", tw: "搜尋", uk: "Пошук"),
            Group::Files => t!("Файлы и рабочий стол", "Files and desktop", pt: "Arquivos e área de trabalho", es: "Archivos y escritorio", de: "Dateien und Desktop", fr: "Fichiers et bureau", tw: "檔案與桌面", uk: "Файли та робочий стіл"),
            Group::Tools => t!("Инструменты", "Tools", pt: "Ferramentas", es: "Herramientas", de: "Werkzeuge", fr: "Outils", tw: "工具", uk: "Інструменти"),
            Group::Mods => t!("Моды", "Mods", pt: "Mods", es: "Mods", de: "Mods", fr: "Mods", tw: "模組", uk: "Моди"),
            Group::Logs => t!("Журналы программ", "Program logs", pt: "Registros dos programas", es: "Registros de los programas", de: "Programmprotokolle", fr: "Journaux des programmes", tw: "程式記錄檔", uk: "Журнали програм"),
        }
    }
}

impl Record {
    pub fn name(&self) -> &'static str {
        text(self.id).0
    }

    /// One line on what is in it.
    pub fn about(&self) -> &'static str {
        text(self.id).1
    }
}

fn text(id: &str) -> (&'static str, &'static str) {
    match id {
        "usage" => (
            t!("Счётчик запусков приложений", "App launch counts", pt: "Contagem de aberturas de apps", es: "Recuento de inicios de aplicaciones", de: "Zähler der App-Starts", fr: "Nombre de lancements des applis", tw: "應用程式啟動次數", uk: "Лічильник запусків програм"),
            t!("Имя каждого приложения и сколько раз его запускали: частые стоят в списках выше", "Each app's name and how often it was started: the most used come first in lists", pt: "O nome de cada app e quantas vezes foi aberto: os mais usados vêm primeiro", es: "El nombre de cada aplicación y cuántas veces se inició: las más usadas van primero", de: "Name jeder App und wie oft sie gestartet wurde: häufige stehen in Listen oben", fr: "Le nom de chaque appli et le nombre de lancements : les plus utilisées d’abord", tw: "每個應用程式的名稱與啟動次數：常用的排在前面", uk: "Назва кожної програми та скільки разів її запускали: часті стоять вище"),
        ),
        "recent-apps" => (
            t!("Недавние приложения", "Recently used apps", pt: "Apps usados recentemente", es: "Aplicaciones usadas recientemente", de: "Zuletzt verwendete Apps", fr: "Applis utilisées récemment", tw: "最近使用的應用程式", uk: "Нещодавні програми"),
            t!("Имя приложения и время, когда им пользовались в последний раз", "Each app's name and when it was last used", pt: "O nome do app e quando foi usado pela última vez", es: "El nombre de la aplicación y cuándo se usó por última vez", de: "Name der App und wann sie zuletzt verwendet wurde", fr: "Le nom de l’appli et sa dernière utilisation", tw: "應用程式名稱與上次使用時間", uk: "Назва програми та час, коли нею користувалися востаннє"),
        ),
        "dock" => (
            t!("Приложения на док-панели", "Apps seen on the dock", pt: "Apps vistos no dock", es: "Aplicaciones vistas en el dock", de: "Apps im Dock", fr: "Applis vues sur le dock", tw: "停駐列上出現過的應用程式", uk: "Програми на док-панелі"),
            t!("Что было на панели в последний раз: список исключений в настройках Liquid Glass", "What was on it last: the list of exceptions in the Liquid Glass settings", pt: "O que estava nele por último: a lista de exceções nas configurações do Liquid Glass", es: "Lo último que había: la lista de excepciones en los ajustes de Liquid Glass", de: "Was zuletzt darin war: die Ausnahmenliste in den Liquid-Glass-Einstellungen", fr: "Son dernier contenu : la liste d’exceptions des réglages Liquid Glass", tw: "上次停駐列的內容：供 Liquid Glass 設定的例外清單使用", uk: "Що було на ній востаннє: список винятків у налаштуваннях Liquid Glass"),
        ),
        "screenshots" => (
            t!("Снимки, открытые в редакторе", "Screenshots opened in the editor", pt: "Capturas abertas no editor", es: "Capturas abiertas en el editor", de: "Im Editor geöffnete Screenshots", fr: "Captures ouvertes dans l’éditeur", tw: "在編輯器中開啟的螢幕擷取畫面", uk: "Знімки, відкриті в редакторі"),
            t!("Временные картинки, если сохранение снимков в файл выключено", "Temporary pictures, made when saving screenshots to a file is off", pt: "Imagens temporárias, criadas quando salvar capturas em arquivo está desligado", es: "Imágenes temporales, creadas si no se guardan las capturas en un archivo", de: "Temporäre Bilder, wenn das Speichern von Screenshots als Datei aus ist", fr: "Images temporaires, créées si l’enregistrement des captures est désactivé", tw: "關閉將擷取畫面存成檔案時產生的暫存圖片", uk: "Тимчасові зображення, якщо збереження знімків у файл вимкнено"),
        ),
        "search" => (
            t!("Файлы, открытые из поиска", "Files opened from search", pt: "Arquivos abertos pela pesquisa", es: "Archivos abiertos desde la búsqueda", de: "Aus der Suche geöffnete Dateien", fr: "Fichiers ouverts depuis la recherche", tw: "從搜尋開啟的檔案", uk: "Файли, відкриті з пошуку"),
            t!("Последние 30 путей со временем: их показывает пустая строка поиска", "The last 30 paths with their times: shown while the search box is empty", pt: "Os últimos 30 caminhos com horário: aparecem com a caixa de pesquisa vazia", es: "Las últimas 30 rutas con su hora: aparecen con el cuadro de búsqueda vacío", de: "Die letzten 30 Pfade mit Zeit: zu sehen, solange das Suchfeld leer ist", fr: "Les 30 derniers chemins avec l’heure : affichés quand la recherche est vide", tw: "最近 30 個路徑與時間：搜尋方塊空白時顯示", uk: "Останні 30 шляхів із часом: їх показує порожній рядок пошуку"),
        ),
        "run" => (
            t!("Команды Win+R", "Win+R commands", pt: "Comandos do Win+R", es: "Comandos de Win+R", de: "Win+R-Befehle", fr: "Commandes Win+R", tw: "Win+R 命令", uk: "Команди Win+R"),
            t!("Команды, введённые в окне «Выполнить», целиком", "The commands typed into the Run box, in full", pt: "Os comandos digitados na caixa Executar, completos", es: "Los comandos escritos en Ejecutar, completos", de: "Die im Ausführen-Fenster eingegebenen Befehle, vollständig", fr: "Les commandes tapées dans Exécuter, en entier", tw: "在「執行」中輸入的完整命令", uk: "Команди, введені у вікні «Виконати», повністю"),
        ),
        "content" => (
            t!("Индекс текста в файлах", "Index of text inside files", pt: "Índice de texto dos arquivos", es: "Índice del texto de los archivos", de: "Index der Texte in Dateien", fr: "Index du texte des fichiers", tw: "檔案內文字的索引", uk: "Індекс тексту у файлах"),
            t!("Пути файлов, прочитанных поиском «text:», и отпечаток их букв (не сам текст)", "Paths of the files a \"text:\" search read and a fingerprint of their letters, not the text", pt: "Caminhos dos arquivos lidos por \"text:\" e uma impressão das letras, não o texto", es: "Rutas de los archivos leídos por «text:» y una huella de sus letras, no el texto", de: "Pfade der von „text:“ gelesenen Dateien und ein Abdruck der Buchstaben, nicht der Text", fr: "Chemins des fichiers lus par « text: » et une empreinte des lettres, pas le texte", tw: "「text:」搜尋讀過的檔案路徑與字母指紋，不含文字本身", uk: "Шляхи файлів, прочитаних пошуком «text:», і відбиток їхніх літер (не сам текст)"),
        ),
        "purge-backups" => (
            t!("Реестр удалённых программ", "Registry of removed programs", pt: "Registro de programas removidos", es: "Registro de programas quitados", de: "Registrierung entfernter Programme", fr: "Registre des programmes supprimés", tw: "已移除程式的登錄檔", uk: "Реєстр видалених програм"),
            t!("Копии записей реестра, которые удалила команда «Удалить полностью» в поиске: для отмены", "Copies of registry entries that search's full delete removed, to bring them back", pt: "Cópias de entradas do registro removidas pela exclusão completa, para restaurar", es: "Copias de entradas del registro quitadas por la eliminación completa, para restaurarlas", de: "Kopien der beim vollständigen Löschen entfernten Einträge, zum Wiederherstellen", fr: "Copies des entrées de registre retirées par la suppression complète, à restaurer", tw: "搜尋的完整刪除所移除的登錄項目備份，可供還原", uk: "Копії записів реєстру, які прибрало повне видалення в пошуку: для відновлення"),
        ),
        "folders" => (
            t!("Посещённые папки", "Visited folders", pt: "Pastas visitadas", es: "Carpetas visitadas", de: "Besuchte Ordner", fr: "Dossiers visités", tw: "造訪過的資料夾", uk: "Відвідані папки"),
            t!("Как часто открывают папку, и выбранные для неё вид и сортировка", "How often each folder is opened, and the view and sort order picked for it", pt: "Com que frequência cada pasta é aberta, e a exibição e ordem escolhidas para ela", es: "Con qué frecuencia se abre cada carpeta, y la vista y el orden elegidos para ella", de: "Wie oft jeder Ordner geöffnet wird, dazu gewählte Ansicht und Sortierung", fr: "La fréquence d’ouverture de chaque dossier, et l’affichage et le tri choisis", tw: "每個資料夾的開啟頻率，以及為其選擇的檢視與排序", uk: "Як часто відкривають папку, і вибрані для неї вигляд та сортування"),
        ),
        "file-tags" => (
            t!("Метки файлов", "File tags", pt: "Etiquetas de arquivos", es: "Etiquetas de archivos", de: "Datei-Tags", fr: "Étiquettes de fichiers", tw: "檔案標籤", uk: "Мітки файлів"),
            t!("Ваши метки и пути помеченных файлов. Метки, записанные в самих файлах, остаются", "Your tags and the paths of the tagged files. Tags kept inside the files themselves stay", pt: "Suas etiquetas e os caminhos dos arquivos. As etiquetas guardadas nos próprios arquivos permanecem", es: "Sus etiquetas y las rutas de los archivos. Las etiquetas guardadas en los propios archivos se conservan", de: "Ihre Tags und die Pfade der Dateien. In den Dateien selbst gespeicherte Tags bleiben", fr: "Vos étiquettes et les chemins des fichiers. Les étiquettes enregistrées dans les fichiers restent", tw: "您的標籤和檔案路徑。儲存在檔案本身的標籤會保留", uk: "Ваші мітки та шляхи позначених файлів. Мітки, записані в самих файлах, залишаються"),
        ),
        "archives" => (
            t!("Файлы, открытые из архивов", "Files opened from archives", pt: "Arquivos abertos de compactados", es: "Archivos abiertos desde comprimidos", de: "Aus Archiven geöffnete Dateien", fr: "Fichiers ouverts depuis des archives", tw: "從壓縮檔開啟的檔案", uk: "Файли, відкриті з архівів"),
            t!("Временные копии; папки, где файлы потом изменили, не удаляются", "Temporary copies; folders whose files were changed since are never deleted", pt: "Cópias temporárias; pastas com arquivos alterados depois nunca são excluídas", es: "Copias temporales; las carpetas con archivos modificados después no se eliminan", de: "Temporäre Kopien; Ordner mit danach geänderten Dateien werden nie gelöscht", fr: "Copies temporaires ; les dossiers aux fichiers modifiés depuis restent", tw: "暫存副本；之後有修改過檔案的資料夾不會被刪除", uk: "Тимчасові копії; папки, де файли потім змінили, не видаляються"),
        ),
        "icon-layouts" => (
            t!("Прежние расположения значков", "Earlier desktop icon layouts", pt: "Disposições anteriores dos ícones", es: "Disposiciones anteriores de iconos", de: "Frühere Symbolanordnungen", fr: "Anciennes dispositions des icônes", tw: "先前的桌面圖示配置", uk: "Попередні розташування значків"),
            t!("Автоматические копии с именами значков; сохранённые вручную остаются", "Automatic copies with the icons' names; layouts you saved yourself stay", pt: "Cópias automáticas com os nomes dos ícones; as salvas por você ficam", es: "Copias automáticas con los nombres de los iconos; las que guardaste se quedan", de: "Automatische Kopien mit den Symbolnamen; selbst gespeicherte bleiben", fr: "Copies automatiques avec les noms des icônes ; celles que vous avez enregistrées restent", tw: "含圖示名稱的自動備份；您自行儲存的配置會保留", uk: "Автоматичні копії з назвами значків; збережені вручну залишаються"),
        ),
        "window-layouts" => (
            t!("Расположения окон", "Window layouts", pt: "Disposições de janelas", es: "Disposiciones de ventanas", de: "Fensteranordnungen", fr: "Dispositions des fenêtres", tw: "視窗配置", uk: "Розташування вікон"),
            t!("Сохранённые вами расположения: программа, заголовок и место каждого окна", "Layouts you saved: each window's program, title and place", pt: "Disposições que você salvou: programa, título e lugar de cada janela", es: "Disposiciones guardadas: programa, título y lugar de cada ventana", de: "Gespeicherte Anordnungen: Programm, Titel und Platz jedes Fensters", fr: "Dispositions enregistrées : programme, titre et place de chaque fenêtre", tw: "您儲存的配置：每個視窗的程式、標題與位置", uk: "Збережені вами розташування: програма, заголовок і місце кожного вікна"),
        ),
        "tasks" => (
            t!("История нагрузки", "Load history", pt: "Histórico de carga", es: "Historial de carga", de: "Auslastungsverlauf", fr: "Historique de charge", tw: "負載記錄", uk: "Історія навантаження"),
            t!("Диспетчер задач: раз в минуту нагрузка и самая занятая программа, 7 суток", "Task Manager: once a minute the load and the busiest program, for 7 days", pt: "Gerenciador de Tarefas: a cada minuto, a carga e o programa mais ativo, por 7 dias", es: "Administrador de tareas: cada minuto, la carga y el programa más activo, 7 días", de: "Task-Manager: jede Minute die Last und das aktivste Programm, 7 Tage lang", fr: "Gestionnaire des tâches : chaque minute, la charge et le programme le plus actif, 7 jours", tw: "工作管理員：每分鐘記錄負載與最忙碌的程式，保留 7 天", uk: "Диспетчер завдань: щохвилини навантаження та найактивніша програма, 7 діб"),
        ),
        "notifications" => (
            t!("Уведомления WinRust", "WinRust notifications", pt: "Notificações do WinRust", es: "Notificaciones de WinRust", de: "WinRust-Benachrichtigungen", fr: "Notifications WinRust", tw: "WinRust 通知", uk: "Сповіщення WinRust"),
            t!("Время, заголовок и текст каждого уведомления, последние 1000", "The time, title and text of each notification, the last 1000", pt: "Hora, título e texto de cada notificação, as últimas 1000", es: "Hora, título y texto de cada notificación, las últimas 1000", de: "Zeit, Titel und Text jeder Benachrichtigung, die letzten 1000", fr: "L’heure, le titre et le texte de chaque notification, les 1000 dernières", tw: "每則通知的時間、標題與內容，保留最近 1000 則", uk: "Час, заголовок і текст кожного сповіщення, останні 1000"),
        ),
        "notepad" => (
            t!("Вкладки Блокнота", "Notepad's tabs", pt: "Abas do Bloco de Notas", es: "Pestañas del Bloc de notas", de: "Tabs des Editors", fr: "Onglets du Bloc-notes", tw: "記事本分頁", uk: "Вкладки Блокнота"),
            t!("Открытые вкладки, в том числе текст, который не сохраняли ни в один файл", "The open tabs, with text that may not be saved in any file", pt: "As abas abertas, com texto que talvez não esteja salvo em nenhum arquivo", es: "Las pestañas abiertas, con texto que quizá no esté guardado en ningún archivo", de: "Die offenen Tabs, auch mit Text, der in keiner Datei gespeichert ist", fr: "Les onglets ouverts, avec du texte parfois enregistré dans aucun fichier", tw: "開啟的分頁，可能含有未存成檔案的文字", uk: "Відкриті вкладки, зокрема текст, який не збережено в жодному файлі"),
        ),
        "notes-unsaved" => (
            t!("Несохранённые заметки", "Unsaved notes", ja: "保存されていないノート", pt: "Notas não salvas", zh: "未保存的笔记", es: "Notas sin guardar", de: "Nicht gespeicherte Notizen", fr: "Notes non enregistrées", tr: "Kaydedilmemiş notlar", tw: "未儲存的筆記", uk: "Незбережені нотатки", ko: "저장하지 않은 노트"),
            t!("Текст, который не был сохранён, когда редактор Markdown закрылся не сам; при следующем открытии он предлагается", "Text that was not saved when the Markdown editor ended unexpectedly; it is offered the next time", ja: "Markdown エディターが予期せず終了したときに保存されていなかったテキスト。次回開くときに復元できます", pt: "Texto não salvo quando o editor Markdown fechou de forma inesperada; ele é oferecido na próxima vez", zh: "Markdown 编辑器意外结束时尚未保存的文本；下次打开时会提示恢复", es: "Texto sin guardar cuando el editor de Markdown se cerró de forma inesperada; se ofrece la próxima vez", de: "Text, der nicht gespeichert war, als der Markdown-Editor unerwartet endete; er wird beim nächsten Mal angeboten", fr: "Texte non enregistré quand l’éditeur Markdown s’est arrêté de façon inattendue ; il est proposé la fois suivante", tr: "Markdown düzenleyicisi beklenmedik şekilde kapandığında kaydedilmemiş metin; bir sonraki açılışta önerilir", tw: "Markdown 編輯器意外結束時尚未儲存的文字；下次開啟時會提示還原", uk: "Текст, який не було збережено, коли редактор Markdown закрився несподівано; наступного разу його буде запропоновано", ko: "Markdown 편집기가 예기치 않게 종료되었을 때 저장되지 않은 텍스트이며, 다음에 열 때 복원할 수 있습니다"),
        ),
        "colors" => (
            t!("Цвета пипетки", "Colours of the colour picker", pt: "Cores do seletor de cores", es: "Colores del selector de color", de: "Farben der Farbpipette", fr: "Couleurs de la pipette", tw: "色彩選擇器的色彩", uk: "Кольори піпетки"),
            t!("Последние 30 цветов, взятых с экрана или скопированных", "The last 30 colours picked from the screen or copied", pt: "As últimas 30 cores capturadas da tela ou copiadas", es: "Los últimos 30 colores capturados de la pantalla o copiados", de: "Die letzten 30 vom Bildschirm aufgenommenen oder kopierten Farben", fr: "Les 30 dernières couleurs prélevées à l’écran ou copiées", tw: "最近 30 個從螢幕取得或複製的色彩", uk: "Останні 30 кольорів, узятих з екрана або скопійованих"),
        ),
        "disk-sizes" => (
            t!("Размеры папок", "Folder sizes", pt: "Tamanhos das pastas", es: "Tamaños de las carpetas", de: "Ordnergrößen", fr: "Tailles des dossiers", tw: "資料夾大小", uk: "Розміри папок"),
            t!("WinRust Disk: имена и размеры папок от 10 МБ, раз в день при чтении диска, до 5 недель. По ним видно, что выросло", "WinRust Disk: names and sizes of folders of 10 MB and more, once a day when a drive is scanned, for 5 weeks. They show what grew", pt: "WinRust Disk: nomes e tamanhos das pastas de 10 MB ou mais, uma vez por dia ao examinar uma unidade, por 5 semanas. Mostram o que cresceu", es: "WinRust Disk: nombres y tamaños de las carpetas de 10 MB o más, una vez al día al analizar una unidad, durante 5 semanas. Muestran qué creció", de: "WinRust Disk: Namen und Größen der Ordner ab 10 MB, einmal am Tag beim Einlesen eines Laufwerks, 5 Wochen lang. Sie zeigen, was gewachsen ist", fr: "WinRust Disk : noms et tailles des dossiers de 10 Mo et plus, une fois par jour lors de l’analyse d’un lecteur, pendant 5 semaines. Ils montrent ce qui a grossi", tw: "WinRust Disk：10 MB 以上資料夾的名稱與大小，每天掃描磁碟機時記錄一次，保留 5 週，用來顯示哪些資料夾變大了", uk: "WinRust Disk: назви та розміри папок від 10 МБ, раз на день під час читання диска, до 5 тижнів. За ними видно, що виросло"),
        ),
        "regedit-backups" => (
            t!("Копии редактора реестра", "Registry Editor backups", pt: "Backups do Editor do Registro", es: "Copias del Editor del Registro", de: "Sicherungen des Registrierungs-Editors", fr: "Sauvegardes de l’Éditeur du Registre", tw: "登錄編輯程式備份", uk: "Копії редактора реєстру"),
            t!("Разделы реестра в том виде, в каком они были до удаления в редакторе", "Registry keys as they were before something in them was deleted", pt: "Chaves do registro como eram antes de algo nelas ser excluído", es: "Claves del registro como eran antes de eliminar algo en ellas", de: "Registrierungsschlüssel, wie sie vor dem Löschen darin waren", fr: "Clés de registre telles qu’avant une suppression", tw: "刪除內容之前的登錄機碼", uk: "Розділи реєстру такими, якими вони були до видалення в редакторі"),
        ),
        "uninstaller-backup" => (
            t!("Копии удаления программ", "App uninstaller backups", pt: "Backups do desinstalador", es: "Copias del desinstalador", de: "Sicherungen des Deinstallationsprogramms", fr: "Sauvegardes du désinstalleur", tw: "解除安裝程式備份", uk: "Копії видалення програм"),
            t!("Разделы реестра и задания, оставшиеся от программ, в том виде, в каком они были до удаления", "Registry keys and tasks that programs left behind, as they were before you removed them", pt: "Chaves do registro e tarefas deixadas por programas, como eram antes de você removê-las", es: "Claves del registro y tareas que dejaron los programas, como eran antes de quitarlas", de: "Von Programmen zurückgelassene Registrierungsschlüssel und Aufgaben, wie sie vor dem Entfernen waren", fr: "Clés de registre et tâches laissées par des programmes, telles qu’avant leur suppression", tw: "程式遺留的登錄機碼與工作，在您移除之前的內容", uk: "Розділи реєстру та завдання, що лишилися від програм, такими, якими вони були до видалення"),
        ),
        "settings-backup" => (
            t!("Настройки до восстановления", "Settings before a restore", pt: "Configurações antes de uma restauração", es: "Configuración antes de restaurar", de: "Einstellungen vor einer Wiederherstellung", fr: "Paramètres avant une restauration", tw: "還原前的設定", uk: "Налаштування до відновлення"),
            t!("Все настройки WinRust, напоминания и закреплённое, какими они были перед восстановлением: для отмены", "All WinRust settings, reminders and pins as they were before a restore, to undo it", pt: "Todas as configurações, lembretes e itens fixados como eram antes de uma restauração, para desfazê-la", es: "Toda la configuración, los recordatorios y lo anclado como eran antes de restaurar, para deshacerlo", de: "Alle Einstellungen, Erinnerungen und angehefteten Elemente wie vor einer Wiederherstellung, zum Rückgängigmachen", fr: "Tous les paramètres, rappels et épingles tels qu’avant une restauration, pour l’annuler", tw: "還原前的所有 WinRust 設定、提醒與釘選項目，供復原使用", uk: "Усі налаштування WinRust, нагадування й закріплене, якими вони були перед відновленням: для скасування"),
        ),
        "drive-health" => (
            t!("Прошлые показания дисков", "Last drive readings", pt: "Últimas leituras dos discos", es: "Últimas lecturas de los discos", de: "Letzte Laufwerkswerte", fr: "Derniers relevés des disques", tw: "上次的磁碟讀數", uk: "Останні показники дисків"),
            t!("Счётчики ошибок и износ по дискам (вместо серийного номера — хеш), чтобы предупредить, когда станет хуже", "Error counts and wear per drive (a hash instead of the serial number), to warn when one gets worse", pt: "Erros e desgaste por disco (um hash no lugar do número de série), para avisar se piorar", es: "Errores y desgaste por disco (un hash en vez del número de serie), para avisar si empeora", de: "Fehlerzähler und Abnutzung je Laufwerk (Hash statt Seriennummer), um bei Verschlechterung zu warnen", fr: "Erreurs et usure par disque (une empreinte au lieu du numéro de série), pour alerter en cas de dégradation", tw: "各磁碟的錯誤計數與耗損（以雜湊取代序號），用於在惡化時警告", uk: "Лічильники помилок і знос дисків (замість серійного номера — хеш), щоб попередити про погіршення"),
        ),
        "startup-seen" => (
            t!("Что было в автозагрузке", "What was in startup", pt: "O que estava na inicialização", es: "Lo que había en el inicio", de: "Was im Autostart war", fr: "Ce qu’il y avait au démarrage", tw: "啟動項目記錄", uk: "Що було в автозавантаженні"),
            t!("Имена записей и программ, чтобы замечать новые", "Names of the entries and programs, to notice new ones", pt: "Nomes das entradas e programas, para notar as novas", es: "Nombres de las entradas y programas, para detectar las nuevas", de: "Namen der Einträge und Programme, um neue zu bemerken", fr: "Noms des entrées et programmes, pour repérer les nouvelles", tw: "項目與程式名稱，用來發現新項目", uk: "Назви записів і програм, щоб помічати нові"),
        ),
        "network-usage" => (
            t!("Расход трафика", "Data use", ja: "データ使用量", pt: "Uso de dados", zh: "流量使用", es: "Uso de datos", de: "Datenverbrauch", fr: "Données utilisées", tw: "資料用量", uk: "Використання трафіку"),
            t!("Пути программ и сколько они передали по дням, за 13 месяцев", "Paths of programs and how much they moved each day, for 13 months", pt: "Caminhos dos programas e quanto transferiram por dia, por 13 meses", es: "Rutas de los programas y cuánto transfirieron cada día, durante 13 meses", de: "Pfade der Programme und wie viel sie pro Tag übertragen haben, 13 Monate lang", fr: "Chemins des programmes et volume transféré chaque jour, sur 13 mois", tw: "程式路徑與每日傳輸量，保存 13 個月", uk: "Шляхи програм і скільки вони передали за день, за 13 місяців"),
        ),
        "network-seen" => (
            t!("Программы, выходившие в сеть", "Programs that went online", ja: "ネットワークに接続したプログラム", pt: "Programas que acessaram a internet", zh: "联网过的程序", es: "Programas que se conectaron", de: "Programme, die online waren", fr: "Programmes connectés à Internet", tw: "連過網路的程式", uk: "Програми, що виходили в мережу"),
            t!("Пути программ, чтобы сообщать только о новых; пока выключено, уведомлений нет", "Their paths, to tell only about new ones; while this is off there are no notes", pt: "Os caminhos deles, para avisar só sobre novos; desligado, não há avisos", es: "Sus rutas, para avisar solo de los nuevos; si está desactivado no hay avisos", de: "Ihre Pfade, um nur neue zu melden; ist dies aus, gibt es keine Hinweise", fr: "Leurs chemins, pour ne signaler que les nouveaux ; désactivé, aucun avis", tw: "程式路徑，只通知新的程式；關閉時不會通知", uk: "Їхні шляхи, щоб повідомляти лише про нові; коли вимкнено, сповіщень немає"),
        ),
        "network-speed" => (
            t!("Результаты проверки скорости", "Speed test results", pt: "Resultados do teste de velocidade", es: "Resultados de la prueba de velocidad", de: "Ergebnisse der Geschwindigkeitstests", fr: "Résultats des tests de débit", tw: "網路速度測試結果", uk: "Результати перевірки швидкості"),
            t!("Последние 50 проверок: время, скорости, пинг и название сетевой карты (не IP-адрес)", "The last 50 tests: time, speeds, ping and the network card's name (not the IP address)", pt: "Os últimos 50 testes: hora, velocidades, ping e o nome da placa de rede (não o endereço IP)", es: "Las últimas 50 pruebas: hora, velocidades, ping y nombre de la tarjeta de red (no la dirección IP)", de: "Die letzten 50 Tests: Zeit, Geschwindigkeiten, Ping und Name der Netzwerkkarte (nicht die IP-Adresse)", fr: "Les 50 derniers tests : heure, débits, ping et nom de la carte réseau (pas l’adresse IP)", tw: "最近 50 次測試：時間、速度、延遲與網路卡名稱（不含 IP 位址）", uk: "Останні 50 перевірок: час, швидкості, пінг і назва мережевої карти (не IP-адреса)"),
        ),
        "startup-backups" => (
            t!("Копии удалённых записей автозагрузки", "Copies of deleted startup entries", pt: "Cópias de entradas de inicialização excluídas", es: "Copias de entradas de inicio eliminadas", de: "Kopien gelöschter Autostart-Einträge", fr: "Copies des entrées de démarrage supprimées", tw: "已刪除啟動項目的複本", uk: "Копії видалених записів автозавантаження"),
            t!("Файлы, по которым удалённую запись можно вернуть", "Files that bring a deleted entry back", pt: "Arquivos que trazem de volta uma entrada excluída", es: "Archivos para recuperar una entrada eliminada", de: "Dateien, mit denen sich ein gelöschter Eintrag zurückholen lässt", fr: "Fichiers permettant de rétablir une entrée supprimée", tw: "可用來還原已刪除項目的檔案", uk: "Файли, якими можна повернути видалений запис"),
        ),
        "mods-data" => (
            t!("Данные модов", "Data of mods", pt: "Dados dos mods", es: "Datos de los mods", de: "Daten der Mods", fr: "Données des mods", tw: "模組資料", uk: "Дані модів"),
            t!("То, что моды записали для себя: заметки, списки, счётчики", "What mods saved for themselves: notes, lists, counters", pt: "O que os mods salvaram para si: notas, listas, contadores", es: "Lo que los mods guardaron para sí: notas, listas, contadores", de: "Was Mods für sich gespeichert haben: Notizen, Listen, Zähler", fr: "Ce que les mods ont enregistré : notes, listes, compteurs", tw: "模組自行儲存的內容：筆記、清單、計數", uk: "Те, що моди записали для себе: нотатки, списки, лічильники"),
        ),
        "mod-logs" => (
            t!("Журналы модов", "Logs of mods", pt: "Registros dos mods", es: "Registros de los mods", de: "Protokolle der Mods", fr: "Journaux des mods", tw: "模組記錄檔", uk: "Журнали модів"),
            t!("Ошибки модов и то, что они выводят сами", "Errors of mods and what they print themselves", pt: "Erros dos mods e o que eles mesmos escrevem", es: "Errores de los mods y lo que ellos mismos escriben", de: "Fehler der Mods und was sie selbst ausgeben", fr: "Les erreurs des mods et ce qu’ils écrivent eux-mêmes", tw: "模組的錯誤與其自行輸出的內容", uk: "Помилки модів і те, що вони виводять самі"),
        ),
        "crash" => (
            t!("Отчёты о сбоях", "Crash reports", pt: "Relatórios de falhas", es: "Informes de fallos", de: "Absturzberichte", fr: "Rapports de plantage", tw: "當機報告", uk: "Звіти про збої"),
            t!("Место в коде, где программа упала; никуда не отправляются", "Where in its code a program crashed; never sent anywhere", pt: "Onde no código o programa falhou; nunca são enviados", es: "En qué parte del código falló un programa; nunca se envían", de: "Wo im Code ein Programm abgestürzt ist; werden nie gesendet", fr: "L’endroit du code où un programme a planté ; jamais envoyés", tw: "程式當機時的程式碼位置；絕不會傳送", uk: "Місце в коді, де програма впала; нікуди не надсилаються"),
        ),
        "logs" => (
            t!("Журналы оболочки и панели", "Logs of the shell and the bar", pt: "Registros do shell e da barra", es: "Registros del shell y de la barra", de: "Protokolle von Shell und Leiste", fr: "Journaux du shell et de la barre", tw: "殼層與工作列記錄檔", uk: "Журнали оболонки та панелі"),
            t!("Что запускала оболочка при входе и какие программы закреплены", "What the shell started at sign-in, and which programs are pinned", pt: "O que o shell iniciou ao entrar e quais programas estão fixados", es: "Lo que el shell inició al entrar y qué programas están anclados", de: "Was die Shell beim Anmelden gestartet hat und was angeheftet ist", fr: "Ce que le shell a lancé à la connexion et les programmes épinglés", tw: "登入時殼層啟動了什麼，以及釘選了哪些程式", uk: "Що запускала оболонка під час входу та які програми закріплено"),
        ),
        "clean-log" => (
            t!("Список последней очистки диска", "List of the last disk cleanup", pt: "Lista da última limpeza de disco", es: "Lista de la última limpieza de disco", de: "Liste der letzten Datenträgerbereinigung", fr: "Liste du dernier nettoyage de disque", tw: "上次磁碟清理的清單", uk: "Список останнього очищення диска"),
            t!("Пути и размеры того, что удалил rs-du", "Paths and sizes of what rs-du deleted", pt: "Caminhos e tamanhos do que o rs-du excluiu", es: "Rutas y tamaños de lo que eliminó rs-du", de: "Pfade und Größen dessen, was rs-du gelöscht hat", fr: "Chemins et tailles de ce que rs-du a supprimé", tw: "rs-du 刪除項目的路徑與大小", uk: "Шляхи та розміри того, що видалив rs-du"),
        ),
        _ => ("", ""),
    }
}
