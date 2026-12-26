//! Startup tasks of packaged (Store) apps. Windows keeps the switch of each in the user's own registry; Task Manager writes the same value.
use super::{Item, Source};
use crate::reg;

const APPS: &str = r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";
const REPOSITORY: &str = r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";

/// StartupTaskState. The user can switch between these two and "off until the app asks"; policy states are not ours to change.
const OFF_BY_USER: u32 = 1;
const ON: u32 = 2;

/// (switched on, may be changed) of a state value. None: no startup task.
pub fn state(v: u32) -> Option<(bool, bool)> {
    Some(match v {
        0 | OFF_BY_USER => (false, true),
        ON => (true, true),
        3 => (false, false),
        4 => (true, false),
        _ => return None,
    })
}

/// The name of the package's folder and the publisher's id: `Name_1.2.3.4_x64__hash` -> `Name_hash`.
pub fn family_of(full: &str) -> Option<String> {
    let parts: Vec<&str> = full.split('_').collect();
    let [name, _, _, _, hash] = parts[..] else { return None };
    (!name.is_empty() && !hash.is_empty()).then(|| format!("{name}_{hash}"))
}

/// Microsoft's own publisher ids; Windows checks the package's signature against them on install.
pub fn microsoft_family(family: &str) -> bool {
    matches!(family.rsplit('_').next(), Some("8wekyb3d8bbwe" | "cw5n1h2txyewy"))
}

/// Items are named `<family>\<task>`.
pub(super) fn read() -> Vec<Item> {
    let mut out = vec![];
    for family in reg::subkeys(APPS) {
        for task in reg::subkeys(&format!(r"{APPS}\{family}")) {
            let Some((enabled, _)) = reg::get_dword(&format!(r"{APPS}\{family}\{task}"), "State").and_then(state) else { continue };
            out.push(Item { name: format!(r"{family}\{task}"), command: String::new(), source: Source::Package, enabled });
        }
    }
    out
}

/// May the user switch it (a policy may hold it)?
pub fn changeable(name: &str) -> bool {
    reg::get_dword(&format!(r"{APPS}\{name}"), "State").and_then(state).is_some_and(|s| s.1)
}

pub(super) fn set(name: &str, on: bool) -> Result<(), u32> {
    if !changeable(name) {
        return Err(5);
    }
    let key = format!(r"{APPS}\{name}");
    if on {
        reg::set_value(&key, "UserEnabledStartupOnce", 4, &1u32.to_le_bytes())?;
        return reg::set_value(&key, "State", 4, &ON.to_le_bytes());
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32);
    reg::set_value(&key, "LastDisabledTime", 4, &now.to_le_bytes())?;
    reg::set_value(&key, "State", 4, &OFF_BY_USER.to_le_bytes())
}

/// (family, DisplayName as stored: often an `@{..}` resource, folder) of the packages the user has.
pub fn installed() -> Vec<(String, String, String)> {
    reg::subkeys(REPOSITORY).into_iter().filter_map(|full| {
        let key = format!(r"{REPOSITORY}\{full}");
        Some((family_of(&full)?, reg::get_text(&key, "DisplayName").unwrap_or_default(), reg::get_text(&key, "PackageRootFolder").unwrap_or_default()))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states() {
        assert_eq!([0, 1, 2, 3, 4, 5].map(state), [Some((false, true)), Some((false, true)), Some((true, true)), Some((false, false)), Some((true, false)), None]);
    }

    #[test]
    fn families() {
        assert_eq!(family_of("SpotifyAB.SpotifyMusic_1.2.3.0_x64__zpdnekdrzrea0").as_deref(), Some("SpotifyAB.SpotifyMusic_zpdnekdrzrea0"));
        assert_eq!(family_of("A_1.0_neutral_split.scale-100_h").as_deref(), Some("A_h"));
        assert_eq!(family_of("nonsense"), None);
        assert_eq!(family_of("____"), None);
        assert!(microsoft_family("Microsoft.Todos_8wekyb3d8bbwe") && !microsoft_family("8wekyb3d8bbwe_x") && !microsoft_family("X_8wekyb3d8bbwE"));
    }

    #[test]
    fn a_state_is_switched_and_back() {
        let name = r"WinRust.Test_0000000000000\AutostartTest";
        let key = format!(r"{APPS}\{name}");
        assert!(reg::set_dword(&key, "State", 2));
        let read_it = || read().into_iter().find(|i| i.name == name).map(|i| i.enabled);
        assert_eq!(read_it(), Some(true));
        assert_eq!((set(name, false), read_it(), reg::get_dword(&key, "State")), (Ok(()), Some(false), Some(1)));
        assert_eq!((set(name, true), read_it()), (Ok(()), Some(true)));
        assert!(reg::set_dword(&key, "State", 3));
        assert_eq!((set(name, true), changeable(name)), (Err(5), false), "a policy stays");
        for v in ["State", "LastDisabledTime", "UserEnabledStartupOnce"] {
            reg::delete_value(&key, v);
        }
    }
}
