//! Puts a new file in its place without ever losing the one that is there: written under another name in the same folder,
//! read back and checked, then swapped in one step. The old file goes to the Recycle Bin. For worker threads.
use crate::wide;
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    ptr::null,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};
use windows_sys::Win32::{
    Foundation::{ERROR_UNABLE_TO_MOVE_REPLACEMENT_2, HWND},
    Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW, REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW},
    UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NO_CONNECTED_ELEMENTS, FOF_NOCONFIRMATION, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW},
};
use winrust_common::{t, tf};

/// Where a picture went.
#[derive(Debug, PartialEq)]
pub(crate) struct Stored {
    pub(crate) path: PathBuf,
    pub(crate) old: Option<PathBuf>, // the file that was there, when it could not go to the Recycle Bin
}

/// Larger files are not read whole into memory.
const MOST: u64 = 1 << 30;

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    let too_big = || t!("Файл слишком большой.", "The file is too large.", ja: "ファイルが大きすぎます。", pt: "O arquivo é grande demais.", zh: "文件太大。", es: "El archivo es demasiado grande.", de: "Die Datei ist zu groß.", fr: "Le fichier est trop volumineux.", tr: "Dosya çok büyük.", tw: "檔案太大。", uk: "Файл завеликий.").to_string();
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    if len > MOST || v.try_reserve_exact(len as usize + 1).is_err() {
        return Err(too_big());
    }
    f.take(MOST + 1).read_to_end(&mut v).map_err(|e| e.to_string())?;
    if v.len() as u64 > MOST { Err(too_big()) } else { Ok(v) }
}

