//! Tool and action catalog, default bindings, table parsing/formatting, and conflict checks.
use super::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, Shortcut, sc};
use crate::t;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Search,
    Topbar,
    Explorer,
    TaskMgr,
    PhotoView,
    WizTree,
    Color,
    Windows,
}

pub const TOOLS: [Tool; 8] = [Tool::Search, Tool::Topbar, Tool::Explorer, Tool::TaskMgr, Tool::PhotoView, Tool::WizTree, Tool::Color, Tool::Windows];

pub(crate) fn program_file(rel: &str) -> PathBuf {
    PathBuf::from(crate::launch::program_files_dir()).join(rel)
}

pub(crate) fn pf(rel: &str) -> bool {
    program_file(rel).is_file()
}

fn user_bin(exe: &str) -> bool {
    std::env::var_os("LOCALAPPDATA").is_some_and(|p| PathBuf::from(p).join(r"plugin-launcher\bin").join(exe).is_file())
}

impl Tool {
    pub fn id(self) -> &'static str {
        match self {
            Tool::Search => "rust-search",
            Tool::Topbar => "topbar",
            Tool::Explorer => "rust-explorer",
            Tool::TaskMgr => "rtaskmgr-win32",
            Tool::PhotoView => "photoview",
            Tool::WizTree => "wiztree",
            Tool::Color => "rust-color",
            Tool::Windows => "wintools-windows",
        }
    }
    pub fn from_id(s: &str) -> Option<Tool> {
        TOOLS.into_iter().find(|t| t.id().eq_ignore_ascii_case(s.trim()))
    }
    pub fn name(self) -> &'static str {
        match self {
            Tool::Search => t!("Поиск (rust-search)", "Search (rust-search)", ja: "検索 (rust-search)", pt: "Pesquisa (rust-search)", zh: "文件搜索 (rust-search)", es: "Búsqueda (rust-search)", tw: "檔案搜尋 (rust-search)", uk: "Пошук (rust-search)"),
            Tool::Topbar => t!("Панель и рабочий стол (topbar)", "Bar and desktop (topbar)", ja: "バーとデスクトップ (topbar)", pt: "Barra e área de trabalho (topbar)", zh: "任务栏与桌面 (topbar)", es: "Barra y escritorio (topbar)", tw: "工作列與桌面 (topbar)", uk: "Панель і робочий стіл (topbar)"),
            Tool::Explorer => t!("Файловый менеджер (rust-explorer)", "File manager (rust-explorer)", ja: "ファイルマネージャー (rust-explorer)", pt: "Gerenciador de arquivos (rust-explorer)", zh: "文件管理器 (rust-explorer)", es: "Administrador de archivos (rust-explorer)", tw: "檔案管理員 (rust-explorer)", uk: "Файловий менеджер (rust-explorer)"),
            Tool::TaskMgr => t!("Диспетчер задач (rtaskmgr)", "Task manager (rtaskmgr)", ja: "タスクマネージャー (rtaskmgr)", pt: "Gerenciador de tarefas (rtaskmgr)", zh: "任务管理器 (rtaskmgr)", es: "Administrador de tareas (rtaskmgr)", tw: "工作管理員 (rtaskmgr)", uk: "Диспетчер завдань (rtaskmgr)"),
            Tool::PhotoView => t!("Просмотр фото (photoview)", "Photo viewer (photoview)", ja: "フォトビューアー (photoview)", pt: "Visualizador de fotos (photoview)", zh: "图片查看器 (photoview)", es: "Visor de fotos (photoview)", tw: "相片檢視器 (photoview)", uk: "Перегляд фото (photoview)"),
            Tool::WizTree => t!("Анализ диска (wiztree)", "Disk analysis (wiztree)", ja: "ディスク分析 (wiztree)", pt: "Análise de disco (wiztree)", zh: "磁盘分析 (wiztree)", es: "Análisis de disco (wiztree)", tw: "磁碟分析 (wiztree)", uk: "Аналіз диска (wiztree)"),
            Tool::Windows => t!("Управление окнами (wintools)", "Window tools (wintools)", ja: "ウィンドウ ツール (wintools)", pt: "Ferramentas de janela (wintools)", zh: "窗口工具 (wintools)", es: "Herramientas de ventana (wintools)", de: "Fensterwerkzeuge (wintools)", fr: "Outils de fenêtres (wintools)", tw: "視窗工具 (wintools)", uk: "Керування вікнами (wintools)"),
            Tool::Color => t!("Пипетка (rust-color)", "Colour picker (rust-color)", ja: "カラー ピッカー (rust-color)", pt: "Seletor de cores (rust-color)", zh: "取色器 (rust-color)", es: "Selector de color (rust-color)", de: "Farbpipette (rust-color)", fr: "Pipette à couleurs (rust-color)", tw: "色彩選擇器 (rust-color)", uk: "Піпетка (rust-color)"),
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Tool::Search => "\u{E721}",
            Tool::Topbar => "\u{E700}",
            Tool::Explorer => "\u{E8B7}",
            Tool::TaskMgr => "\u{E9D9}",
            Tool::PhotoView => "\u{E91B}",
            Tool::WizTree => "\u{EDA2}",
            Tool::Color => "\u{EF3C}",
            Tool::Windows => "\u{E7C4}",
        }
    }
    /// COLORREF, the same as the installer's tiles.
    pub fn color(self) -> u32 {
        let c = |r: u32, g: u32, b: u32| r | g << 8 | b << 16;
        match self {
            Tool::Search => c(10, 132, 255),
            Tool::Topbar => c(94, 92, 230),
            Tool::Explorer => c(255, 159, 10),
            Tool::TaskMgr => c(48, 209, 88),
            Tool::PhotoView => c(255, 55, 95),
            Tool::WizTree => c(191, 90, 242),
            Tool::Color => c(255, 69, 58),
            Tool::Windows => c(100, 210, 255),
        }
    }
    pub fn is_installed(self) -> bool {
        match self {
            Tool::Search => pf(r"rs-search\rs.exe") || pf(r"rs-search\rs-launcher.exe"),
            Tool::Topbar => pf(r"topbar\topbar.exe") || user_bin("topbar.exe") || !crate::proc::pids("topbar.exe").is_empty(),
            Tool::Explorer => pf(r"rust-explorer\rust-explorer.exe") || pf(r"winrust-files\rs-files.exe") || user_bin("rust-explorer.exe"),
            Tool::TaskMgr => pf(r"rtaskmgr\rtaskmgr-win32.exe"),
            Tool::PhotoView => pf(r"photoview\photoview.exe"),
            Tool::WizTree => {
                pf(r"winrust-disk\wiztree.exe")
                    || std::fs::read(program_file(r"wiztree\wiztree.exe"))
                        .is_ok_and(|b| b.windows(12).any(|w| w == b"WinRust Disk"))
            }
            Tool::Color => pf(r"rust-color\rust-color.exe"),
            Tool::Windows => pf(r"wintools\wintools.exe"),
        }
    }
}

