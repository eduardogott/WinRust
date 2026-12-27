//! Saving the places of the open windows and putting them back, and the file that keeps them.
use super::fit::{self, Monitor, Rect};
use super::format::{self, File, Layout, Saved, Shown};
use super::matching::{Key, assign};
use super::sys::{self, Win};
use crate::gui::*;
use std::path::PathBuf;
use windows_sys::Win32::{
    Foundation::{ERROR_ACCESS_DENIED, GetLastError},
    Graphics::Gdi::*,
};

const MOST_BYTES: u64 = 4 << 20;

pub fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\window-layouts.tsv"))
}

/// The file and whether parts of it could not be read. Err: it is there and cannot be read, so nothing may be written.
pub fn load() -> Result<(File, bool), String> {
    use std::io::Read;
    let p = path().ok_or("APPDATA")?;
    let f = match std::fs::File::open(&p) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(e) => return Err(e.to_string()),
    };
    let mut s = vec![];
    f.take(MOST_BYTES + 1).read_to_end(&mut s).map_err(|e| e.to_string())?;
    if s.len() as u64 > MOST_BYTES {
        return Err("> 4 MB".into());
    }
    let lossy = String::from_utf8_lossy(&s);
    let (file, damaged) = format::parse(&lossy);
    Ok((file, damaged || matches!(lossy, std::borrow::Cow::Owned(_))))
}

/// Reads the file, lets `edit` change it and writes it back atomically. A damaged one is kept beside it first.
pub fn change(edit: impl FnOnce(&mut File)) -> Result<(), String> {
    let p = path().ok_or("APPDATA")?;
    let (mut file, damaged) = load()?;
    edit(&mut file);
    if damaged {
        let mut kept = p.clone().into_os_string();
        kept.push(".bak");
        std::fs::copy(&p, kept).map_err(|e| e.to_string())?;
    }
    winrust_common::style::write_atomic_bytes(&p, format::write(&file).as_bytes()).map_err(|e| e.to_string())
}

fn rect(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

fn monitor_info(m: HMONITOR) -> Option<(Monitor, bool)> {
    let mut i: MONITORINFOEXW = unsafe { std::mem::zeroed() };
    i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(m, (&mut i as *mut MONITORINFOEXW).cast()) } == 0 {
        return None;
    }
    let primary = i.monitorInfo.dwFlags & 1 != 0; // MONITORINFOF_PRIMARY
    Some((Monitor { name: from_w(&i.szDevice), area: rect(i.monitorInfo.rcMonitor), work: rect(i.monitorInfo.rcWork) }, primary))
}

/// The monitors, and how far the "workspace" coordinates of window placements are from the screen's.
fn monitors() -> (Vec<Monitor>, (i32, i32)) {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> i32 {
        unsafe { (*(lp as *mut Vec<isize>)).push(m as isize) };
        1
    }
    let mut handles: Vec<isize> = vec![];
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), &mut handles as *mut _ as isize) };
    let mut offset = (0, 0);
    let list = handles.into_iter().filter_map(|h| monitor_info(h as HMONITOR)).map(|(m, primary)| {
        if primary {
            offset = (m.work.left - m.area.left, m.work.top - m.area.top);
        }
        m
    });
    (list.collect(), offset)
}

fn placement(h: HWND) -> Option<WINDOWPLACEMENT> {
    let mut p: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    p.length = size_of::<WINDOWPLACEMENT>() as u32;
    (unsafe { GetWindowPlacement(h, &mut p) } != 0).then_some(p)
}

fn saved(w: &Win, offset: (i32, i32)) -> Option<Saved> {
    let h = w.hwnd();
    let p = placement(h)?;
    let shown = if unsafe { IsIconic(h) } != 0 {
        if p.flags & WPF_RESTORETOMAXIMIZED != 0 { Shown::MinimisedMax } else { Shown::Minimised }
    } else if unsafe { IsZoomed(h) } != 0 {
        Shown::Maximised
    } else {
        Shown::Normal
    };
    // a window snapped to half the screen is "normal", but its placement still holds where it was before
    let at = if shown == Shown::Normal {
        let mut r: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetWindowRect(h, &mut r) };
        rect(r)
    } else {
        rect(p.rcNormalPosition).moved(offset.0, offset.1)
    };
    let monitor = monitor_info(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) })?.0;
    (!w.exe.is_empty()).then(|| Saved { exe: w.exe.clone(), class: w.class.clone(), title: w.title.clone(), shown, rect: at, monitor })
}

