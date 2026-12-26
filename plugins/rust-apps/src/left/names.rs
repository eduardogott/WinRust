//! Names of programs, companies and folders, and when two of them mean the same thing. Pure, and wary on purpose: a
//! leftover that is missed costs some disk space, a wrong one costs somebody's data.

/// Letters, digits and "+" only, in lower case: "7-Zip" and "7zip" are the same name, "Notepad++" and "Notepad" are not.
pub fn squash(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || *c == '+').flat_map(char::to_lowercase).collect()
}

/// Words that name no program: a folder or a key called so belongs to Windows, to a company or to nobody in particular.
const GENERIC: &[&str] = &[
    "microsoft", "windows", "microsoftwindows", "microsoftcorporation", "microsoftshared", "commonfiles", "common", "shared", "intel", "nvidia", "amd", "ati", "realtek",
    "google", "apple", "adobe", "mozilla", "oracle", "java", "javasoft", "python", "node", "nodejs", "dotnet", "sun", "ibm", "dell", "asus", "acer", "lenovo", "samsung",
    "sony", "logitech", "hewlettpackard", "valve", "android", "linux",
    "update", "updates", "updater", "uninstall", "uninstaller", "setup", "install", "installer", "installers", "temp", "tmp", "cache", "caches", "data", "database",
    "program", "programs", "programfiles", "programdata", "application", "applications", "applicationdata", "app", "apps", "appdata", "local", "locallow", "roaming",
    "tool", "tools", "toolkit", "toolbox", "utility", "utilities", "system", "system32", "syswow64", "driver", "drivers", "software", "hardware", "firmware", "device", "devices",
    "game", "games", "music", "video", "videos", "audio", "sound", "photo", "photos", "picture", "pictures", "image", "images", "document", "documents", "download", "downloads",
    "desktop", "favorites", "public", "user", "users", "default", "backup", "backups", "config", "configuration", "settings", "options", "preferences", "package", "packages",
    "packagecache", "plugin", "plugins", "addon", "addons", "extension", "extensions", "font", "fonts", "help", "docs", "documentation", "client", "clients", "server", "servers",
    "service", "services", "runtime", "runtimes", "framework", "library", "libraries", "network", "internet", "security", "media", "player", "browser", "editor", "viewer",
    "reader", "manager", "launcher", "assistant", "agent", "helper", "host", "control", "panel", "center", "centre", "store", "mail", "calendar", "calculator", "notepad",
    "paint", "camera", "clock", "maps", "notes", "news", "weather", "chat", "drive", "cloud", "sync", "vpn", "proxy", "office", "studio", "test", "tests", "demo", "sample",
    "samples", "example", "examples", "project", "projects", "workspace", "home", "main", "core", "base", "basic", "free", "trial", "portable", "classes", "policies", "wow6432node",
    "registeredapplications", "odbc", "startup", "startmenu", "crashdumps", "logs", "history", "templates", "script", "scripts", "source", "build", "develop", "development",
    "the", "and", "for", "with", "new", "version", "release", "edition", "bin", "winrust", "installshield", "installshieldinstallationinformation", "vendor", "company", "publisher", "unknown",
];

fn generic(squashed: &str) -> bool {
    squashed.chars().count() < 4 || squashed.chars().all(|c| c.is_ascii_digit()) || GENERIC.contains(&squashed)
}

/// Is every word of the name one that says nothing ("System Update", "Media Player")?
pub fn is_generic(name: &str) -> bool {
    generic(&squash(name)) || words(name).iter().all(|w| GENERIC.contains(&squash(w).as_str()) || squash(w).chars().all(|c| c.is_ascii_digit()))
}

/// A version, a year, "x64", "64-bit" or "en-US": what a name in the list carries and a folder usually does not.
fn noise(word: &str) -> bool {
    let w = word.trim_matches(|c: char| "()[]{},;:-–—".contains(c)).to_lowercase();
    let digits = w.strip_prefix('v').unwrap_or(&w);
    let version = digits.starts_with(|c: char| c.is_ascii_digit())
        && (digits.chars().all(|c| c.is_ascii_digit() || ".-_+".contains(c)) || digits.split_once('.').is_some_and(|(a, _)| a.chars().all(|c| c.is_ascii_digit())));
    let culture = w.len() == 5 && w.as_bytes()[2] == b'-' && w.bytes().enumerate().all(|(i, b)| i == 2 || b.is_ascii_alphabetic());
    w.is_empty() || version || culture || matches!(w.as_str(), "x64" | "x86" | "x86_64" | "amd64" | "arm64" | "ia32" | "win32" | "win64" | "64-bit" | "32-bit" | "64bit" | "32bit" | "64" | "32" | "bit" | "version")
}

