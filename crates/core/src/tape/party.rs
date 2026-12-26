//! The tape of a party: what every seat was given, and who came and went. A tape of its own, so that one of a single player
//! is written as it always was. As there, one thing to a line, and the last line is a sum over all the text before it.

use super::{Between, EVERY, Given, Parted, Sum, marked, unlike};
use crate::data::Delver;
use crate::party::PARTY_MAX;
use crate::state::*;
use std::fmt::Write;

const HEAD: &str = "party1";

#[derive(Clone, PartialEq, Debug)]
pub enum Begins { New { seed: u32, delvers: Vec<Delver> }, /// The text of `World::checkpoint`.
    From(String) }
#[derive(Clone, PartialEq, Debug)]
enum Entry { Steps(u32), /// What a seat is given from here on.
    Gives(usize, Given), Between(usize, Between), Joins(usize, Delver), Leaves(usize), Mark(Vec<u32>) }

#[derive(Clone, PartialEq, Debug)]
pub struct Tape { pub begins: Begins, parts: Vec<String>, entries: Vec<Entry> }
impl Begins {
    pub fn world(&self) -> Option<World> { match self { Begins::New { seed, delvers } => Some(World::party(*seed, delvers)), Begins::From(text) => World::resume(text) } }
}
fn sum(text: &str) -> u64 { text.bytes().fold(Sum::new(), |mut h, b| { h.n(b as u64); h }).0 }

impl Tape {
    pub fn steps(&self) -> u32 { self.entries.iter().map(|e| if let Entry::Steps(n) = e { *n } else { 0 }).sum() }
    pub fn to_text(&self) -> String {
        let mut o = format!("{HEAD}\n");
        let _ = match &self.begins { Begins::New { seed, delvers } => writeln!(o, "new {seed} {}", delvers.iter().map(|d| (*d as usize).to_string()).collect::<Vec<_>>().join(",")), Begins::From(text) => writeln!(o, "from {text}") };
        let _ = writeln!(o, "marks {}", self.parts.join("|"));
        for e in &self.entries {
            let _ = match e {
                Entry::Steps(n) => write!(o, "{n}"),
                Entry::Gives(k, g) => write!(o, "gives {k} {:x} {:x} {:x} {} {:x}", g.mx, g.my, g.pitch, g.aim.map_or("-".into(), |a| format!("{a:x}")), g.down),
                Entry::Between(k, b) => { let _ = write!(o, "seat {k} "); b.write(&mut o); Ok(()) }
                Entry::Joins(k, d) => write!(o, "joins {k} {}", *d as usize),
                Entry::Leaves(k) => write!(o, "leaves {k}"),
                Entry::Mark(m) => { o.push('='); for s in m { let _ = write!(o, " {s:x}"); } Ok(()) }
            };
            o.push('\n');
        }
        let all = sum(&o);
        let _ = writeln!(o, "end {all:016x}");
        o
    }
    /// All of it or nothing.
    pub fn from_text(text: &str) -> Option<Tape> {
        let bits = |s: &str| u32::from_str_radix(s, 16).ok();
        let seat = |s: &str| s.parse::<usize>().ok().filter(|k| *k < PARTY_MAX);
        let who = |s: &str| Delver::from_index(s.parse().ok()?);
        let mut lines = text.lines();
        if lines.next()? != HEAD { return None; }
        let begins = match lines.next()?.split_once(' ')? {
            ("new", s) => { let (seed, d) = s.split_once(' ')?; Begins::New { seed: seed.parse().ok()?, delvers: d.split(',').map(who).collect::<Option<_>>()? } }
            ("from", s) => Begins::From(s.into()),
            _ => return None,
        };
        let mut t = Tape { begins, parts: lines.next()?.strip_prefix("marks ")?.split('|').map(String::from).collect(), entries: vec![] };
        for l in lines {
            let v: Vec<&str> = l.split(' ').collect();
            t.entries.push(match v[..] {
                ["end", _] => break,
                ["=", ..] => Entry::Mark(v[1..].iter().map(|s| bits(s)).collect::<Option<Vec<_>>>().filter(|m| m.len() == t.parts.len())?),
                ["gives", k, mx, my, pitch, aim, down] => Entry::Gives(seat(k)?, Given { mx: bits(mx)?, my: bits(my)?, pitch: bits(pitch)?, aim: if aim == "-" { None } else { Some(bits(aim)?) }, down: Given::read_down(down)? }),
                ["seat", k, "do", ..] => Entry::Between(seat(k)?, Between::read(l.splitn(4, ' ').nth(3)?)?),
                ["joins", k, d] => Entry::Joins(seat(k)?, who(d)?),
                ["leaves", k] => Entry::Leaves(seat(k)?),
                [n] => Entry::Steps(n.parse().ok().filter(|n| *n > 0)?),
                _ => return None,
            });
        }
        (t.to_text() == text).then_some(t)
    }
}

