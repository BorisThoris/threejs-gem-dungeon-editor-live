//! How a body goes down: bones that hang together, each as heavy as the grains that are left of it.
//!
//! It starts from where its parts are, whatever it was doing, and with the speed it had. The blow pushes the bone it met, at the
//! place it met it, and the rest is dragged along by its joints. Nothing holds it up any more, so its knees give; every bone
//! meets the ground that is under it, a step, a heap or somebody who lies there already. It lies as it came to lie.
//!
//! Which parts are one bone and how far a joint turns is `gem_matter::bones`. The sum is the same for twelve of them as for one,
//! and it is over when they lie still.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, parts};
use crate::lost::Lost;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, falls::{BEARS_UP, SET_DOWN}};
use crate::tuning::tumble::*;
use crate::wall_pose::Room;
use crate::whole::HIGH;
use gem_matter::bones::{Bone, Frame, angle, between, corners, frame, square, within};
use gem_matter::{Can, Figure, GRAIN, Part, R, V, Zone, plan, v};

/// One bone on its way down: its middle and how it is turned, and how both change.
#[derive(Clone, Copy, Debug)]
pub struct Limb { pub at: V, pub turn: R, pub v: V, pub spin: V, /// In grains of stone. Nothing is left of one that weighs nothing.
    pub mass: f32, /// How hard it is to turn, for its weight: tiles squared.
    pub round: f32, /// What it hangs on, and where the joint is in that one and in this.
    pub on: Option<u8>, pub there: V, pub here: V, /// Where the part is that says how it is turned.
    pub lead: V, /// How far its joint turns: further than it was made to, if it was bent further when this began.
    pub most: f32, pub least: f32 }
crate::pack::pack!(Limb { at, turn, v, spin, mass, round, on, there, here, lead, most, least });
/// All of them, the corners of each one after the other as it has them itself and where those of each end, and for how long
/// they have hardly moved. Of the living: how much of their strength they have, 1 all of it and more to get them where they were
/// going, and how much of it is left in the legs and what they carry; how long it is until any comes back, and how fast it does.
#[derive(Clone, Debug, Default)]
pub struct Limp { pub limbs: Vec<Limb>, pub hull: Vec<V>, pub ends: Vec<u32>, pub still: f32, pub firm: f32, pub holds: f32, pub dazed: f32, pub rises: f32, /// For how long the blow that felled it still sticks in it.
    pub waits: f32, /// Which way it tips over for as long as it is not down.
    pub tips: (f32, f32), /// The bone that was struck, which shows it.
    pub met: u8, /// The side by which whoever is caught goes round, since the other led nowhere: 1 is the left, -1 the right, and 0 whichever is nearer.
    pub round: f32, /// How the parts of each slim bone were last seen turned from their pose, as an axis with the radians for its length. Nothing if they were not.
    pub seen: Vec<V> }
crate::pack::pack!(Limp { limbs, hull, ends, still, firm, holds, dazed, rises, waits, tips, met } rounds { round, seen });
/// Where whoever is alive wants its bones: how each is and is turned, how fast all of that goes along, and where its middle is.
pub struct Pull { to: Vec<(V, R)>, going: V }

/// The floor accepted this grain under a planted hand during this step.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PalmLoad { pub figure: Figure, pub slot: usize, pub at: V, pub floor: f32, pub radius: f32 }

struct PalmProbe { bone: usize, site: V, load: PalmLoad, held: Option<PalmLoad> }

impl PalmProbe {
    fn slot(m: &Mob, arm: Zone, pose: &[Part]) -> Option<usize> {
        let p = plan(m.figure());
        let ground = |i: usize| { let s = &p.slots[i]; pose[s.part as usize].put(s.at).2 - p.grain * s.big * 0.5 };
        crate::stance::palms(m.figure(), arm).iter().copied().filter(|&i| m.body.skin.get(i).is_none_or(|s| s.held))
            .min_by(|&a, &b| ground(a).against(&ground(b)))
    }

    fn of(m: &Mob, arm: Zone, pose: &[Part], pull: &Pull) -> Option<Self> {
        let f = m.figure();
        let slot = Self::slot(m, arm, pose)?;
        let p = plan(f);
        let s = &p.slots[slot];
        let part = pose[s.part as usize];
        let bone = frame(f).of[s.part as usize] as usize;
        let (at, turn) = pull.to[bone];
        let site = turn.back(part.put(s.at) - at);
        let radius = p.grain * s.big * 0.5 * crate::wall_pose::breadth(&part);
        Some(Self { bone, site, load: PalmLoad { figure: f, slot, floor: 0., at: V::default(), radius }, held: None })
    }

    /// The planted palm pushes only when it moves into the floor, without borrowing a lateral wall's normal.
    fn bears(&mut self, l: &mut Limb, was: Limb, ground: &impl Fn(f32, f32) -> f32, h: f32) {
        if l.mass <= 0. { return; }
        let (p, before) = (l.put(self.site), was.put(self.site));
        let floor = ground(p.0, p.1);
        let deep = floor - (p.2 - self.load.radius);
        let going = before.2 - p.2;
        if deep <= 0. || going <= 1e-6 { return; }
        let n = V(0., 0., 1.);
        let arm = p - l.at;
        let press = deep.smaller(going + EASES * h) / l.gives(arm, n);
        l.shift(arm, n * press);
        let p = l.put(self.site);
        let along = V(p.0 - before.0, p.1 - before.1, 0.);
        let far = along.len();
        if far > 1e-6 {
            let n = -along * (1. / far);
            let arm = p - l.at;
            l.shift(arm, n * (far / l.gives(arm, n)).smaller(press * GRIPS));
        }
        self.held = Some(PalmLoad { at: l.put(self.site), floor, ..self.load });
    }
}

/// Contact volumes over clusters of surviving grains, in the bones they go with.
struct WallProbes { by: Vec<Vec<(V, f32)>> }

impl WallProbes {
    fn of(f: Figure, body: &Body, parts: &[Part], bones: impl IntoIterator<Item = (V, R)>) -> Self {
        let b = frame(f);
        let bones: Vec<_> = bones.into_iter().collect();
        let mut by = vec![vec![]; b.bones.len()];
        for ((&part, &k), cells) in parts.iter().zip(&b.of).zip(crate::wall_pose::clusters(f)) {
            if cells.is_empty() { continue; }
            let scale = crate::wall_pose::breadth(&part);
            let (at, turn) = bones[k as usize];
            by[k as usize].extend(cells.iter().filter_map(|cell| {
                let (p, r) = cell.held(f, body)?;
                Some((turn.back(part.put(p) - at), r * scale))
            }));
        }
        Self { by }
    }

    /// The parts of the room that any probe of this bone can meet between the two places.
    fn beside<'a>(&self, k: usize, room: &Room<'a>, base: V, from: Limb, to: Limb) -> Option<Vec<crate::wall_pose::Placed<'a>>> {
        let (mut low, mut high) = (V(f32::MAX, f32::MAX, f32::MAX), V(f32::MIN, f32::MIN, f32::MIN));
        for &(q, r) in &self.by[k] {
            let at = to.put(q);
            let r = r + (at - from.put(q)).len();
            let at = at + base;
            low = V(low.0.smaller(at.0 - r), low.1.smaller(at.1 - r), low.2.smaller(at.2 - r));
            high = V(high.0.larger(at.0 + r), high.1.larger(at.1 + r), high.2.larger(at.2 + r));
        }
        if low.0 > high.0 { return None; }
        room.beside(low, high)
    }

    fn near<'a>(&'a self, k: usize, room: &'a Room<'_>, base: V, from: Limb, to: Limb) -> impl Iterator<Item = (V, f32)> + 'a {
        self.by[k].iter().copied().filter(move |&(q, r)| {
            let at = to.put(q);
            room.near_obstacle(at + base, r + (at - from.put(q)).len())
        })
    }
}

/// A turn by so many radians about each axis at once.
fn by(w: V) -> R {
    let a = w.len();
    if a < 1e-7 { return R::ID; }
    let (n, (s, c)) = (w * (1. / a), a.sine_cosine());
    let of = |p: V| p * c + n.cross(p) * s + n * (n.dot(p) * (1. - c));
    R(of(v(1., 0., 0.)), of(v(0., 1., 0.)), of(v(0., 0., 1.)))
}
/// How far a bone is bent from the middle of its ways against the one it hangs on, or from that one if both are slim, and about
/// which axis.
pub(crate) fn bend(b: &Bone, on: &Bone, from: R, to: R) -> (f32, V) {
    match (b.runs, on.runs) {
        (Some(r), Some(q)) => between(from.go(q), to.go(r)),
        (Some(r), None) => between(from.go(b.points), to.go(r)),
        _ => { let mid = from.then(b.mid); let (far, n) = angle(within(mid, to)); (far, mid.go(n)) }
    }
}
pub(crate) fn limits(b: &Bone, on: &Bone, from: R, to: R) -> (f32, f32) {
    let a = bend(b, on, from, to).0;
    (b.least.smaller(a), b.most.larger(a))
}
/// `at`, or as far towards it from where it `began` as a bone goes in a whole step.
fn reached(at: V, began: V) -> V { let way = at - began; if way.len() > FASTEST * DT { began + way * (FASTEST * DT / way.len()) } else { at } }
fn back(r: R) -> R { R(v(r.0.0, r.1.0, r.2.0), v(r.0.1, r.1.1, r.2.1), v(r.0.2, r.1.2, r.2.2)) }

