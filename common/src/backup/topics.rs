//! What the user ticks: settings that belong together under one name.
use crate::t;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    /// Ticked in the preview.
    Setting,
    /// Names programs, folders or addresses that WinRust would start, open or write to. A file from the internet could name
    /// anything, so it is never ticked by itself and the names are shown before it is.
    Runs,
    /// What the user wrote or marked: in the file only when asked for, and not ticked by itself.
    Personal,
    /// Both of the above.
    PersonalRuns,
}

impl Class {
    pub fn personal(self) -> bool {
        matches!(self, Class::Personal | Class::PersonalRuns)
    }
    /// The names in it are confirmed one by one.
    pub fn runs(self) -> bool {
        matches!(self, Class::Runs | Class::PersonalRuns)
    }
}

#[derive(Debug)]
pub struct Topic {
    pub id: &'static str,
    pub class: Class,
}

const fn t(id: &'static str, class: Class) -> Topic {
    Topic { id, class }
}

/// In the order the page shows them.
pub const TOPICS: &[Topic] = &[
    t("look", Class::Setting), t("language", Class::Setting), t("glass", Class::Setting),
    t("bar", Class::Setting), t("buttons", Class::Setting), t("tray", Class::Setting), t("start", Class::Setting),
    t("island", Class::Setting), t("alttab", Class::Setting), t("screens", Class::Setting), t("dim", Class::Setting),
    t("shot", Class::Setting), t("shortcuts", Class::Setting), t("night", Class::Setting),
    t("explorer", Class::Setting), t("desktop", Class::Setting), t("search", Class::Setting), t("tasks", Class::Setting),
    t("notepad", Class::Setting), t("color", Class::Setting), t("pdf", Class::Setting), t("notes", Class::Setting), t("video", Class::Setting), t("convert", Class::Setting), t("awake", Class::Setting), t("windows", Class::Setting), t("privacy", Class::Setting),
    t("start-program", Class::Runs), t("start-pins", Class::Runs), t("share", Class::Runs), t("folder-program", Class::Runs),
    t("quick-access", Class::Runs), t("shot-folder", Class::Runs), t("video-file", Class::Runs),
    t("reminders", Class::Personal), t("days", Class::Personal), t("calendars", Class::PersonalRuns), t("search-pins", Class::PersonalRuns),
];

pub(super) fn topic(id: &str) -> Option<&'static Topic> {
    TOPICS.iter().find(|t| t.id == id)
}

