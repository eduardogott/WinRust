//! What Windows notes about programs that use the microphone or the camera (CapabilityAccessManager), without any
//! Windows call: which note means "in use now", whose it is, which notes a crash left behind.

/// A program as the store names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    Package(String), // a Store app's package family
    Exe(String),     // a desktop program: its path with '#' for every '\'
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) owner: Owner,
    pub(super) start: u64, // FILETIME
}

/// A running process, as far as it is needed here. `path` is empty when it may not be asked.
pub(super) struct Proc {
    pub(super) pid: u32,
    pub(super) exe: String,
    pub(super) path: String,
}

/// Windows writes 0 into LastUsedTimeStop while the device is in use.
pub(super) fn in_use(start: Option<u64>, stop: Option<u64>) -> bool {
    start.is_some_and(|s| s != 0) && stop.unwrap_or(0) == 0
}

/// The file name in an `Owner::Exe`.
pub(super) fn file_name(key: &str) -> &str {
    key.rsplit('#').next().unwrap_or(key)
}

/// The processes of the program `key`. The store's spelling is compared, not a path made from it: a folder may have a
/// '#' in its name. A process of that name whose path is not told counts too: better one icon too many than a
/// recording nobody is told about.
pub(super) fn running<'a>(key: &str, procs: &'a [Proc]) -> Vec<&'a Proc> {
    let want = key.to_lowercase();
    let same = |p: &&Proc| p.path.replace('\\', "#").to_lowercase() == want || p.path.is_empty() && p.exe.to_lowercase() == file_name(&want);
    procs.iter().filter(same).collect()
}

/// The path a store key stands for, as well as it can be told without a process.
pub(super) fn path_of(key: &str) -> String {
    key.replace('#', "\\")
}

/// `names` once each, in alphabetical order, so the indicator does not change when Windows lists them another way.
pub(super) fn tidy(mut names: Vec<String>) -> Vec<String> {
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, path: &str) -> Proc {
        Proc { pid, exe: path.rsplit('\\').next().unwrap().into(), path: path.into() }
    }

    #[test]
    fn a_start_without_a_stop_is_in_use() {
        assert!(in_use(Some(133_000_000_000_000_000), Some(0)));
        assert!(in_use(Some(1), None));
        assert!(!in_use(Some(1), Some(2)));
        assert!(!in_use(Some(0), Some(0))); // allowed, never used
        assert!(!in_use(None, Some(0)));
        assert!(!in_use(None, None));
    }

    #[test]
    fn a_program_is_found_by_its_whole_path() {
        let procs = [proc(4, r"C:\Program Files\Zoom\Zoom.exe"), proc(5, r"D:\Other\Zoom.exe"), proc(6, r"C:\c#\Zoom.exe")];
        let pids = |key: &str| running(key, &procs).iter().map(|p| p.pid).collect::<Vec<_>>();
        assert_eq!(pids("C:#PROGRAM FILES#zoom#Zoom.exe"), [4]);
        assert_eq!(pids("C:#c##Zoom.exe"), [6]); // a '#' of the folder's own
        assert!(pids("C:#Gone#Zoom.exe").is_empty()); // it crashed: its note stayed
    }

    #[test]
    fn a_process_that_does_not_tell_its_path_counts_by_name() {
        let procs = [Proc { pid: 9, exe: "Obs64.exe".into(), path: String::new() }];
        assert_eq!(running("C:#obs#bin#obs64.exe", &procs).len(), 1);
        assert!(running("C:#obs#bin#obs32.exe", &procs).is_empty());
    }

    #[test]
    fn names_are_sorted_and_single() {
        assert_eq!(tidy(vec!["zoom".into(), "Discord".into(), "zoom".into()]), ["Discord", "zoom"]);
    }
}
