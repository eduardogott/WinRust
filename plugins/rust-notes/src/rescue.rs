//! A copy of what is not saved yet, for the time after a crash or a power cut: `%LOCALAPPDATA%\WinRust\notes-unsaved\<process>.txt`,
//! the file's path in the first line. It is there only while there is something unsaved.
use crate::{state::*, texts};
use std::path::{Path, PathBuf};
use winrust_gui::gui::*;

fn dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"WinRust\notes-unsaved"))
}

fn own() -> Option<PathBuf> {
    dir().map(|d| d.join(format!("{}.txt", std::process::id())))
}

pub fn write() {
    let (Some(f), Some(all)) = (own(), with(|a| {
        let p = a.path.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        (a.open && a.doc.changed()).then(|| format!("{p}\n{}", a.doc.text()))
    }).flatten()) else { return };
    _ = winrust_common::style::write_atomic_bytes(&f, all.as_bytes());
}

pub fn forget() {
    if let Some(f) = own() { _ = std::fs::remove_file(f) }
}

fn split(s: &str) -> (Option<PathBuf>, &str) {
    let (p, t) = s.split_once('\n').unwrap_or((s, ""));
    ((!p.is_empty()).then(|| PathBuf::from(p)), t)
}

/// What a window that is gone has left for this file, or for a text without one.
fn left(path: Option<&Path>) -> Option<(PathBuf, String)> {
    let running = winrust_common::proc::pids("rust-notes.exe");
    for e in std::fs::read_dir(dir()?).ok()?.flatten() {
        let f = e.path();
        let Some(pid) = f.extension().filter(|x| *x == "txt").and_then(|_| f.file_stem()?.to_str()?.parse::<u32>().ok()) else { continue };
        if running.contains(&pid) { continue }
        let Ok(s) = std::fs::read_to_string(&f) else { continue };
        let (p, t) = split(&s);
        if p.as_deref() == path { return Some((f, t.to_string())) }
    }
    None
}

/// Asks once for each; after No the copy goes.
pub fn offer(main: HWND) {
    let Some(path) = with(|a| (!a.book).then(|| a.path.clone())).flatten() else { return };
    let Some((f, text)) = left(path.as_deref()) else { return };
    let same = with(|a| a.doc.text() == text) == Some(true);
    let start: String = text.trim().chars().take(200).collect();
    if !same && !text.trim().is_empty() && confirm(main, &format!("{}\n\n{start}…", texts::rescued())) {
        // as a change: Ctrl+Z goes back to the file
        edit(|d| {
            let z = d.text().len();
            d.change(&[(0, z, &text)], 0, 0);
        });
        write();
    }
    _ = std::fs::remove_file(f);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_line_is_the_file() {
        assert_eq!(super::split("C:\\a.md\nx\ny"), (Some("C:\\a.md".into()), "x\ny"));
        assert_eq!(super::split("\nx"), (None, "x"));
    }
}
