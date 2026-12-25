//! Connections put together by program, then filtered and sorted for the two lists. Pure.
use super::{addr, table::Conn};
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    net::IpAddr,
};

/// Who a pid is.
#[derive(Clone, Default, Debug)]
pub struct Owner {
    pub name: String,
    pub path: Option<String>,
    /// The services inside a svchost.exe, by their display names; empty for a program.
    pub services: String,
}

#[derive(Clone, Debug)]
pub struct Program {
    /// The same from one refresh to the next: the selection holds on to it.
    pub key: String,
    pub name: String,
    pub path: Option<String>,
    pub conns: Vec<Conn>,
    /// (received, sent) bytes per second; None when Windows does not tell us (no administrator rights).
    pub rate: Option<(u64, u64)>,
}

/// The names of the addresses at the other end, as far as they are known.
pub type Hosts = HashMap<IpAddr, String>;

/// One program per exe, and per service for svchost.exe. `rates` is bytes per second by pid.
pub fn group(conns: &[Conn], owners: &HashMap<u32, Owner>, rates: Option<&HashMap<u32, (u64, u64)>>) -> Vec<Program> {
    let mut all: Vec<Program> = vec![];
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut counted = HashSet::new();
    let unknown = Owner::default();
    for c in conns {
        let o = owners.get(&c.pid).unwrap_or(&unknown);
        let name = match (o.name.as_str(), o.services.as_str()) {
            ("", _) => format!("PID {}", c.pid),
            (name, "") => name.to_string(),
            (name, services) => format!("{services} ({name})"),
        };
        let key = format!("{}|{}", o.path.as_deref().unwrap_or(&name), o.services).to_lowercase();
        let i = *at.entry(key.clone()).or_insert_with(|| {
            all.push(Program { key, name, path: o.path.clone(), conns: vec![], rate: rates.map(|_| (0, 0)) });
            all.len() - 1
        });
        all[i].conns.push(*c);
        if let (Some(sum), Some(&(down, up))) = (&mut all[i].rate, rates.and_then(|r| r.get(&c.pid))) {
            if counted.insert(c.pid) {
                *sum = (sum.0.saturating_add(down), sum.1.saturating_add(up));
            }
        }
    }
    all
}

/// A row of the program list: a program, and those of its connections that pass the filter.
#[derive(Clone, PartialEq, Debug)]
pub struct Shown {
    pub program: usize,
    pub conns: Vec<usize>,
}

pub fn proto(c: &Conn) -> &'static str {
    match (c.tcp, c.v6) {
        (true, false) => "TCP",
        (true, true) => "TCPv6",
        (false, false) => "UDP",
        (false, true) => "UDPv6",
    }
}

fn words_of(c: &Conn, hosts: &Hosts) -> String {
    let mut s = format!("{} {}", proto(c), addr::port_text(c.local.port()));
    if let Some(r) = c.remote {
        s += &format!(" {r} {} {}", addr::service(r.port()).unwrap_or(""), hosts.get(&r.ip()).map_or("", String::as_str));
    }
    s.to_lowercase()
}

/// What passes the filter: every word of `needle` is in the program's name or path, or in the connection itself.
/// `internet`: only connections to an address out on the internet.
pub fn view(programs: &[Program], needle: &str, internet: bool, hosts: &Hosts) -> Vec<Shown> {
    let needle = needle.to_lowercase();
    programs
        .iter()
        .enumerate()
        .filter_map(|(program, p)| {
            let title = format!("{} {}", p.name, p.path.as_deref().unwrap_or("")).to_lowercase();
            let left: Vec<&str> = needle.split_whitespace().filter(|word| !title.contains(word)).collect();
            let pass = |c: &Conn| {
                if internet && !c.remote.is_some_and(|r| addr::internet(r.ip())) {
                    return false;
                }
                left.is_empty() || {
                    let own = words_of(c, hosts);
                    left.iter().all(|word| own.contains(word))
                }
            };
            let conns: Vec<usize> = p.conns.iter().enumerate().filter(|(_, c)| pass(c)).map(|(i, _)| i).collect();
            (!conns.is_empty()).then_some(Shown { program, conns })
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ProgCol {
    Name,
    Count,
    Down,
    Up,
    Firewall,
    Path,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ConnCol {
    Proto,
    Remote,
    Port,
    Host,
    State,
    Local,
}

/// Numbers with the largest first are what a click on such a column is for.
pub fn starts_descending(c: ProgCol) -> bool {
    matches!(c, ProgCol::Count | ProgCol::Down | ProgCol::Up | ProgCol::Firewall)
}

fn turned(o: Ordering, down: bool) -> Ordering {
    if down { o.reverse() } else { o }
}

pub fn sort_programs(programs: &[Program], rows: &mut [Shown], by: ProgCol, down: bool, blocked: impl Fn(&Program) -> bool) {
    let name = |s: &Shown| (programs[s.program].name.to_lowercase(), &programs[s.program].key);
    let rate = |s: &Shown| programs[s.program].rate.unwrap_or_default();
    rows.sort_by(|a, b| {
        let (pa, pb) = (&programs[a.program], &programs[b.program]);
        let o = match by {
            ProgCol::Name => Ordering::Equal,
            ProgCol::Count => a.conns.len().cmp(&b.conns.len()),
            ProgCol::Down => rate(a).0.cmp(&rate(b).0),
            ProgCol::Up => rate(a).1.cmp(&rate(b).1),
            ProgCol::Firewall => blocked(pa).cmp(&blocked(pb)),
            ProgCol::Path => pa.path.as_ref().map(|p| p.to_lowercase()).cmp(&pb.path.as_ref().map(|p| p.to_lowercase())),
        };
        turned(o, down).then_with(|| turned(name(a).cmp(&name(b)), down && by == ProgCol::Name))
    });
}

/// Sorts one program's connections; the order does not jump between two refreshes when the column's values are equal.
pub fn sort_conns(conns: &[Conn], rows: &mut [usize], by: ConnCol, down: bool, hosts: &Hosts) {
    let ip = |c: &Conn| c.remote.map(|r| r.ip());
    let port = |c: &Conn| c.remote.map(|r| r.port());
    let host = |c: &Conn| ip(c).and_then(|i| hosts.get(&i)).map(|h| h.to_lowercase());
    // an empty cell is last whichever way the column goes
    let rank = |c: &Conn| match by {
        ConnCol::Remote | ConnCol::Port => c.remote.is_none(),
        ConnCol::Host => host(c).is_none(),
        _ => false,
    };
    rows.sort_by(|&a, &b| {
        let (a, b) = (&conns[a], &conns[b]);
        let o = match by {
            ConnCol::Proto => proto(a).cmp(proto(b)),
            ConnCol::Remote => ip(a).cmp(&ip(b)),
            ConnCol::Port => port(a).cmp(&port(b)),
            ConnCol::Host => host(a).cmp(&host(b)),
            ConnCol::State => a.state.cmp(&b.state),
            ConnCol::Local => a.local.cmp(&b.local),
        };
        rank(a).cmp(&rank(b)).then(turned(o, down)).then_with(|| (a.remote.is_none(), a.remote, a.local, a.tcp).cmp(&(b.remote.is_none(), b.remote, b.local, b.tcp)))
    });
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
