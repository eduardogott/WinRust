//! Names for the addresses. Only what Windows already looked up for the programs themselves (its DNS cache), so watching
//! sends nothing. One address can be asked for in the DNS on the user's request.
use super::{addr::plain, model::Hosts};
use std::{
    collections::{HashMap, HashSet},
    ffi::c_void,
    net::IpAddr,
    ptr::null_mut,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    NetworkManagement::Dns::*,
    System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
};
use windows::core::PCWSTR;
use winrust_common::t;
use winrust_gui::gui::w;

/// One row of DnsGetCacheDataTable; the call is not documented, `ipconfig /displaydns` uses it.
#[repr(C)]
struct CacheRow {
    next: *mut CacheRow,
    name: *mut u16,
    kind: u16,
    length: u16,
    flags: u32,
}

type GetCache = unsafe extern "system" fn(*mut *mut CacheRow) -> i32;

const MAX: usize = 4096; // addresses remembered
const MAX_ROWS: usize = 50_000; // names read from the cache
/// A blocklist in the hosts file fills the cache with thousands of names: what this time does not cover waits for the next look.
const AT_MOST: Duration = Duration::from_millis(200);

/// (name, record type) of what is in the cache. Empty when Windows has no such call.
fn cached() -> Vec<(String, u16)> {
    let call = unsafe {
        let dll = LoadLibraryExW(w("dnsapi.dll").as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if dll.is_null() {
            return vec![];
        }
        // never freed: the dll stays loaded as long as this program runs anyway
        GetProcAddress(dll, c"DnsGetCacheDataTable".as_ptr().cast())
    };
    let Some(call) = call else { return vec![] };
    let call: GetCache = unsafe { std::mem::transmute(call) };
    let (mut all, mut row) = (vec![], null_mut::<CacheRow>());
    unsafe {
        if call(&mut row) == 0 {
            return all;
        }
        while !row.is_null() {
            let r = std::ptr::read(row);
            if !r.name.is_null() {
                if all.len() < MAX_ROWS {
                    all.push((PCWSTR(r.name).to_string().unwrap_or_default(), r.kind));
                }
                DnsFree(r.name.cast(), DnsFreeFlat);
            }
            DnsFree(row.cast(), DnsFreeFlat);
            row = r.next;
        }
    }
    all
}

/// A DnsQuery; `f` gets every record of the answer.
fn query(name: &str, kind: u16, options: u32, mut f: impl FnMut(&DNS_RECORDW)) {
    let mut first: *mut DNS_RECORDA = null_mut();
    unsafe {
        if DnsQuery_W(w(name).as_ptr(), kind, options, null_mut(), &mut first, null_mut()) == 0 {
            let mut r = first.cast::<DNS_RECORDW>();
            while !r.is_null() {
                f(&*r);
                r = (*r).pNext;
            }
        }
        if !first.is_null() {
            DnsFree(first.cast::<c_void>(), DnsFreeRecordList);
        }
    }
}

fn address(r: &DNS_RECORDW) -> Option<IpAddr> {
    unsafe {
        match r.wType {
            DNS_TYPE_A => Some(IpAddr::from(r.Data.A.IpAddress.to_ne_bytes())),
            DNS_TYPE_AAAA => Some(plain(IpAddr::from(r.Data.AAAA.Ip6Address.IP6Byte))),
            _ => None,
        }
    }
}

/// The names behind one address. Many sites share an address: which one a program meant is not known, so all are kept.
#[derive(Default)]
pub struct Names {
    known: HashMap<IpAddr, Vec<String>>,
    /// The rows of the cache whose addresses were read.
    read: HashSet<(String, u16)>,
}

impl Names {
    fn add(&mut self, ip: IpAddr, name: &str) {
        // a blocked name leads to 0.0.0.0 or 127.0.0.1
        if name.is_empty() || ip.is_unspecified() || ip.is_loopback() || (self.known.len() >= MAX && !self.known.contains_key(&ip)) {
            return;
        }
        let names = self.known.entry(ip).or_default();
        if names.len() < 100 && !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            names.push(name.to_string());
        }
    }

    /// Reads Windows' DNS cache. A name stays known here after it left the cache: the connection may live longer.
    pub fn refresh(&mut self) {
        if self.known.len() >= MAX {
            self.known.clear();
            self.read.clear();
        }
        let start = Instant::now();
        let rows: HashSet<(String, u16)> = cached().into_iter().filter(|row| matches!(row.1, DNS_TYPE_A | DNS_TYPE_AAAA)).collect();
        self.read.retain(|row| rows.contains(row)); // one that left and comes back may have other addresses
        for row in rows {
            if start.elapsed() > AT_MOST {
                break;
            }
            if self.read.contains(&row) {
                continue;
            }
            query(&row.0, row.1, DNS_QUERY_CACHE_ONLY, |r| {
                if let Some(ip) = address(r) {
                    self.add(ip, &row.0);
                }
            });
            self.read.insert(row);
        }
    }

    /// The texts for `ips`: "site.com", or "site.com +2" when more names share the address.
    pub fn of(&self, ips: impl Iterator<Item = IpAddr>) -> Hosts {
        let asked = ASKED.lock().unwrap();
        let text = |ip: &IpAddr| match (self.known.get(ip).map(Vec::as_slice), asked.iter().find(|a| a.0 == *ip)) {
            (Some([name]), _) => Some(name.clone()),
            (Some([name, more @ ..]), _) => Some(format!("{name} +{}", more.len())),
            (_, Some((_, name))) => Some(name.clone()),
            _ => None,
        };
        ips.filter_map(|ip| text(&ip).map(|s| (ip, s))).collect()
    }
}

