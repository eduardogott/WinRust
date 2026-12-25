//! The second pane's folder: read on a worker, shown when its rows are there, read again when it changed. The same rules as
//! the first pane's (listing/reader.rs), for the pane's own rows.
use super::*;
use std::collections::{HashMap, HashSet};

static ERA: wm::Epoch = wm::Epoch::new(); // a newer question makes the older answer stale
static ICONS: wm::Epoch = wm::Epoch::new(); // the rows on screen whose icons are being read
static LOOKING: AtomicBool = AtomicBool::new(false); // one look at the folder's time at once

thread_local! {
    static RENAME: RefCell<Option<String>> = const { RefCell::new(None) }; // the new item to name once it is on screen
    static OPENING: Cell<Option<u32>> = const { Cell::new(None) }; // the user goes to another folder, whose rows are on their way
}

/// How the pane gets to a folder, for its trail.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Step { Visit, Back, Forward, Stay }

/// What a worker sends back in `WM_SPLIT`.
pub(crate) enum Answer { Rows(Read), Changed(u32), Icons(u32, Vec<(String, i32)>) }

pub(crate) struct Read { era: u32, dir: PathBuf, step: Step, pick: Vec<String>, sort: (usize, bool), seen: Option<SystemTime>, rows: Option<Vec<Row>> }

/// Drops what is under way: the pane is switched off.
pub(super) fn stop() { ERA.bump(); ICONS.bump(); }

/// Goes to `dir` and selects `pick` there (for "up": the folder just left).
pub(super) fn go(dir: PathBuf, step: Step, pick: Vec<String>) {
    let dir = normalize(dir);
    if sh::is_portable(&dir) { return crate::go(main_window(), dir); } // phones are read by the first pane only
    let era = ERA.bump();
    OPENING.set((step != Step::Stay).then_some(era));
    let order = with(|s| s.order).flatten();
    if this_pc(&dir) { // from the drive table, no disk
        return show(Read { era, dir, step, pick, sort: (0, true), seen: None, rows: Some(ui::drive_rows()) });
    }
    if let Some(a) = arc::slow(&dir) {
        with_mut(|s| s.note = arc::reading_label(&a));
        redraw();
    }
    let win = window() as isize;
    let _ = std::thread::Builder::new().spawn(move || {
        let (mut dir, mut seen, sort) = (dir.clone(), changed_at(&dir), order.unwrap_or_else(|| folders::for_dir(&dir).0));
        let mut rows = arc::while_live(&ERA, era, || pane_rows(&dir, sort));
        // the folder on screen is gone: its nearest parent that is still there. Not on a network, which may be back in a moment.
        while rows.is_none() && step == Step::Stay && !dir.as_os_str().to_string_lossy().starts_with(r"\\") {
            let Some(up) = up_target(&dir) else { break };
            dir = up;
            if this_pc(&dir) { break; } // the window has the drives
            (seen, rows) = (changed_at(&dir), pane_rows(&dir, sort));
        }
        let _ = wm::SPLIT.post(win, Answer::Rows(Read { era, dir, step, pick, sort, seen, rows }));
    });
}

/// Reads the folder on screen again, unless the user is about to leave it.
pub(super) fn again(pick: Vec<String>) {
    if !OPENING.get().is_some_and(|era| ERA.is_live(era)) { go(dir(), Step::Stay, pick); }
}

pub(super) fn rename_next(name: String) { RENAME.set(Some(name)); }

/// Back (`true`) or forward along the pane's own trail.
pub(super) fn trail(back: bool) {
    let to = with(|s| if back { s.hist.pos.checked_sub(1) } else { s.hist.pos.checked_add(1) }.and_then(|i| s.hist.v.get(i).cloned())).flatten();
    if let Some(d) = to { go(d, if back { Step::Back } else { Step::Forward }, Vec::new()); }
}

