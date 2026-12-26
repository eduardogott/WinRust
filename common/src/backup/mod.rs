//! All settings of the WinRust programs in one text file, to keep or to take to another PC (Settings > "Settings backup").
//! `table.rs` is the one list of what they are; `kinds.rs` says what a value may look like, `format.rs` is the file,
//! `disk.rs` reads and writes the places the table names (never a path from the file), `undo.rs` keeps the state before a restore.
mod disk;
mod format;
mod kinds;
mod never;
mod plan;
mod table;
mod topics;
mod undo;

pub use disk::{Failed, Roots};
pub use format::{Loaded, Refused, VERSION, parse};
pub use kinds::Kind;
pub use plan::{Change, Now, Offer, Saved, collect, offers, value_text};
pub use never::{NEVER, Never, Why};
pub use table::{At, Base, ROWS, Row};
pub use topics::{Class, TOPICS, Topic};
pub use undo::{DIR as UNDO_DIR, Undo, last as last_undo};

/// The extension of the file, without the dot.
pub const EXT: &str = "winrust";
/// No file of ours gets near this; a larger one is not read.
pub const FILE_MAX: u64 = 4 << 20;

pub fn row(id: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.id == id)
}

/// "2026-12-25", for the name and the head of the file.
pub fn today() -> String {
    stamp().0
}

/// The local date and time as "2026-12-25" and "18-05-59".
fn stamp() -> (String, String) {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    (format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay), format!("{:02}-{:02}-{:02}", t.wHour, t.wMinute, t.wSecond))
}

/// Reads a backup somebody picked. The outer error is the disk's.
pub fn read_file(path: &std::path::Path) -> std::io::Result<Result<Loaded, Refused>> {
    use std::io::Read;
    let mut bytes = vec![];
    std::fs::File::open(path)?.take(FILE_MAX + 1).read_to_end(&mut bytes)?;
    Ok(parse(&bytes))
}

/// Writes `changes` (all of them or none) after keeping the present state for `last_undo`.
pub fn restore(roots: &Roots, changes: &[(&'static Row, Option<String>)]) -> Result<(), Failed> {
    if changes.is_empty() {
        return Ok(());
    }
    let kept = undo::keep(roots, changes)?;
    if let Err(failed) = disk::write_all(roots, changes) {
        if failed.partly {
            disk::tell(roots, changes);
        } else {
            undo::discard(&kept); // nothing changed: "undo" stays with the restore before
        }
        return Err(failed);
    }
    disk::tell(roots, changes);
    Ok(())
}

/// Puts back what the last restore changed, and nothing else.
pub fn undo(roots: &Roots, u: &Undo) -> Result<(), Failed> {
    disk::write_all(roots, &u.changes)?;
    undo::done(u);
    disk::tell(roots, &u.changes);
    Ok(())
}

#[cfg(test)]
mod tests;
