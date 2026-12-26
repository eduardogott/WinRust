//! Deletes one file or folder to the Recycle Bin on a thread of its own: checks, the question and the deletion itself.
//! The bin is the one of the account this elevated program runs as; the question says so when that is not the account of
//! the desktop (a standard user who typed an administrator's password).
use crate::{edit::Fate, layout::APP, protect, ui::WM_DELETED, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Security::{EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
    Storage::FileSystem::*,
    System::{Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize}, Threading::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};
use winrust_common::{mft::{MASK, human, is_ntfs, path_of}, t, tf};

/// What the thread sends back: the item it was asked for, what became of it (None: it is still there) and a line for the footer.
pub(crate) struct Done { pub(crate) id: u32, pub(crate) fate: Option<Fate>, pub(crate) status: String }

pub(crate) struct Job { pub(crate) hwnd: isize, pub(crate) drive: char, pub(crate) id: u32, pub(crate) path: String, pub(crate) size: u64, pub(crate) files: usize, pub(crate) dir: bool }

struct File(HANDLE);
impl Drop for File {
    fn drop(&mut self) { unsafe { CloseHandle(self.0) }; }
}

impl File {
    /// The file or folder itself: a link is not followed, and `\\?\` keeps Windows from rewriting the name.
    fn open(path: &str) -> Option<File> { File::with(path, FILE_FLAG_OPEN_REPARSE_POINT) }

    /// What the path leads to: a junction at its end is followed, so that `path()` tells it from a real folder.
    fn behind(path: &str) -> Option<File> { File::with(path, 0) }

    fn with(path: &str, link: u32) -> Option<File> {
        let p = wide(&format!(r"\\?\{path}"));
        let h = unsafe { CreateFileW(p.as_ptr(), FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS | link, null_mut()) };
        (h != INVALID_HANDLE_VALUE).then_some(File(h))
    }

    /// By file reference: finds it wherever on its drive it was moved. `on` is any open file of that drive.
    fn by_id(on: &File, id: u64) -> Option<File> {
        let d = FILE_ID_DESCRIPTOR { dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32, Type: FileIdType, Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: id as i64 } };
        let h = unsafe { OpenFileById(on.0, &d, FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, null(), FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT) };
        (h != INVALID_HANDLE_VALUE).then_some(File(h))
    }

    /// (file reference, names it has on the disk)
    fn info(&self) -> Option<(u64, u32)> {
        let mut i: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        (unsafe { GetFileInformationByHandle(self.0, &mut i) } != 0).then_some(((i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64, i.nNumberOfLinks))
    }

    /// Where it really is, with every link on the way resolved.
    fn path(&self) -> Option<String> {
        let mut b = vec![0u16; 1024];
        loop {
            let n = unsafe { GetFinalPathNameByHandleW(self.0, b.as_mut_ptr(), b.len() as u32, FILE_NAME_NORMALIZED | VOLUME_NAME_DOS) } as usize;
            if n == 0 { return None; }
            if n < b.len() { return String::from_utf16(&b[..n]).ok()?.strip_prefix(r"\\?\").map(String::from); }
            b.resize(n + 1, 0);
        }
    }
}

fn same_path(a: &str, b: &str) -> bool { a.trim_end_matches('\\').to_lowercase() == b.trim_end_matches('\\').to_lowercase() }

/// Its file reference and number of names when `path` is still what was scanned: the folder is not reached through a junction
/// put there since, and on NTFS the record is the same.
pub(crate) fn still_there(path: &str, id: u32, ntfs: bool) -> Option<(u64, u32)> {
    let parent = path.rsplit_once('\\')?.0;
    let parent = if parent.ends_with(':') { format!("{parent}\\") } else { parent.to_string() };
    if !same_path(&File::behind(&parent)?.path()?, &parent) { return None; }
    let (index, links) = File::open(path)?.info()?;
    (!ntfs || index & MASK == u64::from(id)).then_some((index, links))
}

fn user_of(process: HANDLE) -> Option<Vec<u64>> {
    unsafe {
        let mut tok = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut tok) == 0 { return None; }
        let (mut b, mut n) = (vec![0u64; 32], 0); // u64: TOKEN_USER starts with a pointer
        let ok = GetTokenInformation(tok, TokenUser, b.as_mut_ptr().cast(), (b.len() * 8) as u32, &mut n) != 0;
        CloseHandle(tok);
        ok.then_some(b)
    }
}

/// The desktop belongs to another account than this program runs as.
pub(crate) fn other_account() -> bool {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() { return false; }
        let shell = user_of(p);
        CloseHandle(p);
        let sid = |b: &Vec<u64>| (*b.as_ptr().cast::<TOKEN_USER>()).User.Sid;
        match (shell, user_of(GetCurrentProcess())) { (Some(a), Some(b)) => EqualSid(sid(&a), sid(&b)) == 0, _ => false }
    }
}

fn title() -> &'static str {
    t!("Удалить в корзину?", "Delete to the Recycle Bin?", ja: "ごみ箱に移動しますか?", pt: "Excluir para a Lixeira?", zh: "删除到回收站？", es: "¿Enviar a la Papelera de reciclaje?", de: "In den Papierkorb verschieben?", fr: "Envoyer à la Corbeille\u{00A0}?", tr: "Geri Dönüşüm Kutusu'na gönderilsin mi?", tw: "要移至資源回收筒嗎？", uk: "Видалити до кошика?")
}