/// What the user asked the DNS for.
static ASKED: Mutex<Vec<(IpAddr, String)>> = Mutex::new(Vec::new());

/// The name under which an address is asked for: "4.3.2.1.in-addr.arpa".
fn reverse(ip: IpAddr) -> String {
    match plain(ip) {
        IpAddr::V4(v4) => {
            let [a, b, c, d] = v4.octets();
            format!("{d}.{c}.{b}.{a}.in-addr.arpa")
        }
        IpAddr::V6(v6) => v6.octets().iter().rev().map(|b| format!("{:x}.{:x}.", b & 15, b >> 4)).collect::<String>() + "ip6.arpa",
    }
}

/// Asks the DNS server for the name of `ip`: network traffic, so only when the user chose it. Can take many seconds.
pub fn ask(ip: IpAddr) {
    let mut name = String::new();
    query(&reverse(ip), DNS_TYPE_PTR, DNS_QUERY_STANDARD, |r| {
        if r.wType == DNS_TYPE_PTR && name.is_empty() {
            let p = unsafe { r.Data.PTR.pNameHost };
            if !p.is_null() {
                name = unsafe { PCWSTR(p).to_string() }.unwrap_or_default();
            }
        }
    });
    if name.is_empty() {
        name = t!("(имени нет)", "(no name)", pt: "(sem nome)", es: "(sin nombre)", de: "(kein Name)", fr: "(aucun nom)", tw: "(沒有名稱)", uk: "(імені немає)").into();
    }
    let mut asked = ASKED.lock().unwrap();
    asked.retain(|a| a.0 != ip);
    asked.push((ip, name));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_an_address_for_the_reverse_question() {
        assert_eq!(reverse("1.2.3.4".parse().unwrap()), "4.3.2.1.in-addr.arpa");
        assert_eq!(reverse("::ffff:1.2.3.4".parse().unwrap()), "4.3.2.1.in-addr.arpa");
        assert_eq!(reverse("2001:db8::567:89ab".parse().unwrap()), "b.a.9.8.7.6.5.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.0.8.b.d.0.1.0.0.2.ip6.arpa");
    }

    #[test]
    fn one_address_can_have_many_names() {
        let (a, b, c): (IpAddr, IpAddr, IpAddr) = ("1.1.1.1".parse().unwrap(), "2.2.2.2".parse().unwrap(), "3.3.3.3".parse().unwrap());
        let mut n = Names::default();
        for (ip, name) in [(a, "one.com"), (a, "ONE.com"), (b, "x.com"), (b, "y.com"), (b, "z.com"), (c, ""), (IpAddr::from([0, 0, 0, 0]), "ads.com")] {
            n.add(ip, name);
        }
        let h = n.of([a, b, c].into_iter());
        assert_eq!(n.known.len(), 2, "a name led nowhere by the hosts file says nothing");
        assert_eq!((h.get(&a).unwrap().as_str(), h.get(&b).unwrap().as_str(), h.get(&c)), ("one.com", "x.com +2", None));
    }

    #[test]
    fn the_cache_can_be_read_or_is_missing() {
        Names::default().refresh();
    }
}
