//! What is in a packet. `read` is the only place where a stranger's bytes are looked at: it gives back a whole packet with every
//! number in it possible, or nothing. Whether it is true and in order is the session's to ask.

use crate::bytes::{In, Out};
use crate::item::{self, Item};
use crate::line::Peer;
use crate::tuning::*;
use crate::SEATS;
use gem_core::Delver;

/// No party takes as many steps: that would be a year. So one can always be added to.
const STEPS: u32 = 1 << 31;
fn step(i: &mut In) -> Option<u32> { i.count().filter(|n| *n < STEPS) }

/// The first bytes of every packet. The last goes up when anything here is written otherwise.
const OURS: [u8; 4] = *b"GeL1";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why { /// Another build, or other data.
    Rules, /// Four are there already.
    Full, /// Nobody is let in.
    Shut, /// The host has sent them away, or given up waiting for them.
    SentOff, /// Nobody has answered.
    Silence, /// The host has gone, and nobody can go on from here.
    Broken, /// There is no safe courtyard landing.
    Courtyard,
    /// The courtyard owner turned the guest away.
    Declined,
    /// The knock is no longer waiting to be heard.
    Expired,
    /// Another knock from this guest or too many from everybody.
    KnockBusy,
    /// This door only takes requests.
    RequestOnly }

/// Who sits where, as the host tells everybody.
#[derive(Clone, PartialEq, Debug)]
pub struct Sits { pub peer: Peer, /// Stands for a key without giving it away.
    pub key: u64, pub delver: Delver, pub name: String, pub state: State, /// There is a body of theirs in the world.
    pub body: bool, /// Before the run: they have said that it may begin.
    pub ready: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { /// They have a seat, and no world yet.
    Coming, Plays, /// Not heard in time: their body stands still until they are back.
    Away }

/// How far a save has come: its number, the first piece that is missing, and which of those after it are there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Got { pub id: u32, pub first: u16, pub after: u32 }

/// What everybody says every turn. Runs of steps are written straight from where they are kept.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Turn {
    /// Goes up with every one, so that an older one that comes late is known for what it is.
    pub no: u32, /// Steps taken.
    pub cur: u32, /// The last step they have, for each seat.
    pub acks: [u32; SEATS], /// The step their world comes from, 0 for the very beginning.
    pub base: u32, /// The world is no good, or there is none.
    pub lost: bool, /// As long as there is no world for them: who they want to be, and whether they are ready.
    pub wants: Option<(Delver, bool)>, /// Has caught up with the rest.
    pub near: bool,
    /// From which step on the inputs of whoever is spoken to count, or the speaker's own if it is not the host; 0 for not at all.
    pub since: u32,
    /// The fewest steps of the others that lay ready lately, and how many usually do, in sixteenths. The host says the usual one of all.
    pub spare: i8, pub usual: u8, /// The host's word on how long an input waits.
    pub delay: u8, /// A step and what the world came to there.
    pub mark: Option<(u32, u32)>, pub got: Option<Got>, pub runs: Vec<Run>,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Run { pub seat: usize, pub from: u32, pub items: Vec<Item> }

#[derive(Clone, PartialEq, Debug)]
pub struct Piece { pub id: u32, /// The step after which it was taken.
    pub step: u32, pub len: u32, pub sum: u64, pub n: u16, pub bytes: Vec<u8> }

#[allow(clippy::large_enum_variant)]
#[derive(Clone, PartialEq, Debug)]
pub enum Said { Turn(Turn), /// Who is there, and up to which step a new host had each seat when it took over.
    Roll([Option<Sits>; SEATS], [u32; SEATS]), Piece(Piece), /// The speaker goes; or, with a reason, whoever is spoken to.
    Bye(Option<Why>) }

#[allow(clippy::large_enum_variant)]
#[derive(Clone, PartialEq, Debug)]
pub enum Packet {
    Knock { rules: u64, key: u64, cookie: u64, delver: Delver, name: String },
    /// Knock again and say this: only somebody who is where they say they are can.
    Cookie(u64),
    No(Why),
    Come { cookie: u64, secret: u64, seat: usize, reign: u8 },
    Party { secret: u64, seat: usize, reign: u8, said: Said },
    /// A knock that needs the courtyard owner's answer before anything is shared.
    KnockAt { attempt: u64, rules: u64, key: u64, cookie: u64, delver: Delver, name: String },
    /// The owner has heard this knock. With a reason, the crossing is over.
    HeardAt { attempt: u64, reason: Option<Why> },
}

impl Why {
    /// What to tell the player.
    pub fn says(self) -> &'static str { match self {
        Why::Rules => "Your game and the host's are not the same version. Bring both up to date, with the same added creatures and rooms.",
        Why::Full => "There are four of them already.",
        Why::Shut => "The host is not letting anybody in.",
        Why::SentOff => "You are not in this party any more.",
        Why::Silence => "Nobody answers there.",
        Why::Broken => "The way into their dungeon was lost.",
        Why::Courtyard => "Their courtyard is unavailable. Try again when there is room above.",
        Why::Declined => "The courtyard owner declined your knock.",
        Why::Expired => "Your knock faded before the courtyard owner answered.",
        Why::KnockBusy => "The courtyard cannot hear another knock yet. Try again in a moment.",
        Why::RequestOnly => "Knock at this courtyard through the Ether Channel.",
    } }
}
fn why(n: u8) -> Option<Why> { [Why::Rules, Why::Full, Why::Shut, Why::SentOff, Why::Silence, Why::Broken, Why::Courtyard, Why::Declined, Why::Expired, Why::KnockBusy, Why::RequestOnly].into_iter().find(|w| *w as u8 == n) }
/// Names are shown to others: no more than fit, and nothing that is not a letter of some kind.
pub fn tidy(name: &str) -> String { name.chars().filter(|c| !c.is_control() && !('\u{200b}'..='\u{200f}').contains(c) && !('\u{202a}'..='\u{202e}').contains(c) && !('\u{2066}'..='\u{2069}').contains(c)).take(NAME).collect::<String>().trim().into() }
fn delver(i: &mut In) -> Option<Delver> { Delver::from_index(i.n8()? as usize) }
fn seat(i: &mut In) -> Option<usize> { Some(i.n8()? as usize).filter(|s| *s < SEATS) }
fn four(i: &mut In, of: impl Fn(&mut In) -> Option<u32>) -> Option<[u32; SEATS]> { let mut a = [0; SEATS]; for v in &mut a { *v = of(i)?; } Some(a) }

