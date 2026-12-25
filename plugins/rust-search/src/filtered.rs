//! A search with filters (the text's syntax: common/src/search/filter). What the index knows goes first: name, extension,
//! folder, exclusions. Only what is left of 1.5 million names has its size and date read (`meta`), and not under the lock of the
//! index: other searches and the journal go on meanwhile.
use crate::*;
use meta::{At, METAS};
use winrust_common::search::{ROUNDS, ask_filtered, filter::{LOOKED, Meta, Order, Query}};

/// A client waits that long for one answer. It then has the matches so far, and asks again for the rest.
pub(crate) const BUDGET: Duration = Duration::from_secs(1);

/// The reply to a search text with or without filters.
pub(crate) fn answer(sh: &Mutex<Shared>, drive: char, text: &str, rules: &[Exclude], budget: Duration) -> String {
    let q = match filter::parse(text, &Clock::system()) {
        Ok(q) if q.extended => q,
        Ok(_) => {
            let terms = split_terms(text);
            return if terms.is_empty() { String::new() } else { render(&lock(sh).idx, drive, &terms, rules) };
        }
        Err(_) => return String::new(), // the client says what is wrong, it reads the text with the same parser
    };
    answer_with(sh, drive, &q, rules, |at, hits, f| METAS.look(drive, at, hits, budget, f))
}

type Keep<'a> = &'a (dyn Fn(u64, &Meta) -> Option<(u64, u64)> + Sync);

fn answer_with(sh: &Mutex<Shared>, drive: char, q: &Query, rules: &[Exclude], look: impl FnOnce(At, &[u64], Keep) -> (Vec<(u64, u64)>, usize)) -> String {
    let Some(offset) = q.page.as_deref().map_or(Some(0), page_offset) else { return String::new() };
    let terms = &needed(&q.terms)[..];
    let first = terms.first().map_or("", String::as_str);
    let named = |n: &str| terms.iter().all(|t| term_matches(n, t)) && !q.without.iter().any(|t| term_matches(n, t)) && q.fits_name(n);
    let by_path = !rules.is_empty() || q.has_folders();
    let (hits, at) = {
        let g = lock(sh);
        let idx = &g.idx;
        let hits = if q.elsewhere(drive) { vec![] } else {
            idx.par_filter_map(|rec, n| {
                if !named(n) {
                    return None;
                }
                if by_path {
                    let names = names_of(idx, rec);
                    if rules.iter().any(|r| r.hides(drive, &names)) || !q.fits_folder(drive, &names) {
                        return None;
                    }
                }
                Some(hit(rec, n, first))
            })
        };
        (hits, At { jid: g.jid, usn: g.usn, len: idx.ents.len() })
    };
    let (all, order) = (hits.len(), q.order());
    let (mut found, done) = if q.needs_meta() {
        look(at, &hits, &|h, m| {
            let by = match order { Some(Order::Biggest) => m.size, Some(Order::Newest) => m.time, None => 0 };
            q.fits_meta(m).then_some((by, h))
        })
    } else {
        (hits.into_iter().map(|h| (0, h)).collect(), all)
    };
    let total = found.len();
    let g = lock(sh);
    // the lock was free meanwhile: a record may be another file's by now
    let still = |rec: u32| g.idx.get(rec).is_some_and(|(_, n)| named(n));
    let paths: Vec<String> = if order.is_some() {
        found.sort_unstable_by_key(|&(by, h)| (std::cmp::Reverse(by), h));
        found.iter().skip(offset).take(SHOW).map(|x| hit_rec(x.1)).filter(|&r| still(r)).map(|r| full_path(&g.idx, drive, r)).collect()
    } else {
        ranked(&g.idx, drive, found.into_iter().map(|x| x.1).collect(), offset, still)
    };
    drop(g);
    format!("{}{LOOKED}{done} of {all}\n", page_text(&paths, total, offset))
}