/// The open windows as a layout.
pub fn capture(name: String, own: u32) -> Layout {
    let _dpi = super::DpiAware::new();
    let (_, offset) = monitors();
    Layout { name, windows: sys::list(own).iter().filter_map(|w| saved(w, offset)).collect() }
}

/// false with the reason in GetLastError.
fn apply(h: HWND, s: &Saved, monitors: &[Monitor], offset: (i32, i32)) -> bool {
    let mut to = fit::place(s.rect, &s.monitor, monitors);
    let maximised = matches!(s.shown, Shown::Maximised | Shown::MinimisedMax);
    if maximised {
        // Windows maximises on the monitor where the normal place is: that has to be the saved one
        let want = monitors.iter().position(|m| m.name == s.monitor.name);
        if let Some(i) = want.filter(|&i| fit::nearest(to, monitors) != Some(i)) {
            let work = monitors[i].work;
            to = fit::inside(to.moved(work.left.saturating_sub(to.left), work.top.saturating_sub(to.top)), work);
        }
    }
    let Some(mut p) = placement(h) else { return false };
    let normal = to.moved(-offset.0, -offset.1);
    p.rcNormalPosition = RECT { left: normal.left, top: normal.top, right: normal.right, bottom: normal.bottom };
    p.flags = if s.shown == Shown::MinimisedMax { WPF_RESTORETOMAXIMIZED } else { 0 };
    p.showCmd = SW_SHOWNOACTIVATE as u32;
    // not maximised first: a maximised window would stay on its old monitor
    if unsafe { SetWindowPlacement(h, &p) } == 0 {
        return false;
    }
    p.showCmd = match s.shown {
        Shown::Normal => {
            // placed once more in screen coordinates: a monitor of another scale resizes on the way
            let (cx, cy) = (to.right - to.left, to.bottom - to.top);
            return (0..2).all(|_| unsafe { SetWindowPos(h, std::ptr::null_mut(), to.left, to.top, cx, cy, SWP_NOZORDER | SWP_NOACTIVATE) } != 0);
        }
        Shown::Maximised => SW_SHOWMAXIMIZED as u32,
        Shown::Minimised | Shown::MinimisedMax => SW_SHOWMINNOACTIVE as u32,
    };
    unsafe { SetWindowPlacement(h, &p) != 0 }
}

#[derive(Default)]
pub struct Report {
    pub placed: usize,
    pub denied: usize,
    pub failed: usize,
    /// Saved windows with no open window to stand for them.
    pub missing: Vec<Saved>,
    /// The windows used, so that a later pass leaves them alone.
    pub used: Vec<isize>,
}

/// Puts the windows of `wanted` back, using none of `skip`.
pub fn restore(wanted: &[Saved], skip: &[isize], own: u32) -> Report {
    let _dpi = super::DpiAware::new();
    let (monitors, offset) = monitors();
    let open: Vec<Win> = sys::list(own).into_iter().filter(|w| !skip.contains(&w.h)).collect();
    let saved: Vec<Key> = wanted.iter().map(|s| Key { exe: &s.exe, class: &s.class, title: &s.title }).collect();
    let keys: Vec<Key> = open.iter().map(|w| Key { exe: &w.exe, class: &w.class, title: &w.title }).collect();
    let mut r = Report { used: skip.to_vec(), ..Default::default() };
    for (s, found) in wanted.iter().zip(assign(&saved, &keys)) {
        let Some(w) = found.map(|i| &open[i]) else {
            r.missing.push(s.clone());
            continue;
        };
        r.used.push(w.h);
        let h = w.hwnd();
        if unsafe { IsHungAppWindow(h) } != 0 {
            r.failed += 1;
        } else if apply(h, s, &monitors, offset) {
            r.placed += 1;
        } else if unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
            r.denied += 1;
        } else {
            r.failed += 1;
        }
    }
    r
}

/// The programs of `missing` with no window open at all, each once.
pub fn to_start(missing: &[Saved], own: u32) -> Vec<String> {
    let open: Vec<String> = sys::list(own).iter().map(|w| w.exe.to_lowercase()).collect();
    let mut out: Vec<String> = vec![];
    for s in missing {
        let exe = s.exe.to_lowercase();
        if format::startable(&s.exe) && !open.contains(&exe) && !out.iter().any(|o| o.to_lowercase() == exe) {
            out.push(s.exe.clone());
        }
    }
    out
}