fn head(kind: u8) -> Out { let mut o = Out(Vec::with_capacity(MOST)); o.0.extend(OURS); o.n8(kind); o }
/// Who speaks: goes before everything that is said inside a party.
#[derive(Clone, Copy, Debug)]
pub struct From { pub secret: u64, pub seat: usize, pub reign: u8 }
fn party(f: From, kind: u8) -> Out { let mut o = head(kind); o.n64(f.secret); o.n8(f.seat as u8); o.n8(f.reign); o }

const LOST: u8 = 1;
const NEAR: u8 = 2;
const MARK: u8 = 4;
const GOT: u8 = 8;
const WANTS: u8 = 16;

/// `t.runs` is not looked at: `runs` are the seats, the first step, and the steps from there on, as many as there is room for.
pub fn turn<'a, I: Iterator<Item = &'a Item>>(f: From, t: &Turn, runs: Vec<(usize, u32, I)>) -> Vec<u8> {
    let mut o = party(f, 4);
    o.n8([(LOST, t.lost), (NEAR, t.near), (MARK, t.mark.is_some()), (GOT, t.got.is_some()), (WANTS, t.wants.is_some())].iter().fold(0, |n, (b, on)| if *on { n | b } else { n }));
    o.count(t.no);
    o.count(t.cur);
    for a in t.acks { o.off(a, t.cur); }
    o.count(t.base);
    o.count(t.since);
    o.n8(t.spare as u8);
    o.n8(t.usual);
    o.n8(t.delay);
    if let Some((step, sum)) = t.mark { o.off(step, t.cur); o.n32(sum); }
    if let Some(g) = t.got { o.count(g.id); o.n16(g.first); o.n32(g.after); }
    if let Some((d, ready)) = t.wants { o.n8((d as u8) << 1 | ready as u8); }
    let left = runs.len();
    o.n8(left as u8);
    for (k, (seat, from, items)) in runs.into_iter().enumerate() {
        o.n8(seat as u8);
        o.off(from, t.cur);
        // Each its share of what there still is, less what the heads of the others take.
        let room = (MOST - o.0.len()).saturating_sub(8 * (left - k)) / (left - k);
        item::write(items, room, &mut o);
    }
    o.0
}

