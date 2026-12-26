//! Places that start programs and that a normal program never touches: Winlogon, AppInit_DLLs, IFEO debuggers.
//! Only what differs from Windows' default is listed, and nothing is changed from here.
use super::{Item, Source};
use crate::reg;

const WINLOGON: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
const IFEO: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";
const APPINIT: [(&str, &str); 2] = [
    ("AppInit_DLLs", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Windows"),
    ("AppInit_DLLs (32-bit)", r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows NT\CurrentVersion\Windows"),
];

/// Windows' own value of Winlogon's `Shell` or `Userinit`; `windows` is the Windows folder.
pub fn winlogon_default(name: &str, value: &str, windows: &str) -> bool {
    let windows = windows.to_lowercase();
    let v = value.trim().trim_end_matches(',').trim().trim_matches('"').to_lowercase().replace("%systemroot%", &windows).replace("%windir%", &windows);
    let v = v.strip_prefix(&windows).map_or(v.as_str(), |rest| rest.trim_start_matches('\\'));
    match name {
        "Shell" => v == "explorer.exe",
        "Userinit" => v == "userinit.exe" || v == r"system32\userinit.exe",
        _ => false,
    }
}

pub(super) fn winlogon() -> Vec<Item> {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut out = vec![];
    for hive in ["HKLM", "HKCU"] {
        for name in ["Shell", "Userinit"] {
            let Some(command) = reg::get_text(&format!(r"{hive}\{WINLOGON}"), name) else { continue };
            if !command.trim().is_empty() && !winlogon_default(name, &command, &windows) {
                out.push(Item { name: format!(r"{hive}\{name}"), command, source: Source::Winlogon, enabled: true });
            }
        }
    }
    out
}

/// Libraries loaded into every program with a window. Windows ignores them unless LoadAppInit_DLLs is set.
pub(super) fn appinit() -> Vec<Item> {
    APPINIT.iter().filter_map(|(name, key)| {
        let command = reg::get_text(key, "AppInit_DLLs").filter(|v| !v.trim().is_empty())?;
        Some(Item { name: name.to_string(), command, source: Source::AppInit, enabled: reg::get_dword(key, "LoadAppInit_DLLs").is_some_and(|v| v != 0) })
    }).collect()
}

/// Named after the program that is replaced.
pub(super) fn debuggers() -> Vec<Item> {
    reg::subkeys(IFEO).into_iter().filter_map(|name| {
        let command = reg::get_text(&format!(r"{IFEO}\{name}"), "Debugger").filter(|v| !v.trim().is_empty())?;
        Some(Item { name, command, source: Source::Debugger, enabled: true })
    }).collect()
}

/// The key an entry of these places is in.
pub(super) fn key(item: &Item) -> Option<String> {
    match item.source {
        Source::Winlogon => Some(format!(r"{}\{WINLOGON}", item.name.split('\\').next()?)),
        Source::AppInit => APPINIT.iter().find(|a| a.0 == item.name).map(|a| a.1.to_string()),
        Source::Debugger => Some(format!(r"{IFEO}\{}", item.name)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::winlogon_default;

    #[test]
    fn windows_own_values_are_not_unusual() {
        let d = |n: &str, v: &str| winlogon_default(n, v, r"C:\Windows");
        for v in ["explorer.exe", "Explorer.EXE ", r"C:\WINDOWS\explorer.exe", r"%SystemRoot%\explorer.exe", r#""C:\Windows\explorer.exe""#] {
            assert!(d("Shell", v), "{v}");
        }
        for v in [r"C:\Windows\system32\userinit.exe,", "userinit.exe", r"c:\windows\System32\Userinit.exe", r"%windir%\system32\userinit.exe , "] {
            assert!(d("Userinit", v), "{v}");
        }
        for v in ["explorer.exe, bad.exe", r"C:\Users\x\explorer.exe", r"C:\Windows2\explorer.exe", "explorer.exe bad"] {
            assert!(!d("Shell", v), "{v}");
        }
        assert!(!d("Userinit", r"C:\Windows\system32\userinit.exe,C:\bad.exe,"));
        assert!(!d("Userinit", "explorer.exe") && !d("Shell", "userinit.exe"));
    }
}
