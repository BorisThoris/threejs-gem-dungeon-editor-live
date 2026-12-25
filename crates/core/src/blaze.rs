//! Fire on the blade in hand. What burns there is a film along it: what it was dipped in, or no more than the fat and soot any blade
//! has. It takes fire where it touched some, the fire goes along it both ways, and each place burns until its film is gone, so it
//! goes out first where it was lit. `Player::blade_lit_until` is when the last of it does, and only follows from this.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::Weapon;
use crate::craft::flares;
use crate::ether::Body;
use crate::gear::Gear;
use crate::state::*;
use crate::tuning::{DT, ether::BLADE_BURNS, heat::BLADE_CREEPS};
use gem_matter::{Figure, Slot, Stuff, Zone, bank, light, plan};
use std::{borrow::Cow, sync::OnceLock};

/// So many places there are along a blade, from the guard to the tip.
pub const LONG: usize = 12;
/// Brought nearer by more seconds than this at once, the end of it is no rain but something that put it out.
const OUT: f32 = 0.2;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blaze { /// Seconds that the film on each place would still burn; which of them are alight, by bits; and how far the fire is on its way to the next.
    pub left: [f32; LONG], pub lit: u16, creeps: f32, /// The end of it as it was worked out last, to tell when something else has brought that nearer.
    ends: f32, /// What was in hand when it caught. Changed for another, that one's coat is not what burns.
    pub on: Weapon }
crate::pack::pack!(Blaze { left, lit, creeps, ends, on });

impl Blaze {
    fn is_lit(&self, i: usize) -> bool { self.lit >> i & 1 == 1 }
    /// Which places of that weapon have burnt bare while the rest still burns, by bits.
    pub fn bare(&self, w: Weapon) -> u16 { if self.lit == 0 || self.on != w { 0 } else { (0..LONG).filter(|i| self.left[*i] <= 0.).fold(0, |b, i| b | 1 << i) } }
    /// Seconds until there is no more fire on it.
    fn lasts(&self) -> f32 {
        (0..LONG).filter(|i| self.left[*i] > 0.).filter_map(|i| {
            let far = (0..LONG).filter(|k| self.is_lit(*k)).map(|k| k.abs_diff(i)).min()?;
            Some(self.left[i] + (far as f32 * BLADE_CREEPS - self.creeps).larger(0.))
        }).fold(0., Alike::larger)
    }
}

impl Gear {
    /// Which place along what burns every slot of a figure is at: the blade of an arm, or the thing off the floor itself.
    pub fn along(&self, f: Figure, w: Weapon) -> Cow<'static, [u8]> { match &self.piece { Some(k) if w == Weapon::Found => Cow::Owned(k.along()), _ => Cow::Borrowed(along(f)) } }
}
impl Player {
    /// What burns on the blade in hand: what it was dipped in, or the fat of whatever it has been through.
    pub fn blade_film(&self) -> Stuff { film(&self.gear, self.weapon) }
    /// How hot all of it looks, 0 to 1: from the coals, or from a fire that is out. While that burns, each place has its own.
    pub fn blade_glows(&self, time: f32) -> f32 {
        let left = if self.gear.blaze.lit != 0 { 0. } else { self.blade_fire(time) * DULL as f32 / bank::ALIGHT as f32 };
        left.larger(self.gear.irons.heat[self.weapon as usize] / bank::ALIGHT as f32)
    }
}

/// How hot iron is where the film on it has burnt off, in the steps of a grain: a dull red.
const DULL: u8 = 124;
/// The fire on what is in hand, on `b`: a film that burns is as bright as the middle of its flame, and the iron it has left glows dull.
/// Where the fire has not come yet there is nothing to see of it.
pub(crate) fn shows(b: &mut Body, g: &Gear, f: Figure, w: Weapon) {
    let (z, along) = (&g.blaze, g.along(f, w));
    let of = light::flame(film(g, z.on)).expect("it burns");
    let root = of.body(of.root(1.), 0.62).map(|c| c.power_of(1. / 2.2) * 255.);
    for (i, a) in along.iter().enumerate().filter(|a| *a.1 != NONE) {
        let s = &mut b.skin[i];
        if !s.held { continue; }
        if z.is_lit(*a as usize) { let k = 0.72 + 0.28 * ((i as u32).wrapping_mul(0x9e37_79b1) >> 24) as f32 / 255.; (s.rgb, s.glow) = (root.map(|c| (c * k) as u8), 235); } else if z.left[*a as usize] <= 0. && s.stuff == Stuff::Iron { s.heat = DULL; }
    }
}
fn film(g: &Gear, w: Weapon) -> Stuff { g.bound.coats[w as usize].map(|c| c.stuff).filter(|s| flares(*s)).unwrap_or(Stuff::Tallow) }

