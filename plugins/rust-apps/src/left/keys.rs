//! Leftovers in the registry: the program's own keys, its App Paths and Run values, its entry in the list, its services.
use super::{Item, Kind, Why, scan::Search, started};
use winrust_common::{apps::is_gone, programs, reg};

const PARTS: [&str; 3] = [r"HKCU\Software", r"HKLM\SOFTWARE", r"HKLM\SOFTWARE\WOW6432Node"];
const SERVICES: &str = r"HKLM\SYSTEM\CurrentControlSet\Services";

/// The Uninstall entry the program's uninstaller left behind.
pub fn entry(s: &mut Search) {
    if s.who.entry.is_empty() || !reg::exists(&s.who.entry, None) {
        return;
    }
    // certainly dead only when what it starts is gone, too
    let msi = reg::get_dword(&s.who.entry, "WindowsInstaller") == Some(1);
    let dead = !msi && reg::get_text(&s.who.entry, "UninstallString").and_then(|c| programs::resolve(&programs::expand(&c))).is_some_and(|(f, _)| is_gone(&f));
    if s.world.key(&s.who.entry, false).is_ok() {
        s.add(Item::new(Kind::Key, s.who.entry.clone()), Why::Entry, dead, None);
    }
}

/// `Software\<name>` and `Software\<publisher>\<name>`.
pub fn software(s: &mut Search) {
    let who = s.who;
    let names = &who.names;
    let mut key = |path: String, why, sure| {
        if let Ok(alone) = s.world.key(&path, false) {
            s.add(Item::new(Kind::Key, path), why, sure && alone, None);
        }
    };
    for part in PARTS {
        for k in reg::subkeys(part) {
            let path = format!(r"{part}\{k}");
            if names.is_name(&k) {
                key(path, Why::Named, !names.hands_off());
            } else if names.is_publisher(&k) && !names.hands_off() {
                for inner in reg::subkeys(&path).iter().filter(|i| names.is_inner(&k, i)) {
                    key(format!(r"{path}\{inner}"), Why::Company, true);
                }
            }
        }
    }
}

/// What the key or value starts: the default value of an App Paths key, the text of a Run value, a service's ImagePath.
pub fn target(item: &Item) -> Option<String> {
    let name = if item.kind == Kind::Service { "ImagePath" } else { item.value.as_str() };
    started(&reg::get_text(&item.path, name)?)
}

/// App Paths and Run values that start one of the program's files.
pub fn starters(s: &mut Search) {
    for part in PARTS {
        let cv = format!(r"{part}\Microsoft\Windows\CurrentVersion");
        let paths = reg::subkeys(&format!(r"{cv}\App Paths")).into_iter().map(|k| Item::new(Kind::Key, format!(r"{cv}\App Paths\{k}")));
        let run = reg::values(&format!(r"{cv}\Run")).into_iter().map(|(value, ..)| Item { value, ..Item::new(Kind::Value, format!(r"{cv}\Run")) });
        for item in paths.chain(run).collect::<Vec<_>>() {
            let Some(t) = target(&item).filter(|t| s.inside(t)) else { continue };
            let allowed = if item.kind == Kind::Key { s.world.key(&item.path, false).is_ok() } else { s.world.value(&item.path, &item.value, false).is_ok() };
            if allowed && s.world.points(&t).is_ok() {
                let sure = s.in_sure(&t) || is_gone(&t);
                s.add(item, Why::Points, sure, None);
            }
        }
    }
}

/// Is it a program's service, not a driver? A driver that is missing at start can keep Windows from starting.
pub fn plain_service(path: &str) -> bool {
    reg::get_dword(path, "Type").is_some_and(|t| t & 0x30 != 0 && t & 0xF == 0)
}

pub fn services(s: &mut Search) {
    if s.who.places.is_empty() && s.found.is_empty() {
        return;
    }
    for k in reg::subkeys(SERVICES) {
        let item = Item::new(Kind::Service, format!(r"{SERVICES}\{k}"));
        let Some(t) = target(&item).filter(|t| s.inside(t)) else { continue };
        if plain_service(&item.path) && s.world.key(&item.path, false).is_ok() && s.world.points(&t).is_ok() {
            let sure = s.in_sure(&t) || is_gone(&t);
            s.add(item, Why::Points, sure, None);
        }
    }
}