impl Packet {
    pub fn write(&self) -> Vec<u8> {
        match self {
            Packet::Knock { rules, key, cookie, delver, name } => { let mut o = head(0); o.n64(*rules); o.n64(*key); o.n64(*cookie); o.n8(*delver as u8); o.text(name); o.0 }
            Packet::Cookie(c) => { let mut o = head(1); o.n64(*c); o.0 }
            Packet::No(w) => { let mut o = head(2); o.n8(*w as u8); o.0 }
            Packet::Come { cookie, secret, seat, reign } => { let mut o = head(3); o.n64(*cookie); o.n64(*secret); o.n8(*seat as u8); o.n8(*reign); o.0 }
            Packet::KnockAt { attempt, rules, key, cookie, delver, name } => {
                let mut o = head(8); o.n64(*attempt); o.n64(*rules); o.n64(*key); o.n64(*cookie); o.n8(*delver as u8); o.text(name); o.0
            }
            Packet::HeardAt { attempt, reason } => { let mut o = head(9); o.n64(*attempt); o.n8(reason.map_or(255, |w| w as u8)); o.0 }
            Packet::Party { secret, seat, reign, said } => {
                let f = From { secret: *secret, seat: *seat, reign: *reign };
                match said {
                    Said::Turn(t) => turn(f, t, t.runs.iter().map(|r| (r.seat, r.from, r.items.iter())).collect()),
                    Said::Roll(all, forks) => {
                        let mut o = party(f, 5);
                        for s in all { match s { None => o.n8(0), Some(s) => {
                            o.n8((1 + s.state as u8) | ((s.body as u8) << 4) | ((s.ready as u8) << 5));
                            o.n128(s.peer.at); o.n16(s.peer.door); o.n64(s.key); o.n8(s.delver as u8); o.text(&s.name);
                        } } }
                        for n in forks { o.count(*n); }
                        o.0
                    }
                    Said::Piece(p) => { let mut o = party(f, 6); o.count(p.id); o.count(p.step); o.n32(p.len); o.n64(p.sum); o.n16(p.n); o.0.extend(&p.bytes); o.0 }
                    Said::Bye(w) => { let mut o = party(f, 7); o.n8(w.map_or(255, |w| w as u8)); o.0 }
                }
            }
        }
    }
    pub fn read(bytes: &[u8]) -> Option<Packet> {
        if bytes.len() > MOST { return None; }
        let mut i = In(bytes);
        if i.take(4)? != OURS { return None; }
        let kind = i.n8()?;
        let p = match kind {
            0 => Packet::Knock { rules: i.n64()?, key: i.n64()?, cookie: i.n64()?, delver: delver(&mut i)?, name: tidy(i.text()?) },
            1 => Packet::Cookie(i.n64()?),
            2 => Packet::No(why(i.n8()?)?),
            3 => Packet::Come { cookie: i.n64()?, secret: i.n64()?, seat: seat(&mut i)?, reign: i.n8()? },
            4..=7 => Packet::Party { secret: i.n64()?, seat: seat(&mut i)?, reign: i.n8()?, said: match kind {
                4 => {
                    let has = i.n8()?;
                    if has > 31 { return None; }
                    let (no, cur) = (i.count()?, step(&mut i)?);
                    let acks = four(&mut i, |i| i.off(cur))?;
                    let (base, since, spare, usual, delay) = (step(&mut i)?, step(&mut i)?, i.n8()? as i8, i.n8()?, i.n8()?);
                    let mark = if has & MARK != 0 { Some((i.off(cur)?, i.n32()?)) } else { None };
                    let got = if has & GOT != 0 { Some(Got { id: i.count()?, first: i.n16()?, after: i.n32()? }) } else { None };
                    let wants = if has & WANTS != 0 { let b = i.n8()?; Some((Delver::from_index(b as usize >> 1)?, b & 1 == 1)) } else { None };
                    let mut runs = vec![];
                    let n = i.n8()? as usize;
                    if n > SEATS { return None; }
                    for _ in 0..n { runs.push(Run { seat: seat(&mut i)?, from: i.off(cur)?, items: item::read(&mut i)? }); }
                    Said::Turn(Turn { no, cur, acks, base, lost: has & LOST != 0, wants, near: has & NEAR != 0, since, spare, usual, delay, mark, got, runs })
                }
                5 => {
                    let mut all = [const { None }; SEATS];
                    for s in &mut all {
                        let b = i.n8()?;
                        if b == 0 { continue; }
                        let state = match b & 15 { 1 => State::Coming, 2 => State::Plays, 3 => State::Away, _ => return None };
                        if b >> 4 > 3 { return None; }
                        *s = Some(Sits { state, body: b >> 4 & 1 == 1, ready: b >> 5 == 1, peer: Peer { at: i.n128()?, door: i.n16()? }, key: i.n64()?, delver: delver(&mut i)?, name: tidy(i.text()?) });
                    }
                    Said::Roll(all, four(&mut i, step)?)
                }
                6 => {
                    let p = Piece { id: i.count()?, step: step(&mut i)?, len: i.n32()?, sum: i.n64()?, n: i.n16()?, bytes: std::mem::take(&mut i.0).to_vec() };
                    let (len, from) = (p.len as usize, p.n as usize * PIECE);
                    // Every piece has its one length, so none can lie over another or past the end.
                    if len > SAVE_MOST || from >= len || p.bytes.len() != PIECE.min(len - from) { return None; }
                    Said::Piece(p)
                }
                _ => Said::Bye(match i.n8()? { 255 => None, n => Some(why(n)?) }),
            } },
            8 => Packet::KnockAt { attempt: i.n64()?, rules: i.n64()?, key: i.n64()?, cookie: i.n64()?, delver: delver(&mut i)?, name: tidy(i.text()?) },
            9 => Packet::HeardAt { attempt: i.n64()?, reason: match i.n8()? { 255 => None, n => Some(why(n)?) } },
            _ => return None,
        };
        i.done()?;
        Some(p)
    }
}
