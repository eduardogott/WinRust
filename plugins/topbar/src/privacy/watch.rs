//! The worker behind the indicator: sleeps until Windows changes its notes on who uses the microphone and the camera,
//! or a program that uses them ends (a crash writes no note).

use super::store::{self, Entry, Owner, Proc};
use super::{PRIVACY_CHANGED, USE, Use};
use crate::*;
use winrust_common::reg;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::{
        Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW},
        Threading::{CreateEventW, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, ResetEvent, WaitForMultipleObjects, WaitForSingleObject},
    },
};

const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
const MAX_PROCS: usize = 48; // WaitForMultipleObjects takes 64 handles, the registry keys included

struct Watch {
    key: HKEY,
    event: HANDLE,
}

impl Watch {
    unsafe fn open(root: HKEY, path: &str) -> Option<Watch> {
        let mut key = null_mut();
        if RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return None;
        }
        let w = Watch { key, event: CreateEventW(null(), 1, 0, null()) };
        (!w.event.is_null() && w.arm()).then_some(w)
    }

    /// Asks for one more notice. False when the key is gone.
    unsafe fn arm(&self) -> bool {
        ResetEvent(self.event);
        RegNotifyChangeKeyValue(self.key, 1, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, self.event, 1) == 0
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.key);
            if !self.event.is_null() {
                CloseHandle(self.event);
            }
        }
    }
}

/// The keys of both devices for the user and for services; the whole store where one of them does not exist yet.
unsafe fn watches() -> Vec<Watch> {
    let mut v = vec![];
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let two: Vec<Watch> = ["microphone", "webcam"].iter().filter_map(|d| Watch::open(root, &format!(r"{STORE}\{d}"))).collect();
        if two.len() == 2 { v.extend(two) } else { v.extend(Watch::open(root, STORE)) }
    }
    v
}

fn entries(device: &str) -> Vec<Entry> {
    let mut v = vec![];
    for root in ["HKCU", "HKLM"] {
        let base = format!(r"{root}\{STORE}\{device}");
        let mut add = |key: String, owner: Owner| {
            let values = reg::values(&key);
            let time = |name: &str| values.iter().find(|v| v.0.eq_ignore_ascii_case(name)).and_then(|v| Some(u64::from_le_bytes(v.2.get(..8)?.try_into().ok()?)));
            let start = time("LastUsedTimeStart");
            if store::in_use(start, time("LastUsedTimeStop")) {
                v.push(Entry { owner, start: start.unwrap_or(0) });
            }
        };
        for name in reg::subkeys(&base) {
            if name.eq_ignore_ascii_case("NonPackaged") {
                for exe in reg::subkeys(&format!(r"{base}\{name}")) {
                    add(format!(r"{base}\{name}\{exe}"), Owner::Exe(exe));
                }
            } else {
                add(format!(r"{base}\{name}"), Owner::Package(name));
            }
        }
    }
    v
}

/// The running processes with the file name of one of `keys`.
fn processes(keys: &[&str]) -> Vec<Proc> {
    if keys.is_empty() {
        return vec![];
    }
    let named = |exe: &str| keys.iter().any(|k| store::file_name(k).eq_ignore_ascii_case(exe));
    let of = |(pid, exe): (u32, String)| Proc { path: winrust_common::proc::exe_path(pid).unwrap_or_default(), pid, exe };
    winrust_common::proc::list().into_iter().filter(|(_, exe)| named(exe)).map(of).collect()
}

/// When Windows started, as a FILETIME.
unsafe fn boot() -> u64 {
    let mut now: FILETIME = zeroed();
    windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime(&mut now);
    ((now.dwHighDateTime as u64) << 32 | now.dwLowDateTime as u64).saturating_sub(now_ms() * 10_000)
}

/// Some process belongs to the package `family`.
unsafe fn package_runs(family: &str) -> bool {
    use windows_sys::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
    winrust_common::proc::list().into_iter().any(|(pid, _)| {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let (mut b, mut n) = ([0u16; 256], 256u32);
        let ok = GetPackageFamilyName(h, &mut n, b.as_mut_ptr()) == 0;
        CloseHandle(h);
        ok && String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]).eq_ignore_ascii_case(family)
    })
}

thread_local! { static APPS: RefCell<Option<Vec<(String, String)>>> = const { RefCell::new(None) }; } // the shell's app list, read for the first package

fn package_name(family: &str) -> String {
    let find = || APPS.with_borrow_mut(|a| store::package_name(family, a.get_or_insert_with(winrust_common::apps::apps_folder)));
    find().or_else(|| { APPS.set(None); find() }).unwrap_or_else(|| store::package_word(family)) // once more: just installed
}

/// The names of the programs that use `device`; their processes go into `pids`.
unsafe fn users(device: &str, pids: &mut Vec<u32>) -> Vec<String> {
    let found = entries(device);
    let keys: Vec<&str> = found.iter().filter_map(|e| if let Owner::Exe(k) = &e.owner { Some(k.as_str()) } else { None }).collect();
    let procs = processes(&keys);
    let mut names = vec![];
    for e in &found {
        match &e.owner {
            Owner::Exe(key) => {
                let mine = store::running(key, &procs);
                if let Some(first) = mine.first() {
                    let path = if first.path.is_empty() { store::path_of(key) } else { first.path.clone() };
                    names.push(mac::app_name(&path));
                    pids.extend(mine.iter().map(|p| p.pid));
                }
            }
            // Windows closes a Store app's note itself, but not when the power went
            Owner::Package(family) => {
                if e.start >= boot() || package_runs(family) {
                    names.push(package_name(family));
                }
            }
        }
    }
    store::tidy(names)
}

pub(super) unsafe fn run() {
    loop {
        let keys = watches();
        if keys.is_empty() {
            return; // Windows before 1903 keeps no such notes
        }
        follow(&keys);
        thread::sleep(std::time::Duration::from_secs(1)); // a key was deleted: look for the keys anew
    }
}

/// Publishes who uses the devices, again after every change, until one of the keys is gone.
unsafe fn follow(keys: &[Watch]) {
    loop {
        let (mut pids, mut blind) = (vec![], false); // blind: a program whose end is not told
        let now = Use { mic: users("microphone", &mut pids), cam: users("webcam", &mut pids) };
        if let Ok(mut u) = USE.lock() {
            if *u != now {
                *u = now;
                drop(u);
                PostMessageW(BAR.load(Relaxed) as HWND, PRIVACY_CHANGED, 0, 0);
            }
        }
        pids.sort_unstable();
        pids.dedup();
        pids.truncate(MAX_PROCS);
        let mut wait: Vec<HANDLE> = keys.iter().map(|k| k.event).collect();
        for &pid in &pids {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if h.is_null() { blind = true } else { wait.push(h) }
        }
        // only while a program that cannot be waited for uses a device is it looked for again now and then
        WaitForMultipleObjects(wait.len() as u32, wait.as_ptr(), 0, if blind { 5000 } else { INFINITE });
        wait[keys.len()..].iter().for_each(|&h| _ = CloseHandle(h));
        thread::sleep(std::time::Duration::from_millis(120)); // start, stop and the count are written one after another
        for k in keys {
            if WaitForSingleObject(k.event, 0) == 0 && !k.arm() {
                return;
            }
        }
    }
}
