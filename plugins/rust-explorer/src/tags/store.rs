//! Where the list of tagged files lives: %APPDATA%\WinRust\rust-explorer-tags.txt, one for all windows. Every change reads the
//! file again under a named lock, writes a new one beside it and puts that in its place; the one before stays as `.bak`.
//! A damaged file is never written over: it is kept as `.damaged-<seconds>`, and what it and the backup still say is put together.

use super::index::{Bad, Index};
use crate::*;
use std::{io::{self, Read, Write}, sync::{Arc, Mutex, OnceLock}, time::{Duration, SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId, ReleaseMutex, WaitForSingleObject};

const MAX_BYTES: u64 = 32 << 20;

static NOW: Mutex<Option<Arc<Index>>> = Mutex::new(None); // as last read or written by this process
static NOTICE: Mutex<Option<String>> = Mutex::new(None); // for the user, once

fn file() -> io::Result<PathBuf> {
    env::var_os("APPDATA").map(|a| PathBuf::from(a).join(r"WinRust\rust-explorer-tags.txt")).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not available"))
}

fn since_1970() -> Duration { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() }
pub(super) fn today() -> u32 { (since_1970().as_secs() / 86_400) as u32 }

/// The list as this process knows it; empty until `reload` has read it.
pub(crate) fn now() -> Arc<Index> { NOW.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default() }

fn know(index: Index) { *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(index)); }

/// The list as the file says now. For workers.
pub(super) fn fresh() -> Arc<Index> { reload(); now() }

/// Reads the file (not on the UI thread). One that is damaged is repaired at once, so that this is said only once.
pub(super) fn reload() {
    let Ok(file) = file() else { return };
    let said = match read(&file) {
        Ok((index, false)) => return know(index),
        Ok((_, true)) => match update(|_| true) { Ok(()) => return, Err(e) => e },
        Err(e) => e,
    };
    say(couldnt_read(&said));
}

fn say(text: String) { *NOTICE.lock().unwrap_or_else(|e| e.into_inner()) = Some(text); }
pub(super) fn notice() -> Option<String> { NOTICE.lock().unwrap_or_else(|e| e.into_inner()).take() }

fn couldnt_read(e: &io::Error) -> String {
    tf!("Не удалось прочитать список меток: {}", "Couldn't read the list of tags: {}", ja: "タグの一覧を読み込めませんでした: {}", pt: "Não foi possível ler a lista de etiquetas: {}", zh: "无法读取标签列表：{}", es: "No se pudo leer la lista de etiquetas: {}", de: "Die Liste der Tags konnte nicht gelesen werden: {}", fr: "Impossible de lire la liste des étiquettes : {}", tr: "Etiket listesi okunamadı: {}", tw: "無法讀取標籤清單：{}", uk: "Не вдалося прочитати список міток: {}", e)
}

fn repaired(kept: &Path) -> String {
    tf!("Список меток был повреждён. Он восстановлен из того, что уцелело, и из резервной копии. Повреждённый файл сохранён:\n{}", "The list of tags was damaged. It was put together again from what is left of it and from the backup. The damaged file is kept:\n{}", ja: "タグの一覧が破損していました。残っている内容とバックアップから復元しました。破損したファイルは保存されています:\n{}", pt: "A lista de etiquetas estava danificada. Ela foi refeita com o que restou e com a cópia de segurança. O arquivo danificado foi guardado:\n{}", zh: "标签列表已损坏，已根据残留内容和备份恢复。损坏的文件保存在：\n{}", es: "La lista de etiquetas estaba dañada. Se rehízo con lo que quedaba y con la copia de seguridad. El archivo dañado se conserva:\n{}", de: "Die Liste der Tags war beschädigt. Sie wurde aus dem Rest und der Sicherungskopie wiederhergestellt. Die beschädigte Datei bleibt erhalten:\n{}", fr: "La liste des étiquettes était endommagée. Elle a été reconstituée à partir de ce qu'il en reste et de la sauvegarde. Le fichier endommagé est conservé :\n{}", tr: "Etiket listesi hasarlıydı. Kalanlardan ve yedekten yeniden oluşturuldu. Hasarlı dosya saklandı:\n{}", tw: "標籤清單已損毀，已從殘留內容和備份還原。損毀的檔案保留在：\n{}", uk: "Список міток було пошкоджено. Його відновлено з того, що вціліло, та з резервної копії. Пошкоджений файл збережено:\n{}", kept.display())
}