impl Limb {
    fn put(&self, p: V) -> V { self.at + self.turn.go(p) }
    /// How readily that place of it gives way along `n`.
    fn gives(&self, arm: V, n: V) -> f32 { let c = arm.cross(n); (1. + c.dot(c) / self.round) / self.mass }
    /// Moved by so much push at that place.
    fn shift(&mut self, arm: V, push: V) {
        self.at = self.at + push * (1. / self.mass);
        self.turn = by(arm.cross(push) * (1. / (self.mass * self.round))).then(self.turn);
    }

    /// A point's velocity includes the bone's absolute motion and its spin about the centre.
    pub(crate) fn speed_at(&self, arm: V) -> V { self.v + self.spin.cross(arm) }

    /// Cancel only the point velocity going into the other surface.
    fn stops_at(&mut self, arm: V, into: V, flow: f32) {
        let closing = self.speed_at(arm).dot(into) - flow;
        if closing > 0. {
            let impulse = -into * (closing / self.gives(arm, into));
            self.v = self.v + impulse * (1. / self.mass);
            self.spin = self.spin + arm.cross(impulse) * (1. / (self.mass * self.round));
        }
    }
}

impl Limp {
    /// The bones of what is left of a body, where its parts are now. None if nothing is.
    pub fn of(f: Figure, body: &Body, parts: &[Part], going: V) -> Option<Limp> {
        let (p, b) = (plan(f), frame(f));
        let mut sum = vec![(V::default(), 0f32); b.bones.len()];
        let held = || p.slots.iter().enumerate().filter_map(|(i, s)| {
            let stuff = match body.skin.get(i) { Some(g) if g.held => g.stuff, None if body.skin.is_empty() => s.stuff, _ => return None };
            Some((b.of[s.part as usize] as usize, parts[s.part as usize].put(s.at), stuff.weighs()))
        });
        for (k, at, w) in held() { sum[k] = (sum[k].0 + at * w, sum[k].1 + w); }
        let mid: Vec<V> = sum.iter().map(|s| s.0 * (1. / s.1.larger(1e-6))).collect();
        let mut round = vec![0f32; mid.len()];
        for (k, at, w) in held() { let d = at - mid[k]; round[k] += d.dot(d) * w; }
        let turns: Vec<R> = b.bones.iter().map(|o| square(parts[o.lead as usize].turn)).collect();
        let mut limbs: Vec<Limb> = vec![];
        for (k, o) in b.bones.iter().enumerate() {
            let bent = o.on.map_or(0., |j| bend(o, &b.bones[j], turns[j], turns[k]).0);
            // What it hung on may be gone: then on what that hung on.
            let mut on = o.on;
            while let Some(j) = on && sum[j].1 <= 0. { on = b.bones[j].on; }
            let (mut there, mut here) = (V::default(), V::default());
            if let Some(j) = on && !o.joint.is_empty() {
                let put = |i: u16| { let s = &p.slots[i as usize]; parts[s.part as usize].put(s.at) };
                let at = o.joint.iter().fold(V::default(), |a, (x, y)| a + put(*x) + put(*y)) * (0.5 / o.joint.len() as f32);
                (there, here) = (turns[j].back(at - mid[j]), turns[k].back(at - mid[k]));
            }
            limbs.push(Limb { at: mid[k], turn: turns[k], v: going, spin: V::default(), mass: sum[k].1, round: (round[k] / sum[k].1.larger(1e-6) * 0.67).larger(LEAST_ROUND), on: on.map(|j| j as u8), there, here, lead: turns[k].back(parts[o.lead as usize].at - mid[k]), most: o.most.larger(bent), least: o.least.smaller(bent) });
        }
        let mut of: Vec<Vec<V>> = vec![vec![]; limbs.len()];
        for (k, at, _) in held() { of[k].push(limbs[k].turn.back(at - limbs[k].at)); }
        let (mut hull, mut ends) = (vec![], vec![]);
        for q in &of { corners(q, &mut hull); ends.push(hull.len() as u32); }
        limbs.iter().any(|l| l.mass > 0.).then_some(Limp { limbs, hull, ends, ..Limp::default() })
    }
    /// Whether that can be: one for every bone, each on one before it, and nothing so large or so light that a step has no number for it.
    /// What falls upwards may leave a bone with no weight, or less.
    pub(crate) fn sane(&self, f: Figure) -> bool {
        let small = |v: &V| v.0.abs().larger(v.1.abs()).larger(v.2.abs()) < HIGH;
        self.limbs.len() == frame(f).bones.len() && self.ends.len() == self.limbs.len() && self.ends.is_sorted() && self.ends.last().is_none_or(|n| *n as usize == self.hull.len()) && self.hull.iter().all(small)
            && [self.still, self.firm, self.holds, self.dazed, self.rises, self.waits, self.tips.0, self.tips.1].iter().all(|n| n.abs() < HIGH) && [-1., 0., 1.].contains(&self.round) && (self.seen.is_empty() || self.seen.len() == self.limbs.len()) && self.seen.iter().all(small)
            && self.limbs.iter().enumerate().all(|(k, l)| l.on.is_none_or(|j| (j as usize) < k) && l.mass.abs() < 1e7 && (l.mass <= 0. || l.mass > 1e-6) && l.round >= LEAST_ROUND && l.round < HIGH && l.most.abs().larger(l.least.abs()) < 100.
                && [l.at, l.v, l.spin, l.there, l.here, l.lead].iter().all(small) && [l.turn.0, l.turn.1, l.turn.2].iter().all(|c| (c.len() - 1.).abs() < 0.1))
    }
    /// The side to step to round what caught the body, with the feet so far to the left of it already and `near` the nearer way.
    /// Whoever is as far to one side as feet go, and is caught all the same, takes the other from there on.
    fn goes_round(&mut self, strays: f32, near: f32) -> f32 {
        let side = if self.round != 0. { self.round } else if strays.abs() > GRAIN { strays.signum() } else { near };
        if strays * side < STEPS_ROUND { return side; }
        self.round = -side;
        -side
    }
    pub fn mass(&self) -> f32 { self.limbs.iter().map(|l| l.mass).sum() }
    pub fn middle(&self) -> V { self.limbs.iter().fold(V::default(), |a, l| a + l.at * l.mass) * (1. / self.mass().larger(1e-6)) }

    /// How readily the bone behind this part gives way at a point measured from the floor.
    pub(crate) fn peer_gives(&self, f: Figure, part: usize, at: V, n: V) -> Option<f32> {
        let k = *frame(f).of.get(part)? as usize;
        let l = self.limbs.get(k)?;
        (l.mass > 0.).then(|| l.gives(at - l.at, n))
    }

    /// Make the room still needed after the upright body has moved as far as the floor lets it.
    pub(crate) fn presses_upright(&mut self, f: Figure, stop: LimbStop, depth: f32, was: &[Limb]) -> bool {
        let b = frame(f);
        let Some(&k) = b.of.get(stop.part) else { return false };
        let k = k as usize;
        let Some(l) = self.limbs.get(k) else { return false };
        if l.mass <= 0. || self.limbs.len() != was.len() || self.limbs.len() != b.bones.len() { return false; }
        let face = l.turn.back(stop.at - l.at);
        let into = stop.into;
        if depth > 0. {
            for _ in 0..WALL_PASSES {
                for j in 0..self.limbs.len() { self.joins(j, b, was, DT); }
                let l = &mut self.limbs[k];
                let arm = l.turn.go(face);
                let left = depth + (l.at + arm - stop.at).dot(into);
                if left > 0. {
                    l.shift(arm, -into * (left.smaller(depth) / l.gives(arm, into)));
                    l.turn = square(l.turn);
                }
            }
        }
        let l = &mut self.limbs[k];
        l.stops_at(l.turn.go(face), into, stop.flow);
        true
    }

    /// Two bones share a persistent peer contact as their joints pull them onward. The normal points from this body to the other.
    pub(crate) fn presses_peer(&mut self, peer: &mut Self, figures: [Figure; 2], parts: [usize; 2], at: [V; 2], n: V, depth: f32, was: [&[Limb]; 2]) -> bool {
        let (a, b) = (frame(figures[0]), frame(figures[1]));
        let Some((&i, &j)) = a.of.get(parts[0]).zip(b.of.get(parts[1])) else { return false };
        let (i, j) = (i as usize, j as usize);
        let Some((x, y)) = self.limbs.get(i).zip(peer.limbs.get(j)) else { return false };
        if x.mass <= 0. || y.mass <= 0. { return false; }
        let (pa, pb) = (x.turn.back(at[0] - x.at), y.turn.back(at[1] - y.at));
        let gap = (at[1] - at[0]).dot(n) + depth;
        for _ in 0..WALL_PASSES {
            for k in 0..self.limbs.len() { self.joins(k, a, was[0], DT); }
            for k in 0..peer.limbs.len() { peer.joins(k, b, was[1], DT); }
            let (x, y) = (&mut self.limbs[i], &mut peer.limbs[j]);
            let (ra, rb) = (x.turn.go(pa), y.turn.go(pb));
            let left = gap - (y.at + rb - x.at - ra).dot(n);
            if left > 0. {
                let push = n * (left.smaller(depth) / (x.gives(ra, n) + y.gives(rb, n)));
                x.shift(ra, -push);
                y.shift(rb, push);
                (x.turn, y.turn) = (square(x.turn), square(y.turn));
            }
        }
        let (x, y) = (&mut self.limbs[i], &mut peer.limbs[j]);
        let (ra, rb) = (x.turn.go(pa), y.turn.go(pb));
        let closing = (x.speed_at(ra) - y.v - y.spin.cross(rb)).dot(n);
        if closing > 0. {
            let push = n * (closing / (x.gives(ra, n) + y.gives(rb, n)));
            x.v = x.v - push * (1. / x.mass);
            y.v = y.v + push * (1. / y.mass);
            x.spin = x.spin - ra.cross(push) * (1. / (x.mass * x.round));
            y.spin = y.spin + rb.cross(push) * (1. / (y.mass * y.round));
        }
        true
    }

