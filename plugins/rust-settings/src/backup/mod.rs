//! The page "Settings backup": every setting of the WinRust programs into one file, and back out of one after a preview.
//! `winrust_common::backup` knows the settings and the file; here is what the user sees and ticks. A file may come from
//! anywhere: what names a program, a folder or an address is not ticked by itself, and ticking it shows the names. The disk
//! is read and written in a thread; the rows show what it found.
mod act;
mod texts;

use crate::*;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
};
pub(crate) use act::{Do, rebuild, refresh, run};
pub(crate) use texts::title;
use texts::*;
use winrust_common::backup::{Class, Loaded, Offer, Undo};

/// A file being looked at.
struct Preview {
    path: PathBuf,
    file: Loaded,
    offers: Vec<Offer>,
    /// Settings a restore leaves alone: what is there now could not be kept for undo.
    odd: Vec<&'static str>,
    ticked: BTreeSet<&'static str>,
}

impl Preview {
    fn new(path: PathBuf, file: Loaded, (offers, odd): (Vec<Offer>, Vec<&'static str>)) -> Preview {
        // "forget after N days" among the privacy choices makes programs delete history, which no undo brings back
        let ticked = offers.iter().filter(|o| o.topic.class == Class::Setting && o.topic.id != "privacy").map(|o| o.topic.id).collect();
        Preview { path, file, offers, odd, ticked }
    }

    fn part(&self, part: Part) -> impl Iterator<Item = &Offer> {
        self.offers.iter().filter(move |o| Part::of(o.topic.class) == part)
    }
}

/// The groups of the preview.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Part {
    Settings,
    Names,
    Personal,
}

impl Part {
    fn of(c: Class) -> Part {
        if c.personal() { Part::Personal } else if c.runs() { Part::Names } else { Part::Settings }
    }
}

struct State {
    /// The switch "personal content too" for the next file.
    personal: bool,
    preview: Option<Preview>,
    undo: Option<Undo>,
    /// What the last action did, a line each, and whether it worked. Longer than the bottom bar shows a message.
    said: Option<(bool, Vec<String>)>,
}

static STATE: Mutex<State> = Mutex::new(State { personal: false, preview: None, undo: None, said: None });

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn rows() -> Vec<Row> {
    build(&state())
}

fn line(s: impl Into<String>) -> Row {
    Row::Info(s.into(), String::new())
}

fn build(s: &State) -> Vec<Row> {
    let act = |label: &str, value: String, what: Do| Row::Item(label.into(), value, Cmd::Backup(what));
    let mut rows = vec![
        Row::Header(title().into()),
        line(intro()),
        Row::Check { title: personal_text().into(), sub: personal_about().into(), on: s.personal, what: Do::Personal },
        act(save_text(), String::new(), Do::Save),
        act(open_text(), String::new(), Do::Open),
    ];
    if let Some((ok, said)) = &s.said {
        for (i, text) in said.iter().enumerate() {
            rows.push(if i == 0 { Row::State(text.clone(), String::new(), if *ok { Tone::Good } else { Tone::Todo }) } else { line(text) });
        }
    }
    if let Some(p) = &s.preview {
        rows.extend(preview(p));
    }
    if let Some(u) = &s.undo {
        rows.push(Row::Header(undo_head().into()));
        rows.push(act(&undo_text(&u.date), String::new(), Do::Undo));
        rows.push(line(u.topics().join(" · ")));
    }
    rows.push(Row::Header(not_in_head().into()));
    rows.extend(not_in().into_iter().map(line));
    rows
}

fn preview(p: &Preview) -> Vec<Row> {
    let act = |label: &str, value: String, what: Do| Row::Item(label.into(), value, Cmd::Backup(what));
    let name = p.path.file_name().unwrap_or_default().to_string_lossy();
    let mut rows = vec![Row::Header(file_head(&name)), act(view_text(), p.file.date.clone(), Do::View)];
    for part in [Part::Settings, Part::Names, Part::Personal] {
        let offers: Vec<&Offer> = p.part(part).collect();
        if offers.is_empty() {
            continue;
        }
        rows.push(Row::Header(part_head(part).into()));
        rows.extend(part_about(part).map(line));
        if part == Part::Settings && offers.len() > 1 {
            let on = offers.iter().all(|o| p.ticked.contains(o.topic.id));
            rows.push(Row::Check { title: all_text().into(), sub: String::new(), on, what: Do::All });
        }
        rows.extend(offers.into_iter().map(|o| Row::Check {
            title: o.topic.name().into(),
            sub: if o.topic.class.runs() && !o.added().is_empty() { shown(&o.added()) } else { o.text() },
            on: p.ticked.contains(o.topic.id),
            what: Do::Tick(o.topic.id),
        }));
    }
    rows.push(Row::Header(restore_head().into()));
    if p.offers.is_empty() {
        rows.push(line(same_text()));
    }
    for (what, ids) in [(unknown_text(), &p.file.unknown.iter().map(String::as_str).collect::<Vec<_>>()), (bad_text(), &p.file.bad), (odd_text(), &p.odd)] {
        if !ids.is_empty() {
            rows.push(Row::Info(what.into(), ids.join(", ")));
        }
    }
    if !p.offers.is_empty() {
        rows.push(act(restore_text(), of_text(p.ticked.len(), p.offers.len()), Do::Restore));
    }
    rows.push(act(cancel_text(), String::new(), Do::Cancel));
    rows
}

/// The names a topic brings, in one line: the box that asks about them shows all of them whole.
fn shown(added: &[String]) -> String {
    added.iter().take(20).map(|l| l.trim()).collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests;
