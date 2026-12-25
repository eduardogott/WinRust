//! What the window and its administrator copy say to each other: plain lines through a pipe. Pure.
use crate::left::{Item, Kind};

pub const MAX_ITEMS: usize = 1000;
const KINDS: [(char, Kind); 7] = [('F', Kind::Folder), ('M', Kind::Menu), ('L', Kind::Link), ('K', Kind::Key), ('V', Kind::Value), ('S', Kind::Service), ('T', Kind::Task)];

/// None when a text holds a character the lines are split at: such an item cannot be passed on unchanged.
pub fn encode(items: &[Item]) -> Option<String> {
    let mut s = String::new();
    for i in items {
        if i.path.contains(['\t', '\n', '\r', '\0']) || i.value.contains(['\t', '\n', '\r', '\0']) {
            return None;
        }
        let c = KINDS.iter().find(|k| k.1 == i.kind)?.0;
        s += &format!("{c}\t{}\t{}\n", i.path, i.value);
    }
    Some(s)
}

/// The whole list or nothing.
pub fn decode(s: &str) -> Option<Vec<Item>> {
    let items: Option<Vec<Item>> = s.split_terminator('\n').map(|l| {
        let mut f = l.split('\t');
        let (kind, path, value) = (f.next()?, f.next()?, f.next()?);
        let kind = KINDS.iter().find(|k| k.0.to_string() == kind)?.1;
        let whole = f.next().is_none() && !path.is_empty() && !l.contains(['\r', '\0']) && (value.is_empty() || kind == Kind::Value);
        whole.then(|| Item { kind, path: path.into(), value: value.into() })
    }).collect();
    items.filter(|v| !v.is_empty() && v.len() <= MAX_ITEMS)
}

/// Which items to go on with ("101"): one digit for each, or nothing at all.
pub fn mask(s: &str, len: usize) -> Option<Vec<bool>> {
    (s.len() == len && s.bytes().all(|b| b == b'0' || b == b'1')).then(|| s.bytes().map(|b| b == b'1').collect())
}

pub fn unmask(m: &[bool]) -> String {
    m.iter().map(|&b| if b { '1' } else { '0' }).collect()
}

/// One line for each item: empty when it is gone, else why it is not.
pub fn results(v: &[Result<(), String>]) -> String {
    v.iter().map(|r| r.as_ref().err().map_or(String::new(), |e| if e.is_empty() { "?".into() } else { e.replace(['\r', '\n'], " ") }) + "\n").collect()
}

pub fn read_results(s: &str, len: usize) -> Option<Vec<Result<(), String>>> {
    let v: Vec<_> = s.split_terminator('\n').map(|l| if l.is_empty() { Ok(()) } else { Err(l.chars().take(500).collect()) }).collect();
    (v.len() == len).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_arrives_as_it_was_sent() {
        let v = vec![Item::new(Kind::Folder, r"C:\Program Files\Foo — ü"), Item { value: "Foo Tray".into(), ..Item::new(Kind::Value, r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run") }, Item::new(Kind::Task, r"\Foo")];
        assert_eq!(decode(&encode(&v).unwrap()), Some(v));
        assert_eq!(encode(&[Item::new(Kind::Key, "a\nF\tC:\\x")]), None);
        for bad in ["", "\n", "F", "F\t\t\n", "X\ta\t\n", "F\ta\tb\n", "F\ta\t\tc\n", "F\ta\t\nF", "FF\ta\t\n", "F\ta\t\r\n"] {
            assert_eq!(decode(bad), None, "{bad:?}");
        }
        assert_eq!(decode(&"F\ta\t\n".repeat(MAX_ITEMS + 1)), None);
    }

    #[test]
    fn answers_fit_the_list() {
        assert_eq!(mask("101", 3), Some(vec![true, false, true]));
        assert!(mask("10", 3).is_none() && mask("10x", 3).is_none() && mask("", 1).is_none());
        assert_eq!(unmask(&[true, false]), "10");
        let r = vec![Ok(()), Err("in\nuse".to_string()), Err(String::new())];
        assert_eq!(read_results(&results(&r), 3), Some(vec![Ok(()), Err("in use".into()), Err("?".into())]));
        assert_eq!(read_results("\n", 2), None);
    }
}
