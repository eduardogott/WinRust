//! One row of the window: an autostart item with a name people know, its file and what the file says.
pub mod com;
pub mod info;
mod target;
pub mod trust;

use info::Info;
use std::{path::Path, sync::OnceLock};
pub use target::{Seen, Target, find, look, remote};
use trust::Sign;
use winrust_common::{
    autostart::{self, Item, Source, exe_from_command, packages},
    install, launch, reg, t,
};
use winrust_gui::gui::{from_w, w};

#[derive(Clone, Debug)]
pub struct Entry {
    pub item: Item,
    pub title: String,
    /// The command as shown: a shortcut's own target instead of the shortcut.
    pub command: String,
    pub target: Target,
    /// One of WinRust's own programs, in its own folder.
    pub ours: bool,
    /// The service's program is in the Windows folder: shown only when somebody else than Microsoft signed it.
    pub inside_windows: bool,
    /// A packaged app of Microsoft.
    pub microsoft_app: bool,
    /// A policy holds the switch.
    pub locked: bool,
    pub info: Info,
}

impl Entry {
    /// Identifies this very entry (place, name and command) for another copy of this program.
    pub fn id(&self) -> String {
        id(&self.item)
    }

    pub fn microsoft(&self) -> bool {
        self.microsoft_app || matches!(&self.info.sign, Sign::By(n) if trust::microsoft(n)) && !self.target.file().is_some_and(trust::runs_others)
    }

    /// Part of Windows: not listed and never changed.
    pub fn windows_own(&self) -> bool {
        self.inside_windows && matches!(&self.info.sign, Sign::By(n) if trust::microsoft(n))
    }

    /// Not known yet whether it is part of Windows.
    pub fn undecided(&self) -> bool {
        self.inside_windows && self.info.sign == Sign::Pending && self.target.file().is_some()
    }

    pub fn missing(&self) -> bool {
        matches!(self.target, Target::Missing(_))
    }

    /// The file whose icon and version are shown.
    pub fn file(&self) -> Option<&str> {
        self.target.file()
    }

    pub fn publisher(&self) -> String {
        match &self.info.sign {
            _ if self.ours => "WinRust".into(),
            Sign::By(n) => n.clone(),
            _ => self.info.company.clone(),
        }
    }
}

pub fn id(item: &Item) -> String {
    winrust_common::store::sha256_hex(format!("{}\0{}\0{}", item.source.id(), item.name, item.command).as_bytes())
}

