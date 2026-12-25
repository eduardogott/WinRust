//! What a program of ours refuses to delete, by path. It may run elevated, so Windows itself would hardly stop it.
//! Used by WinRust Disk (wiztree) and the uninstaller (rust-apps).
use crate::{files::is_device_name, t};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal { Drive, Name, System, Windows, Programs, Profile, Bin, Quarantine }

/// Folders of this PC that are not where they usually are; a folder that holds one of them is refused too.
#[derive(Default)]
pub struct Places { pub windows: Vec<String>, pub programs: Vec<String>, pub profile: Vec<String> }

const SYSTEM: [&str; 33] = [
    "pagefile.sys", "swapfile.sys", "hiberfil.sys", "bootmgr", "bootnxt", "bootmgr.efi", "bootsect.bak", "dumpstack.log", "dumpstack.log.tmp", "boot",
    "efi", "recovery", "system volume information", "config.msi", "documents and settings", "msocache", "$mft", "$mftmirr", "$logfile", "$volume",
    "$attrdef", "$bitmap", "$boot", "$badclus", "$secure", "$upcase", "$extend", "$winreagent", "$sysreset", "ntldr", "ntdetect.com", "boot.ini",
    "winpepge.sys",
];

/// Why `path` (as in `X:\a\b`) must stay; None when it may be deleted.
pub fn refusal(path: &str, places: &Places) -> Option<Refusal> {
    let low = path.to_lowercase();
    let Some((_, rest)) = low.split_once(":\\").filter(|(d, _)| d.len() == 1) else { return Some(Refusal::Name) };
    let parts: Vec<&str> = rest.split('\\').collect();
    if rest.is_empty() { return Some(Refusal::Drive); }
    // the shell reads * and ? as wildcards, drops a dot or space at the end and takes NUL for a device: it would delete something else.
    // "?" is also what a parent missing from the scan is called
    let odd = |c: &&str| c.is_empty() || c.contains(['/', ':', '*', '?', '"', '<', '>', '|']) || c.chars().any(|c| c < ' ') || c.ends_with(['.', ' ']) || is_device_name(c.split('.').next().unwrap_or(""));
    if parts.iter().any(odd) { return Some(Refusal::Name); }
    match parts[0] {
        "$recycle.bin" | "recycler" => return Some(Refusal::Bin),
        ".rs-du-quarantine" => return Some(Refusal::Quarantine),
        "windows" => return Some(Refusal::Windows),
        p if SYSTEM.contains(&p) => return Some(Refusal::System),
        _ => {}
    }
    match parts[..] {
        ["program files" | "program files (x86)" | "programdata"] | ["program files" | "program files (x86)", "common files" | "windowsapps"] => return Some(Refusal::Programs),
        ["programdata", "microsoft"] | ["programdata", "microsoft", "windows", ..] => return Some(Refusal::System),
        ["users"] | ["users", _] | ["users", _, "appdata"] | ["users", _, "appdata", "local" | "locallow" | "roaming"] => return Some(Refusal::Profile),
        _ => {}
    }
    let within = |a: &str, b: &str| a == b || a.strip_prefix(b).is_some_and(|r| r.starts_with('\\'));
    let holds = |v: &[String]| v.iter().any(|p| within(p.to_lowercase().trim_end_matches('\\'), &low));
    if places.windows.iter().any(|w| within(&low, w.to_lowercase().trim_end_matches('\\'))) || holds(&places.windows) { return Some(Refusal::Windows); }
    if holds(&places.programs) { return Some(Refusal::Programs); }
    holds(&places.profile).then_some(Refusal::Profile)
}