fn exists(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// `stem` with `ext` in `dir`, with a number when that name is taken.
pub(crate) fn free_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let name = |n: u32| dir.join(if n < 2 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") });
    (1..10_000).map(name).find(|p| !exists(p)).unwrap_or_else(|| name(10_000))
}

/// A name for a changed picture beside the old one: "name (cropped).jpg".
pub(crate) fn beside(path: &Path, what: &str, ext: &str) -> PathBuf {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = if what.is_empty() { stem } else { format!("{stem} ({what})") };
    free_name(path.parent().unwrap_or(Path::new("")), &stem, ext)
}

fn write_beside(target: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let tmp = target.with_file_name(format!("~photoview.{}.{}.tmp", std::process::id(), SEQ.fetch_add(1, Relaxed)));
    let mut f = fs::File::create_new(&tmp)?;
    let done = f.write_all(bytes).and_then(|_| f.sync_all());
    drop(f);
    match done {
        Ok(()) => Ok(tmp),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn path16(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// Fails when somebody took the name meanwhile.
fn move_to_free(tmp: &Path, target: &Path) -> io::Result<()> {
    if unsafe { MoveFileExW(path16(tmp).as_ptr(), path16(target).as_ptr(), MOVEFILE_WRITE_THROUGH) } != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// `tmp` becomes `target` in one step, the old file gets the name `backup`. On an error both are where they were.
fn swap(tmp: &Path, target: &Path, backup: &Path) -> io::Result<()> {
    if unsafe { ReplaceFileW(path16(target).as_ptr(), path16(tmp).as_ptr(), path16(backup).as_ptr(), REPLACEFILE_IGNORE_MERGE_ERRORS, null(), null()) } != 0 {
        return Ok(());
    }
    let e = io::Error::last_os_error();
    if e.raw_os_error() == Some(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2 as i32) {
        // half done: the old file has the other name, the new one its first
        if move_to_free(tmp, target).is_ok() {
            return Ok(());
        }
        let _ = move_to_free(backup, target);
    }
    Err(e)
}

/// To the Recycle Bin without a question; Windows still asks before it would delete for good.
fn recycle(hwnd: isize, path: &Path) -> bool {
    let mut from = path16(&std::path::absolute(path).unwrap_or_else(|_| path.into()));
    from.push(0); // the list ends with a double NUL
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    (op.hwnd, op.wFunc, op.pFrom) = (hwnd as HWND, FO_DELETE, from.as_ptr());
    op.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NO_CONNECTED_ELEMENTS) as u16;
    unsafe { SHFileOperationW(&mut op) == 0 && op.fAnyOperationsAborted == 0 && !exists(path) }
}

/// Writes `bytes` as `target`. `over`: a file that is there may be replaced (the user said so); its name then ends in
/// "(original)" for the moment until it is in the Recycle Bin, so that it can be restored beside the new one.
/// `check` gets the bytes as they were read back from the disk.
pub(crate) fn put(hwnd: isize, target: &Path, bytes: &[u8], over: bool, check: impl FnOnce(&[u8]) -> Result<(), String>) -> Result<Stored, String> {
    // a link stays a link: the file it leads to is replaced
    let real = target.symlink_metadata().ok().filter(|m| m.file_type().is_symlink()).and_then(|_| fs::canonicalize(target).ok());
    let to = real.as_deref().unwrap_or(target);
    let there = exists(to);
    if there && !over {
        return Err(io::Error::from_raw_os_error(80).to_string()); // ERROR_FILE_EXISTS
    }
    let tmp = write_beside(to, bytes).map_err(|e| e.to_string())?;
    let failed = |e: String| {
        let _ = fs::remove_file(&tmp);
        Err(e)
    };
    match read(&tmp) {
        Ok(v) if v == bytes => {
            if let Err(e) = check(&v) {
                return failed(e);
            }
        }
        Ok(_) => return failed(t!("Записанный файл читается не так, как был записан.", "The written file does not read back as it was written.", ja: "書き込んだファイルが元の内容と一致しません。", pt: "O arquivo gravado não corresponde ao que foi escrito.", zh: "写入的文件与读回的内容不一致。", es: "El archivo escrito no coincide con lo que se escribió.", de: "Die geschriebene Datei stimmt beim Lesen nicht überein.", fr: "Le fichier relu ne correspond pas à ce qui a été écrit.", tr: "Yazılan dosya yazıldığı gibi okunmuyor.", tw: "寫入的檔案與讀回的內容不一致。", uk: "Записаний файл читається не так, як був записаний.").into()),
        Err(e) => return failed(e),
    }
    let mut old = None;
    let done = if there {
        let stem = to.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let ext = to.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let word = t!("оригинал", "original", ja: "元のファイル", pt: "original", zh: "原文件", es: "original", de: "Original", fr: "original", tr: "özgün", tw: "原始檔", uk: "оригінал");
        let backup = free_name(to.parent().unwrap_or(Path::new("")), &format!("{stem} ({word})"), &ext);
        let r = swap(&tmp, to, &backup);
        if r.is_ok() && !recycle(hwnd, &backup) && exists(&backup) {
            old = Some(backup);
        }
        r
    } else {
        move_to_free(&tmp, to)
    };
    match done {
        Ok(()) => Ok(Stored { path: target.into(), old }),
        Err(e) => failed(e.to_string()),
    }
}

/// Tells about a failure, in a box: it must not pass by.
pub(crate) fn complain(hwnd: HWND, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MessageBoxW};
    let title = t!("Просмотр фото", "Photo viewer", ja: "フォト ビューアー", pt: "Visualizador de fotos", zh: "图片查看器", es: "Visor de fotos", de: "Fotoanzeige", fr: "Visionneuse de photos", tr: "Fotoğraf görüntüleyici", tw: "相片檢視器", uk: "Перегляд фото");
    unsafe { MessageBoxW(hwnd, wide(text).as_ptr(), wide(title).as_ptr(), MB_ICONWARNING) };
}

/// The old file is still beside the new one.
pub(crate) fn tell_kept(hwnd: HWND, old: &Path) {
    let name = old.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    complain(hwnd, &tf!("Прежний файл не попал в корзину. Он остался рядом под именем «{}».", "The old file did not go to the Recycle Bin. It is still beside the new one, named “{}”.", ja: "元のファイルをごみ箱に移動できませんでした。同じフォルダーに「{}」という名前で残っています。", pt: "O arquivo antigo não foi para a Lixeira. Ele continua na mesma pasta com o nome “{}”.", zh: "旧文件未能移到回收站，仍以“{}”为名保留在旁边。", es: "El archivo anterior no llegó a la Papelera de reciclaje. Sigue junto al nuevo con el nombre «{}».", de: "Die alte Datei kam nicht in den Papierkorb. Sie liegt noch daneben und heißt „{}“.", fr: "L’ancien fichier n’a pas été placé dans la Corbeille. Il se trouve toujours à côté, sous le nom « {} ».", tr: "Eski dosya Geri Dönüşüm Kutusu'na gitmedi. Yeni dosyanın yanında “{}” adıyla duruyor.", tw: "舊檔案未能移至資源回收筒，仍以「{}」為名保留在旁邊。", uk: "Попередній файл не потрапив до кошика. Він лишився поруч під назвою «{}».", name));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("photoview-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(d: &Path) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn a_new_file_gets_a_free_name_and_never_overwrites() {
        let d = folder("new");
        let p = d.join("été.jpg");
        fs::write(&p, "old").unwrap();
        assert_eq!(beside(&p, "x", "jpg"), d.join("été (x).jpg"));
        assert_eq!(beside(&p, "", "jpg"), d.join("été (2).jpg"));
        assert_eq!(beside(&p, "", "png"), d.join("été.png"));
        assert!(put(0, &p, b"new", false, |_| Ok(())).is_err());
        assert_eq!((fs::read(&p).unwrap(), names(&d).len()), (b"old".to_vec(), 1));
        let q = d.join("q.jpg");
        assert_eq!(put(0, &q, b"new", false, |b| if b == b"new" { Ok(()) } else { Err("?".into()) }), Ok(Stored { path: q.clone(), old: None }));
        assert_eq!(fs::read(&q).unwrap(), b"new");
        assert!(move_to_free(&q, &p).is_err(), "taken meanwhile");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn a_file_that_fails_the_check_changes_nothing() {
        let d = folder("bad");
        let p = d.join("a.jpg");
        fs::write(&p, "old").unwrap();
        assert_eq!(put(0, &p, b"new", true, |_| Err("no".into())), Err("no".into()));
        assert_eq!((fs::read(&p).unwrap(), names(&d)), (b"old".to_vec(), vec!["a.jpg".to_string()]));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn swapping_keeps_the_old_file_under_the_other_name() {
        let d = folder("swap");
        let (p, tmp, backup) = (d.join("a.jpg"), d.join("t"), d.join("a (original).jpg"));
        fs::write(&p, "old").unwrap();
        fs::write(&tmp, "new").unwrap();
        swap(&tmp, &p, &backup).unwrap();
        assert_eq!((fs::read(&p).unwrap(), fs::read(&backup).unwrap(), names(&d).len()), (b"new".to_vec(), b"old".to_vec(), 2));
        let _ = fs::remove_dir_all(d);
    }
}
