//! What may be removed as a leftover: one set of rules, asked when the list is made and again right before each removal,
//! in the administrator copy too, which knows nothing about how an item got on its list. Pure: `World` holds what this PC
//! looks like, the caller asks the disk and the registry.
use super::names::{Names, Use, is_generic};
use winrust_common::{guard, regtree};

/// Another program that is still installed.
#[derive(Clone, Debug, Default)]
pub struct Other {
    pub label: String,
    /// Its Uninstall key, empty for what has none.
    pub entry: String,
    pub names: Names,
    /// Its folders, in lower case without a trailing backslash.
    pub folders: Vec<String>,
}

/// This PC: folder paths in lower case without a trailing backslash.
#[derive(Default)]
pub struct World {
    pub guard: guard::Places,
    /// Program Files (both) and ProgramData: changed only by the administrator copy.
    pub machine: Vec<String>,
    /// AppData's three folders and Local\Programs.
    pub user: Vec<String>,
    /// Start menu and desktop, of the user and of everybody.
    pub links: Vec<String>,
    pub shared_links: Vec<String>,
    /// Documents, pictures, downloads...: nothing in them is a leftover, whatever a program registered.
    pub personal: Vec<String>,
    pub others: Vec<Other>,
}

/// Why something stays.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    Guard(guard::Refusal),
    /// Windows or many programs share it.
    Shared,
    /// It is where the user's own files are.
    Personal,
    /// The administrator copy touches only Program Files, ProgramData and HKLM.
    Outside,
    Used(String),
}

/// `path` is `root` or something in it; both in lower case.
pub fn within(path: &str, root: &str) -> bool {
    !root.is_empty() && path.strip_prefix(root).is_some_and(|r| r.is_empty() || r.starts_with('\\'))
}

pub fn low(path: &str) -> String {
    path.trim_end_matches('\\').to_lowercase()
}

/// First steps below a program or data folder whose whole contents are Windows' (or our own) business.
const TREES: [&str; 12] = ["microsoft", "windowsapps", "modifiablewindowsapps", "package cache", "packagemanagement", "ssh", "temp", "winrust", "crashdumps", "windowspowershell", "connecteddevicesplatform", "regid.1991-06.com.microsoft"];
/// First steps that many programs share: something in them may go, they themselves stay.
const SHARED: [&str; 12] = ["common files", "installshield installation information", "uninstall information", "microsoft.net", "reference assemblies", "msbuild", "dotnet", "programs", "packages", "virtualstore", "internet explorer", "microsoft"];
/// First steps below a software key that are never a program's.
const KEYS: [&str; 14] = ["microsoft", "windows", "classes", "policies", "clients", "registeredapplications", "wow6432node", "odbc", "appdatalow", "openssh", "khronos", "intel", "winrust", "partner"];