macro_rules! actions {
    ($( $v:ident, $id:literal, $tool:ident, $global:literal, ($m:expr, $k:expr), ($ru:literal, $en:literal, $ja:literal, $pt:literal, $zh:literal, $tw:literal, $uk:literal, $es:literal); )*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(usize)]
        pub enum Action { $($v),* }
        pub const ALL: [Action; [$(Action::$v),*].len()] = [$(Action::$v),*];
        impl Action {
            pub fn id(self) -> &'static str { match self { $(Action::$v => $id),* } }
            pub fn tool(self) -> Tool { match self { $(Action::$v => Tool::$tool),* } }
            /// A system-wide hotkey (else it works in the program's window only).
            pub fn global(self) -> bool { match self { $(Action::$v => $global),* } }
            pub fn default(self) -> Shortcut { match self { $(Action::$v => sc($m, $k)),* } }
            pub fn label(self) -> &'static str { match self { $(Action::$v => t!($ru, $en, ja: $ja, pt: $pt, zh: $zh, es: $es, tw: $tw, uk: $uk)),* } }
        }
    };
}

use {MOD_ALT as A, MOD_CONTROL as C, MOD_SHIFT as S, MOD_WIN as W};

actions! {
    SearchOpen, "search.open", Search, true, (A, 0x20), ("Открыть поиск", "Open search", "検索を開く", "Abrir pesquisa", "打开文件搜索", "開啟檔案搜尋", "Відкрити пошук", "Abrir búsqueda");
    SearchWinS, "search.win_s", Search, true, (W, 0x53), ("Поиск (второй вариант)", "Open search (alternative)", "検索を開く（予備）", "Abrir pesquisa (alternativa)", "打开搜索（备用）", "開啟搜尋（備用）", "Відкрити пошук (запасний)", "Abrir búsqueda (alternativa)");
    SearchRun, "search.run", Search, true, (W, 0x52), ("Окно «Выполнить»", "Open Run", "「ファイル名を指定して実行」を開く", "Abrir Executar", "打开运行框", "開啟「執行」視窗", "Вікно «Виконати»", "Abrir Ejecutar");
    SearchCopyPath, "search.copy_path", Search, false, (C | S, 0x43), ("Копировать путь", "Copy path", "パスをコピー", "Copiar caminho", "复制路径", "複製路徑", "Копіювати шлях", "Copiar ruta");
    SearchInside, "search.inside", Search, false, (C, 0x46), ("Искать внутри файлов", "Search inside files", "ファイル内を検索", "Pesquisar dentro dos arquivos", "搜索文件内容", "搜尋檔案內容", "Шукати всередині файлів", "Buscar dentro de archivos");
    ShellOpenFiles, "shell.open_files", Topbar, true, (W, 0x45), ("Открыть файловый менеджер", "Open the file manager", "ファイルマネージャーを開く", "Abrir gerenciador de arquivos", "打开文件管理器", "開啟檔案管理員", "Відкрити файловий менеджер", "Abrir el administrador de archivos");
    ShellShowDesktop, "shell.show_desktop", Topbar, true, (W, 0x44), ("Показать рабочий стол", "Show the desktop", "デスクトップを表示", "Mostrar área de trabalho", "显示桌面", "顯示桌面", "Показати робочий стіл", "Mostrar el escritorio");
    ShellOpenSettings, "shell.open_settings", Topbar, true, (W, 0x49), ("Открыть параметры", "Open settings", "設定を開く", "Abrir configurações", "打开设置", "開啟設定", "Відкрити параметри", "Abrir configuración");
    ShellOpenTerminal, "shell.open_terminal", Topbar, true, (W, 0x54), ("Открыть терминал", "Open terminal", "ターミナルを開く", "Abrir terminal", "打开终端", "開啟終端機", "Відкрити термінал", "Abrir terminal");
    BarScreenshot, "topbar.screenshot", Topbar, true, (0, 0x2C), ("Снимок экрана", "Screenshot", "スクリーンショット", "Captura de tela", "屏幕截图", "螢幕擷取畫面", "Знімок екрана", "Captura de pantalla");
    BarSnip, "topbar.snip", Topbar, true, (W | S, 0x53), ("Снимок области экрана", "Screen region snip", "画面の領域切り取り", "Captura de área da tela", "区域截图", "區域螢幕擷取", "Знімок ділянки екрана", "Captura de región de pantalla");
    BarPinClipboard, "topbar.pinclip", Topbar, true, (0, 0), ("Закрепить из буфера", "Pin clipboard", "貼り付けを固定", "Fixar área de transferência", "剪贴板贴图", "貼出剪貼簿內容", "Закріпити вміст буфера обміну", "Fijar portapapeles");
    BarPinsVisible, "topbar.pinsvisible", Topbar, true, (0, 0), ("Показать или скрыть снимки", "Show or hide pins", "貼り付けの表示", "Mostrar ou ocultar imagens", "隐藏或显示全部贴图", "顯示或隱藏所有貼圖", "Показати або приховати закріплені знімки", "Mostrar u ocultar imágenes fijadas");
    BarPinsPass, "topbar.pinspass", Topbar, true, (0, 0), ("Пропускать щелчки", "Toggle pin click-through", "クリック透過", "Ignorar cliques", "切换贴图鼠标穿透", "切換貼圖滑鼠穿透", "Увімкнути або вимкнути пропускання клацань", "Alternar clics a través en imágenes fijadas");
    BarRecord, "topbar.record", Topbar, true, (W | S, 0x52), ("Запись экрана", "Screen recording", "画面録画", "Gravação de tela", "屏幕录制", "螢幕錄製", "Запис екрана", "Grabación de pantalla");
    BarClip, "topbar.clipboard", Topbar, true, (W, 0x56), ("История буфера обмена", "Clipboard history", "クリップボード履歴", "Histórico da área de transferência", "剪贴板历史", "剪貼簿歷程記錄", "Історія буфера обміну", "Historial del portapapeles");
    BarEmoji, "topbar.emoji", Topbar, true, (W, 0xBE), ("Панель эмодзи", "Emoji picker", "絵文字ピッカー", "Seletor de emojis", "表情符号面板", "表情符號面板", "Панель емодзі", "Selector de emojis");
    BarMicMute, "topbar.mic_mute", Topbar, true, (W | S, 0x4B), ("Включить или выключить микрофон", "Mute or unmute the microphone", "マイクのミュートを切り替え", "Silenciar ou ativar o microfone", "麦克风静音或取消静音", "將麥克風靜音或取消靜音", "Увімкнути або вимкнути мікрофон", "Silenciar o activar el micrófono");
    BarPowerMenu, "topbar.power_menu", Topbar, true, (W, 0x58), ("Меню опытного пользователя", "Power-user menu", "パワーユーザーメニュー", "Menu avançado", "高级用户菜单", "進階使用者選單", "Меню досвідченого користувача", "Menú de usuario avanzado");
    BarTile, "topbar.tile", Topbar, true, (W | A, 0x54), ("Разложить окна плиткой", "Tile the open windows", "開いているウィンドウを並べる", "Organizar janelas lado a lado", "平铺打开的窗口", "並排開啟的視窗", "Розкласти вікна плиткою", "Organizar en mosaico las ventanas abiertas");
    BarSnapLeft, "topbar.snap_left", Topbar, true, (W, 0x25), ("Закрепить окно слева", "Snap window left", "ウィンドウを左にスナップ", "Ajustar janela à esquerda", "将窗口贴靠到左侧", "將視窗貼齊左側", "Закріпити вікно ліворуч", "Acoplar ventana a la izquierda");
    BarSnapRight, "topbar.snap_right", Topbar, true, (W, 0x27), ("Закрепить окно справа", "Snap window right", "ウィンドウを右にスナップ", "Ajustar janela à direita", "将窗口贴靠到右侧", "將視窗貼齊右側", "Закріпити вікно праворуч", "Acoplar ventana a la derecha");
    BarSnapUp, "topbar.snap_up", Topbar, true, (W, 0x26), ("Развернуть / вверх", "Snap window up / maximize", "ウィンドウを上にスナップ / 最大化", "Ajustar janela acima / maximizar", "将窗口贴靠到上方 / 最大化", "將視窗貼齊上方 / 最大化", "Розгорнути / вгору", "Acoplar ventana arriba / maximizar");
    BarSnapDown, "topbar.snap_down", Topbar, true, (W, 0x28), ("Свернуть / вниз", "Snap window down / minimize", "ウィンドウを下にスナップ / 最小化", "Ajustar janela abaixo / minimizar", "将窗口贴靠到下方 / 最小化", "將視窗貼齊下方 / 最小化", "Згорнути / вниз", "Acoplar ventana abajo / minimizar");
    BarMoveLeftMonitor, "topbar.move_monitor_left", Topbar, true, (W | S, 0x25), ("Переместить окно на левый монитор", "Move window to left monitor", "ウィンドウを左のモニターへ移動", "Mover janela para o monitor à esquerda", "将窗口移至左侧显示器", "將視窗移至左側顯示器", "Перемістити вікно на лівий монітор", "Mover la ventana al monitor izquierdo");
    BarMoveRightMonitor, "topbar.move_monitor_right", Topbar, true, (W | S, 0x27), ("Переместить окно на правый монитор", "Move window to right monitor", "ウィンドウを右のモニターへ移動", "Mover janela para o monitor à direita", "将窗口移至右侧显示器", "將視窗移至右側顯示器", "Перемістити вікно на правий монітор", "Mover la ventana al monitor derecho");
    BarMinimizeAll, "topbar.minimize_all", Topbar, true, (W, 0x4D), ("Свернуть все окна", "Minimize all windows", "すべてのウィンドウを最小化", "Minimizar todas as janelas", "最小化所有窗口", "最小化所有視窗", "Згорнути всі вікна", "Minimizar todas las ventanas");
    BarRestoreAll, "topbar.restore_all", Topbar, true, (W | S, 0x4D), ("Восстановить свёрнутые окна", "Restore minimized windows", "最小化したウィンドウを元に戻す", "Restaurar janelas minimizadas", "还原已最小化的窗口", "還原已最小化的視窗", "Відновити згорнуті вікна", "Restaurar ventanas minimizadas");
    BarMinimizeOthers, "topbar.minimize_others", Topbar, true, (W, 0x24), ("Свернуть остальные окна", "Minimize all other windows", "他のすべてのウィンドウを最小化", "Minimizar todas as outras janelas", "最小化其他所有窗口", "最小化其他所有視窗", "Згорнути решту вікон", "Minimizar las demás ventanas");
    Desktop1, "shell.desktop_1", Topbar, true, (W | C, 0x31), ("Рабочий стол 1", "Switch to desktop 1", "デスクトップ 1 に切り替え", "Ir para área de trabalho 1", "切换到桌面 1", "切換至桌面 1", "Робочий стіл 1", "Cambiar al escritorio 1");
    Desktop2, "shell.desktop_2", Topbar, true, (W | C, 0x32), ("Рабочий стол 2", "Switch to desktop 2", "デスクトップ 2 に切り替え", "Ir para área de trabalho 2", "切换到桌面 2", "切換至桌面 2", "Робочий стіл 2", "Cambiar al escritorio 2");
    Desktop3, "shell.desktop_3", Topbar, true, (W | C, 0x33), ("Рабочий стол 3", "Switch to desktop 3", "デスクトップ 3 に切り替え", "Ir para área de trabalho 3", "切换到桌面 3", "切換至桌面 3", "Робочий стіл 3", "Cambiar al escritorio 3");
    DesktopPrev, "shell.desktop_prev", Topbar, true, (W, 0xC0), ("Предыдущий рабочий стол", "Previous desktop", "前のデスクトップ", "Área de trabalho anterior", "上一个桌面", "上一個桌面", "Попередній робочий стіл", "Escritorio anterior");
    ExplorerNewTab, "explorer.new_tab", Explorer, false, (C, 0x54), ("Новая вкладка", "New tab", "新しいタブ", "Nova aba", "新建标签页", "新增分頁", "Нова вкладка", "Nueva pestaña");
    ExplorerCloseTab, "explorer.close_tab", Explorer, false, (C, 0x57), ("Закрыть вкладку", "Close tab", "タブを閉じる", "Fechar aba", "关闭标签页", "關閉分頁", "Закрити вкладку", "Cerrar pestaña");
    ExplorerReopenTab, "explorer.reopen_tab", Explorer, false, (C | S, 0x54), ("Открыть закрытую вкладку", "Reopen closed tab", "閉じたタブを開く", "Reabrir aba fechada", "重新打开关闭的标签页", "重新開啟關閉的分頁", "Відкрити закриту вкладку", "Reabrir pestaña cerrada");
    ExplorerNextTab, "explorer.next_tab", Explorer, false, (C, 0x09), ("Следующая вкладка", "Next tab", "次のタブ", "Próxima aba", "下一个标签页", "下一個分頁", "Наступна вкладка", "Pestaña siguiente");
    ExplorerNewFolder, "explorer.new_folder", Explorer, false, (C | S, 0x4E), ("Новая папка", "New folder", "新しいフォルダー", "Nova pasta", "新建文件夹", "新增資料夾", "Нова тека", "Nueva carpeta");
    ExplorerSearch, "explorer.search", Explorer, false, (C, 0x46), ("Поиск в папке", "Search", "検索", "Pesquisar", "搜索", "搜尋", "Пошук у теці", "Buscar");
    ExplorerAddress, "explorer.address", Explorer, false, (C, 0x4C), ("Адресная строка", "Address bar", "アドレスバー", "Barra de endereços", "地址栏", "位址列", "Адресний рядок", "Barra de direcciones");
    ExplorerToggleHidden, "explorer.toggle_hidden", Explorer, false, (C, 0x48), ("Скрытые файлы", "Hidden files", "隠しファイル", "Arquivos ocultos", "显示/隐藏隐藏文件", "顯示/隱藏隱藏檔案", "Приховані файли", "Archivos ocultos");
    ExplorerToggleView, "explorer.toggle_view", Explorer, false, (C, 0x4D), ("Список / эскизы", "List / thumbnails", "一覧 / サムネイル", "Lista / miniaturas", "列表/缩略图视图", "清單 / 縮圖", "Список / ескізи", "Lista / miniaturas");
    ExplorerRename, "explorer.rename", Explorer, false, (0, 0x71), ("Переименовать", "Rename", "名前の変更", "Renomear", "重命名", "重新命名", "Перейменувати", "Renombrar");
    ExplorerDelete, "explorer.delete", Explorer, false, (0, 0x2E), ("Удалить", "Delete", "削除", "Excluir", "删除", "刪除", "Видалити", "Eliminar");
    ExplorerUndo, "explorer.undo", Explorer, false, (C, 0x5A), ("Отменить действие", "Undo", "元に戻す", "Desfazer", "撤销", "復原", "Скасувати дію", "Deshacer");
    ExplorerRedo, "explorer.redo", Explorer, false, (C, 0x59), ("Повторить действие", "Redo", "やり直す", "Refazer", "重做", "重做", "Повторити дію", "Rehacer");
    ExplorerCopyPath, "explorer.copy_path", Explorer, false, (C | S, 0x43), ("Копировать путь", "Copy path", "パスをコピー", "Copiar caminho", "复制路径", "複製路徑", "Копіювати шлях", "Copiar ruta");
    ExplorerPasteShortcut, "explorer.paste_shortcut", Explorer, false, (C | S, 0x56), ("Вставить ярлык", "Paste shortcut", "ショートカットの貼り付け", "Colar atalho", "粘贴快捷方式", "貼上捷徑", "Вставити ярлик", "Pegar acceso directo");
    ExplorerRefresh, "explorer.refresh", Explorer, false, (0, 0x74), ("Обновить", "Refresh", "更新", "Atualizar", "刷新", "重新整理", "Оновити", "Actualizar");
    ExplorerQuickLook, "explorer.quick_look", Explorer, false, (0, 0x20), ("Быстрый просмотр", "Quick look", "クイックルック", "Visualização rápida", "快速预览", "快速預覽", "Швидкий перегляд", "Vista rápida");
    ExplorerParent, "explorer.parent", Explorer, false, (0, 0x08), ("На уровень вверх", "Up one folder", "上のフォルダーへ", "Subir uma pasta", "返回上级文件夹", "移至上一層資料夾", "На рівень угору", "Subir una carpeta");
    ExplorerBack, "explorer.back", Explorer, false, (A, 0x25), ("Назад", "Back", "戻る", "Voltar", "后退", "上一頁", "Назад", "Atrás");
    ExplorerForward, "explorer.forward", Explorer, false, (A, 0x27), ("Вперёд", "Forward", "進む", "Avançar", "前进", "下一頁", "Уперед", "Adelante");
    ExplorerProperties, "explorer.properties", Explorer, false, (A, 0x0D), ("Свойства", "Properties", "プロパティ", "Propriedades", "属性", "內容", "Властивості", "Propiedades");
    ExplorerFullscreen, "explorer.fullscreen", Explorer, false, (0, 0x7A), ("Во весь экран", "Fullscreen", "全画面表示", "Tela cheia", "全屏", "全螢幕", "На весь екран", "Pantalla completa");
    ExplorerSplit, "explorer.split", Explorer, false, (C | S, 0x44), ("Две панели", "Split view", "分割表示", "Exibição dividida", "双窗格视图", "雙窗格檢視", "Дві панелі", "Vista dividida");
    ExplorerOtherPane, "explorer.other_pane", Explorer, false, (0, 0x75), ("Перейти в другую панель", "Switch to the other pane", "もう一方のウィンドウへ移動", "Ir para o outro painel", "切换到另一个窗格", "切換到另一個窗格", "Перейти в іншу панель", "Ir al otro panel");
    ExplorerCopyOther, "explorer.copy_other", Explorer, false, (C, 0x74), ("Копировать в другую панель", "Copy to the other pane", "もう一方のウィンドウにコピー", "Copiar para o outro painel", "复制到另一个窗格", "複製到另一個窗格", "Копіювати в іншу панель", "Copiar al otro panel");
    ExplorerMoveOther, "explorer.move_other", Explorer, false, (C, 0x75), ("Переместить в другую панель", "Move to the other pane", "もう一方のウィンドウに移動", "Mover para o outro painel", "移动到另一个窗格", "移動到另一個窗格", "Перемістити в іншу панель", "Mover al otro panel");
    ExplorerTags, "explorer.tags", Explorer, false, (C | S, 0x45), ("Метки файлов", "Tag files", "タグを付ける", "Etiquetar arquivos", "文件标签", "檔案標籤", "Мітки файлів", "Etiquetar archivos");
    ExplorerCompare, "explorer.compare", Explorer, false, (C | S, 0x4B), ("Сравнить и синхронизировать папки", "Compare and sync folders", "フォルダーの比較と同期", "Comparar e sincronizar pastas", "比较并同步文件夹", "比較並同步資料夾", "Порівняти та синхронізувати теки", "Comparar y sincronizar carpetas");
    TaskmgrToggle, "taskmgr.toggle", TaskMgr, true, (C | A, 0x54), ("Показать диспетчер задач", "Show the task manager", "タスクマネージャーを表示", "Mostrar gerenciador de tarefas", "唤起任务管理器", "顯示工作管理員", "Показати диспетчер завдань", "Mostrar el administrador de tareas");
    TaskmgrSearch, "taskmgr.search", TaskMgr, false, (C, 0x46), ("Поиск процесса", "Search", "プロセス検索", "Pesquisar processo", "搜索进程", "搜尋處理程序", "Пошук процесу", "Buscar proceso");
    TaskmgrEndTask, "taskmgr.end_task", TaskMgr, false, (0, 0x2E), ("Снять задачу", "End task", "タスクの終了", "Finalizar tarefa", "结束任务", "結束工作", "Зняти завдання", "Finalizar tarea");
    TaskmgrRefresh, "taskmgr.refresh", TaskMgr, false, (0, 0x74), ("Обновить", "Refresh", "更新", "Atualizar", "刷新", "重新整理", "Оновити", "Actualizar");
    PhotoNext, "photoview.next", PhotoView, false, (0, 0x27), ("Следующее фото", "Next picture", "次の画像", "Próxima foto", "下一张", "下一張相片", "Наступне фото", "Imagen siguiente");
    PhotoPrev, "photoview.prev", PhotoView, false, (0, 0x25), ("Предыдущее фото", "Previous picture", "前の画像", "Foto anterior", "上一张", "上一張相片", "Попереднє фото", "Imagen anterior");
    PhotoFirst, "photoview.first", PhotoView, false, (0, 0x24), ("Первое фото", "First picture", "最初の画像", "Primeira foto", "第一张", "第一張相片", "Перше фото", "Primera imagen");
    PhotoLast, "photoview.last", PhotoView, false, (0, 0x23), ("Последнее фото", "Last picture", "最後の画像", "Última foto", "最后一张", "最後一張相片", "Останнє фото", "Última imagen");
    PhotoActualSize, "photoview.actual_size", PhotoView, false, (0, 0x31), ("Реальный размер", "Actual size", "実際のサイズ", "Tamanho real", "实际大小", "實際大小", "Реальний розмір", "Tamaño real");
    PhotoFit, "photoview.fit", PhotoView, false, (0, 0x46), ("По размеру окна", "Fit to window", "ウィンドウに合わせる", "Ajustar à janela", "适应窗口", "符合視窗大小", "За розміром вікна", "Ajustar a la ventana");
    PhotoRotateCw, "photoview.rotate_cw", PhotoView, false, (0, 0x52), ("Повернуть по часовой", "Rotate clockwise", "右に回転", "Girar no sentido horário", "顺时针旋转", "順時針旋轉", "Повернути за годинниковою", "Girar a la derecha");
    PhotoRotateCcw, "photoview.rotate_ccw", PhotoView, false, (S, 0x52), ("Повернуть против часовой", "Rotate counter-clockwise", "左に回転", "Girar no sentido anti-horário", "逆时针旋转", "逆時針旋轉", "Повернути проти годинникової", "Girar a la izquierda");
    PhotoDelete, "photoview.delete", PhotoView, false, (0, 0x2E), ("Удалить фото", "Delete the picture", "画像を削除", "Excluir foto", "删除图片", "刪除相片", "Видалити фото", "Eliminar la imagen");
    PhotoPlay, "photoview.play", PhotoView, false, (0, 0x50), ("Анимация: пауза / дальше", "Pause / play the animation", "アニメーションの一時停止 / 再生", "Pausar / reproduzir a animação", "暂停 / 播放动画", "暫停 / 播放動畫", "Анімація: пауза / далі", "Pausar / reproducir la animación");
    PhotoDetails, "photoview.details", PhotoView, false, (0, 0x49), ("Сведения о фото", "Picture details", "画像の詳細", "Detalhes da foto", "图片详细信息", "相片詳細資料", "Відомості про фото", "Detalles de la imagen");
    PhotoNextPage, "photoview.next_page", PhotoView, false, (C, 0x22), ("Следующая страница", "Next page", "次のページ", "Próxima página", "下一页", "下一頁", "Наступна сторінка", "Página siguiente");
    PhotoPrevPage, "photoview.prev_page", PhotoView, false, (C, 0x21), ("Предыдущая страница", "Previous page", "前のページ", "Página anterior", "上一页", "上一頁", "Попередня сторінка", "Página anterior");
    PhotoCrop, "photoview.crop", PhotoView, false, (0, 0x58), ("Обрезать фото", "Crop the picture", "画像を切り抜く", "Cortar a foto", "裁剪图片", "裁剪相片", "Обрізати фото", "Recortar la imagen");
    PhotoResize, "photoview.resize", PhotoView, false, (C, 0x52), ("Изменить размер фото", "Resize the picture", "画像のサイズを変更", "Redimensionar a foto", "调整图片大小", "調整相片大小", "Змінити розмір фото", "Cambiar el tamaño de la imagen");
    PhotoSave, "photoview.save", PhotoView, false, (C, 0x53), ("Сохранить фото как", "Save the picture as", "画像に名前を付けて保存", "Salvar a foto como", "图片另存为", "相片另存新檔", "Зберегти фото як", "Guardar la imagen como");
    PhotoCompare, "photoview.compare", PhotoView, false, (0, 0x43), ("Сравнить два фото", "Compare two pictures", "2 枚の画像を比較", "Comparar duas fotos", "并排比较图片", "並排比較相片", "Порівняти два фото", "Comparar dos imágenes");
    DiskUp, "wiztree.up", WizTree, false, (0, 0x08), ("На уровень вверх", "Up one level", "上の階層へ", "Subir um nível", "返回上级", "移至上一層", "На рівень угору", "Subir un nivel");
    DiskRefresh, "wiztree.refresh", WizTree, false, (0, 0x74), ("Сканировать заново", "Rescan", "再スキャン", "Examinar novamente", "重新扫描", "重新掃描", "Сканувати заново", "Volver a analizar");
    DiskNextDrive, "wiztree.next_drive", WizTree, false, (0, 0x09), ("Следующий диск", "Next drive", "次のドライブ", "Próxima unidade", "下一个驱动器", "下一個磁碟機", "Наступний диск", "Unidad siguiente");
    DiskDelete, "wiztree.delete", WizTree, false, (0, 0x2E), ("Удалить в корзину", "Delete to the Recycle Bin", "ごみ箱に移動", "Excluir para a Lixeira", "删除到回收站", "刪除並移至資源回收筒", "Видалити до кошика", "Enviar a la Papelera de reciclaje");
    DiskTypes, "wiztree.types", WizTree, false, (0, 0x54), ("Карта / типы файлов", "Map / file types", "マップ / ファイルの種類", "Mapa / tipos de arquivo", "地图 / 文件类型", "地圖／檔案類型", "Карта / типи файлів", "Mapa / tipos de archivo");
    DiskDups, "wiztree.duplicates", WizTree, false, (0, 0x44), ("Карта / дубликаты", "Map / duplicates", "マップ / 重複ファイル", "Mapa / duplicados", "地图 / 重复文件", "地圖／重複檔案", "Карта / дублікати", "Mapa / duplicados");
    DiskGrew, "wiztree.growth", WizTree, false, (0, 0x47), ("Карта / что выросло", "Map / what grew", "マップ / 増えたフォルダー", "Mapa / o que cresceu", "地图 / 增长", "地圖／變大的資料夾", "Карта / що виросло", "Mapa / qué creció");
    // not Ctrl+Alt+C: that is AltGr+C, which types a letter on some keyboards
    ColorPick, "color.pick", Color, true, (W | S, 0x43), ("Взять цвет с экрана (пока пипетка запущена)", "Pick a colour from the screen (while the picker runs)", "画面から色を取得（ピッカーの実行中）", "Capturar uma cor da tela (com o seletor em execução)", "从屏幕取色（取色器运行时）", "從螢幕取色（色彩選擇器執行時）", "Узяти колір з екрана (поки піпетка працює)", "Capturar un color de la pantalla (con el selector en marcha)");
    WindowPin, "windows.pin", Windows, true, (W | C, 0x54), ("Активное окно поверх всех: да / нет", "Active window always on top: on / off", "アクティブ ウィンドウを常に手前に表示", "Janela ativa sempre no topo: sim / não", "活动窗口置顶：开 / 关", "使用中視窗置頂：開 / 關", "Активне вікно поверх усіх: так / ні", "Ventana activa siempre visible: sí / no");
    WindowMoreOpaque, "windows.opacity_more", Windows, true, (W | C, 0x21), ("Активное окно менее прозрачное", "Active window less see-through", "アクティブ ウィンドウの不透明度を上げる", "Janela ativa menos transparente", "提高活动窗口不透明度", "提高使用中視窗不透明度", "Активне вікно менш прозоре", "Ventana activa menos transparente");
    WindowSeeThrough, "windows.opacity_less", Windows, true, (W | C, 0x22), ("Активное окно прозрачнее", "Active window more see-through", "アクティブ ウィンドウを半透明にする", "Janela ativa mais transparente", "降低活动窗口不透明度", "降低使用中視窗不透明度", "Активне вікно прозоріше", "Ventana activa más transparente");
    WindowRestoreLayout, "windows.restore_layout", Windows, true, (0, 0), ("Восстановить последнее расположение окон", "Restore the last window layout", "最後のウィンドウ配置を復元", "Restaurar a última disposição de janelas", "还原上次的窗口布局", "還原上次的視窗配置", "Відновити останнє розташування вікон", "Restaurar la última disposición de ventanas");
}

