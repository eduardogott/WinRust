//! The sizes of the big folders of a drive at one time, as they are kept to be compared later. The text is read back by an
//! elevated program from a folder the user can write to, so `parse` takes nothing for granted.
use crate::mft::{ROOT, Rec};
use std::{cmp::Reverse, collections::HashMap, fmt::Write};

/// Folders below this are not kept.
pub const FLOOR: u64 = 10 << 20;
pub const MAX_BYTES: usize = 2 << 20;
const MAX_FOLDERS: usize = 10_000;
pub(super) const MAX_DEPTH: usize = 64;
const HEAD: &str = "WinRust folder sizes 1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder { pub name: String, pub size: u64, pub kids: Vec<usize> }

/// `all[0]` is the drive. Every folder of `floor` bytes and more is in it (unless its name or depth is out of the ordinary).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders { pub time: u64, pub floor: u64, pub all: Vec<Folder> }

/// A name that a line of the text can hold, and that is a name.
pub(super) fn usable(name: &str) -> bool { !name.is_empty() && name.len() <= 1024 && !name.contains(['\\', '/']) && !name.chars().any(char::is_control) }

impl Folders {
    pub fn of(recs: &HashMap<u32, Rec>, tot: &HashMap<u32, u64>, time: u64) -> Folders {
        let mut big: Vec<(Reverse<u64>, u32)> = tot.iter().filter(|(id, size)| **size >= FLOOR && **id != ROOT && recs.get(id).is_some_and(|r| r.dir)).map(|(id, size)| (Reverse(*size), *id)).collect();
        big.sort_unstable();
        let total = tot.get(&ROOT).copied().unwrap_or(0);
        let mut max = MAX_FOLDERS;
        loop {
            let f = Folders::among(recs, &big, max, total, time);
            if f.text().len() <= MAX_BYTES { return f; }
            max = max.min(big.len()) / 2; // very long names
        }
    }

    /// The first `max` of `big`. What is in a folder is no bigger than it, so with a folder its parents are there too.
    fn among(recs: &HashMap<u32, Rec>, big: &[(Reverse<u64>, u32)], max: usize, total: u64, time: u64) -> Folders {
        let floor = big.get(max).map_or(FLOOR, |b| b.0.0.saturating_add(1));
        let mut below: HashMap<u32, Vec<(u32, u64)>> = HashMap::new();
        for &(Reverse(size), id) in big.iter().take(max) { if size >= floor { below.entry(recs[&id].parent).or_default().push((id, size)); } }
        let mut out = Folders { time, floor, all: vec![Folder { name: String::new(), size: total, kids: vec![] }] };
        let mut todo = vec![(ROOT, 0usize, 1usize)];
        while let Some((id, at, depth)) = todo.pop() {
            for (kid, size) in below.remove(&id).unwrap_or_default() { // removed: a loop in damaged metadata ends here
                if depth > MAX_DEPTH || !usable(&recs[&kid].name) { continue; }
                let n = out.all.len();
                out.all.push(Folder { name: recs[&kid].name.clone(), size, kids: vec![] });
                out.all[at].kids.push(n);
                todo.push((kid, n, depth + 1));
            }
        }
        out
    }

    /// A line `<depth> TAB <bytes> TAB <name>` per folder, each one below the folder it is in.
    pub fn text(&self) -> String {
        let mut s = format!("{HEAD}\t{}\t{}\t{}\n", self.time, self.floor, self.all[0].size);
        let mut todo: Vec<(usize, usize)> = self.all[0].kids.iter().rev().map(|&k| (k, 1)).collect();
        while let Some((n, depth)) = todo.pop() {
            let f = &self.all[n];
            let _ = writeln!(s, "{depth}\t{}\t{}", f.size, f.name);
            todo.extend(f.kids.iter().rev().map(|&k| (k, depth + 1)));
        }
        s
    }