/// Writes one while a party plays. It reads the world and never touches it.
pub struct Recorder { tape: Tape, at: u32, given: [Given; PARTY_MAX] }
impl Recorder {
    /// `w` is what `begins` has just made.
    pub fn new(begins: Begins, w: &World) -> Recorder { Recorder { tape: Tape { begins, parts: super::sums(w).iter().map(|s| s.0.into()).collect(), entries: vec![Entry::Mark(marked(w))] }, at: 0, given: Default::default() } }
    /// Goes on with one that has just been played to its end.
    pub fn after(tape: Tape) -> Recorder {
        let mut given: [Given; PARTY_MAX] = Default::default();
        for e in &tape.entries { if let Entry::Gives(k, g) = e { given[*k] = *g; } }
        Recorder { at: tape.steps(), given, tape }
    }
    /// After every step: what `step_party` was given.
    pub fn step(&mut self, inputs: &[Input], w: &World) {
        for k in 0..PARTY_MAX {
            let g = inputs.get(k).map_or(Given::from(&Input::default()), Given::from);
            if g != self.given[k] { self.given[k] = g; self.tape.entries.push(Entry::Gives(k, g)); }
        }
        match self.tape.entries.last_mut() { Some(Entry::Steps(n)) => *n += 1, _ => self.tape.entries.push(Entry::Steps(1)) }
        self.at += 1;
        if self.at.is_multiple_of(EVERY) { self.close(w); }
    }
    /// After somebody did something between two steps, by `World::by`.
    pub fn between(&mut self, seat: usize, what: Between) { self.tape.entries.push(Entry::Between(seat, what)); }
    pub fn joins(&mut self, seat: usize, delver: Delver) { self.tape.entries.push(Entry::Joins(seat, delver)); }
    pub fn leaves(&mut self, seat: usize) { self.tape.entries.push(Entry::Leaves(seat)); }
    /// Marks where the run stands now.
    pub fn close(&mut self, w: &World) { self.tape.entries.push(Entry::Mark(marked(w))); }
    pub fn tape(&self) -> &Tape { &self.tape }
}

/// Does all of it again. Says where it parted from the tape, if it did; `each` sees the world after every step.
pub fn play(t: &Tape, mut each: impl FnMut(&mut World)) -> Option<(World, Option<Parted>)> {
    let mut w = t.begins.world()?;
    let (mut given, mut at, mut from) = ([Input::default(); PARTY_MAX], 0, 0);
    for e in &t.entries {
        match e {
            Entry::Steps(n) => for _ in 0..*n { let n = w.seats(); w.step_party(&given[..n]); at += 1; each(&mut w); w.events.clear(); },
            Entry::Gives(k, g) => given[*k] = g.input(),
            Entry::Between(k, b) => w.by(*k, |w| b.on(w)),
            Entry::Joins(k, d) => { w.joins_at(*k, *d); }
            Entry::Leaves(k) => w.quits(*k),
            Entry::Mark(m) => { let now = marked(&w); if now != *m { return Some((w, Some(Parted { from, to: at, parts: unlike(&t.parts, m, &now) }))); } from = at; }
        }
    }
    Some((w, None))
}
