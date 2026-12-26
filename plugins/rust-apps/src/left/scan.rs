//! Looks for leftovers: folders by place and by name; keys, shortcuts, services and tasks are asked for from here.
use super::{Finding, Item, Kind, Why, keys, links, policy::{World, low, within}, subject::Subject, tasks};
use std::{os::windows::fs::MetadataExt, path::Path};
use winrust_common::programs::sizes;

const REPARSE_POINT: u32 = 0x400;

/// The names of the real folders right in `dir`; links and junctions are left out.
pub fn dirs(dir: &str) -> Vec<String> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten().filter(|e| e.metadata().is_ok_and(|m| m.is_dir() && m.file_attributes() & REPARSE_POINT == 0)).filter_map(|e| e.file_name().into_string().ok()).collect()
}

/// The folder's own long name when it is a real folder that is reached through no link.
pub fn real_dir(path: &str) -> Option<String> {
    let p = Path::new(path);
    if sizes::has_reparse_ancestor(p) || !p.is_dir() {
        return None;
    }
    let long = p.canonicalize().ok()?.into_os_string().into_string().ok()?;
    let long = long.strip_prefix(r"\\?\")?;
    (long.as_bytes().get(1) == Some(&b':')).then(|| long.to_string())
}

/// What is known while looking.
pub struct Search<'a> {
    pub who: &'a Subject,
    pub world: &'a World,
    pub found: Vec<Finding>,
}

impl Search<'_> {
    pub fn add(&mut self, item: Item, why: Why, sure: bool, bytes: Option<u64>) {
        if !self.found.iter().any(|f| f.item.kind == item.kind && f.item.value.eq_ignore_ascii_case(&item.value) && f.item.path.eq_ignore_ascii_case(&item.path)) {
            // a Store app's name may be a desktop program's too: only its own data folder is certain
            let guess = self.who.typed || (!self.who.family.is_empty() && why != Why::StoreData);
            self.found.push(Finding { item, bytes, why, sure: sure && !guess });
        }
    }

    fn folder(&mut self, path: &str, why: Why, sure: bool) {
        let Some(path) = real_dir(path) else { return };
        if let Ok(alone) = self.world.folder(&path, false) {
            self.add(Item::new(Kind::Folder, path), why, sure && alone, None);
        }
    }

    /// Is the file in a folder the program was in, or in one found by its name?
    pub fn inside(&self, file: &str) -> bool {
        let f = low(file);
        self.who.places.iter().any(|p| within(&f, &p.path)) || self.in_found(&f, false)
    }

    /// Will it surely be gone once the ticked folders are?
    pub fn in_sure(&self, file: &str) -> bool {
        self.in_found(&low(file), true)
    }

    fn in_found(&self, file: &str, sure: bool) -> bool {
        self.found.iter().any(|f| f.item.kind == Kind::Folder && (f.sure || !sure) && within(file, &low(&f.item.path)))
    }

    fn folders(&mut self) {
        let who = self.who;
        for p in &who.places {
            let known = self.world.machine.iter().chain(&self.world.user).any(|r| within(&p.path, r));
            // any program may write the user's own list: its word alone ticks nothing an administrator has to remove
            let believed = p.told && known && !(who.entry.starts_with("HKCU") && self.world.is_machine(&p.path));
            self.folder(&p.path, Why::Installed, who.speaks(&p.path) || believed);
        }
        let roots: Vec<String> = self.world.machine.iter().chain(&self.world.user).cloned().collect();
        let local = roots.iter().find(|r| r.ends_with(r"\local")).cloned();
        for root in roots.iter().cloned().chain(local.iter().map(|l| format!(r"{l}\programs"))) {
            for d in dirs(&root) {
                let path = format!(r"{root}\{d}");
                if who.names.is_name(&d) {
                    self.folder(&path, Why::Named, !who.names.hands_off());
                } else if who.names.is_publisher(&d) && !who.names.hands_off() {
                    for inner in dirs(&path).iter().filter(|i| who.names.is_inner(&d, i)) {
                        self.folder(&format!(r"{path}\{inner}"), Why::Company, true);
                    }
                } else if d.eq_ignore_ascii_case("Common Files") {
                    for c in dirs(&path).iter().filter(|c| who.names.is_name(c)) {
                        self.folder(&format!(r"{path}\{c}"), Why::Named, false);
                    }
                }
            }
        }
        if let Some(l) = local.filter(|_| !who.family.is_empty()) {
            self.folder(&format!(r"{l}\packages\{}", who.family), Why::StoreData, true);
        }
    }
}

