//! Which processes belong to an uninstaller: itself and everything started from it, also after it has copied itself to
//! %TEMP%, started the copy and ended. Pure.
use std::collections::{HashMap, HashSet};

pub struct Tree {
    alive: HashSet<u32>,
    /// Running before the uninstaller: never its children, whatever number their dead parent had.
    before: HashSet<u32>,
}

impl Tree {
    /// `before`: the processes there were (pid to parent) just before `root` started.
    pub fn new(root: u32, before: &HashMap<u32, u32>) -> Tree {
        Tree { alive: HashSet::from([root]), before: before.keys().copied().filter(|&p| p != root).collect() }
    }

    /// Takes in a new snapshot and forgets the processes that ended: their numbers are used again.
    pub fn step(&mut self, now: &HashMap<u32, u32>) -> &HashSet<u32> {
        self.before.retain(|p| now.contains_key(p));
        loop {
            let more: Vec<u32> = now.iter().filter(|(p, up)| self.alive.contains(up) && !self.alive.contains(p) && !self.before.contains(p)).map(|(p, _)| *p).collect();
            if more.is_empty() {
                break;
            }
            self.alive.extend(more);
        }
        self.alive.retain(|p| now.contains_key(p));
        &self.alive
    }
}

/// Once the program's entry is gone, only its own processes and copies in a temporary folder are waited for: many
/// uninstallers end by opening a web page, and that browser may stay for hours. `exe`: None when Windows does not say.
pub fn still_works(exe: Option<&str>, root: &str, folders: &[String]) -> bool {
    let Some(exe) = exe.map(str::to_lowercase) else { return true };
    exe == root.to_lowercase() || exe.contains(r"\temp\") || exe.ends_with(r"\msiexec.exe") || folders.iter().any(|f| crate::left::policy::within(&exe, f))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(v: &[(u32, u32)]) -> HashMap<u32, u32> {
        v.iter().copied().collect()
    }
    fn at(t: &mut Tree, v: &[(u32, u32)]) -> Vec<u32> {
        let mut r: Vec<u32> = t.step(&map(v)).iter().copied().collect();
        r.sort();
        r
    }

    #[test]
    fn a_copy_that_goes_on_alone_is_followed() {
        let mut t = Tree::new(10, &map(&[(1, 0), (5, 1)]));
        assert_eq!(at(&mut t, &[(1, 0), (5, 1), (10, 5)]), [10]);
        assert_eq!(at(&mut t, &[(1, 0), (5, 1), (11, 10), (12, 11)]), [11, 12], "10 has started 11 and ended");
        assert_eq!(at(&mut t, &[(1, 0), (5, 1), (12, 11), (13, 12)]), [12, 13]);
        assert_eq!(at(&mut t, &[(1, 0), (5, 1)]), []);
        assert_eq!(at(&mut t, &[(1, 0), (5, 1), (20, 12)]), [], "the number of a process that ended says nothing");
    }

    #[test]
    fn older_processes_are_never_taken_in() {
        // 7's parent had the number the uninstaller got later
        let before = map(&[(1, 0), (7, 10)]);
        let mut t = Tree::new(10, &before);
        assert_eq!(at(&mut t, &[(1, 0), (7, 10), (10, 1)]), [10]);
        assert_eq!(at(&mut t, &[(1, 0), (7, 10), (8, 7), (10, 1)]), [10]);
        // a ring of parents, as numbers used again can make one
        assert_eq!(at(&mut Tree::new(2, &map(&[])), &[(2, 3), (3, 2)]), [2, 3]);
    }

    #[test]
    fn a_web_page_opened_at_the_end_is_not_waited_for() {
        let folders = [r"c:\program files\foo".to_string()];
        let w = |e: &str| still_works(Some(e), r"C:\Setup\U.exe", &folders);
        assert!(w(r"c:\setup\u.exe") && w(r"C:\Users\Me\AppData\Local\Temp\Au_.exe") && w(r"C:\Program Files\Foo\x.exe") && w(r"C:\Windows\System32\msiexec.exe"));
        assert!(!w(r"C:\Program Files\Browser\browser.exe") && still_works(None, "", &[]));
    }
}