pub(crate) fn other_text() -> &'static str {
    t!("Программа запущена от имени администратора с другой учётной записью: файл попадёт в корзину той записи, не в вашу.", "This program runs as an administrator with another account: the item goes to that account's Recycle Bin, not to yours.", ja: "このプログラムは別の管理者アカウントで実行されています。項目はそのアカウントのごみ箱に入ります。", pt: "Este programa está sendo executado com outra conta de administrador: o item vai para a Lixeira dessa conta, não para a sua.", zh: "此程序以另一个管理员帐户运行：项目会进入那个帐户的回收站，而不是你的。", es: "Este programa se ejecuta con otra cuenta de administrador: el elemento irá a la Papelera de esa cuenta, no a la tuya.", de: "Dieses Programm läuft unter einem anderen Administratorkonto: Das Element landet in dessen Papierkorb, nicht in Ihrem.", fr: "Ce programme s’exécute avec un autre compte administrateur : l’élément ira dans la Corbeille de ce compte, pas dans la vôtre.", tr: "Bu program başka bir yönetici hesabıyla çalışıyor: öge o hesabın Geri Dönüşüm Kutusu'na gider.", tw: "此程式以另一個系統管理員帳戶執行：項目會進入該帳戶的資源回收筒，而不是您的。", uk: "Програму запущено від імені іншого облікового запису адміністратора: елемент потрапить до його кошика, а не до вашого.")
}

fn question(j: &Job, links: u32, other: bool) -> String {
    let what = if j.dir { tf!("{0}, файлов: {1}", "{0}, files: {1}", ja: "{0}、ファイル数: {1}", pt: "{0}, arquivos: {1}", zh: "{0}，文件数：{1}", es: "{0}, archivos: {1}", de: "{0}, Dateien: {1}", fr: "{0}, fichiers\u{00A0}: {1}", tr: "{0}, dosya: {1}", tw: "{0}，檔案數：{1}", uk: "{0}, файлів: {1}", human(j.size), j.files) } else { human(j.size) };
    let mut s = format!("{}\n{what}\n\n{}", j.path, t!("Место на диске освободится, когда вы очистите корзину.", "The disk space is freed when you empty the Recycle Bin.", ja: "ディスクの空き領域は、ごみ箱を空にしたときに増えます。", pt: "O espaço em disco é liberado quando você esvaziar a Lixeira.", zh: "清空回收站后才会释放磁盘空间。", es: "El espacio se libera al vaciar la Papelera de reciclaje.", de: "Der Speicherplatz wird frei, wenn Sie den Papierkorb leeren.", fr: "L’espace disque sera libéré quand vous viderez la Corbeille.", tr: "Disk alanı, Geri Dönüşüm Kutusu boşaltılınca açılır.", tw: "清空資源回收筒後才會釋放磁碟空間。", uk: "Місце на диску звільниться, коли ви очистите кошик."));
    if !j.dir && links > 1 {
        s += "\n\n";
        s += &tf!("У файла {0} имён (жёстких ссылок) на этом диске. Удалится только это имя, место останется занятым.", "This file has {0} names (hard links) on this drive. Only this one goes, the space stays taken.", ja: "このファイルには、このドライブ上に {0} 個の名前 (ハード リンク) があります。削除されるのはこの名前だけで、領域は使用されたままです。", pt: "Este arquivo tem {0} nomes (hard links) nesta unidade. Só este será excluído; o espaço continua ocupado.", zh: "此文件在该驱动器上有 {0} 个名称（硬链接）。只会删除这一个，空间仍被占用。", es: "Este archivo tiene {0} nombres (enlaces físicos) en esta unidad. Solo se elimina este; el espacio sigue ocupado.", de: "Diese Datei hat {0} Namen (Hardlinks) auf diesem Laufwerk. Nur dieser wird gelöscht, der Platz bleibt belegt.", fr: "Ce fichier a {0} noms (liens physiques) sur ce lecteur. Seul celui-ci disparaît, l’espace reste occupé.", tr: "Bu dosyanın bu sürücüde {0} adı (sabit bağlantı) var. Yalnızca bu ad silinir, alan dolu kalır.", tw: "此檔案在該磁碟機上有 {0} 個名稱（永久連結）。只會刪除這一個，空間仍被佔用。", uk: "Файл має {0} імен (жорстких посилань) на цьому диску. Видалиться лише це ім’я, місце залишиться зайнятим.", links);
    }
    if other {
        s += "\n\n";
        s += other_text();
    }
    s
}

