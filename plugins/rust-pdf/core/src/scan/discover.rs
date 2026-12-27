//! Finding scanners in the local network: by asking all at once (mDNS, as Apple's devices do), or, when nobody answers, by
//! asking every address of the own network one after the other.
use super::{Able, Net, Request};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Found { pub address: String, pub name: String }

/// The address of this computer in its network; nothing is sent for it.
fn own() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("10.254.254.254:1").or_else(|_| s.connect("192.168.254.254:1")).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if near(ip) => Some(ip),
        _ => None,
    }
}

/// Only addresses that lead nowhere outside.
fn near(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local()
}

fn question() -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0];
    for name in ["_uscan", "_uscans"] {
        for label in [name, "_tcp", "local"] {
            q.push(label.len() as u8);
            q.extend_from_slice(label.as_bytes());
        }
        q.extend_from_slice(&[0, 0, 12, 0x80, 1]); // PTR, and the answer to this computer only
    }
    q
}

/// A name, which may point to a place before it, and where it ends.
fn name(m: &[u8], mut at: usize) -> Option<(String, usize)> {
    let (mut labels, mut end) = (Vec::new(), None);
    for _ in 0..64 {
        let n = *m.get(at)? as usize;
        if n & 0xC0 == 0xC0 {
            end = end.or(Some(at + 2));
            at = (n & 0x3F) << 8 | *m.get(at + 1)? as usize;
        } else if n == 0 {
            return Some((labels.join("."), end.unwrap_or(at + 1)));
        } else {
            labels.push(String::from_utf8_lossy(m.get(at + 1..at + 1 + n)?).into_owned());
            at += 1 + n;
        }
    }
    None
}

/// Port, whether it is https, and the name of the device. None: no answer to the question.
fn answer(m: &[u8]) -> Option<(Option<u16>, bool, Option<String>)> {
    let two = |at: usize| Some(u16::from_be_bytes([*m.get(at)?, *m.get(at + 1)?]) as usize);
    let mut at = 12;
    for _ in 0..two(4)? {
        at = name(m, at)?.1 + 4;
    }
    let (mut port, mut plain, mut model, mut instance, mut ours) = (None, None, None, None, false);
    for _ in 0..two(6)? + two(8)? + two(10)? {
        let Some((who, p)) = name(m, at) else { break };
        let (Some(kind), Some(len)) = (two(p), two(p + 8)) else { break };
        let Some(data) = m.get(p + 10..p + 10 + len) else { break };
        at = p + 10 + len;
        let who = who.to_ascii_lowercase();
        if !who.contains("_uscan") {
            continue;
        }
        ours = true;
        let safe = who.contains("_uscans");
        match kind {
            12 => instance = name(m, p + 10).and_then(|(n, _)| Some(n.split("._uscan").next()?.to_string())).or(instance),
            33 if len >= 6 => if safe { port = two(p + 14).map(|p| p as u16) } else { plain = two(p + 14).map(|p| p as u16) },
            16 => {
                let mut d = data;
                while let Some((n, r)) = d.split_first() {
                    let (one, rest) = r.split_at((*n as usize).min(r.len()));
                    if let Some(v) = one.strip_prefix(b"ty=") {
                        model = Some(String::from_utf8_lossy(v).into_owned());
                    }
                    d = rest;
                }
            }
            _ => {}
        }
    }
    let label = model.or(instance).map(|n| n.chars().filter(|c| !c.is_control()).take(100).collect());
    ours.then(|| match (port, plain) { (Some(p), _) => (Some(p), true, label), (_, p) => (p, false, label) })
}

