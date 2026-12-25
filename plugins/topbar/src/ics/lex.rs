//! An iCalendar file (RFC 5545) into events, as they are written there. Pure. The text is somebody else's: whatever it
//! holds, the work and the memory stay within the limits below, and a part that cannot be read is left out.

use super::{rule::{Rule, rule}, time::{Stamp, Zone, duration, offset, stamp}};

pub(crate) const MAX_EVENTS: usize = 20_000;
const MAX_LINE: usize = 64 * 1024; // of an unfolded line; the rest of it is dropped
const MAX_TITLE: usize = 200;
const MAX_LIST: usize = 5_000; // dates in one event's EXDATE and RDATE
const MAX_ZONES: usize = 200;
const MAX_ONSETS: usize = 400; // STANDARD and DAYLIGHT parts of one zone

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Event {
    pub(super) uid: String,
    pub(super) title: String,
    pub(super) start: Option<Stamp>,
    pub(super) end: Option<Stamp>,
    pub(super) lasts: Option<i64>, // DURATION in seconds
    pub(super) rule: Option<Rule>,
    pub(super) extra: Vec<Stamp>, // RDATE
    pub(super) except: Vec<Stamp>, // EXDATE
    pub(super) replaces: Option<Stamp>, // RECURRENCE-ID: this is that one time of the event with the same UID, changed
    pub(super) cancelled: bool,
}

/// A STANDARD or DAYLIGHT part of a VTIMEZONE: from `start` (and each year by `rule`) the clocks are `to` ahead of UTC.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Onset {
    pub(super) start: Option<Stamp>,
    pub(super) rule: Option<Rule>,
    pub(super) from: i32,
    pub(super) to: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct ZoneDef {
    pub(super) name: String,
    pub(super) onsets: Vec<Onset>, // empty: the file only names the zone
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct File {
    pub(super) events: Vec<Event>,
    pub(super) zones: Vec<ZoneDef>,
    pub(super) cut: bool, // more events than are kept
}

impl File {
    /// The number of a zone name, noted on first sight.
    fn zone(&mut self, name: &str) -> Zone {
        let name = name.trim();
        if let Some(i) = self.zones.iter().position(|z| z.name == name) {
            return Zone::Named(i as u16);
        }
        if name.is_empty() || self.zones.len() >= MAX_ZONES {
            return Zone::Local;
        }
        self.zones.push(ZoneDef { name: name.into(), onsets: vec![] });
        Zone::Named(self.zones.len() as u16 - 1)
    }

    fn stamp(&mut self, value: &str, params: &str) -> Option<Stamp> {
        let zone = param(params, "TZID").map_or(Zone::Local, |z| self.zone(&z));
        stamp(value, zone)
    }
}

/// The lines of the file with the folded ones joined: a line that starts with a space or a tab goes on with the last one.
fn unfold(text: &str, mut each: impl FnMut(&str)) {
    let mut whole = String::new();
    for l in text.split('\n') {
        let l = l.strip_suffix('\r').unwrap_or(l);
        if let Some(more) = l.strip_prefix([' ', '\t']) {
            if whole.len() + more.len() <= MAX_LINE {
                whole.push_str(more);
            }
            continue;
        }
        if !whole.is_empty() {
            each(&whole);
        }
        whole.clear();
        if l.len() <= MAX_LINE {
            whole.push_str(l);
        }
    }
    if !whole.is_empty() {
        each(&whole);
    }
}

/// `NAME;PARAM=x;OTHER="a:b":value` into its name, parameters and value: a ':' or ';' in quotes separates nothing.
fn split(line: &str) -> Option<(&str, &str, &str)> {
    let mut quoted = false;
    let colon = line.char_indices().find(|&(_, c)| {
        quoted ^= c == '"';
        c == ':' && !quoted
    })?.0;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let (name, params) = head.split_once(';').unwrap_or((head, ""));
    Some((name, params, value))
}

fn param(params: &str, name: &str) -> Option<String> {
    let mut quoted = false;
    params.split(|c| {
        quoted ^= c == '"';
        c == ';' && !quoted
    }).filter_map(|p| p.split_once('=')).find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim_matches('"').to_string())
}

