//! The "duplicates" view: files of the drive or of the folder on the map that hold the same, and the deletion of the extra
//! ones. Finding is `winrust_common::disk::same` on a thread of its own; ticks are in `keep.rs`, the deletion in `remove.rs`.
mod commands;
pub(crate) mod draw;
pub(crate) mod keep;
mod pick;
pub(crate) mod remove;
pub(crate) use commands::{menu, sizes};

use crate::{layout::{APP, App, View}, protect, toolbar::Cmd, trash, ui::{WM_DUPS, rescan}};
use keep::{Set, plans};
use remove::Report;
use std::{collections::HashSet, sync::{Arc, atomic::Ordering::Relaxed}};
use windows_sys::Win32::{Foundation::*, System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize}, UI::WindowsAndMessaging::*};
use winrust_common::{disk::same::{self, Copy, Progress, Skipped}, mft::path_of, t};

const TIMER: usize = 1;

#[derive(Default)]
pub(crate) enum Phase { #[default] Idle, Finding(Arc<Progress>), Found, Deleting(Arc<Progress>) }

pub(crate) struct State {
    pub(crate) phase: Phase,
    job: usize, // the newest search: the result of an older one is dropped
    pub(crate) least: u64,
    /// The folder that was searched.
    pub(crate) scope: String,
    pub(crate) sets: Vec<Set>,
    /// The rows on screen: a group, or a copy of it.
    pub(crate) lines: Vec<(usize, Option<usize>)>,
    /// What the last search or deletion has to say, and a hint about the row it is for.
    pub(crate) said: String,
    pub(crate) tip: Option<(usize, String)>,
    closing: bool, // the window was closed in the middle of a deletion
}

impl Default for State {
    fn default() -> Self { State { phase: Phase::Idle, job: 0, least: 1 << 20, scope: String::new(), sets: vec![], lines: vec![], said: String::new(), tip: None, closing: false } }
}

pub(crate) enum Msg { Found { sets: Vec<Set>, skipped: Skipped, stopped: bool }, Removed { scan: usize, report: Option<Report> } }

impl State {
    pub(crate) fn relist(&mut self) {
        self.lines.clear();
        for (n, s) in self.sets.iter().enumerate() {
            self.lines.push((n, None));
            if s.open { self.lines.extend((0..s.ticks.len()).map(|c| (n, Some(c)))); }
        }
    }

    pub(crate) fn copy(&self, row: usize) -> Option<&Copy> {
        let &(n, c) = self.lines.get(row)?;
        self.sets.get(n)?.group.copies.get(c?)
    }

    /// The drive is read again: what was found is about the scan before. A deletion goes on, its result is waited for.
    pub(crate) fn reset(&mut self) {
        if let Phase::Finding(p) = &self.phase { p.stop.store(true, Relaxed); }
        if !matches!(self.phase, Phase::Deleting(_)) { self.phase = Phase::Idle; }
        self.job += 1;
        (self.said, self.tip) = Default::default();
        self.sets.clear();
        self.relist();
    }

    pub(crate) fn forget(&mut self, gone: &HashSet<u32>) {
        self.sets.retain_mut(|s| !s.group.copies.iter().any(|c| gone.contains(&c.id)) || s.forget(|id| gone.contains(&id)));
        self.relist();
    }

    pub(crate) fn wasted(&self) -> u64 { self.sets.iter().map(|s| s.group.wasted()).fold(0, u64::saturating_add) }

