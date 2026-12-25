//! The line on the own network. It is not encrypted: whoever sits on the same network can read along, though not join in
//! without having been let in. What comes from anywhere else is not heard, and nothing is said to it.

use crate::line::{Line, Peer};
use crate::tuning::{DOOR, MOST};
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

pub struct Udp { socket: UdpSocket, room: Vec<u8> }

/// Every address as one of the long kind, so that the same machine is the same `Peer` however it is reached.
pub fn peer(a: SocketAddr) -> Peer { Peer { at: match a.ip() { IpAddr::V4(v) => v.to_ipv6_mapped(), IpAddr::V6(v) => v }.to_bits(), door: a.port() } }
/// Whether that is this same machine, by the address that never leaves it.
pub fn here(p: Peer) -> bool { address(p).ip().is_loopback() }
/// Whether that is under the same roof: an address of the kinds that no router passes on to the world.
pub fn home(p: Peer) -> bool {
    match address(p).ip() { IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.is_link_local(), IpAddr::V6(v) => v.is_loopback() || v.is_unique_local() || v.is_unicast_link_local() }
}
fn address(p: Peer) -> SocketAddr { SocketAddr::new(Ipv6Addr::from_bits(p.at).to_canonical(), p.door) }

impl Udp {
    /// Listens at this address in numbers; port 0 takes any that is free.
    pub fn at(address: &str) -> std::io::Result<Udp> {
        let address: SocketAddr = address.parse().map_err(|_| std::io::Error::from(ErrorKind::InvalidInput))?;
        let socket = UdpSocket::bind(address)?;
        socket.set_nonblocking(true)?;
        // One byte more than any packet of ours, so that a longer one shows.
        Ok(Udp { socket, room: vec![0; MOST + 1] })
    }
    pub fn me(&self) -> std::io::Result<SocketAddr> { self.socket.local_addr() }
    /// For the whole house, at the usual door, or at any other where somebody has that one already.
    pub fn at_home() -> std::io::Result<Udp> { Udp::at(&format!("0.0.0.0:{DOOR}")).or_else(|_| Udp::at("0.0.0.0:0")) }
    /// The one for calling somebody: it need not be found by anybody, and does not leave this machine if they are on it.
    pub fn to(who: Peer) -> std::io::Result<Udp> { Udp::at(if here(who) { "127.0.0.1:0" } else if address(who).is_ipv6() { "[::]:0" } else { "0.0.0.0:0" }) }
    /// What others in the house have to type to get here. None where that cannot be told.
    pub fn typed(&self) -> Option<String> {
        let me = self.me().ok()?;
        let ip = if me.ip().is_unspecified() {
            // Nothing is sent: this only asks the system by which of its addresses it would go out. The address asked for is one of
            // those that are kept for papers and belong to nobody.
            let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
            s.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
            s.local_addr().ok()?.ip()
        } else { me.ip() };
        home(peer(SocketAddr::new(ip, me.port()))).then(|| if me.port() == DOOR { ip.to_string() } else { format!("{ip}:{}", me.port()) })
    }
    /// Who somebody means by `192.168.1.7` or `192.168.1.7:4777`. Only numbers: a name would have to be asked for in the world. None for
    /// anywhere that is not at home.
    pub fn find(text: &str) -> Option<Peer> {
        let text = text.trim();
        let at = text.parse::<SocketAddr>().ok().or_else(|| Some(SocketAddr::new(text.parse::<IpAddr>().ok()?, DOOR)))?;
        Some(peer(at)).filter(|p| at.port() != 0 && !at.ip().is_unspecified() && home(*p))
    }
}
impl Line for Udp {
    fn send(&mut self, to: Peer, bytes: &[u8]) { if home(to) { let _ = self.socket.send_to(bytes, address(to)); } }
    fn hear(&mut self, into: &mut Vec<u8>) -> Option<Peer> {
        // Windows says "reset" here, and says "too long" instead of cutting: both are about one packet, not about the line.
        for _ in 0..64 {
            match self.socket.recv_from(&mut self.room) {
                Ok((n, _)) if n > MOST => {}
                Ok((_, from)) if !home(peer(from)) => {}
                Ok((n, from)) => { into.clear(); into.extend_from_slice(&self.room[..n]); return Some(peer(from)); }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return None,
                Err(_) => {}
            }
        }
        None
    }
}