impl World {
    /// The part of `path` (lower case) below the innermost of `roots`.
    fn below<'a>(roots: &[String], path: &'a str) -> Option<Vec<&'a str>> {
        let root = roots.iter().filter(|r| within(path, r)).max_by_key(|r| r.len())?;
        Some(path[root.len()..].split('\\').filter(|s| !s.is_empty()).collect())
    }

    /// Ok(false): allowed, but another program has a similar name.
    fn by_name(&self, steps: &[&str]) -> Result<bool, No> {
        let mut alone = true;
        for o in &self.others {
            let used = match steps {
                [] => Use::Yes,
                [a] => o.names.may_use(a),
                [a, b, ..] if o.names.is_publisher(a) && o.names.is_publisher(b) => Use::No,
                // inside its company's folder "Editor" is where "Foo Editor" lives
                [a, b, ..] if o.names.is_publisher(a) => if o.names.ends_with(b) { Use::Yes } else { o.names.may_use(b) },
                [a, ..] => if o.names.is_name(a) { Use::Yes } else { Use::No },
            };
            match used {
                Use::Yes => return Err(No::Used(o.label.clone())),
                Use::Maybe => alone = false,
                Use::No => {}
            }
        }
        Ok(alone)
    }

    /// Another program's folder is `path`, in it or around it.
    pub fn used_by(&self, path: &str) -> Option<&Other> {
        self.others.iter().find(|o| o.folders.iter().any(|f| within(path, f) || within(f, path)))
    }

    /// Is `path` changed only by an administrator?
    pub fn is_machine(&self, path: &str) -> bool {
        let p = low(path);
        self.machine.iter().chain(&self.shared_links).any(|r| within(&p, r))
    }

    /// May the folder go? Ok(false): only when the user says so. `admin`: asked by the administrator copy.
    pub fn folder(&self, path: &str, admin: bool) -> Result<bool, No> {
        if let Some(r) = guard::refusal(path, &self.guard) {
            return Err(No::Guard(r));
        }
        let p = low(path);
        let ours = |v: &[String]| v.iter().any(|f| within(&p, f));
        if ours(&self.personal) || self.personal.iter().any(|f| within(f, &p)) {
            return Err(No::Personal);
        }
        if ours(&self.links) || ours(&self.shared_links) {
            return Err(No::Shared); // shortcuts have a rule of their own
        }
        if let Some(o) = self.used_by(&p) {
            return Err(No::Used(o.label.clone()));
        }
        let machine = Self::below(&self.machine, &p);
        if admin && machine.is_none() {
            return Err(No::Outside);
        }
        let Some(steps) = machine.or_else(|| Self::below(&self.user, &p)) else {
            return Ok(true); // a folder the user chose at install time
        };
        match steps[..] {
            [] => Err(No::Shared),
            // Store apps' data: a family name (`name_hash`) and nothing else in there
            ["packages", f] if f.contains('_') => Ok(true),
            ["packages", ..] => Err(No::Shared),
            [a, ..] if TREES.contains(&a) || a.starts_with("windows ") || a.starts_with("microsoft.") => Err(No::Shared),
            [a] if SHARED.contains(&a) => Err(No::Shared),
            ["programs" | "common files", b] => self.by_name(&[b]),
            ["installshield installation information", _] => Ok(true),
            _ => self.by_name(&steps),
        }
    }

    /// May the shortcut (or the start menu folder that holds nothing but shortcuts) go, as far as its place is concerned?
    pub fn link(&self, path: &str, folder: bool, admin: bool) -> Result<(), No> {
        let p = low(path);
        let roots = if admin { &self.shared_links } else { &self.links };
        let steps = Self::below(roots, &p).or_else(|| (!admin).then(|| Self::below(&self.shared_links, &p)).flatten()).ok_or(No::Outside)?;
        if steps.is_empty() {
            return Err(No::Shared);
        }
        // the names are checked as if they lay in a folder without a rule of its own: the common start menu is below ProgramData\Microsoft
        if let Some(r) = guard::refusal(&format!(r"X:\links\{}", steps.join("\\")), &guard::Places::default()) {
            return Err(No::Guard(r));
        }
        let shortcut = p.ends_with(".lnk") || p.ends_with(".url");
        match steps[..] {
            _ if folder && !p.contains(r"\start menu\") => Err(No::Shared), // a folder on the desktop is the user's
            [a] if folder => if is_generic(a) || Self::windows_menu(a) { Err(No::Shared) } else { self.by_name(&[a]).map(|_| ()) },
            _ if folder || !shortcut => Err(No::Shared),
            _ => Ok(()),
        }
    }

    /// Start menu folders every Windows has.
    fn windows_menu(name: &str) -> bool {
        ["accessibility", "accessories", "administrative tools", "startup", "maintenance", "system tools", "windows"].iter().any(|w| name.starts_with(w))
    }

    /// May the whole registry key go? App Paths and services are asked about by `points`, too.
    pub fn key(&self, path: &str, admin: bool) -> Result<bool, No> {
        let (base, steps) = regtree::steps(path).ok_or(No::Shared)?;
        if admin && !base.starts_with("HKLM") {
            return Err(No::Outside);
        }
        let lows: Vec<String> = steps.iter().map(|s| s.to_lowercase()).collect();
        let s: Vec<&str> = lows.iter().map(String::as_str).collect();
        match s[..] {
            [_] if base.ends_with("Services") => Ok(true),
            _ if base.ends_with("Services") => Err(No::Shared),
            // the program's own entry in the list, when its uninstaller left it: no other program's
            ["microsoft", "windows", "currentversion", "uninstall", _] => {
                self.others.iter().find(|o| o.entry.eq_ignore_ascii_case(path)).map_or(Ok(true), |o| Err(No::Used(o.label.clone())))
            }
            ["microsoft", "windows", "currentversion", "app paths", exe] if exe.ends_with(".exe") => Ok(true),
            [a, ..] if KEYS.contains(&a) || a.starts_with("microsoft") => Err(No::Shared),
            [a] if is_generic(a) => Err(No::Shared),
            [_] | [_, _] => self.by_name(&s),
            _ => Err(No::Shared),
        }
    }

    /// May the value go? Only a named one that starts a program with Windows.
    pub fn value(&self, path: &str, name: &str, admin: bool) -> Result<(), No> {
        let (base, steps) = regtree::steps(path).ok_or(No::Shared)?;
        if admin && !base.starts_with("HKLM") {
            return Err(No::Outside);
        }
        let run = steps.join("\\").eq_ignore_ascii_case(r"Microsoft\Windows\CurrentVersion\Run") && !base.ends_with("Services");
        if run && !name.is_empty() { Ok(()) } else { Err(No::Shared) }
    }

    /// Something that starts `target` (a shortcut, a service, a Run value) may go only when `target` is nobody else's.
    pub fn points(&self, target: &str) -> Result<(), No> {
        let p = low(target);
        if p.as_bytes().get(1..3) != Some(b":\\") || p.contains(r"\..\") || self.guard.windows.iter().any(|w| within(&p, &low(w))) {
            return Err(No::Shared);
        }
        self.others.iter().find(|o| o.folders.iter().any(|f| within(&p, f))).map_or(Ok(()), |o| Err(No::Used(o.label.clone())))
    }
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
