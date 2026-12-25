//! What a tag may look like, and the search text that asks for tags. Pure.

pub(crate) const MAX_LEN: usize = 64; // characters of a tag
pub(crate) const MAX_TAGS: usize = 32; // tags of one file

/// Characters that hide in a text or turn it round: two tags would look the same and be different.
fn unseen(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{061C}')
}

/// `text` as a tag: spaces tidied. None when it is empty, too long, or has a character that separates tags, quotes them or
/// stands for others in a search.
pub(crate) fn clean(text: &str) -> Option<String> {
    if text.len() > MAX_LEN * 8 { return None; }
    let tag = text.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let fits = !tag.is_empty() && tag.chars().count() <= MAX_LEN && !tag.chars().any(|c| unseen(c) || matches!(c, '"' | ',' | ';' | '*' | '?'));
    fits.then_some(tag)
}

pub(crate) fn key(tag: &str) -> String { tag.to_lowercase() }

pub(crate) fn same(a: &str, b: &str) -> bool { a == b || key(a) == key(b) }

pub(crate) fn has(tags: &[String], tag: &str) -> bool { tags.iter().any(|t| same(t, tag)) }

/// Adds `tag` unless it is there in any case; false: the file has as many as it can have.
pub(crate) fn add(tags: &mut Vec<String>, tag: &str) -> bool {
    if has(tags, tag) { return true; }
    if tags.len() >= MAX_TAGS { return false; }
    tags.push(tag.to_string());
    true
}

/// The same tags, in any order and case.
pub(crate) fn equal(a: &[String], b: &[String]) -> bool { a.len() == b.len() && a.iter().all(|t| has(b, t)) }

/// The tags typed as "one, two; three": the good ones, and the first that is none.
pub(crate) fn typed(text: &str) -> (Vec<String>, Option<String>) {
    let (mut good, mut bad) = (Vec::new(), None);
    for part in text.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        match clean(part) {
            Some(tag) if add(&mut good, &tag) => {}
            _ => { bad.get_or_insert(part.to_string()); }
        }
    }
    (good, bad)
}

/// `tag:invoice` (tags that begin so), `tag:"invoice"` (that one), `tag:inv*ce`, `-tag:old`; other words are parts of the name.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Query { tags: Vec<(bool, Vec<char>)>, words: Vec<String> }

/// None: the text asks for no tag.
pub(crate) fn query(text: &str) -> Option<Query> {
    let mut q = Query::default();
    for (word, quoted) in words(text) {
        let low = word.to_lowercase();
        let (wanted, rest) = low.strip_prefix('-').map_or((true, low.as_str()), |r| (false, r));
        match rest.strip_prefix("tag:") {
            Some(tag) => {
                let mut pattern: Vec<char> = tag.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().collect();
                if !quoted && !pattern.contains(&'*') { pattern.push('*'); }
                q.tags.push((wanted, pattern));
            }
            None => q.words.push(low),
        }
    }
    (!q.tags.is_empty()).then_some(q)
}

/// The words of `text` without their quotes, and whether they had some. A quote that is still open runs to the end.
fn words(text: &str) -> Vec<(String, bool)> {
    let (mut out, mut cur, mut quoted, mut open) = (Vec::new(), String::new(), false, false);
    for c in text.chars().take(1000) {
        match c {
            '"' => { open = !open; quoted = true; }
            c if c.is_whitespace() && !open => if !cur.is_empty() { out.push((std::mem::take(&mut cur), std::mem::take(&mut quoted))) },
            c => cur.push(c),
        }
    }
    if !cur.is_empty() { out.push((cur, quoted)); }
    out
}

impl Query {
    pub(crate) fn fits(&self, name: &str, tags: &[String]) -> bool {
        let low = name.to_lowercase();
        let has = |p: &[char]| tags.iter().any(|t| crate::finding::matches_chars(&key(t).chars().collect::<Vec<_>>(), p));
        self.tags.iter().all(|(wanted, p)| has(p) == *wanted) && self.words.iter().all(|w| low.contains(w))
    }
}

/// The search text for exactly this tag, and back.
pub(crate) fn asks_for(tag: &str) -> String { format!("tag:\"{tag}\"") }
pub(crate) fn asked(text: &str) -> Option<&str> { text.strip_prefix("tag:\"")?.strip_suffix('"').filter(|t| !t.contains('"')) }

#[cfg(test)]
mod tests {
    use super::*;

    fn v(tags: &[&str]) -> Vec<String> { tags.iter().map(|t| t.to_string()).collect() }

    #[test]
    fn a_tag_is_tidied_and_a_bad_one_refused() {
        assert_eq!(clean("  tax   2026 ").as_deref(), Some("tax 2026"));
        assert_eq!(clean("Счёт №5: оплачен").as_deref(), Some("Счёт №5: оплачен"));
        for bad in ["", "   ", "a\nb", "a\tb", "a,b", "a;b", "a\"b", "a*", "a?", "a\u{202E}b", "a\u{200B}", "\u{FEFF}a", "a\u{0}"] { assert_eq!(clean(bad), None, "{bad:?}"); }
        assert!(clean(&"я".repeat(MAX_LEN)).is_some());
        assert_eq!(clean(&"я".repeat(MAX_LEN + 1)), None);
        assert_eq!(clean(&" ".repeat(1 << 20)), None);
    }

    #[test]
    fn several_tags_are_typed_at_once_and_each_counts_once() {
        assert_eq!(typed("invoice, 2026; Invoice ,,"), (v(&["invoice", "2026"]), None));
        assert_eq!(typed("ok, what?, *"), (v(&["ok"]), Some("what?".into())));
        let many = (0..MAX_TAGS + 1).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        assert_eq!(typed(&many).0.len(), MAX_TAGS);
        assert_eq!(typed(&many).1, Some(MAX_TAGS.to_string()));
    }

    #[test]
    fn tags_are_compared_without_case_or_order() {
        assert!(equal(&v(&["A", "б"]), &v(&["Б", "a"])));
        assert!(!equal(&v(&["a"]), &v(&["a", "b"])));
    }

    #[test]
    fn a_search_finds_by_beginning_whole_tag_wildcard_and_name() {
        assert_eq!(query("invoice 2026"), None);
        assert_eq!(query("mytag:x"), None);
        let fits = |q: &str, name: &str, tags: &[&str]| query(q).unwrap().fits(name, &v(tags));
        assert!(fits("tag:inv", "a.pdf", &["Invoice"]));
        assert!(!fits("tag:\"inv\"", "a.pdf", &["Invoice"]));
        assert!(fits("TAG:\"tax 2026\" report", "Report.pdf", &["Tax 2026"]));
        assert!(!fits("tag:\"tax 2026\" report", "photo.jpg", &["Tax 2026"]));
        assert!(fits("tag:*voi*", "a", &["Invoice"]));
        assert!(fits("tag:", "a", &["x"]) && !fits("tag:", "a", &[]));
        assert!(fits("tag:a -tag:b", "f", &["a"]) && !fits("tag:a -tag:b", "f", &["a", "b"]));
        assert!(fits("tag:\"tax 20", "f", &["tax 20"])); // the quote is still being typed
    }

    #[test]
    fn a_row_of_the_pane_and_its_search_text_name_the_same_tag() {
        assert_eq!(asked(&asks_for("tax 2026")), Some("tax 2026"));
        assert_eq!(asked("tag:tax"), None);
        assert_eq!(asked("tag:\"a\" tag:\"b\""), None);
    }
}
