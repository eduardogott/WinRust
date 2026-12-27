//! Which files each record is. Nothing outside this table is ever cleared.

/// The folder a path starts from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base {
    /// %APPDATA%
    Roaming,
    /// %LOCALAPPDATA%
    Local,
    /// %TEMP%
    Temp,
    /// %ProgramData%\WinRust
    Shared,
}

/// Which files of the folder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Names {
    One(&'static str),
    /// Start, end, and only digits between them.
    Digits(&'static str, &'static str),
    /// Start, end, and anything between them.
    Like(&'static str, &'static str),
    /// Every file: only for a folder that holds nothing else.
    Any,
    /// Folders named `<digits>-<digits>` with a `.done` file next to each (`materialize` in rust-explorer).
    Unpacked,
    /// Folders whose name starts with `2026-12-31 23-59-59 ` (`remove/backup.rs` in rust-apps).
    Stamped,
}

/// How old a part of the file is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dates {
    /// No dates in it: it is forgotten as a whole.
    Whole,
    /// By the time the file was last changed.
    File,
    /// Lines with unix seconds before the first tab.
    First,
    /// Lines with unix seconds after the last tab.
    Last,
    /// Lines that start with `[unix seconds]`.
    Bracket,
    /// Lines that start with a local `2026-12-31 23:59`.
    Local,
    /// Lines of folders.txt: the day (since 1970) before the path.
    Day,
}

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub base: Base,
    pub dir: &'static str,
    pub names: Names,
    pub dates: Dates,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    Bar,
    Search,
    Files,
    Tools,
    Mods,
    Logs,
}

#[derive(Debug)]
pub struct Record {
    pub id: &'static str,
    pub group: Group,
    /// The programs that write it.
    pub program: &'static str,
    /// The program asks `remember`, so there is a switch. The others are working copies a function cannot do without.
    pub switch: bool,
    /// May hold the only copy of something the user wrote: cleared only by itself, after a warning, and never by age.
    pub care: bool,
    /// One text file that Notepad can show.
    pub text: bool,
    pub places: &'static [Place],
}

const fn at(base: Base, dir: &'static str, names: Names, dates: Dates) -> Place {
    Place { base, dir, names, dates }
}

const fn rec(id: &'static str, group: Group, program: &'static str, text: bool, places: &'static [Place]) -> Record {
    Record { id, group, program, switch: true, care: false, text, places }
}

const fn copies(id: &'static str, group: Group, program: &'static str, places: &'static [Place]) -> Record {
    Record { id, group, program, switch: false, care: false, text: false, places }
}

use Base::*;
use Names::*;

