//! What kind of blow it is, before anybody asks what it does: out of the shape and the stuff of what lands. And how each kind
//! meets iron that is worn: an edge pays for every grain of it (`World::carve`), a point looks for the way round it, and weight
//! goes through it into whatever is underneath. Only a blow that says what it is (`sim.force`) is asked.

use crate::data::Weapon;
use crate::ether::{Cut, Skin, rank, whim};
use crate::state::*;
use crate::tuning::blows::*;
use crate::wounds::Strike;
use gem_matter::arms::{Force, force};
use gem_matter::bank::{brittle, soaks};
use gem_matter::{Can, Figure, Slot, Stuff, V, Zone, anatomy, plan};

/// The arm that holds a weapon, as it is drawn.
pub fn arm(w: Weapon) -> Figure { match w { Weapon::Sword => Figure::ArmSword, Weapon::Spear => Figure::ArmSpear, Weapon::Axe => Figure::ArmAxe, Weapon::Pistol => Figure::ArmPistol, Weapon::Blunderbuss => Figure::ArmBlunderbuss } }
/// So narrow a blow goes end first, half of it in degrees.
const THRUST: f32 = 40.;

impl World {
    /// What the weapon in the player's hand does now, worn as it is.
    pub fn wields(&self) -> Force {
        let (w, g) = (self.player.weapon, &self.player.gear);
        if w.info().balls > 0 { return Force::POINT; }
        let p = plan(arm(w));
        force(p, |i| (p.slots[i].zone == Zone::Held).then(|| p.slots[i].stuff), w.info().arc < THRUST).unwrap_or(Force::BLUNT).dulled(g.keen(w))
    }
}
impl Mob {
    /// What it hits with, as much of it as is left: what is in its hand, or else the hand, or all of it.
    pub fn strikes(&self) -> Strike {
        let f = self.figure();
        let p = plan(f);
        let armed = !self.disarmed() && self.wits.by == crate::minds::Move::Blow && anatomy(f).organs.iter().any(|o| o.can == Can::Strike && o.of.contains(&Zone::Held));
        let of = |i: usize| { let z = p.slots[i].zone; if armed { z == Zone::Held } else { matches!(z, Zone::ArmL | Zone::ArmR) } };
        let held = |i: usize| match self.body.skin.get(i) { Some(s) => s.held.then_some(s.stuff), None => Some(p.slots[i].stuff) }.filter(|_| of(i));
        let mut n = [0u32; Stuff::ALL.len()];
        for i in 0..p.slots.len() { if let Some(s) = held(i) { n[s as usize] += 1; } }
        let stuff = Stuff::ALL.into_iter().max_by_key(|s| (n[*s as usize] as f32 * gem_matter::arms::weighs(*s)) as u32).unwrap_or(Stuff::Bone);
        let low = self.wits.by == crate::minds::Move::Lunge || p.size.1 < 0.8;
        // Bare, it is a claw if it rakes and all of it if it does not.
        let k = if armed { force(p, held, false).unwrap_or(Force::BLUNT) } else if self.wits.by == crate::minds::Move::Ram { Force::BLUNT } else { Force { weight: 0.5, ..Force::EDGE } };
        Strike::of(k, stuff, if low { 0.3 } else { 1.1 })
    }
}

// ------------------------------------------------------------ how it meets what is worn
/// How a point came at somebody who wears something. `Plain`: it is no point, or nobody asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Thrust { Plain, /// Between the plates.
    Gap, /// Onto one of them.
    Square }
/// Worn, and it stops things.
fn plate(s: &Slot, k: &Skin) -> bool { s.worn && k.held && soaks(k.stuff) == 0. }

