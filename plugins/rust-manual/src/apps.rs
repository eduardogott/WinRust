//! Every program of WinRust: where it lives and how it is started.
use std::path::PathBuf;
use winrust_common::launch;

pub struct App {
    pub id: &'static str,
    /// The word of its group in the texts.
    pub group: &'static str,
    rel: &'static str,
    args: &'static [&'static str],
    /// The icon's resource id in the exe.
    icon: i32,
}

const fn app(id: &'static str, group: &'static str, rel: &'static str) -> App {
    App { id, group, rel, args: &[], icon: 1 }
}

const fn tool(group: &'static str, icon: i32, args: &'static [&'static str]) -> App {
    App { id: args[0], group, rel: r"wintools\wintools.exe", args, icon }
}

pub const GROUPS: [&str; 4] = ["daily", "files", "system", "winrust"];

/// The icons of wintools are numbered as in `src/install/wintools_links.rs`.
pub const APPS: [App; 27] = [
    tool("daily", 1, &["notepad"]),
    tool("daily", 2, &["calc"]),
    app("notes", "daily", r"rust-notes\rust-notes.exe"),
    App { args: &["--markdown"], ..app("markdown", "daily", r"rust-notes\rust-notes.exe") },
    tool("daily", 9, &["paint"]),
    tool("daily", 7, &["player"]),
    app("color", "daily", r"rust-color\rust-color.exe"),
    tool("daily", 10, &["awake"]),
    tool("daily", 8, &["notify"]),
    app("files", "files", r"winrust-files\rs-files.exe"),
    app("photo", "files", r"photoview\photoview.exe"),
    app("convert", "files", r"rust-convert\rust-convert.exe"),
    app("pdf", "files", r"rust-pdf\rust-pdf.exe"),
    app("disk", "files", r"winrust-disk\wiztree.exe"),
    app("taskmgr", "system", r"rtaskmgr\rtaskmgr-win32.exe"),
    app("network", "system", r"rust-network\rust-network.exe"),
    app("uninstall", "system", r"rust-apps\rust-apps.exe"),
    tool("system", 13, &["windows"]),
    app("startup", "system", r"rust-startup\rust-startup.exe"),
    tool("system", 12, &["health"]),
    tool("system", 11, &["env"]),
    tool("system", 4, &["events"]),
    tool("system", 5, &["devices"]),
    tool("system", 6, &["disks"]),
    tool("system", 3, &["regedit"]),
    app("settings", "winrust", r"rust-settings\rust-settings.exe"),
    app("keys", "winrust", r"rust-shortcuts\rust-shortcuts.exe"),
];

fn file(rel: &str) -> PathBuf {
    PathBuf::from(launch::program_files_dir()).join(rel)
}

impl App {
    pub fn exe(&self) -> PathBuf {
        let exe = file(self.rel);
        // the same program, installed in place of Explorer
        let other = file(r"rust-explorer\rust-explorer.exe");
        if self.id == "files" && !exe.is_file() && other.is_file() { other } else { exe }
    }

    pub fn installed(&self) -> bool {
        self.exe().is_file()
    }

    /// As the signed-in user, also when this window runs as administrator.
    pub fn start(&self) -> bool {
        launch::executable_args(&self.exe(), self.args)
    }

    /// Its icon at `size` pixels; the caller destroys it.
    pub fn icon(&self, size: i32) -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
        use windows_sys::Win32::UI::WindowsAndMessaging::PrivateExtractIconsW;
        let path: Vec<u16> = self.exe().to_string_lossy().encode_utf16().chain([0]).collect();
        let mut name = [0u16; 260];
        let mut icon = std::ptr::null_mut();
        if path.len() <= name.len() {
            name[..path.len()].copy_from_slice(&path);
            // a negative index is a resource id
            unsafe { PrivateExtractIconsW(name.as_ptr(), -self.icon, size, size, &mut icon, std::ptr::null_mut(), 1, 0) };
        }
        icon
    }
}

/// The part of WinRust a topic is about is installed; topics about no part in particular always count.
pub fn has(topic: &str) -> bool {
    let any = |all: &[&str]| all.iter().any(|f| file(f).is_file());
    match topic {
        "smooth" => any(&[r"smooth\smooth.exe"]),
        "topbar" => any(&[r"topbar\topbar.exe"]),
        "search" => any(&[r"rs-search\rs-launcher.exe"]),
        "explorer" => any(&[r"winrust-files\rs-files.exe", r"rust-explorer\rust-explorer.exe"]),
        "shots" | "clipboard" => any(&[r"smooth\smooth.exe", r"topbar\topbar.exe"]),
        _ => true,
    }
}

/// What a button or tile called `id` opens can be opened.
pub fn can(id: &str) -> bool {
    match APPS.iter().find(|a| a.id == id) {
        Some(a) => a.installed(),
        None => winrust_common::install::self_exe().is_file(),
    }
}

/// Without the limits `launch::program` sets on what it starts: the installer needs its rights.
fn installer() -> bool {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, exe) = (w("runas"), w(&winrust_common::install::self_exe().to_string_lossy()));
    let none = std::ptr::null();
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), exe.as_ptr(), none, none, SW_SHOWNORMAL) as isize > 32 }
}

/// Starts an app; `install` is the installer, which asks for administrator rights itself.
pub fn open(id: &str) -> bool {
    match APPS.iter().find(|a| a.id == id) {
        Some(a) => a.start(),
        None => installer(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::{Line, load};

    #[test]
    fn every_app_has_a_name_and_a_group() {
        let t = load(winrust_common::Lang::En);
        for a in &APPS {
            assert!(!t.app(a.id).0.is_empty(), "{} has no name", a.id);
            assert!(GROUPS.contains(&a.group) && !t.word(a.group).is_empty(), "{}", a.id);
        }
        for l in t.topics.iter().flat_map(|p| &p.lines) {
            if let Line::Button(id, _) = l {
                assert!(*id == "install" || APPS.iter().any(|a| a.id == *id), "button for {id}");
            }
        }
    }
}