/// `rs` with filters: asks until the answer is whole. False: no service runs.
pub(crate) fn cli(text: &str, q: &Query, drive: Option<char>) -> bool {
    let f = ask_filtered(text, q, &drive.map_or_else(drive_letters, |d| vec![d]), ROUNDS, || true, |_| ());
    f.paths.iter().for_each(|p| println!("{p}"));
    if f.more > 0 {
        println!("... {} more (page:{})", f.more, q.page.as_deref().and_then(page_offset).unwrap_or(0) / SHOW + 2);
    }
    if f.old {
        eprintln!("{}", filter::old_service());
    } else if f.done < f.total {
        eprintln!("{}", filter::partial(f.done, f.total));
    }
    f.answered
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Files 20..: record number = size in MB; folders 1..5.
    fn shared() -> Mutex<Shared> {
        let mut idx = Index::new();
        for (rec, parent, name) in [(1, 0, "Users"), (2, 1, "Ana"), (3, 2, "Downloads"), (4, 2, "My Projects"), (30, 3, "film.mkv"), (31, 3, "report old.pdf"), (32, 4, "report.pdf"),
            (33, 4, "report draft.txt"), (34, 3, "tool.exe"), (35, 0, "swap.sys")] {
            idx.insert(rec, parent, name);
        }
        Mutex::new(Shared { idx, jid: 1, usn: 2, saved: None })
    }
    fn meta(rec: u32) -> Meta {
        Meta { dir: rec < 20, size: (rec as u64) << 20, time: 1_000_000 - rec as u64 }
    }
    fn ask(text: &str, rules: &str, limit: usize) -> String {
        let sh = shared();
        let q = filter::parse(text, &Clock::system()).unwrap();
        answer_with(&sh, 'C', &q, &parse_excludes(rules), |at, hits, f| {
            assert_eq!((at.jid, at.usn, at.len), (1, 2, 36));
            drop(sh.try_lock().expect("other searches run while the disk is read"));
            assert!(hits.windows(2).all(|w| hit_rec(w[0]) < hit_rec(w[1])), "in the order of the disk");
            (hits.iter().take(limit).filter_map(|&h| f(h, &meta(hit_rec(h)))).collect(), hits.len().min(limit))
        })
    }

    #[test]
    fn a_filter_alone_lists_the_biggest_first() {
        assert_eq!(ask("size:>33mb", "", 99), "C:\\swap.sys\nC:\\Users\\Ana\\Downloads\\tool.exe\n... looked at 10 of 10\n");
        assert_eq!(ask("modified:1970 ext:pdf,mkv", "", 99), "C:\\Users\\Ana\\Downloads\\film.mkv\nC:\\Users\\Ana\\Downloads\\report old.pdf\nC:\\Users\\Ana\\My Projects\\report.pdf\n... looked at 3 of 3\n");
        assert_eq!(ask("type:folder downloads", "", 99), "C:\\Users\\Ana\\Downloads\n... looked at 1 of 1\n");
    }

    #[test]
    fn filters_by_name_and_path_read_nothing_from_the_disk() {
        assert_eq!(ask("folder:\"my projects\" ext:pdf", "", 0), "C:\\Users\\Ana\\My Projects\\report.pdf\n... looked at 1 of 1\n");
        assert_eq!(ask("report -\"old\" -ext:txt", "", 0), "C:\\Users\\Ana\\My Projects\\report.pdf\n... looked at 1 of 1\n");
        assert_eq!(ask("\"report d\"", "", 0), "C:\\Users\\Ana\\My Projects\\report draft.txt\n... looked at 1 of 1\n");
        assert_eq!(ask("folder:D:\\x", "", 0), "... looked at 0 of 0\n");
    }

    #[test]
    fn exclusions_count_before_the_disk_is_read() {
        assert_eq!(ask("report size:>1", "Downloads", 99), "C:\\Users\\Ana\\My Projects\\report.pdf\nC:\\Users\\Ana\\My Projects\\report draft.txt\n... looked at 2 of 2\n");
    }

    #[test]
    fn a_partial_answer_says_so() {
        assert_eq!(ask("size:>33mb", "", 9), "C:\\Users\\Ana\\Downloads\\tool.exe\n... looked at 9 of 10\n");
        assert_eq!(ask("page:2 size:>33mb", "", 99), "... looked at 10 of 10\n");
        assert_eq!(ask("page:0 size:>33mb", "", 99), "");
    }

    #[test]
    fn a_text_without_filters_gets_the_old_answer() {
        let a = |t: &str| answer(&shared(), 'C', t, &[], BUDGET);
        assert_eq!(a("REPORT draft"), "C:\\Users\\Ana\\My Projects\\report draft.txt\n");
        assert_eq!((a("  "), a("size:"), a("size:>1x report")), (String::new(), String::new(), String::new()));
    }

    #[test]
    fn a_file_deleted_while_the_disk_is_read_is_left_out() {
        let sh = shared();
        let q = filter::parse("size:>33mb", &Clock::system()).unwrap();
        let out = answer_with(&sh, 'C', &q, &[], |_, hits, f| {
            sh.lock().unwrap().idx.remove(35);
            (hits.iter().filter_map(|&h| f(h, &meta(hit_rec(h)))).collect(), hits.len())
        });
        assert!(out.starts_with("C:\\Users\\Ana\\Downloads\\tool.exe\n"), "{out}");
    }
}
