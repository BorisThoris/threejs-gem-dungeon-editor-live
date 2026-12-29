//! What one seat does in one step, and a run of steps of it as bytes. Whatever can be read here is something the rules can be
//! given: there is no way to write down a number that is none, or a button that does not exist.

use crate::bytes::{In, Out};
use crate::tuning::*;
use gem_core::tape::Between;
use gem_core::{Delver, Input};
use std::f32::consts::{FRAC_PI_2, TAU};

/// An `Input` as it travels. Every machine steps with this one, the giver's too, so what is rounded off is missing everywhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Held { mx: i16, my: i16, /// Quarter turns up or down.
    pitch: i16, /// Of a whole turn. Nought when there is no aim.
    aim: u16, /// The buttons, one bit each, then the slot, then whether there is an aim, the satchel, the heavy blow, and what is asked for at the
    /// bench. What is new goes above that.
    down: u64, combat: bool }
const BUTTONS: u32 = 12;
const AIMS: u64 = 1 << (BUTTONS + 8);
const BAG: u64 = AIMS << 1;
const HEAVY: u64 = BAG << 1;
const BENCH: u32 = HEAVY.trailing_zeros() + 1;
const OFFHAND: u64 = 1 << (BENCH + 8);
// Bit 32 carries combat on party tapes. On the wire combat shares the note byte.
const COMBAT_TEXT: u64 = OFFHAND << 1;
const JUMP: u64 = COMBAT_TEXT << 1;
const LOW: u64 = JUMP << 1;
const OFFHAND_DRAW: u64 = LOW << 1;
const THROW_ARM: u64 = OFFHAND_DRAW << 1;
const USE_HELD: u64 = THROW_ARM << 1;
const LOADOUT: u32 = USE_HELD.trailing_zeros() + 1;
const LOADOUT_MASK: u64 = 7;
impl From<&Input> for Held {
    fn from(i: &Input) -> Held {
        // Every field by name: a new one that does not travel would be a party that parts.
        let Input { mx, my, pitch, aim, sprint, attack, kick, use_, lamp, bar, mark, drop_key, bag, next, prev, slot, toss, toss_force, power, heavy, offhand, bench, combat, jump, low, offhand_draw, throw_arm, use_held, loadout } = *i;
        let part = |v: f32| (v.max(-1.).min(1.) * 32767.).round() as i16;
        let down = [sprint, attack, kick, use_, lamp, bar, mark, drop_key, next, prev, power, toss].iter().enumerate().fold(((slot & 63 | (toss_force & 3) << 6) as u64) << BUTTONS, |n, (k, on)| n | (*on as u64) << k);
        let aim = aim.filter(|a| a.is_finite());
        let loadout = if loadout <= 4 { (loadout as u64) << LOADOUT } else { 0 };
        Held { mx: part(mx), my: part(my), pitch: part(pitch / FRAC_PI_2), aim: aim.map_or(0, |a| (a.rem_euclid(TAU) / TAU * 65536.).round() as u32 as u16), combat, down: down | if aim.is_some() { AIMS } else { 0 } | if bag { BAG } else { 0 } | if heavy { HEAVY } else { 0 } | (bench as u64) << BENCH | if jump { JUMP } else { 0 } | if low { LOW } else { 0 } | if offhand { OFFHAND } else { 0 } | if offhand_draw { OFFHAND_DRAW } else { 0 } | if throw_arm { THROW_ARM } else { 0 } | if use_held { USE_HELD } else { 0 } | loadout }
    }
}
impl Held {
    pub fn input(&self) -> Input {
        let (part, d) = (|v: i16| v as f32 * (1. / 32767.), |k: u32| self.down >> k & 1 == 1);
        Input { mx: part(self.mx), my: part(self.my), pitch: self.pitch as f32 * (FRAC_PI_2 / 32767.), aim: (self.down & AIMS != 0).then_some(self.aim as f32 * (TAU / 65536.)),
            sprint: d(0), attack: d(1), kick: d(2), use_: d(3), lamp: d(4), bar: d(5), mark: d(6), drop_key: d(7), bag: self.down & BAG != 0, next: d(8), prev: d(9), power: d(10), toss: d(11), slot: (self.down >> BUTTONS & 63) as u8, toss_force: (self.down >> (BUTTONS + 6) & 3) as u8,
            heavy: self.down & HEAVY != 0, offhand: self.down & OFFHAND != 0, jump: self.down & JUMP != 0, low: self.down & LOW != 0, offhand_draw: self.down & OFFHAND_DRAW != 0, throw_arm: self.down & THROW_ARM != 0, use_held: self.down & USE_HELD != 0, combat: self.combat, bench: (self.down >> BENCH) as u8, loadout: self.loadout() }
    }
    /// The same on a tape; what stands there and cannot be read is nothing.
    pub fn text(&self) -> String {
        let flags = self.down | if self.combat { COMBAT_TEXT } else { 0 };
        format!("{:x},{:x},{:x},{:x},{flags:x}", self.mx as u16, self.my as u16, self.pitch as u16, self.aim)
    }
    pub fn from_text(s: &str) -> Option<Held> {
        let n: Vec<u64> = s.split(',').map(|v| u64::from_str_radix(v, 16).ok()).collect::<Option<_>>()?;
        let [mx, my, pitch, aim] = [0, 1, 2, 3].map(|k| n.get(k).and_then(|v| u16::try_from(*v).ok()));
        let flags = *n.get(4)?;
        Some(Held { mx: mx? as i16, my: my? as i16, pitch: pitch? as i16, aim: aim?, down: flags & !COMBAT_TEXT, combat: flags & COMBAT_TEXT != 0 })
            .filter(|h| n.len() == 5 && h.real())
    }
    fn loadout(&self) -> u8 { ((self.down >> LOADOUT) & LOADOUT_MASK) as u8 }
    fn real(&self) -> bool {
        self.down >> LOADOUT <= 4 && self.down & COMBAT_TEXT == 0 && (self.down & AIMS != 0 || self.aim == 0)
    }
}

