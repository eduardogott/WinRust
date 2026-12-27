//! Opening and saving. A page of a notebook saves itself; a file is saved when the person says so.
use crate::{book, rescue, state::*, texts};
use notes_core::doc::Doc;
use notes_core::store::{self, Loaded, Stored, Trouble};
use std::path::{Path, PathBuf};
use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar};
use winrust_gui::gui::*;

/// Timers of the main window.
pub const SAVE: usize = 1;
pub const LOOK: usize = 2;

const KINDS: &str = "Markdown (*.md)|*.md;*.markdown;*.txt|*.*|*.*|";

/// The text was changed: a second after the last change it is saved, or a copy for bad times is.
pub fn soon() {
    unsafe { SetTimer(main_h(), SAVE, 1000, None) };
}

pub fn tick() {
    unsafe { KillTimer(main_h(), SAVE) };
    if with(|a| a.book) == Some(true) {
        store();
        // a new page is called what its first line says, once that line is done
        if with(|a| a.doc.line_of(a.doc.caret) > 0) == Some(true) { book::name_itself() }
    } else {
        rescue::write();
    }
}

fn why(t: &Trouble) -> String {
    match t {
        Trouble::System(e) if e.kind() == std::io::ErrorKind::NotFound => texts::no_file().into(),
        Trouble::System(e) => format!("{}: {e}", texts::failed()),
        Trouble::TooLarge => texts::too_large().into(),
        Trouble::Letters(_) | Trouble::NotText => texts::not_text().into(),
        Trouble::Changed => texts::changed_there().into(),
    }
}

fn read(p: &Path) -> Result<Loaded, Trouble> {
    match store::load(p) {
        // this PC's old code page, as Notepad reads it; it is saved as UTF-8
        Err(Trouble::Letters(b)) => {
            let text = unsafe {
                let n = MultiByteToWideChar(CP_ACP, 0, b.as_ptr(), b.len() as i32, std::ptr::null_mut(), 0);
                let mut u = vec![0u16; n.max(0) as usize];
                MultiByteToWideChar(CP_ACP, 0, b.as_ptr(), b.len() as i32, u.as_mut_ptr(), n);
                String::from_utf16_lossy(&u)
            };
            Ok(Loaded { stored: Stored::foreign(p, &b, &text), text })
        }
        r => r,
    }
}

/// Shows a page or a file in this window. What was open is saved or asked about before.
pub fn load(p: &Path) -> bool {
    match read(p) {
        Ok(l) => {
            let doc = Doc::new(&l.text);
            let path = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
            with(|a| a.show(doc, Some(path), l.stored));
            crate::finder::again();
            crate::outline::fill();
            fresh();
            true
        }
        Err(t) => {
            info(main_h(), &format!("{}\n\n{}", p.display(), why(&t)));
            false
        }
    }
}

pub fn another(args: &[&str]) {
    if let Ok(exe) = std::env::current_exe() { winrust_common::launch::executable_args(&exe, args); }
}

/// A file somebody chose: here, when nothing would be lost by that.
pub fn open(p: &Path) {
    let free = with(|a| !a.book && a.path.is_none() && a.doc.text().is_empty()) == Some(true);
    if free {
        if load(p) { rescue::offer(main_h()) }
    } else if with(|a| a.book && p.starts_with(&a.root)) == Some(true) {
        book::open(p, None);
    } else {
        another(&[&p.to_string_lossy()]);
    }
}

pub fn ask_open() {
    if let Some(p) = open_file(main_h(), KINDS) { open(&p) }
}

/// Writes the text to `p`. true: it is there.
fn write(p: &Path, over: bool) -> Result<(), Trouble> {
    let Some((text, stored, rev)) = with(|a| (a.doc.text().to_string(), a.stored.clone(), a.doc.rev())) else { return Ok(()) };
    let s = store::save(p, &text, &stored, over)?;
    with(|a| {
        a.stored = s;
        a.doc.is_saved(rev);
    });
    rescue::forget();
    Ok(())
}

/// The page of the notebook, without a question.
pub fn store() -> bool {
    let Some(p) = with(|a| (a.open && a.doc.changed()).then(|| a.path.clone()).flatten()).flatten() else { return true };
    match write(&p, false) {
        Ok(()) => {
            titles();
            true
        }
        Err(Trouble::Changed) => both(&p),
        Err(t) => {
            rescue::write();
            say(why(&t));
            false
        }
    }
}

/// The page was changed here and elsewhere: this text becomes a page beside it, and nothing is lost.
fn both(p: &Path) -> bool {
    let (Some(dir), Some(text)) = (p.parent(), with(|a| a.doc.text().to_string())) else { return false };
    let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let to = store::free(dir, &name, "md");
    if let Err(t) = store::save(&to, &text, &Stored::default(), false) {
        rescue::write();
        say(why(&t));
        return false;
    }
    let rev = with(|a| a.doc.rev()).unwrap_or(0);
    with(|a| {
        a.path = Some(to.clone());
        a.doc.is_saved(rev);
        a.stored = store::load(&to).map(|l| l.stored).unwrap_or_default();
    });
    book::again();
    say(texts::kept_both());
    true
}