/// One writer at a time, whichever window it is in.
struct Lock(HANDLE);

impl Lock {
    fn acquire() -> io::Result<Self> {
        let handle = unsafe { CreateMutexW(ptr::null(), 0, w(r"Local\WinRust.RustExplorer.Tags").as_ptr()) };
        if handle.is_null() { return Err(io::Error::last_os_error()); }
        match unsafe { WaitForSingleObject(handle, 10_000) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(handle)),
            result => {
                let error = if result == WAIT_TIMEOUT { io::ErrorKind::TimedOut.into() } else { io::Error::last_os_error() };
                unsafe { CloseHandle(handle) };
                Err(error)
            }
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) { unsafe { ReleaseMutex(self.0); CloseHandle(self.0); } }
}

fn beside(file: &Path, ext: &str) -> PathBuf { let mut s = file.as_os_str().to_owned(); s.push(ext); s.into() }

/// None: there is no such file.
fn bytes(file: &Path) -> io::Result<Option<Vec<u8>>> {
    let f = match fs::File::open(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        f => f?,
    };
    let mut out = Vec::new();
    if f.take(MAX_BYTES + 1).read_to_end(&mut out)? as u64 > MAX_BYTES { return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{}: > 32 MB", file.display()))); }
    Ok(Some(out))
}

/// (the list, it had to be put together from a damaged file or the backup)
fn read(file: &Path) -> io::Result<(Index, bool)> {
    let backup = || -> io::Result<Option<Index>> {
        Ok(bytes(&beside(file, ".bak"))?.and_then(|b| match Index::decode(&b) { Ok(i) | Err(Bad::Damaged(i)) => Some(i), Err(Bad::Newer) => None }))
    };
    let Some(b) = bytes(file)? else { return Ok(backup()?.map_or((Index::default(), false), |i| (i, true))) };
    match Index::decode(&b) {
        Ok(i) => Ok((i, false)),
        Err(Bad::Newer) => Err(io::Error::new(io::ErrorKind::Unsupported, t!("файл создан более новой версией WinRust", "the file is from a newer version of WinRust", ja: "ファイルは新しいバージョンの WinRust で作成されています", pt: "o arquivo é de uma versão mais nova do WinRust", zh: "该文件由更新版本的 WinRust 创建", es: "el archivo es de una versión más nueva de WinRust", de: "die Datei stammt von einer neueren WinRust-Version", fr: "le fichier vient d'une version plus récente de WinRust", tr: "dosya daha yeni bir WinRust sürümünden", tw: "此檔案由較新版本的 WinRust 建立", uk: "файл створено новішою версією WinRust"))),
        Err(Bad::Damaged(mut rest)) => { if let Some(i) = backup()? { rest.fill_from(i); } Ok((rest, true)) }
    }
}

/// Lets `change` edit the list and writes it when it says it did. For workers: the lock may have to be waited for.
pub(super) fn update(change: impl FnOnce(&mut Index) -> bool) -> io::Result<()> {
    let index = update_at(&file()?, change)?;
    know(index);
    Ok(())
}

fn update_at(file: &Path, change: impl FnOnce(&mut Index) -> bool) -> io::Result<Index> {
    let _lock = Lock::acquire()?;
    let (mut index, damaged) = read(file)?;
    if !change(&mut index) && !damaged { return Ok(index); }
    index.prune(today());
    let there = file.exists();
    if damaged && there {
        let kept = beside(file, &format!(".damaged-{}", since_1970().as_secs()));
        fs::copy(file, &kept)?; // else nothing is written: the only copy may be this one
        say(repaired(&kept));
    }
    if let Some(dir) = file.parent() { fs::create_dir_all(dir)?; }
    let temp = beside(file, &format!(".{}.tmp", std::process::id()));
    let written = (|| {
        let mut out = fs::File::create(&temp)?;
        out.write_all(index.encode().as_bytes())?;
        out.sync_all()?;
        drop(out);
        if there && !damaged { fs::copy(file, beside(file, ".bak"))?; }
        fs::rename(&temp, file) // readers see either the complete old list or the complete new one
    })();
    if written.is_err() { let _ = fs::remove_file(&temp); }
    written.map(|()| index)
}

pub(crate) fn changed_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(w("WinRustExplorerTagsChanged").as_ptr()) })
}

