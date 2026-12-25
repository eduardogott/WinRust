//! Reading the list on threads of its own: first the entries, then icons and versions, then signatures.
use crate::{entry::{self, Entry, com::Apartment, info::{self, Info}}, post, seen};
use std::{collections::HashSet, sync::atomic::{AtomicU32, Ordering::Relaxed}};
use winrust_common::autostart::{Item, Source};
use winrust_gui::gui::*;

/// wParam: the reading it belongs to. lParam: Box<Loaded>, Box<Vec<seen::Key>>, Box<(String, Info)>; DONE has none.
pub const LOADED: u32 = WM_APP + 1;
pub const FRESH: u32 = WM_APP + 2;
pub const ABOUT: u32 = WM_APP + 3;
pub const DONE: u32 = WM_APP + 4;

pub struct Loaded {
    pub entries: Vec<Entry>,
    /// Places that could not be read.
    pub unread: Vec<Source>,
}

/// The newest reading. An older one stops, and what it still sends is dropped.
static CURRENT: AtomicU32 = AtomicU32::new(0);

pub fn current(wp: WPARAM) -> bool {
    CURRENT.load(Relaxed) as usize == wp
}

pub fn start(h: HWND) {
    let (window, number) = (h as isize, CURRENT.fetch_add(1, Relaxed).wrapping_add(1));
    std::thread::spawn(move || {
        let _com = Apartment::new();
        read(window, number);
        post_plain(window, number);
    });
}

fn post_plain(window: isize, number: u32) {
    unsafe { PostMessageW(window as HWND, DONE, number as usize, 0) };
}

fn read(window: isize, number: u32) {
    let old = || !current(number as usize);
    let lists: Vec<(Source, Option<Vec<Item>>)> = Source::ALL.into_iter().map(|s| (s, entry::items(s))).collect();
    let entries: Vec<Entry> = lists.iter().flat_map(|(_, l)| l.iter().flatten().cloned()).map(entry::describe).collect();
    let unread = lists.iter().filter(|(_, l)| l.is_none()).map(|(s, _)| *s).collect();
    let mut known = HashSet::new();
    // what the window waits for first: services that may belong to Windows are not shown before their signature is known
    let mut files: Vec<(bool, String)> = entries.iter().filter_map(|e| Some((!e.inside_windows, e.file()?.to_string()))).filter(|f| known.insert(f.1.to_lowercase())).collect();
    files.sort_by_key(|f| !f.0);
    if old() {
        return;
    }
    post(window, LOADED, number as usize, Loaded { entries, unread });
    if !sees_more_than_the_watcher() {
        let fresh = seen::update(&lists, true).1;
        post(window, FRESH, number as usize, fresh);
    }
    let tell = |learn: fn(&str) -> Info| {
        for (_, f) in &files {
            if old() {
                return;
            }
            let about = learn(f);
            post(window, ABOUT, number as usize, (f.clone(), about));
        }
    };
    tell(info::about);
    tell(info::signed);
}

/// Started as administrator beside the user's ordinary rights: tasks are visible that the watcher never sees. Taken into the
/// remembered list, they would come and go and look new each time.
fn sees_more_than_the_watcher() -> bool {
    use windows_sys::Win32::{Security::{GetTokenInformation, TOKEN_QUERY, TokenElevationType, TokenElevationTypeFull}, System::Threading::{GetCurrentProcess, OpenProcessToken}};
    unsafe {
        let (mut token, mut kind, mut n) = (std::ptr::null_mut(), 0i32, 0u32);
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let ok = GetTokenInformation(token, TokenElevationType, (&mut kind as *mut i32).cast(), 4, &mut n) != 0;
        CloseHandle(token);
        ok && kind == TokenElevationTypeFull
    }
}