/// `\n`, `\,`, `\;` and `\\` of a TEXT value; line ends and controls become spaces: a title is one line.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        let c = match c {
            '\\' => match chars.next() {
                Some('n' | 'N') | None => ' ',
                Some(c) => c,
            },
            c => c,
        };
        out.push(if c.is_control() { ' ' } else { c });
    }
    out.trim().chars().take(MAX_TITLE).collect()
}

#[derive(PartialEq)]
enum In {
    Nothing,
    Event,
    Zone,
    Onset,
}

pub(super) fn parse(text: &str) -> File {
    let mut f = File::default();
    let mut at = In::Nothing;
    let mut inner = 0usize; // parts inside an event that are not read (an alarm has a duration and a text of its own)
    let (mut ev, mut zone, mut on) = (Event::default(), ZoneDef::default(), Onset::default());
    unfold(text.trim_start_matches('\u{feff}'), |line| {
        let Some((name, params, value)) = split(line) else { return };
        let name = name.trim().to_ascii_uppercase();
        if name == "BEGIN" || name == "END" {
            let part = value.trim().to_ascii_uppercase();
            match (name.as_str(), &at, part.as_str()) {
                ("BEGIN", In::Event, _) => inner += 1,
                ("END", In::Event, _) if inner > 0 => inner -= 1,
                ("END", In::Event, _) => {
                    let ev = std::mem::take(&mut ev);
                    if ev.start.is_some() {
                        if f.events.len() < MAX_EVENTS { f.events.push(ev) } else { f.cut = true }
                    }
                    at = In::Nothing;
                }
                ("BEGIN", In::Nothing, "VEVENT") => (ev, at) = (Event::default(), In::Event),
                ("BEGIN", In::Nothing, "VTIMEZONE") => (zone, at) = (ZoneDef::default(), In::Zone),
                ("BEGIN", In::Zone, "STANDARD" | "DAYLIGHT") => (on, at) = (Onset::default(), In::Onset),
                ("END", In::Onset, "STANDARD" | "DAYLIGHT") => {
                    if on.start.is_some() && zone.onsets.len() < MAX_ONSETS {
                        zone.onsets.push(std::mem::take(&mut on));
                    }
                    at = In::Zone;
                }
                ("END", In::Zone, "VTIMEZONE") => {
                    if let Zone::Named(i) = f.zone(&zone.name) {
                        f.zones[i as usize].onsets = std::mem::take(&mut zone.onsets);
                    }
                    at = In::Nothing;
                }
                _ => {}
            }
            return;
        }
        match at {
            In::Event if inner == 0 => property(&mut f, &mut ev, &name, params, value),
            In::Zone if name == "TZID" => zone.name = value.trim().to_string(),
            In::Onset => match name.as_str() {
                "DTSTART" => on.start = stamp(value, Zone::Local),
                "RRULE" => on.rule = rule(value, Zone::Local),
                "TZOFFSETFROM" => on.from = offset(value).unwrap_or(0),
                "TZOFFSETTO" => on.to = offset(value).unwrap_or(0),
                _ => {}
            },
            _ => {}
        }
    });
    f
}

fn property(f: &mut File, ev: &mut Event, name: &str, params: &str, value: &str) {
    match name {
        "UID" => ev.uid = value.trim().chars().take(MAX_TITLE * 2).collect(),
        "SUMMARY" => ev.title = unescape(value),
        "STATUS" => ev.cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
        "DTSTART" => ev.start = f.stamp(value, params),
        "DTEND" => ev.end = f.stamp(value, params),
        "DURATION" => ev.lasts = duration(value),
        "RECURRENCE-ID" => ev.replaces = f.stamp(value, params),
        "RRULE" => ev.rule = ev.rule.take().or_else(|| rule(value, Zone::Local)),
        "EXDATE" | "RDATE" => {
            let list: Vec<Stamp> = value.split(',').take(MAX_LIST).filter_map(|v| f.stamp(v.split('/').next()?, params)).collect(); // a period: its start
            let into = if name == "EXDATE" { &mut ev.except } else { &mut ev.extra };
            into.extend(list.into_iter().take(MAX_LIST.saturating_sub(into.len())));
        }
        _ => {}
    }
}
