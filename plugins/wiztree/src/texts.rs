//! The line at the bottom of the window.
use winrust_common::{mft::ScanIssue, shortcuts::Shortcut, t, tf};

pub(crate) fn issue_status(issues: &[ScanIssue]) -> String {
    match issues {
        [] => String::new(),
        [one] => one.message(),
        [first, rest @ ..] => format!("{} (+{})", first.message(), rest.len()),
    }
}

pub(crate) fn footer_text(status: &str, hover: Option<String>, hint: impl FnOnce() -> String) -> String {
    match hover {
        Some(s) => s,
        None if !status.is_empty() => status.to_string(),
        None => hint(),
    }
}

pub(crate) fn footer_hint(up: Shortcut, drive: Shortcut, refresh: Shortcut, delete: Shortcut, types: Shortcut, dups: Shortcut, grew: Shortcut) -> String {
    let mut parts = vec![
        t!("Щелчок: открыть папку / показать файл    Ctrl+щелчок: открыть в проводнике", "Click: open folder / show file    Ctrl+click: reveal in Explorer", ja: "クリック: フォルダーを開く / ファイルを表示    Ctrl+クリック: エクスプローラーで開く", pt: "Clique: abrir pasta / mostrar arquivo    Ctrl+clique: abrir no Explorer", zh: "单击：打开文件夹 / 定位文件    Ctrl+单击：在资源管理器中定位", es: "Clic: abrir carpeta / mostrar archivo    Ctrl+clic: mostrar en el Explorador", fr: "Clic\u{00A0}: ouvrir le dossier / afficher le fichier    Ctrl+clic\u{00A0}: afficher dans l’Explorateur", tw: "按一下：開啟資料夾／顯示檔案    Ctrl+按一下：在檔案總管中顯示", uk: "Клік: відкрити теку / показати файл    Ctrl+клік: показати в Провіднику").to_string(),
        t!("ПКМ: меню", "Right click: menu", ja: "右クリック: メニュー", pt: "Botão direito: menu", zh: "右键：菜单", es: "Clic derecho: menú", de: "Rechtsklick: Menü", fr: "Clic droit\u{00A0}: menu", tr: "Sağ tık: menü", tw: "右鍵：選單", uk: "ПКМ: меню").into(),
    ];
    if !up.is_none() {
        parts.push(tf!("{}: вверх", "{}: up", ja: "{}: 上へ", pt: "{}: subir", zh: "{}：上一层", es: "{}: subir", de: "{}: nach oben", fr: "{}\u{00A0}: remonter", tr: "{}: yukarı", tw: "{}：上一層", uk: "{}: угору", up.format()));
    }
    if !delete.is_none() {
        parts.push(tf!("{}: в корзину", "{}: to the Recycle Bin", ja: "{}: ごみ箱へ", pt: "{}: para a Lixeira", zh: "{}：移到回收站", es: "{}: a la Papelera", de: "{}: in den Papierkorb", fr: "{}\u{00A0}: vers la Corbeille", tr: "{}: Geri Dönüşüm Kutusu", tw: "{}：移至資源回收筒", uk: "{}: до кошика", delete.format()));
    }
    if !types.is_none() {
        parts.push(tf!("{}: типы файлов", "{}: file types", ja: "{}: ファイルの種類", pt: "{}: tipos de arquivo", zh: "{}：文件类型", es: "{}: tipos de archivo", de: "{}: Dateitypen", fr: "{}\u{00A0}: types de fichiers", tr: "{}: dosya türleri", tw: "{}：檔案類型", uk: "{}: типи файлів", types.format()));
    }
    if !dups.is_none() {
        parts.push(tf!("{}: дубликаты", "{}: duplicates", ja: "{}: 重複", pt: "{}: duplicados", zh: "{}：重复文件", es: "{}: duplicados", de: "{}: Duplikate", fr: "{}\u{00A0}: doublons", tr: "{}: yinelenenler", tw: "{}：重複檔案", uk: "{}: дублікати", dups.format()));
    }
    if !grew.is_none() {
        parts.push(tf!("{}: что выросло", "{}: what grew", ja: "{}: 増えたフォルダー", pt: "{}: o que cresceu", zh: "{}：增长", es: "{}: qué creció", de: "{}: was gewachsen ist", fr: "{}\u{00A0}: ce qui a grossi", tr: "{}: büyüyenler", tw: "{}：變大的資料夾", uk: "{}: що виросло", grew.format()));
    }
    if !drive.is_none() {
        parts.push(tf!("{}: диск", "{}: drive", ja: "{}: ドライブ", pt: "{}: unidade", zh: "{}：磁盘", es: "{}: unidad", fr: "{}\u{00A0}: lecteur", tw: "{}：磁碟機", uk: "{}: диск", drive.format()));
    }
    if !refresh.is_none() {
        parts.push(tf!("{}: обновить", "{}: rescan", ja: "{}: 再スキャン", pt: "{}: examinar", zh: "{}：重新扫描", es: "{}: volver a analizar", fr: "{}\u{00A0}: réanalyser", tw: "{}：重新掃描", uk: "{}: оновити", refresh.format()));
    }
    parts.join("    ")
}
