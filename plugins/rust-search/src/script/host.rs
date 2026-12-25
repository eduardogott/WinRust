use super::*;

// ---------------------------------------------------------------- the host: what the sandbox may reach

/// A window as scripts see it.
#[derive(Clone, Debug, Default)]
pub struct Win {
    pub hwnd: i64,
    pub title: String,
    pub app: String,
    pub pid: i64,
}

/// The desktop side of the API. rs-launcher implements it on Win32; tests and `--check` use `NullHost`.
pub trait Host: Send + Sync {
    fn open(&self, target: &str);
    fn say(&self, title: &str, text: &str);
    fn copy(&self, text: &str);
    fn paste(&self) -> String;
    fn now(&self) -> String;
    fn windows(&self) -> Vec<Win>;
    fn active(&self) -> Option<Win>;
    /// focus, close, minimize, maximize, restore, snap (side in `arg`), move (`nums` = x, y, w, h)
    fn win_op(&self, hwnd: i64, op: &str, arg: &str, nums: [i64; 4]) -> bool;
    fn cpu(&self) -> f64;
    fn ram(&self) -> f64;
    fn battery(&self) -> i64;
    /// play_pause, next, previous, volume_up, volume_down, mute
    fn media(&self, op: &str);
    fn keys(&self, combo: &str) -> bool;
    fn type_text(&self, text: &str);
    fn fetch(&self, url: &str) -> Option<String>;
}

/// Does nothing: for `--check` and the store's check before installing.
pub struct NullHost;
impl Host for NullHost {
    fn open(&self, _: &str) {}
    fn say(&self, _: &str, _: &str) {}
    fn copy(&self, _: &str) {}
    fn paste(&self) -> String {
        String::new()
    }
    fn now(&self) -> String {
        "2026-01-01 00:00:00".into()
    }
    fn windows(&self) -> Vec<Win> {
        vec![]
    }
    fn active(&self) -> Option<Win> {
        None
    }
    fn win_op(&self, _: i64, _: &str, _: &str, _: [i64; 4]) -> bool {
        false
    }
    fn cpu(&self) -> f64 {
        0.0
    }
    fn ram(&self) -> f64 {
        0.0
    }
    fn battery(&self) -> i64 {
        -1
    }
    fn media(&self, _: &str) {}
    fn keys(&self, _: &str) -> bool {
        false
    }
    fn type_text(&self, _: &str) {}
    fn fetch(&self, _: &str) -> Option<String> {
        None
    }
}

/// What `open()` may open: web pages, Windows settings pages, shell folders, existing folders and documents. Never a
/// program or a script (an .exe, a shortcut, a .bat ...): a script mod must not be able to run code outside the sandbox.
pub fn may_open(t: &str) -> bool {
    let l = t.trim().to_ascii_lowercase();
    if l.starts_with("https://") || l.starts_with("http://") || l.starts_with("ms-settings:") {
        return true;
    }
    if let Some(folder) = l.strip_prefix("shell:") {
        // a folder's name only: shell:System\cmd.exe and shell:AppsFolder\... start programs
        return !folder.is_empty() && folder.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ');
    }
    // no UNC (merely looking at it logs on to that server), no stream names, no trailing dot Windows would drop
    let slash = |c: &&u8| matches!(**c, b'\\' | b'/');
    if l.as_bytes().iter().take(2).filter(slash).count() == 2 || l.ends_with('.') || l.get(2..).is_some_and(|r| r.contains(':')) {
        return false;
    }
    const RUNS: &[&str] = &[
        "exe", "com", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "msi", "msp", "scr", "pif", "lnk", "url", "reg", "hta", "cpl", "msc", "jar", "appref-ms", "application", "settingcontent-ms", "library-ms", "search-ms", "py", "pyw", "ws", "diagcab",
    ];
    let p = std::path::Path::new(t.trim());
    p.is_absolute() && (p.is_dir() || (p.is_file() && p.extension().is_some_and(|e| !RUNS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))))
}

// ---------------------------------------------------------------- permissions

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Perms {
    pub clipboard: bool,
    pub search: bool, // `search q { .. }`: it is given what is typed into the search card
    pub windows: bool,
    pub system: bool,
    pub keyboard: bool,
    pub net: Vec<String>, // hosts `fetch` may reach
}

