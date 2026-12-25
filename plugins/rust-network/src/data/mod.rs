//! What the window shows, gathered on a thread of its own: connections by program, their speed, names, the firewall.
pub mod addr;
pub mod hosts;
pub mod model;
mod owners;
mod speed;
pub mod table;

pub use speed::stop as stop_speed;

use crate::firewall::{self, Firewall};
use model::{Hosts, Program};
use std::{
    collections::HashSet,
    sync::{
        Mutex, OnceLock,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::{
    Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW},
    WindowsAndMessaging::{PostMessageW, WM_APP},
};
use winrust_gui::gui::{HWND, w};

/// To the window: a new `take_snapshot`; new `take_icons`.
pub const WM_SNAPSHOT: u32 = WM_APP + 1;
pub const WM_ICONS: u32 = WM_APP + 2;

const EVERY: Duration = Duration::from_secs(2);
/// The DNS cache and the firewall rules change seldom and take longer to read: every so many looks.
const NAMES_EVERY: u32 = 3;
const FIREWALL_EVERY: u32 = 15;

#[derive(Default)]
pub struct Snapshot {
    pub programs: Vec<Program>,
    pub hosts: Hosts,
    pub firewall: Firewall,
    /// Whether the speed is known at all (administrator rights).
    pub speed: bool,
}

#[derive(PartialEq)]
pub enum Order {
    /// F5, or something changed: everything again, now.
    Refresh,
    /// Nothing is gathered while the window cannot be seen.
    Visible(bool),
}

static OUT: Mutex<Option<Snapshot>> = Mutex::new(None);
static ICONS: Mutex<Vec<(String, isize)>> = Mutex::new(Vec::new());
static ORDERS: OnceLock<Sender<Order>> = OnceLock::new();

pub fn take_snapshot() -> Option<Snapshot> {
    OUT.lock().unwrap().take()
}

/// (exe path, HICON); the icons belong to the caller now.
pub fn take_icons() -> Vec<(String, isize)> {
    std::mem::take(&mut ICONS.lock().unwrap())
}

pub fn order(o: Order) {
    if let Some(tx) = ORDERS.get() {
        let _ = tx.send(o);
    }
}

pub fn start(h: HWND) {
    let (tx, rx) = channel();
    if ORDERS.set(tx).is_ok() {
        let h = h as isize;
        std::thread::spawn(move || work(h as HWND, rx));
    }
}

fn work(h: HWND, orders: Receiver<Order>) {
    firewall::init_thread();
    let (mut owners, mut names, mut speed) = (owners::Owners::default(), hosts::Names::default(), speed::Speed::default());
    let mut wall = Firewall::default();
    let mut drawn: HashSet<String> = HashSet::new();
    let (mut visible, mut round, mut next) = (true, 0u32, Instant::now());
    loop {
        // many F5 in a row are one refresh
        let first = if visible { orders.recv_timeout(next.saturating_duration_since(Instant::now())) } else { orders.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        if first == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        for o in first.into_iter().chain(orders.try_iter()) {
            match o {
                Order::Refresh => (round, next) = (0, Instant::now()),
                Order::Visible(v) => {
                    if v && !visible {
                        next = Instant::now();
                    }
                    visible = v; // comes with every step of a resize too: that is no reason to look again
                }
            }
        }
        if !visible {
            speed.pause();
            continue;
        }
        if Instant::now() < next {
            continue;
        }
        let conns = table::connections();
        let owned = owners.of(conns.iter().map(|c| c.pid).collect());
        let rates = speed.read();
        let programs = model::group(&conns, &owned, rates.as_ref());
        if round % NAMES_EVERY == 0 {
            names.refresh();
        }
        if round % FIREWALL_EVERY == 0 {
            wall = firewall::read();
        }
        round = round.wrapping_add(1);
        let hosts = names.of(conns.iter().filter_map(|c| c.remote).map(|r| r.ip()));
        let paths: Vec<String> = programs.iter().filter_map(|p| p.path.clone()).chain(wall.blocks.iter().map(|b| b.path.clone())).collect();
        *OUT.lock().unwrap() = Some(Snapshot { programs, hosts, firewall: wall.clone(), speed: rates.is_some() });
        unsafe { PostMessageW(h, WM_SNAPSHOT, 0, 0) };
        next = Instant::now() + EVERY;
        load_icons(h, &paths, &mut drawn);
    }
}

/// The icons of the programs not seen before; after the list, because an exe on a slow disk takes its time.
fn load_icons(h: HWND, paths: &[String], drawn: &mut HashSet<String>) {
    for path in paths {
        if drawn.len() >= 2000 || !drawn.insert(path.to_lowercase()) {
            continue;
        }
        let mut i: SHFILEINFOW = unsafe { std::mem::zeroed() };
        let ok = unsafe { SHGetFileInfoW(w(path).as_ptr(), 0, &mut i, size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_SMALLICON) } != 0;
        if ok && !i.hIcon.is_null() {
            ICONS.lock().unwrap().push((path.to_lowercase(), i.hIcon as isize));
            unsafe { PostMessageW(h, WM_ICONS, 0, 0) };
        }
    }
}
