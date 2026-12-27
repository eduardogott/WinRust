//! Which commands in the registry are ours: only text, no Windows calls (test target).
use std::path::{Path, PathBuf};

/// Folders under Program Files that hold nothing but WinRust's programs.
pub const FOLDERS: [&str; 22] = [
    "WinRust", "topbar", "smooth", "rs-search", "rtaskmgr", "rust-explorer", "winrust-files", "winrust-disk", "photoview", "rust-settings",
    "rust-shortcuts", "rust-network", "rust-apps", "rust-startup", "rust-color", "rust-pdf", "rust-notes", "rust-convert", "rust-manual", "wintools", "purge", "debloat",
];

/// The program of a command line: in quotes, or everything up to the first ".exe".
pub fn exe_of(command: &str) -> Option<PathBuf> {
    let c = command.trim();
    let exe = match c.strip_prefix('"') {
        Some(rest) => &rest[..rest.find('"')?],
        // to_ascii_lowercase keeps every byte where it is
        None => &c[..c.to_ascii_lowercase().find(".exe")? + 4],
    };
    (!exe.is_empty()).then(|| PathBuf::from(exe))
}

/// `exe` lies in one of our folders of `program_files`; other programs' folders with a similar name do not count.
pub fn ours(exe: &Path, program_files: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    let (exe, base) = (low(exe), low(program_files));
    let Some(rest) = exe.strip_prefix(base.trim_end_matches('\\')).and_then(|r| r.strip_prefix('\\')) else { return false };
    if rest.split('\\').any(|p| p == "..") {
        return false;
    }
    rest.split_once('\\').is_some_and(|(dir, _)| FOLDERS.iter().any(|f| f.eq_ignore_ascii_case(dir)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_program_of_a_command() {
        let e = |c: &str| exe_of(c).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(e(r#""C:\Program Files\wintools\wintools.exe""#).as_deref(), Some(r"C:\Program Files\wintools\wintools.exe"));
        assert_eq!(e(r"C:\Program Files\topbar\topbar.EXE --x").as_deref(), Some(r"C:\Program Files\topbar\topbar.EXE"));
        assert_eq!(e(r#""C:\a.exe"#), None);
        assert_eq!(e(""), None);
        assert_eq!(e("\"\""), None);
        assert_eq!(e("İİ C:\\x.exe").as_deref(), Some("İİ C:\\x.exe"));
    }

    #[test]
    fn only_our_own_folders_count() {
        let o = |p: &str| ours(Path::new(p), Path::new(r"C:\Program Files"));
        assert!(o(r"C:\Program Files\wintools\wintools.exe"));
        assert!(o(r"c:\program files\WINTOOLS\x.exe"));
        assert!(!o(r"C:\Program Files\wintools2\wintools.exe"));
        assert!(!o(r"C:\Program Files (x86)\wintools\wintools.exe"));
        assert!(!o(r"C:\Program Files\wintools\..\Other\a.exe"));
        assert!(!o(r"C:\Program Files\wintools.exe"));
        assert!(!o(r"D:\wintools\wintools.exe"));
        assert!(!o(r"C:\Program Files\Process Explorer\procexp64.exe"));
    }
}
