//! A line in memory, for tests and for two on one machine: as slow, lossy and muddled as it is told to be, and the same way
//! every time for the same seed.

use crate::line::{Line, Peer};
use gem_core::rng::Rng;
use std::sync::{Arc, Mutex, MutexGuard};

/// What is wrong with a line. Times in milliseconds, one way; chances 0 to 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bad { pub delay: f32, /// Up to so much more, another for every packet: that is what puts them out of order.
    pub uneven: f32, pub loses: f32, pub doubles: f32 }

struct Flying { due: f64, to: u16, from: u16, bytes: Vec<u8> }
struct All { now: f64, bad: Bad, rng: Rng, flying: Vec<Flying>, cut: Vec<(u16, u16)>, sent: Vec<(u64, u64)> }

/// Packets under way at once. A line that is more behind than that loses them, as real ones do.
const FULL: usize = 20_000;

#[derive(Clone)]
pub struct Net(Arc<Mutex<All>>);
impl Default for Net { fn default() -> Net { Net::new(1, Bad::default()) } }
impl Net {
    pub fn new(seed: u32, bad: Bad) -> Net { Net(Arc::new(Mutex::new(All { now: 0., bad, rng: Rng::named(seed, "wire"), flying: vec![], cut: vec![], sent: vec![] }))) }
    fn all(&self) -> MutexGuard<'_, All> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
    /// The end with this number.
    pub fn end(&self, n: u16) -> Wire { Wire { net: self.clone(), me: n } }
    pub fn peer(n: u16) -> Peer { Peer { at: 0, door: n } }
    pub fn worsen(&self, bad: Bad) { self.all().bad = bad; }
    /// Nothing gets through between these two, or everything does again.
    pub fn cut(&self, a: u16, b: u16, off: bool) { let mut n = self.all(); n.cut.retain(|c| *c != (a, b) && *c != (b, a)); if off { n.cut.push((a, b)); } }
    /// Packets and bytes that this end has sent, lost ones too.
    pub fn sent(&self, n: u16) -> (u64, u64) { self.all().sent.get(n as usize).copied().unwrap_or_default() }
    /// What is under way now, for somebody who listens.
    pub fn peek(&self) -> Vec<Vec<u8>> { self.all().flying.iter().map(|f| f.bytes.clone()).collect() }
    /// A packet out of nowhere, that says it is from `from`.
    pub fn forge(&self, from: u16, to: u16, bytes: Vec<u8>) { let mut n = self.all(); let due = n.now; n.flying.push(Flying { due, to, from, bytes }); }
}

pub struct Wire { net: Net, me: u16 }
impl Line for Wire {
    fn now(&mut self, ms: u64) { let mut n = self.net.all(); n.now = n.now.max(ms as f64); }
    fn send(&mut self, to: Peer, bytes: &[u8]) {
        let mut n = self.net.all();
        let n = &mut *n;
        let me = self.me as usize;
        if n.sent.len() <= me { n.sent.resize(me + 1, (0, 0)); }
        n.sent[me] = (n.sent[me].0 + 1, n.sent[me].1 + bytes.len() as u64);
        let off = n.cut.iter().any(|c| *c == (self.me, to.door) || *c == (to.door, self.me));
        for _ in 0..1 + n.rng.chance(n.bad.doubles) as u32 {
            let (lost, late) = (n.rng.chance(n.bad.loses), n.rng.unit() * n.bad.uneven);
            if lost || off || n.flying.len() >= FULL { continue; }
            n.flying.push(Flying { due: n.now + (n.bad.delay + late) as f64, to: to.door, from: self.me, bytes: bytes.to_vec() });
        }
    }
    fn hear(&mut self, into: &mut Vec<u8>) -> Option<Peer> {
        let mut n = self.net.all();
        let now = n.now;
        let i = n.flying.iter().enumerate().filter(|(_, f)| f.to == self.me && f.due <= now).min_by(|a, b| a.1.due.total_cmp(&b.1.due)).map(|k| k.0)?;
        let f = n.flying.remove(i);
        *into = f.bytes;
        Some(Net::peer(f.from))
    }
}
