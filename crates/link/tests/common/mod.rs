//! Several machines in one process: each with its session, its world and its own idea of when a step is due.
#![allow(dead_code)]

use gem_core::tape::Between;
use gem_core::{Delver, Input};
use gem_link::session::{Me, Opens};
use gem_link::wire::{Bad, Net, Wire};
use gem_link::{Line, Party, SEATS, Session, Told, bytes};

/// A world that is nothing but all that was ever done in it, by whom and in what order: if one input goes to the wrong seat or
/// step, no sum is right again. `fill` makes its save as long as a real one.
#[derive(Clone, Debug, PartialEq)]
pub struct Toy { pub steps: u32, pub all: u64, pub here: [bool; SEATS], pub fill: usize, /// Steps at which each seat pressed the lamp, for how late it was.
    pub lamps: Vec<(usize, u32)>, pub does: Vec<(usize, u32, String)> }
impl Toy {
    pub fn new(fill: usize) -> Toy { Toy { steps: 0, all: 1, here: [true, false, false, false], fill, lamps: vec![], does: vec![] } }
    fn eats(&mut self, s: &str) { self.all = bytes::sum(self.all.rotate_left(9), s.as_bytes()); }
}
impl Party for Toy {
    fn step(&mut self, given: &[Input; SEATS]) {
        self.steps += 1;
        for (k, i) in given.iter().enumerate() { self.eats(&format!("{k} {i:?}")); if i.lamp { self.lamps.push((k, self.steps)); } }
    }
    fn does(&mut self, seat: usize, what: &Between) { assert!(self.here[seat]); self.eats(&format!("{seat} {what:?}")); self.does.push((seat, self.steps, what.text())); }
    fn comes(&mut self, seat: usize, delver: Delver) { assert!(!self.here[seat], "{seat} is here already"); self.here[seat] = true; self.eats(&format!("{seat} {delver:?} comes")); }
    fn goes(&mut self, seat: usize) { assert!(self.here[seat], "{seat} was never here"); self.here[seat] = false; self.eats(&format!("{seat} goes")); }
    fn sums(&self) -> Vec<(&'static str, u64)> { vec![("steps", self.steps as u64), ("all", self.all), ("here", self.here.iter().fold(0, |n, h| n << 1 | *h as u64))] }
    fn save(&self) -> Option<String> {
        let list = |v: String| v;
        Some(format!("toy {} {} {} {}|{}|{}|{}", self.steps, self.all, self.here.iter().map(|h| if *h { '1' } else { '0' }).collect::<String>(), self.fill,
            list(self.lamps.iter().map(|(a, b)| format!("{a}:{b}")).collect::<Vec<_>>().join(",")), list(self.does.iter().map(|(a, b, c)| format!("{a}:{b}:{c}")).collect::<Vec<_>>().join(";")), ".".repeat(self.fill)))
    }
    fn read(text: &str) -> Option<Toy> {
        let v: Vec<&str> = text.strip_prefix("toy ")?.split('|').collect();
        let [head, lamps, does, fill] = v[..] else { return None };
        let h: Vec<&str> = head.split(' ').collect();
        let t = Toy { steps: h[0].parse().ok()?, all: h[1].parse().ok()?, here: std::array::from_fn(|k| h[2].as_bytes()[k] == b'1'), fill: h[3].parse().ok()?,
            lamps: lamps.split(',').filter(|s| !s.is_empty()).map(|s| { let (a, b) = s.split_once(':').unwrap(); (a.parse().unwrap(), b.parse().unwrap()) }).collect(),
            does: does.split(';').filter(|s| !s.is_empty()).map(|s| { let mut p = s.splitn(3, ':'); (p.next().unwrap().parse().unwrap(), p.next().unwrap().parse().unwrap(), p.next().unwrap().into()) }).collect() };
        (fill.len() == t.fill).then_some(t)
    }
    fn landing(&self) -> bool { self.steps % 1200 < 180 }
    fn courtyard_open(&self) -> bool { !self.lamps.iter().any(|(seat, _)| *seat == 0) }
    fn crosses(&mut self, seat: usize, delver: Delver) -> bool {
        if !self.courtyard_open() { return false; }
        self.comes(seat, delver);
        true
    }
}

pub fn me(n: u16) -> Me { Me { name: format!("Player {n}"), delver: Delver::ALL[n as usize % Delver::ALL.len()], key: 1000 + n as u64, rules: 7, dice: 99 + n as u64 } }

pub struct Machine<W, L = Wire> { pub s: Session<W>, pub world: Option<W>, pub line: L, /// When its next step is due, and how much slower than sixty a second its clock is.
    pub due: f64, pub slow: f64, /// Not running: nothing is sent and nothing taken.
    pub off: bool, pub told: Vec<Told>, pub waited: u32, pub n: u16, pub turns: u32 }
impl<W: Party, L: Line> Machine<W, L> {
    pub fn new(n: u16, s: Session<W>, world: Option<W>, line: L) -> Machine<W, L> { Machine { s, world, line, due: n as f64 * 5.3, slow: 1., off: false, told: vec![], waited: 0, n, turns: 0 } }
    /// Everything that is due by now.
    pub fn runs(&mut self, now: f64, give: &mut dyn FnMut(u16, u32, Option<&W>) -> Input) {
        while self.due <= now {
            self.due += 1000. / 60. * self.slow / self.s.pace() as f64;
            if self.off { continue; }
            self.turns += 1;
            let i = give(self.n, self.turns, self.world.as_ref());
            self.s.turn(now as u64, &mut self.line, &mut self.world, &i);
            self.waited += self.s.waits().is_some() as u32;
            self.told.extend(self.s.told());
        }
    }
    pub fn was_told(&self, t: &Told) -> bool { self.told.contains(t) }
}

pub struct Rig<W> { pub net: Net, pub now: f64, pub all: Vec<Machine<W>> }
impl<W: Party> Rig<W> {
    /// A host, and so many who knock.
    pub fn new(seed: u32, bad: Bad, world: W, guests: u16) -> Rig<W> {
        let net = Net::new(seed, bad);
        let mut host = Machine::new(0, Session::host(me(0)), Some(world), net.end(0));
        host.s.opens = Opens::Always;
        let mut r = Rig { net, now: 0., all: vec![host] };
        for n in 1..=guests { r.joins(n); }
        r
    }
    pub fn joins(&mut self, n: u16) -> usize {
        let mut m = Machine::new(n, Session::guest(me(n), Net::peer(0)), None, self.net.end(n));
        m.due += self.now;
        self.all.push(m);
        self.all.len() - 1
    }
    pub fn run(&mut self, seconds: f64, give: &mut dyn FnMut(u16, u32, Option<&W>) -> Input) {
        let end = self.now + seconds * 1000.;
        while self.now < end { self.now += 1.; for m in &mut self.all { m.runs(self.now, give); } }
    }
    /// Until it is so, or so many seconds have gone.
    pub fn until(&mut self, seconds: f64, give: &mut dyn FnMut(u16, u32, Option<&W>) -> Input, so: impl Fn(&Rig<W>) -> bool) -> bool {
        let end = self.now + seconds * 1000.;
        while self.now < end { if so(self) { return true; } self.run(0.02, give); }
        so(self)
    }
    /// Until everybody is at the same step. Whoever changes all worlds by hand has to do it there, or they are no longer the same.
    pub fn level(&mut self, give: &mut dyn FnMut(u16, u32, Option<&W>) -> Input) {
        let most = self.all.iter().map(|m| m.s.at()).max().unwrap();
        while self.all.iter().any(|m| m.s.at() < most) { self.now += 1.; for m in &mut self.all { if m.s.at() < most { m.runs(self.now, give); } else { m.due = self.now; } } }
    }
    pub fn all_play(&self) -> bool { self.all.iter().filter(|m| !m.off).all(|m| m.s.plays()) }
}

/// Somebody who never does the same for long.
pub fn fidgets(n: u16, turn: u32, _: Option<&Toy>) -> Input {
    let mut r = gem_core::rng::Rng::new(turn / 7 * 31 + n as u32 * 7919);
    let mut quick = gem_core::rng::Rng::new(turn * 131 + n as u32);
    Input { mx: r.between(-1., 1.), my: r.between(-1., 1.), pitch: quick.between(-1., 1.), aim: Some(quick.between(0., std::f32::consts::TAU)), sprint: r.chance(0.3), attack: quick.chance(0.05), use_: quick.chance(0.02), slot: if quick.chance(0.01) { 3 } else { 0 }, ..Input::default() }
}

/// What both know must be the same: the sums of the last mark, and every step's own sum. Runs the slower one's steps out of the
/// quicker one's past, so nobody has to stand at the same step.
pub fn alike(r: &Rig<Toy>) {
    for m in &r.all { assert!(!m.told.iter().any(|t| matches!(t, Told::Parted { .. })), "{} parted: {:?}", m.n, m.told); }
}

/// A good line made bad: what is sent lies about for a while, is lost, or goes twice. And it counts what is really sent.
pub struct Poor<L> { pub line: L, pub bad: Bad, rng: gem_core::rng::Rng, now: u64, flying: Vec<(f64, gem_link::Peer, Vec<u8>)>, pub sent: (u64, u64) }
impl<L: Line> Poor<L> { pub fn new(line: L, bad: Bad, seed: u32) -> Poor<L> { Poor { line, bad, rng: gem_core::rng::Rng::named(seed, "poor"), now: 0, flying: vec![], sent: (0, 0) } } }
impl<L: Line> Line for Poor<L> {
    fn now(&mut self, ms: u64) {
        self.now = ms;
        self.line.now(ms);
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.flying).into_iter().partition(|f| f.0 <= ms as f64);
        self.flying = rest;
        for (_, to, b) in due { self.line.send(to, &b); }
    }
    fn send(&mut self, to: gem_link::Peer, b: &[u8]) {
        self.sent = (self.sent.0 + 1, self.sent.1 + b.len() as u64);
        for _ in 0..1 + self.rng.chance(self.bad.doubles) as u32 {
            let (lost, late) = (self.rng.chance(self.bad.loses), self.rng.unit() * self.bad.uneven);
            if !lost { self.flying.push((self.now as f64 + (self.bad.delay + late) as f64, to, b.to_vec())); }
        }
    }
    fn hear(&mut self, into: &mut Vec<u8>) -> Option<gem_link::Peer> { self.line.hear(into) }
}
