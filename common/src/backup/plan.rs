//! What a backup holds and what restoring it would change, before anything is written.
use super::{Loaded, Roots, Row, Topic, disk::Raw, format, kinds::Kind, topics::{self, TOPICS}, table::ROWS};

/// What a row holds on this PC.
#[derive(Clone, Debug, PartialEq)]
pub enum Now {
    /// None: the default.
    Is(Option<String>),
    /// There is something we cannot read or keep: a restore leaves it alone.
    Odd,
}

impl Roots {
    pub(super) fn now(&self, r: &Row) -> Now {
        let bytes = match self.raw(r.at) {
            Ok(Raw::Missing) => return Now::Is(None),
            Ok(Raw::Dword(v)) => return Now::Is(r.kind.clean(&v.to_string())),
            Ok(Raw::Bytes(b)) => b,
            Err(_) => return Now::Odd,
        };
        if r.at.base == super::Base::Shared && bytes.trim_ascii().is_empty() {
            return Now::Is(None); // how a shared file goes back to its default, see disk.rs
        }
        match (r.kind.read(&bytes, &self.profile), r.kind) {
            (Some(v), _) => Now::Is(Some(v)),
            // junk in place of one word or number is the default to the program that reads it; so is a file without our keys
            (None, Kind::Num(..) | Kind::Word(_) | Kind::Clock) => Now::Is(None),
            (None, Kind::Keys(keys) | Kind::KeyPaths(keys)) => {
                let holds = std::str::from_utf8(&bytes).map_or(true, |t| t.lines().any(|l| l.split_once('=').is_some_and(|(k, _)| keys.contains(&k.trim()))));
                if holds { Now::Odd } else { Now::Is(None) }
            }
            (None, _) => Now::Odd,
        }
    }
}

/// A backup ready to be written.
pub struct Saved {
    pub text: String,
    /// Settings in it that are not at their default.
    pub count: usize,
    /// Rows left out because their file cannot be read as text of the expected kind.
    pub left_out: Vec<&'static str>,
}

/// The present state, as a backup. `about`: lines for the reader at its top.
pub fn collect(roots: &Roots, personal: bool, about: &[String]) -> Saved {
    let (values, left_out) = state(roots, personal);
    let count = values.iter().filter(|(_, v)| v.is_some()).count();
    Saved { text: format::text(&super::today(), about, &values, &[]), count, left_out }
}

pub(super) fn state(roots: &Roots, personal: bool) -> (format::Values, Vec<&'static str>) {
    let (mut values, mut odd) = (vec![], vec![]);
    for r in ROWS.iter().filter(|r| personal || !topics::topic(r.topic).is_some_and(|t| t.class.personal())) {
        match roots.now(r) {
            Now::Is(v) => values.push((r, v)),
            Now::Odd => odd.push(r.id),
        }
    }
    (values, odd)
}

#[derive(Clone, Debug)]
pub struct Change {
    pub row: &'static Row,
    pub now: Option<String>,
    pub then: Option<String>,
}

/// What restoring a topic would change.
#[derive(Debug)]
pub struct Offer {
    pub topic: &'static Topic,
    pub changes: Vec<Change>,
}

/// The topics of the file that differ from this PC, in the order of the page, and the rows a restore leaves alone.
pub fn offers(roots: &Roots, file: &Loaded) -> (Vec<Offer>, Vec<&'static str>) {
    let (mut out, mut odd) = (vec![], vec![]);
    for topic in TOPICS {
        let mut changes = vec![];
        for (row, then) in file.values.iter().filter(|(r, _)| r.topic == topic.id) {
            match roots.now(row) {
                Now::Is(now) if now != *then => changes.push(Change { row, now, then: then.clone() }),
                Now::Is(_) => {}
                Now::Odd => odd.push(row.id),
            }
        }
        if !changes.is_empty() {
            out.push(Offer { topic, changes });
        }
    }
    (out, odd)
}

/// A value in a few words: itself, or how many lines it has.
pub fn value_text(v: Option<&str>) -> String {
    match v {
        None => "—".into(),
        Some("") => "\"\"".into(),
        Some(v) if v.lines().count() > 1 => crate::tf!("строк: {}", "{} lines", pt: "{} linhas", es: "{} líneas", de: "{} Zeilen", fr: "{} lignes", tw: "{} 行", uk: "рядків: {}", v.lines().count()),
        Some(v) if v.chars().count() > 60 => v.chars().take(59).chain(['…']).collect(),
        Some(v) => v.into(),
    }
}

impl Offer {
    /// "speed: — → 2 · delay: 0 → 1".
    pub fn text(&self) -> String {
        let one = |c: &Change| {
            let name = c.row.id.strip_prefix(self.topic.id).unwrap_or(c.row.id).trim_start_matches('.');
            let what = format!("{} → {}", value_text(c.now.as_deref()), value_text(c.then.as_deref()));
            if name.is_empty() || self.changes.len() == 1 && c.row.id == self.topic.id { what } else { format!("{name}: {what}") }
        };
        self.changes.iter().map(one).collect::<Vec<_>>().join(" · ")
    }

    /// The lines the file would add: the programs, folders and addresses to show before they are taken.
    pub fn added(&self) -> Vec<String> {
        let mut out = vec![];
        for c in &self.changes {
            let now: Vec<&str> = c.now.as_deref().unwrap_or("").lines().collect();
            out.extend(c.then.as_deref().unwrap_or("").lines().filter(|l| !l.trim().is_empty() && !now.contains(l)).map(str::to_string));
        }
        out
    }
}