pub(super) fn me() -> usize { unsafe { GetCurrentProcessId() as usize } }

/// Tells every window, this one too, that the list is another one now.
pub(super) fn tell() {
    let m = changed_msg();
    if m != 0 { unsafe { PostMessageW(HWND_BROADCAST, m, me(), 0) }; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags::index::Entry;

    fn e(path: &str, tag: &str) -> Entry { Entry { path: path.into(), tags: vec![tag.into()], ..Entry::default() } }
    fn dir(name: &str) -> PathBuf {
        let d = env::temp_dir().join(format!("rx-tags-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }
    fn kept(d: &Path) -> Vec<PathBuf> { fs::read_dir(d).unwrap().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().contains(".damaged-")).collect() }

    #[test]
    fn a_change_is_written_and_the_file_before_it_kept() {
        let d = dir("write");
        let f = d.join("tags.txt");
        assert_eq!(read(&f).unwrap(), (Index::default(), false));
        update_at(&f, |_| false).unwrap();
        assert!(!f.exists()); // nothing to say: no file
        update_at(&f, |i| i.put(e(r"C:\a", "one"))).unwrap();
        update_at(&f, |i| i.put(e(r"C:\b", "two"))).unwrap();
        let (now, damaged) = read(&f).unwrap();
        assert_eq!((now.len(), damaged), (2, false));
        assert_eq!(Index::decode(&fs::read(beside(&f, ".bak")).unwrap()).unwrap().len(), 1);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2); // no temporary file is left
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_damaged_file_is_kept_and_put_together_with_the_backup() {
        let d = dir("damaged");
        let f = d.join("tags.txt");
        for (p, t) in [(r"C:\a", "one"), (r"C:\b", "two"), (r"C:\c", "three")] { update_at(&f, |i| i.put(e(p, t))).unwrap(); }
        let text = fs::read_to_string(&f).unwrap();
        let cut = text.find("three").unwrap() + 2; // the last write did not finish
        fs::write(&f, &text[..cut]).unwrap();
        let (i, damaged) = read(&f).unwrap();
        assert!(damaged);
        assert_eq!((i.tags(r"C:\a"), i.tags(r"C:\b"), i.tags(r"C:\c")), (&["one".to_string()][..], &["two".to_string()][..], &[][..]));
        let bak = fs::read(beside(&f, ".bak")).unwrap();
        update_at(&f, |_| false).unwrap();
        assert!(!read(&f).unwrap().1);
        assert_eq!(fs::read(beside(&f, ".bak")).unwrap(), bak, "the damaged file must not become the backup");
        let old = kept(&d);
        assert_eq!(old.len(), 1);
        assert_eq!(fs::read_to_string(&old[0]).unwrap(), text[..cut]);
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_of_a_newer_version_is_not_touched() {
        let d = dir("newer");
        fs::create_dir_all(&d).unwrap();
        let f = d.join("tags.txt");
        fs::write(&f, "# WinRust file tags v9\nx").unwrap();
        assert!(update_at(&f, |i| i.put(e(r"C:\a", "one"))).is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "# WinRust file tags v9\nx");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn two_writers_lose_nothing() {
        let d = dir("two");
        let f = d.join("tags.txt");
        std::thread::scope(|s| for t in 0..4 {
            let f = &f;
            s.spawn(move || for n in 0..10 { update_at(f, |i| i.put(e(&format!(r"C:\{t}\{n}"), "x"))).unwrap(); });
        });
        assert_eq!(read(&f).unwrap().0.len(), 40);
        fs::remove_dir_all(d).unwrap();
    }
}
