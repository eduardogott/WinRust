//! Whole registry keys: saved as .reg text (what regedit imports) and deleted. For code that deletes, so everything here is
//! strict: a key that cannot be read in full is an error, and a registry link is refused, never followed. A link lets a
//! program that may write one key point an administrator's delete at another.
use std::{fmt::Write, io, path::Path, ptr::{null, null_mut}};
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::DELETE, System::Registry::*};

const MAX_DEPTH: u32 = 64;
const MAX_TEXT: usize = 64 << 20; // a key with more than this is no leftover setting
/// The first line of a .reg file.
pub const HEAD: &str = "Windows Registry Editor Version 5.00\r\n";

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn check(rc: u32) -> Result<(), u32> {
    if rc == ERROR_SUCCESS { Ok(()) } else { Err(rc) }
}

/// An open key.
struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

/// One value as stored.
pub type Value = (String, u32, Vec<u8>);

impl Key {
    /// Opens one subkey; ERROR_NOT_SUPPORTED for a link.
    fn child(&self, name: &str, access: u32) -> Result<Key, u32> {
        if name.is_empty() || name.contains(['\\', '\0']) {
            return Err(ERROR_BAD_PATHNAME);
        }
        let mut k = null_mut();
        check(unsafe { RegOpenKeyExW(self.0, w(name).as_ptr(), REG_OPTION_OPEN_LINK, access, &mut k) })?;
        let (k, mut ty) = (Key(k), 0);
        let rc = unsafe { RegQueryValueExW(k.0, w("SymbolicLinkValue").as_ptr(), null(), &mut ty, null_mut(), null_mut()) };
        if rc == ERROR_SUCCESS && ty == REG_LINK { Err(ERROR_NOT_SUPPORTED) } else { Ok(k) }
    }

    fn values(&self) -> Result<Vec<Value>, u32> {
        let (mut out, mut name, mut data) = (vec![], vec![0u16; 16384], vec![0u8; 4096]);
        loop {
            let (mut nl, mut dl, mut ty) = (name.len() as u32, data.len() as u32, 0);
            match unsafe { RegEnumValueW(self.0, out.len() as u32, name.as_mut_ptr(), &mut nl, null(), &mut ty, data.as_mut_ptr(), &mut dl) } {
                ERROR_SUCCESS => out.push((exact(&name[..nl as usize])?, ty, data[..dl as usize].to_vec())),
                ERROR_NO_MORE_ITEMS => return Ok(out),
                ERROR_MORE_DATA if data.len() < MAX_TEXT => data.resize((dl as usize).max(data.len() * 2), 0),
                e => return Err(e),
            }
        }
    }

    fn subkeys(&self) -> Result<Vec<String>, u32> {
        let (mut out, mut name) = (vec![], [0u16; 256]); // key names are at most 255 characters
        loop {
            let mut n = name.len() as u32;
            match unsafe { RegEnumKeyExW(self.0, out.len() as u32, name.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) } {
                ERROR_SUCCESS => out.push(exact(&name[..n as usize])?),
                ERROR_NO_MORE_ITEMS => return Ok(out),
                e => return Err(e),
            }
        }
    }
}

/// A name that a .reg file can hold without change.
fn exact(name: &[u16]) -> Result<String, u32> {
    String::from_utf16(name).ok().filter(|s| !s.contains(['\r', '\n'])).ok_or(ERROR_INVALID_DATA)
}

/// The parts of the registry this module opens, each with the name .reg files use. Links on the way to them are Windows' own
/// (CurrentControlSet is one); below them every step is checked.
const BASES: [(&str, &str); 4] = [
    (r"HKLM\SOFTWARE\WOW6432Node", "HKEY_LOCAL_MACHINE"), (r"HKLM\SOFTWARE", "HKEY_LOCAL_MACHINE"),
    (r"HKLM\SYSTEM\CurrentControlSet\Services", "HKEY_LOCAL_MACHINE"), (r"HKCU\Software", "HKEY_CURRENT_USER"),
];