    /// A push at a place: the bone nearest to it has it, as far as one bone can, and the rest goes to all of them, the more the
    /// higher they are, for the feet are on the floor.
    pub fn struck(&mut self, at: V, push: V) {
        let Some(k) = (0..self.limbs.len()).filter(|k| self.limbs[*k].mass > 0.).min_by(|a, b| { let d = |k: usize| (self.limbs[k].at - at).len(); d(*a).against(&d(*b)) }) else { return };
        self.struck_on(k, at, push);
    }

    /// A fitted grain is carried by a known bone. It can only pass on a push while attached.
    pub(crate) fn struck_on(&mut self, k: usize, at: V, push: V) {
        let Some(l) = self.limbs.get_mut(k).filter(|l| l.mass > 0.) else { return };
        self.met = k as u8;
        let takes = (l.mass * FLUNG / push.len().larger(1e-6)).smaller(1.);
        let arm = at - l.at;
        let arm = arm * (l.round.sqrt() * 1.5 / arm.len().larger(1e-6)).smaller(1.);
        l.v = l.v + push * (takes / l.mass);
        l.spin = l.spin + arm.cross(push) * (takes / (l.mass * l.round));
        l.spin = l.spin * (WHIRLS / l.spin.len().larger(1e-6)).smaller(1.);
        let low = self.limbs.iter().filter(|l| l.mass > 0.).map(|l| l.at.2).fold(f32::MAX, Alike::smaller);
        let all: f32 = self.limbs.iter().map(|l| l.mass * (l.at.2 - low).larger(0.)).sum();
        for l in &mut self.limbs { l.v = l.v + push * ((1. - takes) * (l.at.2 - low).larger(0.) / all.larger(1e-6)); }
    }
    /// One step. The floor bears weight and the room stops bone corners as they move. True when it lies still.
    fn step(&mut self, f: Figure, ground: impl Fn(f32, f32) -> f32, walls: Option<(&Room<'_>, V, &WallProbes)>, bed: &[(V, f32)], pull: Option<&Pull>, mut palm: Option<&mut PalmProbe>, still: f32) -> (bool, bool, Option<V>) {
        let b: &Frame = frame(f);
        // As the muscles regain control, a small step towards their goal is possible when the whole way is clear.
        if let Some(pull) = pull && self.firm > 1. && palm.is_none() {
            let k = (self.firm - 1.).smaller(1.);
            let mut wants = self.limbs.clone();
            for (l, (at, turn)) in wants.iter_mut().zip(&pull.to).filter(|(l, _)| l.mass > 0.) {
                let (far, n) = angle(turn.then(back(l.turn)));
                let d = *at - l.at;
                (l.v, l.spin) = (d * (k / DT).smaller(FASTEST / d.len().larger(1e-6)), n * (far * k / DT).smaller(WHIRLS));
                (l.at, l.turn) = (l.at + l.v * DT, square(by(l.spin * DT).then(l.turn)));
            }
            let mut from = 0;
            let clear = self.ends.iter().zip(wants.iter().zip(&self.limbs)).all(|(&end, (l, was))| {
                let hull = &self.hull[from..end as usize];
                from = end as usize;
                l.mass <= 0. || hull.iter().all(|&q| {
                    let before = was.put(q);
                    let at = l.put(q);
                    let n = ((at - before).len() / SWEEP).ceil() as usize;
                    (1..=n).all(|i| {
                        let p = before.lerp(at, i as f32 / n as f32);
                        p.2 >= ground(p.0, p.1) - crate::tuning::wall_pose::SOLE
                    })
                })
            });
            let clear = clear && walls.is_none_or(|(room, base, probes)| wants.iter().zip(&self.limbs).enumerate().all(|(k, (l, was))| {
                l.mass <= 0. || probes.near(k, room, base, *was, *l).all(|(q, r)| { let p = l.put(q) + base; let a = was.put(q) + base; room.contact(p, r, a).is_none() && room.sweep(a, p, r).is_none() })
            }));
            if clear { self.limbs = wants; return (false, false, None); }
        }
        // Who hardly moves any more is as well off with half the sums.
        let parts = if self.limbs.iter().filter(|l| l.mass > 0.).all(|l| l.v.len() + l.spin.len() * l.round.sqrt() < SLOW) { PARTS / 2 } else { PARTS };
        let h = DT / parts as f32;
        // What the legs carry is not heavy, as far as they hold: that is they themselves, and the trunk.
        let heavy = |k: usize| if pull.is_some() { (1. - if k == 0 || b.bones[k].leg { self.holds } else { self.firm }).larger(0.) } else { 1. };
        let heavy: Vec<f32> = (0..self.limbs.len()).map(heavy).collect();
        let mut under: Vec<(V, f32)> = vec![];
        // How high the ground is under each corner, and where that was asked: it is asked again once it is a grain away.
        let mut asked = vec![(f32::MAX, 0f32, 0f32); self.hull.len()];
        let mut from = 0;
        let reach: Vec<f32> = self.ends.iter().map(|e| { let r = self.hull[from..*e as usize].iter().map(|q| q.len()).fold(0., Alike::larger); from = *e as usize; r }).collect();
        let began = self.limbs.clone();
        let (mut met, mut stop) = (false, None);
        for _ in 0..parts {
            let was: Vec<Limb> = self.limbs.clone();
            if let Some(pull) = pull { self.pulls(pull, h, b); }
            for (l, heavy) in self.limbs.iter_mut().zip(&heavy).filter(|(l, _)| l.mass > 0.) {
                l.v.2 -= FALLS * h * heavy;
                l.at = l.at + l.v * h;
                l.turn = by(l.spin * h).then(l.turn);
            }
            for k in 0..self.limbs.len() { self.joins(k, b, &was, h); }
            if let Some(p) = palm.as_deref_mut() { p.bears(&mut self.limbs[p.bone], was[p.bone], &ground, h); }
            for (k, was) in was.iter().enumerate().filter(|(_, l)| l.mass > 0.) {
                let hull = if k == 0 { 0 } else { self.ends[k - 1] as usize }..self.ends[k] as usize;
                // Only who lies within its reach.
                under.clear();
                under.extend(bed.iter().filter(|(at, r)| (*at - was.at).len() < r + reach[k]));
                for i in hull {
                    let q = &self.hull[i];
                    let l = &mut self.limbs[k];
                    let p = l.put(*q);
                    // The ground, and whoever lies on it.
                    let g = &mut asked[i];
                    if (p.0 - g.0).abs().larger((p.1 - g.1).abs()) > GRAIN { *g = (p.0, p.1, ground(p.0, p.1)); }
                    let (mut deep, mut n) = (g.2 - p.2, v(0., 0., 1.));
                    for (at, r) in &under { let d = p - *at; let far = d.len(); if r - far > deep && far > 1e-4 { (deep, n) = (r - far, (d * (1. / far) + v(0., 0., 0.5)).norm()); } }
                    if deep <= 0. { continue; }
                    // It is stopped; and what was in there already comes out slowly, however many corners of it are in there, and not with a leap.
                    let (before, arm) = (was.put(*q), p - l.at);
                    let press = ((before - p).dot(n) + EASES * h).clamp(0., deep) / l.gives(arm, n);
                    l.shift(arm, n * press);
                    // What lies on something does not slide on it for nothing.
                    let p = l.put(*q);
                    let slid = p - before;
                    let slid = slid - n * slid.dot(n);
                    let far = slid.len();
                    if far > 1e-6 { let (m, arm) = (slid * (-1. / far), p - l.at); l.shift(arm, m * (far / l.gives(arm, m)).smaller(press * GRIPS)); }
                }
            }
            for (l, (was, began)) in self.limbs.iter_mut().zip(was.iter().zip(&began)).filter(|(l, _)| l.mass > 0.) {
                // No joint and no floor moves a bone faster than a bone moves.
                let cap = |w: V, most: f32| w * (most / w.len().larger(1e-6)).smaller(1.);
                let (a, n) = angle(square(l.turn).then(back(was.turn)));
                (l.v, l.spin) = (cap((l.at - was.at) * (1. / h), FASTEST), cap(n * (a / h), WHIRLS));
                (l.at, l.turn) = (was.at + l.v * h, square(by(l.spin * h).then(was.turn)));
                // Where a wall let it out far, the rest of the step has less left for it.
                let at = reached(l.at, began.at);
                if at != l.at { (l.at, l.v) = (at, cap((at - was.at) * (1. / h), FASTEST)); }
            }
            if let Some((room, base, probes)) = walls {
                let (touched, held, wall) = self.meets_room(room, base, probes, b, (&was[..], &began[..]), h);
                met |= touched;
                stop = stop.or(wall);
                if held { break; }
            }
            // A joint is stiff: two bones do not swing against each other for long.
            for k in 0..self.limbs.len() {
                let Some(j) = self.limbs[k].on.map(|j| j as usize) else { continue };
                let (a, c) = (self.limbs[j], self.limbs[k]);
                if a.mass <= 0. || c.mass <= 0. { continue; }
                let (ia, ic) = (a.mass * a.round, c.mass * c.round);
                let d = (c.spin - a.spin) * (STIFF * h).smaller(1.);
                self.limbs[j].spin = a.spin + d * (ic / (ia + ic));
                self.limbs[k].spin = c.spin - d * (ia / (ia + ic));
            }
        }
        // By how far it got: what weight pulls down and the floor sends back is not moving.
        let fast = self.limbs.iter().zip(&began).filter(|(l, _)| l.mass > 0.).map(|(l, b)| (l.at - b.at).len() + angle(within(b.turn, l.turn)).0 * l.round.sqrt()).fold(0f32, Alike::larger) / DT;
        self.still = if fast < still { self.still + DT } else { 0. };
        (self.still > LIES, met, stop)
    }
    /// Whatever a wall does to a bone, it turns no faster than a bone turns, and is no further from where it `began` than it goes in a
    /// whole step. Held to its share of the step, whoever has a post between their limbs would hang on it for good.
    fn holds_back(&mut self, was: &[Limb], began: &[Limb], h: f32) {
        let cap = |w: V, most: f32| w * (most / w.len().larger(1e-6)).smaller(1.);
        for (l, (old, began)) in self.limbs.iter_mut().zip(was.iter().zip(began)).filter(|(l, _)| l.mass > 0.) {
            l.at = reached(l.at, began.at);
            let (a, n) = angle(l.turn.then(back(old.turn)));
            (l.v, l.spin) = (cap((l.at - old.at) * (1. / h), FASTEST), cap(n * (a / h), WHIRLS));
            if a > WHIRLS * h { l.turn = square(by(l.spin * h).then(old.turn)); }
        }
    }
    /// Says whether a surface was met, whether the bones had to stay where they were, and where what is no ground stood in the way.
    /// Reuse a surface constraint while the joints and contact share out its load. Ask the room again after both have moved.
    fn meets_room(&mut self, room: &Room<'_>, base: V, probes: &WallProbes, b: &Frame, (was, began): (&[Limb], &[Limb]), h: f32) -> (bool, bool, Option<V>) {
        let hit = |at: V, from: V, r| {
            let (at, from) = (at + base, from + base);
            room.sweep_hit(from, at, r).map(|(p, n)| n * (p - at).dot(n).larger(0.)).or_else(|| room.contact(at, r, from))
                .filter(|d| d.dot(*d) > 1e-10)
        };
        let began_in: Vec<Vec<std::cell::OnceCell<bool>>> = probes.by.iter().map(|b| vec![Default::default(); b.len()]).collect();
        let mut contacts = Vec::<(usize, V, V, f32)>::new();
        let wall = |limbs: &[Limb], contacts: &[(usize, V, V, f32)]| contacts.iter().find(|c| c.2.2 < BEARS_UP).map(|c| limbs[c.0].put(c.1));
        for pass in 0..=WALL_CHECKS {
            let mut found = false;
            for (k, (&last, &l)) in was.iter().zip(&self.limbs).enumerate() {
                if l.mass <= 0. { continue; }
                let Some(beside) = probes.beside(k, room, base, last, l) else { continue };
                let stop = probes.by[k].iter().zip(&began_in[k]).filter_map(|(&(q, r), shut)| {
                    let (at, from) = (l.put(q), last.put(q));
                    if !room.near_beside(at + base, r + (at - from).len(), &beside) { return None; }
                    room.stops(from + base, at + base, r, &beside, shut).filter(|d| d.dot(*d) > 1e-10).map(|d| (q, at, d))
                }).max_by(|a, b| a.2.dot(a.2).against(&b.2.dot(b.2)));
                if let Some((q, at, by)) = stop {
                    let n = by.norm();
                    contacts.push((k, q, n, at.dot(n) + by.len() + WALL_GAP));
                    found = true;
                }
            }
            if !found { break; }
            if pass == WALL_CHECKS {
                // Ground that rises under a step is stepped up onto, by the whole body at once.
                let lift = contacts.iter().filter(|c| c.2.2 >= BEARS_UP).map(|&(k, q, n, face)| (face - self.limbs[k].put(q).dot(n)) / n.2).fold(0., Alike::larger);
                if lift > 0. && lift <= CONTACT_MARGIN {
                    let low = self.limbs.clone();
                    for l in &mut self.limbs { l.at = l.at + V(0., 0., lift + WALL_GAP); }
                    let fits = was.iter().zip(&self.limbs).enumerate().all(|(k, (&last, &l))| {
                        l.mass <= 0. || probes.near(k, room, base, last, l).all(|(q, r)| hit(l.put(q), last.put(q), r).is_none())
                    });
                    if fits { break; }
                    self.limbs = low;
                }
                let clear = was.iter().enumerate().all(|(k, l)| {
                    l.mass <= 0. || probes.near(k, room, base, *l, *l).all(|(q, r)| { let p = l.put(q) + base; room.contact(p, r, p).is_none() })
                });
                if clear {
                    for (l, old) in self.limbs.iter_mut().zip(was) { (l.at, l.turn, l.v, l.spin) = (old.at, old.turn, V::default(), V::default()); }
                    // More substeps would repeat the same blocked motion from the same place.
                    return (true, true, wall(&self.limbs, &contacts));
                }
                break;
            }
            for _ in 0..WALL_PASSES {
                // Before the joints pull the rest of the body after it.
                self.holds_back(was, began, h);
                for k in 0..self.limbs.len() { self.joins(k, b, was, h); }
                for &(k, q, n, face) in &contacts {
                    let l = &mut self.limbs[k];
                    let arm = l.turn.go(q);
                    let deep = face - (l.at + arm).dot(n);
                    if deep > 0. {
                        l.shift(arm, n * (deep / l.gives(arm, n)));
                        l.turn = square(l.turn);
                    }
                }
            }
        }
        if contacts.is_empty() { return (false, false, None); }
        self.holds_back(was, began, h);
        (true, false, wall(&self.limbs, &contacts))
    }

    /// Muscles: every bone goes to where it wants to be as fast as there is strength for it, and does not swing past it. The whole
    /// of it keeps over its feet, strength or none.
    fn pulls(&mut self, pull: &Pull, h: f32, b: &Frame) {
        let all = self.mass();
        let off = self.limbs.iter().zip(&pull.to).filter(|(l, _)| l.mass > 0.).fold(V::default(), |a, (l, t)| a + (t.0 - l.at) * l.mass) * (1. / all.larger(1e-6));
        let drag = V(off.0, off.1, 0.) * (KEEPS * KEEPS * h);
        for (k, (l, (at, turn))) in self.limbs.iter_mut().zip(&pull.to).enumerate().filter(|(_, (l, _))| l.mass > 0.) {
            let (far, n) = angle(turn.then(back(l.turn)));
            let w = PULLS * if b.bones[k].leg { self.holds.larger(self.firm) } else { self.firm };
            // The trunk sways as it likes, and is as high as the legs hold it.
            let up = if k == 0 { PULLS * self.holds.larger(self.firm) } else { w };
            let (d, dv) = (*at - l.at, pull.going - l.v);
            l.v = l.v + V(d.0 * w * w * h, d.1 * w * w * h, d.2 * up * up * h) + V(dv.0 * (2. * w * h).smaller(1.), dv.1 * (2. * w * h).smaller(1.), dv.2 * (2. * up * h).smaller(1.)) + drag;
            l.spin = l.spin + n * (far * w * w * h) - l.spin * (2. * w * h).smaller(1.);
        }
    }
    /// How far any of them is from where it wants to be.
    fn astray(&self, pull: &Pull) -> f32 { self.limbs.iter().zip(&pull.to).filter(|(l, _)| l.mass > 0.).map(|(l, t)| (t.0 - l.at).len() + angle(within(t.1, l.turn)).0 * l.round.sqrt()).fold(0f32, Alike::larger) }
    /// Where its bones would be if its parts were there.
    fn wants(&self, f: Figure, parts: &[Part], going: V) -> Pull { self.fits(f, parts, &[], going) }
    /// The same, with every slim bone turned about itself so that its parts go on from how they were `seen`.
    fn fits(&self, f: Figure, parts: &[Part], seen: &[V], going: V) -> Pull {
        Pull { to: self.limbs.iter().zip(&frame(f).bones).enumerate().map(|(k, (l, b))| {
            let p = &parts[b.lead as usize];
            // A slim one is turned about itself as it was: what a pose says of that is by chance.
            let turn = b.runs.map_or(square(p.turn), |r| {
                let was = seen.get(k).map_or(R::ID, |w| by(*w));
                let (far, n) = between(l.turn.go(r), was.go(square(p.turn).go(r)));
                back(was).then(by(n * far)).then(l.turn)
            });
            (p.at - turn.go(l.lead), turn)
        }).collect(), going }
    }
    /// Its parts are seen where its bones went. The shortest way there from a pose that points nearly the other way is another at every
    /// step, and a limb that kept to it would turn over at once: it comes back to it no faster than a bone turns.
    fn settles(&mut self, f: Figure, parts: &[Part]) {
        let (goes_on, shortest) = (self.fits(f, parts, &self.seen, V::default()).to, self.wants(f, parts, V::default()).to);
        self.seen = self.limbs.iter().zip(&frame(f).bones).zip(goes_on.iter().zip(&shortest)).map(|((l, b), (on, short))| {
            if b.runs.is_none() { return V::default(); }
            let short = l.turn.then(back(short.1));
            let (over, n) = angle(l.turn.then(back(on.1)).then(back(short)));
            let (far, n) = angle(square(by(n * (over - WHIRLS * DT).larger(0.)).then(short)));
            n * far
        }).collect();
    }
    /// Its parts as its pose has them go where its bones are, or were, that long ago.
    fn bends(&self, f: Figure, ago: f32, out: &mut [Part]) {
        if self.limbs.len() != frame(f).bones.len() { return; }
        let to = self.fits(f, out, &self.seen, V::default()).to;
        for (p, k) in out.iter_mut().zip(&frame(f).of) {
            let (l, (at, turn)) = (&self.limbs[*k as usize], to[*k as usize]);
            if l.mass <= 0. { continue; }
            let turn = by(l.spin * -ago).then(l.turn).then(back(turn));
            *p = Part { at: l.at - l.v * ago + turn.go(p.at - at), turn: turn.then(p.turn) };
        }
    }
    /// The joint of one of them with what it hangs on is where both say it is, and turns no further than it can.
    fn joins(&mut self, k: usize, b: &Frame, was: &[Limb], h: f32) {
        let Some(j) = self.limbs[k].on.map(|j| j as usize) else { return };
        if self.limbs[k].mass <= 0. || self.limbs[j].mass <= 0. { return; }
        let (mut a, mut c) = (self.limbs[j], self.limbs[k]);
        if b.bones[k].on == Some(j) {
            let over = |far: f32| if far < c.least { far - c.least } else { (far - c.most).larger(0.) };
            let (far, n) = bend(&b.bones[k], &b.bones[j], a.turn, c.turn);
            let past = over(far);
            if past != 0. {
                let (ga, gc) = (1. / (a.mass * a.round), 1. / (c.mass * c.round));
                // It is stopped there. If it was bent too far already it straightens slowly: legs that did so at once would throw the rest of it up.
                let had = over(bend(&b.bones[k], &b.bones[j], was[j].turn, was[k].turn).0);
                let turn = past.signum() * past.abs().smaller((past.abs() - had.abs()).larger(0.) + YIELDS * h);
                a.turn = by(n * (turn * ga / (ga + gc))).then(a.turn);
                c.turn = by(n * (-turn * gc / (ga + gc))).then(c.turn);
            }
        }
        let (ra, rc) = (a.turn.go(c.there), c.turn.go(c.here));
        let d = (a.at + ra) - (c.at + rc);
        let far = d.len();
        if far > 1e-7 {
            let n = d * (1. / far);
            let push = n * (far / (a.gives(ra, n) + c.gives(rc, n)));
            a.shift(ra, -push);
            c.shift(rc, push);
        }
        (self.limbs[j], self.limbs[k]) = (a, c);
    }
    /// The parts go where their bones went.
    fn carry(&self, was: &[Limb], f: Figure, out: &mut [Part]) {
        let b = frame(f);
        for (p, k) in out.iter_mut().zip(&b.of) {
            let (l, w) = (&self.limbs[*k as usize], &was[*k as usize]);
            if l.mass <= 0. { continue; }
            let turn = l.turn.then(back(w.turn));
            *p = Part { at: l.at + turn.go(p.at - w.at), turn: turn.then(p.turn) };
        }
    }
}

pub(crate) struct Recoil { pub(crate) by: V, far: f32, did: (gem_matter::Act, f32) }

impl Mob {
    pub(crate) fn recoil_budget(&mut self) -> Option<Recoil> {
        if self.stuck > 0. || self.slips == (0., 0.) { return None; }
        if self.mode == Mode::Dead || self.gone { self.slips = (0., 0.); return None; }
        // What it was pushed is gone over no faster than a body goes.
        let far = self.slips.0.hypotenuse(self.slips.1);
        let did = self.act();
        let k = (SLIDES * DT).smaller(BACKS * DT / far).smaller(1.);
        let (dx, dy) = if far < 0.02 { self.slips } else { (self.slips.0 * k, self.slips.1 * k) };
        self.slips = (self.slips.0 - dx, self.slips.1 - dy);
        Some(Recoil { by: V(dx, dy, 0.), far, did })
    }

