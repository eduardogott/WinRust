//! What is known of a program, noted before its uninstaller starts: afterwards nobody can say where it was.
use super::{folder, names::Names, policy::{Other, within}};
use winrust_common::programs::{self, Entry};

/// A folder the program was installed in.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub path: String,
    /// Registered as InstallLocation; false: worked out from where its icon or its uninstaller lies.
    pub told: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Subject {
    pub label: String,
    pub names: Names,
    pub places: Vec<Place>,
    /// Its Uninstall key (`HKLM\...`), empty for a Store app or a name typed in.
    pub entry: String,
    /// A Store app's package family.
    pub family: String,
    /// The user only typed a name, or says a program still listed is gone: nothing is ticked for them.
    pub typed: bool,
}

/// `C:\Foo\bin\foo.exe` lies in Foo: these last steps are a program's own inner folders.
const INNER: [&str; 22] = ["bin", "bin64", "app", "x64", "x86", "win32", "win64", "amd64", "uninstall", "uninst", "uninstaller", "unins", "resources", "res", "current", "program", "setup", "installer", "icons", "images", "lib", "tools"];

/// The program's folder, given one of its files.
fn home(file: &str, shared: impl Fn(&str) -> bool) -> Option<String> {
    let mut dir = folder(file.rsplit_once(['\\', '/'])?.0)?;
    loop {
        let (up, leaf) = dir.rsplit_once('\\')?;
        let version = leaf.strip_prefix("app-").unwrap_or(leaf).starts_with(|c: char| c.is_ascii_digit()) && leaf.contains('.');
        if !(INNER.contains(&leaf) || version) || shared(up) || folder(up).is_none() {
            return Some(dir);
        }
        dir = up.to_string();
    }
}

/// Folders that hold the parts of many programs: a file in one says nothing about where its program is.
fn shared(dir: &str) -> bool {
    let leaf = dir.rsplit('\\').next().unwrap_or("");
    dir.contains(r"\windows\installer") || ["package cache", "common files", "installshield installation information", "windowsapps", "programs", "temp"].contains(&leaf)
}

fn places(location: &str, files: &[Option<String>], windows: &str) -> Vec<Place> {
    let mut v: Vec<Place> = folder(location).filter(|p| !shared(p) && !within(p, windows)).map(|path| Place { path, told: true }).into_iter().collect();
    for f in files.iter().flatten() {
        if let Some(path) = home(f, shared).filter(|p| !shared(p) && !within(p, windows) && !p.contains(r"\package cache\")) {
            if !v.iter().any(|p| within(&path, &p.path)) {
                v.push(Place { path, told: false });
            }
        }
    }
    v
}

fn windows() -> String {
    std::env::var("SystemRoot").map_or_else(|_| r"c:\windows".into(), |w| super::low(&w))
}

fn files(e: &Entry) -> [Option<String>; 2] {
    let own = programs::uninstaller_exe(&e.uninstall).and_then(|_| programs::resolve(&e.uninstall)).map(|(file, _)| file);
    [programs::icon_spec(&e.display_icon).map(|i| i.0), own]
}

impl Subject {
    pub fn of(e: &Entry) -> Subject {
        Subject { label: e.name.clone(), names: Names::new(&e.name, &e.publisher), places: places(&e.location, &files(e), &windows()), entry: e.path(), ..Subject::default() }
    }

    pub fn store(label: &str, publisher: &str, family: &str) -> Subject {
        Subject { label: label.into(), names: Names::new(label, publisher), family: family.into(), ..Subject::default() }
    }

    pub fn typed(name: &str) -> Subject {
        Subject { label: name.into(), names: Names::new(name, ""), typed: true, ..Subject::default() }
    }

    /// Does a folder's name (any step of its path below the drive) speak for the program?
    pub fn speaks(&self, path: &str) -> bool {
        path.split('\\').skip(1).any(|s| self.names.is_name(s) || self.names.is_whole(s) || (self.names.is_publisher(s) && !self.names.hands_off()))
    }
}

/// What another installed program uses. Its folders are taken widely: where its icon or uninstaller lies is its own.
pub fn other(e: &Entry) -> Other {
    let places = places(&e.location, &files(e), &windows());
    Other { label: if e.name.is_empty() { e.key.clone() } else { e.name.clone() }, entry: e.path(), names: Names::new(&e.name, &e.publisher), folders: places.into_iter().map(|p| p.path).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_found_by_its_location_its_icon_and_its_uninstaller() {
        let file = |s: &str| Some(s.to_string());
        let p = |loc: &str, f: &[Option<String>]| places(loc, f, r"c:\windows").into_iter().map(|p| (p.path, p.told)).collect::<Vec<_>>();
        assert_eq!(p(r#""C:\Program Files\Foo\""#, &[file(r"C:\Program Files\Foo\bin\foo.exe"), None]), [(r"c:\program files\foo".to_string(), true)]);
        assert_eq!(p("", &[file(r"C:\Apps\Foo\bin\x64\foo.exe"), file(r"C:\Apps\Foo\unins000.exe")]), [(r"c:\apps\foo".to_string(), false)]);
        assert_eq!(p("", &[file(r"C:\Users\Me\AppData\Local\Foo\app-1.2.3\foo.exe"), None]), [(r"c:\users\me\appdata\local\foo".to_string(), false)]);
        for none in [r"C:\Windows\Installer\{A}\icon.exe", r"C:\ProgramData\Package Cache\{A}\setup.exe", r"C:\Windows\System32\msiexec.exe", "foo.exe", r"\\server\x\foo.exe", r"C:\foo.exe", "", r"C:\Program Files\Common Files\u.exe"] {
            assert_eq!(p("", &[file(none)]), [], "{none}");
        }
        for none in [r"C:\Program Files", r"C:\", r"C:\Windows\System32\Foo", r"C:\Program Files\Common Files", "Foo"] {
            assert_eq!(p(none, &[]), [], "{none}");
        }
    }

    #[test]
    fn a_folder_speaks_for_the_program_by_name() {
        let s = Subject { names: Names::new("Foo Player 3", "Foo Ltd"), ..Subject::default() };
        assert!(s.speaks(r"d:\games\foo player") && s.speaks(r"d:\foo\x"));
        assert!(!s.speaks(r"d:\games") && !s.speaks(r"d:\player"));
    }
}
