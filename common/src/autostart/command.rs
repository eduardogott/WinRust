//! The program in a startup command.

/// The program of a command line: the quoted part, or everything up to `.exe`. None when it is only a name without a folder.
pub fn exe_from_command(cmd: &str) -> Option<String> {
    // Run values (REG_EXPAND_SZ) and task commands arrive with their %VARIABLES% unexpanded
    let c = expand_vars(cmd);
    let c = c.trim();
    let path = if let Some(rest) = c.strip_prefix('"') {
        rest.split('"').next()?.to_string()
    } else {
        let l = c.to_ascii_lowercase();
        let end = l.find(".exe").map(|i| i + 4).unwrap_or(c.len());
        c[..end].to_string()
    };
    (!path.is_empty() && path.contains('\\')).then_some(path)
}

/// `%NAME%` replaced by the environment variable; an unknown one is left as it is.
pub fn expand_vars(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%').and_then(|(name, tail)| Some((std::env::var(name).ok()?, tail))) {
            Some((value, tail)) => {
                out.push_str(&value);
                rest = tail;
            }
            None => {
                out.push('%');
                rest = after; // the next % may open a name of its own
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::exe_from_command;

    #[test]
    fn exe_from_command_handles_non_ascii_paths_without_panic() {
        assert_eq!(exe_from_command("C:\\Users\\\u{0130}lker\\app.exe --flag").as_deref(), Some("C:\\Users\\\u{0130}lker\\app.exe"));
        assert_eq!(exe_from_command("C:\\Users\\\u{212A}elvin\\tool.EXE /q").as_deref(), Some("C:\\Users\\\u{212A}elvin\\tool.EXE"));
    }

    #[test]
    fn exe_extraction() {
        assert_eq!(exe_from_command(r#""C:\Program Files\X\x.exe" --silent"#).as_deref(), Some(r"C:\Program Files\X\x.exe"));
        assert_eq!(exe_from_command(r"C:\Tools\a.exe -k b").as_deref(), Some(r"C:\Tools\a.exe"));
        assert_eq!(exe_from_command("cmd /c foo"), None);
    }

    #[test]
    fn exe_from_command_expands_environment_variables() {
        let var = |n: &str| std::env::var(n).unwrap();
        for (cmd, path) in [
            (r#""%ProgramFiles%\X\x.exe" /s"#, format!("{}\\X\\x.exe", var("ProgramFiles"))),
            (r"%SystemRoot%\a.exe -k", format!("{}\\a.exe", var("SystemRoot"))),
            (r"%WINDIR%\a.exe", format!("{}\\a.exe", var("WINDIR"))),
            ("%ComSpec% /c start", var("ComSpec")),
            (r"C:\100%\%windir%\a.exe", format!("C:\\100%\\{}\\a.exe", var("windir"))),
            (r"%NO_SUCH_VAR_123%\a.exe", r"%NO_SUCH_VAR_123%\a.exe".to_string()),
        ] {
            assert_eq!(exe_from_command(cmd), Some(path), "{cmd}");
        }
    }
}
