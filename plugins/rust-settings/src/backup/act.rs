//! What the rows of "Settings backup" do. One job at a time runs in a thread; a second click while it runs does nothing.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use winrust_common::backup::{self as bk, EXT, Roots, Row as Setting, Topic};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Do {
    /// Personal content into the next file, or not.
    Personal,
    Save,
    Open,
    /// The file in Notepad.
    View,
    Tick(&'static str),
    /// All plain settings of the preview.
    All,
    Restore,
    Cancel,
    Undo,
}

static BUSY: AtomicBool = AtomicBool::new(false);
/// The language or the style changed: the texts of every page are read again.
static STALE: AtomicBool = AtomicBool::new(false);

/// Runs `job` unless another one is at work. What it returns stays on the page.
fn work(job: impl FnOnce(&Roots) -> Option<(bool, Vec<String>)> + Send + 'static) {
    /// Also when the job panics: the page must not stay dead.
    struct Free;
    impl Drop for Free {
        fn drop(&mut self) {
            BUSY.store(false, Relaxed);
            ping();
        }
    }
    if BUSY.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let _free = Free;
        let said = match Roots::here() {
            Some(roots) => {
                let said = job(&roots);
                let undo = bk::last_undo(&roots);
                state().undo = undo;
                said
            }
            None => Some((false, vec!["%APPDATA%?".into()])),
        };
        if said.is_some() {
            state().said = said;
        }
    });
}

/// Looks whether there is a restore to take back.
pub(crate) fn refresh() {
    work(|_| None);
}

/// Before the rows are read in the window's thread: the texts of all pages, once after they changed.
pub(crate) fn rebuild() {
    if STALE.swap(false, Relaxed) {
        let fresh = pages();
        APP.with_borrow_mut(|a| a.pages = fresh);
    }
}

unsafe fn ask(hwnd: HWND, text: &str, icon: u32) -> bool {
    unsafe { MessageBoxW(hwnd, wide(text).as_ptr(), wide(title()).as_ptr(), MB_YESNO | icon | MB_DEFBUTTON2) == IDYES }
}

/// A click on a row of the page. `label`: the row's, for the second click.
pub(crate) unsafe fn run(hwnd: HWND, label: &str, what: Do) {
    if BUSY.load(Relaxed) {
        return;
    }
    unsafe {
        if what == Do::Undo {
            let ready = state().undo.clone();
            if let Some(u) = ready.filter(|_| once_more(label)) {
                take_back(hwnd, u);
            }
            return;
        }
        APP.with_borrow_mut(|a| a.armed = None);
        match what {
            Do::Personal => {
                let mut s = state();
                s.personal = !s.personal;
            }
            Do::Save => {
                let name = format!("WinRust settings {}.{EXT}", bk::today());
                if let Some(file) = sys::pick_save(hwnd, &filter(), &name, EXT) {
                    save(file.into());
                }
            }
            Do::Open => {
                if let Some(file) = sys::pick_file(hwnd, &filter()) {
                    open(file.into());
                }
            }
            Do::View => {
                let path = state().preview.as_ref().map(|p| p.path.to_string_lossy().into_owned());
                if let Some(path) = path {
                    let notepad = winrust_common::launch::system_program("notepad.exe");
                    std::thread::spawn(move || winrust_common::launch::executable_args(std::path::Path::new(&notepad), &[&path]));
                }
            }
            Do::Tick(id) => tick(hwnd, id),
            Do::All => {
                if let Some(p) = &mut state().preview {
                    all(p);
                }
            }
            Do::Cancel => {
                let mut s = state();
                (s.preview, s.said) = (None, None);
            }
            Do::Restore => restore(hwnd),
            Do::Undo => {}
        }
    }
}

/// Ticks all plain settings, or none when all are.
pub(super) fn all(p: &mut Preview) {
    let ids: Vec<&'static str> = p.part(Part::Settings).map(|o| o.topic.id).collect();
    if ids.iter().all(|id| p.ticked.contains(id)) {
        p.ticked.retain(|id| !ids.contains(id));
    } else {
        p.ticked.extend(ids);
    }
}

/// Everything a topic names, in boxes that fit on the screen: none may hide behind "and 200 more".
pub(super) fn boxes(added: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut room = 0;
    for l in added {
        let need = l.chars().count() + 60; // a short line takes one too
        if room < need || out.is_empty() {
            out.push(String::new());
            room = 1500;
        }
        room = room.saturating_sub(need);
        if let Some(b) = out.last_mut() {
            *b += &format!("• {}\n", l.trim());
        }
    }
    out
}