impl Topic {
    pub fn name(&self) -> &'static str {
        match self.id {
            "look" => t!("Вид программ WinRust: стиль, цвета, шрифт, углы", "Look of WinRust: style, colours, font, corners", pt: "Aparência do WinRust: estilo, cores, fonte, cantos", es: "Aspecto de WinRust: estilo, colores, fuente, esquinas", de: "Aussehen von WinRust: Stil, Farben, Schrift, Ecken", fr: "Apparence de WinRust : style, couleurs, police, coins", tw: "WinRust 外觀：樣式、色彩、字型、邊角", uk: "Вигляд програм WinRust: стиль, кольори, шрифт, кути"),
            "language" => t!("Язык", "Language", pt: "Idioma", es: "Idioma", de: "Sprache", fr: "Langue", tw: "語言", uk: "Мова"),
            "glass" => t!("Жидкое стекло и док", "Liquid Glass and the dock", pt: "Liquid Glass e o dock", es: "Liquid Glass y el dock", de: "Liquid Glass und Dock", fr: "Liquid Glass et le dock", tw: "Liquid Glass 與 Dock", uk: "Рідке скло та док"),
            "bar" => t!("Панель задач: место, размер, поведение", "Bar: place, size, behaviour", pt: "Barra: posição, tamanho, comportamento", es: "Barra: posición, tamaño, comportamiento", de: "Leiste: Position, Größe, Verhalten", fr: "Barre : position, taille, comportement", tw: "工作列：位置、大小、行為", uk: "Панель завдань: місце, розмір, поведінка"),
            "buttons" => t!("Панель задач: кнопки и меню", "Bar: buttons and menu", pt: "Barra: botões e menu", es: "Barra: botones y menú", de: "Leiste: Schaltflächen und Menü", fr: "Barre : boutons et menu", tw: "工作列：按鈕與選單", uk: "Панель завдань: кнопки та меню"),
            "tray" => t!("Панель задач: трей, часы, быстрые кнопки", "Bar: tray, clock, quick buttons", pt: "Barra: bandeja, relógio, botões rápidos", es: "Barra: bandeja, reloj, botones rápidos", de: "Leiste: Infobereich, Uhr, Schnelltasten", fr: "Barre : zone de notification, horloge, boutons rapides", tw: "工作列：系統匣、時鐘、快速按鈕", uk: "Панель завдань: трей, годинник, швидкі кнопки"),
            "start" => t!("Меню «Пуск»", "Start menu", pt: "Menu Iniciar", es: "Menú Inicio", de: "Startmenü", fr: "Menu Démarrer", tw: "開始功能表", uk: "Меню «Пуск»"),
            "island" => t!("Динамический остров", "Dynamic Island", pt: "Ilha dinâmica", es: "Isla dinámica", de: "Dynamic Island", fr: "Dynamic Island", tw: "動態島", uk: "Динамічний острів"),
            "alttab" => "Alt+Tab",
            "screens" => t!("Панели на других экранах", "Bars on other displays", pt: "Barras em outras telas", es: "Barras en otras pantallas", de: "Leisten auf anderen Bildschirmen", fr: "Barres sur les autres écrans", tw: "其他顯示器上的工作列", uk: "Панелі на інших екранах"),
            "dim" => t!("Затемнение экрана без дела", "Dimming the idle screen", pt: "Escurecer a tela ociosa", es: "Atenuar la pantalla inactiva", de: "Abdunkeln bei Untätigkeit", fr: "Assombrir l’écran inactif", tw: "閒置時調暗螢幕", uk: "Затемнення екрана без діла"),
            "shot" => t!("Снимки и запись экрана", "Screenshots and recording", pt: "Capturas e gravação de tela", es: "Capturas y grabación de pantalla", de: "Screenshots und Aufnahme", fr: "Captures et enregistrement d’écran", tw: "螢幕擷取與錄影", uk: "Знімки та запис екрана"),
            "shortcuts" => t!("Сочетания клавиш", "Keyboard shortcuts", pt: "Atalhos de teclado", es: "Atajos de teclado", de: "Tastenkombinationen", fr: "Raccourcis clavier", tw: "鍵盤快速鍵", uk: "Сполучення клавіш"),
            "night" => t!("Ночной свет: теплота и расписание", "Night light: warmth and schedule", pt: "Luz noturna: calor e horário", es: "Luz nocturna: calidez y horario", de: "Nachtmodus: Wärme und Zeitplan", fr: "Éclairage nocturne : chaleur et horaire", tw: "夜間光線：色溫與排程", uk: "Нічне світло: теплота й розклад"),
            "explorer" => t!("Проводник", "File Explorer", pt: "Explorador de Arquivos", es: "Explorador de archivos", de: "Explorer", fr: "Explorateur de fichiers", tw: "檔案總管", uk: "Провідник"),
            "desktop" => t!("Рабочий стол и разное", "Desktop and other choices", pt: "Área de trabalho e outras opções", es: "Escritorio y otras opciones", de: "Desktop und Sonstiges", fr: "Bureau et autres choix", tw: "桌面與其他選項", uk: "Робочий стіл та інше"),
            "search" => t!("Поиск: исключённые папки", "Search: folders left out", pt: "Pesquisa: pastas excluídas", es: "Búsqueda: carpetas excluidas", de: "Suche: ausgeschlossene Ordner", fr: "Recherche : dossiers exclus", tw: "搜尋：排除的資料夾", uk: "Пошук: виключені папки"),
            "tasks" => t!("Диспетчер задач и его правила", "Task Manager and its rules", pt: "Gerenciador de Tarefas e suas regras", es: "Administrador de tareas y sus reglas", de: "Task-Manager und seine Regeln", fr: "Gestionnaire des tâches et ses règles", tw: "工作管理員及其規則", uk: "Диспетчер завдань і його правила"),
            "notepad" => t!("Блокнот: перенос строк, номера, подсветка", "Notepad: word wrap, line numbers, colours", pt: "Bloco de Notas: quebra de linha, números, cores", es: "Bloc de notas: ajuste de línea, números, colores", de: "Editor: Zeilenumbruch, Zeilennummern, Farben", fr: "Bloc-notes : retour à la ligne, numéros, couleurs", tw: "記事本：自動換行、行號、色彩", uk: "Блокнот: перенесення рядків, номери, підсвічування", ja: "メモ帳: 折り返し、行番号、色分け", zh: "记事本：自动换行、行号、颜色", tr: "Not Defteri: sözcük kaydırma, satır numaraları, renkler", ko: "메모장: 줄 바꿈, 줄 번호, 색"),
            "color" => t!("Пипетка: формат и последние цвета", "Colour picker: format and recent colours", pt: "Seletor de cores: formato e cores recentes", es: "Selector de color: formato y colores recientes", de: "Farbpipette: Format und letzte Farben", fr: "Pipette : format et couleurs récentes", tw: "色彩選擇器：格式與最近的色彩", uk: "Піпетка: формат та останні кольори"),
            "notes" => t!("Заметки: вид окна", "Notes: view", pt: "Notas: exibição", es: "Notas: vista", de: "Notizen: Ansicht", fr: "Notes : affichage", tr: "Notlar: görünüm", tw: "筆記：檢視", uk: "Нотатки: вигляд", ja: "ノート: 表示", zh: "笔记：视图", ko: "노트: 보기"),
            "pdf" => t!("PDF: вид и сканирование", "PDF: view and scanning", pt: "PDF: exibição e digitalização", es: "PDF: vista y escaneo", de: "PDF: Ansicht und Scannen", fr: "PDF : affichage et numérisation", tw: "PDF：檢視與掃描", uk: "PDF: вигляд і сканування"),
            "convert" => t!("Конвертер: свои наборы", "Converter: your own ready choices", ja: "コンバーター: 自分の設定", pt: "Conversor: suas próprias escolhas", zh: "格式转换器：自己的方案", es: "Conversor: sus propias opciones", de: "Konverter: eigene Einstellungen", fr: "Convertisseur : vos propres choix", tr: "Dönüştürücü: kendi seçenekleriniz", tw: "格式轉換器：自己的方案", ko: "변환기: 내 설정", uk: "Конвертер: власні набори"),
            "awake" => t!("Не засыпать: последний выбор", "Keep awake: the last choices", pt: "Manter acordado: últimas escolhas", es: "Mantener activo: últimas opciones", de: "Wach bleiben: letzte Auswahl", fr: "Rester éveillé : derniers choix", tw: "保持喚醒：上次的選擇", uk: "Не засинати: останній вибір"),
            "windows" => t!("Управление окнами: два флажка", "Window tools: the two check boxes", pt: "Ferramentas de janela: as duas opções", es: "Herramientas de ventana: las dos casillas", de: "Fensterwerkzeuge: die zwei Häkchen", fr: "Outils de fenêtres : les deux cases", tw: "視窗工具：兩個核取方塊", uk: "Керування вікнами: два прапорці"),
            "video" => t!("Видеообои: громкость, скорость, вид", "Video wallpaper: volume, speed, fit", pt: "Papel de parede em vídeo: volume, velocidade, ajuste", es: "Fondo de vídeo: volumen, velocidad, ajuste", de: "Video-Hintergrund: Lautstärke, Tempo, Anpassung", fr: "Fond vidéo : volume, vitesse, cadrage", tw: "影片桌布：音量、速度、填滿方式", uk: "Відеошпалери: гучність, швидкість, вигляд"),
            "privacy" => t!("Что WinRust запоминает на этом ПК", "What WinRust remembers on this PC", pt: "O que o WinRust guarda neste PC", es: "Lo que WinRust recuerda en este PC", de: "Was sich WinRust auf diesem PC merkt", fr: "Ce que WinRust mémorise sur ce PC", tw: "WinRust 在這台電腦上記住的內容", uk: "Що WinRust запам'ятовує на цьому ПК"),
            "start-program" => t!("Программа вместо «Пуска»", "Program opened instead of Start", pt: "Programa aberto no lugar do Iniciar", es: "Programa que se abre en lugar de Inicio", de: "Programm anstelle von Start", fr: "Programme ouvert à la place de Démarrer", tw: "取代開始功能表的程式", uk: "Програма замість «Пуску»"),
            "start-pins" => t!("Закреплено в «Пуске»", "Pinned to Start", pt: "Fixados no Iniciar", es: "Anclado a Inicio", de: "An Start angeheftet", fr: "Épinglé au menu Démarrer", tw: "釘選到開始功能表的項目", uk: "Закріплено в «Пуску»"),
            "share" => t!("Программы в меню «Поделиться»", "Programs in the Share menu", pt: "Programas no menu Compartilhar", es: "Programas del menú Compartir", de: "Programme im Menü „Teilen“", fr: "Programmes du menu Partager", tw: "「分享」選單中的程式", uk: "Програми в меню «Поділитися»"),
            "folder-program" => t!("Программа, открывающая папки", "Program that opens folders", pt: "Programa que abre as pastas", es: "Programa que abre las carpetas", de: "Programm zum Öffnen von Ordnern", fr: "Programme qui ouvre les dossiers", tw: "開啟資料夾的程式", uk: "Програма, що відкриває папки"),
            "quick-access" => t!("Быстрый доступ в Проводнике", "Quick access in File Explorer", pt: "Acesso rápido no Explorador", es: "Acceso rápido del Explorador", de: "Schnellzugriff im Explorer", fr: "Accès rapide de l’Explorateur", tw: "檔案總管的快速存取", uk: "Швидкий доступ у Провіднику"),
            "shot-folder" => t!("Папка для снимков экрана", "Folder for screenshots", pt: "Pasta das capturas de tela", es: "Carpeta de las capturas", de: "Ordner für Screenshots", fr: "Dossier des captures", tw: "螢幕擷取畫面的資料夾", uk: "Папка для знімків екрана"),
            "video-file" => t!("Файл видеообоев", "Video wallpaper file", pt: "Arquivo do papel de parede em vídeo", es: "Archivo del fondo de vídeo", de: "Datei des Video-Hintergrunds", fr: "Fichier du fond vidéo", tw: "影片桌布檔案", uk: "Файл відеошпалер"),
            "reminders" => t!("Напоминания", "Reminders", pt: "Lembretes", es: "Recordatorios", de: "Erinnerungen", fr: "Rappels", tw: "提醒", uk: "Нагадування"),
            "days" => t!("Свои выходные и праздники в календаре", "Your days off and holidays in the calendar", pt: "Suas folgas e feriados no calendário", es: "Tus días libres y festivos del calendario", de: "Eigene freie Tage und Feiertage im Kalender", fr: "Vos jours de repos et fêtes du calendrier", tw: "行事曆中您的休假日與節日", uk: "Свої вихідні та свята в календарі"),
            "calendars" => t!("Подключённые календари (.ics)", "Calendars added (.ics)", pt: "Calendários adicionados (.ics)", es: "Calendarios añadidos (.ics)", de: "Hinzugefügte Kalender (.ics)", fr: "Calendriers ajoutés (.ics)", tw: "已加入的行事曆（.ics）", uk: "Підключені календарі (.ics)"),
            "search-pins" => t!("Закреплено в поиске", "Pinned in search", pt: "Fixados na pesquisa", es: "Anclado en la búsqueda", de: "In der Suche angeheftet", fr: "Épinglé dans la recherche", tw: "釘選在搜尋中的項目", uk: "Закріплено в пошуку"),
            _ => "",
        }
    }
}
