//! The volume of each program on the default output (Core Audio's sessions), for the quick settings. Nothing is asked
//! for while the list is not on screen.

use super::*;
use std::sync::{Arc, mpsc::{Sender, channel}};

mod list;
mod work;

/// An icon the rows own; the last row that shows it destroys it.
pub(crate) struct Icon(isize);

impl Icon {
    pub(crate) fn handle(&self) -> HICON { self.0 as HICON }
}

impl Drop for Icon {
    fn drop(&mut self) {
        unsafe { DestroyIcon(self.handle()) };
    }
}

#[derive(Clone)]
pub(crate) struct Row {
    pub(crate) key: String, // the program; empty for the system sounds
    pub(crate) name: String,
    pub(crate) icon: Option<Arc<Icon>>,
    pub(crate) level: i32, // 0..100 of the master volume, as in Windows 11's settings
    pub(crate) muted: bool,
}

pub(crate) enum Ask {
    Open(i32), // the list is on screen now: follow the sessions; the size of its icons in pixels
    Close,
    Look,
    Level(String, i32),
    Mute(String, bool),
}

static ASK: Mutex<Option<Sender<Ask>>> = Mutex::new(None);
static ROWS: Mutex<Option<Vec<Row>>> = Mutex::new(None); // None until the first answer

/// The rows as last read; None while the first answer is on its way.
pub(crate) fn rows() -> Option<Vec<Row>> {
    ROWS.lock().ok()?.clone()
}

pub(crate) fn ask(what: Ask) {
    let Ok(mut tx) = ASK.lock() else { return };
    let what = match tx.as_ref().map(|tx| tx.send(what)) {
        Some(Ok(())) => return,
        Some(Err(e)) => e.0,
        None => return,
    };
    *tx = None; // the worker is gone: only a new list starts another
    drop(tx);
    if let Ask::Open(px) = what {
        open(px);
    }
}

/// Starts following the sessions.
pub(crate) fn open(px: i32) {
    if ASK.lock().is_ok_and(|a| a.is_some()) {
        return ask(Ask::Open(px));
    }
    let (tx, rx) = channel();
    let back = tx.clone();
    _ = tx.send(Ask::Open(px));
    if crate::shared::spawn(move || unsafe { work::run(rx, back) }) {
        if let Ok(mut a) = ASK.lock() {
            *a = Some(tx);
        }
    }
}
