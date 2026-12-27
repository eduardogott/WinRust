//! Looking for words in a text, in any case unless told otherwise.

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct How { pub case: bool, pub word: bool }

const MOST: usize = 20_000;

fn fold(c: char, case: bool) -> char {
    // one letter for one, so that places stay right; `İ` and its like keep their first letter
    if case { c } else { c.to_lowercase().next().unwrap_or(c) }
}

/// Where `wanted` stands, from the first place to the last.
pub fn find(text: &str, wanted: &str, how: How) -> Vec<(usize, usize)> {
    let w: Vec<char> = wanted.chars().map(|c| fold(c, how.case)).collect();
    let Some(&first) = w.first() else { return Vec::new() };
    let mut out = Vec::new();
    let mut from = 0;
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    'next: for (i, c) in text.char_indices() {
        if i < from || fold(c, how.case) != first { continue }
        let mut rest = text[i..].char_indices();
        for x in &w {
            if rest.next().is_none_or(|(_, c)| fold(c, how.case) != *x) { continue 'next }
        }
        let end = rest.next().map_or(text.len(), |(n, _)| i + n);
        if how.word && (letter(text[..i].chars().next_back()) && letter(Some(first)) || letter(text[end..].chars().next()) && letter(w.last().copied())) { continue }
        out.push((i, end));
        from = end;
        if out.len() == MOST { break }
    }
    out
}

/// A piece of the text around a hit, on one line: (the piece, where the hit is in it).
pub fn around(text: &str, hit: (usize, usize)) -> (String, (usize, usize)) {
    let line = text[..hit.0].rfind('\n').map_or(0, |n| n + 1);
    let end = text[hit.1..].find('\n').map_or(text.len(), |n| hit.1 + n);
    let from = text[line..hit.0].char_indices().rev().nth(29).map_or(line, |(n, _)| line + n);
    let to = text[hit.1..end].char_indices().nth(80).map_or(end, |(n, _)| hit.1 + n);
    let head = if from > line { "…" } else { "" };
    let s = format!("{head}{}{}", &text[from..to], if to < end { "…" } else { "" }).replace(['\t', '\r'], " ");
    let at = hit.0 - from + head.len();
    (s, (at, at + hit.1 - hit.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_in_any_case_and_whole_words() {
        let any = How::default();
        assert_eq!(find("Straße strasse ÉTÉ été", "été", any), [(16, 21), (22, 27)]);
        assert_eq!(find("aaaa", "aa", any), [(0, 2), (2, 4)]);
        assert_eq!(find("cat concat cat_ (cat)", "cat", How { word: true, case: true }), [(0, 3), (17, 20)]);
        assert!(find("a", "", any).is_empty() && find("Ab", "ab", How { case: true, word: false }).is_empty());
        let t = format!("x\n{} here {}", "é".repeat(50), "z".repeat(200));
        let hit = find(&t, "here", any)[0];
        let (s, at) = around(&t, hit);
        assert_eq!(&s[at.0..at.1], "here");
        assert!(s.starts_with('…') && s.ends_with('…'));
    }
}
