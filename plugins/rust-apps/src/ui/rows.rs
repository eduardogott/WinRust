//! What the list of programs shows, and in which order. Pure.
use crate::store::App;
use winrust_common::programs::Entry;

#[derive(Clone, Debug)]
pub enum Source { Classic(Entry), Store(App) }

#[derive(Clone, Debug)]
pub struct Row {
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// `YYYYMMDD` or empty.
    pub date: String,
    pub kb: u32,
    /// Where its size can be measured.
    pub location: String,
    /// A part of Windows or of another program: hidden at first.
    pub system: bool,
    pub source: Source,
    /// Place in the image list; 0: the general program icon.
    pub icon: i32,
    find: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sort { pub col: usize, pub down: bool }

impl Sort {
    /// A click on a heading: the same one turns the order round; sizes and dates begin with the biggest.
    pub fn click(self, col: usize) -> Sort {
        if col == self.col { Sort { col, down: !self.down } } else { Sort { col, down: col >= 3 } }
    }
}

impl Row {
    fn new(name: String, publisher: String, version: String, date: String, source: Source) -> Row {
        let find = format!("{name}\n{publisher}").to_lowercase();
        Row { name, publisher, version, date, kb: 0, location: String::new(), system: false, source, icon: 0, find }
    }

    pub fn classic(e: Entry) -> Row {
        let name = if e.name.is_empty() { e.key.clone() } else { e.name.clone() };
        let row = Row::new(name, e.publisher.clone(), e.version.clone(), e.date.clone(), Source::Classic(e.clone()));
        // what no uninstaller came with is not removable: Windows' list leaves it out, too
        Row { kb: e.kb, location: e.location.clone(), system: e.hidden || e.name.is_empty() || (e.uninstall.is_empty() && !e.no_remove), ..row }
    }

    pub fn store(a: App) -> Row {
        let row = Row::new(a.name.clone(), a.publisher.clone(), a.version.clone(), a.date.clone(), Source::Store(a.clone()));
        Row { location: a.path.clone(), system: a.system, ..row }
    }
}

/// All rows of this PC. A program both parts of the registry list is shown once.
pub fn all(entries: Vec<Entry>, apps: Vec<App>) -> Vec<Row> {
    let mut seen = std::collections::HashSet::new();
    let classic = entries.into_iter().filter(|e| seen.insert((e.name.to_lowercase(), e.version.clone(), e.uninstall.to_lowercase(), e.name.is_empty().then(|| e.path())))).map(Row::classic);
    let mut v: Vec<Row> = classic.collect();
    v.extend(apps.into_iter().filter(|a| !a.part).map(Row::store));
    v
}

/// The rows to show, in order: those whose name or publisher holds every word of `filter`.
pub fn shown(rows: &[Row], filter: &str, system: bool, sort: Sort) -> Vec<usize> {
    let words: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
    let mut v: Vec<usize> = (0..rows.len()).filter(|&i| (system || !rows[i].system) && words.iter().all(|w| rows[i].find.contains(w.as_str()))).collect();
    let name = |r: &Row| r.name.to_lowercase();
    v.sort_by(|&a, &b| {
        let (a, b) = (&rows[a], &rows[b]);
        let by = match sort.col {
            1 => a.publisher.to_lowercase().cmp(&b.publisher.to_lowercase()),
            2 => a.version.cmp(&b.version),
            3 => a.kb.cmp(&b.kb),
            4 => a.date.cmp(&b.date),
            _ => name(a).cmp(&name(b)),
        };
        let by = if sort.down { by.reverse() } else { by };
        by.then_with(|| name(a).cmp(&name(b)))
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use winrust_common::programs::Hive;

    fn entry(name: &str, publisher: &str, kb: u32) -> Entry {
        Entry { hive: Hive::Machine, key: format!("k-{name}"), name: name.into(), publisher: publisher.into(), version: "1".into(), uninstall: "u.exe".into(), date: String::new(), kb, location: String::new(), display_icon: String::new(), hidden: false, msi: false, no_remove: false }
    }
    const BY_NAME: Sort = Sort { col: 0, down: false };

    #[test]
    fn hidden_and_doubled_entries_are_left_out() {
        let twice = entry("Foo", "Acme", 1);
        let hidden = Entry { hidden: true, ..entry("Update", "Acme", 1) };
        let bare = Entry { uninstall: String::new(), ..entry("Bare", "", 1) };
        let part = App { name: "Lib".into(), part: true, ..App::default() };
        let rows = all(vec![twice.clone(), Entry { hive: Hive::Machine32, ..twice }, hidden, bare, entry("", "", 0), Entry { key: "other".into(), ..entry("", "", 0) }], vec![part, App { name: "Mail".into(), ..App::default() }]);
        let names = |system| shown(&rows, "", system, BY_NAME).iter().map(|&i| rows[i].name.as_str()).collect::<Vec<_>>();
        assert_eq!(names(false), ["Foo", "Mail"]);
        assert_eq!(names(true), ["Bare", "Foo", "k-", "Mail", "other", "Update"]);
    }

    #[test]
    fn every_word_is_looked_for_in_name_and_publisher() {
        let rows = all(vec![entry("Foo Player", "Acme Ltd", 1), entry("Bar", "Acme Ltd", 2)], vec![]);
        let n = |f: &str| shown(&rows, f, false, BY_NAME).len();
        assert_eq!((n(""), n("acme"), n(" ACME  foo "), n("foo bar"), n("ltd\n")), (2, 2, 1, 0, 2));
    }

    #[test]
    fn headings_sort() {
        let rows = all(vec![entry("b", "x", 5), entry("a", "y", 5), entry("c", "z", 9)], vec![]);
        let by = |s: Sort| shown(&rows, "", false, s).iter().map(|&i| rows[i].name.clone()).collect::<String>();
        assert_eq!(by(BY_NAME), "abc");
        assert_eq!(by(BY_NAME.click(0)), "cba");
        let size = BY_NAME.click(3);
        assert_eq!((size.down, by(size), by(size.click(3))), (true, "cab".into(), "abc".into()));
    }
}
