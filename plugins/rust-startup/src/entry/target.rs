//! Which file a startup command runs, without starting or contacting anything.
use winrust_common::autostart::{exe_from_command, expand_vars};

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    File(String),
    /// Named in full, on a drive that is there, and not found.
    Missing(String),
    Unknown,
}

impl Target {
    pub fn file(&self) -> Option<&str> {
        if let Target::File(p) = self { Some(p) } else { None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    File,
    Gone,
    /// A folder, no access, a drive that is not connected.
    Unknown,
}

/// On the network: never touched, a look at it would be a connection (and a wait).
pub fn remote(path: &str) -> bool {
    path.starts_with(r"\\") || path.starts_with("//")
}

fn absolute(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// The file as Windows would find it: the quoted part, or the shortest run of words that is a file (`.exe` may be left out).
pub fn locate(command: &str, look: &dyn Fn(&str) -> Seen, search: &dyn Fn(&str) -> Option<String>) -> Target {
    const WORDS: usize = 64;
    let command = expand_vars(command);
    let command = command.trim();
    let check = |p: &str| -> Option<String> {
        if !absolute(p) {
            return None;
        }
        let with_exe = format!("{p}.exe");
        [p, &with_exe].into_iter().find(|p| look(p) == Seen::File).map(str::to_string)
    };
    let named = match command.strip_prefix('"') {
        Some(rest) => {
            let inner = rest.split('"').next().unwrap_or("").trim();
            if let Some(p) = check(inner) {
                return Target::File(p);
            }
            inner.to_string()
        }
        None => {
            let ends = command.match_indices(' ').map(|(i, _)| i).take(WORDS).chain([command.len()]);
            for end in ends {
                if let Some(p) = check(&command[..end]) {
                    return Target::File(p);
                }
            }
            exe_from_command(command).unwrap_or_else(|| command.split(' ').next().unwrap_or("").to_string())
        }
    };
    if named.is_empty() || remote(&named) {
        return Target::Unknown;
    }
    if !named.contains(['\\', '/', ':']) {
        return search(&named).map_or(Target::Unknown, Target::File);
    }
    // a variable of another user stays unexpanded: nothing can be said then
    if absolute(&named) && !named.contains('%') && look(&named) == Seen::Gone {
        return Target::Missing(named);
    }
    Target::Unknown
}

/// `locate` on this computer.
pub fn find(command: &str) -> Target {
    locate(command, &look, &search)
}

pub fn look(path: &str) -> Seen {
    if remote(path) {
        return Seen::Unknown;
    }
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => Seen::File,
        Ok(_) => Seen::Unknown,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && path.get(..3).is_some_and(|root| std::fs::metadata(root).is_ok()) => Seen::Gone,
        Err(_) => Seen::Unknown,
    }
}

/// A bare name: Windows' own folders only. PATH could lead anywhere, also to the network.
fn search(name: &str) -> Option<String> {
    let name = if name.contains('.') { name.to_string() } else { format!("{name}.exe") };
    let system = winrust_common::launch::system_program(&name);
    let windows = std::env::var("SystemRoot").map(|r| format!(r"{r}\{name}")).unwrap_or_default();
    [system, windows].into_iter().find(|p| absolute(p) && look(p) == Seen::File)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_disk(p: &str) -> Seen {
        match p {
            r"C:\Program Files\App\app.exe" | r"C:\Tools\run.bat" | r"C:\a.exe" => Seen::File,
            r"C:\Locked\x.exe" => Seen::Unknown,
            _ => Seen::Gone,
        }
    }

    fn at(cmd: &str) -> Target {
        locate(cmd, &on_disk, &|n| (n == "rundll32.exe").then(|| r"C:\Windows\System32\rundll32.exe".to_string()))
    }

    #[test]
    fn finds_the_program_of_a_command() {
        let file = |p: &str| Target::File(p.into());
        assert_eq!(at(r#""C:\Program Files\App\app.exe" --x "y""#), file(r"C:\Program Files\App\app.exe"));
        assert_eq!(at(r"C:\Program Files\App\app.exe --x"), file(r"C:\Program Files\App\app.exe"));
        assert_eq!(at(r"C:\Program Files\App\app -x"), file(r"C:\Program Files\App\app.exe"));
        assert_eq!(at(r"C:\Tools\run.bat /q"), file(r"C:\Tools\run.bat"));
        assert_eq!(at(r"rundll32.exe C:\x.dll,Go"), file(r"C:\Windows\System32\rundll32.exe"));
    }

    #[test]
    fn missing_only_when_that_is_sure() {
        assert_eq!(at(r#""C:\Gone\g.exe" -a"#), Target::Missing(r"C:\Gone\g.exe".into()));
        assert_eq!(at(r"C:\Gone dir\g.exe -a"), Target::Missing(r"C:\Gone dir\g.exe".into()));
        for unknown in ["", "  ", "\"", "\"\"", "other.exe", r"C:\Locked\x.exe", r"\\server\share\x.exe", r"%NO_SUCH_VAR_9%\x.exe", r"C:\%NO_SUCH_VAR_9%\x.exe", r"sub\x.exe", "ы", "COM {1}"] {
            assert_eq!(at(unknown), Target::Unknown, "{unknown}");
        }
    }

    #[test]
    fn a_long_command_is_not_searched_forever() {
        assert_eq!(at(&"a ".repeat(20_000)), Target::Unknown);
        let calls = std::cell::Cell::new(0);
        locate(&format!(r"C:\{}", "x ".repeat(20_000)), &|_| { calls.set(calls.get() + 1); Seen::Gone }, &|_| None);
        assert!(calls.get() < 200);
    }
}