/// `HKLM\SOFTWARE\a\b` -> its base and ["a", "b"]; None outside the bases, for a base itself and for an empty step.
pub fn steps(path: &str) -> Option<(&'static str, Vec<&str>)> {
    let (base, rest) = BASES.iter().find_map(|(b, _)| {
        let rest = path.get(..b.len()).filter(|p| p.eq_ignore_ascii_case(b)).and_then(|_| path[b.len()..].strip_prefix('\\'))?;
        Some((*b, rest))
    })?;
    let steps: Vec<&str> = rest.split('\\').collect();
    steps.iter().all(|s| !s.is_empty() && !s.contains(['\0', '\r', '\n'])).then_some((base, steps))
}

/// The key above the last step of `path`, opened step by step, and that last step.
fn parent(path: &str) -> Result<(Key, &str), u32> {
    let (base, mut steps) = steps(path).ok_or(ERROR_BAD_PATHNAME)?;
    let last = steps.pop().ok_or(ERROR_BAD_PATHNAME)?;
    let (root, sub) = base.split_once('\\').ok_or(ERROR_BAD_PATHNAME)?;
    let mut k = null_mut();
    check(unsafe { RegOpenKeyExW(if root == "HKCU" { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE }, w(sub).as_ptr(), 0, KEY_READ, &mut k) })?;
    let mut k = Key(k);
    for s in steps {
        k = k.child(s, KEY_READ)?;
    }
    Ok((k, last))
}

/// One value as a line of a .reg file, with the decoded text in a comment above it so that a person can read the backup.
pub fn line(name: &str, ty: u32, data: &[u8]) -> String {
    let name = if name.is_empty() { "@".into() } else { format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")) };
    let hex = || data.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(",");
    let value = match ty {
        REG_DWORD if data.len() == 4 => format!("dword:{:08x}", u32::from_le_bytes([data[0], data[1], data[2], data[3]])),
        REG_BINARY => format!("hex:{}", hex()),
        t => format!("hex({t:x}):{}", hex()), // exact bytes for every other type, texts included
    };
    let note = matches!(ty, REG_SZ | REG_EXPAND_SZ | REG_MULTI_SZ).then(|| {
        let u: Vec<u16> = data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        format!("; {}\r\n", String::from_utf16_lossy(&u).trim_end_matches('\0').replace(['\0', '\r', '\n'], " | "))
    });
    format!("{}{name}={value}\r\n", note.unwrap_or_default())
}

fn dump(k: &Key, path: &str, depth: u32, out: &mut String) -> Result<(), u32> {
    let _ = write!(out, "\r\n[{path}]\r\n");
    for (name, ty, data) in k.values()? {
        out.push_str(&line(&name, ty, &data));
    }
    if depth >= MAX_DEPTH || out.len() > MAX_TEXT {
        return Err(ERROR_BUFFER_OVERFLOW);
    }
    for s in k.subkeys()? {
        dump(&k.child(&s, KEY_READ)?, &format!(r"{path}\{s}"), depth + 1, out)?;
    }
    Ok(())
}

/// The name .reg files use: `HKEY_LOCAL_MACHINE\...`.
fn long(path: &str) -> String {
    let root = BASES.iter().find(|(b, _)| path.get(..4).is_some_and(|p| p.eq_ignore_ascii_case(&b[..4]))).map_or("", |b| b.1);
    format!("{root}{}", path.get(4..).unwrap_or(""))
}

/// The key and everything below it as .reg text without `HEAD`.
pub fn export(path: &str) -> Result<String, u32> {
    let (parent, last) = parent(path)?;
    let mut out = String::new();
    dump(&parent.child(last, KEY_READ)?, &long(path), 0, &mut out)?;
    Ok(out)
}

/// One value of a key as .reg text without `HEAD`; ERROR_FILE_NOT_FOUND when there is none of that name.
pub fn export_value(path: &str, name: &str) -> Result<String, u32> {
    let (parent, last) = parent(path)?;
    let v = parent.child(last, KEY_READ)?.values()?.into_iter().find(|v| v.0.eq_ignore_ascii_case(name)).ok_or(ERROR_FILE_NOT_FOUND)?;
    Ok(format!("\r\n[{}]\r\n{}", long(path), line(&v.0, v.1, &v.2)))
}

/// Writes `HEAD` and `body` as regedit does (UTF-16); never over a file that is there.
pub fn save(file: &Path, body: &str) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(HEAD.encode_utf16().chain(body.encode_utf16()).flat_map(u16::to_le_bytes));
    let mut f = std::fs::File::create_new(file)?;
    io::Write::write_all(&mut f, &bytes)?;
    f.sync_all()
}

