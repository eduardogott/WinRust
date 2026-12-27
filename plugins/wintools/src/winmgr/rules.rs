//! Which windows the tool may touch: an ordinary program's main window, never the shell, a bar, a tool window or our own.
use winrust_common::window_list::{listed, owner_allows};

const WS_CHILD: u32 = 0x4000_0000;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

/// The desktop, the taskbar and what Windows draws around them.
const SHELL_CLASSES: [&str; 9] = [
    "Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow",
    "XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "NotifyIconOverflowWindow", "TopLevelWindowForOverflowXamlIsland",
];
/// The bars of WinRust, by the name of their exe.
const BARS: [&str; 4] = ["topbar.exe", "smooth.exe", "rs-shell.exe", "reshell.exe"];

/// What is asked about one window.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    pub visible: bool,
    pub cloaked: bool,
    pub own: bool,
    pub owned: bool,
    pub titled: bool,
    pub style: u32,
    pub ex: u32,
    pub class: &'a str,
    /// The full path, or "" when Windows does not tell.
    pub exe: &'a str,
}

pub fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

pub fn ordinary(f: Facts) -> bool {
    f.visible
        && !f.cloaked
        && !f.own
        && f.style & WS_CHILD == 0
        && f.ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) == 0
        && owner_allows(f.owned, f.ex)
        && listed(f.titled, f.ex, f.style)
        && !SHELL_CLASSES.iter().any(|c| c.eq_ignore_ascii_case(f.class))
        && !BARS.iter().any(|b| b.eq_ignore_ascii_case(file_name(f.exe)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: Facts = Facts { visible: true, cloaked: false, own: false, owned: false, titled: true, style: 0x00CF_0000, ex: 0x100, class: "Notepad", exe: r"C:\Windows\notepad.exe" };

    #[test]
    fn only_ordinary_windows() {
        assert!(ordinary(APP));
        for no in [
            Facts { visible: false, ..APP },
            Facts { cloaked: true, ..APP },
            Facts { own: true, ..APP },
            Facts { owned: true, ..APP },
            Facts { ex: WS_EX_TOOLWINDOW, ..APP },
            Facts { ex: WS_EX_TOOLWINDOW | 0x0004_0000, ..APP },
            Facts { style: WS_CHILD, ..APP },
            Facts { titled: false, style: 0x8000_0000, ex: 0, ..APP },
            Facts { class: "progman", ..APP },
            Facts { class: "Shell_TrayWnd", ..APP },
            Facts { class: "WorkerW", ..APP },
            Facts { exe: r"C:\Program Files\topbar\TopBar.exe", ..APP },
            Facts { exe: "smooth.exe", ..APP },
        ] {
            assert!(!ordinary(no), "{} {}", no.class, no.exe);
        }
    }
}
