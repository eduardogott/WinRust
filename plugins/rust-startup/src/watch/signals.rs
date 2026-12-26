//! Waiting for a change in the places of autostart without looking at them again and again.
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0},
    Storage::FileSystem::{FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification},
    System::{
        Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW},
        Threading::{CreateEventW, INFINITE, WaitForMultipleObjects},
    },
};
use winrust_common::startup::{RUN_KEY, RUN32_KEY, Scope};
use winrust_gui::gui::w;

const NAMES: u32 = REG_NOTIFY_CHANGE_NAME;
const VALUES: u32 = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET;

struct Key {
    root: HKEY,
    path: String,
    below: bool,
    what: u32,
    key: HKEY,
    event: HANDLE,
}

impl Key {
    fn new(root: HKEY, path: &str, below: bool, what: u32) -> Option<Key> {
        let event = unsafe { CreateEventW(null(), 0, 0, null()) };
        let mut k = Key { root, path: path.into(), below, what, key: std::ptr::null_mut(), event };
        (!event.is_null() && k.arm()).then_some(k)
    }

    /// Asks for the next change; the key is opened again when it was deleted meanwhile.
    fn arm(&mut self) -> bool {
        unsafe {
            if !self.key.is_null() && RegNotifyChangeKeyValue(self.key, self.below as i32, self.what, self.event, 1) == 0 {
                return true;
            }
            self.close_key();
            RegOpenKeyExW(self.root, w(&self.path).as_ptr(), 0, KEY_NOTIFY, &mut self.key) == 0 && RegNotifyChangeKeyValue(self.key, self.below as i32, self.what, self.event, 1) == 0
        }
    }

    fn close_key(&mut self) {
        if !self.key.is_null() {
            unsafe { RegCloseKey(self.key) };
            self.key = std::ptr::null_mut();
        }
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        self.close_key();
        if !self.event.is_null() {
            unsafe { CloseHandle(self.event) };
        }
    }
}

struct Folder(HANDLE);

impl Drop for Folder {
    fn drop(&mut self) {
        unsafe { FindCloseChangeNotification(self.0) };
    }
}

enum Source {
    Key(Key),
    Folder(Folder),
}

impl Source {
    fn handle(&self) -> HANDLE {
        match self {
            Source::Key(k) => k.event,
            Source::Folder(f) => f.0,
        }
    }

    fn arm(&mut self) -> bool {
        match self {
            Source::Key(k) => k.arm(),
            Source::Folder(f) => unsafe { FindNextChangeNotification(f.0) != 0 },
        }
    }
}

fn folder(path: &std::path::Path, below: bool, what: u32) -> Option<Source> {
    let h = unsafe { FindFirstChangeNotificationW(w(&path.to_string_lossy()).as_ptr(), below as i32, what) };
    (h != INVALID_HANDLE_VALUE && !h.is_null()).then(|| Source::Folder(Folder(h)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Woke {
    Stop,
    Change,
    Quiet,
}

pub struct Signals {
    stop: HANDLE,
    sources: Vec<Source>,
}

impl Signals {
    /// `stop` stays the caller's. A place that cannot be opened is left out.
    pub fn new(stop: HANDLE) -> Signals {
        const NT: &str = r"Software\Microsoft\Windows NT\CurrentVersion";
        const POLICIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies";
        let (user, machine) = (HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE);
        let keys = [
            (user, RUN_KEY.to_string(), false, VALUES),
            (machine, RUN_KEY.to_string(), false, VALUES),
            (machine, RUN32_KEY.to_string(), false, VALUES),
            (user, POLICIES.to_string(), true, VALUES),
            (machine, POLICIES.to_string(), true, VALUES),
            (user, format!(r"{NT}\Winlogon"), false, VALUES),
            (machine, format!(r"{NT}\Winlogon"), false, VALUES),
            (machine, format!(r"{NT}\Windows"), false, VALUES),
            (machine, format!(r"{NT}\Image File Execution Options"), true, VALUES),
            // only new and deleted ones: running services write below their own keys all the time
            (machine, r"SYSTEM\CurrentControlSet\Services".to_string(), false, NAMES),
            (user, r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages".to_string(), false, NAMES),
        ];
        let mut sources: Vec<Source> = keys.into_iter().filter_map(|(r, p, below, what)| Key::new(r, &p, below, what)).map(Source::Key).collect();
        // the names of all tasks; the folder with their files is for administrators only
        let tasks = Key::new(machine, &format!(r"{NT}\Schedule\TaskCache\Tree"), true, VALUES).map(Source::Key);
        let files = || folder(std::path::Path::new(&winrust_common::launch::system_program("Tasks.")).parent()?.join("Tasks").as_path(), true, FILE_NOTIFY_CHANGE_FILE_NAME);
        sources.extend(tasks.or_else(files));
        for scope in [Scope::HkcuStartupFolder, Scope::HklmStartupFolder] {
            sources.extend(scope.folder_path().and_then(|p| folder(&p, false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE)));
        }
        Signals { stop, sources }
    }

    /// Sleeps until something changes, for at most `ms`.
    pub fn wait(&mut self, ms: u32) -> Woke {
        let handles: Vec<HANDLE> = [self.stop].into_iter().chain(self.sources.iter().map(Source::handle)).collect();
        let woke = unsafe { WaitForMultipleObjects(handles.len() as u32, handles.as_ptr(), 0, ms) }.wrapping_sub(WAIT_OBJECT_0) as usize;
        match woke {
            0 => Woke::Stop,
            i if i < handles.len() => {
                // asked for the next change before anybody looks at this one, so none is missed in between
                if !self.sources[i - 1].arm() {
                    self.sources.remove(i - 1); // else its handle could wake us without end
                }
                Woke::Change
            }
            _ => Woke::Quiet,
        }
    }

    pub fn wait_for_change(&mut self) -> Woke {
        self.wait(INFINITE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::SetEvent;

    #[test]
    fn a_new_run_value_wakes_and_quiet_stays_quiet() {
        let stop = unsafe { CreateEventW(null(), 0, 0, null()) };
        let mut s = Signals::new(stop);
        let (key, name) = (format!(r"HKCU\{RUN_KEY}"), "winrust-signal-test");
        while s.wait(300) == Woke::Change {} // other tests write there too
        assert!(winrust_common::reg::set_text(&key, name, "x"));
        assert_eq!(s.wait(5000), Woke::Change);
        winrust_common::reg::delete_value(&key, name);
        assert_eq!(s.wait(5000), Woke::Change, "armed again");
        unsafe { SetEvent(stop) };
        assert!((0..50).any(|_| s.wait(1000) == Woke::Stop));
        drop(s);
        unsafe { CloseHandle(stop) };
    }
}
