//! The manual's text: one plain file per language in `texts\`, all with the same keys (tests below). Without Windows calls.
//!
//! `~key text` a word of the window · `@app | name | what it does` · `== topic | title` then its lines:
//! `# heading`, `- point`, `> keys | what they do`, `! app | button`, anything else is a paragraph.
//! `{topbar.snip}` is the key combination as it is set on this PC (`common::shortcuts`).
use winrust_common::Lang;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line {
    Head(&'static str),
    Point(&'static str),
    Keys(&'static str, &'static str),
    Button(&'static str, &'static str),
    Text(&'static str),
}

pub struct Topic {
    pub id: &'static str,
    pub title: &'static str,
    pub lines: Vec<Line>,
}

pub struct Texts {
    words: Vec<(&'static str, &'static str)>,
    apps: Vec<(&'static str, &'static str, &'static str)>,
    pub topics: Vec<Topic>,
}

impl Texts {
    pub fn word(&self, key: &str) -> &'static str {
        self.words.iter().find(|w| w.0 == key).map_or("", |w| w.1)
    }

    /// The name of an app and what it does.
    pub fn app(&self, id: &str) -> (&'static str, &'static str) {
        self.apps.iter().find(|a| a.0 == id).map_or(("", ""), |a| (a.1, a.2))
    }
}

fn file(l: Lang) -> &'static str {
    match l {
        Lang::Ru => include_str!("../texts/ru.txt"),
        Lang::Pt => include_str!("../texts/pt.txt"),
        Lang::Ja => include_str!("../texts/ja.txt"),
        Lang::Zh => include_str!("../texts/zh.txt"),
        Lang::Es => include_str!("../texts/es.txt"),
        Lang::De => include_str!("../texts/de.txt"),
        Lang::Fr => include_str!("../texts/fr.txt"),
        Lang::Tr => include_str!("../texts/tr.txt"),
        Lang::ZhTw => include_str!("../texts/tw.txt"),
        Lang::Ko => include_str!("../texts/ko.txt"),
        Lang::Uk => include_str!("../texts/uk.txt"),
        Lang::En | Lang::Cs => include_str!("../texts/en.txt"),
    }
}

pub fn load(l: Lang) -> Texts {
    parse(file(l))
}

fn split(s: &'static str) -> (&'static str, &'static str) {
    s.split_once('|').map_or((s.trim(), ""), |(a, b)| (a.trim(), b.trim()))
}

fn parse(text: &'static str) -> Texts {
    let mut t = Texts { words: vec![], apps: vec![], topics: vec![] };
    for l in text.trim_start_matches('\u{FEFF}').lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(w) = l.strip_prefix('~') {
            t.words.push(w.split_once(' ').unwrap_or((w, "")));
        } else if let Some(a) = l.strip_prefix('@') {
            let (id, rest) = split(a);
            let (name, what) = split(rest);
            t.apps.push((id, name, what));
        } else if let Some(h) = l.strip_prefix("== ") {
            let (id, title) = split(h);
            t.topics.push(Topic { id, title, lines: vec![] });
        } else if let Some(topic) = t.topics.last_mut() {
            let (mark, rest) = l.split_once(' ').unwrap_or((l, ""));
            topic.lines.push(match mark {
                "#" => Line::Head(rest),
                "-" => Line::Point(rest),
                ">" => Line::Keys(split(rest).0, split(rest).1),
                "!" => Line::Button(split(rest).0, split(rest).1),
                _ => Line::Text(l),
            });
        }
    }
    t
}

/// Puts what `key` says in place of every `{name}`; one it does not know stays as it is.
pub fn fill(s: &str, key: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        if let Some((text, end)) = after.split_once('}').and_then(|(name, end)| Some((key(name)?, end))) {
            out.push_str(&text);
            rest = end;
        } else {
            out.push('{');
            rest = after;
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Lang; 12] = [Lang::En, Lang::Ru, Lang::Pt, Lang::Ja, Lang::Zh, Lang::Es, Lang::De, Lang::Fr, Lang::Tr, Lang::ZhTw, Lang::Ko, Lang::Uk];

    fn names(s: &str) -> Vec<&str> {
        s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|x| x.0)).collect()
    }

    /// What must be the same in every language.
    fn shape(t: &Texts) -> Vec<String> {
        let mut v: Vec<String> = t.words.iter().map(|w| format!("~{}", w.0)).chain(t.apps.iter().map(|a| format!("@{}", a.0))).collect();
        for p in &t.topics {
            v.push(format!("== {}", p.id));
            v.extend(p.lines.iter().map(|l| match l {
                Line::Head(_) => "#".to_string(),
                Line::Point(s) => format!("- {:?}", names(s)),
                Line::Keys(k, _) => format!("> {:?}", names(k)),
                Line::Button(app, _) => format!("! {app}"),
                Line::Text(s) => format!("text {:?}", names(s)),
            }));
        }
        v
    }

    #[test]
    fn every_language_has_the_same_pages() {
        let en = shape(&load(Lang::En));
        assert!(en.len() > 150);
        for l in ALL {
            let mine = shape(&load(l));
            for (a, b) in en.iter().zip(&mine) {
                assert_eq!(a, b, "{l:?}");
            }
            assert_eq!(en.len(), mine.len(), "{l:?}");
        }
    }

    #[test]
    fn nothing_is_empty_and_the_keys_exist() {
        for l in ALL {
            let t = load(l);
            assert!(t.words.iter().all(|w| !w.1.is_empty()) && t.apps.iter().all(|a| !a.1.is_empty() && !a.2.is_empty()), "{l:?}");
            for line in t.topics.iter().flat_map(|p| &p.lines) {
                let parts = match *line {
                    Line::Head(a) | Line::Point(a) | Line::Text(a) => [a, "-"],
                    Line::Keys(a, b) | Line::Button(a, b) => [a, b],
                };
                assert!(parts.iter().all(|p| !p.is_empty()), "{l:?}: {line:?}");
                for n in parts.iter().flat_map(|p| names(p)) {
                    assert!(winrust_common::shortcuts::ALL.iter().any(|a| a.id() == n), "{l:?}: no shortcut {n}");
                }
            }
        }
    }

    #[test]
    fn fills_in_the_keys() {
        let k = |n: &str| (n == "a.b").then(|| "Win+X".to_string());
        assert_eq!(fill("press {a.b}, {no} or { and {a.b}", k), "press Win+X, {no} or { and Win+X");
        assert_eq!(fill("", k), "");
    }
}