pub(super) fn up() {
    let here = dir();
    let Some(to) = up_target(&here) else { return };
    let from = if this_pc(&to) { here.to_string_lossy().into_owned() } else { here.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() };
    go(to, Step::Visit, vec![from]);
}

/// Another order: the column `col`, or the other way round when it was that one.
pub(super) fn sort_by(col: usize) {
    if this_pc(&dir()) { return; } // drives stay in the order of their letters
    let keep = list::selected_names();
    let Some(read) = with_mut(|s| {
        s.sort = (col, if s.sort.0 == col { !s.sort.1 } else { true });
        s.order = Some(s.sort);
        let mut rows = s.rows.clone();
        sort_rows(&mut rows, s.sort.0, s.sort.1, None);
        Read { era: 0, dir: s.dir.clone(), step: Step::Stay, pick: Vec::new(), sort: s.sort, seen: s.seen, rows: Some(rows) }
    }) else { return };
    place(read, true, &keep);
}

/// The rows must not be replaced under a drag or an open menu.
fn busy() -> bool {
    unsafe { !GetCapture().is_null() || IsWindowVisible(FindWindowW(w("#32768").as_ptr(), ptr::null())) != 0 }
}

/// Asks whether the folder's time moved, as the first pane does for local folders.
pub(super) fn poll() {
    let Some((win, dir, seen)) = with(|s| (s.win as isize, s.dir.clone(), s.seen)) else { return };
    if this_pc(&dir) || arc::split(&dir).is_some() || dir.to_string_lossy().starts_with(r"\\") || jobs::busy() || RENAMING.load(Relaxed) || busy() { return; }
    let root: PathBuf = dir.components().take(2).collect();
    if unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(w(&root.to_string_lossy()).as_ptr()) } == 4 { return; } // DRIVE_REMOTE
    if LOOKING.swap(true, Relaxed) { return; }
    let era = ERA.current();
    let started = std::thread::Builder::new().spawn(move || {
        if changed_at(&dir) != seen { let _ = wm::SPLIT.post(win, Answer::Changed(era)); }
        LOOKING.store(false, Relaxed);
    });
    if started.is_err() { LOOKING.store(false, Relaxed); }
}

pub(super) fn answered(a: Answer) {
    match a {
        Answer::Rows(r) if ERA.is_live(r.era) => show(r),
        Answer::Changed(era) if ERA.is_live(era) => again(Vec::new()),
        Answer::Icons(era, icons) if ICONS.is_live(era) => icons_read(icons),
        _ => {}
    }
}

fn show(mut r: Read) {
    OPENING.set(None);
    if this_pc(&r.dir) && r.rows.is_none() { r.rows = Some(ui::drive_rows()); }
    let here = dir();
    let same = r.dir == here;
    let Some(rows) = &r.rows else { // the old folder stays, with the reason below it
        let note = tf!("Не удалось открыть «{}»", "Couldn't open \u{201C}{}\u{201D}", ja: "「{}」を開けませんでした", pt: "Não foi possível abrir \u{201C}{}\u{201D}", zh: "无法打开“{}”", es: "No se pudo abrir \u{201C}{}\u{201D}", de: "„{}“ konnte nicht geöffnet werden", fr: "Impossible d’ouvrir « {} »", tr: "\u{201C}{}\u{201D} açılamadı", tw: "無法開啟「{}」", uk: "Не вдалося відкрити «{}»", crumb(&r.dir));
        with_mut(|s| s.note = note);
        return redraw();
    };
    if same && r.step == Step::Stay && r.pick.is_empty() {
        if busy() { return; } // the next look finds the change again
        let unchanged = with_mut(|s| {
            let old: Vec<&Row> = s.rows.iter().collect();
            let same_rows = s.sort == r.sort && !rows_differ(&old, rows);
            if same_rows { s.seen = r.seen; }
            same_rows
        });
        if unchanged == Some(true) { return; }
    }
    let keep = if same && r.pick.is_empty() { list::selected_names() } else { std::mem::take(&mut r.pick) };
    place(r, same, &keep);
    if let Some(name) = RENAME.take().filter(|n| keep.contains(n)) { rename_one(main_window(), &name); }
}