/// What else there is to say of a seat at a step. Only the host says any of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Note { #[default] Plays, /// Nobody is at that seat, or they were not heard in time.
    Still, Comes(Delver), Goes,
    Crosses(Delver) }

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Item { pub held: Held, pub does: Vec<Between>, pub note: Note }
impl Item {
    pub fn only(note: Note) -> Item { Item { note, ..Item::default() } }
    /// Whether anybody may say it of themselves.
    pub fn own(&self) -> bool { self.note == Note::Plays }
}
/// Whether a choice is short enough to go along.
pub fn fits(b: &Between) -> bool { b.text().len() <= WORDS }

// What of an item is not as in the one before it. Without the top bit; with it, the number of steps more that are the same.
const MX: u8 = 1;
const MY: u8 = 2;
const PITCH: u8 = 4;
const AIM: u8 = 8;
const DOWN: u8 = 16;
const DID: u8 = 32;
const NOTE: u8 = 64;
const MORE: u8 = 128;
/// What a note says once the high bit for held combat has been taken off.
const CROSSING: u8 = 3 + Delver::ALL.len() as u8;

/// As many of these as go into `room` bytes, from the first on, and how many that was. The first is told apart from nothing.
pub fn write<'a>(items: impl Iterator<Item = &'a Item>, room: usize, o: &mut Out) -> usize {
    let (full, at) = (o.0.len() + room, o.0.len());
    o.n16(0);
    let (mut was, mut n, mut again) = (&Item::default(), 0, None::<usize>);
    for i in items.take(RUN) {
        if i == was && i.does.is_empty() {
            match again { Some(k) if o.0[k] < 255 => o.0[k] += 1, _ => { if o.0.len() >= full { break; } again = Some(o.0.len()); o.n8(MORE); } }
        } else {
            let from = o.0.len();
            let (h, w) = (&i.held, &was.held);
            let what = [(MX, h.mx != w.mx), (MY, h.my != w.my), (PITCH, h.pitch != w.pitch), (AIM, h.aim != w.aim), (DOWN, h.down != w.down), (DID, !i.does.is_empty()), (NOTE, i.note != was.note || h.combat != w.combat)].iter().fold(0, |n, (b, on)| if *on { n | b } else { n });
            o.n8(what);
            for (b, v) in [(MX, h.mx as u16), (MY, h.my as u16), (PITCH, h.pitch as u16), (AIM, h.aim)] { if what & b != 0 { o.n16(v); } }
            if what & DOWN != 0 { o.bits(h.down); }
            if what & DID != 0 { o.n8(i.does.len().min(DOES) as u8); for b in i.does.iter().take(DOES) { o.text(&b.text()); } }
            if what & NOTE != 0 {
                let note = match i.note { Note::Plays => 0, Note::Still => 1, Note::Goes => 2, Note::Comes(d) => 3 + d as u8, Note::Crosses(d) => CROSSING + d as u8 };
                o.n8(note | (u8::from(h.combat) << 7));
            }
            if o.0.len() > full { o.0.truncate(from); break; }
            again = None;
        }
        (was, n) = (i, n + 1);
    }
    o.0[at..at + 2].copy_from_slice(&(n as u16).to_le_bytes());
    n
}
/// Them back. None if any of it is not as `write` does it.
pub fn read(i: &mut In) -> Option<Vec<Item>> {
    let n = i.n16()? as usize;
    if n > RUN { return None; }
    let mut all: Vec<Item> = vec![];
    let mut was = Item::default();
    while all.len() < n {
        let what = i.n8()?;
        was.does.clear();
        if what & MORE != 0 {
            let more = (what & !MORE) as usize + 1;
            if all.len() + more > n { return None; }
            all.extend(std::iter::repeat_n(&was, more).cloned());
            continue;
        }
        let h = &mut was.held;
        if what & MX != 0 { h.mx = i.n16()? as i16; }
        if what & MY != 0 { h.my = i.n16()? as i16; }
        if what & PITCH != 0 { h.pitch = i.n16()? as i16; }
        if what & AIM != 0 { h.aim = i.n16()?; }
        if what & DOWN != 0 { h.down = i.bits()?; }
        if !h.real() { return None; }
        if what & DID != 0 {
            let n = i.n8()? as usize;
            if n > DOES { return None; }
            for _ in 0..n { was.does.push(i.text().filter(|t| t.len() <= WORDS).and_then(Between::from_text)?); }
        }
        if what & NOTE != 0 {
            let note = i.n8()?;
            h.combat = note & 128 != 0;
            was.note = match note & 127 {
                0 => Note::Plays, 1 => Note::Still, 2 => Note::Goes,
                d if d >= CROSSING => Note::Crosses(Delver::from_index((d - CROSSING) as usize)?),
                d => Note::Comes(Delver::from_index((d - 3) as usize)?),
            };
        }
        all.push(was.clone());
    }
    Some(all)
}