/// The folders of this PC and user.
pub fn places() -> Places {
    use windows_sys::Win32::UI::Shell::*;
    let get = |ids: &[&windows_sys::core::GUID]| ids.iter().filter_map(|id| crate::folders::known(id)).map(|p| p.to_string_lossy().into_owned()).collect();
    Places {
        windows: get(&[&FOLDERID_Windows]),
        programs: get(&[&FOLDERID_ProgramFiles, &FOLDERID_ProgramFilesX86, &FOLDERID_ProgramData]),
        profile: get(&[&FOLDERID_Profile, &FOLDERID_LocalAppData, &FOLDERID_LocalAppDataLow, &FOLDERID_RoamingAppData, &FOLDERID_Public, &FOLDERID_UserProfiles]),
    }
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::Drive => t!("Весь диск удалить нельзя.", "A whole drive cannot be deleted.", ja: "ドライブ全体は削除できません。", pt: "Não é possível excluir uma unidade inteira.", zh: "不能删除整个驱动器。", es: "No se puede eliminar una unidad entera.", de: "Ein ganzes Laufwerk kann nicht gelöscht werden.", fr: "Impossible de supprimer un lecteur entier.", tr: "Bütün bir sürücü silinemez.", tw: "無法刪除整個磁碟機。", uk: "Не можна видалити весь диск."),
            Refusal::Name => t!("У этого файла или папки необычное имя, и Windows может удалить что-то другое. Удалите его в файловом менеджере.", "This file or folder has an unusual name and Windows could delete something else. Delete it in the file manager.", ja: "特殊な名前のため、Windows が別のものを削除するおそれがあります。ファイル マネージャーで削除してください。", pt: "Este item tem um nome incomum e o Windows poderia excluir outra coisa. Exclua-o no gerenciador de arquivos.", zh: "此项目名称特殊，Windows 可能会误删其他内容。请在文件管理器中删除。", es: "Este elemento tiene un nombre poco común y Windows podría eliminar otra cosa. Elimínalo en el administrador de archivos.", de: "Dieses Element hat einen ungewöhnlichen Namen, Windows könnte etwas anderes löschen. Löschen Sie es im Dateimanager.", fr: "Cet élément porte un nom inhabituel et Windows pourrait supprimer autre chose. Supprimez-le dans le gestionnaire de fichiers.", tr: "Bu ögenin adı sıra dışı, Windows başka bir şeyi silebilir. Dosya yöneticisinde silin.", tw: "此項目的名稱特殊，Windows 可能會誤刪其他內容。請在檔案管理員中刪除。", uk: "Цей елемент має незвичне ім’я, і Windows може видалити щось інше. Видаліть його у файловому менеджері."),
            Refusal::System => t!("Это нужно самой Windows, удалять нельзя.", "Windows itself needs this, it cannot be deleted.", ja: "Windows 自体に必要なため、削除できません。", pt: "O próprio Windows precisa disto; não pode ser excluído.", zh: "这是 Windows 自身所需，不能删除。", es: "El propio Windows lo necesita; no se puede eliminar.", de: "Windows selbst braucht das, es kann nicht gelöscht werden.", fr: "Windows en a besoin : suppression impossible.", tr: "Buna Windows'un kendisi ihtiyaç duyuyor, silinemez.", tw: "這是 Windows 本身需要的項目，無法刪除。", uk: "Це потрібно самій Windows, видаляти не можна."),
            Refusal::Windows => t!("Папку Windows и её содержимое удалять нельзя. Безопасно почистить её может «Чистильщик диска».", "The Windows folder and what is in it cannot be deleted here. The disk cleaner can clean it safely.", ja: "Windows フォルダーとその中身はここでは削除できません。ディスク クリーナーなら安全に整理できます。", pt: "A pasta do Windows e seu conteúdo não podem ser excluídos aqui. A limpeza de disco pode limpá-la com segurança.", zh: "不能在此删除 Windows 文件夹及其内容。磁盘清理工具可以安全地清理。", es: "La carpeta de Windows y su contenido no se pueden eliminar aquí. El limpiador de disco puede limpiarla de forma segura.", de: "Der Windows-Ordner und sein Inhalt können hier nicht gelöscht werden. Der Datenträgerreiniger kann ihn sicher bereinigen.", fr: "Le dossier Windows et son contenu ne peuvent pas être supprimés ici. Le nettoyeur de disque peut le nettoyer sans risque.", tr: "Windows klasörü ve içindekiler burada silinemez. Disk temizleyici güvenle temizleyebilir.", tw: "無法在此刪除 Windows 資料夾及其內容。磁碟清理工具可以安全地清理。", uk: "Папку Windows та її вміст тут видаляти не можна. Безпечно почистити її може «Очищувач диска»."),
            Refusal::Programs => t!("Это общая папка всех программ. Удаляйте программы в параметрах Windows.", "All programs share this folder. Uninstall programs in Windows Settings.", ja: "すべてのプログラムが共有するフォルダーです。プログラムは Windows の設定からアンインストールしてください。", pt: "Esta pasta é compartilhada por todos os programas. Desinstale programas nas Configurações do Windows.", zh: "这是所有程序共用的文件夹。请在 Windows 设置中卸载程序。", es: "Todos los programas comparten esta carpeta. Desinstala programas en la Configuración de Windows.", de: "Diesen Ordner teilen sich alle Programme. Deinstallieren Sie Programme in den Windows-Einstellungen.", fr: "Tous les programmes partagent ce dossier. Désinstallez les programmes dans les paramètres Windows.", tr: "Bu klasörü bütün programlar paylaşır. Programları Windows Ayarları'ndan kaldırın.", tw: "這是所有程式共用的資料夾。請在 Windows 設定中解除安裝程式。", uk: "Це спільна папка всіх програм. Видаляйте програми в параметрах Windows."),
            Refusal::Profile => t!("Это папка пользователя целиком: в ней документы, настройки и данные программ.", "This is a whole user folder: it holds documents, settings and the data of programs.", ja: "ユーザー フォルダー全体です。ドキュメント、設定、アプリのデータが含まれています。", pt: "Esta é uma pasta de usuário inteira: contém documentos, configurações e dados de programas.", zh: "这是整个用户文件夹，包含文档、设置和程序数据。", es: "Es una carpeta de usuario completa: contiene documentos, ajustes y datos de programas.", de: "Das ist ein ganzer Benutzerordner mit Dokumenten, Einstellungen und Programmdaten.", fr: "C’est un dossier utilisateur entier : documents, réglages et données des programmes.", tr: "Bu bütün bir kullanıcı klasörü: belgeler, ayarlar ve program verileri içerir.", tw: "這是整個使用者資料夾，包含文件、設定和程式資料。", uk: "Це вся папка користувача: у ній документи, налаштування та дані програм."),
            Refusal::Bin => t!("Это уже в корзине. Чтобы освободить место, очистите корзину.", "This is in the Recycle Bin already. Empty the Recycle Bin to free the space.", ja: "すでにごみ箱にあります。空き領域を増やすには、ごみ箱を空にしてください。", pt: "Isto já está na Lixeira. Esvazie a Lixeira para liberar espaço.", zh: "它已在回收站中。清空回收站即可释放空间。", es: "Ya está en la Papelera de reciclaje. Vacíala para liberar espacio.", de: "Das liegt schon im Papierkorb. Leeren Sie ihn, um Platz zu schaffen.", fr: "C’est déjà dans la Corbeille. Videz-la pour libérer de l’espace.", tr: "Bu zaten Geri Dönüşüm Kutusu'nda. Yer açmak için kutuyu boşaltın.", tw: "此項目已在資源回收筒中。清空資源回收筒即可釋放空間。", uk: "Це вже в кошику. Щоб звільнити місце, очистьте кошик."),
            Refusal::Quarantine => t!("Это карантин чистильщика диска: вернуть или удалить файлы можно в нём самом.", "This is the disk cleaner's quarantine: restore or delete its files in the cleaner.", ja: "ディスク クリーナーの隔離フォルダーです。復元や削除はクリーナーで行ってください。", pt: "Esta é a quarentena da limpeza de disco: restaure ou exclua os arquivos nela mesma.", zh: "这是磁盘清理工具的隔离区：请在该工具中恢复或删除文件。", es: "Es la cuarentena del limpiador de disco: restaura o elimina sus archivos desde el limpiador.", de: "Das ist die Quarantäne des Datenträgerreinigers: Wiederherstellen oder löschen Sie die Dateien dort.", fr: "C’est la quarantaine du nettoyeur de disque : restaurez ou supprimez ses fichiers depuis celui-ci.", tr: "Bu, disk temizleyicinin karantinası: dosyaları temizleyicide geri yükleyin veya silin.", tw: "這是磁碟清理工具的隔離區：請在該工具中還原或刪除檔案。", uk: "Це карантин очищувача диска: повернути або видалити файли можна в ньому самому."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_windows_and_the_user_live_in_is_refused() {
        let p = Places { windows: vec![r"D:\Sys\WinNT".into()], programs: vec![r"E:\Apps\Programs".into()], profile: vec![r"D:\Home\Me".into(), r"D:\Home\Me\AppData\Local".into()] };
        let r = |s: &str| refusal(s, &p);
        for (path, why) in [
            (r"C:\", Refusal::Drive), ("C:", Refusal::Name), ("", Refusal::Name), (r"\\server\x", Refusal::Name),
            (r"C:\Windows", Refusal::Windows), (r"C:\WINDOWS\Temp\a", Refusal::Windows), (r"D:\Sys\WinNT\x", Refusal::Windows), (r"D:\Sys", Refusal::Windows),
            (r"C:\pagefile.sys", Refusal::System), (r"C:\hiberfil.sys", Refusal::System), (r"C:\System Volume Information\x", Refusal::System), (r"C:\$MFT", Refusal::System),
            (r"C:\ProgramData\Microsoft\Windows\Start Menu", Refusal::System),
            (r"C:\Program Files", Refusal::Programs), (r"C:\Program Files (x86)", Refusal::Programs), (r"C:\Program Files\WindowsApps", Refusal::Programs), (r"E:\Apps", Refusal::Programs), (r"E:\Apps\Programs", Refusal::Programs),
            (r"C:\Users", Refusal::Profile), (r"C:\Users\Me", Refusal::Profile), (r"C:\Users\Me\AppData\Local", Refusal::Profile), (r"D:\Home", Refusal::Profile), (r"D:\Home\Me", Refusal::Profile), (r"D:\Home\Me\AppData", Refusal::Profile),
            (r"C:\$Recycle.Bin\S-1-5\$RABC", Refusal::Bin), (r"C:\.rs-du-quarantine\1", Refusal::Quarantine),
            (r"C:\?\x", Refusal::Name), (r"C:\a\*.txt", Refusal::Name), (r"C:\a\b.", Refusal::Name), (r"C:\a \b", Refusal::Name), (r"C:\a\NUL", Refusal::Name), (r"C:\a\nul.txt", Refusal::Name), (r"C:\a\x:y", Refusal::Name),
        ] { assert_eq!(r(path), Some(why), "{path}"); }
        for path in [r"C:\Windows.old", r"C:\Users\Me\Videos\a.mkv", r"C:\Users\Me\AppData\Local\Temp", r"C:\Program Files\App", r"D:\Sys\WinNT2", r"D:\Home\Me2", r"D:\Home\Me\Downloads", r"C:\games\windows", r"D:\pagefile.sys.bak", r"E:\Apps\Other", r"C:\фото\Ünï.jpg"] {
            assert_eq!(r(path), None, "{path}");
        }
    }
}
