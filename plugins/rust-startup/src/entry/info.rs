//! What a program file says about itself: icons, description, publisher, signature. Slow, so for worker threads; remembered per file.
use super::trust::{self, Sign};
use std::{collections::HashMap, ptr::null_mut, sync::Mutex, time::SystemTime};
use windows_sys::Win32::{
    Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
    UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON, SHGetFileInfoW},
};
use winrust_gui::gui::w;

/// Icon handles live as long as the program: the list and the details share them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub small: isize,
    pub large: isize,
    pub description: String,
    pub company: String,
    pub sign: Sign,
}

type Stamp = (u64, Option<SystemTime>);
static KNOWN: Mutex<Option<HashMap<String, (Stamp, Info)>>> = Mutex::new(None);
const MAX_VERSION: u32 = 1 << 20;

fn stamp(path: &str) -> Stamp {
    std::fs::metadata(path).map_or((0, None), |m| (m.len(), m.modified().ok()))
}

fn known(key: &str, stamp: Stamp) -> Option<Info> {
    let k = KNOWN.lock().unwrap();
    k.as_ref()?.get(key).filter(|(s, _)| *s == stamp).map(|(_, i)| i.clone())
}

fn keep(key: String, stamp: Stamp, info: &Info) {
    KNOWN.lock().unwrap().get_or_insert_default().insert(key, (stamp, info.clone()));
}

/// Icons and version strings of a file on this computer.
pub fn about(path: &str) -> Info {
    let (key, stamp) = (path.to_lowercase(), stamp(path));
    if let Some(i) = known(&key, stamp) {
        return i;
    }
    let (description, company) = version(path);
    let info = Info { small: icon(path, SHGFI_SMALLICON), large: icon(path, SHGFI_LARGEICON), description, company, sign: Sign::Pending };
    keep(key, stamp, &info);
    info
}

/// The same with the signature, which takes longer.
pub fn signed(path: &str) -> Info {
    let mut info = about(path);
    if info.sign == Sign::Pending {
        let stamp = stamp(path);
        info.sign = trust::check(path);
        keep(path.to_lowercase(), stamp, &info);
    }
    info
}

fn icon(path: &str, size: u32) -> isize {
    unsafe {
        let mut i: SHFILEINFOW = std::mem::zeroed();
        SHGetFileInfoW(w(path).as_ptr(), 0, &mut i, size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | size);
        i.hIcon as isize
    }
}

/// (FileDescription, CompanyName).
fn version(path: &str) -> (String, String) {
    let path = w(path);
    unsafe {
        let mut zero = 0;
        let size = GetFileVersionInfoSizeW(path.as_ptr(), &mut zero);
        if size == 0 || size > MAX_VERSION {
            return Default::default();
        }
        let mut b = vec![0u8; size as usize];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, b.as_mut_ptr().cast()) == 0 {
            return Default::default();
        }
        let ask = |what: &str| -> Option<&[u16]> {
            let (mut p, mut len) = (null_mut(), 0u32);
            // the length is in UTF-16 units for strings and in bytes for the language table; both stay inside the block
            let ok = VerQueryValueW(b.as_ptr().cast(), w(what).as_ptr(), &mut p, &mut len) != 0 && !p.is_null() && len > 0;
            let from = (p as usize).wrapping_sub(b.as_ptr() as usize);
            let room = b.len().checked_sub(from)? / 2;
            ok.then(|| std::slice::from_raw_parts(p as *const u16, (len as usize).min(room)))
        };
        let mut languages: Vec<String> = ask(r"\VarFileInfo\Translation").unwrap_or(&[]).as_chunks::<2>().0.iter().take(8).map(|c| format!("{:04x}{:04x}", c[0], c[1])).collect();
        languages.extend(["040904b0".into(), "040904e4".into()]);
        let text = |key: &str| languages.iter().find_map(|l| {
            let s = ask(&format!(r"\StringFileInfo\{l}\{key}"))?;
            Some(clean(&winrust_gui::gui::from_w(s))).filter(|s| !s.is_empty())
        }).unwrap_or_default();
        (text("FileDescription"), text("CompanyName"))
    }
}

/// One line of a reasonable length, whatever the file says.
pub fn clean(s: &str) -> String {
    line(s, 200)
}

/// The same for a command.
pub fn clean_long(s: &str) -> String {
    line(s, 2000)
}

fn line(s: &str, max: usize) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(max).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_without_anything_is_empty() {
        let path = std::env::temp_dir().join(format!("winrust-startup-info-{}.txt", std::process::id()));
        std::fs::write(&path, "x").unwrap();
        let p = path.to_string_lossy();
        assert_eq!(version(&p), Default::default());
        assert_eq!(about(&p).sign, Sign::Pending);
        assert_ne!(signed(&p).sign, Sign::Pending);
        assert_ne!(about(&p).sign, Sign::Pending, "remembered");
        std::fs::write(&path, "longer").unwrap();
        assert_eq!(about(&p).sign, Sign::Pending, "a changed file is looked at again");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn names_stay_one_line() {
        assert_eq!(clean(" a\r\nb\t"), "a  b");
        assert_eq!(clean(&"я".repeat(500)).chars().count(), 200);
    }
}
