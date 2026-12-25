//! What an address and a port say about a connection. Pure.
use std::net::{IpAddr, Ipv4Addr};

/// The IPv4 address inside `::ffff:1.2.3.4` (a program that listens on IPv6 for both); any other address unchanged.
pub fn plain(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        _ => ip,
    }
}

/// An address out on the internet: not this PC, not the local network, no multicast.
pub fn internet(ip: IpAddr) -> bool {
    match plain(ip) {
        IpAddr::V4(v4) => internet4(v4),
        IpAddr::V6(v6) => v6.segments()[0] & 0xE000 == 0x2000, // global unicast is 2000::/3, all the rest is local or special
    }
}

fn internet4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    // 100.64/10 is the provider's own network (CGNAT), 198.18/15 a test network, 240/4 reserved with the broadcast address
    let special = a == 0 || (a == 100 && b & 0xC0 == 64) || (a == 198 && b & 0xFE == 18) || a >= 240;
    !(special || ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_multicast())
}

/// The name of a well-known port.
pub fn service(port: u16) -> Option<&'static str> {
    Some(match port {
        20 | 21 => "FTP",
        22 => "SSH",
        23 => "Telnet",
        25 | 587 => "SMTP",
        43 => "WHOIS",
        53 => "DNS",
        67 | 68 => "DHCP",
        80 | 8080 => "HTTP",
        88 => "Kerberos",
        110 => "POP3",
        123 => "NTP",
        135 => "RPC",
        137..=139 => "NetBIOS",
        143 => "IMAP",
        161 | 162 => "SNMP",
        389 => "LDAP",
        443 | 8443 => "HTTPS",
        445 => "SMB",
        465 => "SMTPS",
        500 | 4500 => "IPsec",
        515 | 631 | 9100 => "Print",
        546 | 547 => "DHCPv6",
        554 => "RTSP",
        636 => "LDAPS",
        853 => "DNS TLS",
        989 | 990 => "FTPS",
        993 => "IMAPS",
        995 => "POP3S",
        1080 => "SOCKS",
        1194 => "OpenVPN",
        1433 | 1434 => "SQL Server",
        1701 => "L2TP",
        1723 => "PPTP",
        1883 | 8883 => "MQTT",
        1900 => "SSDP",
        2049 => "NFS",
        3306 => "MySQL",
        3389 => "RDP",
        3478 | 3479 | 5349 => "STUN",
        3702 => "WS-Discovery",
        5060 | 5061 => "SIP",
        5222 | 5269 => "XMPP",
        5228 => "Google Push",
        5353 => "mDNS",
        5355 => "LLMNR",
        5432 => "PostgreSQL",
        5900 => "VNC",
        5985 | 5986 => "WinRM",
        6379 => "Redis",
        6881..=6889 => "BitTorrent",
        7680 => "Windows Update",
        25565 => "Minecraft",
        27015 | 27016 | 27036 => "Steam",
        27017 => "MongoDB",
        51820 => "WireGuard",
        _ => return None,
    })
}

/// "443 (HTTPS)", or only the number.
pub fn port_text(port: u16) -> String {
    service(port).map_or_else(|| port.to_string(), |name| format!("{port} ({name})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_addresses_are_the_internet() {
        for ip in ["8.8.8.8", "1.1.1.1", "172.32.0.1", "100.128.0.1", "2606:4700::1111", "::ffff:8.8.8.8", "198.20.0.1"] {
            assert!(internet(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["127.0.0.1", "0.0.0.0", "10.0.0.1", "192.168.1.1", "172.16.0.1", "169.254.1.1", "100.64.0.1", "100.127.255.255", "224.0.0.251", "255.255.255.255", "198.18.0.1",
            "::", "::1", "fe80::1", "fd00::1", "ff02::fb", "::ffff:192.168.0.1", "::ffff:127.0.0.1"] {
            assert!(!internet(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn a_known_port_gets_its_name() {
        assert_eq!(port_text(443), "443 (HTTPS)");
        assert_eq!(port_text(50000), "50000");
        assert_eq!(service(0), None);
    }
}
