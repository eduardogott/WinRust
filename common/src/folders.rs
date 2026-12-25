//! Windows' own folders, as Windows reports them. The environment of an elevated program comes from whoever started it, so
//! `%TEMP%` or `%LOCALAPPDATA%` can name any folder; what deletes or refuses by path asks here instead.
use std::path::{Path, PathBuf};
use windows_sys::{core::GUID, Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_Windows, SHGetKnownFolderPath}}};

/// A known folder (`FOLDERID_...`); None when this Windows does not have it.
pub fn known(id: &GUID) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut p: *mut u16 = std::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p) };
    let found = (hr == 0 && !p.is_null()).then(|| unsafe {
        let n = (0..).take_while(|&i| *p.add(i) != 0).count();
        PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(p, n)))
    });
    unsafe { CoTaskMemFree(p as _) }; // also after a failure, as its documentation asks
    found.filter(|p| p.is_absolute())
}

/// True when `p` or a folder above it is a symlink or junction.
pub fn linked(p: &Path) -> bool {
    p.ancestors().any(|a| a.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()))
}

/// Can `path` be a temp folder: named Temp or Tmp and below the user's `profile` (not a folder right in it, where `Temp`
/// may be anything the user made), or the `Temp` of `windows`.
fn is_temp(path: &Path, profile: &Path, windows: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").trim_end_matches('\\').to_lowercase();
    let (path, profile, windows) = (low(path), low(profile), low(windows));
    let named = matches!(path.rsplit('\\').next(), Some("temp" | "tmp"));
    let below = path.strip_prefix(&profile).and_then(|r| r.strip_prefix('\\')).is_some_and(|r| r.contains('\\'));
    let clean = !path.split('\\').any(|c| c == ".." || c == ".");
    clean && named && (below || path == format!(r"{windows}\temp"))
}

/// The user's temp folders that may be emptied: the one Windows gives every user, and what `%TEMP%` says when that really is
/// a temp folder of this user. Never through a link.
pub fn user_temps() -> Vec<PathBuf> {
    let (Some(local), Some(profile), Some(windows)) = (known(&FOLDERID_LocalAppData), known(&FOLDERID_Profile), known(&FOLDERID_Windows)) else { return vec![] };
    let mut v = vec![local.join("Temp")];
    // canonicalize: %TEMP% is often written with a short name (C:\Users\LONGNA~1\...)
    if let Some(env) = std::env::var_os("TEMP").map(PathBuf::from).filter(|p| p.is_absolute() && !linked(p)).and_then(|p| p.canonicalize().ok()) {
        let env = PathBuf::from(env.to_string_lossy().trim_start_matches(r"\\?\"));
        let same = v[0].canonicalize().is_ok_and(|c| c.to_string_lossy().trim_start_matches(r"\\?\").eq_ignore_ascii_case(&env.to_string_lossy()));
        if !same && is_temp(&env, &profile, &windows) { v.push(env); }
    }
    v.retain(|p| p.is_dir() && !linked(p));
    v
}

/// `%TEMP%` when `user_temps` left it out, to tell the user why it stays full.
pub fn refused_temp() -> Option<PathBuf> {
    let env = std::env::var_os("TEMP").map(PathBuf::from).filter(|p| p.is_dir())?;
    let real = |p: &Path| p.canonicalize().ok().map(|p| p.to_string_lossy().to_lowercase());
    // inside one of them is fine: a remote session has its own folder there
    let known = user_temps().iter().filter_map(|t| real(t)).any(|t| real(&env).is_some_and(|e| Path::new(&e).starts_with(&t)));
    (!known).then_some(env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_temp_folders_pass() {
        let ok = |p: &str| is_temp(Path::new(p), Path::new(r"C:\Users\me"), Path::new(r"C:\Windows"));
        for p in [r"C:\Users\me\AppData\Local\Temp", r"c:\users\ME\appdata\local\temp\", r"\\?\C:\Users\me\AppData\Local\Temp", r"C:\Users\me\work\tmp", r"C:\Windows\Temp"] {
            assert!(ok(p), "{p}");
        }
        for p in [r"C:\Users\me", r"C:\Users\me\Documents", r"C:\Users\me\Temp", r"C:\Users\me2\AppData\Local\Temp", r"C:\Temp", r"D:\Temp", r"C:\", "", r"C:\Windows",
            r"C:\Windows\System32\Temp", r"C:\Users\me\AppData\..\Documents\Temp", r"C:\Users\me\AppData\Local\Temp\x", r"\\server\share\Temp"] {
            assert!(!ok(p), "{p}");
        }
    }

    #[test]
    fn the_known_temp_folder_is_found() {
        assert!(known(&FOLDERID_Windows).is_some_and(|p| p.is_dir()));
        let t = user_temps();
        assert!(t.iter().all(|p| p.is_absolute() && p.is_dir() && !linked(p)), "{t:?}");
        assert!(refused_temp().is_none_or(|r| !t.contains(&r)));
    }
}
