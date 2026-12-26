//! Leading out of the window: the file, the place an entry is in, the clipboard.
use crate::entry::Entry;
use std::path::Path;
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND},
    System::{DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData}, Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock}},
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};
use winrust_common::{autostart::Source, launch, reg};
use winrust_gui::gui::w;

/// The way to an entry's place in Windows' own tools.
#[derive(Debug, PartialEq)]
pub enum Way {
    /// A key, written out as the registry editors show it.
    Key(String),
    File(String),
    Tasks,
    Apps,
}

pub fn way(e: &Entry) -> Option<Way> {
    match e.item.source {
        Source::Task => Some(Way::Tasks),
        Source::Package => Some(Way::Apps),
        Source::UserFolder | Source::CommonFolder => Some(Way::File(e.item.command.clone())),
        _ => long_key(&e.item.registry_key()?).map(Way::Key),
    }
}

fn long_key(key: &str) -> Option<String> {
    let (hive, rest) = key.split_once('\\')?;
    let hive = match hive {
        "HKCU" => "HKEY_CURRENT_USER",
        "HKLM" => "HKEY_LOCAL_MACHINE",
        _ => return None,
    };
    Some(format!(r"{hive}\{rest}"))
}

/// false: nothing was started.
pub fn go(h: HWND, way: &Way) -> bool {
    match way {
        Way::Key(key) => registry(h, key),
        Way::File(f) => {
            winrust_common::reveal(f);
            true
        }
        Way::Tasks => launch::program(&launch::system_program("taskschd.msc")),
        Way::Apps => launch::url("ms-settings:startupapps"),
    }
}

/// The editor opens the key it showed last, so the key is written there first. WinRust's editor may stand in for Windows'
/// and does not look there: the path is on the clipboard too.
fn registry(h: HWND, key: &str) -> bool {
    reg::set_text(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Applets\Regedit", "LastKey", key);
    copy(h, key);
    let explorer = launch::system_program("explorer.exe");
    let exe = Path::new(&explorer).with_file_name("regedit.exe");
    // it asks for administrator rights itself, which only the shell can pass on
    unsafe { ShellExecuteW(h, w("open").as_ptr(), w(&exe.to_string_lossy()).as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) as isize > 32 }
}

pub fn folder(path: &Path) -> bool {
    let exe = winrust_common::file_manager().unwrap_or_else(|| launch::system_program("explorer.exe").into());
    launch::executable_args(&exe, &[&path.to_string_lossy()])
}

pub fn copy(h: HWND, text: &str) -> bool {
    let text = w(text);
    unsafe {
        if OpenClipboard(h) == 0 {
            return false;
        }
        EmptyClipboard();
        let g = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2);
        let p = if g.is_null() { std::ptr::null_mut() } else { GlobalLock(g) };
        let mut done = false;
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr(), p.cast(), text.len());
            GlobalUnlock(g);
            done = !SetClipboardData(13, g).is_null(); // CF_UNICODETEXT; the clipboard owns the memory from here
        }
        if !done && !g.is_null() {
            GlobalFree(g);
        }
        CloseClipboard();
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winrust_common::autostart::Item;

    #[test]
    fn each_place_has_a_way_to_it() {
        let to = |source, name: &str, command: &str| way(&crate::entry::describe(Item { name: name.into(), command: command.into(), source, enabled: true }));
        assert_eq!(to(Source::HkcuRun, "x", "y"), Some(Way::Key(r"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run".into())));
        assert_eq!(to(Source::Service, "Steam", "s.exe"), Some(Way::Key(r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\Steam".into())));
        assert_eq!(to(Source::UserFolder, "a.url", r"C:\no\a.url"), Some(Way::File(r"C:\no\a.url".into())));
        assert_eq!(to(Source::Task, r"\a", "x"), Some(Way::Tasks));
        for s in Source::ALL {
            // these two are named after their value, not freely
            let name = match s {
                Source::Winlogon => r"HKLM\Shell",
                Source::AppInit => "AppInit_DLLs",
                _ => "x",
            };
            assert!(to(s, name, "y").is_some(), "{s:?}");
        }
        assert_eq!(long_key(r"HKU\x"), None);
    }
}
