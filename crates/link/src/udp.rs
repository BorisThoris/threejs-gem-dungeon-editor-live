//! The line on the own network. It is not encrypted: whoever sits on the same network can read along, though not join in
//! without having been let in.

use crate::line::{Line, Peer};
use crate::tuning::MOST;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};

pub struct Udp { socket: UdpSocket, room: Vec<u8> }

/// Every address as one of the long kind, so that the same machine is the same `Peer` however it is reached.
pub fn peer(a: SocketAddr) -> Peer { Peer { at: match a.ip() { IpAddr::V4(v) => v.to_ipv6_mapped(), IpAddr::V6(v) => v }.to_bits(), door: a.port() } }
/// Whether that is this same machine, by the address that never leaves it.
pub fn here(p: Peer) -> bool { address(p).ip().is_loopback() }
fn address(p: Peer) -> SocketAddr { SocketAddr::new(Ipv6Addr::from_bits(p.at).to_canonical(), p.door) }

impl Udp {
    /// Listens at this address; port 0 takes any that is free.
    pub fn at(address: impl ToSocketAddrs) -> std::io::Result<Udp> {
        let socket = UdpSocket::bind(address)?;
        socket.set_nonblocking(true)?;
        // One byte more than any packet of ours, so that a longer one shows.
        Ok(Udp { socket, room: vec![0; MOST + 1] })
    }
    pub fn me(&self) -> std::io::Result<SocketAddr> { self.socket.local_addr() }
    /// Who somebody means by `192.168.1.7:4777`, or by a name.
    pub fn find(text: &str) -> Option<Peer> { text.trim().to_socket_addrs().ok()?.next().map(peer) }
}
impl Line for Udp {
    fn send(&mut self, to: Peer, bytes: &[u8]) { let _ = self.socket.send_to(bytes, address(to)); }
    fn hear(&mut self, into: &mut Vec<u8>) -> Option<Peer> {
        // Windows says "reset" here, and says "too long" instead of cutting: both are about one packet, not about the line.
        for _ in 0..64 {
            match self.socket.recv_from(&mut self.room) {
                Ok((n, _)) if n > MOST => {}
                Ok((n, from)) => { into.clear(); into.extend_from_slice(&self.room[..n]); return Some(peer(from)); }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return None,
                Err(_) => {}
            }
        }
        None
    }
}