/// Which place along its blade every slot of an arm is at, `NONE` for what is no part of that.
pub const NONE: u8 = u8::MAX;
pub fn along(f: Figure) -> &'static [u8] {
    static ALL: [OnceLock<Vec<u8>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let p = plan(f);
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let at = |s: &Slot| parts[s.part as usize].put(s.at);
        let iron = |s: &&Slot| s.zone == Zone::Held && s.stuff == Stuff::Iron;
        let (mut hand, mut n) = (gem_matter::V::default(), 0.);
        for s in p.slots.iter().filter(|s| s.zone != Zone::Held && s.stuff == Stuff::Flesh) { hand = hand + at(s); n += 1.; }
        let hand = hand * (1. / Alike::larger(n, 1.));
        let far = |s: &Slot| (at(s) - hand).len();
        let (a, b) = p.slots.iter().filter(iron).map(far).fold((f32::MAX, 0f32), |(a, b), d| (a.smaller(d), b.larger(d)));
        p.slots.iter().map(|s| if iron(&s) { (((far(s) - a) / (b - a).larger(1e-3) * LONG as f32) as u8).smaller(LONG as u8 - 1) } else { NONE }).collect()
    })
}

impl World {
    /// Something hot touches the blade, `at` so far along it: 0 at the guard, 1 at the tip.
    pub(crate) fn blade_catches(&mut self, at: f32) {
        let from = ((at.clamp(0., 1.) * LONG as f32) as usize).smaller(LONG - 1);
        let all = BLADE_BURNS * self.burns_on();
        let b = &mut self.player.gear.blaze;
        // As long as ever until the last of it is out, wherever it was lit.
        b.left = [all - from.larger(LONG - 1 - from) as f32 * BLADE_CREEPS; LONG];
        if b.lit == 0 { (b.creeps, b.on) = (0., self.player.weapon); }
        b.lit |= 1 << from;
        b.ends = self.time + b.lasts();
        self.player.blade_lit_until = b.ends;
    }
    /// The film burns down, and the fire goes on to where there is some.
    pub(crate) fn blaze_step(&mut self) {
        if self.player.gear.blaze.lit == 0 { return; }
        let (time, w) = (self.time, self.player.weapon as usize);
        let p = &mut self.player;
        let b = &mut p.gear.blaze;
        // Rain takes from all of it, and water or a haft that is gone puts it out.
        let early = b.ends - p.blade_lit_until;
        if early > DT * 0.5 { for l in &mut b.left { *l = (*l - early).larger(0.); } }
        // Put out, it leaves on the blade what has not burnt.
        if p.blade_lit_until <= time && early > OUT { *b = Blaze::default(); return; }
        b.creeps += DT;
        if b.creeps >= BLADE_CREEPS { b.creeps -= BLADE_CREEPS; let next = b.lit | b.lit << 1 | b.lit >> 1; for i in 0..LONG { if next >> i & 1 == 1 && b.left[i] > 0. { b.lit |= 1 << i; } } }
        for i in 0..LONG { if b.is_lit(i) { b.left[i] = (b.left[i] - DT).larger(0.); if b.left[i] == 0. { b.lit &= !(1 << i); } } }
        if b.lit != 0 { b.ends = time + b.lasts(); p.blade_lit_until = b.ends; return; }
        let own = b.on == p.weapon;
        *b = Blaze::default();
        p.blade_lit_until = p.blade_lit_until.smaller(time);
        let Some(c) = p.gear.bound.coats[w].filter(|c| own && flares(c.stuff)) else { return };
        p.gear.bound.coats[w] = None;
        self.say(format!("{} has burnt off the blade.", crate::craft::capital(c.stuff.row().name)));
    }
}
