//! The state before a restore, in %LOCALAPPDATA%\WinRust\settings-backup: a backup like any other, personal content
//! included, with a list of what the restore changed. Undo writes those back; the file can also be restored by hand.
use super::{Roots, Row, format, plan};
use std::{fs, path::PathBuf};

/// Below %LOCALAPPDATA%.
pub const DIR: &str = r"WinRust\settings-backup";
const START: &str = "before ";
/// An undone one keeps its text under another name: `last` does not find it again.
const DONE: &str = "undone ";
const KEEP: usize = 10;

/// The last restore, ready to be taken back.
#[derive(Clone, Debug)]
pub struct Undo {
    file: PathBuf,
    /// "2026-12-25 18:05".
    pub date: String,
    pub(super) changes: Vec<(&'static Row, Option<String>)>,
}

impl Undo {
    /// The names of the topics it changes back.
    pub fn topics(&self) -> Vec<&'static str> {
        super::TOPICS.iter().filter(|t| self.changes.iter().any(|(r, _)| r.topic == t.id)).map(|t| t.name()).collect()
    }
    pub fn has(&self, topic: &str) -> bool {
        self.changes.iter().any(|(r, _)| r.topic == topic)
    }
}

fn files(roots: &Roots, start: &str) -> Vec<PathBuf> {
    let Ok(dir) = fs::read_dir(roots.local.join(DIR)) else { return vec![] };
    let ours = |p: &PathBuf| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(start) && n.ends_with(".winrust"));
    let mut v: Vec<PathBuf> = dir.flatten().map(|e| e.path()).filter(ours).collect();
    v.sort(); // by date and time: they are in the name
    v
}

/// Saves the present state. A restore without it does not start.
pub(super) fn keep(roots: &Roots, changes: &[(&'static Row, Option<String>)]) -> Result<PathBuf, String> {
    let (values, odd) = plan::state(roots, true);
    if let Some((r, _)) = changes.iter().find(|(r, _)| odd.contains(&r.id)) {
        return Err(format!("{}: ?", r.at.path)); // changed since the preview into something we cannot keep
    }
    let (date, time) = super::stamp();
    let dir = roots.local.join(DIR);
    let ids: Vec<&str> = changes.iter().map(|(r, _)| r.id).collect();
    let text = format::text(&format!("{date} {}", time[..5].replace('-', ":")), &["The settings before a restore".into()], &values, &ids);
    let named = |n: usize| dir.join(if n == 0 { format!("{START}{date} {time}.winrust") } else { format!("{START}{date} {time}_{n:02}.winrust") });
    let file = (0..100).map(named).find(|f| !f.exists()).ok_or("settings-backup")?;
    crate::style::write_atomic_bytes(&file, text.as_bytes()).map_err(|e| format!("{}: {e}", file.display()))?;
    for start in [START, DONE] {
        let had = files(roots, start);
        had.iter().take(had.len().saturating_sub(KEEP)).for_each(|f| drop(fs::remove_file(f)));
    }
    Ok(file)
}

/// For the copy of a restore that changed nothing.
pub(super) fn discard(file: &std::path::Path) {
    let _ = fs::remove_file(file);
}

/// The last restore that was not taken back.
pub fn last(roots: &Roots) -> Option<Undo> {
    let file = files(roots, START).pop()?;
    let loaded = super::read_file(&file).ok()?.ok()?;
    let changes: Vec<_> = loaded.values.into_iter().filter(|(r, _)| loaded.changed.contains(&r.id)).collect();
    (!changes.is_empty()).then_some(Undo { file, date: loaded.date, changes })
}

pub(super) fn done(u: &Undo) {
    let name = u.file.file_name().unwrap_or_default().to_string_lossy().replacen(START, DONE, 1);
    // a name that is taken or a file that is held: the same undo is offered again, which does no harm
    let _ = fs::rename(&u.file, u.file.with_file_name(name));
}