/// Asks all scanners to call out, for so long.
pub fn look(wait: Duration, stop: &dyn Fn() -> bool, found: &dyn Fn(Found)) {
    let mut sockets = Vec::new();
    for from in [Some(Ipv4Addr::UNSPECIFIED), own()].into_iter().flatten() {
        if let Ok(s) = UdpSocket::bind((from, 0)) {
            let _ = s.set_read_timeout(Some(Duration::from_millis(100)));
            sockets.push(s);
        }
    }
    let (from, mut buf, mut asked) = (Instant::now(), vec![0; 9000], 0);
    let mut seen: BTreeMap<Ipv4Addr, ()> = BTreeMap::new();
    while from.elapsed() < wait && !stop() && !sockets.is_empty() {
        if asked < 2 && from.elapsed() >= wait / 2 * asked {
            asked += 1;
            sockets.iter().for_each(|s| _ = s.send_to(&question(), "224.0.0.251:5353"));
        }
        for s in &sockets {
            let Ok((n, SocketAddr::V4(who))) = s.recv_from(&mut buf) else { continue };
            let ip = *who.ip();
            let Some((port, safe, label)) = answer(&buf[..n]).filter(|_| near(ip)) else { continue };
            if seen.insert(ip, ()).is_none() {
                let address = match (safe, port) {
                    (_, None) => ip.to_string(),
                    (true, Some(443)) => format!("https://{ip}"),
                    (true, Some(p)) => format!("https://{ip}:{p}"),
                    (false, Some(p)) => format!("http://{ip}:{p}"),
                };
                found(Found { address, name: label.unwrap_or_else(|| ip.to_string()) });
            }
        }
    }
}

/// Asks the 254 addresses of the own network. Only on request: a guarded network may take it for something else.
pub fn sweep(net: &dyn Net, stop: &(dyn Fn() -> bool + Sync), found: &(dyn Fn(Found) + Sync)) {
    let Some(me) = own() else { return };
    let [a, b, c, _] = me.octets();
    let left: Mutex<Vec<Ipv4Addr>> = Mutex::new((1..=254).map(|d| Ipv4Addr::new(a, b, c, d)).filter(|ip| *ip != me).collect());
    std::thread::scope(|s| {
        for _ in 0..32 {
            s.spawn(|| {
                while let Some(ip) = Some(()).filter(|_| !stop()).and_then(|_| left.lock().unwrap_or_else(|e| e.into_inner()).pop()) {
                    if let Some(f) = one(net, ip, [443, 80]) {
                        found(f);
                    }
                }
            });
        }
    });
}

/// Whether a scanner is at this address.
pub(super) fn one(net: &dyn Net, ip: Ipv4Addr, ports: [u16; 2]) -> Option<Found> {
    let open = |p: u16| TcpStream::connect_timeout(&SocketAddr::from((ip, p)), Duration::from_millis(350)).is_ok();
    ["https", "http"].into_iter().zip(ports).filter(|(_, p)| open(*p)).find_map(|(scheme, port)| {
        let address = if [443, 80].contains(&port) { format!("{scheme}://{ip}") } else { format!("{scheme}://{ip}:{port}") };
        let url = format!("{address}/eSCL/ScannerCapabilities");
        let a = net.send(&Request { method: "GET", url: &url, host: None, body: "", connect: Duration::from_secs(1), answer: Duration::from_secs(4), most: 1 << 20 }).ok()?;
        // one that is switched off is worth knowing too: it says so when it is chosen
        let name = match a.code {
            200 => Able::read(&String::from_utf8_lossy(&a.body))?.name,
            503 => ip.to_string(),
            _ => return None,
        };
        Some(Found { address, name: if name.is_empty() { ip.to_string() } else { name } })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_scanners_are_understood() {
        assert_eq!(answer(&question()), None);
        let mut m = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 2];
        let put = |m: &mut Vec<u8>, s: &str| s.split('.').for_each(|l| { m.push(l.len() as u8); m.extend(l.as_bytes()) });
        put(&mut m, "_uscans._tcp.local");
        m.push(0);
        m.extend([0, 12, 0, 1, 0, 0, 0, 9]);
        m.extend([0, 7, 4, b'O', b'f', b'f', b'i', 0xC0, 12]); // Offi._uscans._tcp.local
        let instance = 12 + 20 + 10;
        for (kind, data) in [(33u8, vec![0, 0, 0, 0, 0x20, 0xFB, 0]), (16, b"\x05rs=eS\x09ty=HP 123".to_vec())] {
            m.extend([0xC0, instance as u8, 0, kind, 0, 1, 0, 0, 0, 9, 0, data.len() as u8]);
            m.extend(data);
        }
        assert_eq!(answer(&m), Some((Some(0x20FB), true, Some("HP 123".into()))));
        (0..m.len()).for_each(|n| _ = answer(&m[..n]));
        // a name that points to itself
        assert_eq!(name(&[0xC0, 0], 0), None);
        assert!(near(Ipv4Addr::new(192, 168, 1, 9)) && !near(Ipv4Addr::new(8, 8, 8, 8)));
    }
}
