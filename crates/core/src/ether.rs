//! What everything down there is made of: grains. A grain is one coloured pixel of some stuff, and it is either held in a
//! place on a body or free, with a position, a speed and a mind of its own. A creature is a blueprint that grains are
//! holding to; a blow lets some of them go. What is let go still exists, and goes to whoever is nearest and wants it: you,
//! the thing it came off, or the other loose ones. Fire is the only thing that ends it.
//!
//! One rule keeps the books straight: a grain is worth the same whoever has it, and one of them has it.

use crate::map::*;
use crate::nav::clear;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::ether::*;
use crate::tuning::{DT, EYE_H, noise};
use gem_matter::{Act, Figure, GRAIN, Part, Plan, Stuff, V, Zone, plan, pose, span, strike, yaw};

pub fn figure(kind: MobKind) -> Figure {
    use MobKind::*;
    match kind { Warden => Figure::Warden, Bonehand => Figure::Bonehand, Cutpurse => Figure::Cutpurse, Harrier => Figure::Harrier, Keeper => Figure::Keeper, Reaper => Figure::Reaper, Crown => Figure::Crown, Husk => Figure::Husk, Rat => Figure::Rat, Toad => Figure::Toad, Moth => Figure::Moth, Bats => Figure::Bat, Wisp => Figure::Wisp, Sentry => Figure::Sentry }
}
/// Whether a creature comes apart at all. The Keeper is one stone, and the Crown has rules of its own.
pub fn parts(kind: MobKind) -> bool { matches!(kind, MobKind::Warden | MobKind::Bonehand | MobKind::Cutpurse | MobKind::Harrier | MobKind::Rat | MobKind::Husk) }
/// Ether in a whole creature. The Warden's keeps little, or it would be a well.
fn worth(kind: MobKind) -> f32 { match kind { MobKind::Warden => 5., MobKind::Rat => 2., MobKind::Harrier => 16., MobKind::Husk => 0., _ => 12. } }
/// Wood and cloth and web. Stone never.
pub fn flammable(kind: ThingKind) -> bool { use ThingKind::*; matches!(kind, Barrel | Crate | Table | Shelf | Banner | Web) }
/// How readily stuff takes heat from beside it; 0 never burns.
fn tinder(s: Stuff) -> f32 { match s { Stuff::Cloth => 1., Stuff::Wood => 0.6, Stuff::Flesh => 0.5, Stuff::Bone => 0.35, _ => 0. } }

/// What is in one place on a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin { pub rgb: [u8; 3], pub stuff: Stuff, pub held: bool, /// 0 cold, 255 burning.
    pub heat: u8, pub glow: u8, pub worth: f32 }

/// The grains a creature is holding. Nothing is stored for one that has never been touched.
#[derive(Clone, Default, Debug)]
pub struct Body { pub skin: Vec<Skin>, pub left: u32, /// Grains held and places there are, by zone.
    zones: [u32; 8], whole: [u32; 8], /// Grains alight.
    pub hot: u32, /// Grains taken in since it was last said.
    knit: u32, /// Goes up whenever anything in it changes, and never down: see `changed`.
    pub rev: u32, /// The `rev` at which each `BLOCK` of places last changed.
    stamps: Vec<u32> }
/// Places are watched for change so many at a time.
const BLOCK: usize = 64;
impl Body {
    /// `rev`: that of the body this one takes over from, so that nobody who watched that takes this for old.
    fn of(kind: MobKind, full: bool, rev: u32) -> Body {
        let l = lean(kind);
        let mut b = Body { skin: l.skin.clone(), rev: rev + 1, stamps: vec![rev + 1; l.skin.len().div_ceil(BLOCK)], whole: l.whole, ..Default::default() };
        if full { b.zones = l.whole; b.left = l.skin.len() as u32; } else { for s in &mut b.skin { s.held = false; } }
        b
    }
    #[inline]
    fn touch(&mut self, i: usize) { self.rev += 1; self.stamps[i / BLOCK] = self.rev; }
    /// The places that have changed since `rev` was this much, for whoever draws it. 0 asks for all of them.
    pub fn changed(&self, since: u32) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
        let mut k = 0;
        std::iter::from_fn(move || {
            while k < self.stamps.len() && self.stamps[k] <= since { k += 1; }
            let from = k;
            while k < self.stamps.len() && self.stamps[k] > since { k += 1; }
            (k > from).then(|| from * BLOCK..(k * BLOCK).min(self.skin.len()))
        })
    }
    #[inline]
    fn drop(&mut self, z: Zone, i: usize) -> Skin {
        let s = self.skin[i];
        if s.held { self.touch(i); self.skin[i].held = false; self.skin[i].heat = 0; self.left -= 1; self.zones[z as usize] -= 1; if s.heat > 200 { self.hot -= 1; } }
        s
    }
    fn take(&mut self, p: &Plan, i: usize, g: &Grain) {
        if self.skin[i].held { return; }
        self.skin[i] = Skin { rgb: g.rgb, stuff: g.stuff, held: true, heat: 0, glow: if g.stuff == Stuff::Ether { 200 } else { 0 }, worth: g.worth };
        self.left += 1;
        self.zones[p.slots[i].zone as usize] += 1;
        self.touch(i);
    }
    fn light(&mut self, i: usize) { self.skin[i].heat = 255; self.hot += 1; self.touch(i); }
    fn douse(&mut self) { for i in 0..self.skin.len() { if self.skin[i].heat > 0 { self.skin[i].heat = 0; self.touch(i); } } self.hot = 0; }
    /// What no longer hangs on the heart, in `out`.
    fn loose(&self, l: &Lean, f: &mut Flood, out: &mut Vec<u32>) {
        // One bit for each place that is held and not yet reached: all of a big one fits where the processor is quickest.
        let Flood { bits, todo } = f;
        bits.clear();
        bits.extend(self.skin.chunks(64).map(|c| c.iter().enumerate().fold(0u64, |b, (i, s)| b | (s.held as u64) << i)));
        let mut reach = |i: usize| { let (w, b) = (i / 64, 1u64 << (i % 64)); let new = bits.get(w).is_some_and(|x| x & b != 0); if new { bits[w] ^= b; } new };
        todo.clear();
        todo.extend(l.heart.iter().copied().filter(|i| reach(*i as usize)));
        while let Some(i) = todo.pop() { for n in l.plan.near[i as usize] { if n != gem_matter::NONE && reach(n as usize) { todo.push(n); } } }
        out.clear();
        for (w, b) in bits.iter().enumerate() { let mut b = *b; while b != 0 { out.push((w * 64) as u32 + b.trailing_zeros()); b &= b - 1; } }
    }
}
/// Scratch for `Body::loose`.
#[derive(Default)]
pub struct Flood { bits: Vec<u64>, todo: Vec<u16> }