/// A point goes in where the least iron is, near where it was aimed; the hand finds that much by itself. Past `heart` nothing is
/// looked at: that is his back.
pub(crate) fn aims(f: Option<Force>, cut: Cut, heart: V, slots: &[Slot], skin: &[Skin], spots: &[V]) -> (Cut, Thrust) {
    let (Some(f), Cut::Ball { eye, dir }) = (f, cut) else { return (cut, Thrust::Plain) };
    if f.point <= 0. { return (cut, Thrust::Plain); }
    let u = if dir.2.abs() < 0.9 { V(dir.1, -dir.0, 0.).norm() } else { V(1., 0., 0.) };
    let v = dir.cross(u);
    let reach = SEEKS * f.point;
    let deep = (heart - eye).dot(dir);
    // Straight on, and then round about it, near before far.
    let ways: [(f32, f32); 17] = std::array::from_fn(|i| if i == 0 { (0., 0.) } else { let (r, a) = (if i < 9 { 0.5 } else { 1. } * reach, i as f32 * std::f32::consts::FRAC_PI_4); (a.cos() * r, a.sin() * r) });
    let mut met = [(0u32, 0u32); 17];
    for (i, s) in slots.iter().enumerate().filter(|(i, _)| skin[*i].held) {
        let d = spots[i] - eye;
        let (a, b) = (d.dot(u), d.dot(v));
        if a.abs().max(b.abs()) > reach + HEAD { continue; }
        let iron = plate(s, &skin[i]);
        if iron && d.dot(dir) > deep || !iron && (s.worn || matches!(s.zone, Zone::Held | Zone::Loose)) { continue; }
        for (w, m) in ways.iter().zip(&mut met) { if (a - w.0).powi(2) + (b - w.1).powi(2) < HEAD * HEAD { if iron { m.0 += 1; } else { m.1 += 1; } } }
    }
    let best = (0..17).filter(|i| met[*i].1 > 0).min_by_key(|i| (met[*i].0.max(GAP), *i));
    match best {
        Some(i) if met[i].0 <= GAP => (Cut::Ball { eye: eye + u * ways[i].0 + v * ways[i].1, dir }, Thrust::Gap),
        _ if met[0].0 > 0 => (cut, Thrust::Square),
        _ => (cut, Thrust::Plain),
    }
}
/// How much further from the line of a thrust (`off`, squared) a place counts as being: between the plates, it leaves them be.
pub(crate) fn shies(t: Thrust, s: &Slot, k: &Skin, off: f32) -> f32 { if t == Thrust::Gap && plate(s, k) && off > HEAD * HEAD { 9. } else { 0. } }
/// What a worn grain costs this blow, that would cost an edge or a ball `hard`: whatever has next to no edge stops dead at iron,
/// and a point pays for having missed the gaps. `keen` is in `hard` already. What was quenched goes for the same as ever.
pub(crate) fn costs(f: Option<Force>, t: Thrust, s: &Slot, k: &Skin, keen: f32, hard: f32, left: f32) -> f32 {
    let Some(f) = f.filter(|_| plate(s, k) && k.frail == 0) else { return hard };
    let sharp = ((f.edge + f.point) / keen / CUTS_FROM).min(1.);
    let hard = if t == Thrust::Square { hard * (1. + (SQUARE - 1.) * f.point / (f.edge + f.point)) } else { hard };
    if sharp < 1. { (hard / sharp.max(0.01)).min(left.max(1.)) } else { hard }
}
/// Iron stopped `units` of it, and the weight of that goes on. What is soft under there takes some up, and what is brittle
/// breaks: those places go in `broke`, out of `rest`, which the blow has not struck. Says how much arrived, and where.
pub(crate) fn under(f: Option<Force>, units: f32, (cut, push): (Cut, (f32, f32)), rest: &[u64], (slots, skin, spots): (&[Slot], &[Skin], &[V]), salt: u32, broke: &mut Vec<u64>) -> (f32, V) {
    let Some(f) = f else { return (0., V::default()) };
    // Where it met the iron: the first of it along the way.
    let (eye, line, flat) = match cut { Cut::Ball { eye, dir } => (eye, dir, None), Cut::Blade { eye, normal } => (eye, V(push.0, push.1, 0.), Some(normal)), Cut::None => return (0., V::default()) };
    let far = |i: usize| { let d = spots[i] - eye; let k = d.dot(line); let off = match flat { Some(n) => d.dot(n).abs(), None => (d.dot(d) - k * k).max(0.).sqrt() }; (off - 0.05).max(0.) * 100. + d.dot(d) };
    let Some(place) = (0..slots.len()).filter(|i| plate(&slots[*i], &skin[*i])).min_by(|a, b| far(*a).total_cmp(&far(*b))).map(|i| spots[i]) else { return (0., V::default()) };
    let heft = units * (f.blunt * f.weight.min(HEAVIEST)).min(1.);
    if heft <= 0. { return (0., place); }
    let mut pads = 0.;
    for r in rest {
        let i = *r as u32 as usize;
        let d = spots[i] - place;
        let d = d.dot(d);
        if d > FELT_ROUND * FELT_ROUND { continue; }
        let k = &skin[i];
        if slots[i].worn && d < PADS_ROUND * PADS_ROUND { pads += soaks(k.stuff); }
        if (brittle(k.stuff) && !slots[i].worn || k.frail > 0) && slots[i].zone != Zone::Held && whim(i ^ (salt as usize) << 9) < BREAKS_MOST { broke.push(rank(d, i)); }
    }
    let felt = heft - (pads * PAD_TAKES).min(heft * PAD_MOST);
    broke.sort_unstable();
    broke.truncate((felt * BREAKS) as usize);
    (felt, place)
}
