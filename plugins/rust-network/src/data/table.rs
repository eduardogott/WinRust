//! The connection tables of Windows (iphlpapi): the call, and the rows out of the bytes it returns.
use super::addr::plain;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR},
    NetworkManagement::IpHelper::{GetExtendedTcpTable, GetExtendedUdpTable, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID},
    Networking::WinSock::{AF_INET, AF_INET6},
};

/// MIB_TCP_STATE_LISTEN: nobody at the other end yet.
pub const LISTEN: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Conn {
    pub tcp: bool,
    pub v6: bool,
    pub local: SocketAddr,
    /// None: a listening socket or UDP, which has no other end Windows knows of.
    pub remote: Option<SocketAddr>,
    /// MIB_TCP_STATE; 0 for UDP.
    pub state: u8,
    pub pid: u32,
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_ne_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A port sits in the first two bytes of its field, in network order.
fn sock(b: &[u8], ip: IpAddr, port_at: usize) -> SocketAddr {
    SocketAddr::new(plain(ip), u16::from_be_bytes([b[port_at], b[port_at + 1]]))
}

fn v4(b: &[u8], at: usize) -> IpAddr {
    Ipv4Addr::new(b[at], b[at + 1], b[at + 2], b[at + 3]).into()
}

fn v6(b: &[u8], at: usize) -> IpAddr {
    let mut a = [0; 16];
    a.copy_from_slice(&b[at..at + 16]);
    Ipv6Addr::from(a).into()
}

/// A MIB_*TABLE_OWNER_PID: the number of rows, then the rows. The number is never trusted further than the bytes go.
fn rows(table: &[u8], size: usize, f: impl Fn(&[u8]) -> Conn) -> Vec<Conn> {
    if table.len() < 4 {
        return vec![];
    }
    table[4..].chunks_exact(size).take(u32_at(table, 0) as usize).map(f).collect()
}

fn tcp(state: u32, v6: bool, local: SocketAddr, remote: SocketAddr, pid: u32) -> Conn {
    let state = u8::try_from(state).unwrap_or(0);
    Conn { tcp: true, v6, local, remote: (state != LISTEN).then_some(remote), state, pid }
}

/// `wide`: the IPv6 table.
pub fn parse_tcp(table: &[u8], wide: bool) -> Vec<Conn> {
    if wide {
        // local address 16, scope, port, remote address 16, scope, port, state, pid
        rows(table, 56, |r| tcp(u32_at(r, 48), true, sock(r, v6(r, 0), 20), sock(r, v6(r, 24), 44), u32_at(r, 52)))
    } else {
        // state, local address, port, remote address, port, pid
        rows(table, 24, |r| tcp(u32_at(r, 0), false, sock(r, v4(r, 4), 8), sock(r, v4(r, 12), 16), u32_at(r, 20)))
    }
}

pub fn parse_udp(table: &[u8], wide: bool) -> Vec<Conn> {
    let udp = |v6, local, pid| Conn { tcp: false, v6, local, remote: None, state: 0, pid };
    if wide {
        rows(table, 28, |r| udp(true, sock(r, v6(r, 0), 20), u32_at(r, 24)))
    } else {
        rows(table, 12, |r| udp(false, sock(r, v4(r, 0), 4), u32_at(r, 8)))
    }
}

/// Calls `get` with a growing buffer; the table can grow between two calls. Empty when it fails.
fn table(get: impl Fn(*mut u32, *mut u32) -> u32) -> Vec<u8> {
    let mut size = 32 * 1024u32;
    for _ in 0..6 {
        let mut b = vec![0u32; size as usize / 4 + 1];
        let mut got = (b.len() * 4) as u32;
        match get(b.as_mut_ptr(), &mut got) {
            NO_ERROR => return b.iter().flat_map(|v| v.to_ne_bytes()).take(got as usize).collect(),
            ERROR_INSUFFICIENT_BUFFER if got < 64 << 20 => size = got + got / 4,
            _ => break,
        }
    }
    vec![]
}

/// Every TCP connection and UDP socket of this PC.
pub fn connections() -> Vec<Conn> {
    let mut all = vec![];
    for (family, wide) in [(AF_INET, false), (AF_INET6, true)] {
        let t = table(|b, n| unsafe { GetExtendedTcpTable(b.cast(), n, 0, family as u32, TCP_TABLE_OWNER_PID_ALL, 0) });
        all.extend(parse_tcp(&t, wide));
        let u = table(|b, n| unsafe { GetExtendedUdpTable(b.cast(), n, 0, family as u32, UDP_TABLE_OWNER_PID, 0) });
        all.extend(parse_udp(&u, wide));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(count: u32, rows: &[&[u8]]) -> Vec<u8> {
        let mut t = count.to_ne_bytes().to_vec();
        rows.iter().for_each(|r| t.extend_from_slice(r));
        t
    }

    fn tcp4(state: u32, local: ([u8; 4], u16), remote: ([u8; 4], u16), pid: u32) -> Vec<u8> {
        let mut r = state.to_ne_bytes().to_vec();
        for (ip, port) in [local, remote] {
            r.extend(ip);
            r.extend(port.to_be_bytes());
            r.extend([0xAA, 0xBB]); // the upper half of a port field may hold anything
        }
        r.extend(pid.to_ne_bytes());
        r
    }

    #[test]
    fn reads_ipv4_rows() {
        let a = tcp4(5, ([192, 168, 0, 2], 50000), ([1, 2, 3, 4], 443), 77);
        let b = tcp4(2, ([0, 0, 0, 0], 445), ([9, 9, 9, 9], 5), 4);
        let v = parse_tcp(&table(2, &[&a, &b]), false);
        assert_eq!((v[0].local.to_string(), v[0].remote.unwrap().to_string(), v[0].state, v[0].pid), ("192.168.0.2:50000".into(), "1.2.3.4:443".into(), 5, 77));
        assert_eq!((v[1].remote, v[1].pid), (None, 4), "a listener has no other end, whatever the row holds");
    }

    #[test]
    fn reads_ipv6_and_udp_rows() {
        let mut r = Ipv6Addr::LOCALHOST.octets().to_vec();
        r.extend([0; 4]);
        r.extend([0x01, 0xBB, 0, 0]);
        r.extend("::ffff:5.6.7.8".parse::<Ipv6Addr>().unwrap().octets());
        r.extend([0; 4]);
        r.extend([0, 80, 0, 0]);
        r.extend(11u32.to_ne_bytes());
        r.extend(9u32.to_ne_bytes());
        let v = parse_tcp(&table(1, &[&r]), true);
        assert_eq!((v[0].local.to_string(), v[0].remote.unwrap().to_string(), v[0].state, v[0].pid, v[0].v6), ("[::1]:443".into(), "5.6.7.8:80".into(), 11, 9, true));
        let u = parse_udp(&table(1, &[&[127, 0, 0, 1, 0, 53, 0, 0, 1, 0, 0, 0]]), false);
        assert_eq!((u[0].local.to_string(), u[0].remote, u[0].pid, u[0].tcp), ("127.0.0.1:53".into(), None, 1, false));
    }

    #[test]
    fn a_wrong_count_reads_no_further_than_the_bytes() {
        let a = tcp4(5, ([1, 1, 1, 1], 1), ([2, 2, 2, 2], 2), 3);
        assert_eq!(parse_tcp(&table(u32::MAX, &[&a, &a[..10]]), false).len(), 1);
        assert_eq!(parse_tcp(&table(0, &[&a]), false).len(), 0);
        for t in [&[][..], &[1, 0], &[1, 0, 0, 0]] {
            assert!(parse_tcp(t, false).is_empty() && parse_tcp(t, true).is_empty() && parse_udp(t, false).is_empty() && parse_udp(t, true).is_empty());
        }
    }

    #[test]
    fn the_live_tables_can_be_read() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (port, me) = (l.local_addr().unwrap().port(), std::process::id());
        // Wine knows no owner here (pid 0)
        let found = connections().iter().any(|c| (c.pid == me || c.pid == 0) && c.tcp && c.state == LISTEN && c.local.port() == port);
        assert!(found, "our own listener is missing");
    }
}