/// Everything the program left. Reads only; not on a window thread. `stop` ends it early.
pub fn run(who: &Subject, world: &World, stop: impl Fn() -> bool) -> Vec<Finding> {
    let mut s = Search { who, world, found: vec![] };
    s.folders();
    for step in [keys::entry, keys::software, keys::starters, keys::services, links::find, tasks::find] {
        if stop() {
            return vec![];
        }
        step(&mut s);
    }
    let mut found = outermost(s.found);
    for f in found.iter_mut().filter(|f| f.item.kind == Kind::Folder) {
        if stop() {
            return vec![];
        }
        f.bytes = Some(sizes::bytes_of(Path::new(&f.item.path)));
    }
    found
}

/// Without what lies in another finding: it goes with it.
fn outermost(found: Vec<Finding>) -> Vec<Finding> {
    let files = |k: Kind| matches!(k, Kind::Folder | Kind::Menu | Kind::Link);
    let holds = |a: &Item, b: &Item| {
        let (p, q) = (low(&a.path), low(&b.path));
        p != q && within(&q, &p) && ((files(a.kind) && files(b.kind)) || (a.kind == Kind::Key && matches!(b.kind, Kind::Key | Kind::Value)))
    };
    found.iter().filter(|f| !found.iter().any(|g| holds(&g.item, &f.item))).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::left::names::Names;
    use crate::left::policy::Other;

    #[test]
    fn inner_findings_go_with_the_outer_one() {
        let f = |k, p: &str| Finding { item: Item::new(k, p), bytes: None, why: Why::Named, sure: true };
        let v = outermost(vec![f(Kind::Folder, r"C:\A\Foo\Bar"), f(Kind::Folder, r"C:\a\foo"), f(Kind::Folder, r"C:\A\Foo2"), f(Kind::Key, r"HKCU\Software\Foo"), f(Kind::Key, r"HKCU\Software\Foo\X"), f(Kind::Task, r"\Foo")]);
        assert_eq!(v.iter().map(|f| f.item.path.as_str()).collect::<Vec<_>>(), [r"C:\a\foo", r"C:\A\Foo2", r"HKCU\Software\Foo", r"\Foo"]);
    }

    #[test]
    fn folders_are_found_by_name_and_company_and_links_are_not_followed() {
        let base = std::env::temp_dir().canonicalize().unwrap().join(format!("rust-apps-scan-{}", std::process::id()));
        let base = base.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        let _ = std::fs::remove_dir_all(&base);
        for d in ["Barrel Player", "Barrel Player 2", "Barrel Inc\\Player", "Barrel Inc\\Editor", "Elsewhere\\x", "Barrel Notes"] {
            std::fs::create_dir_all(format!(r"{base}\{d}")).unwrap();
        }
        std::fs::write(format!(r"{base}\Barrel Player\a.txt"), [0u8; 10]).unwrap();
        let linked = std::process::Command::new("cmd").args(["/c", "mklink", "/J", &format!(r"{base}\BarrelPlayer"), &format!(r"{base}\Elsewhere")]).output().is_ok_and(|o| o.status.success());
        let mut world = World { user: vec![low(&base)], ..World::default() };
        let who = Subject { names: Names::new("Barrel Player 1.0", "Barrel, Inc."), places: vec![], ..Subject::default() };
        let look = |w: &World| {
            let mut s = Search { who: &who, world: w, found: vec![] };
            s.folders();
            s.found.into_iter().map(|f| (f.item.path[base.len() + 1..].to_string(), f.sure)).collect::<Vec<_>>()
        };
        let mut got = look(&world);
        got.sort();
        assert_eq!(got, [("Barrel Inc\\Player".to_string(), true), ("Barrel Player".to_string(), true)], "junction made: {linked}");
        world.others = vec![Other { label: "x".into(), folders: vec![low(&format!(r"{base}\barrel player\sub"))], ..Other::default() }];
        assert_eq!(look(&world), [("Barrel Inc\\Player".to_string(), true)], "another program lives in it");
        let _ = std::fs::remove_dir(format!(r"{base}\BarrelPlayer"));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