/// `// permissions: clipboard, windows, net:api.example.com other.org` from the head comment.
pub fn perms_of(src: &str) -> Perms {
    let mut p = Perms::default();
    let Some(line) = header(src, "permissions") else { return p };
    let mut net = false;
    for w in line.split([',', ' ']).map(str::trim).filter(|w| !w.is_empty()) {
        let w = w.to_ascii_lowercase();
        match w.split_once(':') {
            Some(("net", h)) => {
                net = true;
                if !h.is_empty() {
                    p.net.push(h.to_string());
                }
            }
            _ if w == "clipboard" => p.clipboard = true,
            _ if w == "search" => p.search = true,
            _ if w == "windows" => p.windows = true,
            _ if w == "system" => p.system = true,
            _ if w == "keyboard" => p.keyboard = true,
            _ if net && w.contains('.') => p.net.push(w), // further hosts after net:
            _ => net = false,
        }
    }
    p
}

impl Perms {
    /// What such a mod remembers can hold passwords or searches: its memory file is sealed.
    pub fn private(&self) -> bool {
        self.clipboard || self.search
    }

    /// One line per permission, in words, for the store's install dialog.
    pub fn describe(&self) -> Vec<String> {
        let mut v = vec![];
        if self.clipboard {
            v.push(t!("буфер обмена: читать и менять", "clipboard: read and change", ja: "クリップボード: 読み取りと変更", pt: "área de transferência: ler e alterar", zh: "剪贴板：读取和修改", es: "portapapeles: leer y cambiar", de: "Zwischenablage: lesen und ändern", fr: "presse-papiers : lire et modifier", tr: "pano: oku ve değiştir", tw: "剪貼簿：讀取與修改", uk: "буфер обміну: читати та змінювати").to_string());
        }
        if self.search {
            v.push(t!("поиск: видит всё, что вы набираете в поиске, и добавляет свои строки", "search: sees everything you type into the search card and adds rows", ja: "検索: 検索カードに入力した内容をすべて見て、行を追加", pt: "busca: vê tudo o que você digita na busca e adiciona linhas", zh: "搜索：可看到你在搜索框中输入的所有内容，并添加结果行", es: "búsqueda: ve todo lo que escribe en la búsqueda y añade filas", de: "Suche: sieht alles, was Sie in die Suche eingeben, und fügt Zeilen hinzu", fr: "recherche : voit tout ce que vous tapez dans la recherche et ajoute des lignes", tr: "arama: aramaya yazdığınız her şeyi görür ve satır ekler", tw: "搜尋：可看到您在搜尋框輸入的所有內容，並加入結果列", ko: "검색: 검색창에 입력하는 모든 내용을 보고 행을 추가", uk: "пошук: бачить усе, що ви вводите в пошуку, і додає свої рядки").to_string());
        }
        if self.windows {
            v.push(t!("окна: видеть, переключать, двигать и закрывать", "windows: see, switch, move and close", ja: "ウィンドウ: 表示、切り替え、移動、閉じる", pt: "janelas: ver, alternar, mover e fechar", zh: "窗口：查看、切换、移动和关闭", es: "ventanas: ver, cambiar, mover y cerrar", de: "Fenster: ansehen, wechseln, verschieben und schließen", fr: "fenêtres : afficher, basculer, déplacer et fermer", tr: "pencereler: gör, değiştir, taşı ve kapat", tw: "視窗：檢視、切換、移動與關閉", uk: "вікна: бачити, перемикати, переміщувати й закривати").to_string());
        }
        if self.system {
            v.push(t!("система: процессор, память, батарея, громкость и музыка", "system: CPU, memory, battery, volume and media", ja: "システム: CPU、メモリ、バッテリー、音量、メディア", pt: "sistema: CPU, memória, bateria, volume e mídia", zh: "系统：CPU、内存、电池、音量和媒体", es: "sistema: CPU, memoria, batería, volumen y multimedia", de: "System: CPU, Arbeitsspeicher, Akku, Lautstärke und Medien", fr: "système : processeur, mémoire, batterie, volume et médias", tr: "sistem: CPU, bellek, pil, ses ve medya", tw: "系統：CPU、記憶體、電池、音量與媒體", uk: "система: процесор, пам'ять, батарея, гучність і медіа").to_string());
        }
        if self.keyboard {
            v.push(t!("клавиатура: нажимать клавиши и печатать за вас, сокращения. Так можно и запустить программу: ставьте, только если доверяете автору", "keyboard: press keys and type for you, text expansions. That way it can also start programs: install it only if you trust the author", ja: "キーボード: 代わりにキーを押して文字を入力、テキスト展開。これによりプログラムの起動も可能です。作者を信頼できる場合のみインストールしてください", pt: "teclado: pressionar teclas e digitar por você, expansões de texto. Assim também pode abrir programas: instale só se confiar no autor", zh: "键盘：替你按键和输入文字、文本扩展。这样也能启动程序：仅在信任作者时安装", es: "teclado: pulsar teclas y escribir por usted, expansiones de texto. Así también puede abrir programas: instálelo solo si confía en el autor", de: "Tastatur: für Sie Tasten drücken und tippen, Textkürzel. So kann er auch Programme starten: nur installieren, wenn Sie dem Autor vertrauen", fr: "clavier : appuyer sur des touches et taper à votre place, raccourcis de texte. Il peut ainsi lancer des programmes : installez-le seulement si vous faites confiance à l’auteur", tr: "klavye: sizin yerinize tuşlara basar ve yazar, metin kısaltmaları. Böylece program da başlatabilir: yalnızca yazara güveniyorsanız yükleyin", tw: "鍵盤：代您按鍵和輸入文字、文字展開。這樣也能啟動程式：僅在信任作者時安裝", ko: "키보드: 대신 키를 누르고 글자를 입력, 텍스트 확장. 이를 통해 프로그램도 실행할 수 있으니 작성자를 신뢰할 때만 설치하세요", uk: "клавіатура: натискати клавіші й друкувати за вас, скорочення. Так можна й запустити програму: установлюйте, лише якщо довіряєте автору").to_string());
        }
        if !self.net.is_empty() {
            v.push(tf!("сеть: только {}", "network: only {}", ja: "ネットワーク: {} のみ", pt: "rede: apenas {}", zh: "网络：仅 {}", es: "red: solo {}", de: "Netzwerk: nur {}", fr: "réseau : uniquement {}", tr: "ağ: yalnızca {}", tw: "網路：僅限 {}", uk: "мережа: лише {}", self.net.join(", ")));
        }
        v
    }
}