fn words(name: &str) -> Vec<String> {
    let name: String = name.chars().filter(|c| !"™®©".contains(*c)).collect();
    name.split_whitespace().map(|w| w.trim_matches(|c: char| "()[]{},;:".contains(c)).to_string()).filter(|w| !w.is_empty()).collect()
}

/// The name without version, bitness and language: "Mozilla Firefox (x64 en-US)" -> ["Mozilla", "Firefox"].
pub fn clean(name: &str) -> Vec<String> {
    words(&name.replace("(User)", " ").replace("(remove only)", " ")).into_iter().filter(|w| !noise(w)).collect()
}

/// The company without its legal form: "Foo Software, Inc." -> ["Foo", "Software"].
fn company(publisher: &str) -> Vec<String> {
    const FORMS: [&str; 24] = ["inc", "incorporated", "llc", "ltd", "limited", "gmbh", "mbh", "corp", "corporation", "co", "company", "sa", "sas", "sarl", "srl", "ab", "as", "oy", "ag", "bv", "kg", "pty", "plc", "ooo"];
    let mut w = words(publisher);
    while w.len() > 1 && w.last().is_some_and(|l| FORMS.contains(&squash(l).as_str()) || squash(l).is_empty()) {
        w.pop();
    }
    w
}

/// Everything a program is called, squashed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Names {
    /// The whole name and the name without its version; empty when it is too short or too common to go by.
    pub name: Vec<String>,
    /// The words of the cleaned name, to tell "Foo" from "Foo Insiders".
    words: Vec<String>,
    /// The company; also when it is a common one: it only ever counts together with a name.
    pub publisher: Vec<String>,
    /// What the program is called inside its company's folder: also "Chrome" for "Google Chrome", and short names.
    pub inner: Vec<String>,
}

fn add(v: &mut Vec<String>, s: String) {
    if !s.is_empty() && !v.contains(&s) {
        v.push(s);
    }
}

impl Names {
    pub fn new(name: &str, publisher: &str) -> Names {
        let (clean, company) = (clean(name), company(publisher));
        let mut n = Names { words: clean.iter().map(|w| squash(w)).filter(|w| !w.is_empty()).collect(), ..Names::default() };
        add(&mut n.publisher, squash(publisher));
        add(&mut n.publisher, squash(&company.concat()));
        let whole = [squash(name), n.words.concat()];
        let common = is_generic(&clean.join(" "));
        // "Google Chrome" by "Google LLC": the company's first words are left out inside its folder
        let first: Vec<String> = company.iter().map(|w| squash(w)).collect();
        let shared = n.words.iter().zip(&first).take_while(|(a, b)| a == b).count();
        let rest = if shared > 0 { n.words[shared..].concat() } else { String::new() };
        for s in whole {
            if !common && !generic(&s) {
                add(&mut n.name, s.clone());
                for p in &n.publisher {
                    add(&mut n.name, format!("{p}{s}")); // "Foo Software Bar"
                }
            }
            if !GENERIC.contains(&s.as_str()) && s.chars().count() >= 2 && !s.chars().all(|c| c.is_ascii_digit()) {
                add(&mut n.inner, s);
            }
        }
        if rest.chars().count() >= 3 && !generic_inner(&rest) {
            add(&mut n.inner, rest);
        }
        n
    }

    /// Is this the name of a folder or key for the program?
    pub fn is_name(&self, folder: &str) -> bool {
        self.name.contains(&squash(folder))
    }

    pub fn is_publisher(&self, folder: &str) -> bool {
        self.publisher.contains(&squash(folder))
    }

    /// Is this the program's whole name, however short? Not a word Windows and everybody else uses.
    pub fn is_whole(&self, folder: &str) -> bool {
        let f = squash(folder);
        f.chars().count() >= 2 && !GENERIC.contains(&f.as_str()) && !f.chars().all(|c| c.is_ascii_digit()) && self.words.concat() == f
    }

    /// Do the last words of the name spell `folder`: "Editor" for "Foo Editor"? For keeping, never for removing.
    pub fn ends_with(&self, folder: &str) -> bool {
        let f = squash(folder);
        (1..self.words.len()).any(|i| self.words[i..].concat() == f)
    }

    /// Is `company\inner` the program's place?
    pub fn is_inner(&self, company: &str, inner: &str) -> bool {
        self.is_publisher(company) && self.inner.contains(&squash(inner))
    }

    /// Microsoft's folders and keys belong to Windows as often as to a program: nothing in them is told by its name.
    pub fn hands_off(&self) -> bool {
        self.publisher.iter().any(|p| p.starts_with("microsoft") || p == "windows")
    }