    /// Rules and ticks work on the finished list only: a deletion has its own copy of them.
    fn found(&self) -> bool { matches!(self.phase, Phase::Found) }
}

/// Stops the search or the deletion that runs. False: none does.
pub(crate) fn stop(a: &App) -> bool {
    match &a.dups.phase { Phase::Finding(p) | Phase::Deleting(p) => { p.stop.store(true, Relaxed); true } _ => false }
}

/// WM_CLOSE: a deletion is stopped between two files and the window closes then. False: nothing is in the way.
pub(crate) fn close_later(a: &mut App) -> bool {
    if !matches!(a.dups.phase, Phase::Deleting(_)) { return false; }
    a.dups.closing = true;
    stop(a)
}

fn post(hwnd: isize, job: usize, m: Msg) {
    let m = Box::into_raw(Box::new(m));
    if unsafe { PostMessageW(hwnd as HWND, WM_DUPS, job, m as isize) } == 0 { drop(unsafe { Box::from_raw(m) }); }
}

/// Searches the folder on the map.
fn start(hwnd: HWND) {
    let Some((sizes, p, job)) = APP.with_borrow_mut(|a| {
        if stop(a) { return None; }
        let t = a.tree.as_ref()?;
        let p = Arc::new(Progress::default());
        let sizes = t.alike(a.cur, a.drive, a.dups.least);
        a.dups.scope = path_of(&t.recs, a.cur, a.drive).0;
        a.dups.reset();
        (a.row, a.top) = (0, 0);
        a.dups.phase = Phase::Finding(p.clone());
        Some((sizes, p, a.dups.job))
    }) else { return };
    unsafe { SetTimer(hwnd, TIMER, 200, None) };
    let h = hwnd as isize;
    std::thread::spawn(move || {
        let f = same::find(sizes, &p);
        let places = protect::places();
        let sets = f.groups.into_iter().map(|g| {
            let locked = g.copies.iter().map(|c| protect::refusal(&c.path, &places).is_some() || trash::too_long(&c.path)).collect();
            Set::new(g, locked)
        }).collect();
        post(h, job, Msg::Found { sets, skipped: f.skipped, stopped: f.stopped });
    });
}

/// Asks about the ticked copies and deletes them.
fn delete(hwnd: HWND) {
    let Some((plans, p, job, scan, drive)) = APP.with_borrow_mut(|a| {
        if a.deleting || !a.dups.found() { return None; }
        let plans = plans(&a.dups.sets);
        if plans.is_empty() {
            a.dups.tip = Some((a.row, t!("Сначала отметьте лишние копии: пробелом, щелчком по квадрату или кнопками «Оставить…»", "Tick the extra copies first: with the space bar, a click on the box or the “Keep…” buttons", pt: "Primeiro marque as cópias extras: com a barra de espaço, um clique na caixa ou os botões “Manter…”", es: "Marca antes las copias de más: con la barra espaciadora, un clic en la casilla o los botones «Conservar…»", de: "Markieren Sie zuerst die überzähligen Kopien: mit der Leertaste, einem Klick auf das Kästchen oder den Schaltflächen „… behalten“", fr: "Cochez d’abord les copies en trop : avec la barre d’espace, un clic sur la case ou les boutons « Garder… »", tw: "請先勾選多餘的複本：按空白鍵、按一下方塊，或使用「保留…」按鈕", uk: "Спочатку позначте зайві копії: пробілом, клацанням по квадрату або кнопками «Залишити…»").into()));
            return None;
        }
        let p = Arc::new(Progress::default());
        a.deleting = true;
        a.dups.phase = Phase::Deleting(p.clone());
        Some((plans, p, a.dups.job, a.scan, a.drive))
    }) else { return };
    unsafe { SetTimer(hwnd, TIMER, 200, None) };
    let h = hwnd as isize;
    std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) } >= 0; // the shell's delete wants it
        let report = remove::delete(h, drive, &plans, &p);
        if com { unsafe { CoUninitialize() }; }
        post(h, job, Msg::Removed { scan, report });
    });
}

/// WM_DUPS: a thread is done.
pub(crate) fn done(hwnd: HWND, job: usize, m: Msg) {
    let again = APP.with_borrow_mut(|a| {
        match m {
            Msg::Found { sets, skipped, stopped } if job == a.dups.job => {
                (a.dups.sets, a.dups.phase, a.dups.said) = (sets, Phase::Found, draw::skipped(&skipped, stopped));
                // what was deleted on the map since is gone, or has another path in the Recycle Bin
                let old = |c: &Copy| a.tree.as_ref().is_none_or(|t| path_of(&t.recs, c.id, a.drive).0 != c.path);
                let gone: HashSet<u32> = a.dups.sets.iter().flat_map(|s| &s.group.copies).filter(|c| old(c)).map(|c| c.id).collect();
                a.dups.forget(&gone);
                (a.row, a.top) = if a.view == View::Dups { (0, 0) } else { (a.row, a.top) };
                None
            }
            Msg::Found { .. } => None,
            Msg::Removed { scan, report } => {
                a.deleting = false;
                a.dups.phase = if job == a.dups.job { Phase::Found } else { Phase::Idle };
                let r = report?;
                (a.dups.said, a.dups.tip) = (draw::removed(&r), None);
                if a.scan != scan { return Some(a.drive); } // that scan may have seen the files still
                a.deleted(r.gone);
                None
            }
        }
    });
    if let Some(drive) = again { rescan(hwnd, drive); }
    if APP.with_borrow(|a| a.dups.closing && !a.deleting) { unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) }; }
}

