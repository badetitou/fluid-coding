//! The computer's address on the local network (ADR-0049).

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

/// Private ranges only: pairing never opens a listener on a public address.
pub(crate) fn is_private_lan(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    ip.is_private() || (a == 100 && (64..128).contains(&b)) || (a == 169 && b == 254)
}

/// Asks the OS which local address it would use to reach the internet. A connected UDP socket sends
/// no packet; it only resolves a route.
pub(crate) fn detect() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if is_private_lan(ip) => Some(ip),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_private_and_refuses_public_or_loopback() {
        for ip in [
            "192.168.1.24",
            "10.0.0.7",
            "172.16.5.1",
            "172.31.255.1",
            "100.64.0.9",
            "169.254.1.1",
        ] {
            assert!(is_private_lan(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "8.8.8.8",
            "127.0.0.1",
            "172.32.0.1",
            "100.128.0.1",
            "0.0.0.0",
            "93.184.216.34",
        ] {
            assert!(!is_private_lan(ip.parse().unwrap()), "{ip}");
        }
    }
}