    /// Could a thing called `folder` as well be `self`'s: the same name or company, or "Foo" for "Foo Insiders"?
    pub fn may_use(&self, folder: &str) -> Use {
        let f = squash(folder);
        if self.name.contains(&f) || self.inner.contains(&f) || self.publisher.contains(&f) || squash(&self.words.concat()) == f {
            return Use::Yes;
        }
        let mut start = String::new();
        for w in &self.words {
            start += w;
            if start == f {
                return Use::Maybe;
            }
        }
        Use::No
    }
}

/// A rest such as "Update" says as little inside a company's folder as anywhere.
fn generic_inner(s: &str) -> bool {
    const FINE: [&str; 6] = ["drive", "reader", "office", "studio", "player", "notes"]; // Google\Drive is a program
    GENERIC.contains(&s) && !FINE.contains(&s)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use { No, Maybe, Yes }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_bitness_are_not_part_of_a_name() {
        for (n, want) in [
            ("Mozilla Firefox (x64 en-US)", "Mozilla Firefox"), ("7-Zip 24.08 (x64)", "7-Zip"), ("Python 3.11.4 (64-bit)", "Python"), ("VLC media player", "VLC media player"),
            ("Adobe Photoshop 2024", "Adobe Photoshop"), ("Foo® Bar™ v2.1-beta", "Foo Bar"), ("Notepad++ (64-bit x64)", "Notepad++"), ("Microsoft Visual Studio Code (User)", "Microsoft Visual Studio Code"),
            ("3D Builder", "3D Builder"), ("1Password", "1Password"), ("2.0", ""), ("", ""), ("Foo - 1.0", "Foo"),
        ] {
            assert_eq!(clean(n).into_iter().filter(|w| !squash(w).is_empty()).collect::<Vec<_>>().join(" "), want, "{n}");
        }
    }

    #[test]
    fn common_and_short_names_are_never_enough() {
        for n in ["Microsoft", "Windows", "Common Files", "Intel", "Google", "Update", "Git", "VLC", "R", "", "2024", "System Update", "Media Player", "Setup 1.0", "Java 8", "WinRust", "..", "日本"] {
            assert!(Names::new(n, "").name.is_empty(), "{n}: {:?}", Names::new(n, "").name);
        }
        for n in ["Steam", "7-Zip 24.08 (x64)", "Notepad++", "Docker Desktop", "Mozilla Firefox (x64 de)", "Интернет-банк"] {
            assert!(!Names::new(n, "").name.is_empty(), "{n}");
        }
    }

    #[test]
    fn a_folder_is_matched_by_the_whole_name_only() {
        let n = Names::new("Docker Desktop 4.2", "Docker Inc.");
        assert!(n.is_name("Docker Desktop") && n.is_name("docker-desktop") && n.is_name("DockerDesktop 4.2"));
        for no in ["Docker", "Docker Desktop Helper", "Desktop", "Docker Desktop 3", "", "Docker Inc"] {
            assert!(!n.is_name(no), "{no}");
        }
    }

    #[test]
    fn inside_the_companys_folder_a_short_name_is_enough() {
        let n = Names::new("Google Chrome", "Google LLC");
        assert!(n.is_inner("Google", "Chrome") && n.is_inner("google llc", "Google Chrome"));
        assert!(!n.is_name("Chrome") && !n.is_inner("Mozilla", "Chrome") && !n.is_inner("Google", "Drive"));
        let git = Names::new("Git", "The Git Development Community");
        assert!(git.is_inner("The Git Development Community", "Git") && !git.is_name("Git"));
        let up = Names::new("Google Update", "Google LLC");
        assert!(!up.is_inner("Google", "Update"), "{up:?}");
        assert!(Names::new("Google Drive", "Google LLC").is_inner("Google", "Drive"));
        assert!(!Names::new("Foo", "").is_inner("", "Foo"), "no company: {:?}", Names::new("Foo", ""));
        assert!(Names::new("Bar", "Foo Software, Inc.").is_inner("Foo Software", "Bar"));
    }

    #[test]
    fn microsoft_is_left_alone() {
        assert!(Names::new("Microsoft Edge", "Microsoft Corporation").hands_off() && Names::new("X", "Microsoft").hands_off());
        assert!(!Names::new("Foo", "Foo GmbH").hands_off());
    }

    #[test]
    fn another_program_with_the_name_or_company_keeps_it() {
        let other = Names::new("Foo Studio Insiders 3", "Foo Ltd");
        assert_eq!(other.may_use("Foo Studio Insiders"), Use::Yes);
        assert_eq!(other.may_use("Foo"), Use::Yes); // its company
        assert_eq!(other.may_use("Foo Studio"), Use::Maybe);
        assert_eq!(other.may_use("FooS"), Use::No);
        assert_eq!(Names::new("Python 3.12 (64-bit)", "Python Software Foundation").may_use("Python"), Use::Yes);
        assert_eq!(Names::default().may_use("x"), Use::No);
    }
}