/// `id` is 64 hex digits and nothing else.
pub fn valid_id(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The entries of one place as this program shows it. Needs COM on the thread. None: it cannot be read.
pub fn items(source: Source) -> Option<Vec<Item>> {
    match source {
        Source::Task => com::tasks().or_else(|| autostart::read(source)),
        Source::Service => Some(autostart::services(true)),
        _ => autostart::read(source),
    }
}

pub fn describe(item: Item) -> Entry {
    static PACKAGES: OnceLock<Vec<(String, String, String)>> = OnceLock::new();
    let mut command = match item.source {
        Source::Service => autostart::service_command(&item.command),
        _ => item.command.clone(),
    };
    let mut title = title(&item);
    let (mut target, mut locked, mut microsoft_app) = (Target::Unknown, item.source.policy() || item.source.unusual(), false);
    match item.source {
        Source::UserFolder | Source::CommonFolder => {
            target = find(&format!("\"{command}\""));
            if command.to_lowercase().ends_with(".lnk") {
                if let Some((file, args)) = com::shortcut(&command) {
                    target = find(&format!("\"{file}\""));
                    command = if args.is_empty() { file } else { format!("\"{file}\" {args}") };
                }
            }
        }
        Source::Package => {
            let family = item.name.split('\\').next().unwrap_or("");
            microsoft_app = packages::microsoft_family(family);
            locked = !packages::changeable(&item.name);
            if let Some(p) = PACKAGES.get_or_init(packages::installed).iter().find(|p| p.0.eq_ignore_ascii_case(family)) {
                title = Some(resource(&p.1)).filter(|n| !n.is_empty()).unwrap_or(title);
            }
            command = item.name.clone();
        }
        Source::AppInit => {}
        // several actions of one task are joined: the first one is the program
        Source::Task => target = find(command.split(" ; ").next().unwrap_or("")),
        _ => target = find(&command),
    }
    if item.source == Source::Service {
        title = reg::get_text(&item.registry_key().unwrap_or_default(), "DisplayName").map(|n| resource(&n)).filter(|n| !n.is_empty()).unwrap_or(title);
    }
    let inside_windows = item.source == Source::Service && !autostart::third_party_image(&item.command);
    Entry { ours: ours(&target), title, command, target, inside_windows, microsoft_app, locked, info: Info::default(), item }
}

/// The name without the parts only Windows needs.
fn title(item: &Item) -> String {
    let last = item.name.rsplit('\\').next().unwrap_or(&item.name);
    let name = match item.source {
        Source::Task => last,
        Source::UserFolder | Source::CommonFolder => Path::new(&item.name).file_stem().and_then(|s| s.to_str()).unwrap_or(&item.name),
        Source::Package => item.name.split('_').next().unwrap_or(&item.name),
        _ => &item.name,
    };
    let name = info::clean(name);
    if name.is_empty() { t!("(без имени)", "(no name)", ja: "(名前なし)", pt: "(sem nome)", zh: "（无名称）", es: "(sin nombre)", de: "(kein Name)", fr: "(sans nom)", tr: "(ad yok)", tw: "（沒有名稱）", ko: "(이름 없음)", uk: "(без назви)").into() } else { name }
}

/// `@file,-id` or `@{package?ms-resource:..}` as text; anything else as it is.
fn resource(s: &str) -> String {
    if !s.starts_with('@') {
        return info::clean(s);
    }
    if remote(s[1..].trim_start()) {
        return String::new();
    }
    let mut b = [0u16; 512];
    let ok = unsafe { windows_sys::Win32::UI::Shell::SHLoadIndirectString(w(s).as_ptr(), b.as_mut_ptr(), b.len() as u32, std::ptr::null()) } == 0;
    if ok { info::clean(&from_w(&b)) } else { String::new() }
}

/// In the folder of an installed WinRust component. Only an administrator can put a file there.
fn ours(target: &Target) -> bool {
    static FOLDERS: OnceLock<Vec<String>> = OnceLock::new();
    let folders = FOLDERS.get_or_init(|| {
        let programs = launch::program_files_dir();
        let of = |id: &str| install::component_exe_paths(id).into_iter().filter_map(|p| Some(p.parent()?.file_name()?.to_string_lossy().into_owned())).collect::<Vec<_>>();
        let mut names: Vec<String> = install::installed_components().into_iter().flat_map(|c| of(c.0)).collect();
        names.push("WinRust".into());
        names.into_iter().map(|n| format!(r"{programs}\{n}\").to_lowercase()).collect()
    });
    target.file().is_some_and(|f| in_folder(f, folders))
}

fn in_folder(file: &str, folders: &[String]) -> bool {
    let f = file.to_lowercase().replace('/', "\\");
    !f.contains(r"\..") && folders.iter().any(|d| f.starts_with(d))
}

/// What tells two versions of an entry apart: the program's file name, or the whole command where that is all there is.
/// A new folder of the same program (most updates) is no change.
pub fn program_of(item: &Item) -> String {
    match item.source {
        Source::UserFolder | Source::CommonFolder | Source::Package => String::new(),
        s if s.unusual() => item.command.to_lowercase(),
        _ => item.exe_name().or_else(|| exe_from_command(&item.command)).unwrap_or_else(|| item.command.split(' ').next().unwrap_or("").to_lowercase()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn item(source: Source, name: &str, command: &str) -> Item {
        Item { name: name.into(), command: command.into(), source, enabled: true }
    }

    #[test]
    fn titles() {
        let of = |s, n: &str| title(&item(s, n, ""));
        assert_eq!(of(Source::Task, r"\Vendor\Update task"), "Update task");
        assert_eq!(of(Source::UserFolder, "Notes.app.lnk"), "Notes.app");
        assert_eq!(of(Source::Package, r"SpotifyAB.SpotifyMusic_zpdnekdrzrea0\Spotify"), "SpotifyAB.SpotifyMusic");
        assert_eq!(of(Source::HkcuRun, r"a\b"), r"a\b");
        assert_eq!(of(Source::HkcuRun, ""), "(без имени)");
        assert_eq!(of(Source::HkcuRun, "a\nb"), "a b");
    }

    #[test]
    fn an_id_names_one_entry() {
        let a = item(Source::HkcuRun, "a", "b");
        assert!(valid_id(&id(&a)));
        assert_eq!(id(&a), id(&Item { enabled: false, ..a.clone() }), "on or off, it is the same entry");
        for other in [item(Source::HklmRun, "a", "b"), item(Source::HkcuRun, "a", "c"), item(Source::HkcuRun, "ab", ""), item(Source::HkcuRun, "", "ab")] {
            assert_ne!(id(&a), id(&other));
        }
        for bad in ["", "abc", &"g".repeat(64), &"A".repeat(64), &format!("{} ", "a".repeat(63)), &"a".repeat(65)] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn a_new_version_in_a_new_folder_is_the_same_program() {
        let p = |s, c: &str| program_of(&item(s, "x", c));
        assert_eq!(p(Source::HkcuRun, r#""C:\a\app-1.2\Up.exe" --x"#), p(Source::HkcuRun, r"C:\a\app-1.3\up.exe"));
        assert_ne!(p(Source::HkcuRun, r"C:\a\up.exe"), p(Source::HkcuRun, r"C:\a\bad.exe"));
        assert_ne!(p(Source::Winlogon, r"C:\a\x.exe"), p(Source::Winlogon, r"C:\b\x.exe"));
        assert_eq!(p(Source::HkcuRun, "rundll32.exe a"), "rundll32.exe");
        assert_eq!(p(Source::HkcuRun, ""), "");
    }

    #[test]
    fn our_own_folder_only() {
        let folders = [r"c:\program files\wintools\".to_string()];
        assert!(in_folder(r"C:\Program Files\WinTools\wintools.exe", &folders));
        for f in [r"C:\Program Files\wintools2\wintools.exe", r"D:\Program Files\wintools\wintools.exe", r"C:\Program Files\wintools\..\bad\wintools.exe"] {
            assert!(!in_folder(f, &folders), "{f}");
        }
    }

    #[test]
    fn microsoft_signs_its_programs_not_what_they_run() {
        let signed = |cmd: &str, by: &str| {
            let mut e = Entry { target: Target::File(cmd.into()), ..describe(item(Source::HkcuRun, "x", "")) };
            e.info.sign = Sign::By(by.into());
            e
        };
        assert!(signed(r"C:\a\OneDrive.exe", "Microsoft Corporation").microsoft());
        assert!(!signed(r"C:\Windows\System32\rundll32.exe", "Microsoft Windows").microsoft());
        assert!(!signed(r"C:\a\x.exe", "Somebody").microsoft());
        let mut claims = describe(item(Source::HkcuRun, "x", ""));
        claims.info.company = "Microsoft Corporation".into();
        assert!(!claims.microsoft(), "what a file says about itself proves nothing");
    }
}