    /// None for anything `text` would not have written.
    pub fn parse(text: &str) -> Option<Folders> {
        if text.len() > MAX_BYTES { return None; }
        let mut lines = text.strip_suffix('\n')?.split('\n');
        let mut h = lines.next()?.split('\t');
        if h.next() != Some(HEAD) { return None; }
        let mut num = || h.next()?.parse::<u64>().ok();
        let (time, floor, size) = (num()?, num()?, num()?);
        if h.next().is_some() || floor < FLOOR { return None; }
        let mut out = Folders { time, floor, all: vec![Folder { name: String::new(), size, kids: vec![] }] };
        let mut above = vec![0usize]; // the folder of each depth that the next line can be in
        for l in lines {
            let mut p = l.splitn(3, '\t');
            let (depth, size, name) = (p.next()?.parse::<usize>().ok()?, p.next()?.parse::<u64>().ok()?, p.next()?);
            if depth == 0 || depth > above.len() || depth > MAX_DEPTH || out.all.len() > MAX_FOLDERS || !usable(name) { return None; }
            above.truncate(depth);
            let parent = above[depth - 1];
            if size > out.all[parent].size || size < floor { return None; }
            let n = out.all.len();
            out.all.push(Folder { name: name.into(), size, kids: vec![] });
            out.all[parent].kids.push(n);
            above.push(n);
        }
        Some(out)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn tree(list: &[(u32, u32, &str, u64)]) -> (HashMap<u32, Rec>, HashMap<u32, u64>) {
        // (id, parent, name, bytes of its own in MB); a name with a dot is a file
        let mut recs: HashMap<u32, Rec> = list.iter().map(|&(id, parent, name, mb)| (id, Rec { parent, name: name.into(), dir: !name.contains('.'), alloc: mb << 20, logical: mb << 20 })).collect();
        recs.insert(ROOT, Rec { parent: ROOT, name: ".".into(), dir: true, alloc: 0, logical: 0 });
        let tot = crate::mft::totals(&recs, false);
        (recs, tot)
    }

    #[test]
    fn big_folders_are_kept_and_read_back() {
        let (recs, tot) = tree(&[(10, ROOT, "Users", 0), (11, 10, "me", 0), (12, 11, "a.bin", 50), (13, 10, "small", 0), (14, 13, "b.bin", 9), (15, ROOT, "Games", 0), (16, 15, "c.bin", 100), (17, ROOT, "bad\tname", 0), (18, 17, "d.bin", 70), (20, 21, "p", 0), (21, 20, "q", 0), (22, 21, "e.bin", 99)]);
        let f = Folders::of(&recs, &tot, 1234);
        let t = f.text();
        assert_eq!(t, format!("{HEAD}\t1234\t{FLOOR}\t{}\n1\t{}\tGames\n1\t{}\tUsers\n2\t{}\tme\n", 229u64 << 20, 100u64 << 20, 59u64 << 20, 50u64 << 20));
        let back = Folders::parse(&t).unwrap();
        assert_eq!((back.text(), back.time, back.floor, back.all.len()), (t, 1234, FLOOR, 4));
        let none = Folders::of(&HashMap::new(), &HashMap::new(), 0);
        assert_eq!(Folders::parse(&none.text()), Some(none));
    }

    #[test]
    fn too_many_folders_raise_the_floor() {
        let mut list = vec![];
        let names: Vec<String> = (0..300u32).map(|i| format!("{i}")).collect();
        for i in 0..300u32 { list.push((100 + 2 * i, ROOT, names[i as usize].as_str(), 0)); list.push((101 + 2 * i, 100 + 2 * i, "f.bin", 20 + i as u64)); }
        let (recs, tot) = tree(&list);
        let mut big: Vec<_> = tot.iter().filter(|(id, _)| **id != ROOT && recs[id].dir).map(|(id, s)| (Reverse(*s), *id)).collect();
        big.sort_unstable();
        let f = Folders::among(&recs, &big, 10, tot[&ROOT], 1);
        assert_eq!((f.all.len(), f.floor), (11, (309u64 << 20) + 1), "310 MB and more");
        assert!(f.all[1..].iter().all(|x| x.size >= f.floor) && Folders::parse(&f.text()).is_some());
    }

    #[test]
    fn damaged_and_forged_texts_are_refused() {
        let m = 1u64 << 20;
        let head = |rest: &str| format!("{HEAD}\t5\t{FLOOR}\t{}\n{rest}", 100 * m);
        let ok = head(&format!("1\t{}\ta\n2\t{}\tb\n1\t{}\tc\n", 50 * m, 40 * m, 20 * m));
        assert_eq!(Folders::parse(&ok).unwrap().all[0].kids, [1, 3]);
        for bad in [String::new(), "\n".into(), HEAD.into(), ok.trim_end().into(), ok.replace("sizes 1", "sizes 2"), format!("{HEAD}\t5\t0\t9\n"), format!("{HEAD}\t5\t{FLOOR}\t9\t9\n"), format!("{HEAD}\t-5\t{FLOOR}\t9\n"),
            head("0\t20000000\ta\n"), head("2\t20000000\ta\n"), head("1\t20000000\t\n"), head("1\t20000000\ta\\b\n"), head("1\t20000000\ta\tb\n"), head("1\t20000000\ta\r\n"), head("1\t5\ta\n"), head("1\t999999999999\ta\n"), head("1\t99999999999999999999999\ta\n"),
            head("1\t20000000\ta\n2\t20000001\tb\n"), head("1\t20000000\n"), head("\n"), head(&"1\t20000000\ta\n".repeat(MAX_FOLDERS + 5)), "x".repeat(MAX_BYTES + 1)] {
            assert_eq!(Folders::parse(&bad), None, "{:?}", bad.chars().take(80).collect::<String>());
        }
        let deep: String = (1..=MAX_DEPTH + 1).map(|d| format!("{d}\t{}\tx\n", 20 * m)).collect();
        assert!(Folders::parse(&head(&deep)).is_none() && Folders::parse(&head(deep.rsplit_once("65").unwrap().0)).is_some());
    }
}