pub(crate) fn say(hwnd: isize, text: &str, flags: u32) -> i32 {
    unsafe { MessageBoxW(hwnd as HWND, wide(text).as_ptr(), wide(if flags & MB_OKCANCEL != 0 { title() } else { "WinRust Disk" }).as_ptr(), flags | MB_ICONWARNING) }
}

/// Where the item is after the shell was asked to delete it. None: still in its place.
fn fate(j: &Job, ntfs: bool, index: u64) -> Option<Fate> {
    if still_there(&j.path, j.id, ntfs).is_some() { return None; }
    let bin = format!(r"{}:\$Recycle.Bin", j.drive);
    let in_bin = || {
        let now = File::by_id(&File::open(&format!(r"{}:\", j.drive))?, index)?.path()?;
        let (sid, name) = now.get(bin.len()..).filter(|_| now.get(..bin.len()).is_some_and(|b| b.eq_ignore_ascii_case(&bin)))?.strip_prefix('\\')?.split_once('\\')?;
        let id = |p: &str| Some((File::open(p)?.info()?.0 & MASK) as u32);
        Some(Fate::Bin { name: name.into(), chain: vec![(id(&bin)?, "$Recycle.Bin".into()), (id(&format!(r"{bin}\{sid}"))?, sid.into())] })
    };
    Some(ntfs.then(in_bin).flatten().unwrap_or(Fate::Gone))
}

/// Has the shell delete the item: (where it is now, the shell saw no error, the user said no to it).
pub(crate) fn to_bin(j: &Job, ntfs: bool, index: u64) -> (Option<Fate>, bool, bool) {
    let mut from = wide(&j.path);
    from.push(0); // the list ends with a double NUL
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    (op.hwnd, op.wFunc, op.pFrom) = (j.hwnd as HWND, FO_DELETE, from.as_ptr());
    // the question was asked before; Windows still warns when the item would not fit in the bin. Never the `x_files` folder of an `x.htm`
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NO_CONNECTED_ELEMENTS) as u16;
    let code = unsafe { SHFileOperationW(&mut op) };
    (fate(j, ntfs, index), code == 0, op.fAnyOperationsAborted != 0)
}

/// The shell's delete takes no longer paths, and would remove such a file for good instead.
pub(crate) fn too_long(path: &str) -> bool { path.encode_utf16().count() >= MAX_PATH as usize - 1 }

pub(crate) fn too_long_text() -> &'static str {
    t!("Путь слишком длинный для корзины. Удалите папку выше по пути или переименуйте её короче.", "The path is too long for the Recycle Bin. Delete a folder above it, or give that folder a shorter name.", ja: "パスが長すぎてごみ箱に入れられません。上の階層のフォルダーを削除するか、短い名前に変更してください。", pt: "O caminho é longo demais para a Lixeira. Exclua uma pasta acima dele ou dê a ela um nome mais curto.", zh: "路径太长，无法放入回收站。请删除上层文件夹，或将其改为更短的名称。", es: "La ruta es demasiado larga para la Papelera. Elimina una carpeta superior o ponle un nombre más corto.", de: "Der Pfad ist zu lang für den Papierkorb. Löschen Sie einen übergeordneten Ordner oder benennen Sie ihn kürzer.", fr: "Le chemin est trop long pour la Corbeille. Supprimez un dossier parent ou donnez-lui un nom plus court.", tr: "Yol, Geri Dönüşüm Kutusu için çok uzun. Üstteki bir klasörü silin veya adını kısaltın.", tw: "路徑太長，無法放入資源回收筒。請刪除上層資料夾，或改用較短的名稱。", uk: "Шлях задовгий для кошика. Видаліть папку вище або дайте їй коротше ім’я.")
}

fn run(j: &Job) -> Done {
    let done = |fate, status: &str| Done { id: j.id, fate, status: status.into() };
    let ntfs = is_ntfs(j.drive) == Some(true);
    if let Some(why) = protect::refusal(&j.path, &protect::places()) {
        say(j.hwnd, &format!("{}\n\n{}", j.path, why.text()), MB_OK);
        return done(None, "");
    }
    if too_long(&j.path) {
        say(j.hwnd, &format!("{}\n\n{}", j.path, too_long_text()), MB_OK);
        return done(None, "");
    }
    let changed = t!("С момента чтения диска здесь что-то изменилось, ничего не удалено. Обновите карту.", "Something changed here since the drive was read; nothing was deleted. Rescan the drive.", ja: "ドライブの読み取り後に変更があったため、何も削除していません。再スキャンしてください。", pt: "Algo mudou aqui desde a leitura da unidade; nada foi excluído. Examine novamente.", zh: "读取驱动器之后此处已有变化，未删除任何内容。请重新扫描。", es: "Algo cambió aquí desde que se leyó la unidad; no se eliminó nada. Vuelve a analizar.", de: "Seit dem Lesen des Laufwerks hat sich hier etwas geändert, nichts wurde gelöscht. Bitte neu einlesen.", fr: "Quelque chose a changé ici depuis la lecture du lecteur ; rien n’a été supprimé. Relancez l’analyse.", tr: "Sürücü okunduğundan beri burada bir şey değişti, hiçbir şey silinmedi. Yeniden tarayın.", tw: "讀取磁碟機之後此處已有變更，未刪除任何內容。請重新掃描。", uk: "Відколи диск прочитано, тут щось змінилося, нічого не видалено. Оновіть карту.");
    let Some((_, links)) = still_there(&j.path, j.id, ntfs) else { return done(None, changed) };
    if say(j.hwnd, &question(j, links, other_account()), MB_OKCANCEL | MB_DEFBUTTON2) != IDOK { return done(None, ""); }
    let Some((index, _)) = still_there(&j.path, j.id, ntfs) else { return done(None, changed) }; // the question may have stood for a while
    let (fate, ok, aborted) = to_bin(j, ntfs, index);
    let name = j.path.rsplit('\\').next().unwrap_or(&j.path);
    match fate {
        None if ok && aborted && !j.dir => done(None, ""),
        // of a folder a part may be gone already: only the disk can tell
        None => done(None, &tf!("Не удалено или удалено не всё: {0}. Обновите карту, чтобы пересчитать.", "Not deleted, or not all of it: {0}. Rescan to count again.", ja: "削除できなかったか、一部だけ削除されました: {0}。再スキャンすると再計算します。", pt: "Não excluído, ou não por completo: {0}. Examine novamente para recalcular.", zh: "未删除或未全部删除：{0}。请重新扫描以重新计算。", es: "No se eliminó, o no del todo: {0}. Vuelve a analizar para recalcular.", de: "Nicht oder nicht vollständig gelöscht: {0}. Neu einlesen, um neu zu zählen.", fr: "Non supprimé, ou pas entièrement : {0}. Relancez l’analyse pour recompter.", tr: "Silinmedi ya da tamamı silinmedi: {0}. Yeniden saymak için tarayın.", tw: "未刪除或未全部刪除：{0}。請重新掃描以重新計算。", uk: "Не видалено або видалено не все: {0}. Оновіть карту, щоб перерахувати.", name)),
        Some(f @ Fate::Bin { .. }) => done(Some(f), &tf!("В корзине: {0}, {1}. Место освободится после её очистки.", "In the Recycle Bin: {0}, {1}. The space is freed when it is emptied.", ja: "ごみ箱に移動しました: {0}、{1}。空にすると領域が解放されます。", pt: "Na Lixeira: {0}, {1}. O espaço é liberado quando ela for esvaziada.", zh: "已移到回收站：{0}，{1}。清空后释放空间。", es: "En la Papelera: {0}, {1}. El espacio se libera al vaciarla.", de: "Im Papierkorb: {0}, {1}. Der Platz wird beim Leeren frei.", fr: "Dans la Corbeille : {0}, {1}. L’espace sera libéré quand elle sera vidée.", tr: "Geri Dönüşüm Kutusu'nda: {0}, {1}. Kutu boşaltılınca yer açılır.", tw: "已移至資源回收筒：{0}，{1}。清空後才會釋放空間。", uk: "У кошику: {0}, {1}. Місце звільниться після його очищення.", name, human(j.size))),
        Some(f) if !ntfs => done(Some(f), &tf!("В корзине: {0}, {1}. Обновите карту, чтобы увидеть саму корзину.", "In the Recycle Bin: {0}, {1}. Rescan to see the bin itself on the map.", ja: "ごみ箱に移動しました: {0}、{1}。再スキャンするとごみ箱がマップに表示されます。", pt: "Na Lixeira: {0}, {1}. Examine novamente para ver a própria Lixeira no mapa.", zh: "已移到回收站：{0}，{1}。重新扫描可在地图上看到回收站本身。", es: "En la Papelera: {0}, {1}. Vuelve a analizar para ver la Papelera en el mapa.", de: "Im Papierkorb: {0}, {1}. Neu einlesen, um den Papierkorb selbst zu sehen.", fr: "Dans la Corbeille : {0}, {1}. Relancez l’analyse pour voir la Corbeille sur la carte.", tr: "Geri Dönüşüm Kutusu'nda: {0}, {1}. Kutuyu haritada görmek için yeniden tarayın.", tw: "已移至資源回收筒：{0}，{1}。重新掃描即可在地圖上看到資源回收筒。", uk: "У кошику: {0}, {1}. Оновіть карту, щоб побачити сам кошик.", name, human(j.size))),
        Some(f) => done(Some(f), &tf!("Удалено: {0}, {1}", "Deleted: {0}, {1}", ja: "削除しました: {0}、{1}", pt: "Excluído: {0}, {1}", zh: "已删除：{0}，{1}", es: "Eliminado: {0}, {1}", de: "Gelöscht: {0}, {1}", fr: "Supprimé : {0}, {1}", tr: "Silindi: {0}, {1}", tw: "已刪除：{0}，{1}", uk: "Видалено: {0}, {1}", name, human(j.size))),
    }
}

/// Asks about the highlighted item and deletes it. One at a time.
pub(crate) fn delete(hwnd: HWND) {
    let Some((j, scan)) = APP.with_borrow_mut(|a| {
        let (id, t) = (a.target()?, a.tree.as_ref()?);
        if a.deleting { return None; }
        let r = t.recs.get(&id)?;
        let j = Job { hwnd: hwnd as isize, drive: a.drive, id, path: path_of(&t.recs, id, a.drive).0, size: t.size(id), files: if r.dir { t.files(id) } else { 1 }, dir: r.dir };
        a.deleting = true;
        Some((j, a.scan))
    }) else { return };
    std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0; // the shell's delete wants it
        let d = Box::into_raw(Box::new(run(&j)));
        if com { unsafe { CoUninitialize() }; }
        if unsafe { PostMessageW(j.hwnd as HWND, WM_DELETED, scan, d as isize) } == 0 { drop(unsafe { Box::from_raw(d) }); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_known_by_its_record_and_real_folder() {
        let d = std::env::temp_dir().canonicalize().unwrap().join(format!("wiztree-test-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let f = d.join("sub").join("a.txt");
        std::fs::write(&f, "x").unwrap();
        let path = f.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        let (index, links) = still_there(&path, 0, false).expect("it is there");
        assert_eq!(links, 1);
        assert!(still_there(&path, (index & MASK) as u32 ^ 1, true).is_none(), "another record took the name");
        assert!(still_there(&path.replace("a.txt", "b.txt"), 0, false).is_none());
        let link = d.join("link");
        if std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(path.replace(r"\sub\a.txt", r"\link")).arg(path.replace(r"\a.txt", "")).output().is_ok_and(|o| o.status.success()) && link.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()) {
            assert!(still_there(&path.replace(r"\sub\", r"\link\"), 0, false).is_none(), "through a junction");
            let _ = std::fs::remove_dir(&link);
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_question_names_the_item_and_its_size() {
        let mut j = Job { hwnd: 0, drive: 'X', id: 1, path: r"X:\a\b".into(), size: 5 << 30, files: 12, dir: true };
        let q = question(&j, 1, false);
        assert!(q.contains(r"X:\a\b") && q.contains("5.0 GB") && q.contains("12"), "{q}");
        assert!(question(&j, 1, true).len() > q.len());
        j.dir = false;
        assert!(question(&j, 3, false).contains("жёстких"));
    }
}
