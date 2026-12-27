//! The components: what the window and the command line offer, in install order.
use super::*;

/// A text in all languages (ru, en, ja, pt, zh) for static tables: `.get()` picks the current one.
#[derive(Clone, Copy)]
pub(crate) struct Tr(pub(crate) &'static str, pub(crate) &'static str, pub(crate) &'static str, pub(crate) &'static str, pub(crate) &'static str);
impl Tr {
    pub(crate) fn get(&self) -> &'static str {
        i18n::tables::extra(self.1, t!(self.0, self.1, ja: self.2, pt: self.3, zh: self.4))
    }
}

pub(crate) struct Plugin {
    pub(crate) name: &'static str,
    pub(crate) desc: Tr,
    pub(crate) warn: Tr, // shown in a confirmation box before install
    pub(crate) installed: fn() -> bool,
    pub(crate) actions: Option<(fn() -> Result<(), String>, fn() -> Result<(), String>)>, // (install, uninstall); None = stub
    pub(crate) settings: bool, // shows a gear button that opens the plugin's settings panel
    pub(crate) bulk: bool, // visible in the window and eligible for bulk install; false = command line only
    pub(crate) glyph: &'static str, // Segoe MDL2 Assets icon
    pub(crate) title: Tr,
    pub(crate) group: u8, // the window's section: SHELL, REPLACE, APPS or CLEANUP
}
// the window's sections, top down
pub(crate) const SHELL: u8 = 0; // the bar and the Explorer replacement
pub(crate) const REPLACE: u8 = 1; // open in place of Windows programs
pub(crate) const APPS: u8 = 2; // change nothing in Windows
pub(crate) const CLEANUP: u8 = 3; // turn off or remove parts of Windows
pub(crate) const PLUGINS: &[Plugin] = &[
    Plugin {
        name: "rust-search",
        title: Tr("Поиск файлов", "File search", "ファイル検索", "Pesquisa de arquivos", "文件搜索"), // what the window shows; `name` is for the command line and the log
        group: REPLACE,
        desc: Tr("Быстрый поиск файлов по NTFS (Alt+Space). Работает рядом с поиском Windows, который остаётся включённым; выключить его можно в настройках компонента.", "Fast NTFS file search (Alt+Space). Works next to Windows Search, which stays on; it can be switched off in the component's settings.", "NTFS の高速ファイル検索 (Alt+Space)。Windows 検索は有効のままで、並んで動作します。コンポーネントの設定でオフにできます。", "Pesquisa rápida de arquivos no NTFS (Alt+Espaço). Funciona ao lado da Pesquisa do Windows, que continua ligada; ela pode ser desligada nas configurações do componente.", "基于 NTFS 的快速文件搜索（Alt+Space）。与 Windows 搜索并存，后者保持开启；可在组件设置中关闭它。"),
        warn: Tr("Поиск Windows остаётся включённым: поиск в Пуске, Проводнике и Outlook продолжает работать. Выключить его можно в настройках компонента.", "Windows Search stays on: search in Start, Explorer and Outlook keeps working. It can be switched off in the component's settings.", "Windows 検索は有効のままです。スタート、エクスプローラー、Outlook の検索は引き続き使えます。コンポーネントの設定でオフにできます。", "A Pesquisa do Windows continua ligada: a pesquisa no Iniciar, no Explorer e no Outlook segue funcionando. Ela pode ser desligada nas configurações do componente.", "Windows 搜索保持开启：开始菜单、资源管理器和 Outlook 里的搜索照常可用。可在组件设置中关闭它。"),
        installed: || prog_dir().join("rs.exe").is_file(),
        actions: Some((install, uninstall)),
        settings: true,
        bulk: true,
        glyph: "\u{E721}", // search
    },
    Plugin {
        name: "rtaskmgr-win32",
        title: Tr("Диспетчер задач", "Task Manager", "タスク マネージャー", "Gerenciador de Tarefas", "任务管理器"),
        group: REPLACE,
        desc: Tr("Диспетчер задач на Rust. Заменяет стандартный: Ctrl+Shift+Esc и запуск taskmgr.exe открывают его.", "A task manager in Rust. Replaces the stock one: Ctrl+Shift+Esc and launching taskmgr.exe open it.", "Rust 製のタスク マネージャー。標準のものを置き換えます: Ctrl+Shift+Esc や taskmgr.exe の起動でこちらが開きます。", "Um gerenciador de tarefas em Rust. Substitui o padrão: Ctrl+Shift+Esc e a execução do taskmgr.exe abrem este.", "用 Rust 写的任务管理器。取代系统自带的：Ctrl+Shift+Esc 和启动 taskmgr.exe 都会打开它。"),
        warn: Tr("Стандартный диспетчер задач будет ЗАМЕНЁН: любой запуск taskmgr.exe откроет rtaskmgr-win32.", "The stock Task Manager will be REPLACED: any launch of taskmgr.exe opens rtaskmgr-win32.", "標準のタスク マネージャーが置き換えられます: taskmgr.exe を起動すると rtaskmgr-win32 が開きます。", "O Gerenciador de Tarefas padrão será SUBSTITUÍDO: qualquer execução do taskmgr.exe abre o rtaskmgr-win32.", "系统自带的任务管理器将被替换：任何启动 taskmgr.exe 的操作都会打开 rtaskmgr-win32。"),
        installed: tm_installed,
        actions: Some((tm_install, tm_uninstall)),
        settings: false,
        bulk: true,
        glyph: "\u{E9D9}", // diagnostic
    },
    Plugin {
        name: "topbar",
        title: Tr("Панель задач", "Taskbar", "タスクバー", "Barra de tarefas", "任务栏"),
        group: SHELL,
        desc: Tr("Нижняя панель в стиле Windows 11 вместо панели задач: окна, часы, меню. Стандартная панель скрывается. Вместе с ней ставятся хоткеи рабочих столов (Win+1/2/3, Win+`).", "A Windows 11-style bottom bar instead of the taskbar: windows, clock, menus. The stock taskbar is hidden. Desktop hotkeys (Win+1/2/3, Win+`) are installed with it.", "タスクバーの代わりに Windows 11 風の下部バー: ウィンドウ、時計、メニュー。標準のタスクバーは非表示になります。デスクトップのホットキー (Win+1/2/3、Win+`) も一緒にインストールされます。", "Uma barra inferior no estilo do Windows 11 no lugar da barra de tarefas: janelas, relógio, menus. A barra de tarefas padrão fica oculta. Os atalhos da área de trabalho (Win+1/2/3, Win+`) são instalados junto.", "取代任务栏的 Windows 11 风格底部栏：窗口、时钟、菜单。系统任务栏被隐藏。同时装上桌面快捷键（Win+1/2/3、Win+`）。"),
        warn: Tr("Панель задач Windows будет СКРЫТА и заменена панелью внизу экрана. Удаление плагина возвращает её.", "The Windows taskbar will be HIDDEN and replaced by a bar at the bottom of the screen. Uninstalling the plugin brings it back.", "Windows のタスクバーは非表示になり、画面下部のバーに置き換わります。プラグインをアンインストールすると元に戻ります。", "A barra de tarefas do Windows será OCULTADA e substituída por uma barra na parte inferior da tela. Desinstalar o plugin a traz de volta.", "Windows 任务栏将被隐藏，由屏幕底部的一条栏取而代之。卸载这个插件就会恢复。"),
        installed: || bar_dir().join("topbar.exe").is_file(),
        actions: Some((bar_install, bar_uninstall)),
        settings: true,
        bulk: true,
        glyph: "\u{E700}", // menu
    },
    Plugin {
        name: "smooth",
        title: Tr("Панель Smooth", "Smooth bar", "Smooth バー", "Barra Smooth", "Smooth 任务栏"),
        group: SHELL,
        desc: Tr("Нижняя панель Smooth вместо панели задач: стеклянные островки, «Пуск», обзор окон и капсула, которая превращается в проигрыватель, громкость, буфер обмена. Файлы находит rust-search, снимки экрана делает инструмент WinRust.", "The Smooth bar instead of the taskbar: glass islands, Start, an overview of windows and a pill that turns into the player, the volume, the clipboard. rust-search finds the files, the WinRust capture tool takes the screenshots.", "タスクバーの代わりに Smooth のバー: ガラスの島、スタート、ウィンドウ一覧、プレーヤー・音量・クリップボードに変わるピル。ファイル検索は rust-search、スクリーンショットは WinRust のツールが行います。", "A barra Smooth no lugar da barra de tarefas: ilhas de vidro, Iniciar, visão geral das janelas e uma pílula que vira o player, o volume, a área de transferência. O rust-search encontra os arquivos e a ferramenta do WinRust faz as capturas.", "用 Smooth 任务栏代替系统任务栏：玻璃岛、开始菜单、窗口概览，以及可变成播放器、音量、剪贴板的胶囊。文件由 rust-search 查找，截图由 WinRust 工具完成。"),
        warn: Tr("Пока Smooth работает, панель задач Windows СКРЫТА. Проводник не заменяется. Нужна Windows 11. Вместе с topbar не ставится. Удаление всё возвращает.", "While Smooth runs, the Windows taskbar is HIDDEN. Explorer is not replaced. Needs Windows 11. Cannot be installed together with topbar. Uninstalling brings everything back.", "Smooth の実行中、Windows のタスクバーは非表示になります。エクスプローラーは置き換えません。Windows 11 が必要です。topbar とは同時にインストールできません。アンインストールすると元に戻ります。", "Enquanto o Smooth está aberto, a barra de tarefas do Windows fica OCULTA. O Explorer não é substituído. Precisa do Windows 11. Não pode ser instalado junto com o topbar. Desinstalar traz tudo de volta.", "Smooth 运行时，Windows 任务栏会被隐藏。不会替换资源管理器。需要 Windows 11。不能与 topbar 同时安装。卸载后一切恢复。"),
        installed: smooth_installed,
        actions: Some((smooth_install, smooth_uninstall)),
        settings: false, // its own window has them
        bulk: true,
        glyph: "\u{E81E}", // map layers
    },
    Plugin {
        name: RUST_EXPLORER,
        title: Tr("Замена Проводника", "Explorer replacement", "エクスプローラーの置き換え", "Substituir o Explorer", "替换资源管理器"),
        group: SHELL,
        desc: Tr("Файловый менеджер на Rust вместо Проводника: папки и диски открываются в нём (Win+E тоже), рабочий стол рисует он сам. Обычный explorer.exe как оболочка ОТКЛЮЧАЕТСЯ. Нужен topbar.", "A Rust file manager instead of Explorer: folders and drives open in it (Win+E too), and it draws the desktop itself. The regular explorer.exe as the shell is DISABLED. Requires topbar.", "エクスプローラーの代わりの Rust 製ファイル マネージャー: フォルダーとドライブはこちらで開き (Win+E も)、デスクトップも自分で描画します。シェルとしての通常の explorer.exe は無効になります。topbar が必要です。", "Um gerenciador de arquivos em Rust no lugar do Explorer: pastas e unidades abrem nele (Win+E também) e ele desenha a área de trabalho. O explorer.exe comum como shell é DESATIVADO. Requer a topbar.", "取代资源管理器的 Rust 文件管理器：文件夹和驱动器（包括 Win+E）都在它里面打开，桌面也由它绘制。作为外壳的常规 explorer.exe 会被停用。需要 topbar。"),
        warn: Tr("ОБЫЧНЫЙ Explorer будет ОТКЛЮЧЁН: после установки панель задач, рабочий стол и окна папок дают topbar и rust-explorer. Сначала установите topbar, без него не будет панели. Ещё для экономии RAM отключается служба InventorySvc, DoSvc ставится вручную, службы svchost объединяются (полностью после перезагрузки); удаление плагина вернёт их. Если что-то пойдёт не так: Ctrl+Alt+Del, Диспетчер задач, Запустить новую задачу, explorer.exe; затем удалите плагин.", "The REGULAR Explorer will be DISABLED: after install, topbar and rust-explorer provide the taskbar, the desktop and folder windows. Install topbar first, without it there will be no bar. To save RAM the InventorySvc service is also disabled, DoSvc is set to manual, and svchost services are merged (fully after a reboot); uninstalling the plugin restores them. If something goes wrong: Ctrl+Alt+Del, Task Manager, Run new task, explorer.exe; then uninstall the plugin.", "通常のエクスプローラーが無効になります: インストール後は topbar と rust-explorer がタスクバー、デスクトップ、フォルダー ウィンドウを提供します。先に topbar をインストールしてください。ないとバーが表示されません。メモリ節約のため、サービス InventorySvc も無効になり、DoSvc は手動に設定され、svchost のサービスは統合されます (完全に反映されるのは再起動後)。プラグインをアンインストールすると元に戻ります。問題が起きたら: Ctrl+Alt+Del、タスク マネージャー、新しいタスクの実行、explorer.exe の順に操作し、その後プラグインをアンインストールしてください。", "O Explorer COMUM será DESATIVADO: depois da instalação, a topbar e o rust-explorer fornecem a barra de tarefas, a área de trabalho e as janelas de pastas. Instale a topbar primeiro; sem ela não haverá barra. Para economizar RAM, o serviço InventorySvc também é desativado, o DoSvc passa para manual e os serviços do svchost são unidos (totalmente após reiniciar); desinstalar o plugin os restaura. Se algo der errado: Ctrl+Alt+Del, Gerenciador de Tarefas, Executar nova tarefa, explorer.exe; depois desinstale o plugin.", "常规资源管理器将被停用：安装后，任务栏、桌面和文件夹窗口都由 topbar 和 rust-explorer 提供。请先安装 topbar，没有它就没有任务栏。为了省内存，还会停用 InventorySvc 服务，把 DoSvc 设为手动，并合并 svchost 服务（重启后完全生效）；卸载插件会把它们恢复。如果出了问题：按 Ctrl+Alt+Del，打开任务管理器，运行新任务，输入 explorer.exe；然后卸载这个插件。"),
        installed: rx_installed,
        actions: Some((rx_install, rx_uninstall)),
        settings: false,
        bulk: true,
        glyph: "\u{E8B7}", // folder
    },
    Plugin {
        name: "wiztree",
        title: Tr("Анализ диска", "Disk analysis", "ディスク分析", "Análise de disco", "磁盘分析"),
        group: APPS,
        desc: Tr("Анализ диска: карта занятого места (treemap) по MFT за секунды. Ярлык «WinRust Disk» в меню Пуск, запускается от администратора.", "Disk analysis: a treemap of used space from the MFT in seconds. A 'WinRust Disk' shortcut in the Start menu, runs as administrator.", "ディスク分析: MFT から使用領域のツリーマップを数秒で表示します。スタート メニューに「WinRust Disk」のショートカットが作られ、管理者として実行されます。", "Análise de disco: um treemap do espaço usado, a partir da MFT, em segundos. Um atalho 'WinRust Disk' no menu Iniciar, executado como administrador.", "磁盘分析：几秒内从 MFT 画出已用空间的矩形树图。开始菜单里有「WinRust Disk」快捷方式，以管理员身份运行。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык в меню Пуск.", "Nothing in the system is changed: a file in Program Files and a Start menu shortcut.", "システムは何も変更されません: Program Files 内のファイルとスタート メニューのショートカットのみです。", "Nada no sistema é alterado: um arquivo em Program Files e um atalho no menu Iniciar.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个开始菜单快捷方式。"),
        installed: || wz_dir().join("wiztree.exe").is_file() || wz_old_install(),
        actions: Some((wz_install, wz_uninstall)),
        settings: false,
        bulk: true,
        glyph: "\u{EDA2}", // hard drive
    },
    Plugin {
        name: "photoview",
        title: Tr("Просмотр фото", "Photo viewer", "フォト ビューアー", "Visualizador de fotos", "图片查看器"),
        group: APPS,
        desc: Tr("Просмотр фото: открывается мгновенно, листает папку стрелками, учитывает поворот из EXIF. Появляется в «Открыть с помощью» (по умолчанию не назначается).", "Photo viewer: opens instantly, browses the folder with the arrow keys, honors EXIF rotation. Appears in 'Open with' (not set as the default).", "フォト ビューアー: 一瞬で開き、矢印キーでフォルダー内を移動し、EXIF の回転情報に対応します。「プログラムから開く」に表示されます (既定にはなりません)。", "Visualizador de fotos: abre na hora, percorre a pasta com as setas e respeita a rotação EXIF. Aparece em 'Abrir com' (não vira o padrão).", "图片查看器：瞬间打开，用方向键浏览整个文件夹，遵循 EXIF 旋转信息。会出现在「打开方式」里（不会设为默认程序）。"),
        warn: Tr("Программа добавляется в «Открыть с помощью» для jpg, png, bmp, gif, tiff, webp, heic, avif. Приложением по умолчанию её делаете вы сами в Параметрах.", "The program is added to 'Open with' for jpg, png, bmp, gif, tiff, webp, heic, avif. You make it the default app yourself in Settings.", "jpg、png、bmp、gif、tiff、webp、heic、avif の「プログラムから開く」にプログラムが追加されます。既定のアプリにするのは設定で自分で行ってください。", "O programa é adicionado a 'Abrir com' para jpg, png, bmp, gif, tiff, webp, heic e avif. Você mesmo o define como app padrão nas Configurações.", "程序会被加入 jpg、png、bmp、gif、tiff、webp、heic、avif 的「打开方式」。要不要设为默认应用，由你在「设置」里决定。"),
        installed: || pv_dir().join("photoview.exe").is_file(),
        actions: Some((pv_install, pv_uninstall)),
        settings: false,
        bulk: true,
        glyph: "\u{E91B}", // picture
    },
    Plugin {
        name: "rust-settings",
        title: Tr("Параметры", "Settings", "設定", "Configurações", "设置"),
        group: APPS,
        desc: Tr("Параметры на Rust: экран (разрешение, частота), звук (громкость), тема, о системе. Win+I и меню панели открывают их, а не Параметры Windows, поэтому Проводник не нужен. Остальные разделы открывают системные.", "Settings in Rust: display (resolution, refresh rate), sound (volume), theme, about. Win+I and the bar menus open it instead of Windows Settings, so Explorer is not needed. Other pages open the system ones.", "Rust 製の設定: ディスプレイ (解像度、リフレッシュ レート)、サウンド (音量)、テーマ、バージョン情報。Win+I とバーのメニューが Windows の設定の代わりにこれを開くため、エクスプローラーは不要です。その他のページはシステムの設定を開きます。", "Configurações em Rust: tela (resolução, taxa de atualização), som (volume), tema, sobre. Win+I e os menus da barra a abrem no lugar das Configurações do Windows, então o Explorer não é necessário. As outras páginas abrem as do sistema.", "用 Rust 写的设置：显示（分辨率、刷新率）、声音（音量）、主题、关于。Win+I 和栏上的菜单会打开它而不是 Windows 设置，因此不需要资源管理器。其它页面仍然打开系统自带的。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык «WinRust Settings» в меню Пуск. Win+I начинает открывать их; удалите плагин, и всё вернётся.", "Nothing in the system is changed: a file in Program Files and a 'WinRust Settings' Start menu shortcut. Win+I starts opening this window; uninstall the plugin and it goes back.", "システムは何も変更されません: Program Files 内のファイルと、スタート メニューの「WinRust Settings」ショートカットのみです。Win+I でこのウィンドウが開くようになります。プラグインをアンインストールすると元に戻ります。", "Nada no sistema é alterado: um arquivo em Program Files e um atalho 'WinRust Settings' no menu Iniciar. O Win+I passa a abrir esta janela; desinstale o plugin e ele volta ao normal.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个「WinRust Settings」开始菜单快捷方式。Win+I 会开始打开这个窗口；卸载插件后就会恢复原状。"),
        installed: || st_dir().join("rust-settings.exe").is_file(),
        actions: Some((st_install, st_uninstall)),
        settings: false,
        bulk: true,
        glyph: "\u{E713}", // settings
    },
    Plugin {
        name: "rust-shortcuts",
        title: Tr("Горячие клавиши", "Shortcuts", "ショートカット", "Atalhos", "快捷键设置"),
        group: APPS,
        desc: Tr("Настройка горячих клавиш для всех установленных программ WinRust: глобальные и внутри окон, с проверкой конфликтов.", "Shortcut settings for every installed WinRust tool: global and in-window keys, with conflict checks.", "インストール済みのすべての WinRust ツールのショートカット設定: グローバルとウィンドウ内、競合チェック付き。", "Configuração de atalhos para todos os programas da WinRust instalados: globais e por janela, com detecção de conflitos.", "为所有已安装的 WinRust 工具调整快捷键：涵盖全局热键与窗口内快捷键，并支持冲突检测。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык «WinRust Shortcuts» в меню Пуск.", "Nothing in the system is changed: a file in Program Files and a 'WinRust Shortcuts' Start menu shortcut.", "システムは何も変更されません: Program Files 内のファイルと、スタート メニューの「WinRust Shortcuts」ショートカットのみです。", "Nada no sistema é alterado: um arquivo em Program Files e um atalho 'WinRust Shortcuts' no menu Iniciar.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个「WinRust Shortcuts」开始菜单快捷方式。"),
        installed: || ks_dir().join("rust-shortcuts.exe").is_file(),
        actions: Some((ks_install, ks_uninstall)),
        settings: false,
        bulk: true,
        glyph: "\u{E765}", // keyboard
    },
    Plugin {
        name: "rust-network",
        title: Tr("Монитор сети", "Network monitor", "ネットワーク モニター", "Monitor de rede", "网络监视器"),
        group: APPS,
        desc: Tr("Показывает, какие программы куда подключаются, и может заблокировать любую из них через брандмауэр Windows.", "Shows which programs connect where, and can block any of them through Windows Firewall.", "どのプログラムがどこに接続しているかを表示し、Windows ファイアウォールで個別にブロックできます。", "Mostra quais programas se conectam e para onde, e pode bloquear qualquer um deles pelo Firewall do Windows.", "显示哪些程序连接到哪里，并可通过 Windows 防火墙阻止其中任何一个。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык в меню Пуск.", "Nothing in the system is changed: a file in Program Files and a Start menu shortcut.", "システムは何も変更されません: Program Files 内のファイルとスタート メニューのショートカットのみです。", "Nada no sistema é alterado: um arquivo em Program Files e um atalho no menu Iniciar.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个开始菜单快捷方式。"),
        installed: || small_installed("rust-network"),
        actions: Some((
            || small_install("rust-network"),
            || small_uninstall("rust-network"),
        )),
        settings: false,
        bulk: true,
        glyph: "\u{E774}",
    },
    Plugin {
        name: "rust-apps",
        title: Tr("Удаление программ", "App uninstaller", "アプリのアンインストール", "Desinstalador de apps", "应用卸载器"),
        group: APPS,
        desc: Tr("Удаляет программу её собственным деинсталлятором, затем показывает оставшиеся папки и записи реестра. Удаляется только отмеченное.", "Removes a program with its own uninstaller, then lists the folders and registry entries it left behind. Only what you tick is deleted.", "プログラムを付属のアンインストーラーで削除し、残ったフォルダーとレジストリ項目を一覧表示します。チェックしたものだけを削除します。", "Remove um programa com o desinstalador dele e lista as pastas e entradas do Registro que sobraram. Só o que você marcar é excluído.", "用程序自带的卸载程序将其移除，然后列出残留的文件夹和注册表项。只删除你勾选的内容。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык в меню Пуск.", "Nothing in the system is changed: a file in Program Files and a Start menu shortcut.", "システムは何も変更されません: Program Files 内のファイルとスタート メニューのショートカットのみです。", "Nada no sistema é alterado: um arquivo em Program Files e um atalho no menu Iniciar.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个开始菜单快捷方式。"),
        installed: || small_installed("rust-apps"),
        actions: Some((
            || small_install("rust-apps"),
            || small_uninstall("rust-apps"),
        )),
        settings: false,
        bulk: true,
        glyph: "\u{E7B8}",
    },
    Plugin {
        name: "rust-startup",
        title: Tr("Автозагрузка", "Startup manager", "スタートアップ管理", "Gerenciador de inicialização", "启动项管理"),
        group: APPS,
        desc: Tr("Вся автозагрузка в одном месте: реестр, папки, задания, службы. Любую запись можно выключить и включить обратно; о новой придёт уведомление.", "Everything that starts with Windows in one place: registry, folders, tasks, services. Any entry can be switched off and on again; a note tells you about a new one.", "Windows と一緒に起動するものを一か所に: レジストリ、フォルダー、タスク、サービス。どの項目もオフにして元に戻せ、新しい項目は通知されます。", "Tudo o que inicia com o Windows em um só lugar: Registro, pastas, tarefas, serviços. Qualquer item pode ser desligado e religado; um aviso informa quando surge um novo.", "随 Windows 启动的所有内容集中在一处：注册表、文件夹、任务、服务。任何一项都可关闭并重新开启；出现新项时会通知你。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык в меню Пуск.", "Nothing in the system is changed: a file in Program Files and a Start menu shortcut.", "システムは何も変更されません: Program Files 内のファイルとスタート メニューのショートカットのみです。", "Nada no sistema é alterado: um arquivo em Program Files e um atalho no menu Iniciar.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个开始菜单快捷方式。"),
        installed: || small_installed("rust-startup"),
        actions: Some((
            || small_install("rust-startup"),
            || small_uninstall("rust-startup"),
        )),
        settings: false,
        bulk: true,
        glyph: "\u{E7E8}",
    },
    Plugin {
        name: "rust-color",
        title: Tr("Пипетка", "Colour picker", "カラー ピッカー", "Seletor de cores", "取色器"),
        group: APPS,
        desc: Tr("Берёт цвет любой точки экрана под лупой и копирует его как HEX, RGB, HSL и другие; помнит последние цвета.", "Picks the colour of any point on the screen under a magnifier and copies it as HEX, RGB, HSL and more; remembers the last colours.", "画面上の任意の点の色を拡大鏡で取得し、HEX、RGB、HSL などでコピーします。最近の色を記憶します。", "Captura a cor de qualquer ponto da tela com uma lupa e copia em HEX, RGB, HSL e outros; lembra as últimas cores.", "在放大镜下拾取屏幕任意一点的颜色，并以 HEX、RGB、HSL 等格式复制；记住最近的颜色。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык в меню Пуск.", "Nothing in the system is changed: a file in Program Files and a Start menu shortcut.", "システムは何も変更されません: Program Files 内のファイルとスタート メニューのショートカットのみです。", "Nada no sistema é alterado: um arquivo em Program Files e um atalho no menu Iniciar.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个开始菜单快捷方式。"),
        installed: || small_installed("rust-color"),
        actions: Some((
            || small_install("rust-color"),
            || small_uninstall("rust-color"),
        )),
        settings: false,
        bulk: true,
        glyph: "\u{EF3C}",
    },
    Plugin {
        name: "rust-convert",
        title: Tr("Конвертер", "Converter", "コンバーター", "Conversor", "格式转换器"),
        group: APPS,
        desc: Tr("Переводит видео, звук и картинки в другие форматы: окно для FFmpeg с готовыми наборами и всеми настройками, размер файла по желанию, обрезка, GIF, субтитры, склейка. FFmpeg ставится отдельно, одним нажатием.", "Turns video, sound and pictures into other formats: a window for FFmpeg with ready choices and every option, a wanted file size, cutting, GIF, subtitles, joining. FFmpeg is installed separately, with one click.", "動画、音声、画像を別の形式に変換します。FFmpeg のためのウィンドウで、用意された設定とすべてのオプション、目標ファイル サイズ、切り取り、GIF、字幕、結合に対応します。FFmpeg は別途、ワンクリックでインストールします。", "Converte vídeo, som e imagens para outros formatos: uma janela para o FFmpeg com escolhas prontas e todas as opções, tamanho de arquivo desejado, corte, GIF, legendas, junção. O FFmpeg é instalado à parte, com um clique.", "把视频、声音和图片转换成其他格式：FFmpeg 的图形窗口，提供现成方案和全部选项，可指定文件大小、剪切、制作 GIF、添加字幕、合并。FFmpeg 需单独安装，一键即可。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык в меню Пуск.", "Nothing in the system is changed: a file in Program Files and a Start menu shortcut.", "システムは何も変更されません: Program Files 内のファイルとスタート メニューのショートカットのみです。", "Nada no sistema é alterado: um arquivo em Program Files e um atalho no menu Iniciar.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个开始菜单快捷方式。"),
        installed: || small_installed("rust-convert"),
        actions: Some((
            || small_install("rust-convert"),
            || small_uninstall("rust-convert"),
        )),
        settings: false,
        bulk: true,
        glyph: "\u{E8AB}",
    },
    Plugin {
        name: "rust-manual",
        title: Tr("Справочник WinRust", "WinRust Manual", "WinRust マニュアル", "Manual do WinRust", "WinRust 手册"),
        group: APPS,
        desc: Tr("Запускает все программы WinRust из одного окна и объясняет то, у чего окна нет: панель, поиск, снимки экрана, горячие клавиши. Со значком на рабочем столе, для первых дней.", "Starts every WinRust program from one window and explains the parts without a window: the bar, search, screenshots, shortcuts. With an icon on the desktop, for the first days.", "WinRust のすべてのプログラムを 1 つのウィンドウから起動し、ウィンドウのない機能 (バー、検索、スクリーンショット、ショートカット) を説明します。デスクトップにアイコンを置き、使い始めの数日を助けます。", "Abre todos os programas do WinRust em uma só janela e explica as partes que não têm janela: a barra, a pesquisa, as capturas de tela, os atalhos. Com um ícone na área de trabalho, para os primeiros dias.", "在一个窗口中启动所有 WinRust 程序，并讲解没有窗口的部分：任务栏、搜索、截图、快捷键。桌面上有图标，适合刚开始使用的几天。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files, ярлык в меню Пуск и значок на рабочем столе.", "Nothing in the system is changed: a file in Program Files, a Start menu shortcut and an icon on the desktop.", "システムは何も変更されません: Program Files 内のファイル、スタート メニューのショートカット、デスクトップのアイコンのみです。", "Nada no sistema é alterado: um arquivo em Program Files, um atalho no menu Iniciar e um ícone na área de trabalho.", "不更改系统里的任何东西：只在 Program Files 里放一个文件，并建一个开始菜单快捷方式和一个桌面图标。"),
        installed: || small_installed("rust-manual"),
        actions: Some((
            || small_install("rust-manual"),
            || small_uninstall("rust-manual"),
        )),
        settings: false,
        bulk: true,
        glyph: "\u{E897}",
    },
    Plugin {
        name: "rust-notes",
        title: Tr("Заметки и Markdown", "Notes and Markdown", "ノートと Markdown", "Notas e Markdown", "笔记与 Markdown"),
        group: APPS,
        desc: Tr("Тетради с разделами и страницами в одном окне: картинки, таблицы, задачи и поиск по всему, сохраняется по мере ввода. Тот же лёгкий редактор открывает файлы Markdown и показывает их оформленными прямо при наборе.", "Notebooks with sections and pages in one window: pictures, tables, tasks and a search over everything, saved as you type. The same light editor opens Markdown files and shows them formatted while you write.", "セクションとページを持つノートブックを 1 つのウィンドウで: 画像、表、タスク、全体検索、入力しながら自動保存。同じ軽量エディターで Markdown ファイルも開け、書きながら整形表示します。", "Cadernos com seções e páginas em uma só janela: imagens, tabelas, tarefas e pesquisa em tudo, salvos enquanto você digita. O mesmo editor leve abre arquivos Markdown e os mostra formatados enquanto você escreve.", "在一个窗口中管理带分区和页面的笔记本：图片、表格、任务和全文搜索，边输入边保存。同一个轻量编辑器也能打开 Markdown 文件，并在书写时直接显示排版效果。"),
        warn: Tr("Файл в Program Files, два ярлыка в меню Пуск и строка «WinRust Markdown» в «Открыть с помощью». Страницы хранятся в Документах обычными файлами .md; при удалении они остаются.", "A file in Program Files, two Start menu shortcuts and a 'WinRust Markdown' entry in 'Open with'. The pages are plain .md files in Documents; uninstalling leaves them there.", "Program Files 内のファイル、スタート メニューのショートカット 2 つ、「プログラムから開く」の「WinRust Markdown」のみです。ページはドキュメント内の普通の .md ファイルで、アンインストールしても残ります。", "Um arquivo em Program Files, dois atalhos no menu Iniciar e a entrada 'WinRust Markdown' em 'Abrir com'. As páginas são arquivos .md comuns em Documentos; desinstalar as deixa lá.", "Program Files 里的一个文件、两个开始菜单快捷方式，以及「打开方式」中的「WinRust Markdown」。页面是「文档」中的普通 .md 文件，卸载后仍会保留。"),
        installed: || small_installed("rust-notes"),
        actions: Some((
            || small_install("rust-notes"),
            || small_uninstall("rust-notes"),
        )),
        settings: false,
        bulk: true,
        glyph: "\u{E70B}",
    },
    Plugin {
        name: "rust-pdf",
        title: Tr("PDF и сканер", "PDF and scanner", "PDF とスキャナー", "PDF e scanner", "PDF 与扫描"),
        group: APPS,
        desc: Tr("Лёгкий просмотр PDF с поиском, пометками, вымарыванием, перестановкой страниц, паролями и печатью; сканирует с сетевых и подключённых сканеров прямо в PDF, при желании с распознаванием текста.", "A light PDF reader with search, marks, black-out, page sorting, passwords and printing; scans from network and connected scanners straight into a PDF, with text recognition if you want it.", "軽量な PDF リーダー: 検索、注釈、墨消し、ページの並べ替え、パスワード、印刷。ネットワークや接続済みのスキャナーから直接 PDF に取り込み、必要なら文字認識も行います。", "Um leitor de PDF leve com pesquisa, marcações, tarja preta, organização de páginas, senhas e impressão; digitaliza de scanners de rede ou conectados direto para PDF, com reconhecimento de texto se você quiser.", "轻量 PDF 阅读器：搜索、标注、涂黑、页面排序、密码和打印；可从网络或已连接的扫描仪直接扫描为 PDF，并可选文字识别。"),
        warn: Tr("Файл в Program Files, ярлык в меню Пуск и строка «WinRust PDF» в «Открыть с помощью». Программой по умолчанию она не становится: это выбираете вы.", "A file in Program Files, a Start menu shortcut and a 'WinRust PDF' entry in 'Open with'. It does not make itself the default program: that stays your choice.", "Program Files 内のファイル、スタート メニューのショートカット、「プログラムから開く」の「WinRust PDF」のみです。既定のアプリにはなりません。選ぶのはあなたです。", "Um arquivo em Program Files, um atalho no menu Iniciar e a entrada 'WinRust PDF' em 'Abrir com'. Ele não se torna o programa padrão: a escolha continua sendo sua.", "Program Files 里的一个文件、一个开始菜单快捷方式，以及「打开方式」中的「WinRust PDF」。它不会自行成为默认程序：由你决定。"),
        installed: || small_installed("rust-pdf"),
        actions: Some((
            || small_install("rust-pdf"),
            || small_uninstall("rust-pdf"),
        )),
        settings: false,
        bulk: true,
        glyph: "\u{EA90}",
    },
    Plugin {
        name: "rust-explorer-app",
        title: Tr("Файловый менеджер", "File manager", "ファイル マネージャー", "Gerenciador de arquivos", "文件管理器"),
        group: APPS,
        desc: Tr("Только файловый менеджер rust-explorer: ярлык «WinRust Explorer» в меню Пуск рядом с обычной панелью задач Windows. Проводник не заменяется, topbar не нужен.", "Just the rust-explorer file manager: a 'WinRust Explorer' Start menu shortcut next to the regular Windows taskbar. Explorer is not replaced, topbar is not needed.", "ファイル マネージャー rust-explorer のみ: 通常の Windows タスク バーと一緒に使える「WinRust Explorer」のスタート メニュー ショートカットです。エクスプローラーは置き換えず、topbar も不要です。", "Só o gerenciador de arquivos rust-explorer: um atalho 'WinRust Explorer' no menu Iniciar, ao lado da barra de tarefas normal do Windows. O Explorer não é substituído e o topbar não é necessário.", "仅安装 rust-explorer 文件管理器：在开始菜单中添加「WinRust Explorer」快捷方式，与常规 Windows 任务栏一起使用。不替换资源管理器，也不需要 topbar。"),
        warn: Tr("Ничего системного не меняется: файл в Program Files и ярлык в меню Пуск.", "Nothing in the system changes: a file in Program Files and a Start menu shortcut.", "システムは何も変更しません: Program Files のファイルとスタート メニューのショートカットだけです。", "Nada no sistema muda: um arquivo em Arquivos de Programas e um atalho no menu Iniciar.", "不更改任何系统设置：仅在 Program Files 中放置文件并添加开始菜单快捷方式。"),
        installed: || files_dir().join(FILES_EXE).is_file(),
        actions: Some((files_install, files_uninstall)),
        settings: false,
        bulk: false, // an extra: never part of "install everything"
        glyph: "\u{E8B7}", // folder
    },
    Plugin {
        name: "wintools",
        title: Tr("Блокнот, Калькулятор и др.", "Notepad, Calculator & co.", "メモ帳、電卓など", "Bloco de Notas, Calculadora e mais", "记事本、计算器等"),
        group: REPLACE,
        desc: Tr("Свои Блокнот, Калькулятор, редактор реестра, Просмотр событий, Диспетчер устройств, Управление дисками, плеер, Рисование, «Не давать уснуть», редактор hosts и переменных, здоровье дисков и уведомления: ярлыки «WinRust …» в меню Пуск.", "Own Notepad, Calculator, Registry Editor, Event Viewer, Device Manager, Disk Management, media player, Paint, keep awake, hosts and environment editor, drive health and notifications: 'WinRust ...' Start menu shortcuts.", "独自のメモ帳、電卓、レジストリ エディター、イベント ビューアー、デバイス マネージャー、ディスクの管理、メディア プレーヤー、ペイント、スリープ防止、hosts と環境変数のエディター、ドライブの健康状態、通知: スタート メニューの「WinRust …」ショートカットです。", "Bloco de Notas, Calculadora, Editor do Registro, Visualizador de Eventos, Gerenciador de Dispositivos, Gerenciamento de Disco, player, Paint, manter acordado, editor do hosts e variáveis, saúde dos discos e notificações próprios: atalhos 'WinRust ...' no menu Iniciar.", "自带的记事本、计算器、注册表编辑器、事件查看器、设备管理器、磁盘管理、媒体播放器、画图、保持唤醒、hosts 与环境变量编辑器、磁盘健康和通知：开始菜单中的「WinRust …」快捷方式。"),
        warn: Tr("Блокнот, Калькулятор, regedit, Просмотр событий, Диспетчер устройств, Управление дисками и Windows Media Player будут ЗАМЕНЕНЫ на программы WinRust (через реестр, системные файлы не меняются). Удаление wintools всё возвращает.", "Notepad, Calculator, regedit, Event Viewer, Device Manager, Disk Management and Windows Media Player will be REPLACED by the WinRust ones (through the registry, system files stay). Uninstalling wintools brings them back.", "メモ帳、電卓、regedit、イベント ビューアー、デバイス マネージャー、ディスクの管理、Windows Media Player は WinRust のものに置き換えられます (レジストリ経由、システム ファイルは変更しません)。wintools を削除すると元に戻ります。", "Bloco de Notas, Calculadora, regedit, Visualizador de Eventos, Gerenciador de Dispositivos, Gerenciamento de Disco e Windows Media Player serão SUBSTITUÍDOS pelos do WinRust (pelo registro, os arquivos do sistema não mudam). Desinstalar o wintools restaura tudo.", "记事本、计算器、regedit、事件查看器、设备管理器、磁盘管理和 Windows Media Player 将被 WinRust 版本替换（通过注册表，系统文件不变）。卸载 wintools 即可恢复。"),
        installed: || wt_dir().join("wintools.exe").is_file(),
        actions: Some((wt_install, wt_uninstall)),
        settings: false,
        bulk: false, // new and barely tried: only on request
        glyph: "\u{E71D}", // apps
    },
    Plugin {
        name: "debloat",
        title: Tr("Отключить лишнее", "Turn off the junk", "不要な機能をオフ", "Desativar o lixo", "关闭多余功能"),
        group: CLEANUP,
        desc: Tr("Отключает мусор Windows: телеметрию, Copilot, Recall, рекламу в Пуске, фон Edge. Только обратимое, старые значения запоминаются.", "Disables Windows junk: telemetry, Copilot, Recall, Start menu ads, the Edge background. Reversible changes only, old values are remembered.", "Windows の不要なものを無効にします: テレメトリ、Copilot、Recall、スタート メニューの広告、Edge のバックグラウンド動作。元に戻せる変更のみで、元の値は記憶されます。", "Desativa o lixo do Windows: telemetria, Copilot, Recall, anúncios no menu Iniciar, o segundo plano do Edge. Apenas alterações reversíveis; os valores antigos são lembrados.", "关闭 Windows 的垃圾功能：遥测、Copilot、Recall、开始菜单广告、后台 Edge。只做可逆的改动，旧值会被记住。"),
        warn: Tr("Будут ОТКЛЮЧЕНЫ несколько служб (телеметрия, карты, отчёты об ошибках, диагностика и средства устранения неполадок, AI Fabric) и выставлены политики реестра (Copilot, Recall, реклама, фон Edge; Edge покажет «управляется организацией»). Старые значения сохраняются, uninstall debloat возвращает всё. Приложения не удаляются.", "Several services will be DISABLED (telemetry, maps, error reporting, diagnostics and troubleshooters, AI Fabric) and registry policies set (Copilot, Recall, ads, Edge background; Edge will show 'managed by your organization'). Old values are saved, uninstall debloat restores everything. No apps are removed.", "いくつかのサービス (テレメトリ、マップ、エラー報告、診断とトラブルシューティング ツール、AI Fabric) が無効になり、レジストリ ポリシー (Copilot、Recall、広告、Edge のバックグラウンド動作) が設定されます (Edge には「組織によって管理されています」と表示されます)。元の値は保存され、debloat をアンインストールするとすべて元に戻ります。アプリは削除されません。", "Vários serviços serão DESATIVADOS (telemetria, mapas, relatório de erros, diagnósticos e solucionadores de problemas, AI Fabric) e políticas de registro serão definidas (Copilot, Recall, anúncios, segundo plano do Edge; o Edge mostrará 'gerenciado pela sua organização'). Os valores antigos são salvos; desinstalar o debloat restaura tudo. Nenhum app é removido.", "将停用若干服务（遥测、地图、错误报告、诊断与疑难解答、AI Fabric），并设置注册表策略（Copilot、Recall、广告、后台 Edge；Edge 会显示「由你的组织管理」）。旧值会被保存，卸载 debloat 会全部还原。不会删除任何应用。"),
        installed: || db_dir().join("debloat.exe").is_file(),
        actions: Some((db_install, db_uninstall)),
        settings: false,
        bulk: false, // changes system behaviour: only on request, never as part of "install everything"
        glyph: "\u{EA18}", // shield
    },
    Plugin {
        name: "purge",
        title: Tr("Удалить приложения", "Remove apps", "アプリを削除", "Remover apps", "移除应用"),
        group: CLEANUP,
        desc: Tr("БЕЗВОЗВРАТНО удаляет предустановленный мусор, как Tiny11: Clipchamp, Новости, Погода, Xbox-оверлеи, Teams, Cortana, виджеты, Skype, Solitaire и др., а также задачи телеметрии. Отката нет.", "PERMANENTLY removes the bundled junk like Tiny11 does: Clipchamp, News, Weather, Xbox overlays, Teams, Cortana, Widgets, Skype, Solitaire and more, plus telemetry tasks. There is no undo.", "Tiny11 のように、プリインストールの不要なアプリを完全に削除します: Clipchamp、ニュース、天気、Xbox オーバーレイ、Teams、Cortana、ウィジェット、Skype、ソリティアなどと、テレメトリ タスク。元に戻すことはできません。", "Remove DE VEZ o lixo pré-instalado, como o Tiny11 faz: Clipchamp, Notícias, Clima, sobreposições do Xbox, Teams, Cortana, Widgets, Skype, Paciência e mais, além de tarefas de telemetria. Não há como desfazer.", "像 Tiny11 那样永久移除捆绑的垃圾：Clipchamp、新闻、天气、Xbox 覆盖层、Teams、Cortana、小组件、Skype、纸牌等等，还有遥测任务。无法撤销。"),
        warn: Tr("НЕОБРАТИМО: приложения будут удалены для всех пользователей и из образа (новые пользователи их тоже не получат), задачи телеметрии удалены. Вернуть можно только из Store или winget. Магазин, Параметры, Пуск, Калькулятор, Фото и среды выполнения не затрагиваются. OneDrive и Edge не входят: purge.exe --apply --onedrive --edge. Сначала посмотрите список: purge.exe без параметров ничего не меняет.", "IRREVERSIBLE: apps are removed for all users and from the image (new users will not get them), telemetry tasks are deleted. They come back only from the Store or winget. The Store, Settings, Start, Calculator, Photos and runtimes are not touched. OneDrive and Edge are not included: purge.exe --apply --onedrive --edge. Look at the list first: purge.exe with no arguments changes nothing.", "元に戻せません: アプリはすべてのユーザーから、およびイメージから削除され (新しいユーザーにも入りません)、テレメトリ タスクも削除されます。復活するのは Store または winget からのみです。Store、設定、スタート、電卓、フォト、ランタイムは対象外です。OneDrive と Edge は含まれません: purge.exe --apply --onedrive --edge。まず一覧を確認してください: 引数なしの purge.exe は何も変更しません。", "IRREVERSÍVEL: os apps são removidos para todos os usuários e da imagem (novos usuários não os receberão) e as tarefas de telemetria são excluídas. Eles só voltam pela Store ou pelo winget. A Store, as Configurações, o Iniciar, a Calculadora, o Fotos e os runtimes não são afetados. OneDrive e Edge não estão incluídos: purge.exe --apply --onedrive --edge. Veja a lista primeiro: o purge.exe sem argumentos não altera nada.", "不可逆：应用会对所有用户并从镜像中移除（新用户也不会再得到它们），遥测任务会被删除。只能从应用商店或 winget 装回来。应用商店、设置、开始菜单、计算器、照片和运行库不受影响。不包括 OneDrive 和 Edge：`purge.exe --apply --onedrive --edge`。先看清单：不带参数的 purge.exe 不会改动任何东西。"),
        installed: || pu_dir().join("purge.exe").is_file(),
        actions: Some((pu_install, pu_uninstall)),
        settings: false,
        bulk: false, // destructive and permanent: only on request, never as part of "install everything"
        glyph: "\u{E74D}", // delete
    },
];
