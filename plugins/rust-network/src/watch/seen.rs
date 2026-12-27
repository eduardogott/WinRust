//! Which programs have been online before (network-seen.txt, one lower-case path a line). Pure.
use std::collections::BTreeSet;

pub const MAX: usize = 5000;

pub fn parse(text: &str) -> BTreeSet<String> {
    text.lines().filter(|l| !l.is_empty() && l.len() <= 1024).take(MAX).map(str::to_lowercase).collect()
}

/// Notes `online` and returns those of them never seen before. Nothing is news when nothing was known yet: the first look
/// only takes note of what runs.
pub fn take(seen: &mut BTreeSet<String>, first: bool, online: &[String]) -> Vec<String> {
    let mut news = Vec::new();
    for path in online {
        if seen.len() < MAX && seen.insert(path.to_lowercase()) && !first {
            news.push(path.clone());
        }
    }
    news
}

pub fn to_text(seen: &BTreeSet<String>) -> String {
    seen.iter().map(|p| format!("{p}\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_news_once_and_not_on_the_first_look() {
        let mut seen = parse("");
        let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(take(&mut seen, true, &list(&[r"C:\A.exe"])).is_empty());
        assert_eq!(take(&mut seen, false, &list(&[r"c:\a.exe", r"C:\b.exe", r"C:\B.exe"])), list(&[r"C:\b.exe"]));
        assert!(take(&mut parse(&to_text(&seen)), false, &list(&[r"C:\B.EXE"])).is_empty());
    }
}