#[cfg(test)]
mod combat_input {
    use super::*;

    #[test]
    fn the_charge_and_parry_buttons_travel_with_the_other_buttons() {
        let items: Vec<_> = [(false, false), (true, true), (true, false), (false, false)].into_iter().map(|(combat, attack)| {
            let held = Held::from(&Input { combat, attack, offhand: true, offhand_draw: combat && !attack, throw_arm: attack, use_held: combat, bench: 255, jump: combat, low: !attack, ..Input::default() });
            assert_eq!(Held::from_text(&held.text()), Some(held));
            Item { held, ..Default::default() }
        }).collect();
        let mut out = Out::default();
        assert_eq!(write(items.iter(), 64, &mut out), items.len());
        let came = read(&mut In(&out.0)).unwrap();
        assert_eq!(came, items);
        assert!(came[1].held.input().throw_arm && !came[2].held.input().throw_arm);
        assert_eq!(came.iter().map(|i| i.held.input().use_held).collect::<Vec<_>>(), [false, true, true, false]);
        assert!(came[1].held.input().combat && came[1].held.input().attack && came[1].held.input().jump && !came[1].held.input().low);
        assert!(came[2].held.input().combat && !came[2].held.input().attack && came[2].held.input().jump && came[2].held.input().low);
        assert!(came[2].held.input().offhand_draw && !came[3].held.input().offhand_draw);
        assert!(!came[3].held.input().combat);
    }

    #[test]
    fn quick_loadout_commands_keep_belt_and_combat_fields() {
        let items: Vec<_> = (0..=4).map(|loadout| {
            let held = Held::from(&Input { loadout, use_held: true, combat: true, slot: 2, toss: true, toss_force: 3, bench: 255, ..Input::default() });
            assert_eq!(Held::from_text(&held.text()), Some(held));
            Item { held, ..Default::default() }
        }).collect();
        let mut out = Out::default();
        assert_eq!(write(items.iter(), 128, &mut out), items.len());
        let came = read(&mut In(&out.0)).unwrap();
        assert_eq!(came, items);
        for (command, item) in came.iter().enumerate() {
            let input = item.held.input();
            assert_eq!((input.loadout, input.slot, input.toss_force, input.bench), (command as u8, 2, 3, 255));
            assert!(input.use_held && input.combat && input.toss);
        }
        assert!(Held::from_text(&format!("0,0,0,0,{:x}", 5_u64 << LOADOUT)).is_none());
    }
}