    pub(crate) fn finishes_recoil(&mut self, budget: &Recoil, stopped: bool) {
        if stopped && self.slips.0.hypotenuse(self.slips.1) < 0.1 { self.slips = (0., 0.); }
        // Its last step back runs into how it stands there.
        if self.mode == Mode::Stagger && budget.far > STEPS && self.slips.0.hypotenuse(self.slips.1) <= STEPS { self.leave(budget.did); }
    }

    /// Pushed so far that way: it has yet to go there, and what it was doing runs into its first step.
    pub(crate) fn steps_back(&mut self, angle: f32, push: f32) {
        if self.rooted() { return; }
        let did = self.act();
        self.slips = (self.slips.0 + angle.cosine() * push, self.slips.1 + angle.sine() * push);
        if self.act().0 != did.0 { self.leave(did); }
    }
    /// Whether it has been out of its own stance for so many seconds at least: it reels, or a push has not left its bones yet. What only leans on
    /// a wall has all of its strength.
    pub(crate) fn thrown_for(&self, secs: f32) -> bool {
        if self.mode == Mode::Stagger { self.t >= secs } else { self.limp.as_ref().is_some_and(|l| l.firm < 1.) }
    }
    /// What a blow has done to how it holds itself, at the end of `stand`.
    pub(crate) fn sways(&self, ahead: f32, out: &mut [Part]) { if let Some(l) = &self.limp { l.bends(self.figure(), (1. - ahead) * DT, out); } }
    /// When a leg gives way, the remaining bones are still where the cut met them, with the speed they had.
    pub(crate) fn refit_limp(&mut self, parts: &[Part], footing: [f32; 2]) {
        let slips = footing.into_iter().zip(self.leg_support()).any(|(had, left)| had - left >= crate::tuning::ether::LOSES_FOOTING);
        if !slips && self.limp.is_none() { return; }
        if matches!(self.mode, Mode::Dead | Mode::Sleep) || self.flies() || self.rooted() { return; }
        let going = V((self.x - self.px) / DT, (self.y - self.py) / DT, self.vz);
        let Some(mut limp) = Limp::of(self.figure(), &self.body, parts, going) else { self.limp = None; return };
        if let Some(was) = &self.limp {
            for (l, w) in limp.limbs.iter_mut().zip(&was.limbs).filter(|(_, w)| w.mass > 0.) { (l.v, l.spin) = (w.v, w.spin); }
            (limp.firm, limp.holds, limp.dazed, limp.rises, limp.met) = (was.firm, was.holds, was.dazed, was.rises, was.met);
            limp.seen.clone_from(&was.seen);
        }
        if slips {
            let support = self.leg_support().into_iter().sum::<f32>().smaller(1.);
            limp.firm = limp.firm.smaller(support * 0.5);
            limp.holds = support;
            limp.dazed = limp.dazed.larger(crate::tuning::ether::CRAWL_DAZED * (1. - support));
            limp.rises = crate::tuning::ether::CRAWL_RECOVERS;
        }
        self.limp = Some(Box::new(limp));
    }
}

/// A bone meets a surface at this point, with the normal facing into what it meets.
#[derive(Clone, Copy)]
pub(crate) struct LimbStop { pub part: usize, pub at: V, pub into: V, pub flow: f32 }

impl Mob {
    /// Start from the last free pose. An impulse at the named bone takes away just its inward point velocity.
    pub(crate) fn keeps_limb_contact(&mut self, parts: &[Part], stop: LimbStop, travel: Option<(&[Part], &[Part])>) -> bool {
        let Some(limp) = self.limb_contact(parts, stop, travel) else { return false };
        self.limp = Some(limp);
        true
    }

