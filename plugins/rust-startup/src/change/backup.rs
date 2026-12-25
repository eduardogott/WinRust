//! A copy of an entry before it is deleted: a .reg file, the file itself, or the task's XML, in %LOCALAPPDATA%\WinRust\startup-backup.
use crate::entry::{com, info};
use std::{fs, io::Write, path::PathBuf};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use winrust_common::{autostart::{Item, Source}, files::is_device_name, reg};

pub fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\startup-backup"))
}

/// Saves the entry; the text says why it could not.
pub fn save(item: &Item) -> Result<PathBuf, String> {
    let dir = folder().ok_or("LOCALAPPDATA")?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (bytes, ext) = match item.source {
        Source::Task => (utf16(&com::task_xml(&item.name).map_err(|e| std::io::Error::from_raw_os_error(e as i32).to_string())?), "xml"),
        Source::UserFolder | Source::CommonFolder => return copy_file(item, dir),
        s => {
            let key = s.run_key().ok_or("no key")?;
            let (name, ty, data) = reg::values(&key).into_iter().find(|v| v.0 == item.name).ok_or_else(|| item.name.clone())?;
            (utf16(&reg_file(&key, &name, ty, &data).ok_or_else(|| info::clean(&name))?), "reg")
        }
    };
    let (path, mut f) = create(&dir, &item.name, ext).map_err(|e| e.to_string())?;
    if let Err(e) = f.write_all(&bytes).and_then(|()| f.sync_all()) {
        drop(f);
        let _ = fs::remove_file(&path);
        return Err(e.to_string());
    }
    Ok(path)
}

fn copy_file(item: &Item, dir: PathBuf) -> Result<PathBuf, String> {
    let (stem, ext) = item.name.rsplit_once('.').unwrap_or((&item.name, ""));
    let (path, mut to) = create(&dir, stem, &safe(ext)).map_err(|e| e.to_string())?;
    let r = fs::File::open(&item.command).and_then(|mut from| std::io::copy(&mut from, &mut to)).and_then(|_| to.sync_all());
    if let Err(e) = r {
        drop(to);
        let _ = fs::remove_file(&path);
        return Err(e.to_string());
    }
    Ok(path)
}

/// A new file named after the time and the entry; an older copy is never overwritten.
fn create(dir: &std::path::Path, name: &str, ext: &str) -> std::io::Result<(PathBuf, fs::File)> {
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let stamp = format!("{}-{:02}-{:02} {:02}{:02}{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    let dot = if ext.is_empty() { "" } else { "." };
    let mut last = std::io::Error::from(std::io::ErrorKind::AlreadyExists);
    for n in 1..100 {
        let more = if n == 1 { String::new() } else { format!(" ({n})") };
        let path = dir.join(format!("{stamp} {}{more}{dot}{ext}", safe(name)));
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// A part of a file name out of any text: no separators, streams or dots at the end.
fn safe(name: &str) -> String {
    let s: String = name.trim_start_matches('\\').chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).take(80).collect();
    let s = s.trim_end_matches(['.', ' ']).to_string();
    if is_device_name(&s) { format!("_{s}") } else { s }
}

fn utf16(s: &str) -> Vec<u8> {
    [0xFF, 0xFE].into_iter().chain(s.encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

/// One value as the Registry Editor exports it. None for a name the format cannot hold.
fn reg_file(key: &str, name: &str, ty: u32, data: &[u8]) -> Option<String> {
    let (hive, rest) = key.split_once('\\')?;
    let hive = match hive {
        "HKCU" => "HKEY_CURRENT_USER",
        "HKLM" => "HKEY_LOCAL_MACHINE",
        _ => return None,
    };
    if name.chars().any(char::is_control) {
        return None;
    }
    let quoted = |s: &str| format!("\"{}\"", s.replace('\\', r"\\").replace('"', "\\\""));
    let name = if name.is_empty() { "@".to_string() } else { quoted(name) };
    let plain = reg::text(ty, data).filter(|s| ty == 1 && !s.chars().any(char::is_control) && round_trips(s, data));
    let value = match plain {
        Some(s) => quoted(&s),
        None => format!("hex({ty:x}):{}", data.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(",")),
    };
    Some(format!("Windows Registry Editor Version 5.00\r\n\r\n[{hive}\\{rest}]\r\n{name}={value}\r\n\r\n"))
}

/// The text gives exactly these bytes again: half a surrogate pair or a missing end does not.
fn round_trips(s: &str, data: &[u8]) -> bool {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).eq(data.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sz(s: &str) -> Vec<u8> {
        s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn a_value_as_a_reg_file() {
        let key = r"HKCU\Software\Run";
        let text = reg_file(key, r#"A "b" \c"#, 1, &sz(r#""C:\x y\a.exe" /q"#)).unwrap();
        assert_eq!(text, "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\Run]\r\n\"A \\\"b\\\" \\\\c\"=\"\\\"C:\\\\x y\\\\a.exe\\\" /q\"\r\n\r\n");
        assert!(reg_file(r"HKLM\S", "", 2, &sz("a")).unwrap().contains("[HKEY_LOCAL_MACHINE\\S]\r\n@=hex(2):61,00,00,00\r\n"));
        assert!(reg_file(key, "n", 1, &sz("a\r\n[HKEY_LOCAL_MACHINE]")).unwrap().contains("=hex(1):61,00,0d,00,"), "a line break cannot start a new key");
        assert!(reg_file(key, "n", 1, &[0x61, 0]).unwrap().contains("=hex(1):61,00\r\n"), "without its end it stays as it is");
        assert_eq!(reg_file(key, "n\r\n[x]", 1, &sz("a")), None);
        assert_eq!(reg_file(r"HKU\x", "n", 1, &sz("a")), None);
    }

    #[test]
    fn file_names_are_only_names() {
        assert_eq!(safe(r"\Vendor\Up:date?"), "Vendor_Up_date_");
        assert_eq!(safe("..\\..\\x. ."), ".._.._x");
        assert_eq!(safe("con"), "_con");
        assert_eq!(safe(&"я".repeat(300)).chars().count(), 80);
    }

    #[test]
    fn a_second_copy_does_not_replace_the_first() {
        let dir = std::env::temp_dir().join(format!("winrust-startup-backup-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (a, _) = create(&dir, "x", "reg").unwrap();
        let (b, _) = create(&dir, "x", "reg").unwrap();
        assert_ne!(a, b);
        fs::remove_dir_all(dir).unwrap();
    }
}