/// A blueprint with only what a blow asks for, close together: the places by runs that share a part, where the heart is, and a
/// body as it is before anything has happened to it.
struct Lean { plan: &'static Plan, at: Vec<V>, runs: Vec<(u16, u32, u32)>, heart: Vec<u16>, zone: Vec<Zone>, skin: Vec<Skin>, whole: [u32; 8] }
fn lean(kind: MobKind) -> &'static Lean {
    use std::sync::OnceLock;
    static ALL: [OnceLock<Lean>; 16] = [const { OnceLock::new() }; 16];
    ALL[kind as usize].get_or_init(|| {
        let plan = plan(figure(kind));
        let each = worth(kind) / plan.slots.len() as f32;
        let mut l = Lean { plan, at: plan.slots.iter().map(|s| s.at).collect(), runs: vec![], heart: vec![], zone: plan.slots.iter().map(|s| s.zone).collect(), whole: [0; 8], skin: plan.slots.iter().map(|s| Skin { rgb: s.rgb, stuff: s.stuff, held: true, heat: 0, glow: s.glow, worth: each }).collect() };
        for (i, s) in plan.slots.iter().enumerate() {
            match l.runs.last_mut() { Some(r) if r.0 == s.part => r.2 += 1, _ => l.runs.push((s.part, i as u32, i as u32 + 1)) }
            if s.zone == Zone::Heart { l.heart.push(i as u16); }
            l.whole[s.zone as usize] += 1;
        }
        l
    })
}
impl Lean {
    /// Where every place is, for a body standing so.
    fn spots(&self, pose: &[Part], out: &mut Vec<V>) {
        out.clear();
        for (part, from, to) in &self.runs { let q = &pose[*part as usize]; out.extend(self.at[*from as usize..*to as usize].iter().map(|p| put(q, *p))); }
    }
}
// The same as the operators of `V`, but part of this crate: a build that is quick to make does not look inside another.
#[inline(always)]
fn put(q: &Part, p: V) -> V { let (o, a, b, c) = (q.at, q.turn.0, q.turn.1, q.turn.2); V(o.0 + a.0 * p.0 + b.0 * p.1 + c.0 * p.2, o.1 + a.1 * p.0 + b.1 * p.1 + c.1 * p.2, o.2 + a.2 * p.0 + b.2 * p.1 + c.2 * p.2) }
#[inline(always)]
fn less(a: V, b: V) -> V { V(a.0 - b.0, a.1 - b.1, a.2 - b.2) }
#[inline(always)]
fn dot(a: V, b: V) -> f32 { a.0 * b.0 + a.1 * b.1 + a.2 * b.2 }
/// A number that sorts as `d` does, and then by place.
#[inline(always)]
fn rank(d: f32, i: usize) -> u64 { let b = d.to_bits() as i32; let b = b ^ ((b >> 31) as u32 >> 1) as i32; ((b as u32 ^ 0x8000_0000) as u64) << 32 | i as u64 }

/// What a free grain is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Mind { #[default] Fly, Lie, /// On its way: to a body, or to the others.
    Creep, /// Coming to the player.
    Reel }

/// Laid out as it can be handed to a graphics card: 48 bytes, in this order.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Grain {
    pub x: f32, pub y: f32, pub h: f32, pub vx: f32, pub vy: f32, pub vh: f32,
    pub rgb: [u8; 3], pub stuff: Stuff, pub mind: Mind, /// Held still by the lantern.
    pub pinned: bool, /// Of the Warden, and going back to it.
    pub iron: bool, /// 0..1; above 0.8 it burns.
    pub heat: f32, /// Seconds in this mind.
    pub t: f32, pub worth: f32, /// The creature it is climbing onto; in the air, the piece it is part of; on its way to the player, which way round.
    host: u32,
}
const _: () = assert!(size_of::<Grain>() == 48);

/// Scratch for a blow, kept from one to the next.
#[derive(Default)]
pub struct Cutting { spots: Vec<V>, order: Vec<u64>, off: Vec<(usize, bool)>, fell: Vec<u32>, flood: Flood }

/// Something cut off, on its way to the floor: its grains keep their places in it until it touches anything.
#[derive(Clone, Copy)]
pub struct Piece { at: V, v: V, spin: V, t: f32, broken: bool, done: bool }
/// The turn of a body in one step: `spin` is about which axis, in radians a second.
fn turned(spin: V) -> gem_matter::R {
    let a = spin.len() * DT;
    let (n, (s, c)) = (spin.norm(), a.sin_cos());
    let of = |p: V| p * c + n.cross(p) * s + n * (n.dot(p) * (1. - c));
    gem_matter::R(of(V(1., 0., 0.)), of(V(0., 1., 0.)), of(V(0., 0., 1.)))
}

/// Wandering grains on one tile: how many, what they come to, and where they are off to, once somebody has asked.
#[derive(Clone, Copy)]
pub struct Crowd { x: f32, y: f32, n: u32, worth: f32, to: Option<(f32, f32)> }

/// How a blow meets a body, in the world: x east, y south, z up.
#[derive(Clone, Copy, Debug)]
pub enum Cut {
    /// Nothing comes off: a shove.
    None,
    /// A blade sweeps the plane through `eye` with this normal.
    Blade { eye: V, normal: V },
    /// Something small goes along a line.
    Ball { eye: V, dir: V },
}

