//! Store apps (Appx / MSIX packages) of this user, by Windows' own package manager.
use crate::{com::Com, left::{names::Names, policy::{Other, low}}};
use windows::{ApplicationModel::{Package, PackageSignatureKind}, Management::Deployment::PackageManager, core::{HSTRING, Result}};

#[derive(Clone, Debug, Default)]
pub struct App {
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// `YYYYMMDD`, as the Uninstall keys have it.
    pub date: String,
    /// Package full name: what is removed.
    pub full: String,
    /// Package family name: what its data folder is called.
    pub family: String,
    pub path: String,
    /// A part of Windows: shown only when asked for.
    pub system: bool,
    /// A library or an add-on of other packages: never listed.
    pub part: bool,
}

impl App {
    /// For the rules: nothing of an app that is still installed goes.
    pub fn other(&self) -> Other {
        let folders = if self.path.is_empty() { vec![] } else { vec![low(&self.path)] };
        Other { label: self.name.clone(), entry: String::new(), names: Names::new(&self.name, &self.publisher), folders }
    }
}

/// A Windows time (100 ns since 1601) as `YYYYMMDD` here.
fn day(t: i64) -> String {
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, Storage::FileSystem::FileTimeToLocalFileTime, System::Time::FileTimeToSystemTime};
    if t <= 0 {
        return String::new();
    }
    unsafe {
        let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut local, mut s): (FILETIME, SYSTEMTIME) = std::mem::zeroed();
        if FileTimeToLocalFileTime(&ft, &mut local) == 0 || FileTimeToSystemTime(&local, &mut s) == 0 {
            return String::new();
        }
        format!("{:04}{:02}{:02}", s.wYear, s.wMonth, s.wDay)
    }
}

fn read(p: &Package) -> Result<App> {
    let id = p.Id()?;
    let v = id.Version()?;
    let text = |r: Result<HSTRING>| r.map(|s| s.to_string().trim().to_string()).unwrap_or_default();
    let own = text(id.Name());
    // a name that is only a resource's address could not be looked up
    let name = Some(text(p.DisplayName())).filter(|n| !n.is_empty() && !n.starts_with("ms-resource:")).unwrap_or_else(|| own.clone());
    let publisher = Some(text(p.PublisherDisplayName())).filter(|n| !n.starts_with("ms-resource:")).unwrap_or_default();
    let yes = |r: Result<bool>| r.unwrap_or(false);
    Ok(App {
        name,
        publisher,
        version: format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision),
        date: p.InstalledDate().map(|d| day(d.UniversalTime)).unwrap_or_default(),
        full: id.FullName()?.to_string(),
        family: id.FamilyName()?.to_string(),
        path: text(p.InstalledPath()),
        system: p.SignatureKind().is_ok_and(|k| k == PackageSignatureKind::System),
        part: yes(p.IsFramework()) || yes(p.IsResourcePackage()) || yes(p.IsOptional()),
    })
}

/// Every package of the user; empty where Windows has no package manager. Not on a window thread.
pub fn list() -> Vec<App> {
    let _com = Com::shared();
    let all = PackageManager::new().and_then(|m| m.FindPackagesByUserSecurityId(&HSTRING::new()));
    all.map(|v| v.into_iter().filter_map(|p| read(&p).ok()).collect()).unwrap_or_default()
}

/// Removes the package for this user and waits for it. Its data folder goes with it.
pub fn remove(full: &str) -> std::result::Result<(), String> {
    let _com = Com::shared();
    let run = || -> Result<Option<String>> {
        let r = PackageManager::new()?.RemovePackageAsync(&HSTRING::from(full))?.join()?;
        let code = r.ExtendedErrorCode()?;
        let text = r.ErrorText()?.to_string();
        Ok(code.is_err().then(|| if text.is_empty() { code.message() } else { text }))
    };
    match run() {
        Ok(None) => Ok(()),
        Ok(Some(e)) => Err(e),
        Err(e) => Err(e.message()),
    }
}

/// The app's icon file for the shell: its first entry in the start menu.
pub fn icon_name(full: &str) -> Option<String> {
    let m = PackageManager::new().ok()?;
    let p = m.FindPackageByUserSecurityIdPackageFullName(&HSTRING::new(), &HSTRING::from(full)).ok()?;
    let first = p.GetAppListEntriesAsync().ok()?.join().ok()?.into_iter().next()?;
    Some(format!(r"shell:AppsFolder\{}", first.AppUserModelId().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_eight_digits_or_nothing() {
        assert_eq!(day(0), "");
        assert_eq!(day(-5), "");
        let d = day(133_800_000_000_000_000); // end of 2024
        assert!(d.len() == 8 && d.starts_with("2024"), "{d}");
        assert!(day(i64::MAX).is_empty() || day(i64::MAX).bytes().all(|b| b.is_ascii_digit()));
    }

    #[test]
    fn an_installed_app_keeps_its_name() {
        let a = App { name: "Foo Player".into(), publisher: "Foo".into(), path: r"C:\Program Files\WindowsApps\Foo_1\".into(), ..App::default() };
        assert_eq!(a.other().folders, [r"c:\program files\windowsapps\foo_1"]);
        assert!(a.other().names.is_name("FooPlayer") && App::default().other().folders.is_empty());
    }
}