/// WM_TIMER: false when there is no progress to show any more.
pub(crate) fn busy(a: &App) -> bool { matches!(a.dups.phase, Phase::Finding(_) | Phase::Deleting(_)) }

pub(crate) fn tick_timer(hwnd: HWND, id: usize) {
    if id == TIMER && !APP.with_borrow(busy) { unsafe { KillTimer(hwnd, TIMER) }; }
}

/// The space bar or a click on the box.
pub(crate) fn tick(a: &mut App) {
    if !a.dups.found() { return; }
    match a.dups.lines.get(a.row).copied() {
        Some((n, Some(c))) => {
            let s = &mut a.dups.sets[n];
            let why = if s.tick(c) { None } else if s.locked[c] { Some(remove::Why::Refused.text()) } else {
                Some(t!("Одна копия всегда остаётся. Чтобы удалить эту, снимите отметку с другой.", "One copy always stays. To delete this one, untick another one.", pt: "Uma cópia sempre fica. Para excluir esta, desmarque outra.", es: "Siempre se queda una copia. Para eliminar esta, desmarca otra.", de: "Eine Kopie bleibt immer. Um diese zu löschen, heben Sie die Markierung einer anderen auf.", fr: "Une copie reste toujours. Pour supprimer celle-ci, décochez-en une autre.", tw: "一定會保留一份複本。若要刪除這份，請取消勾選另一份。", uk: "Одна копія завжди залишається. Щоб видалити цю, зніміть позначку з іншої."))
            };
            a.dups.tip = why.map(|w| (a.row, w.into()));
        }
        Some((n, None)) => flip(a, n),
        None => {}
    }
}

fn flip(a: &mut App, n: usize) {
    a.dups.sets[n].open ^= true;
    a.dups.relist();
}

/// The left and right arrows: close and open a group. From a copy, left goes to its group.
pub(crate) fn fold(a: &mut App, open: bool, h: i32) {
    match a.dups.lines.get(a.row).copied() {
        Some((n, None)) => if a.dups.sets[n].open != open { flip(a, n); },
        Some((_, Some(c))) if !open => a.go(-(c as i64) - 1, h),
        _ => {}
    }
}

/// Enter or a click on a row. Returns the file to show in its folder.
pub(crate) fn activate(hwnd: HWND) -> Option<String> {
    if APP.with_borrow(|a| matches!(a.dups.phase, Phase::Idle)) {
        start(hwnd);
        return None;
    }
    APP.with_borrow_mut(|a| {
        if let Some(&(n, None)) = a.dups.lines.get(a.row) { flip(a, n); }
        a.dups.copy(a.row).map(|c| c.path.clone())
    })
}

pub(crate) fn run(hwnd: HWND, cmd: Cmd) {
    match cmd {
        Cmd::Find => start(hwnd),
        Cmd::Stop => { APP.with_borrow(stop); }
        Cmd::Delete => delete(hwnd),
        _ => APP.with_borrow_mut(|a| change(a, cmd)),
    }
}

fn change(a: &mut App, cmd: Cmd) {
    if busy(a) { return; }
    let here = a.dups.copy(a.row).and_then(|c| Some(c.path.rsplit_once('\\')?.0.to_string()));
    let d = &mut a.dups;
    match cmd {
        Cmd::Least(n) => (d.least, d.phase) = (n, Phase::Idle),
        Cmd::Again => d.phase = Phase::Idle,
        Cmd::KeepNewest => d.sets.iter_mut().for_each(Set::keep_newest),
        Cmd::KeepOldest => d.sets.iter_mut().for_each(Set::keep_oldest),
        Cmd::KeepHere => if let Some(dir) = here { d.sets.iter_mut().for_each(|s| s.keep_in(&dir)); },
        Cmd::Clear => d.sets.iter_mut().for_each(Set::clear),
        Cmd::OpenAll | Cmd::CloseAll => d.sets.iter_mut().for_each(|s| s.open = cmd == Cmd::OpenAll),
        _ => return,
    }
    a.dups.tip = None;
    if matches!(a.dups.phase, Phase::Idle) { a.dups.reset(); }
    a.dups.relist();
    a.row = a.row.min(a.rows().saturating_sub(1));
}

#[cfg(test)]
mod tests;
