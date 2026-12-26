//! "Compare and sync folders": what differs between two folders, what to do about each file, and doing it after a yes.

mod order;
pub(crate) mod plan;
pub(crate) mod scan;
mod texts;
mod window;

use crate::*;
use windows::Win32::{System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance}, UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH}};

pub(crate) use texts::label;

/// A folder of a drive or share: not part of an archive or a phone.
pub(crate) fn can(p: &Path) -> bool { p.is_absolute() && !this_pc(p) && !sh::is_portable(&p.to_path_buf()) && arc::split(p).is_none() && crate::exact::is_dir(p) }

fn pick_folder(h: HWND, title: &str) -> Option<PathBuf> {
    sh::init();
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetOptions(dialog.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        dialog.SetTitle(&windows_core::HSTRING::from(title)).ok()?;
        dialog.Show(Some(windows::Win32::Foundation::HWND(h as _))).ok()?;
        let name = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_string().ok().map(PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(name.0 as _));
        path
    }
}

/// The two folders to compare: the two selected ones; else one selected or the current folder, against the other pane's
/// folder or one asked for.
fn sides(selected: &[PathBuf], here: PathBuf, panes: Option<(PathBuf, PathBuf)>) -> (PathBuf, Option<PathBuf>) {
    let folders: Vec<&PathBuf> = selected.iter().filter(|p| crate::exact::is_dir(p)).collect();
    match (&folders[..], panes) {
        (&[a, b], _) => (a.clone(), Some(b.clone())),
        // the selected folder takes the place of its own pane
        (&[a], Some((l, r))) => if split::current() { (l, Some(a.clone())) } else { (a.clone(), Some(r)) },
        (&[a], None) => (a.clone(), None),
        (_, Some((l, r))) => (l, Some(r)),
        _ => (here, None),
    }
}

pub(crate) fn start(h: HWND, selected: &[PathBuf]) {
    if desk() { return; }
    let panes = split::on().then(|| (cur_dir(), split::dir()));
    let (left, right) = sides(selected, split::work_dir(), panes);
    if !can(&left) { return warn(h, texts::not_folders()); }
    let Some(right) = right.or_else(|| pick_folder(h, texts::pick())) else { return };
    if !can(&right) { return warn(h, texts::not_folders()); }
    if scan::overlap(&left, &right) { return warn(h, texts::overlapping()); }
    if let Some(agreed) = window::run(h, left, right) { jobs::sync(h as isize, agreed); }
}
