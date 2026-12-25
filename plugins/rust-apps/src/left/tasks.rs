//! Scheduled tasks that start one of the program's files.
use super::{Item, Kind, Why, scan::Search, started};
use windows::{Win32::System::{Com::{CLSCTX_INPROC_SERVER, CoCreateInstance}, TaskScheduler::*, Variant::VARIANT}, core::{BSTR, Interface, Result}};
use winrust_common::apps::is_gone;

const MAX_TASKS: usize = 5000;

fn root() -> Result<ITaskFolder> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        s.Connect(&none, &none, &none, &none)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}

/// The files a task starts; None when one of its actions is not a program (then nobody can say whose it is).
fn targets(t: &IRegisteredTask) -> Option<Vec<String>> {
    unsafe {
        let actions = t.Definition().ok()?.Actions().ok()?;
        let mut n = 0;
        actions.Count(&mut n).ok()?;
        (1..=n).map(|i| {
            let mut path = BSTR::new();
            actions.get_Item(i).ok()?.cast::<IExecAction>().ok()?.Path(&mut path).ok()?;
            started(&format!("\"{}\"", path.to_string().trim().trim_matches('"')))
        }).collect()
    }
}

fn walk(folder: &ITaskFolder, depth: u32, out: &mut Vec<(String, IRegisteredTask)>) -> Result<()> {
    unsafe {
        let tasks = folder.GetTasks(TASK_ENUM_HIDDEN.0)?;
        for i in 1..=tasks.Count()? {
            let t = tasks.get_Item(&VARIANT::from(i))?;
            out.push((t.Path()?.to_string(), t));
        }
        let folders = folder.GetFolders(0)?;
        for i in 1..=folders.Count()? {
            let f = folders.get_Item(&VARIANT::from(i))?;
            if depth < 8 && out.len() < MAX_TASKS && !f.Path()?.to_string().eq_ignore_ascii_case(r"\Microsoft") {
                let _ = walk(&f, depth + 1, out); // a folder that may not be read hides only its own tasks
            }
        }
    }
    Ok(())
}

pub fn find(s: &mut Search) {
    if s.who.places.is_empty() && s.found.is_empty() {
        return;
    }
    let _com = crate::com::Com::start();
    let Ok(root) = root() else { return };
    let mut all = vec![];
    let _ = walk(&root, 0, &mut all);
    for (path, t) in all {
        let Some(files) = targets(&t).filter(|f| !f.is_empty() && f.iter().all(|f| s.inside(f) && s.world.points(f).is_ok())) else { continue };
        if allowed(&path) {
            let sure = files.iter().all(|f| s.in_sure(f) || is_gone(f));
            s.add(Item::new(Kind::Task, path), Why::Points, sure, None);
        }
    }
}

/// A task of a program, by its path: not one of Windows' own.
pub fn allowed(path: &str) -> bool {
    path.starts_with('\\') && path.len() > 1 && !path.contains(['\0', '/']) && !path.split('\\').any(|s| s == "." || s == "..") && !path.to_lowercase().starts_with(r"\microsoft\")
}

/// One task: what it starts, and its definition to bring it back with.
pub fn read(path: &str) -> Result<(Option<Vec<String>>, String)> {
    unsafe {
        let t = root()?.GetTask(&BSTR::from(path))?;
        Ok((targets(&t), t.Xml()?.to_string()))
    }
}

pub fn delete(path: &str) -> Result<()> {
    unsafe { root()?.DeleteTask(&BSTR::from(path), 0) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_own_tasks_are_left_alone() {
        assert!(super::allowed(r"\Foo Update") && super::allowed(r"\Foo\Update"));
        for no in ["", "\\", "Foo", r"\Microsoft\Windows\x", r"\MICROSOFT\x", r"\Foo\..\Microsoft\x"] {
            assert!(!super::allowed(no), "{no}");
        }
    }
}