pub(super) fn need(ok: bool, perm: &str) -> Res<()> {
    if ok {
        Ok(())
    } else {
        Err(tf!("нужно разрешение «{perm}»: добавьте в шапку мода строку // permissions: {perm}", "the permission \"{perm}\" is needed: add // permissions: {perm} to the mod's head comment", ja: "権限「{perm}」が必要です: MOD の先頭コメントに // permissions: {perm} を追加してください", pt: "é preciso a permissão \"{perm}\": adicione // permissions: {perm} ao comentário inicial do mod", zh: "需要权限“{perm}”：在模组开头注释里加上 // permissions: {perm}", es: "hace falta el permiso \"{perm}\": añade // permissions: {perm} al comentario inicial del mod", de: "Die Berechtigung „{perm}“ ist erforderlich: Fügen Sie // permissions: {perm} zum Kopfkommentar des Mods hinzu", fr: "l’autorisation « {perm} » est requise : ajoutez // permissions : {perm} au commentaire d’en-tête du mod", tr: "\"{perm}\" izni gerekiyor: modun başındaki yoruma // permissions: {perm} ekle", tw: "需要「{perm}」權限：請在模組開頭註解加入 // permissions: {perm}", uk: "потрібен дозвіл «{perm}»: додайте в заголовок мода рядок // permissions: {perm}").into())
    }
}

/// The host of an https URL, lower case.
pub(super) fn url_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    // no user@, \ or %xx: nothing curl could read differently than this does
    let (host, port) = host.split_once(':').unwrap_or((host, ""));
    (!host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && port.chars().all(|c| c.is_ascii_digit())).then(|| host.to_ascii_lowercase())
}

