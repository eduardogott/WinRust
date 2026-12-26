//! Before anything goes: the keys and values as a .reg file, tasks as .xml, and a list of everything, in a folder of its own
//! under %LOCALAPPDATA%\WinRust\uninstaller-backup. What cannot be saved is not removed.
use super::{Done, os, why};
use crate::left::{Item, Kind, policy::No, tasks};
use std::path::{Path, PathBuf};
use winrust_common::{folders, regtree, t, tf};

pub const DIR: &str = r"WinRust\uninstaller-backup";

/// The folder all backups are in.
pub fn home() -> Option<PathBuf> {
    folders::known(&windows_sys::Win32::UI::Shell::FOLDERID_LocalAppData).map(|l| l.join(DIR))
}

/// `2026-12-25 19-04-11 Foo Player`: letters a folder name can have, and never one Windows reads differently.
fn folder_name(stamp: &str, label: &str) -> String {
    let name: String = label.chars().map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { '_' }).take(60).collect();
    format!("{stamp} {name}").trim_end_matches([' ', '.']).to_string()
}

fn stamp() -> String {
    let t = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// A new folder; a second one in the same second gets a number.
fn new_dir(home: &Path, name: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(home)?;
    if folders::linked(home) {
        return Err(std::io::Error::other(home.display().to_string()));
    }
    let mut n = 1;
    loop {
        let dir = home.join(if n == 1 { name.to_string() } else { format!("{name} ({n})") });
        match std::fs::create_dir(&dir) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            r => return r.map(|()| dir),
        }
    }
}

/// The saved form of a registry item.
fn export(i: &Item) -> Result<String, u32> {
    if i.kind == Kind::Value { regtree::export_value(&i.path, &i.value) } else { regtree::export(&i.path) }
}

/// Saves `list`; the answers say for each item whether it may go. The folder is None when there was nothing to put in it.
pub fn save(label: &str, list: &[Item]) -> (Option<PathBuf>, Vec<Done>) {
    let Some(home) = home() else { return (None, list.iter().map(|_| Err(failed(""))).collect()) };
    save_in(&home, label, list)
}

fn failed(what: &str) -> String {
    tf!("Не удалось сохранить копию, поэтому не удалено {}", "Not removed, because the backup could not be saved {}", ja: "バックアップ {} を保存できなかったため削除していません", pt: "Não removido, porque o backup não pôde ser salvo {}", zh: "未删除，因为无法保存备份 {}", es: "No se quitó porque no se pudo guardar la copia {}", de: "Nicht entfernt, weil die Sicherung nicht gespeichert werden konnte {}", fr: "Non supprimé, car la sauvegarde n’a pas pu être enregistrée {}", tr: "Yedek kaydedilemediği için kaldırılmadı {}", tw: "無法儲存備份，因此未移除 {}", ko: "백업 {}을(를) 저장할 수 없어 제거하지 않았습니다", uk: "Не вдалося зберегти копію, тому не видалено {}", if what.is_empty() { String::new() } else { format!("({what})") }).trim_end().to_string()
}