pub fn save() -> bool {
    if with(|a| a.open) != Some(true) { return true }
    if with(|a| a.book) == Some(true) {
        let ok = store();
        if ok { say(texts::saved()) }
        return ok;
    }
    let Some(p) = with(|a| a.path.clone()).flatten() else { return save_as() };
    let r = match write(&p, false) {
        Err(Trouble::Changed) => match msg_box(main_h(), texts::changed_there(), MB_YESNOCANCEL | MB_ICONWARNING) {
            IDYES => write(&p, true),
            IDNO => {
                reread(&p);
                return false;
            }
            _ => return false,
        },
        r => r,
    };
    told(r)
}

fn told(r: Result<(), Trouble>) -> bool {
    match r {
        Ok(()) => {
            say(texts::saved());
            true
        }
        Err(t) => {
            rescue::write();
            info(main_h(), &why(&t));
            false
        }
    }
}

pub fn save_as() -> bool {
    let Some((name, text, stored, book)) = with(|a| {
        let first = a.path.as_ref().map(|p| p.to_string_lossy().into_owned());
        (first.unwrap_or_else(|| store::title_from(a.doc.text()).map_or(texts::untitled().into(), |t| store::safe(&t)) + ".md"), a.doc.text().to_string(), a.stored.clone(), a.book)
    }) else { return false };
    let Some(p) = save_file(main_h(), &name, KINDS) else { return false };
    if book {
        // a copy elsewhere: the page stays where it is
        return match store::save(&p, &text, &stored, true) {
            Ok(_) => told(Ok(())),
            Err(t) => told(Err(t)),
        };
    }
    let r = write(&p, true);
    if r.is_ok() {
        with(|a| {
            a.path = Some(p);
            a.view.base = a.base().map(Path::to_path_buf);
            a.view.pictures.forget();
            a.view.again();
        });
        fresh();
    }
    told(r)
}

pub fn export() {
    let Some((name, title, text)) = with(|a| {
        let p = a.path.clone().map(|p| p.with_extension("html").to_string_lossy().into_owned());
        (p.unwrap_or_else(|| format!("{}.html", texts::untitled())), store::title_from(a.doc.text()).unwrap_or_else(|| a.name()), a.doc.text().to_string())
    }) else { return };
    let Some(p) = save_file(main_h(), &name, "HTML (*.html)|*.html|") else { return };
    let r = winrust_common::style::write_atomic_bytes(&p, notes_core::html::page(&title, &text).as_bytes());
    told(r.map_err(Trouble::System));
}

fn reread(p: &Path) {
    let Ok(l) = read(p) else { return };
    with(|a| {
        a.doc.take(&l.text);
        a.stored = l.stored;
        a.view.follow(&a.doc);
    });
    crate::finder::again();
    crate::outline::fill();
    rescue::forget();
    say(texts::read_again());
    fresh();
}

/// Has another program changed the file? Nothing is done as long as there are changes here, too: saving asks then.
pub fn look() {
    let Some(p) = with(|a| (a.open && !a.doc.changed()).then(|| a.path.clone()).flatten()).flatten() else { return };
    if with(|a| a.stored.stale(&p)) == Some(true) { reread(&p) }
    if with(|a| a.view.pictures.look_again()) == Some(true) {
        with(|a| a.view.again());
        fresh();
    }
}

/// Before the text goes. false: it stays.
pub fn leave() -> bool {
    unsafe { KillTimer(main_h(), SAVE) };
    if with(|a| a.book) == Some(true) {
        let ok = store();
        if ok { book::name_itself() }
        // what could not be written lies in the copy; the window need not stay for that when the person says so
        return ok || confirm(main_h(), &format!("{}\n\n{}", with(|a| a.notice.clone()).unwrap_or_default(), crate::names::name(crate::names::EXIT).0));
    }
    if with(|a| a.doc.changed()) != Some(true) { return true }
    match msg_box(main_h(), texts::ask_save(), MB_YESNOCANCEL | MB_ICONQUESTION) {
        IDYES => save(),
        IDNO => {
            rescue::forget();
            true
        }
        _ => false,
    }
}

/// The folder of the page, for what lies beside it. A new file has none until it is saved.
pub fn beside() -> Option<PathBuf> {
    if with(|a| a.path.is_none()) == Some(true) && !(confirm(main_h(), texts::save_first()) && save_as()) { return None }
    with(|a| a.base().map(Path::to_path_buf)).flatten()
}