    pub(crate) fn limb_contact(&self, parts: &[Part], stop: LimbStop, travel: Option<(&[Part], &[Part])>) -> Option<Box<Limp>> {
        let f = self.figure();
        let skeleton = frame(f);
        let &k = skeleton.of.get(stop.part)?;
        if parts.len() != plan(f).parts || self.gone || self.mode == Mode::Dead { return None; }
        let going = V((self.x - self.px) / DT, (self.y - self.py) / DT, self.vz);
        let mut limp = Limp::of(f, &self.body, parts, going)?;
        if limp.limbs[k as usize].mass <= 0. { return None; }
        let cap = |a: V, most: f32| a * (most / a.len().larger(1e-6)).smaller(1.);
        if let Some(was) = &self.limp {
            (limp.firm, limp.holds, limp.dazed, limp.rises) = (was.firm.smaller(1.), was.holds, was.dazed, was.rises);
            for (l, old) in limp.limbs.iter_mut().zip(&was.limbs) { (l.v, l.spin) = (old.v, old.spin); }
            limp.seen.clone_from(&was.seen);
        } else {
            (limp.firm, limp.holds, limp.rises) = (1., 1., COMES_TO);
        }
        if let Some((before, after)) = travel {
            for (l, b) in limp.limbs.iter_mut().zip(&skeleton.bones) {
                let (Some(a), Some(b)) = (before.get(b.lead as usize), after.get(b.lead as usize)) else { continue };
                let (r, q) = (square(a.turn), square(b.turn));
                let (far, spin) = angle(q.then(back(r)));
                let by = (b.at - q.go(l.lead)) - (a.at - r.go(l.lead));
                (l.v, l.spin) = (cap(by * (1. / DT), FASTEST), cap(spin * (far / DT), WHIRLS));
            }
        }
        limp.met = k;
        let l = &mut limp.limbs[k as usize];
        l.stops_at(stop.at - l.at, stop.into.norm(), stop.flow);
        Some(Box::new(limp))
    }
}

pub(crate) enum ReelAt { Cut(crate::ether::Cut), Point(V), FittedKick }

impl World {
    /// The support solver has a fitted world pose before two creatures start to touch.
    pub(crate) fn keeps_crowd_contact(&mut self, m: &mut Mob, parts: &[Part], part: usize, at: V, n: V) -> bool {
        let foot = if self.floor.tall { m.z } else { self.floor.ground_at(m.x, m.y) };
        let stop = LimbStop { part, at: at - V(0., 0., foot), into: n, flow: 0. };
        m.keeps_limb_contact(parts, stop, None)
    }