pub const RECORDS: &[Record] = &[
    rec("usage", Group::Bar, "topbar, rs-launcher", true, &[at(Roaming, "", One("topbar-usage.txt"), Dates::Whole)]),
    rec("recent-apps", Group::Bar, "topbar", true, &[at(Roaming, "", One("topbar-recent.txt"), Dates::Last)]),
    rec("dock", Group::Bar, "topbar", true, &[at(Shared, "", One("dock-seen.txt"), Dates::Whole)]),
    copies("screenshots", Group::Bar, "topbar", &[at(Temp, "", Digits("Screenshot ", ".png"), Dates::File)]),
    rec("search", Group::Search, "rs-launcher", true, &[at(Local, "WinRust", One("search-history.tsv"), Dates::First)]),
    rec("run", Group::Search, "rs-launcher", true, &[at(Local, "WinRust", One("run-history.txt"), Dates::Whole)]),
    rec("content", Group::Search, "rs-launcher, rs, rust-explorer", false, &[at(Local, "rs-search", One("content.bin"), Dates::Whole)]),
    copies("purge-backups", Group::Search, "rs-launcher", &[at(Local, r"rs-search\registry-backups", Like("", ".reg"), Dates::File)]),
    rec("folders", Group::Files, "rust-explorer", true, &[at(Roaming, "rust-explorer", One("folders.txt"), Dates::Day)]),
    // what the user wrote: cleared only when asked for by name
    Record {
        id: "file-tags", group: Group::Files, program: "rust-explorer", switch: false, care: true, text: true,
        places: &[
            at(Roaming, "WinRust", One("rust-explorer-tags.txt"), Dates::File),
            at(Roaming, "WinRust", One("rust-explorer-tags.txt.bak"), Dates::File),
            at(Roaming, "WinRust", Like("rust-explorer-tags.txt.damaged-", ""), Dates::File),
            at(Roaming, "WinRust", Like("rust-explorer-tags.txt.", ".tmp"), Dates::File),
        ],
    },
    copies("archives", Group::Files, "rust-explorer", &[at(Temp, "WinRust-zip", Unpacked, Dates::File)]),
    // layouts saved by hand (save-*.layout) are the user's own
    copies("icon-layouts", Group::Files, "rust-explorer", &[
        at(Local, r"WinRust\IconLayouts", Digits("auto-", ".layout"), Dates::File),
        at(Local, r"WinRust\IconLayouts", One("undo.layout"), Dates::File),
        at(Local, r"WinRust\IconLayouts", Like("unreadable-", ".bin"), Dates::File),
    ]),
    rec("tasks", Group::Tools, "rtaskmgr", true, &[at(Roaming, "rtaskmgr", One("history.csv"), Dates::Local)]),
    // the last reading of each drive, to tell when one gets worse
    copies("drive-health", Group::Tools, "wintools", &[at(Local, "WinRust", One("drive-health.tsv"), Dates::File)]),
    rec("notifications", Group::Tools, "wintools", true, &[at(Local, "WinRust", One("notifications.tsv"), Dates::Local)]),
    rec("colors", Group::Tools, "rust-color", true, &[at(Roaming, "WinRust", One("colors.txt"), Dates::First)]),
    Record {
        id: super::notepad::ID, group: Group::Tools, program: "wintools", switch: true, care: true, text: false,
        places: &[
            at(Local, super::notepad::DIR, One("session.tsv"), Dates::File),
            at(Local, super::notepad::DIR, Digits("tab-", ".txt"), Dates::File),
            at(Local, super::notepad::DIR, Digits("base-", ".bin"), Dates::File),
            // half-written ones
            at(Local, super::notepad::DIR, Like("session.tsv.", ".tmp"), Dates::File),
            at(Local, super::notepad::DIR, Like("tab-", ".tmp"), Dates::File),
            at(Local, super::notepad::DIR, Like("base-", ".tmp"), Dates::File),
        ],
    },
    // saved by hand, with the titles of the windows that were open
    Record {
        id: "window-layouts", group: Group::Tools, program: "wintools", switch: false, care: true, text: true,
        places: &[
            at(Roaming, "WinRust", One("window-layouts.tsv"), Dates::File),
            at(Roaming, "WinRust", One("window-layouts.tsv.bak"), Dates::File),
            at(Roaming, "WinRust", Like(".window-layouts.tsv.", ".tmp"), Dates::File),
        ],
    },
    // there only while something is unsaved, or after a crash
    Record {
        id: "notes-unsaved", group: Group::Tools, program: "rust-notes", switch: false, care: true, text: false,
        places: &[at(Local, r"WinRust\notes-unsaved", Like("", ".txt"), Dates::File), at(Local, r"WinRust\notes-unsaved", Like("", ".tmp"), Dates::File)],
    },
    rec(crate::disk::shots::RECORD, Group::Tools, "wiztree", true, &[
        at(Local, r"WinRust\disk", Like("sizes-", ".tsv"), Dates::File),
        at(Local, r"WinRust\disk", Like(".sizes-", ".tmp"), Dates::File), // half-written ones
    ]),
    copies("regedit-backups", Group::Tools, "wintools", &[at(Local, r"WinRust\regedit-backups", Digits("", ".reg"), Dates::File)]),
    copies("uninstaller-backup", Group::Tools, "rust-apps", &[at(Local, r"WinRust\uninstaller-backup", Stamped, Dates::File)]),
    copies("settings-backup", Group::Tools, "rust-settings", &[
        at(Local, crate::backup::UNDO_DIR, Like("before ", ".winrust"), Dates::File),
        at(Local, crate::backup::UNDO_DIR, Like("undone ", ".winrust"), Dates::File),
    ]),
    // without the list the note about new entries would have nothing to compare with
    copies("startup-seen", Group::Tools, "rust-startup", &[at(Local, "WinRust", One("startup-seen.txt"), Dates::File)]),
    rec("network-usage", Group::Tools, "rust-network", true, &[at(Local, "WinRust", One("network-usage.tsv"), Dates::Local)]),
    rec("network-seen", Group::Tools, "rust-network", true, &[at(Local, "WinRust", One("network-seen.txt"), Dates::File)]),
    rec("network-speed", Group::Tools, "rust-network", true, &[at(Local, "WinRust", One("network-speed.tsv"), Dates::First)]),
    copies("startup-backups", Group::Tools, "rust-startup", &[at(Local, r"WinRust\startup-backup", Any, Dates::File)]),
    Record {
        id: "mods-data", group: Group::Mods, program: "rs-launcher", switch: false, care: true, text: false,
        places: &[at(Roaming, r"WinRust\mods\data", Any, Dates::File)],
    },
    rec("mod-logs", Group::Mods, "rs-launcher", false, &[at(Roaming, r"WinRust\mods\logs", Like("", ".log"), Dates::File)]),
    rec("crash", Group::Logs, "WinRust", false, &[
        at(Local, "WinRust", Like("", "-crash.log"), Dates::File),
        at(Roaming, "rtaskmgr", One("crash.log"), Dates::File),
        at(Local, "WinRust", One("fallback.txt"), Dates::File), // which tool crashed when: three in a day and Windows' own opens
    ]),
    rec("logs", Group::Logs, "rs-shell, reshell, topbar", false, &[
        at(Local, "rs-shell", One("log.txt"), Dates::Bracket),
        at(Local, "reshell", One("log.txt"), Dates::Local),
        at(Roaming, "topbar-taskband", One("pins.log"), Dates::File),
    ]),
    rec("clean-log", Group::Logs, "rs-du", true, &[
        at(Local, "rs-du", One("clean-log.txt"), Dates::File),
        at(Local, "rs-du", One("clean-log.1.txt"), Dates::File), // the one before
    ]),
];

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

impl Record {
    /// (A part of) it has no dates, so it can only be forgotten as a whole.
    pub fn whole(&self) -> bool {
        self.places.iter().any(|p| p.dates == Dates::Whole)
    }
}

impl Names {
    /// Whether a file (for `Unpacked` and `Stamped`: a folder) called `name` belongs to the record. Windows ignores the case of names.
    pub fn takes(self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        let between = |start: &str, end: &str| {
            let rest = name.strip_prefix(start.to_ascii_lowercase().as_str())?;
            rest.strip_suffix(end).map(str::to_string)
        };
        match self {
            One(n) => name == n.to_ascii_lowercase(),
            Digits(a, b) => between(a, b).is_some_and(|m| digits(&m)),
            Like(a, b) => between(a, b).is_some_and(|m| !m.is_empty()),
            Any => true,
            Stamped => name.is_char_boundary(20) && name.bytes().take(20).map(|b| if b.is_ascii_digit() { b'0' } else { b }).eq(*b"0000-00-00 00-00-00 "),
            Unpacked => name.split_once('-').is_some_and(|(a, b)| digits(a) && digits(b)),
        }
    }
}
