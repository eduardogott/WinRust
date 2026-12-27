//! What the programs keep and the backup never takes, with the reason. Rows for people and the test: no code reads or writes them.
use super::table::{At, Base::{self, *}, at};

/// Why something never travels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// Positions, device names and other things only true for this PC's displays and drives.
    ThisPc,
    /// Histories, logs, caches: they come back by themselves, or the user would not expect them in a file.
    Trace,
    /// What is installed or replaced here, and how to put it back.
    Installed,
    /// Would give somebody else's code trust or a start on another PC.
    Trust,
    /// Passwords, keys and what Windows encrypted for this user.
    Secret,
    /// Only an administrator writes it.
    Admin,
}

#[derive(Debug)]
pub struct Never {
    pub at: At,
    pub why: Why,
}

const fn no(base: Base, path: &'static str, why: Why) -> Never {
    Never { at: at(base, path), why }
}

use Why::*;

/// The folders of the programs in Program Files are not listed: version.txt, plugins.txt, held.txt, `previous\` and
/// quarantine-days.txt there belong to this PC's installation and only an administrator writes them.
/// A path that ends in `\` is a whole folder or key, `*` stands for any part of a name.
pub const NEVER: &[Never] = &[
    no(Roaming, "topbar-bar-monitor.txt", ThisPc),
    no(Roaming, "topbar-hidden-monitors.txt", ThisPc),
    no(Roaming, "topbar-tray-monitors.txt", ThisPc),
    no(Roaming, r"rust-explorer\window.txt", ThisPc),
    no(Roaming, r"rust-explorer\desktop-icons.txt", ThisPc),
    no(Roaming, r"WinRust\convert.txt", ThisPc), // folders of this PC and the last options
    no(Roaming, r"WinRust\window-layouts.tsv*", ThisPc), // places on this PC's monitors, and window titles
    no(Roaming, r"WinRust\rust-explorer-tags.txt*", ThisPc), // paths and file numbers; the tags are in the files, too
    no(Roaming, r"WinRust\Bar backups\", ThisPc), // copies of the bar's look the user makes by hand
    no(Local, r"WinRust\IconLayouts\", ThisPc),
    no(Roaming, r"WinRust\env-backups\", ThisPc), // this PC's variables and hosts file
    no(Local, r"WinRust\gamma-base.bin", ThisPc),
    no(Local, r"WinRust\drive-health.tsv", ThisPc),
    no(Local, r"WinRust\vulkan-crash.txt", ThisPc),
    no(Local, r"reshell\", ThisPc),
    no(User, r"Software\WinRust\NightLight\Kelvin", ThisPc), // on right now
    no(User, r"Software\WinRust\NightLight\SchedApplied", ThisPc),

    no(Roaming, "topbar-usage.txt", Trace),
    no(Roaming, "topbar-recent.txt", Trace),
    no(Roaming, r"rust-explorer\folders.txt", Trace),
    no(Roaming, r"rtaskmgr\history.csv", Trace),
    no(Roaming, r"rtaskmgr\crash.log", Trace),
    no(Roaming, r"WinRust\records-since.txt", Trace),
    no(Local, r"WinRust\*.log", Trace),
    no(Local, r"WinRust\disk-start.txt", Trace),
    no(Local, r"WinRust\notepad-session\session.tsv", Trace), // unsaved text of open tabs
    no(Local, r"WinRust\notes-unsaved\", Trace), // text not saved when the program ended
    no(Local, r"WinRust\notifications.tsv", Trace),
    no(Local, r"WinRust\notifications.quiet", Trace),
    no(Local, r"WinRust\search-history.tsv", Trace),
    no(Local, r"WinRust\run-history.txt", Trace),
    no(Local, r"WinRust\widgets.txt", Trace),
    no(Local, r"WinRust\store\", Trace),
    no(Local, r"rs-search\", Trace),
    no(Local, r"rs-shell\", Trace),
    no(Local, r"rs-du\", Trace),
    no(Shared, "dock-seen.txt", Trace),
    no(Shared, "oxid-welcome.txt", Trace),
    no(Local, r"WinRust\settings-backup\", Trace), // the states before a restore, see undo.rs

    no(Roaming, "topbar-taskbar-state.txt", Installed),
    no(Roaming, "topbar-explorer-pin.txt", Installed),
    no(Roaming, r"topbar-taskband\", Installed),
    no(Roaming, "launcher-hotkey.txt", Installed), // taken over by shortcuts.txt
    no(Local, r"WinRust\regedit-backups\", Installed),
    no(Local, r"WinRust\startup-seen*", Installed),
    no(Local, r"WinRust\startup-backup*", Installed),
    no(Local, r"WinRust\network-usage*", Trace),
    no(Local, r"WinRust\network-seen*", Trace),
    no(Local, r"WinRust\network-speed*", Trace),
    no(Local, r"WinRust\uninstaller-backup*", Installed),
    no(Local, r"WinRust\disk-snapshots*", Installed),
    no(Shared, "update-state.txt", Installed),
    no(User, r"Software\rs-shell\", Installed),
    no(Machine, r"SOFTWARE\WinRust\", Installed),
    no(User, r"Software\Microsoft\Windows\CurrentVersion\Run\", Trust),

    no(Roaming, r"WinRust\mods\", Trust), // code, what it was allowed to do, and its sealed data
    no(Roaming, "topbar-shot-upload.txt", Secret), // sends every screenshot to the address in topbar-shot.txt
    // of topbar-shot.txt only `name` and `folder` travel: the upload's address and headers hold access keys

    no(Shared, "profile.txt", Admin), // starts and stops services and programs
    no(Shared, "autopurge.txt", Admin),
    no(Shared, "clock-24h.txt", Admin),
    no(Shared, "clock-offset.txt", Admin),
];