    /// A blow that does not end it, from the direction `angle`: it is pushed where it was met, and its strength leaves it for as
    /// long as it reels. `push` as in `wound`.
    /// A creature gives where another creature met it, at that point in the room.
    pub(crate) fn gives_way_at(&mut self, m: &mut Mob, angle: f32, push: f32, at: V) {
        let base = if self.floor.tall { m.z } else { self.floor.ground_at(m.x, m.y) };
        let at = at - V(0., 0., base);
        if let Some(l) = &mut m.limp {
            let going = V(angle.cosine(), angle.sine(), 0.) * (l.mass() * push * KNOCKS);
            l.struck(at, going);
            if m.mode == Mode::Stagger { l.firm = l.firm.smaller(1. - BITES); l.holds = l.holds.smaller(1. - BITES * KNEES); }
        } else {
            self.reels_from(m, angle, push, false, ReelAt::Point(at));
        }
    }

    pub(crate) fn reels_from(&mut self, m: &mut Mob, angle: f32, push: f32, shoved: bool, contact: ReelAt) {
        if m.mode != Mode::Stagger || !parts(m.kind) || m.rooted() || m.flies() || m.kind == MobKind::Crown || push <= 0. { return; }
        let f = m.figure();
        if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
        let mut at = std::mem::take(&mut self.sim.pose);
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut at, &mut self.sim.spare);
        let was = m.limp.take();
        if let Some(mut limp) = Limp::of(f, &m.body, &at, V::default()) {
            if let Some(was) = was { for (l, w) in limp.limbs.iter_mut().zip(&was.limbs) { (l.v, l.spin) = (w.v, w.spin); } limp.seen = was.seen; }
            // The heavier it is the less it gives. It catches itself with a step, if its legs are good for one as far as that.
            let light = (A_MAN / m.heft().larger(1.)).clamp(0.4, 1.6);
            let gives = light.smaller(1.);
            let falls = push * light / m.can(Can::Walk).larger(0.3) > CATCHES;
            let blow = match contact {
                ReelAt::Cut(cut) => Some(self.pushed_from(&cut, limp.middle(), angle)),
                ReelAt::Point(at) => Some((at, V(angle.cosine(), angle.sine(), 0.))),
                ReelAt::FittedKick => None,
            };
            if let Some((at, way)) = blow { limp.struck(at, way * (limp.mass() * KNOCKS * gives)); }
            let slack = if shoved { gives } else { gives * BITES };
            (limp.firm, limp.holds) = if falls { (0., 0.) } else { (1. - slack, 1. - slack * KNEES) };
            let dazed = if falls { DAZED } else { DAZED * 0.4 };
            let long = m.timer.smaller(REELS);
            (limp.dazed, limp.rises) = (long * dazed, 1. / (long * (1. - dazed)).larger(0.1));
            m.limp = Some(Box::new(limp));
        }
        self.sim.pose = at;
    }
    /// A push on a body at a place in the world, in tiles a second for each grain of stone it weighs: on whoever is alive and
    /// reels already, or on what lies there or is still falling of somebody dead. Its bones share it out as they do a blow. False
    /// if there is no such body. It does no harm, for that is `wound`.
    pub fn body_pushed(&mut self, who: u32, at: V, push: V) -> bool {
        if let Some(m) = self.mobs.iter_mut().find(|m| m.id == who) && let Some(l) = &mut m.limp { l.struck(at - V(0., 0., m.z), push); return true; }
        let Some(o) = self.lost.iter_mut().find(|o| o.owner == who && o.limp.is_some()) else { return false };
        let ground = self.floor.ground_at(o.at.0, o.at.1);
        let Some(l) = &mut o.limp else { return false };
        l.struck(at - V(0., 0., ground), push);
        (l.still, o.rests, o.t) = (0., false, 0.);
        true
    }
    /// A step of whoever is still reeling, once it has gone where it goes.
    pub(crate) fn sway_step(&mut self, m: &mut Mob) -> Option<PalmLoad> {
        if m.stuck > 0. { m.stuck -= DT; return None; }
        let f = m.figure();
        if m.mode == Mode::Dead || m.gone { m.limp = None; return None; }
        // Whoever is set down somewhere else stands there anew. Limbs left behind would draw the feet back to where they lay.
        if (m.x - m.stood.0).hypotenuse(m.y - m.stood.1) > SET_DOWN { m.limp = None; }
        if m.limp.is_none() && !parts(m.kind) { return None; }
        let floor = &self.floor;
        let z = if floor.tall { m.z } else { floor.ground_at(m.x, m.y) };
        let rise = V(0., 0., z);
        let (wide, high) = plan(f).size;
        let middle = V(m.x, m.y, m.h + high * 0.5);
        let reach = (wide.larger(high) * 0.5 + CONTACT_MARGIN).larger(m.limp.iter().flat_map(|l| &l.limbs).filter(|l| l.mass > 0.).map(|l| (l.at - middle).len() + l.round.sqrt() * 2.).fold(0., Alike::larger));
        let near = Room::may_meet(floor, middle + rise, reach);
        let arm = m.wants_palm();
        if m.limp.is_none() && !near && arm.is_none() { return None; }
        let room = near.then(|| Room::around_with(floor, &self.props, &self.building.leaves, self.time, middle + rise, reach));
        let going = V((m.x - m.px) / DT, (m.y - m.py) / DT, m.vz);
        let mut at = std::mem::take(&mut self.sim.pose);
        let mut limp = m.limp.take().filter(|l| l.limbs.len() == frame(f).bones.len()).or_else(|| {
            m.wants_pose(1., &mut at, &mut self.sim.spare);
            let bracing = arm.and_then(|z| PalmProbe::slot(m, z, &at)).is_some_and(|i| {
                let p = plan(f);
                let s = &p.slots[i];
                let p_at = at[s.part as usize].put(s.at) + rise;
                p_at.2 - p.grain * s.big * 0.5 <= floor.bears(p_at.0, p_at.1, p_at.2) + GRAIN
            });
            // What goes round things in lumps has no joints for the room to bend, and is not stopped as one: see `clump`.
            if !bracing && m.clump.is_some() && !m.stiff() { return None; }
            if !bracing && !room.as_ref().is_some_and(|r| r.stops_pose(f, &m.body, &at, rise, middle + rise)) { return None; }
            // The first meeting starts where the limbs can stand. The motors keep pulling from there over subsequent steps.
            m.stand_with(floor, &self.props, &self.building.leaves, self.time, 1., &mut at, &mut self.sim.spare);
            let mut l = Limp::of(f, &m.body, &at, going)?;
            (l.firm, l.holds, l.rises) = (1., 1., COMES_TO);
            Some(Box::new(l))
        });
        let mut loaded = None;
        if let Some(l) = &mut limp {
            m.wants_pose(1., &mut at, &mut self.sim.spare);
            let (pull, seen) = (l.wants(f, &at, going), l.fits(f, &at, &l.seen, going));
            if l.dazed > 0. { l.dazed -= DT; } else { l.firm = (l.firm + if l.firm < 1. { l.rises } else { COMES_TO } * DT).smaller(2.); l.holds = (l.holds + l.rises * DT).smaller(1.); }
            let probes = room.as_ref().map(|_| WallProbes::of(f, &m.body, &at, seen.to.iter().copied()));
            let walls = room.as_ref().zip(probes.as_ref()).map(|(r, p)| (r, rise, p));
            let mut palm = arm.and_then(|z| PalmProbe::of(m, z, &at, &seen));
            if palm.is_some() { l.holds = l.holds.smaller(1. - m.crawl_low()); }
            let (_, met, stop) = l.step(f, |x, y| floor.bears(x, y, z) - z, walls, &[], Some(&pull), palm.as_mut(), STILL);
            l.settles(f, &at);
            loaded = palm.and_then(|p| p.held).map(|p| PalmLoad { at: p.at + rise, floor: p.floor + z, ..p });
            if met && let Some((body, (target, _))) = l.limbs.first().zip(pull.to.first()).filter(|(l, _)| l.mass > 0.) {
                // A step can run out of room at the trunk. Do not let the mind go on ahead of the body. Whoever is steady and goes
                // quietly about keeps the step: there is room for the feet, and the trunk turns itself through behind them. Where it does
                // not, and the feet would have to come back for it at every step, they go round like anybody else.
                let behind = (target.0 - body.at.0).hypotenuse(target.1 - body.at.1) > PARTED;
                let quiet = !behind && matches!(m.mode, Mode::Idle | Mode::Wander) && m.flung == (0., 0.) && l.dazed <= 0. && l.firm >= 1.;
                let travel = V(m.x - m.px, m.y - m.py, 0.);
                let direction = travel.norm();
                let lags = *target - body.at;
                let took = lags.dot(direction).clamp(0., travel.len());
                let from = (m.x, m.y);
                if let Some(stop) = stop.filter(|_| !quiet && took > WALL_GAP) {
                    self.mob_slides(m, -direction.0 * took, -direction.1 * took, 0.3, true);
                    // The same step again would end the same way. Whoever is on their feet sets them down to one side of what caught
                    // them, and keeps to that side until the body is round it or it leads no further. No blow and no push goes round anything.
                    let walks = matches!(m.mode, Mode::Idle | Mode::Wander | Mode::Seek | Mode::Chase | Mode::Flee | Mode::Away | Mode::Carry)
                        && m.flung == (0., 0.) && l.dazed <= 0. && l.firm >= crate::tuning::footing::CONTROL;
                    let left = V(-direction.1, direction.0, 0.);
                    let strays = lags.dot(left);
                    let near = if (stop - body.at).dot(left) > 0. { -1. } else { 1. };
                    if walks {
                        let (side, stood) = (l.goes_round(strays, near), (m.x, m.y));
                        let hit = self.mob_slides(m, left.0 * side * took, left.1 * side * took, 0.3, true);
                        // A wall may leave them only what goes along it of that step, and they would lose it again with the next.
                        if hit && V(m.x - stood.0, m.y - stood.1, 0.).dot(left) * side < took * 0.5 { l.round = -side; }
                    }
                }
                // Something can push the bones aside, as a door does. The feet go after them, or a leaf would come to lie between the two.
                let apart = V(m.x - from.0 + lags.0, m.y - from.1 + lags.1, 0.);
                let far = apart.len() - PARTED;
                if far > 0. {
                    let back = apart.norm() * -far.smaller(FASTEST * DT);
                    self.mob_slides(m, back.0, back.1, 0.3, true);
                }
                // Nobody is brought over that threshold by a step to one side either.
                self.stops_at_the_shop(m);
                if (m.x, m.y) != from {
                    m.limit_drive(m.drive.0 + (m.x - from.0) / DT, m.drive.1 + (m.y - from.1) / DT);
                    m.moving = (m.x - m.px).hypotenuse(m.y - m.py) > WALL_GAP;
                    m.room = floor.room_of(m.x, m.y);
                }
            }
            if l.firm > 1. && l.astray(&seen) < GRAIN * 0.5 && !met && loaded.is_none() { limp = None; }
        }
        m.limp = limp;
        self.sim.pose = at;
        loaded
    }
    /// Whether whoever this blow ends lies there as a body: a creature that comes apart, unless what it is made of runs, or so
    /// many are on their way down already.
    pub(crate) fn falls_whole(&self, f: Figure, blow: &crate::ether::Blow) -> bool {
        blow.who.is_some_and(|w| parts(w.0) && w.0 != MobKind::Crown) && !gem_matter::anatomy(f).sets && self.lost.iter().filter(|l| l.limp.is_some() && !l.rests).count() < AT_ONCE
    }
    /// What is left of a creature goes down as one body, from where `sim.pose` says its parts are. What was struck off is not
    /// of it, nor what it held. False, and `off` as it was, if there is too little left to be a body, or too many are falling.
    pub(crate) fn goes_down(&mut self, f: Figure, b: &Body, off: &mut Vec<(usize, bool)>, blow: &crate::ether::Blow) -> bool {
        let Some((kind, owner)) = blow.who else { return false };
        let p = plan(f);
        let mine = |i: usize, hit: bool| !hit && !(p.slots[i].zone == gem_matter::Zone::Held && crate::ether::drops(f));
        let n = off.iter().filter(|(i, a)| mine(*i, *a)).count();
        if (n as f32) < p.slots.len() as f32 * A_BODY || !self.falls_whole(f, blow) { return false; }
        let mut body = Body::of(f, false, 0);
        off.retain(|(i, a)| { let mine = mine(*i, *a); if mine { body.put(p, *i, b.skin[*i]); body.inherits(b, *i); } !mine });
        let mut at: Vec<Part> = self.sim.pose.clone();
        let Some(mut limp) = Limp::of(f, &body, &at, V::default()) else { return false };
        let base = self.floor.ground_at(blow.at.0, blow.at.1);
        let mid = limp.middle();
        // Heights are over the ground under its middle, like those of everything that lies about.
        let shift = V(0., 0., base - self.floor.ground_at(mid.0, mid.1));
        for q in &mut at { q.at = q.at + shift; }
        for l in &mut limp.limbs { l.at = l.at + shift; }
        let worn = body.plated as f32 >= b.plates as f32 * crate::tuning::gear::SUIT_LEAST && b.plates > 0 && kind != MobKind::Warden;
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure: f, body, parts: at, at: mid + shift, v: V::default(), spin: V::default(), rests: false, t: 0., owner, suit: worn.then_some(0.), shard: None, wear: None, limp: Some(Box::new(limp)) });
        true
    }
    /// Whoever this blow has just ended goes the way of it. `push` as in `wound`.
    pub(crate) fn fells(&mut self, m: &Mob, angle: f32, push: f32, cut: Option<crate::ether::Cut>) {
        let Some(k) = self.lost.iter().rposition(|l| l.owner == m.id && l.t == 0. && l.limp.is_some()) else { return };
        let blow = cut.map(|cut| (cut, self.pushed_from(&cut, self.lost[k].limp.as_ref().map_or(V::default(), |l| l.middle()), angle)));
        let blunt = self.sim.force.map_or(0., |f| f.blunt);
        let Some(limp) = &mut self.lost[k].limp else { return };
        let light = (A_MAN / m.heft().larger(limp.mass()).larger(1.)).clamp(0.25, 1.6);
        limp.tips = (angle.cosine(), angle.sine());
        if let Some((cut, (at, way))) = blow {
            let sent = SENT * push * light;
            // A pull is held to the same as a push. What of the blow lands as weight takes them further than what goes in.
            let fast = if matches!(cut, crate::ether::Cut::None) { sent } else { gem_matter::lerp(sent.clamp(-CARRIES, CARRIES), sent.clamp(-HURLS, HURLS), blunt) };
            limp.struck(at, V(way.0, way.1, way.2 + 0.1) * (limp.mass() * fast));
        }
        // However heavy it is, it does not stay on its feet for being struck from there: it leans the way of the blow.
        for q in &mut limp.limbs { q.v = q.v + V(angle.cosine(), angle.sine(), 0.) * (LEANS * q.at.2.larger(0.)); q.spin = q.spin + V(-angle.sine(), angle.cosine(), 0.) * LEANS; }
    }
    /// Where a blow pushes, and which way: where the edge met it, if it did, and along with that.
    fn pushed_from(&self, cut: &crate::ether::Cut, middle: V, angle: f32) -> (V, V) {
        let way = V(angle.cosine(), angle.sine(), 0.);
        match &self.sim.touch { Some(t) => (t.at, (way * (1. - crate::tuning::contact::ASIDE) + V(t.way.0, t.way.1, t.way.2.smaller(0.)) * crate::tuning::contact::ASIDE).norm()), None => (cut.nears(middle, CHEST), way) }
    }
    /// Who lies near there already, as so many round things to lie on.
    fn bed(&self, lost: &[Lost], id: u32, at: V) -> Vec<(V, f32)> {
        lost.iter().filter(|o| o.id != id && o.rests && (o.at.0 - at.0).hypotenuse(o.at.1 - at.1) < NEAR)
            .flat_map(|o| { let g = self.floor.ground_at(o.at.0, o.at.1); o.limp.iter().flat_map(|l| &l.limbs).filter(|l| l.mass > 0.).map(move |l| (l.at + V(0., 0., g), l.round.sqrt())) }).take(BED).collect()
    }
    pub(crate) fn limp_step(&mut self, lost: &mut [Lost], i: usize) {
        if let Some(l) = &mut lost[i].limp && l.waits > 0. { l.waits -= DT; return; }
        let bed = self.bed(lost, lost[i].id, lost[i].at);
        let l = &mut lost[i];
        let Some(mut limp) = l.limp.take() else { return };
        let base = V(0., 0., self.floor.ground_at(l.at.0, l.at.1));
        for q in &mut limp.limbs { q.at = q.at + base; }
        for q in &mut l.parts { q.at = q.at + base; }
        let was = limp.limbs.clone();
        let fell = limp.limbs.iter().map(|l| l.v.2).fold(0f32, Alike::smaller);
        let floor = &self.floor;
        let mid = limp.middle();
        let reach = limp.limbs.iter().filter(|l| l.mass > 0.).map(|l| (l.at - mid).len() + l.round.sqrt() * 2.).fold(0., Alike::larger) + CONTACT_MARGIN;
        let room = Room::may_meet(floor, mid, reach).then(|| Room::around_world(self, mid, reach));
        let probes = room.as_ref().map(|_| WallProbes::of(l.figure, &l.body, &l.parts, was.iter().map(|b| (b.at, b.turn))));
        let walls = room.as_ref().zip(probes.as_ref()).map(|(r, p)| (r, V::default(), p));
        let (lies, ..) = limp.step(l.figure, |x, y| floor.bears(x, y, mid.2) + GRAIN * 0.5, walls, &bed, None, None, STILL * (1. + l.t));
        limp.carry(&was, l.figure, &mut l.parts);
        // Somebody tall has further to go.
        let tall = (plan(l.figure).size.1 / A_HEAD).larger(1.).sqrt();
        let mid = limp.middle();
        let foot = limp.limbs.iter().filter(|q| q.mass > 0.).map(|q| q.at).reduce(|a, b| if b.2 < a.2 { b } else { a }).unwrap_or(mid);
        let down = mid.2 - self.floor.ground_at(mid.0, mid.1) < plan(l.figure).size.1 * DOWN;
        // Only who is down comes to rest. The dead do not keep their balance: over whatever is under them they go on the way they lean.
        if down {
            let slows = 1. - ((l.t / tall - TOPPLES) * TIRES * DT).clamp(0., 0.5);
            for q in &mut limp.limbs { (q.v, q.spin) = (q.v * slows, q.spin * slows); }
        } else if l.t > TOPPLES {
            // One way and no other: over two legs the way it leans changes from step to step, and it would only rock.
            if limp.tips == (0., 0.) {
                let (x, y) = (mid.0 - foot.0, mid.1 - foot.1);
                let far = x.hypotenuse(y);
                limp.tips = if far > 1e-3 { (x / far, y / far) } else { (1., 0.) };
            }
            let way = V(limp.tips.0, limp.tips.1, 0.) * (TIPS * DT * (1. + l.t));
            for q in &mut limp.limbs { q.v = q.v + way * (q.at.2 - foot.2); }
        }
        let base = V(0., 0., self.floor.ground_at(mid.0, mid.1));
        for q in &mut limp.limbs { q.at = q.at - base; }
        for q in &mut l.parts { q.at = q.at - base; }
        l.at = mid - base;
        l.v = limp.limbs.iter().fold(V::default(), |a, l| a + l.v * l.mass) * (1. / limp.mass().larger(1e-6));
        l.rests = lies && down || l.t > GIVES_UP * tall || l.t > TREMBLES.0 * tall && fell > -TREMBLES.1 && down;
        // From now on it says how long it has lain.
        if l.rests { l.t = 0.; }
        // It is heard when the most of it meets the floor.
        let slowed = limp.limbs.iter().map(|l| l.v.2).fold(0f32, Alike::smaller) - fell;
        if slowed > THUDS && l.body.plated > 0 { self.events.push(Event { kind: Ev::Clang, x: l.at.0, y: l.at.1, h: 0.05, n: 0.3, ..Default::default() }); }
        if l.rests { l.v = V::default(); for q in &mut limp.limbs { (q.v, q.spin) = (V::default(), V::default()); } }
        l.limp = Some(limp);
    }
}

