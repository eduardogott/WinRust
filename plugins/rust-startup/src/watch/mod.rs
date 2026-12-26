//! `--watch`: a process without a window that sleeps until something is added to the startup list and then shows a note.
mod card;
mod card_paint;
mod setting;
mod signals;

use crate::{entry::{self, Entry, com::Apartment}, seen};
pub use setting::{RUN_NAME, on, set, sync};
use signals::{Signals, Woke};
use std::{ptr::null, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::{ERROR_ALREADY_EXISTS, GetLastError}, System::Threading::{CreateEventW, CreateMutexW}};
use winrust_common::{autostart::{Item, Source}, install::is_fullscreen_or_busy, quiet};
use winrust_gui::gui::w;

/// Sign-in is busy enough: the first look comes a little later.
const FIRST: u32 = 8000;
/// An installer writes several things: look when it has been quiet this long, but wait no longer than `PATIENCE`.
const SETTLE: u32 = 1500;
const PATIENCE: Duration = Duration::from_secs(15);

pub fn run() {
    unsafe {
        let one = CreateMutexW(null(), 1, w(setting::RUNNING).as_ptr());
        if one.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let stop = CreateEventW(null(), 0, 0, w(setting::STOP).as_ptr());
        if stop.is_null() {
            return;
        }
        let mut signals = Signals::new(stop);
        if signals.wait(FIRST) == Woke::Stop {
            return;
        }
        // the uninstaller, or somebody in Task Manager, may take the switch away without telling
        while on() {
            check();
            if signals.wait_for_change() == Woke::Stop || !settle(&mut signals) {
                return;
            }
        }
    }
}

/// false: asked to end.
fn settle(signals: &mut Signals) -> bool {
    let start = Instant::now();
    loop {
        match signals.wait(SETTLE) {
            Woke::Stop => return false,
            Woke::Change if start.elapsed() < PATIENCE => {}
            _ => return true,
        }
    }
}

fn check() {
    let _com = Apartment::new();
    let now: Vec<(Source, Option<Vec<Item>>)> = Source::ALL.into_iter().map(|s| (s, entry::items(s))).collect();
    let (news, _) = seen::update(&now, false);
    let found = |(source, name): (Source, String)| now.iter().find(|n| n.0 == source)?.1.as_ref()?.iter().find(|i| i.name == name).cloned();
    let entries: Vec<Entry> = news.into_iter().filter_map(found).map(entry::describe).collect();
    // nothing over a game or a presentation: the window marks them as new all the same
    if !entries.is_empty() && !quiet::on() && !is_fullscreen_or_busy() {
        std::thread::spawn(move || card::show(entries));
    }
}