/// Puts `rows` on screen and selects the ones named in `keep`; `same`: the folder is the one shown.
fn place(r: Read, same: bool, keep: &[String]) {
    let Some(rows) = r.rows else { return };
    with_mut(|s| {
        // a reload shows the icons it had until they are read again
        let had: HashMap<String, i32> = if same { s.rows.drain(..).filter(|r| r.icon >= 0).map(|r| (r.name, r.icon)).collect() } else { HashMap::new() };
        s.rows = rows;
        for row in s.rows.iter_mut().filter(|r| r.icon < 0) { if let Some(&i) = had.get(&row.name) { row.icon = i; } }
        match r.step {
            Step::Back => s.hist.pos = s.hist.pos.saturating_sub(1),
            Step::Forward => s.hist.pos = (s.hist.pos + 1).min(s.hist.v.len().saturating_sub(1)),
            Step::Visit | Step::Stay => s.hist.visit(r.dir.clone()),
        }
        (s.dir, s.sort, s.seen) = (r.dir, r.sort, r.seen);
        s.note.clear();
    });
    list::fill(same, keep);
    read_icons();
}

/// The icons only the disk can tell, read one after another; the rows show the general ones until then.
fn read_icons() {
    let era = ICONS.bump();
    let Some((win, dir, wanted)) = with(|s| (s.win as isize, s.dir.clone(), s.rows.iter().filter(|r| r.icon < 0 && needs_disk(&r.name, r.dir)).map(|r| (r.name.clone(), r.dir)).collect::<Vec<_>>())) else { return };
    if wanted.is_empty() { return; }
    let _ = std::thread::Builder::new().spawn(move || {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        for part in wanted.chunks(48) {
            if !ICONS.is_live(era) { break; } // another folder by now
            let icons = part.iter().map(|(name, is_dir)| (name.clone(), icon_of(&dir.join(name), *is_dir))).collect();
            if wm::SPLIT.post(win, Answer::Icons(era, icons)).is_err() { break; }
        }
        if com { unsafe { CoUninitialize() }; }
    });
}

fn icons_read(icons: Vec<(String, i32)>) {
    let icons: HashMap<String, i32> = icons.into_iter().collect();
    with_mut(|s| for r in s.rows.iter_mut().filter(|r| r.icon < 0) { if let Some(&i) = icons.get(&r.name) { r.icon = i; } });
    unsafe { InvalidateRect(list_window(), ptr::null(), 0) };
}

/// The rows of `rows` named in `names`, in their order.
pub(super) fn named(rows: &[Row], names: &[String]) -> Vec<usize> {
    let names: HashSet<&str> = names.iter().map(String::as_str).collect();
    rows.iter().enumerate().filter(|(_, r)| names.contains(r.name.as_str())).map(|(i, _)| i).collect()
}

/// The last part of a path, for a short text.
pub(super) fn crumb(dir: &Path) -> String { ui::crumbs_of(dir).pop().map_or_else(|| dir.to_string_lossy().into_owned(), |c| c.0) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_found_by_name_in_the_order_shown() {
        let row = |name: &str| Row { name: name.into(), dir: false, size: 0, time: 0, icon: -1, thumb: -2, hdr: false, grp: 0 };
        let rows = [row("b"), row("a"), row("c")];
        let names = ["c", "gone", "b"].map(String::from);
        assert_eq!(named(&rows, &names), [0, 2]);
        assert!(named(&rows, &[]).is_empty());
    }

    #[test]
    fn a_short_text_names_the_last_part() {
        assert_eq!(crumb(Path::new(r"C:\Users\me")), "me");
        assert_eq!(crumb(Path::new(r"C:\")), "C:");
        assert_eq!(crumb(Path::new(THIS_PC)), "Этот компьютер");
    }
}