#[cfg(test)]
mod palm_tests {
    use super::*;

    #[test]
    fn the_floor_bears_a_descending_palm_and_ignores_a_scrape() {
        let mut world = World::lab(5);
        let id = world.lab_beast(MobKind::Bonehand, 9.5, 5.);
        let m = world.mobs.iter().find(|m| m.id == id).unwrap();
        let (mut pose, mut spare) = (Vec::new(), Default::default());
        m.stand(1., &mut pose, &mut spare);
        let going = V::default();
        let limp = Limp::of(m.figure(), &m.body, &pose, going).unwrap();
        let pull = limp.wants(m.figure(), &pose, going);
        let mut palm = PalmProbe::of(m, Zone::ArmR, &pose, &pull).unwrap();
        let mut before = limp.limbs[palm.bone];
        before.at.2 += palm.load.radius - before.put(palm.site).2;
        let ground = |_, _| 0.;
        let mut limb = before;
        limb.at.0 += GRAIN;
        palm.bears(&mut limb, before, &ground, DT);
        assert!(palm.held.is_none(), "a scrape has no inward support motion");
        limb.at.2 -= GRAIN;
        palm.bears(&mut limb, before, &ground, DT);
        let held = palm.held.expect("the solver accepted a positive upward contact on the palm");
        assert!(held.at.2 > palm.load.radius - GRAIN && held.floor == 0.);
    }
}