pub type Table = [Shortcut; ALL.len()];

pub fn defaults() -> Table {
    ALL.map(Action::default)
}

/// The defaults with the lines of `text` laid over them. Junk lines and impossible combinations are skipped.
pub fn parse_table(text: &str) -> Table {
    let mut t = defaults();
    for l in text.lines() {
        let l = l.trim().trim_start_matches('\u{FEFF}');
        if l.starts_with('#') {
            continue;
        }
        let Some((id, v)) = l.split_once('=') else { continue };
        if let Some(a) = ALL.into_iter().find(|a| a.id() == id.trim()) {
            if let Some(s) = Shortcut::parse(v, a.global()) {
                t[a as usize] = s;
            }
        }
    }
    t
}

/// Commented reference of every shortcut, used when opening `shortcuts.txt` directly in an editor.
pub fn template_text(t: &Table) -> String {
    let mut out = String::from(
        "# WinRust keyboard shortcuts\n\
         # Remove the leading '#' on a line to set a shortcut, or set it to 'none' to disable.\n\
         # Example: search.open = Ctrl+Space\n",
    );
    for tool in TOOLS {
        out.push_str(&format!("\n# [{}]\n", tool.id()));
        for &act in &ALL {
            if act.tool() == tool {
                out.push_str(&format!("# {} = {}\n", act.id(), t[act as usize].format()));
            }
        }
    }
    out
}

/// Only what differs from the defaults.
pub fn format_table(t: &Table) -> String {
    ALL.into_iter().filter(|a| t[*a as usize] != a.default()).map(|a| format!("{} = {}\n", a.id(), t[a as usize].format())).collect()
}

/// The shortcut that `sc` for `act` would collide with: another one on the same key that can fire at the same time
/// (a global one, or one of the same program).
pub fn conflict_for(act: Action, s: Shortcut, t: &Table, only_installed: bool) -> Option<Action> {
    if s.is_none() {
        return None;
    }
    ALL.into_iter().find(|&o| o != act && t[o as usize] == s && (act.global() || o.global() || act.tool() == o.tool()) && (!only_installed || o.tool().is_installed()))
}
