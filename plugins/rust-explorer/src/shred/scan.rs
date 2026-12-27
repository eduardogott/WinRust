//! What the selection holds, each thing with what proves later that it is still the same.
use super::{disk::{self, Item}, rules::{self, Kind, Why}};
use crate::exact::exact;
use std::{fs, path::{Path, PathBuf}};
use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
use windows_sys::Win32::UI::Shell::{FOLDERID_Profile, FOLDERID_ProgramData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX64, FOLDERID_ProgramFilesX86, FOLDERID_Windows};

pub(crate) const MAX_ITEMS: usize = 100_000;

pub(crate) struct Plan {
    /// A folder comes after what is in it.
    pub(crate) items: Vec<Item>,
    pub(crate) left: Vec<(String, Why)>,
    pub(crate) bytes: u64,
    pub(crate) too_many: bool,
}

impl Plan {
    pub(crate) fn count(&self, kind: Kind) -> usize { self.items.iter().filter(|i| i.kind == kind).count() }
}

pub(crate) struct Guard { inside: Vec<String>, whole: Vec<String> }

impl Guard {
    pub(crate) fn system() -> Guard {
        let known = |id| winrust_common::folders::known(id).map(|p| p.to_string_lossy().into_owned());
        let inside: Vec<String> = [&FOLDERID_Windows, &FOLDERID_ProgramFiles, &FOLDERID_ProgramFilesX86, &FOLDERID_ProgramFilesX64, &FOLDERID_ProgramData].into_iter().filter_map(known).collect();
        Guard::of(inside, known(&FOLDERID_Profile).into_iter().collect())
    }

    /// Files are compared under the name Windows gives them. A folder known by a short name (`RUNNER~1`) or moved with a link has another one: both count.
    fn of(mut inside: Vec<String>, mut whole: Vec<String>) -> Guard {
        for list in [&mut inside, &mut whole] {
            let real: Vec<String> = list.iter().filter_map(|p| Some(fs::canonicalize(p).ok()?.to_string_lossy().into_owned())).collect();
            list.extend(real);
        }
        Guard { inside, whole }
    }
}

fn network(path: &str) -> bool {
    let plain = rules::plain(path);
    if plain.starts_with("unc\\") || plain.starts_with(r"\\") { return true; }
    let root: Vec<u16> = plain.chars().take(2).collect::<String>().encode_utf16().chain([b'\\' as u16, 0]).collect();
    unsafe { GetDriveTypeW(root.as_ptr()) == 4 } // DRIVE_REMOTE
}

/// The path of a chosen thing, in the literal form: the folder above as Windows names it, and its own name.
fn literal(p: &Path) -> Option<String> {
    let text = exact(p).to_string_lossy().replace('/', "\\"); // the literal form knows only the backslash
    let drive = text.as_bytes().get(1) == Some(&b':') && text.as_bytes().get(2) == Some(&b'\\');
    Some(if drive { format!(r"\\?\{text}") } else if let Some(unc) = text.strip_prefix(r"\\").filter(|u| !u.starts_with('?')) { format!(r"\\?\UNC\{unc}") } else { text })
}

pub(crate) fn plan(chosen: &[PathBuf], guard: &Guard, limit: usize) -> Plan {
    enum Next { Visit(String, Option<String>), Emit(Item) } // Visit(path, the folder it was listed in)
    let mut plan = Plan { items: Vec::new(), left: Vec::new(), bytes: 0, too_many: false };
    let mut todo: Vec<Next> = chosen.iter().rev().filter_map(|p| Some(Next::Visit(literal(p)?, None))).collect();
    let mut seen = 0;
    while let Some(next) = todo.pop() {
        let (path, folder) = match next { Next::Emit(item) => { plan.items.push(item); continue; } Next::Visit(p, f) => (p, f) };
        seen += 1;
        if seen > limit { plan.too_many = true; break; }
        let shown = path.strip_prefix(r"\\?\").unwrap_or(&path).to_string();
        let item = match disk::look(&path) { Ok(i) => i, Err(why) => { plan.left.push((shown, why)); continue; } };
        let why = if network(&item.path) { Some(Why::Network) } else if rules::protected(&item.path, &guard.inside, &guard.whole) { Some(Why::System) } else {
            // listed in one folder, found in another: a link was put in the way while we looked
            let moved = folder.as_deref().is_some_and(|f| item.path.rfind('\\').is_none_or(|i| rules::plain(&item.path[..i]) != rules::plain(f)));
            moved.then_some(Why::Changed)
        };
        if let Some(why) = why { plan.left.push((shown, why)); continue; }
        plan.bytes += item.size;
        if item.kind != Kind::Folder { plan.items.push(item); continue; }
        match fs::read_dir(&item.path) {
            Ok(entries) => {
                let base = item.path.trim_end_matches('\\').to_string();
                let mut names = Vec::new();
                for e in entries {
                    match e.map(|e| e.file_name().into_string()) {
                        Ok(Ok(name)) => names.push(name),
                        Ok(Err(name)) => plan.left.push((format!("{shown}\\{}", name.to_string_lossy()), Why::Special)),
                        Err(e) => plan.left.push((shown.clone(), Why::Failed(e.to_string()))),
                    }
                }
                names.sort();
                todo.push(Next::Emit(item));
                todo.extend(names.into_iter().rev().map(|n| Next::Visit(format!("{base}\\{n}"), Some(base.clone()))));
            }
            Err(e) => plan.left.push((shown, Why::Failed(e.to_string()))),
        }
    }
    plan
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
