//! A line: bytes go in at one end and mostly come out at another. They may be lost, come twice or in another order, and from
//! anybody. Whatever wants more than that is the session's to do, the same over every line.

/// Somebody at the other end: an address and its port, a SteamID, or a number in memory. Only the line knows which.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Peer { pub at: u128, pub door: u16 }

pub trait Line {
    /// What time it is, for a line that has to know. Once a turn, before anything else.
    fn now(&mut self, _ms: u64) {}
    /// At most `tuning::MOST` bytes. Whether they arrive nobody says.
    fn send(&mut self, to: Peer, bytes: &[u8]);
    /// The next packet that has come, written over `into`, and who it is from. None when there is nothing more for now.
    fn hear(&mut self, into: &mut Vec<u8>) -> Option<Peer>;
}