fn save_in(home: &Path, label: &str, list: &[Item]) -> (Option<PathBuf>, Vec<Done>) {
    let dir = match new_dir(home, &folder_name(&stamp(), label)) {
        Ok(d) => d,
        Err(e) => return (None, list.iter().map(|_| Err(failed(&e.to_string()))).collect()),
    };
    let mut body = String::new();
    let mut out: Vec<Done> = vec![];
    for (n, i) in list.iter().enumerate() {
        out.push(match i.kind {
            Kind::Folder | Kind::Menu | Kind::Link => Ok(()), // the Recycle Bin keeps them
            Kind::Task if !tasks::allowed(&i.path) => Err(why(&No::Shared)),
            Kind::Task => {
                let _com = crate::com::Com::start();
                tasks::read(&i.path).map_err(|e| failed(&e.message())).and_then(|(_, xml)| {
                    let bytes: Vec<u8> = [0xFEFFu16].into_iter().chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
                    std::fs::write(dir.join(format!("task {}.xml", n + 1)), bytes).map_err(|e| failed(&e.to_string()))
                })
            }
            _ => export(i).map(|s| body.push_str(&s)).map_err(|e| failed(&os(e))),
        });
    }
    if !body.is_empty() {
        if let Err(e) = regtree::save(&dir.join("registry.reg"), &body) {
            for (i, o) in list.iter().zip(&mut out).filter(|(i, _)| i.is_registry()) {
                *o = Err(failed(&format!("{}, {e}", i.path)));
            }
        }
    }
    let head = t!("Папки и ярлыки лежат в корзине. Разделы реестра вернёт registry.reg, задания: schtasks /Create /XML.", "Folders and shortcuts are in the Recycle Bin. registry.reg brings the keys back, schtasks /Create /XML the tasks.", ja: "フォルダーとショートカットはごみ箱にあります。キーは registry.reg で、タスクは schtasks /Create /XML で復元できます。", pt: "Pastas e atalhos estão na Lixeira. registry.reg restaura as chaves; schtasks /Create /XML, as tarefas.", zh: "文件夹和快捷方式在回收站中。registry.reg 可还原注册表项，schtasks /Create /XML 可还原任务。", es: "Las carpetas y los accesos directos están en la Papelera. registry.reg restaura las claves; schtasks /Create /XML, las tareas.", de: "Ordner und Verknüpfungen liegen im Papierkorb. registry.reg stellt die Schlüssel wieder her, schtasks /Create /XML die Aufgaben.", fr: "Les dossiers et raccourcis sont dans la Corbeille. registry.reg rétablit les clés, schtasks /Create /XML les tâches.", tr: "Klasörler ve kısayollar Geri Dönüşüm Kutusu'nda. registry.reg anahtarları, schtasks /Create /XML görevleri geri getirir.", tw: "資料夾與捷徑在資源回收筒中。registry.reg 可還原機碼，schtasks /Create /XML 可還原工作。", ko: "폴더와 바로 가기는 휴지통에 있습니다. 키는 registry.reg로, 작업은 schtasks /Create /XML로 되돌릴 수 있습니다.", uk: "Папки та ярлики лежать у кошику. Розділи реєстру поверне registry.reg, завдання: schtasks /Create /XML.");
    let lines: String = list.iter().map(|i| i.text() + "\r\n").collect();
    let _ = std::fs::write(dir.join("list.txt"), format!("\u{FEFF}{head}\r\n\r\n{lines}"));
    (Some(dir), out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use winrust_common::reg;

    #[test]
    fn a_backup_folder_has_a_plain_name() {
        assert_eq!(folder_name("S", r"Foo: Bar\..\x?"), "S Foo_ Bar_.._x_");
        assert_eq!(folder_name("S", "Foo Inc. "), "S Foo Inc");
        assert_eq!(folder_name("S", ""), "S");
        assert!(folder_name("S", &"ü".repeat(500)).chars().count() < 70);
    }

    #[test]
    fn what_cannot_be_saved_may_not_go() {
        let home = std::env::temp_dir().canonicalize().unwrap().join(format!("rust-apps-backup-{}", std::process::id()));
        let key = r"HKCU\Software\rust-apps-backup-test";
        assert!(reg::set_text(key, "a", "1"));
        let list = [Item::new(Kind::Key, key), Item::new(Kind::Key, r"HKCU\Software\rust-apps-no-such-key"), Item::new(Kind::Folder, r"C:\x"), Item { value: "none".into(), ..Item::new(Kind::Value, key) }];
        let (dir, out) = save_in(&home, "Foo", &list);
        assert_eq!(out.iter().map(Result::is_ok).collect::<Vec<_>>(), [true, false, true, false]);
        let dir = dir.unwrap();
        let text: Vec<u16> = std::fs::read(dir.join("registry.reg")).unwrap().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let text = String::from_utf16(&text).unwrap();
        assert!(text.contains(r"[HKEY_CURRENT_USER\Software\rust-apps-backup-test]") && !text.contains("no-such-key"), "{text}");
        assert!(std::fs::read_to_string(dir.join("list.txt")).unwrap().contains(key));
        let (again, _) = save_in(&home, "Foo", &list[..1]);
        assert_ne!(again.unwrap(), dir, "never over an older backup");
        // no folder, no removal
        std::fs::remove_dir_all(&home).unwrap();
        std::fs::write(&home, "in the way").unwrap();
        assert!(save_in(&home, "Foo", &list).1.iter().all(Result::is_err));
        std::fs::remove_file(&home).unwrap();
        regtree::delete(key).unwrap();
    }
}
