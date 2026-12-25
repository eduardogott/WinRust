//! What an uninstall command starts. The texts come from the registry, where any program may have written them.
use crate::launch::system_program;
use std::path::Path;

/// An uninstall command split into its program and the arguments, without asking the disk.
pub fn split_uninstall_cmd(cmd: &str) -> (String, String) {
    split_with(cmd, |_| false)
}

/// The same; `exists` settles where an unquoted path with spaces ends (`C:\My.exe files\u.exe /S`).
fn split_with(cmd: &str, exists: impl Fn(&str) -> bool) -> (String, String) {
    let trimmed = cmd.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (rest[..end].trim().to_string(), rest[end + 1..].trim().to_string());
        }
        return (rest.to_string(), String::new());
    }
    let cut = |end: usize| (trimmed[..end].to_string(), trimmed[end..].trim().to_string());
    let lower = trimmed.to_ascii_lowercase();
    let ends: Vec<usize> = lower.match_indices(".exe").map(|(pos, _)| pos + 4)
        .filter(|&end| end == trimmed.len() || trimmed.as_bytes()[end].is_ascii_whitespace()).collect();
    if let Some(&end) = ends.iter().find(|&&end| exists(&trimmed[..end])).or(ends.first()) {
        return cut(end);
    }
    // a program named without ".exe", or of another kind (.msi, .bat): the first cut that names a file
    let words = || trimmed.char_indices().filter(|(_, c)| c.is_whitespace()).map(|(i, _)| i).chain([trimmed.len()]);
    if let Some(end) = words().find(|&end| exists(&trimmed[..end])) {
        return cut(end);
    }
    if let Some(end) = words().find(|&end| exists(&format!("{}.exe", &trimmed[..end]))) {
        let (file, args) = cut(end);
        return (format!("{file}.exe"), args);
    }
    match trimmed.split_once(char::is_whitespace) {
        Some((exe, args)) => (exe.to_string(), args.trim().to_string()),
        None => (trimmed.to_string(), String::new()),
    }
}

/// `/I{code}` opens a package's "change" page; Windows' own list asks the installer to remove it instead.
fn msi_args(args: &str) -> String {
    let a = args.trim_start();
    let install = a.get(..2).is_some_and(|s| s.eq_ignore_ascii_case("/i") || s.eq_ignore_ascii_case("-i"));
    if install && a[2..].trim_start().trim_start_matches('"').starts_with('{') { format!("/X{}", &a[2..]) } else { args.to_string() }
}

/// The program (full path) and arguments that remove a program, as Windows starts them: never through a shell, and a name
/// without a folder is looked for only in Windows' own folders. `cmd` has its variables expanded already.
pub fn resolve(cmd: &str) -> Option<(String, String)> {
    resolve_with(cmd, |p| Path::new(p).is_file(), system_program)
}

fn resolve_with(cmd: &str, exists: impl Fn(&str) -> bool, system: impl Fn(&str) -> String) -> Option<(String, String)> {
    let (file, args) = split_with(cmd, exists);
    let name = file.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    if name.is_empty() {
        return None;
    }
    if name == "msiexec.exe" || name == "msiexec" {
        return Some((system("msiexec.exe"), msi_args(&args)));
    }
    Some((if file.contains(['\\', '/', ':']) { file } else { system(&file) }, args))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sys(p: &str) -> String { format!(r"C:\Windows\System32\{p}") }

    #[test]
    fn split_uninstall_cmd_handles_quotes_spaces_and_unicode() {
        assert_eq!(
            split_uninstall_cmd(r#"  "C:\Program Files\App\unins000.exe" /VERYSILENT /NORESTART  "#),
            (r"C:\Program Files\App\unins000.exe".to_string(), "/VERYSILENT /NORESTART".to_string())
        );
        assert_eq!(
            split_uninstall_cmd(r"C:\Program Files\App\unins000.exe /SILENT"),
            (r"C:\Program Files\App\unins000.exe".to_string(), "/SILENT".to_string())
        );
        assert_eq!(
            split_uninstall_cmd("msiexec.exe /X{90120000-0030-0000-0000-0000000FF1CE}"),
            ("msiexec.exe".to_string(), "/X{90120000-0030-0000-0000-0000000FF1CE}".to_string())
        );
        assert_eq!(
            split_uninstall_cmd("C:\\Users\\\u{0130}lker\\App\\uninstall.EXE /q"),
            ("C:\\Users\\\u{0130}lker\\App\\uninstall.EXE".to_string(), "/q".to_string())
        );
        assert_eq!(
            split_uninstall_cmd(r"C:\Tools\uninstall.exe"),
            (r"C:\Tools\uninstall.exe".to_string(), String::new())
        );
    }

    #[test]
    fn an_unquoted_path_ends_where_the_file_is() {
        let there = |p: &str| [r"C:\My.exe files\u.exe", r"C:\App\remove", r"C:\App\old.exe", r"C:\App\un.bat"].contains(&p);
        let cut = |c: &str| split_with(c, there);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(cut(r"C:\My.exe files\u.exe /S"), pair(r"C:\My.exe files\u.exe", "/S"));
        assert_eq!(cut(r"C:\Gone app\u.exe /log=C:\x.exe"), pair(r"C:\Gone app\u.exe", r"/log=C:\x.exe"));
        assert_eq!(cut(r"C:\App\remove /q"), pair(r"C:\App\remove", "/q"));
        assert_eq!(cut(r"C:\App\old /q"), pair(r"C:\App\old.exe", "/q"));
        assert_eq!(cut(r"C:\App\un.bat"), pair(r"C:\App\un.bat", ""));
        for odd in ["", "   ", "\"", "\"\"", "é", ".exe"] {
            cut(odd); // no panic
        }
    }

    #[test]
    fn packages_are_removed_by_windows_own_msiexec() {
        let r = |c: &str| resolve_with(c, |_| false, sys);
        let msi = |a: &str| Some((sys("msiexec.exe"), a.to_string()));
        assert_eq!(r("MsiExec.exe /I{A}"), msi("/X{A}"));
        assert_eq!(r("MsiExec.exe /i {A} /qb"), msi("/X {A} /qb"));
        assert_eq!(r(r#""C:\Evil\msiexec.exe" /X{A}"#), msi("/X{A}"));
        assert_eq!(r("msiexec /package x.msi"), msi("/package x.msi"));
        assert_eq!(r("msiexec.exe /I C:\\a.msi"), msi("/I C:\\a.msi"));
        assert_eq!(r("rundll32.exe C:\\x.dll,Remove"), Some((sys("rundll32.exe"), "C:\\x.dll,Remove".into())));
        assert_eq!(r(r#""C:\A b\u.exe" --uninstall "x y""#), Some((r"C:\A b\u.exe".into(), r#"--uninstall "x y""#.into())));
        assert_eq!(r(""), None);
        assert_eq!(r("\"\" /x"), None);
        assert_eq!(r("é"), Some((sys("é"), String::new())));
    }
}
