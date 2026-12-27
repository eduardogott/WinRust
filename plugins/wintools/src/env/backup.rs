//! The state before the first save of a session: a folder under %APPDATA%\WinRust\env-backups with the variables and the
//! hosts file as it was. The newest few are kept.
use super::job;
use super::vars::Var;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

const KEPT: usize = 5;

pub fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(r"WinRust\env-backups"))
}

fn stamp() -> String {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Only folders named like ours are listed or removed.
fn ours(name: &str) -> bool {
    name.len() >= 19 && name.bytes().take(19).enumerate().all(|(i, b)| match i {
        4 | 7 | 13 | 16 => b == b'-',
        10 => b == b' ',
        _ => b.is_ascii_digit(),
    })
}

/// Newest first.
pub fn list(root: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(root).into_iter().flatten().flatten().filter(|e| e.path().join("vars.bin").is_file()).filter_map(|e| e.file_name().into_string().ok()).filter(|n| ours(n)).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    all
}

pub fn save(root: &Path, user: &[Var], system: &[Var], hosts: &[u8]) -> io::Result<()> {
    // numbered within its second, so that the newest also sorts last after older ones are gone
    let now = stamp();
    let n = list(root).iter().filter_map(|x| x.strip_prefix(&now)?.strip_prefix('-')?.parse::<u32>().ok()).max().map_or(1, |n| n + 1);
    let dir = root.join(format!("{now}-{n:04}"));
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("hosts"), hosts)?;
    std::fs::write(dir.join("vars.bin"), job::state_bytes(user, system))?; // last: it makes the folder count
    for old in list(root).into_iter().skip(KEPT) {
        let d = root.join(old);
        let _ = std::fs::remove_file(d.join("vars.bin"));
        let _ = std::fs::remove_file(d.join("hosts"));
        let _ = std::fs::remove_dir(d); // stays if somebody put something else in it
    }
    Ok(())
}

pub fn load(root: &Path, name: &str) -> Option<([Vec<Var>; 2], Vec<u8>)> {
    let dir = root.join(name);
    let read = |file: &str, most: usize| {
        let mut b = vec![];
        std::fs::File::open(dir.join(file)).ok()?.take(most as u64 + 1).read_to_end(&mut b).ok()?;
        (b.len() <= most).then_some(b)
    };
    Some((job::state_from(&read("vars.bin", job::MOST_BYTES)?)?, read("hosts", super::hosts::MOST_BYTES)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_five_stay_and_one_comes_back() {
        let root = std::env::temp_dir().join(format!("winrust-env-backups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("not ours")).unwrap();
        for i in 0..8 {
            save(&root, &[Var::new("A", &i.to_string(), false)], &[], b"hosts").unwrap();
        }
        let all = list(&root);
        assert_eq!(all.len(), KEPT);
        assert!(root.join("not ours").is_dir());
        let ([user, system], hosts) = load(&root, &all[0]).unwrap();
        assert!(user == [Var::new("A", "7", false)] && system.is_empty() && hosts == b"hosts");
        assert!(load(&root, "nothing").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