unsafe fn tick(hwnd: HWND, id: &'static str) {
    let names = {
        let mut s = state();
        let Some(p) = &mut s.preview else { return };
        let Some(o) = p.offers.iter().find(|o| o.topic.id == id) else { return };
        if p.ticked.remove(id) {
            return;
        }
        if o.topic.class.runs() { (o.topic.name(), o.added()) } else { ("", vec![]) }
    };
    // the lock is free here: the window paints while a box is up
    let boxes = boxes(&names.1);
    for (i, b) in boxes.iter().enumerate() {
        let page = if boxes.len() > 1 { format!(" ({}/{})", i + 1, boxes.len()) } else { String::new() };
        if !unsafe { ask(hwnd, &format!("{}{page}\n\n{b}\n{}", names.0, trust_ask()), MB_ICONWARNING) } {
            return;
        }
    }
    if let Some(p) = &mut state().preview {
        p.ticked.insert(id);
    }
}

fn save(file: PathBuf) {
    let personal = state().personal;
    let about = vec![file_note().to_string()];
    work(move |roots| {
        let saved = bk::collect(roots, personal, &about);
        if let Err(e) = winrust_common::style::write_atomic_bytes(&file, saved.text.as_bytes()) {
            return Some((false, vec![format!("{}: {e}", not_saved())]));
        }
        let mut said = vec![saved_text(saved.count, &file.to_string_lossy())];
        if !saved.left_out.is_empty() {
            said.push(format!("{}: {}", odd_text(), saved.left_out.join(", ")));
        }
        Some((true, said))
    });
}

fn open(path: PathBuf) {
    work(move |roots| {
        let refused = match bk::read_file(&path) {
            Err(e) => e.to_string(),
            Ok(Err(why)) => refused_text(&why).to_string(),
            Ok(Ok(file)) => {
                let offers = bk::offers(roots, &file);
                let mut s = state();
                (s.preview, s.said) = (Some(Preview::new(path, file, offers)), None);
                return None;
            }
        };
        let mut s = state();
        s.preview = None;
        drop(s);
        Some((false, vec![format!("{}: {refused}", not_opened())]))
    });
}

/// The running Task Manager writes its settings again when it closes.
unsafe fn tasks_open(hwnd: HWND, changes: bool) -> bool {
    let open = changes && !winrust_common::proc::pids("rtaskmgr-win32.exe").is_empty();
    if open {
        unsafe { MessageBoxW(hwnd, wide(close_tasks()).as_ptr(), wide(title()).as_ptr(), MB_OK | MB_ICONINFORMATION) };
    }
    open
}

unsafe fn restore(hwnd: HWND) {
    let (topics, changes) = {
        let s = state();
        let Some(p) = &s.preview else { return };
        let ticked: Vec<&Offer> = p.offers.iter().filter(|o| p.ticked.contains(o.topic.id)).collect();
        let changes: Vec<(&'static Setting, Option<String>)> = ticked.iter().flat_map(|o| &o.changes).map(|c| (c.row, c.then.clone())).collect();
        (ticked.iter().map(|o| o.topic).collect::<Vec<&'static Topic>>(), changes)
    };
    unsafe {
        if topics.is_empty() {
            note(tick_first().into());
            return;
        }
        if tasks_open(hwnd, topics.iter().any(|t| t.id == "tasks")) || !ask(hwnd, &sure_text(topics.len()), MB_ICONQUESTION) {
            return;
        }
    }
    work(move |roots| {
        if let Err(e) = bk::restore(roots, &changes) {
            return Some(failed(e));
        }
        state().preview = None;
        let mut said = vec![restored_text(topics.len())];
        said.extend(after(|id| topics.iter().any(|t| t.id == id)));
        Some((true, said))
    });
}

unsafe fn take_back(hwnd: HWND, u: Undo) {
    if unsafe { tasks_open(hwnd, u.has("tasks")) } {
        return;
    }
    work(move |roots| {
        if let Err(e) = bk::undo(roots, &u) {
            return Some(failed(e));
        }
        state().preview = None; // it was compared with what is no longer there
        let mut said = vec![undone_text().to_string()];
        said.extend(after(|id| u.has(id)));
        Some((true, said))
    });
}

fn failed(e: bk::Failed) -> (bool, Vec<String>) {
    let head = if e.partly { partly_restored() } else { not_restored() };
    if e.partly {
        state().preview = None; // it was compared with what is no longer there
    }
    (false, vec![format!("{head}: {}", e.what)])
}

/// What follows a change of the topics `has` names, and what the user has to do for the rest, a line each.
fn after(has: impl Fn(&str) -> bool) -> Vec<String> {
    let mut said = vec![];
    if has("video-file") {
        said.extend(live::follow().err());
    }
    STALE.store(true, Relaxed);
    said.extend(texts::later(has).into_iter().map(str::to_string));
    said
}