/// Refuses a tree that holds a link or cannot be read, before anything in it is deleted.
fn sound(k: &Key, depth: u32) -> Result<(), u32> {
    if depth >= MAX_DEPTH {
        return Err(ERROR_BUFFER_OVERFLOW);
    }
    k.subkeys()?.iter().try_for_each(|s| sound(&k.child(s, KEY_READ)?, depth + 1))
}

fn remove(parent: &Key, name: &str) -> Result<(), u32> {
    let k = parent.child(name, KEY_READ | DELETE)?;
    for s in k.subkeys()? {
        remove(&k, &s)?;
    }
    drop(k);
    check(unsafe { RegDeleteKeyExW(parent.0, w(name).as_ptr(), 0, 0) })
}

/// Deletes the key with everything below it. A failure half way leaves the rest: the caller has the export.
pub fn delete(path: &str) -> Result<(), u32> {
    let (parent, last) = parent(path)?;
    sound(&parent.child(last, KEY_READ | DELETE)?, 0)?;
    remove(&parent, last)
}

/// Deletes one value of a key.
pub fn delete_value(path: &str, name: &str) -> Result<(), u32> {
    let (parent, last) = parent(path)?;
    let k = parent.child(last, KEY_READ | KEY_SET_VALUE)?;
    check(unsafe { RegDeleteValueW(k.0, w(name).as_ptr()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reg;

    #[test]
    fn only_steps_below_the_known_parts_are_taken() {
        assert_eq!(steps(r"hklm\software\Foo\Bar"), Some((r"HKLM\SOFTWARE", vec!["Foo", "Bar"])));
        assert_eq!(steps(r"HKLM\SOFTWARE\wow6432node\Foo"), Some((r"HKLM\SOFTWARE\WOW6432Node", vec!["Foo"])));
        assert_eq!(steps(r"HKLM\SYSTEM\CurrentControlSet\Services\x"), Some((r"HKLM\SYSTEM\CurrentControlSet\Services", vec!["x"])));
        for bad in ["", r"HKLM\SOFTWARE", r"HKLM\SOFTWARE\", r"HKLM\SOFTWARE\a\\b", r"HKLM\SOFTWAREx\a", r"HKLM\SYSTEM\Setup\a", r"HKCR\x", r"HKCU\Software\a\", "HKCU\\Software\\a\nb", "é"] {
            assert_eq!(steps(bad), None, "{bad:?}");
        }
        // the 32-bit part itself is a step of the 64-bit one: whoever deletes refuses that name
        assert_eq!(steps(r"HKLM\SOFTWARE\WOW6432Node"), Some((r"HKLM\SOFTWARE", vec!["WOW6432Node"])));
        assert_eq!(long(r"HKCU\Software\x"), r"HKEY_CURRENT_USER\Software\x");
    }

    #[test]
    fn values_are_written_as_regedit_writes_them() {
        assert_eq!(line("a\\\"b", REG_DWORD, &7u32.to_le_bytes()), "\"a\\\\\\\"b\"=dword:00000007\r\n");
        assert_eq!(line("", REG_SZ, &[65, 0, 0, 0]), "; A\r\n@=hex(1):41,00,00,00\r\n");
        assert_eq!(line("x", REG_BINARY, &[1, 255]), "\"x\"=hex:01,ff\r\n");
        assert_eq!(line("x", REG_DWORD, &[1]), "\"x\"=hex(4):01\r\n");
        // a line break in a text must not end the comment: the rest would be read as a line of its own
        let evil: Vec<u8> = "a\r\n[-HKEY_LOCAL_MACHINE\\x]".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(line("x", REG_SZ, &evil).matches("\r\n").count(), 2);
    }

    #[test]
    fn a_key_is_exported_and_deleted_and_nothing_beside_it() {
        let k = r"HKCU\Software\winrust-regtree-test\App";
        for (path, name, v) in [(k, "a", "1"), (&format!(r"{k}\Sub\Deep"), "", "x"), (r"HKCU\Software\winrust-regtree-test\Application", "b", "2")] {
            assert!(reg::set_text(path, name, v));
        }
        let text = export(k).unwrap();
        assert!(text.contains("[HKEY_CURRENT_USER\\Software\\winrust-regtree-test\\App\\Sub\\Deep]\r\n; x\r\n@=hex(1)"), "{text}");
        assert!(!text.contains("Application"));
        assert_eq!(export_value(k, "A").unwrap(), "\r\n[HKEY_CURRENT_USER\\Software\\winrust-regtree-test\\App]\r\n; 1\r\n\"a\"=hex(1):31,00,00,00\r\n");
        assert_eq!(export_value(k, "none"), Err(ERROR_FILE_NOT_FOUND));
        delete_value(k, "a").unwrap();
        assert!(!reg::exists(k, Some("a")));
        delete(k).unwrap();
        assert!(!reg::exists(k, None) && reg::exists(r"HKCU\Software\winrust-regtree-test\Application", Some("b")));
        assert_eq!(delete(k), Err(ERROR_FILE_NOT_FOUND));
        delete(r"HKCU\Software\winrust-regtree-test").unwrap();
    }

    #[test]
    fn a_link_is_refused_and_its_target_stays() {
        let base = r"HKCU\Software\winrust-regtree-link";
        assert!(reg::set_text(&format!(r"{base}\Target"), "keep", "1") && reg::set_text(&format!(r"{base}\App\Sub"), "x", "1"));
        let (parent, _) = parent(&format!(r"{base}\App\Link")).unwrap();
        let mut k = null_mut();
        let rc = unsafe { RegCreateKeyExW(parent.0, w("Link").as_ptr(), 0, null(), REG_OPTION_VOLATILE | REG_OPTION_CREATE_LINK, KEY_WRITE, null(), &mut k, null_mut()) };
        assert_eq!(rc, 0);
        let link = Key(k);
        // the registry's inner name of the target
        let sid = user_sid();
        let to: Vec<u8> = format!(r"\Registry\User\{sid}\Software\winrust-regtree-link\Target").encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(unsafe { RegSetValueExW(link.0, w("SymbolicLinkValue").as_ptr(), 0, REG_LINK, to.as_ptr(), to.len() as u32) }, 0);
        for r in [export(&format!(r"{base}\App")).map(|_| ()), delete(&format!(r"{base}\App")), delete(&format!(r"{base}\App\Link")), export(&format!(r"{base}\App\Link\x")).map(|_| ())] {
            assert_eq!(r, Err(ERROR_NOT_SUPPORTED));
        }
        assert!(reg::exists(&format!(r"{base}\Target"), Some("keep")) && reg::exists(&format!(r"{base}\App\Sub"), Some("x")), "nothing was deleted");
        unsafe { RegDeleteValueW(link.0, w("SymbolicLinkValue").as_ptr()) };
        drop(link);
        let _ = delete(base);
    }

    fn user_sid() -> String {
        reg::subkeys("HKU").into_iter().find(|s| s.starts_with("S-1-5-21-") && !s.ends_with("_Classes")).expect("a signed-in user")
    }
}
