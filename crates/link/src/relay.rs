//! The line between friends who find each other by their accounts, over whatever sockets a shop's program has: `steam` are
//! Steam's, with the feature of that name. Nobody opens a port, and nobody sees another's address.
//!
//! A socket like that is a call: it is made once, stands for a while and can break. What the session wants is a line, where a
//! packet goes to somebody or is lost. So whoever is spoken to is called, and called again after a rest if that came to nothing,
//! and what is said meanwhile is lost. Two may call each other at once: what comes is heard on both, and answered on the one
//! that stood last.

use crate::line::{Line, Peer};
use crate::tuning::{CALLS_AGAIN, HEARS, MOST};
use std::collections::VecDeque;

#[cfg(feature = "steam")]
pub mod steam;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stands { Rings, Open, Gone }

/// What the shop's program does.
pub trait Sockets {
    type Call;
    /// None when it could not even be tried.
    fn call(&mut self, who: u64) -> Option<Self::Call>;
    /// The next one who has called and got through. Whoever may not is turned away before that, and nothing is heard of it here.
    fn called(&mut self, may: &dyn Fn(u64) -> bool) -> Option<(u64, Self::Call)>;
    fn stands(&self, call: &Self::Call) -> Stands;
    fn send(&mut self, call: &Self::Call, bytes: &[u8]);
    /// What has come, so many at most. Anything longer than `MOST` may be left out.
    fn hear(&mut self, call: &mut Self::Call, most: usize, into: &mut dyn FnMut(&[u8]));
}

struct Call<C> { who: u64, call: C, theirs: bool }
pub struct Relay<S: Sockets> { sockets: S, may: Box<dyn Fn(u64) -> bool>, calls: Vec<Call<S::Call>>, /// Whom it called last, and when.
    tried: Vec<(u64, u64)>, come: VecDeque<(u64, Vec<u8>)>, now: u64 }

/// Somebody by their account.
pub fn peer(id: u64) -> Peer { Peer { at: id as u128, door: 0 } }

impl<S: Sockets> Relay<S> {
    /// `may`: who is called and listened to at all. Those in the same lobby.
    pub fn new(sockets: S, may: impl Fn(u64) -> bool + 'static) -> Relay<S> { Relay { sockets, may: Box::new(may), calls: vec![], tried: vec![], come: VecDeque::new(), now: 0 } }
    /// How many calls there are, whether they stand or not.
    pub fn calls(&self) -> usize { self.calls.len() }
    pub fn sockets(&mut self) -> &mut S { &mut self.sockets }
}
impl<S: Sockets> Line for Relay<S> {
    fn now(&mut self, ms: u64) {
        self.now = ms;
        let (sockets, may) = (&self.sockets, &self.may);
        // Whoever has left the lobby is not spoken to any more, whatever the call says.
        self.calls.retain(|c| may(c.who) && sockets.stands(&c.call) != Stands::Gone);
        self.tried.retain(|t| ms.saturating_sub(t.1) < CALLS_AGAIN);
        for _ in 0..HEARS {
            let Some((who, call)) = self.sockets.called(&*self.may) else { break };
            // One call from each: whoever calls again has lost the last one.
            self.calls.retain(|c| c.who != who || !c.theirs);
            self.calls.push(Call { who, call, theirs: true });
        }
    }
    fn send(&mut self, to: Peer, bytes: &[u8]) {
        let Some(who) = u64::try_from(to.at).ok().filter(|w| *w != 0 && to.door == 0 && (self.may)(*w)) else { return };
        if bytes.len() > MOST { return; }
        if let Some(c) = self.calls.iter().rev().find(|c| c.who == who && self.sockets.stands(&c.call) == Stands::Open) { return self.sockets.send(&c.call, bytes); }
        if self.calls.iter().any(|c| c.who == who) || self.tried.iter().any(|t| t.0 == who) { return; }
        self.tried.push((who, self.now));
        if let Some(call) = self.sockets.call(who) { self.calls.push(Call { who, call, theirs: false }); }
    }
    fn hear(&mut self, into: &mut Vec<u8>) -> Option<Peer> {
        if self.come.is_empty() {
            for c in &mut self.calls {
                let (who, come) = (c.who, &mut self.come);
                self.sockets.hear(&mut c.call, HEARS, &mut |b| if b.len() <= MOST { come.push_back((who, b.to_vec())); });
            }
        }
        let (from, bytes) = self.come.pop_front()?;
        *into = bytes;
        Some(peer(from))
    }
}