#[cfg(test)]
mod round_tests {
    use super::*;

    /// The feet are as far to the right as they go: the same step again would be refused for good.
    #[test]
    fn whoever_gets_no_further_on_one_side_takes_the_other() {
        let (mut l, mut feet, step) = (Limp::default(), -0.3164f32, 0.026);
        let mut sides = vec![];
        for _ in 0..60 {
            let side = l.goes_round(feet, 1.);
            assert!(feet * side < STEPS_ROUND, "the step to {side} is refused with the feet at {feet}");
            feet += side * step;
            sides.push(side);
        }
        assert_eq!(sides[0], 1., "the other side at once");
        let turns: Vec<usize> = (1..60).filter(|&k| sides[k] != sides[k - 1]).collect();
        assert!(turns.first().is_some_and(|&k| k as f32 * step > STEPS_ROUND * 2.), "it goes all the way over before it turns again: {turns:?}");
        assert!(turns.windows(2).all(|t| (t[1] - t[0]) as f32 * step > STEPS_ROUND * 2.), "{turns:?}");
    }
    #[test]
    fn whoever_has_room_keeps_to_the_side_they_took() {
        for near in [1., -1.] {
            let (mut l, mut feet) = (Limp::default(), 0.);
            for _ in 0..10 { let side = l.goes_round(feet, near); assert_eq!((side, l.round), (near, 0.)); feet += side * 0.026; }
        }
    }
}

#[cfg(test)]
mod seen_tests {
    use super::*;

    /// A slim bone is swung round close by the far side of where its pose has it.
    #[test]
    fn a_limb_swung_past_half_a_turn_does_not_turn_over() {
        let mut world = World::lab(5);
        let id = world.lab_beast(MobKind::Bonehand, 9.5, 5.);
        let m = world.mobs.iter().find(|m| m.id == id).unwrap();
        let (mut pose, mut spare) = (Vec::new(), Default::default());
        m.wants_pose(1., &mut pose, &mut spare);
        let f = m.figure();
        let mut limp = Limp::of(f, &m.body, &pose, V::default()).unwrap();
        let (k, r) = frame(f).bones.iter().enumerate().filter(|(k, _)| limp.limbs[*k].mass > 0.).find_map(|(k, b)| b.runs.map(|r| (k, r))).expect("a slim bone");
        let part = frame(f).bones[k].lead as usize;
        let (start, way) = (limp.limbs[k].turn, limp.limbs[k].turn.go(r).norm());
        let aside = way.cross(if way.2.abs() < 0.9 { v(0., 0., 1.) } else { v(1., 0., 0.) }).norm();
        // So it misses the far side by a tenth.
        let axis = (aside + way * 0.05).norm();
        let (step, mut was) = (0.1, square(pose[part].turn));
        for n in 1..=100 {
            limp.limbs[k].turn = by(axis * (n as f32 * step).smaller(4.)).then(start);
            limp.settles(f, &pose);
            let mut seen = pose.clone();
            limp.bends(f, 0., &mut seen);
            let now = square(seen[part].turn);
            let far = angle(within(was, now)).0;
            assert!(far < step + WHIRLS * DT + 0.01, "its parts turn by {far} in step {n}");
            was = now;
        }
        let (seen, near) = (limp.fits(f, &pose, &limp.seen, V::default()).to[k].1, limp.wants(f, &pose, V::default()).to[k].1);
        assert!(angle(within(seen, near)).0 < 0.01, "and in the end it is seen the shortest way round");
    }
}

#[cfg(test)]
mod slip_tests {
    use super::*;
    use crate::blame::Spark;
    use crate::doors::placement;
    use crate::tuning::gas::{FLAME, FLASH_HURTS};
    use gem_matter::Stuff;

    #[test]
    fn a_flash_drives_a_guard_as_far_as_the_open_leaf() {
        let mut setup = World::lab(5);
        setup.floor.rooms[0].biome = Biome::Timber;
        setup.lab_leaf(9., 7.);
        setup.floor.doors[0].barred = false;
        let mut w = World::lab_on(setup.floor);
        w.mobs.clear();
        (w.player.x, w.player.y, w.player.px, w.player.py) = (4.5, 8.5, 4.5, 8.5);
        (w.floor.doors[0].locked, w.floor.doors[0].open) = (true, 1.);
        let (panel, _) = placement(&w.floor, &w.floor.doors[0], 1.);
        assert!(w.floor.door_at[w.floor.idx(panel.0, panel.1)] < 0, "the open leaf lies beyond its doorway tiles");
        let start = panel.1 + 0.35;
        w.lab_guard(panel.0, start, false);
        let m = &mut w.mobs[0];
        m.set(Mode::Idle);
        (m.face, m.hp, m.max_hp) = (std::f32::consts::FRAC_PI_2, 20, 20);

        let mut clear = w.clone();
        clear.floor.doors[0].open = 0.;
        for world in [&mut w, &mut clear] {
            let fire_at = (panel.0, panel.1 + 0.75);
            world.gas_lay(Stuff::Damp, world.floor.idx(fire_at.0, fire_at.1), 1.);
            assert!(world.gas_spark(fire_at.0, fire_at.1, FLAME, Spark::Stray));
            let m = &world.mobs[0];
            assert_eq!(m.hp, 20 - FLASH_HURTS, "the guard takes the same blast damage");
            assert!(m.slips.1 < -0.4, "the flash drives it towards the leaf, by {:?}", m.slips);
            world.fires.clear();
            for _ in 0..18 { world.step(&Input::default()); }
        }
        assert!(clear.mobs[0].y < panel.1 - 0.04, "the unobstructed blast takes the guard to {}", clear.mobs[0].y);
        assert!(w.mobs[0].y > panel.1 + 0.08 && w.mobs[0].y <= start, "the open leaf holds the guard on its side, at {}", w.mobs[0].y);
    }
}

#[cfg(test)]
mod carried_tests {
    use super::*;
    use crate::ether::Cut;

    /// How fast all of a guard goes that way when a blow has just ended it, tiles a second.
    fn sent(force: gem_matter::arms::Force, push: f32) -> f32 {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_guard(9.5, 6., false);
        for _ in 0..60 { w.mobs[0].reel(1.); w.step(&Input::default()); }
        let mut m = w.mobs.remove(0);
        m.hp = 1;
        w.sim.force = Some(force);
        let eye = V(m.x - 1.2, m.y, 1.);
        w.wound(&mut m, 2, 0., push, Cut::Ball { eye, dir: V(1., 0., 0.) });
        assert_eq!(m.mode, Mode::Dead);
        let l = w.lost.iter().find_map(|l| l.limp.as_ref()).expect("a body");
        l.limbs.iter().map(|q| q.v.0 * q.mass).sum::<f32>() / l.mass()
    }

    #[test]
    fn no_pull_carries_the_dead_faster_than_a_push() {
        use gem_matter::arms::Force;
        for force in [Force::EDGE, Force::POINT, Force::BLUNT] {
            let (on, back) = (sent(force, 1.25), sent(force, -1.25));
            println!("{force:?}: {on:.2} on, {back:.2} back");
            assert!(on > 0. && back < 0. && back.abs() <= on, "{force:?}: {on} on, {back} back");
        }
        assert!(sent(Force::BLUNT, 1.25) > sent(Force::EDGE, 1.25) * 2., "weight carries them off, and an edge does not");
    }
}
