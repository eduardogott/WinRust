//! Everything the window says: `texts\<language>.txt`, a line `key=text` each, all with the same keys (test below).
//! `crf` is a label, `crf?` its explanation, `vcodec.h264` a value.
use std::{collections::HashMap, sync::OnceLock};
use winrust_common::{Lang, lang};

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

fn parse(s: &'static str) -> HashMap<&'static str, &'static str> {
    s.trim_start_matches('\u{FEFF}').lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect()
}

/// None: there is no such text.
pub fn find(key: &str) -> Option<&'static str> {
    static TEXTS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TEXTS.get_or_init(|| parse(file(lang()))).get(key).copied()
}

pub fn say(key: &str) -> &'static str {
    find(key).unwrap_or("")
}

/// A value of a choice; numbers speak for themselves.
pub fn value(key: &str, v: &'static str) -> &'static str {
    find(&format!("{key}.{v}")).unwrap_or(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use convert_core::{opts::{FIELDS, Kind, PAGES}, presets::PRESETS};

    #[test]
    fn every_language_says_everything() {
        let en = parse(file(Lang::En));
        for l in [Lang::Ru, Lang::Pt, Lang::Ja, Lang::Zh, Lang::Es, Lang::De, Lang::Fr, Lang::Tr, Lang::ZhTw, Lang::Ko, Lang::Uk] {
            let t = parse(file(l));
            for k in en.keys() {
                assert!(t.get(k).is_some_and(|v| !v.is_empty()), "{l:?}: {k}");
            }
            assert_eq!(t.len(), en.len(), "{l:?}");
        }
    }

    #[test]
    fn every_option_has_a_name() {
        let en = parse(file(Lang::En));
        for f in &FIELDS {
            assert!(en.contains_key(f.key), "{}", f.key);
            if let Kind::Choice(v) = f.kind {
                for v in v.iter().filter(|v| v.parse::<f64>().is_err()) {
                    assert!(en.contains_key(format!("{}.{v}", f.key).as_str()), "{}.{v}", f.key);
                }
            }
        }
        for p in &PRESETS {
            assert!(en.contains_key(format!("preset.{}", p.id).as_str()), "{}", p.id);
        }
        for (_, p) in PAGES {
            assert!(en.contains_key(format!("page.{p}").as_str()), "{p}");
        }
    }
}
