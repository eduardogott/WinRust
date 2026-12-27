//! Which open window is which saved one: the same program and window class, then the closest title, each used once.
#[derive(Clone, Copy)]
pub struct Key<'a> {
    pub exe: &'a str,
    pub class: &'a str,
    pub title: &'a str,
}

/// None: not the same window at all.
fn score(a: Key, b: Key) -> Option<usize> {
    if !a.exe.to_lowercase().eq(&b.exe.to_lowercase()) || a.class != b.class {
        return None;
    }
    if a.title == b.title {
        return Some(usize::MAX);
    }
    // "letter - Notepad" and "letter (changed) - Notepad": what they share at both ends
    let head = a.title.chars().zip(b.title.chars()).take_while(|(x, y)| x == y).count();
    let tail = a.title.chars().rev().zip(b.title.chars().rev()).take_while(|(x, y)| x == y).count();
    Some(head + tail)
}

/// For each saved window the index of the open one that stands for it.
pub fn assign(saved: &[Key], open: &[Key]) -> Vec<Option<usize>> {
    let mut pairs: Vec<(usize, usize, usize)> = vec![];
    for (s, a) in saved.iter().enumerate() {
        pairs.extend(open.iter().enumerate().filter_map(|(o, b)| Some((score(*a, *b)?, s, o))));
    }
    pairs.sort_by_key(|&(score, s, o)| (std::cmp::Reverse(score), s, o));
    let mut of = vec![None; saved.len()];
    let mut used = vec![false; open.len()];
    for (_, s, o) in pairs {
        if of[s].is_none() && !used[o] {
            (of[s], used[o]) = (Some(o), true);
        }
    }
    of
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key<'a>(exe: &'a str, title: &'a str) -> Key<'a> {
        Key { exe, class: "C", title }
    }

    #[test]
    fn exact_titles_first_and_each_window_once() {
        let saved = [key(r"C:\a.exe", "one - A"), key(r"C:\a.exe", "two - A"), key(r"C:\b.exe", "b")];
        let open = [key(r"c:\A.EXE", "two - A"), key(r"C:\a.exe", "one (changed) - A")];
        assert_eq!(assign(&saved, &open), [Some(1), Some(0), None]);
    }

    #[test]
    fn a_changed_title_still_matches_once() {
        let saved = [key("a", "x"), key("a", "y")];
        assert_eq!(assign(&saved, &[key("a", "z")]), [Some(0), None]);
        assert_eq!(assign(&saved, &[]), [None, None]);
    }

    #[test]
    fn another_class_is_another_window() {
        let other = Key { exe: "a", class: "D", title: "x" };
        assert_eq!(assign(&[key("a", "x")], &[other]), [None]);
    }
}
