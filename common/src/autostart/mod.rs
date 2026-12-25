//! Everything that starts with Windows: reading it, and switching it the way Windows' own Task Manager does.
//! Used by rtaskmgr's Startup page and by rust-startup.
use crate::{reg, startup};
use std::fs;

mod command;
pub mod packages;
mod services;
mod source;
mod tasks;
mod unusual;

pub use command::{exe_from_command, expand_vars};
pub use services::{read as services, service_command, third_party_image};
pub use source::Source;
pub use tasks::{at_start, parse_task, tag, xml_unescape};
pub use unusual::winlogon_default;

const NOT_SUPPORTED: u32 = 50;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The registry value, the file, the task's path or the service, as the source names it.
    pub name: String,
    pub command: String,
    pub source: Source,
    pub enabled: bool,
}

impl Item {
    pub fn source_label(&self) -> &'static str {
        self.source.label()
    }

    pub fn needs_admin(&self) -> bool {
        self.source.needs_admin()
    }

    /// The program's file name in lower case (to match it with the boot log).
    pub fn exe_name(&self) -> Option<String> {
        let exe = exe_from_command(&self.command)?;
        Some(exe.rsplit(['\\', '/']).next()?.to_lowercase())
    }

    pub fn key(&self) -> String {
        format!("{}|{}", self.source.id(), self.name)
    }

    /// The registry key the entry is in; None for files, tasks and packaged apps.
    pub fn registry_key(&self) -> Option<String> {
        match self.source {
            Source::Service => Some(format!(r"HKLM\SYSTEM\CurrentControlSet\Services\{}", self.name)),
            s => s.run_key().or_else(|| unusual::key(self)),
        }
    }
}

/// The entries of one place. None: it could not be read, which is not the same as empty.
pub fn read(source: Source) -> Option<Vec<Item>> {
    if let Some(key) = source.run_key() {
        let item = |(name, command): (String, String)| {
            let enabled = source.scope().is_none_or(|s| startup::is_approved(s, &name));
            Item { name, command, source, enabled }
        };
        return Some(startup::parse_run_values(&reg::values(&key)).into_iter().map(item).collect());
    }
    match source {
        Source::Task => tasks::read(),
        Source::Service => Some(services::read(false)),
        Source::Package => Some(packages::read()),
        Source::Winlogon => Some(unusual::winlogon()),
        Source::AppInit => Some(unusual::appinit()),
        Source::Debugger => Some(unusual::debuggers()),
        _ => folder(source),
    }
}

fn folder(source: Source) -> Option<Vec<Item>> {
    let scope = source.scope()?;
    let entries = match fs::read_dir(scope.folder_path()?) {
        Ok(e) => e,
        Err(e) => return (e.kind() == std::io::ErrorKind::NotFound).then(Vec::new),
    };
    Some(entries.flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case("desktop.ini") {
            return None;
        }
        let enabled = startup::is_approved(scope, &name);
        Some(Item { name, command: e.path().display().to_string(), source, enabled })
    }).collect())
}

/// What the task manager shows: Run keys, Startup folders, tasks (administrator only) and other makers' services.
pub fn list() -> Vec<Item> {
    Source::BASIC.into_iter().filter_map(read).flatten().collect()
}

/// Err(Win32 code), for example 5 (access denied) for the whole machine's entries without administrator rights.
pub fn set_enabled(it: &Item, on: bool) -> Result<(), u32> {
    match it.source {
        Source::Task => tasks::set(&it.name, on),
        Source::Service => services::set(&it.name, on),
        Source::Package => packages::set(&it.name, on),
        s => match s.scope() {
            Some(scope) => startup::set_approved(scope, &it.name, on),
            None => Err(NOT_SUPPORTED),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(source: Source, name: &str, command: &str) -> Item {
        Item { name: name.into(), command: command.into(), source, enabled: true }
    }

    #[test]
    fn a_run_entry_is_read_and_switched() {
        let (key, name) = (format!(r"HKCU\{}", startup::RUN_KEY), "winrust-autostart-test");
        assert!(reg::set_text(&key, name, r"C:\x\y.exe /q"));
        let find = || read(Source::HkcuRun).unwrap().into_iter().find(|i| i.name == name).unwrap();
        assert_eq!(find(), item(Source::HkcuRun, name, r"C:\x\y.exe /q"));
        assert_eq!(set_enabled(&find(), false), Ok(()));
        assert!(!find().enabled && list().iter().any(|i| i.name == name));
        assert_eq!(set_enabled(&find(), true), Ok(()));
        assert!(find().enabled);
        reg::delete_value(&key, name);
        reg::delete_value(&startup::Scope::HkcuRun.approved_path(), name);
    }

    #[test]
    fn what_has_no_switch_says_so() {
        for s in [Source::HkcuRunOnce, Source::HklmPolicyRun, Source::Winlogon, Source::AppInit, Source::Debugger] {
            assert_eq!(set_enabled(&item(s, "x", "y"), false), Err(NOT_SUPPORTED), "{s:?}");
        }
    }

    #[test]
    fn places_and_names() {
        assert_eq!(item(Source::HklmRun, "A", r#""C:\P\Up.EXE" /s"#).exe_name().as_deref(), Some("up.exe"));
        assert_eq!(item(Source::HklmRun, "A", "").key(), "hklm-run|A");
        let key = |s, n: &str| item(s, n, "").registry_key();
        assert_eq!(key(Source::Service, "Steam").as_deref(), Some(r"HKLM\SYSTEM\CurrentControlSet\Services\Steam"));
        assert_eq!(key(Source::Winlogon, r"HKCU\Shell").as_deref(), Some(r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon"));
        assert!(key(Source::Debugger, "calc.exe").unwrap().ends_with(r"Image File Execution Options\calc.exe"));
        assert_eq!((key(Source::Task, r"\a"), key(Source::UserFolder, "a.lnk"), key(Source::Package, "a")), (None, None, None));
    }
}
