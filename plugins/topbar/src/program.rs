//! A running program by its process id: name, icon and package, for worker threads (it asks the shell and the disk).

use super::*;
use windows_sys::Win32::{
    Storage::Packaging::Appx::GetPackageFamilyName,
    System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
};

thread_local! { static APPS: RefCell<Option<Vec<(String, String)>>> = const { RefCell::new(None) }; } // the shell's app list, read for the first package

/// The package family of a process; None for a plain desktop program.
pub(crate) unsafe fn family_of(pid: u32) -> Option<String> {
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() {
        return None;
    }
    let (mut b, mut n) = ([0u16; 256], 256u32);
    let ok = GetPackageFamilyName(h, &mut n, b.as_mut_ptr()) == 0;
    CloseHandle(h);
    ok.then(|| String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1).min(256)]))
}

/// (display name, app id) of the package's app; the list is read once more when it is not in it: just installed.
fn app_of(family: &str) -> Option<(String, String)> {
    let find = || APPS.with_borrow_mut(|a| package_app(family, a.get_or_insert_with(winrust_common::apps::apps_folder)).cloned());
    find().or_else(|| { APPS.set(None); find() })
}

pub(crate) fn package_name(family: &str) -> String {
    app_of(family).map(|a| a.0).unwrap_or_else(|| package_word(family))
}

/// The name of the program of process `pid`, and the shell item its icon comes from.
pub(crate) unsafe fn describe(pid: u32) -> Option<(String, String)> {
    let path = winrust_common::proc::exe_path(pid)?;
    if let Some((name, id)) = family_of(pid).and_then(|f| app_of(&f)) {
        return Some((name, format!(r"shell:AppsFolder\{id}")));
    }
    Some((mac::app_name(&path), path))
}

/// A name for a package nobody can name better: "Microsoft.WindowsCamera_8wekyb3d8bbwe" is "WindowsCamera".
fn package_word(family: &str) -> String {
    let name = family.split('_').next().unwrap_or(family);
    name.rsplit('.').find(|s| !s.is_empty()).unwrap_or(name).to_string()
}

fn package_app<'a>(family: &str, apps: &'a [(String, String)]) -> Option<&'a (String, String)> {
    let start = format!("{}!", family.to_lowercase());
    apps.iter().find(|(name, id)| !name.is_empty() && id.to_lowercase().starts_with(&start))
}

#[test]
fn packages_get_a_readable_name() {
    let apps = [("Camera".to_string(), "Microsoft.WindowsCamera_8wekyb3d8bbwe!App".to_string())];
    assert_eq!(package_app("microsoft.windowscamera_8wekyb3d8bbwe", &apps).map(|a| a.0.as_str()), Some("Camera"));
    assert!(package_app("Microsoft.WindowsCamera_8wekyb3d8bbw", &apps).is_none());
    assert_eq!(package_word("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
    assert_eq!(package_word("MSTeams_8wekyb3d8bbwe"), "MSTeams");
    assert_eq!(package_word(""), "");
}
