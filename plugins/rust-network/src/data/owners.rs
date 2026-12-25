//! Who owns a socket: exe name and path by pid, and the services inside a svchost.exe.
use super::model::Owner;
use std::{
    collections::{HashMap, HashSet},
    ptr::null,
};
use windows_sys::{
    Wdk::System::SystemInformation::NtQuerySystemInformation,
    Win32::{
        Foundation::UNICODE_STRING,
        Storage::FileSystem::QueryDosDeviceW,
        System::Services::*,
    },
};
use winrust_common::{proc, t};
use winrust_gui::gui::{from_w, w};

/// Keeps what is slow to ask from one refresh to the next.
#[derive(Default)]
pub struct Owners {
    services: HashMap<u32, String>,
    drives: Vec<(String, char)>,
}

impl Owners {
    /// The owners of `pids`.
    pub fn of(&mut self, pids: HashSet<u32>) -> HashMap<u32, Owner> {
        let mut names: Option<HashMap<u32, String>> = None;
        let mut hosts = vec![];
        let mut all: HashMap<u32, Owner> = HashMap::new();
        for pid in pids {
            let (name, path) = match pid {
                // what is left of a connection after its program closed it
                0 => (t!("Закрытые соединения", "Closed connections", pt: "Conexões fechadas", es: "Conexiones cerradas", de: "Geschlossene Verbindungen", fr: "Connexions fermées", tw: "已關閉的連線", uk: "Закриті з’єднання").to_string(), None),
                4 => ("System".to_string(), None),
                _ => match proc::exe_path(pid).or_else(|| self.image(pid)) {
                    Some(path) => (path.rsplit('\\').next().unwrap_or("").to_string(), Some(path)),
                    None => (names.get_or_insert_with(|| proc::list().into_iter().collect()).get(&pid).cloned().unwrap_or_default(), None),
                },
            };
            if name.eq_ignore_ascii_case("svchost.exe") {
                hosts.push(pid);
            }
            all.insert(pid, Owner { name, path, services: String::new() });
        }
        if hosts.iter().any(|pid| !self.services.contains_key(pid)) {
            self.services = services();
        }
        for pid in hosts {
            if let (Some(o), Some(s)) = (all.get_mut(&pid), self.services.get(&pid)) {
                o.services = s.clone();
            }
        }
        all
    }

    /// The exe of a process we may not open (a service, another user's program), as Task Manager finds it.
    fn image(&mut self, pid: u32) -> Option<String> {
        let nt = nt_image(pid)?;
        if let Some(path) = dos_path(&nt, &self.drives) {
            return Some(path);
        }
        self.drives = drives(); // the first time, or a drive that was not there before
        dos_path(&nt, &self.drives)
    }
}

#[repr(C)]
struct ProcessIdInformation {
    pid: usize,
    image: UNICODE_STRING,
}

/// `\Device\HarddiskVolume3\Windows\System32\svchost.exe`: SystemProcessIdInformation needs no rights on the process.
fn nt_image(pid: u32) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut i = ProcessIdInformation { pid: pid as usize, image: UNICODE_STRING { Length: 0, MaximumLength: (b.len() * 2) as u16, Buffer: b.as_mut_ptr() } };
    let status = unsafe { NtQuerySystemInformation(88, (&raw mut i).cast(), size_of::<ProcessIdInformation>() as u32, &mut 0) };
    let n = (i.image.Length as usize / 2).min(b.len());
    (status >= 0 && n > 0).then(|| String::from_utf16_lossy(&b[..n]))
}

/// (device, drive letter) of every drive.
fn drives() -> Vec<(String, char)> {
    ('A'..='Z')
        .filter_map(|letter| {
            let mut b = [0u16; 512];
            let n = unsafe { QueryDosDeviceW(w(&format!("{letter}:")).as_ptr(), b.as_mut_ptr(), b.len() as u32) };
            (n > 0).then(|| (from_w(&b), letter))
        })
        .collect()
}

fn dos_path(nt: &str, drives: &[(String, char)]) -> Option<String> {
    drives.iter().find_map(|(device, letter)| {
        let rest = nt.get(..device.len()).filter(|d| d.eq_ignore_ascii_case(device)).map(|_| &nt[device.len()..])?;
        rest.starts_with('\\').then(|| format!("{letter}:{rest}"))
    })
}

/// The display names of the running services by pid: "DNS Client", or "A, B" for a shared host.
fn services() -> HashMap<u32, String> {
    let mut all: HashMap<u32, String> = HashMap::new();
    unsafe {
        let scm = OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE);
        if scm.is_null() {
            return all;
        }
        let (mut buf, mut resume) = (vec![0u64; 32 * 1024], 0u32); // u64: the rows hold pointers; 256 KB is the most the call takes
        loop {
            let (mut need, mut n) = (0, 0);
            let done = EnumServicesStatusExW(scm, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_ACTIVE, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need, &mut n, &mut resume, null()) != 0;
            for s in std::slice::from_raw_parts(buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(), n as usize) {
                let name = windows::core::PCWSTR(s.lpDisplayName).to_string().unwrap_or_default();
                let of = all.entry(s.ServiceStatusProcess.dwProcessId).or_default();
                if !of.is_empty() {
                    of.push_str(", ");
                }
                of.push_str(&name);
            }
            if done || n == 0 {
                break; // all of it, or an error
            }
        }
        CloseServiceHandle(scm);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_path_gets_its_drive_letter() {
        let d = [(r"\Device\HarddiskVolume1".to_string(), 'C'), (r"\Device\HarddiskVolume12".to_string(), 'D')];
        assert_eq!(dos_path(r"\Device\HarddiskVolume12\a\b.exe", &d).as_deref(), Some(r"D:\a\b.exe"));
        assert_eq!(dos_path(r"\device\harddiskvolume1\x.exe", &d).as_deref(), Some(r"C:\x.exe"));
        for nt in [r"\Device\HarddiskVolume3\x.exe", r"\Device\HarddiskVolume1", "", "é", r"\Device\Mup\server\share\x.exe"] {
            assert_eq!(dos_path(nt, &d), None, "{nt}");
        }
    }

    #[test]
    fn finds_this_program_and_does_not_mind_a_missing_one() {
        let me = std::process::id();
        let all = Owners::default().of(HashSet::from([0, 4, me, 0xFFFF_FFF0]));
        let exe = std::env::current_exe().unwrap();
        assert_eq!(all[&me].name.to_lowercase(), exe.file_name().unwrap().to_string_lossy().to_lowercase());
        assert!(all[&me].path.is_some() && all[&0].path.is_none() && all[&4].path.is_none());
        assert_eq!(all[&0xFFFF_FFF0].name, "");
    }
}