/// The same for a grain every time, different for each: 0..1.
#[inline]
fn whim(i: usize) -> f32 { ((i as u32).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. }

impl Mob {
    /// What it is doing, and how far through, for the blueprint.
    pub fn act(&self) -> (Act, f32) {
        use Mode::*;
        let f = figure(self.kind);
        let flies = self.h > 0.4 && matches!(self.kind, MobKind::Harrier | MobKind::Moth | MobKind::Bats);
        let act = match self.mode {
            Dead => Act::Dead, Sleep => Act::Sleep, Rise => Act::Rise, Kneel => Act::Kneel, Down => Act::Down, Carry => Act::Carry, Stagger => Act::Stagger,
            // The blow lands when the rules say so, whatever the figure's own time.
            Windup => return (Act::Attack, (self.t / self.windup()).min(1.) * strike(f) * 0.96),
            Attack => return (Act::Attack, strike(f) + (1. - strike(f)) * (self.t / 0.45).min(1.)),
            _ if self.kind == MobKind::Toad && self.v > 0.5 => Act::Under,
            _ if flies => Act::Fly, _ if self.moving => Act::Walk, _ => Act::Idle,
        };
        let (long, round) = span(f, act);
        (act, if round { (self.t / long).fract() } else { (self.t / long).min(1.) })
    }
    /// Whether enough is left to go on with.
    pub fn stands_up(&self) -> bool { self.mode == Mode::Rise || self.enough() }
    pub(crate) fn enough(&self) -> bool { self.body.skin.is_empty() || self.mass() > ENOUGH && self.share(&[Zone::Heart]) > 0.2 }
    fn windup(&self) -> f32 { use crate::tuning::*; self.arms() * match self.kind { MobKind::Warden => WARDEN_WINDUP, _ => BONE_WINDUP } }

    /// Where every part of it is in the world, `ahead` of a step from its last place to this one. What it was doing before
    /// runs into what it does now.
    pub fn stand(&self, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        let f = figure(self.kind);
        let (act, t) = self.act();
        // But a blow falls when it falls.
        if self.since < 0.12 && !(self.mode == Mode::Attack && self.was.0 == act) {
            let [a, b] = spare;
            pose(f, self.was.0, self.was.1, a);
            pose(f, act, t, b);
            gem_matter::mix(a, b, self.since / 0.12, out);
        } else { pose(f, act, t, out); }
        let turn = yaw(self.face);
        let (x, y) = (self.px + (self.x - self.px) * ahead, self.py + (self.y - self.py) * ahead);
        for p in out.iter_mut() { let at = turn.go(p.at); *p = Part { at: at + V(x, y, self.h), turn: turn.then(p.turn) }; }
    }

    pub fn whole(&self) -> bool { self.body.skin.is_empty() || self.body.left as usize == self.body.skin.len() }
    fn share(&self, zones: &[Zone]) -> f32 {
        let b = &self.body;
        let (a, n) = zones.iter().fold((0, 0), |s, z| (s.0 + b.zones[*z as usize], s.1 + b.whole[*z as usize]));
        if b.skin.is_empty() || n == 0 { 1. } else { a as f32 / n as f32 }
    }
    /// Without most of a head there is nothing to see with.
    pub fn blind(&self) -> bool { self.share(&[Zone::Head]) < 0.4 }
    /// How fast it still goes, 0.35 to 1.
    pub fn legs(&self) -> f32 { 0.35 + 0.65 * (self.share(&[Zone::Legs]) * 1.25).min(1.) }
    /// How much longer a blow takes with what arms it has: 1 to 1.7.
    pub fn arms(&self) -> f32 { 1.7 - 0.7 * self.share(&[Zone::ArmL, Zone::ArmR, Zone::Held]) }
    pub fn burning(&self) -> bool { self.body.hot > 0 }
    fn mass(&self) -> f32 { if self.body.skin.is_empty() { 1. } else { self.body.left as f32 / self.body.skin.len() as f32 } }
}

impl World {
    /// The cut the player's hands make now, along `angle`.
    pub(crate) fn aimed(&self, angle: f32, ball: bool) -> Cut {
        let ((s, c), (up, flat)) = (angle.sin_cos(), self.sim.pitch.sin_cos());
        let eye = V(self.player.x, self.player.y, EYE_H - 0.1);
        if ball { return Cut::Ball { eye, dir: V(c * flat, s * flat, up) }; }
        let (ts, tc) = self.sim.swing_tilt.sin_cos();
        // The view's own up and right, turned by the slant of the swing.
        Cut::Blade { eye, normal: V(-c * up * tc - s * ts, -s * up * tc + c * ts, flat * tc) }
    }

    /// Grains leave a creature: `share` of what it has left, or all of it if it is done.
    pub(crate) fn cleave(&mut self, m: &mut Mob, share: f32, cut: Cut, push: (f32, f32), done: bool) {
        if !parts(m.kind) || matches!(cut, Cut::None) { return; }
        let l = lean(m.kind);
        if m.body.skin.is_empty() { m.body = Body::of(m.kind, true, m.body.rev); }
        // A big one has fourteen thousand places: each is worked out once, and nothing is allocated for them.
        let mut s = std::mem::take(&mut self.sim.cut);
        m.stand(1., &mut self.sim.pose, &mut self.sim.spare);
        l.spots(&self.sim.pose, &mut s.spots);
        let (spots, skin) = (&s.spots, &m.body.skin);
        let at = |i: usize| spots[i];
        let heart = l.heart.iter().map(|i| *i as usize).filter(|i| skin[*i].held).fold((V(0., 0., 0.), 0.), |a, i| (a.0 + at(i), a.1 + 1.));
        let heart = if heart.1 > 0. { heart.0 * (1. / heart.1) } else { V(m.x, m.y, m.h + 0.8) };
        s.order.clear();
        let held = (0..skin.len()).filter(|i| skin[*i].held);
        match cut {
            Cut::None => {}
            Cut::Blade { eye, normal } => { let side = if (heart - eye).dot(normal) >= 0. { 1. } else { -1. }; s.order.extend(held.map(|i| rank(dot(less(at(i), eye), normal) * side, i))); }
            Cut::Ball { eye, dir } => s.order.extend(held.map(|i| { let d = less(at(i), eye); let k = dot(d, dir); rank(dot(d, d) - k * k, i) })),
        }
        let n = ((s.order.len() as f32 * share).ceil() as usize).min(s.order.len());
        if n > 0 && n < s.order.len() { s.order.select_nth_unstable(n - 1); }
        // Which places, and whether they were struck off or only came down with the rest.
        let mut off = std::mem::take(&mut s.off);
        off.clear();
        off.extend(s.order[..n].iter().map(|i| (*i as u32 as usize, true)));
        for (i, _) in &off { m.body.drop(l.zone[*i], *i); }
        if done { off.extend(s.order[n..].iter().map(|i| (*i as u32 as usize, false))); } else { m.body.loose(l, &mut s.flood, &mut s.fell); off.extend(s.fell.iter().map(|i| (*i as usize, false))); }
        for (i, _) in &off[n..] { m.body.drop(l.zone[*i], *i); }
        if off.is_empty() { s.off = off; self.sim.cut = s; return; }

        // A piece flies as one: thrown together, turning about its middle. It is grains again when it lands.
        let mut mid = [(V(0., 0., 0.), 0.); 2];
        for (i, a) in &off { let g = &mut mid[*a as usize]; *g = (g.0 + at(*i), g.1 + 1.); }
        let mid = mid.map(|g| g.0 * (1. / f32::max(g.1, 1.)));
        let rng = self.rng();
        let way = [0, 1].map(|k| { let k = if k == 0 { 0.5 } else if matches!(cut, Cut::Ball { .. }) { 0.6 } else { 1. }; (push.0 * rng.between(1.4, 2.6) * k + rng.between(-0.6, 0.6), push.1 * rng.between(1.4, 2.6) * k + rng.between(-0.6, 0.6), rng.between(1.2, 3.) * k, V(rng.between(-5., 5.), rng.between(-5., 5.), rng.between(-3., 3.))) });
        // Some of it is spray: more from a ball than from an edge. The rest stays together, unless there is no more creature.
        let (blast, spray) = if matches!(cut, Cut::Ball { .. }) { (5., 0.12) } else { (0.8, 0.05) };
        let whole = [!done, true].map(|w| w && self.sim.pieces.len() < 64);
        let first = self.sim.pieces.len() as u32;
        for (mid, w) in mid.iter().zip(&way) { self.sim.pieces.push(Piece { at: *mid, v: V(w.0, w.1, w.2), spin: w.3, t: 0., broken: false, done: false }); }
        let within = self.within(m.x, m.y);
        let iron = m.kind == MobKind::Warden;
        for (i, a) in &off {
            let (at, s, mid, w) = (at(*i), m.body.skin[*i], mid[*a as usize], way[*a as usize]);
            let r = at - mid;
            let spin = w.3.cross(r);
            let loose = !whole[*a as usize] || whim(*i ^ 0x55) < spray;
            let k: f32 = if loose { blast * whim(*i) * whim(*i) } else { 0. };
            let (x, y) = self.home(at.0, at.1, at.2, within);
            let host = if loose || (x, y) != (at.0, at.1) { 0 } else { first + *a as u32 + 1 };
            self.free(Grain { x, y, h: at.2, vx: w.0 + spin.0 + r.0 * k * 3., vy: w.1 + spin.1 + r.1 * k * 3., vh: w.2 + spin.2 + r.2 * k, rgb: s.rgb, stuff: s.stuff, mind: Mind::Fly, pinned: false, iron, heat: s.heat as f32 / 255., t: 0., worth: s.worth, host });
        }
        let tilt = self.sim.swing_tilt;
        self.events.push(Event { kind: Ev::Shed, x: mid[1].0, y: mid[1].1, h: mid[1].2, n: tilt, cells: off.len() as u64, mob: Some(m.kind) });
        s.off = off;
        self.sim.cut = s;
    }

    /// Whatever a creature still holds drops where it stands.
    pub(crate) fn fall(&mut self, m: &mut Mob) { if m.body.skin.is_empty() || m.body.left > 0 { self.cleave(m, 1., Cut::Ball { eye: V(m.x, m.y, m.h + 0.8), dir: V(0., 0., 1.) }, (0., 0.), true); } }

    pub(crate) fn free(&mut self, g: Grain) {
        if self.grains.len() < GRAINS_MAX { return self.grains.push(g); }
        // The floor can only hold so much: dust makes room, and if there is none within reach, two of a kind become one
        // that is worth both.
        let at = self.sim.sink;
        self.sim.sink = (at + 64) % GRAINS_MAX;
        let mut near = (at..at + 64).map(|k| k % GRAINS_MAX);
        if let Some(k) = near.clone().find(|k| self.grains[*k].worth <= 0.) { self.lift(k); self.grains[k] = g; }
        else if g.worth > 0. { let k = near.find(|k| self.grains[*k].iron == g.iron).unwrap_or(at); self.grains[k].worth += g.worth; }
    }

    // ------------------------------------------------------------ places
    /// Whether something at this height cannot be here: a wall, a shut door, or furniture it is not above.
    #[inline]
    fn shut(&self, x: f32, y: f32, h: f32) -> bool { let i = self.floor.idx(x, y); let f = self.floor.flags[i]; !self.floor.tiles[i].open() || f & OPAQUE != 0 || f & SOLID != 0 && h < 0.8 }
    /// The nearest place to here on the way to the player that is not inside anything.
    fn within(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (self.player.x - x, self.player.y - y);
        let n = (dx.hypot(dy) * 4.).ceil().max(1.);
        (0..n as i32).map(|k| (x + dx * k as f32 / n, y + dy * k as f32 / n)).find(|p| !self.shut(p.0, p.1, 0.)).unwrap_or((self.player.x, self.player.y))
    }
    /// A body reaches into the walls it stands against; what comes off it may not. `to` is somewhere open.
    fn home(&self, x: f32, y: f32, h: f32, to: (f32, f32)) -> (f32, f32) {
        if !self.shut(x, y, h) { return (x, y); }
        (1..12).map(|k| { let u = k as f32 / 12.; (x + (to.0 - x) * u, y + (to.1 - y) * u) }).find(|p| !self.shut(p.0, p.1, h)).unwrap_or(to)
    }
    /// The shortest way off a tile with furniture on it.
    fn way_out(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (u, v) = (x - x.floor(), y - y.floor());
        [(1. - u, 1., 0.), (u, -1., 0.), (1. - v, 0., 1.), (v, 0., -1.)].into_iter().filter(|o| !self.shut(x + o.1, y + o.2, 0.)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|o| (o.1, o.2))
    }
    /// Whether the player could see this tile, asked once a step for each.
    fn seen(&mut self, x: f32, y: f32) -> bool {
        let i = self.floor.idx(x, y);
        if self.sim.view[i] == 0 { self.sim.view[i] = 1 + clear(&self.floor, self.player.x, self.player.y, x.floor() + 0.5, y.floor() + 0.5, false) as u8; }
        self.sim.view[i] == 2
    }

    // ------------------------------------------------------------ heaps
    #[inline]
    fn heap_at(&self, x: f32, y: f32) -> usize { let w = self.floor.w as usize * HEAPS; ((y * HEAPS as f32) as usize).min(self.floor.h as usize * HEAPS - 1) * w + ((x * HEAPS as f32) as usize).min(w - 1) }
    /// How high the grains lie at a point.
    pub fn heap(&self, x: f32, y: f32) -> f32 { self.sim.heaps.get(self.heap_at(x, y)).map_or(0., |n| (*n / LAYER) as f32 * GRAIN) }
    fn settle(&mut self, k: usize) { let i = self.heap_at(self.grains[k].x, self.grains[k].y); if let Some(n) = self.sim.heaps.get_mut(i) { *n = n.saturating_add(1); } }
    /// Takes a grain off its heap, if it was on one.
    fn lift(&mut self, k: usize) { if self.grains[k].mind == Mind::Lie { let i = self.heap_at(self.grains[k].x, self.grains[k].y); if let Some(n) = self.sim.heaps.get_mut(i) { *n = n.saturating_sub(1); } } }

    pub(crate) fn add_ether(&mut self, n: f32) {
        self.player.ether += n;
        self.mend();
        self.player.ether = self.player.ether.min(ETHER_MAX);
    }
    /// A full purse is a life, whether it fills with one missing or one goes missing with it full. What is over stays.
    fn mend(&mut self) {
        while self.player.ether >= ETHER_MAX - 0.01 && self.player.lives < self.player.max_lives && self.phase == Phase::Play {
            self.player.ether = (self.player.ether - ETHER_MAX).max(0.);
            self.player.lives += 1;
            self.emit(Ev::Mend, self.player.x, self.player.y, 1.);
            self.say("Enough of them to make one more of you.");
        }
    }
    /// What the purse can still take, counting what is on its way.
    fn room(&self) -> f32 { if self.phase != Phase::Play { 0. } else if self.player.lives < self.player.max_lives { f32::MAX } else { (ETHER_MAX - self.player.ether - self.sim.coming).max(0.) } }

    /// Whether lantern light is on a point: the beam goes where the player looks.
    pub(crate) fn beamed(&self, x: f32, y: f32) -> bool {
        let p = &self.player;
        let (dx, dy) = (x - p.x, y - p.y);
        p.lamp_up && p.raise > 0.8 && dx.hypot(dy) < p.sees * BEAM_REACH && angle_gap(dy.atan2(dx), p.face) < BEAM_HALF && clear(&self.floor, p.x, p.y, x, y, false)
    }

    pub(crate) fn ether_step(&mut self) {
        let want = self.floor.w as usize * self.floor.h as usize * HEAPS * HEAPS;
        if self.sim.heaps.len() != want { self.sim.heaps = vec![0; want]; }
        self.minds();
        self.join();
        self.flames();
        self.smoulder();
        self.pull();
        self.mend();
        // A dry lamp drinks.
        let p = &mut self.player;
        if p.lamp_up && p.oil < 1. && p.ether > 0. { p.oil = 1.; p.ether = (p.ether - LAMP_DRINKS * DT).max(0.); }
    }

    /// Every free grain, by itself. Thinking is dear, so each does it eight times a second and in turn.
    fn minds(&mut self) {
        let (time, px, py, face) = (self.time, self.player.x, self.player.y, self.player.face);
        self.sim.beat = self.sim.beat.wrapping_add(1);
        let beat = self.sim.beat;
        let hosts: Vec<(u32, f32, f32, f32, bool)> = self.mobs.iter().filter(|m| parts(m.kind) && !m.gone && m.mode != Mode::Dead && !m.whole()).map(|m| (m.id, m.x, m.y, m.h, m.kind == MobKind::Warden)).collect();
        // Where the wandering ones are thickest, by tile.
        let mut crowd = std::mem::take(&mut self.sim.crowd);
        crowd.clear();
        let mut spot = std::mem::take(&mut self.sim.spot);
        spot.clear();
        spot.resize(self.floor.tiles.len(), 0);
        self.sim.view.clear();
        self.sim.view.resize(self.floor.tiles.len(), 0);
        self.sim.coming = 0.;
        for g in &self.grains {
            if g.mind == Mind::Reel { self.sim.coming += g.worth; }
            if g.mind != Mind::Creep || g.host != 0 || g.iron { continue; }
            let i = self.floor.idx(g.x, g.y);
            if spot[i] == 0 { crowd.push(Crowd { x: g.x.floor() + 0.5, y: g.y.floor() + 0.5, n: 0, worth: 0., to: None }); spot[i] = crowd.len() as u16; }
            let c = &mut crowd[spot[i] as usize - 1];
            c.n += 1;
            c.worth += g.worth;
        }
        // The beam, and what the eyes take in: the cosines of their half angles.
        let (look, wide, narrow) = ((face.cos(), face.sin()), 1.05f32.cos(), BEAM_HALF.cos());
        let beam = if self.player.lamp_up && self.player.raise > 0.8 { (self.player.sees * BEAM_REACH).min(14.) } else { 0. };
        let mut pieces = std::mem::take(&mut self.sim.pieces);
        // One that was broken in the last pass has let everybody go by now.
        let turns: Vec<Part> = pieces.iter_mut().map(|p| {
            p.done |= p.broken;
            p.t += DT;
            p.broken |= p.t > 3.;
            p.v.2 -= 14. * DT;
            let was = p.at;
            p.at = p.at + p.v * DT;
            // Off its old middle, round, and onto the new one.
            let turn = turned(p.spin);
            Part { at: p.at - turn.go(was), turn }
        }).collect();
        let (mut got, mut from, mut k) = (0f32, (0f32, 0f32, 0f32, 0f32), 0);
        while k < self.grains.len() {
            let think = (beat as usize + k) % 8 == 0;
            // Most of them lie there or creep, most of the time, and that must cost next to nothing.
            if !think && matches!(self.grains[k].mind, Mind::Lie | Mind::Creep) { self.crawl(k, time); k += 1; continue; }
            let mut g = self.grains[k];
            g.t += DT;
            let (dx, dy) = (g.x - px, g.y - py);
            let d = (dx * dx + dy * dy).sqrt();
            let ahead = dx * look.0 + dy * look.1;
            // Whoever looks at them from close by has them: out of the air too, if they are long about falling.
            let ripe = match g.mind { Mind::Fly => 0.35 + 0.7 * whim(k), Mind::Lie | Mind::Creep => 0.1 + 0.4 * whim(k), _ => f32::MAX };
            if think && g.worth > 0. && g.heat <= 0.8 && g.t > ripe && d < UNRAVEL_REACH && (d < 0.8 || ahead > d * wide) && g.worth <= self.room() && self.seen(g.x, g.y) {
                self.lift(k);
                (g.mind, g.t, g.pinned, g.host) = (Mind::Reel, 0., false, (whim(k) < 0.5) as u32);
                self.sim.coming += g.worth;
                self.grains[k] = g;
                k += 1;
                continue;
            }
            let mut gone = false;
            match g.mind {
                Mind::Fly => {
                    if let Some(p) = pieces.get_mut((g.host as usize).wrapping_sub(1)) {
                        let to = put(&turns[g.host as usize - 1], V(g.x, g.y, g.h));
                        (g.vx, g.vy, g.vh) = ((to.0 - g.x) / DT, (to.1 - g.y) / DT, (to.2 - g.h) / DT);
                        if !p.broken && to.2 > GRAIN && !self.shut(to.0, to.1, to.2) {
                            (g.x, g.y, g.h) = (to.0, to.1, to.2);
                            self.grains[k] = g;
                            k += 1;
                            continue;
                        }
                        // It has touched something: from here on each is by itself.
                        p.broken = true;
                    }
                    g.host = 0;
                    g.vh -= 14. * DT;
                    let (x, y) = (g.x + g.vx * DT, g.y + g.vy * DT);
                    // What comes down on furniture slips off it.
                    let off = if self.shut(g.x, g.y, g.h) { self.way_out(g.x, g.y) } else { None };
                    if let Some(o) = off { (g.vx, g.vy) = (o.0 * 3., o.1 * 3.); g.x += g.vx * DT; g.y += g.vy * DT; }
                    else {
                        if self.shut(x, g.y, g.h) { g.vx *= -0.35; } else { g.x = x; }
                        if self.shut(g.x, y, g.h) { g.vy *= -0.35; } else { g.y = y; }
                    }
                    g.h += g.vh * DT;
                    let floor = self.heap(g.x, g.y) + GRAIN * 0.5;
                    if g.h <= floor {
                        g.h = floor;
                        if matches!(self.floor.tile(g.x, g.y), Tile::Water) { g.heat = 0.; if g.worth <= 0. { gone = true; } }
                        if g.vh < -1.8 { g.vh *= -0.22 - 0.2 * whim(k); g.vx *= 0.55; g.vy *= 0.55; }
                        else if g.vx.abs() + g.vy.abs() > 0.5 { g.vh = 0.; g.vx *= 0.8; g.vy *= 0.8; }
                        else {
                            // Down the side of the heap, if it is steep here.
                            let here = self.sim.heaps[self.heap_at(g.x, g.y)];
                            let e = 1. / HEAPS as f32;
                            let low = [(e, 0.), (-e, 0.), (0., e), (0., -e)].into_iter().filter(|o| !self.shut(g.x + o.0, g.y + o.1, 0.)).map(|o| (self.sim.heaps[self.heap_at(g.x + o.0, g.y + o.1)], o)).min_by_key(|a| a.0);
                            match low { Some((n, o)) if here > n + LAYER * 2 => { g.x += o.0; g.y += o.1; } _ => { (g.mind, g.t, g.vx, g.vy, g.vh) = (Mind::Lie, 0., 0., 0., 0.); } }
                        }
                    }
                }
                Mind::Lie | Mind::Creep => {
                    g.pinned = g.worth > 0. && d < beam && ahead > d * narrow && self.seen(g.x, g.y);
                    // Alight, it lasts about a second more.
                    if g.heat > 0.8 { g.heat += 8. * DT * (0.6 + 0.6 * whim(k)); if g.heat > 1.6 { self.lift(k); gone = true; } }
                    else if g.worth <= 0. { if g.t > DUST_LASTS * (0.6 + 0.8 * whim(k)) { self.lift(k); gone = true; } }
                    else if g.mind == Mind::Lie { if g.t > STIR_AFTER + 3. * whim(k) && !g.pinned { self.lift(k); (g.mind, g.t) = (Mind::Creep, 0.); } }
                    else {
                        // Back to what it was cut from; else to anything with a gap; else to the others.
                        let near = |h: &(u32, f32, f32, f32, bool)| (h.1 - g.x).hypot(h.2 - g.y);
                        let host = hosts.iter().filter(|h| h.4 == g.iron && (g.iron || near(h) < CREEP_SEES)).min_by(|a, b| near(a).total_cmp(&near(b)));
                        let to = host.map(|h| (h.1, h.2)).or_else(|| {
                            let c = (spot[self.floor.idx(g.x, g.y)] as usize).checked_sub(1).filter(|_| !g.iron)?;
                            Some(match crowd[c].to { Some(to) => to, None => { let to = self.best(&crowd, c); crowd[c].to = Some(to); to } })
                        });
                        g.host = host.map_or(0, |h| h.0 + 1);
                        (g.vx, g.vy) = (0., 0.);
                        if let (Some((x, y)), false) = (to, g.pinned) {
                            let (dx, dy) = (x - g.x, y - g.y);
                            let n = dx.hypot(dy).max(0.05);
                            let v = CREEP * if g.iron { 2.2 } else { 1. } * (0.6 + 0.8 * whim(k)) * (n * 3.).min(1.);
                            // They go in files, not in a line: each leans aside, now one way, now the other.
                            let lean = (time * 3. + g.x * 2. + g.y * 1.3).sin() * 0.7;
                            (g.vx, g.vy) = ((dx - dy * lean) / n * v, (dy + dx * lean) / n * v);
                        }
                    }
                },
                Mind::Reel => {
                    // Not straight: it swings wide and tightens, as water does.
                    let (dx, dy, dh) = (px - g.x, py - g.y, EYE_H - 0.3 - g.h);
                    let d = (dx * dx + dy * dy + dh * dh).sqrt().max(0.05);
                    let v = 1.5 + g.t * 14.;
                    let bend = (0.9 - g.t * 1.5).max(0.) * if g.host == 1 { 1. } else { -1. };
                    g.x += (dx - dy * bend) / d * v * DT;
                    g.y += (dy + dx * bend) / d * v * DT;
                    g.h += dh / d * v * DT + (0.6 - g.t).max(0.) * 1.2 * DT;
                    if d < 0.55 || g.t > 1.2 {
                        got += g.worth;
                        from = (from.0 + g.x, from.1 + g.y, from.2 + g.h, from.3 + 1.);
                        self.fly_to_glass(&g, 0.);
                        gone = true;
                    }
                }
            }
            if gone { self.grains.swap_remove(k); } else {
                let lies = g.mind == Mind::Lie && self.grains[k].mind != Mind::Lie;
                self.grains[k] = g;
                if lies { self.settle(k); }
                k += 1;
            }
        }
        (self.sim.crowd, self.sim.spot) = (crowd, spot);
        if pieces.iter().all(|p| p.done) { pieces.clear(); }
        self.sim.pieces = pieces;
        if got > 0. {
            self.add_ether(got);
            let n = from.3.max(1.);
            self.events.push(Event { kind: Ev::Unravel, x: from.0 / n, y: from.1 / n, h: from.2 / n, n: got, cells: from.3 as u64, mob: None });
        }
    }

    /// A grain that is not thinking: older, and a little further on if it was going anywhere.
    #[inline]
    fn crawl(&mut self, k: usize, time: f32) {
        let Grain { x, y, vx, vy, mind, pinned, .. } = self.grains[k];
        self.grains[k].t += DT;
        if mind != Mind::Creep || pinned || vx == 0. && vy == 0. { return; }
        // Under doors, but not under furniture.
        let open = |x: f32, y: f32| { let i = self.floor.idx(x, y); self.floor.tiles[i].open() && self.floor.flags[i] & SOLID == 0 };
        let (mut to, tile) = ((x + vx * DT, y + vy * DT), |a: f32, b: f32| a as i32 != b as i32);
        if tile(to.0, x) && !open(to.0, y) { to.0 = x; }
        if tile(to.1, y) && !open(to.0, to.1) { to.1 = y; }
        // Up and down as it goes, each in its own time: there and back in a third of a second.
        let hop = (time * 2.9 + k as f32 * 0.318).fract() - 0.5;
        let h = self.heap(to.0, to.1) + GRAIN * 0.5 + 0.03 * (1. - 4. * hop * hop);
        let g = &mut self.grains[k];
        (g.x, g.y, g.h) = (to.0, to.1, h);
    }

    /// Where those on one tile are drawn: the most, the nearest, that they could walk to.
    fn best(&self, crowd: &[Crowd], from: usize) -> (f32, f32) {
        let me = &crowd[from];
        let mut best = (me.n as f32, (me.x, me.y));
        for c in crowd {
            let d = (c.x - me.x).hypot(c.y - me.y);
            let pull = c.n as f32 / (1. + d);
            if pull > best.0 && d < CREEP_SEES && clear(&self.floor, me.x, me.y, c.x, c.y, false) { best = (pull, (c.x, c.y)); }
        }
        best.1
    }

    /// One grain crosses between the world and the glass: `to` 0 the purse, 1 the gems, 2 out of the purse to here.
    fn fly_to_glass(&mut self, g: &Grain, to: f32) { self.events.push(Event { kind: Ev::Grain, x: g.x, y: g.y, h: g.h, n: to, cells: u32::from_be_bytes([0, g.rgb[0], g.rgb[1], g.rgb[2]]) as u64, mob: None }); }
    /// A thing taken goes through the glass as what it was made of.
    pub(crate) fn taken(&mut self, f: Figure, x: f32, y: f32) {
        let p = plan(f);
        let step = (p.slots.len() / 48).max(1);
        for s in p.slots.iter().step_by(step) { let g = Event { kind: Ev::Grain, x: x + s.at.0, y: y + s.at.1, h: 0.4 + s.at.2, n: 1., cells: u32::from_be_bytes([0, s.rgb[0], s.rgb[1], s.rgb[2]]) as u64, mob: None }; self.events.push(g); }
    }

    /// Grains that have reached a body find a place on it. Enough of them with nobody to go to make one.
    fn join(&mut self) {
        let mut mobs = std::mem::take(&mut self.mobs);
        // So many find a place in a step; the others wait at its feet.
        let (mut k, mut turns) = (0, JOIN_AT_ONCE);
        while k < self.grains.len() && turns > 0 {
            let g = self.grains[k];
            if g.mind != Mind::Creep || g.host == 0 || g.pinned { k += 1; continue; }
            let Some(m) = mobs.iter_mut().find(|m| m.id + 1 == g.host && (m.x - g.x).hypot(m.y - g.y) < 0.55 && m.h < 1.2 && !m.gone && m.mode != Mode::Dead && !m.whole() && !m.burning()) else { k += 1; continue };
            turns -= 1;
            let p = plan(figure(m.kind));
            let n = p.slots.len();
            // A gap beside something it can hold on to, and the heart before the rest. It looks at so many places a step: on
            // a body that is nearly whole it may take a few.
            let start = self.rng().int(0, n as i32 - 1) as usize;
            let gap = (0..n.min(512)).map(|i| (start + i * 7919) % n).filter(|i| !m.body.skin[*i].held).take(24).max_by_key(|i| if p.slots[*i].zone == Zone::Heart { 4 } else { 0 } + p.near[*i].iter().filter(|j| (**j as usize) < n && m.body.skin[**j as usize].held).count());
            let Some(i) = gap else { k += 1; continue };
            m.body.take(p, i, &g);
            m.body.knit += 1;
            m.hp = m.hp.max((m.max_hp as f32 * m.mass()).floor() as i32);
            if m.body.knit >= KNITS || m.whole() { let n = std::mem::take(&mut m.body.knit); self.events.push(Event { kind: Ev::Knit, x: m.x, y: m.y, h: m.h + 0.9, n: m.id as f32, cells: n as u64, mob: Some(m.kind) }); }
            self.grains.swap_remove(k);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;

        if self.mobs.iter().filter(|m| m.kind == MobKind::Husk && m.mode != Mode::Dead).count() >= HUSKS_MAX { return; }
        let Some((x, y)) = self.sim.crowd.iter().find(|c| c.worth >= HUSK_WORTH).map(|c| (c.x, c.y)) else { return };
        self.sim.crowd.clear();
        let (px, py) = (self.player.x, self.player.y);
        let m = self.spawn(MobKind::Husk, x, y);
        // It starts as a blueprint with nobody in it. They climb in.
        m.body = Body::of(MobKind::Husk, false, 0);
        m.hp = 1;
        m.face = (py - y).atan2(px - x);
        m.set(Mode::Rise);
        self.events.push(Event { kind: Ev::HuskRise, x, y, h: 0.8, n: 0., cells: 0, mob: Some(MobKind::Husk) });
        self.noise(x, y, noise::HIT, false);
        if !self.sim.told_husk { self.sim.told_husk = true; self.say("You left the pieces. They have found each other."); }
    }

    // ------------------------------------------------------------ fire
    /// Sets a tile alight, if there is anything there to burn or `fuel` of its own.
    pub(crate) fn ignite(&mut self, x: f32, y: f32, fuel: f32) -> bool {
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        if tx < 0 || ty < 0 || tx >= self.floor.w || ty >= self.floor.h || !self.floor.tile(x, y).open() || self.floor.tile(x, y) == Tile::Water || self.fires.iter().any(|f| (f.x, f.y) == (tx, ty)) || self.fires.len() >= FIRES_MAX { return false; }
        let wood = self.floor.things.iter().any(|t| !t.gone && flammable(t.kind) && t.x.floor() as i32 == tx && t.y.floor() as i32 == ty);
        let fuel = fuel.max(if wood { WOOD_BURNS } else { 0. });
        if fuel <= 0. { return false; }
        self.fires.push(Fire { x: tx, y: ty, heat: 0.15, fuel });
        self.emit(Ev::Ignite, tx as f32 + 0.5, ty as f32 + 0.5, fuel);
        self.noise(tx as f32 + 0.5, ty as f32 + 0.5, 8., true);
        true
    }

    /// A flame is knocked off its perch and lands where it is sent.
    pub(crate) fn spill(&mut self, i: usize, angle: f32) {
        let t = &mut self.floor.things[i];
        let (x, y) = match t.kind {
            ThingKind::Torch => { t.gone = true; let o = t.out(); (t.x + o.0 * 0.6, t.y + o.1 * 0.6) }
            _ => { t.on = false; (t.x + angle.cos(), t.y + angle.sin()) }
        };
        self.emit(Ev::Smash, x, y, 1.);
        if !self.ignite(x, y, SPILL_BURNS) { let (x, y) = (self.floor.things[i].x, self.floor.things[i].y); self.ignite(x, y, SPILL_BURNS); }
    }

    fn flames(&mut self) {
        let time = self.time;
        let spread = (time * 4.) as i32 != ((time - DT) * 4.) as i32;
        let mut fires = std::mem::take(&mut self.fires);
        let mut next = vec![];
        for f in &mut fires {
            f.fuel -= DT;
            f.heat = if f.fuel > 1. { (f.heat + DT * 0.9).min(1.) } else { f.fuel.max(0.) };
            if spread && f.heat > 0.6 { for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] { if self.rng().chance(0.1) { next.push((f.x + dx, f.y + dy)); } } }
        }
        // What burnt is gone, and so is what was in it.
        fires.retain(|f| {
            if f.fuel > 0. { return true; }
            for i in 0..self.floor.things.len() {
                let t = &self.floor.things[i];
                if t.gone || !flammable(t.kind) || t.x.floor() as i32 != f.x || t.y.floor() as i32 != f.y { continue; }
                let (x, y, kind) = (t.x, t.y, t.kind);
                self.floor.things[i].gone = true;
                self.unblock(x, y);
                self.emit(Ev::Consumed, x, y, kind as usize as f32);
            }
            false
        });
        fires.append(&mut self.fires);
        self.fires = fires;
        for (x, y) in next { self.ignite(x as f32 + 0.5, y as f32 + 0.5, 0.); }

        if self.hot(self.player.x, self.player.y) { let (x, y) = (self.player.x, self.player.y); self.hurt("a fire you may well have started", x, y); }
        if self.fires.is_empty() { return; }
        // Loose grains on a hot tile take the heat, each as its stuff does.
        let beat = self.sim.beat as usize;
        let (a, b) = self.fires.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), f| ((a.0.min(f.x as f32), a.1.min(f.y as f32)), (b.0.max(f.x as f32 + 1.), b.1.max(f.y as f32 + 1.))));
        for k in (beat % 4..self.grains.len()).step_by(4) {
            let g = self.grains[k];
            if g.h > 0.6 || g.x < a.0 || g.x > b.0 || g.y < a.1 || g.y > b.1 || g.mind == Mind::Reel || g.heat > 0.8 || !self.hot(g.x, g.y) { continue; }
            self.grains[k].heat += tinder(g.stuff) * 4. * DT * 2.;
        }
    }
    fn hot(&self, x: f32, y: f32) -> bool { let t = (x.floor() as i32, y.floor() as i32); self.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == t) }

    /// Puts fire to a creature at a height, or all over its feet.
    pub(crate) fn kindle(&mut self, m: &mut Mob, h: f32) {
        if !parts(m.kind) || m.kind == MobKind::Warden || m.mode == Mode::Dead { return; }
        if m.body.skin.is_empty() { m.body = Body::of(m.kind, true, m.body.rev); }
        let p = plan(figure(m.kind));
        let mut pose = std::mem::take(&mut self.sim.pose);
        m.stand(1., &mut pose, &mut self.sim.spare);
        let mut lit = 0;
        for (i, s) in p.slots.iter().enumerate() {
            let k = m.body.skin[i];
            if lit >= 40 || !k.held || k.heat > 200 || tinder(k.stuff) == 0. { continue; }
            let q = &pose[s.part as usize];
            if (q.put(s.at).2 - m.h - h).abs() < 0.12 { m.body.light(i); lit += 1; }
        }
        self.sim.pose = pose;
    }

    /// Bodies that are alight: it goes from grain to grain, and what has burnt is not theirs any more.
    fn smoulder(&mut self) {
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && parts(m.kind)) {
            let wet = matches!(self.floor.tile(m.x, m.y), Tile::Water) && m.h < 0.4;
            if !wet && m.h < 0.8 && m.body.hot < 40 && self.hot(m.x, m.y) { self.kindle(m, 0.1); }
            if m.body.hot == 0 { continue; }
            if wet { m.body.douse(); continue; }
            if m.mode == Mode::Sleep { m.set(Mode::Rise); }
            if (self.sim.beat.wrapping_add(m.id)) % 6 != 0 { continue; }
            // It carries the fire to whatever it blunders into.
            let (x, y) = (m.x, m.y);
            self.ignite(x, y, 0.);
            let p = plan(figure(m.kind));
            let mut pose = std::mem::take(&mut self.sim.pose);
            m.stand(1., &mut pose, &mut self.sim.spare);
            for i in 0..p.slots.len() {
                let s = m.body.skin[i];
                if !s.held || s.heat <= 200 { continue; }
                for n in p.near[i] {
                    let cold = |n: u16| m.body.skin.get(n as usize).filter(|o| o.held && o.heat <= 200).map(|o| tinder(o.stuff));
                    // Iron does not burn, but it does not keep the fire from what is on the other side of it.
                    let n = match cold(n) { Some(t) if t == 0. => p.near[n as usize][self.sim.beat as usize / 6 % 6], _ => n };
                    let Some(t) = cold(n) else { continue };
                    if self.rng().chance(t * CATCHES) { m.body.light(n as usize); }
                }
                if self.rng().chance(BURNS_OUT) {
                    m.body.drop(p.slots[i].zone, i);
                }
            }
            // What it was holding up comes down.
            let within = self.within(m.x, m.y);
            if self.sim.beat.wrapping_add(m.id) % 24 == 0 { let mut c = std::mem::take(&mut self.sim.cut); m.body.loose(lean(m.kind), &mut c.flood, &mut c.fell); for i in c.fell.iter().map(|i| *i as usize) {
                let (s, at) = (m.body.drop(p.slots[i].zone, i), pose[p.slots[i].part as usize].put(p.slots[i].at));
                let (x, y) = self.home(at.0, at.1, at.2, within);
                self.free(Grain { x, y, h: at.2, vx: 0.4 * whim(i) - 0.2, vy: 0.4 * whim(i + 9) - 0.2, vh: 0., rgb: s.rgb, stuff: s.stuff, mind: Mind::Fly, pinned: false, iron: false, heat: s.heat as f32 / 255., t: 0., worth: s.worth, host: 0 });
            } self.sim.cut = c; }
            if !m.stands_up() { m.hp = 0; }
            self.sim.pose = pose;
            m.hp = m.hp.min((m.max_hp as f32 * (m.mass() - ENOUGH) / (1. - ENOUGH)).ceil() as i32);
            if m.hp <= 0 {
                let at = (m.x, m.y, m.h + 0.8);
                self.events.push(Event { kind: Ev::Consumed, x: at.0, y: at.1, h: at.2, n: -1., cells: m.body.left as u64, mob: Some(m.kind) });
                self.die(m);
            }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }

    // ------------------------------------------------------------ the Warden and the purse
    /// Close enough, it takes the substance back out of you, through the glass, and wears it.
    fn pull(&mut self) {
        let Some(k) = self.mobs.iter().position(|m| m.kind == MobKind::Warden && !m.gone) else { return };
        let m = &self.mobs[k];
        let (x, y, d, mode) = (m.x, m.y, (m.x - self.player.x).hypot(m.y - self.player.y), m.mode);
        if matches!(mode, Mode::Chase | Mode::Windup | Mode::Attack) && d < PULL_REACH && self.player.ether > 0. {
            let n = (PULLS * DT).min(self.player.ether);
            self.player.ether -= n;
            self.sim.stolen += n;
            self.sim.pulled += n;
            let g = Grain { x, y, h: 1.4, vx: 0., vy: 0., vh: 0., rgb: [120, 240, 220], stuff: Stuff::Ether, mind: Mind::Lie, pinned: false, iron: true, heat: 0., t: 0., worth: 0., host: 0 };
            self.fly_to_glass(&g, 2.);
            let p = plan(Figure::Warden);
            let at = self.rng().int(0, p.slots.len() as i32 - 1) as usize;
            let b = &mut self.mobs[k].body;
            if !b.skin.is_empty() { for i in 0..12 { b.take(p, (at + i) % p.slots.len(), &g); } }
            if self.sim.pulled >= 1.5 { let n = std::mem::take(&mut self.sim.pulled); self.emit(Ev::Pull, x, y, n); }
        } else if matches!(mode, Mode::Stagger | Mode::Flee | Mode::Dead) && self.sim.stolen > 0. {
            // As much as there is room for; the rest when there is.
            let n = self.sim.stolen.min(self.room());
            if n <= 0. { return; }
            self.sim.stolen -= n;
            self.sim.pulled = 0.;
            self.events.push(Event { kind: Ev::Unravel, x, y, h: 1.6, n, cells: 0, mob: Some(MobKind::Warden) });
            self.add_ether(n);
        }
    }

    /// The Warden stands up whole somewhere else, and what is left of it here goes too.
    pub(crate) fn warden_whole(&mut self, m: &mut Mob) {
        m.body = Body { rev: m.body.rev, ..Default::default() };
        let mut k = 0;
        while k < self.grains.len() { if self.grains[k].iron { self.lift(k); self.grains.swap_remove(k); } else { k += 1; } }
    }

    /// Whether the books agree with what is there: for tests, on any step. What it finds wrong, in words.
    pub fn audit(&self) -> Result<(), String> {
        for m in self.mobs.iter().filter(|m| !m.body.skin.is_empty()) {
            let (b, p) = (&m.body, plan(figure(m.kind)));
            let mut zones = [0; 8];
            for (s, k) in b.skin.iter().zip(&p.slots) { zones[k.zone as usize] += s.held as u32; }
            let (left, hot) = (b.skin.iter().filter(|s| s.held).count() as u32, b.skin.iter().filter(|s| s.held && s.heat > 200).count() as u32);
            if (zones, left, hot) != (b.zones, b.left, b.hot) { return Err(format!("{:?} {}: holds {left} ({hot} hot) in {zones:?}, says {} ({}) in {:?}", m.kind, m.id, b.left, b.hot, b.zones)); }
            if m.mode == Mode::Dead && left > 0 { return Err(format!("{:?} {} is dead and holds {left}", m.kind, m.id)); }
        }
        let mut heaps = vec![0u32; self.sim.heaps.len()];
        for (k, g) in self.grains.iter().enumerate() {
            if ![g.x, g.y, g.h, g.vx, g.vy, g.vh, g.heat, g.t, g.worth].iter().all(|v| v.is_finite()) { return Err(format!("grain {k}: {g:?}")); }
            if matches!(g.mind, Mind::Fly | Mind::Lie | Mind::Creep) && !self.floor.tile(g.x, g.y).open() { return Err(format!("grain {k} is in a wall: {g:?}")); }
            if g.mind == Mind::Lie { if let Some(n) = heaps.get_mut(self.heap_at(g.x, g.y)) { *n += 1; } }
        }
        if let Some(i) = (0..heaps.len()).find(|i| heaps[*i] != self.sim.heaps[*i] as u32) { return Err(format!("heap {i}: {} lie there, {} counted", heaps[i], self.sim.heaps[i])); }
        if !self.player.ether.is_finite() || !(0. ..=ETHER_MAX).contains(&self.player.ether) { return Err(format!("a purse of {}", self.player.ether)); }
        Ok(())
    }

    /// Everything loose, for tests and for the curious: how many, and what they come to.
    pub fn loose(&self) -> (usize, f32) { self.grains.iter().filter(|g| g.worth > 0.).fold((0, 0.), |a, g| (a.0 + 1, a.1 + g.worth)) }
}

/// What a creature's grains come to.
pub fn weight(m: &Mob) -> f32 { if m.body.skin.is_empty() { worth(m.kind) } else { m.body.skin.iter().filter(|s| s.held).map(|s| s.worth).sum() } }
