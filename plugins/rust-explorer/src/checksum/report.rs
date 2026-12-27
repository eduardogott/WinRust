//! The words of the window that are about the files.
use super::{algo::{ALL, Algo}, texts, work::{Entry, State}};
use crate::size_text;

/// The short word, or size, beside a file.
pub(super) fn state_text(e: &Entry) -> String {
    match &e.state {
        State::Waiting => "…".into(),
        State::Done(_) => size_text(e.size),
        State::Matches => texts::state_ok().into(),
        State::Changed => texts::state_changed().into(),
        State::Missing => texts::state_missing().into(),
        State::Online => texts::state_online().into(),
        State::BadName => texts::state_bad_name().into(),
        State::Failed(e) => e.clone(),
    }
}

/// Every value of every file, or what became of it.
pub(super) fn report(entries: &[Entry]) -> String {
    entries.iter().map(|e| match &e.state {
        State::Done(sums) => {
            let lines: String = ALL.iter().filter_map(|a| Some(format!("{}: {}\r\n", a.name(), sums[*a as usize].as_ref()?))).collect();
            if entries.len() == 1 { lines } else { format!("{}\r\n{lines}\r\n", e.name) }
        }
        _ => format!("{}: {}\r\n", e.name, state_text(e)),
    }).collect()
}

/// Which file and kind the typed value belongs to: (file, kind). `Err(true)`: not all files are read yet.
pub(super) fn find(entries: &[Entry], algo: Algo, sum: &str, finished: bool) -> Result<usize, bool> {
    entries.iter().position(|e| matches!(&e.state, State::Done(s) if s[algo as usize].as_deref() == Some(sum)))
        .ok_or(!finished)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::algo;

    fn entry(name: &str, state: State) -> Entry { Entry { path: name.into(), name: name.into(), size: 3, online: false, want: None, state } }

    #[test]
    fn a_value_is_found_among_the_files_and_the_report_names_them() {
        let mut sums: algo::Sums = Default::default();
        sums[Algo::Md5 as usize] = Some("aa".into());
        let list = [entry("x", State::Missing), entry("y", State::Done(sums))];
        assert_eq!(find(&list, Algo::Md5, "aa", true), Ok(1));
        assert_eq!(find(&list, Algo::Md5, "bb", true), Err(false));
        assert_eq!(find(&list, Algo::Sha1, "aa", false), Err(true));
        assert_eq!(report(&list), "x: Отсутствует\r\ny\r\nMD5: aa\r\n\r\n");
        assert_eq!(report(&list[1..]), "MD5: aa\r\n");
    }
}
