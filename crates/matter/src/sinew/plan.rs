//! How arms go through a blow whose line is laid down already.
//!
//! The rules say along which line from the eye a weapon lies, and where on it its end is. Free are how deep it lies, and how far back along
//! the same line the hand is, which nobody sees who looks along it. Of all the ways through a blow that leaves, this takes the one with
//! the least strain in which neither elbow leaps. It is worked out once for a weapon and a blow, like the path in the rules, and a little at a
//! time (`Planning`), since a browser has nothing to do it beside the picture. Until then there is a plain way through, which is there at once.

use super::bend::{Bent, Habit, Hold, off_line, shoulder};
use super::guards::{Blow, Body, Haft, Sight, Stance};
use super::measure::*;
use super::{Tool, into, mirror, mirrored};
use crate::same::{Alike, Same};
use crate::sdf::*;

/// At how many moments it is worked out. Every other one is searched first, between so many ways.
const MOMENTS: usize = 19;
const SEARCHED: usize = MOMENTS.div_ceil(2);
/// The same with the moments halfway between them, which only the last smoothing looks at.
const FINE: usize = 2 * MOMENTS - 1;
const DEPTHS: usize = 6;
const BACKS: [f32; 4] = [1., 1.5, 2.3, 3.6];
/// How often the whole path is thrown a little aside in every moment, in so many ways, and the best way through them all is kept.
const SWARMS: usize = 36;
const LANES: usize = 14;
const ROUGH: f32 = 1.;
const HOPELESS: f32 = 60.;
const WAYS: usize = DEPTHS * BACKS.len();
/// How often every moment looks at the ones beside it in the end.
const SMOOTHED: usize = 6;
/// What there is to change in a moment: the depth, how far back, the trunk, and of both arms where the elbow points, how the hand sits
/// and how far up the haft it is, and how the edge is rolled.
const FREE: usize = 10;

/// How a weapon lies on its line at one moment: how far ahead of the eye its foot is, how much further than the foot of the line the
/// hand is back along it, how far round the trunk is, how far up the haft each hand, how far it is rolled
/// about its own length from the way the rules have it, and how both arms hold it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Knot { pub depth: f32, pub back: f32, pub trunk: f32, pub up: [f32; 2], pub roll: f32, pub habits: [Habit; 2] }
impl Knot {
    fn toward(&self, o: &Knot, k: f32) -> Knot {
        Knot { depth: lerp(self.depth, o.depth, k), back: lerp(self.back, o.back, k), trunk: lerp(self.trunk, o.trunk, k), up: [lerp(self.up[0], o.up[0], k), lerp(self.up[1], o.up[1], k)], roll: lerp(self.roll, o.roll, k), habits: std::array::from_fn(|s| self.habits[s].toward(&o.habits[s], k)) }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plan { at: [f32; MOMENTS], knots: [Knot; MOMENTS] }

/// When an edge starts to be live in a blow, when it lands and when it is through, and until when it still goes on. And how many seconds
/// a whole blow would take at the pace it has before it lands, and at the one after.
#[derive(Clone, Copy, Debug)]
pub struct Beats { pub from: f32, pub lands: f32, pub through: f32, pub ends: f32, pub wind: f32, pub back: f32 }
impl Beats {
    /// The most of its way a blow goes just before and after it lands, and there the moments are closest.
    fn moment(&self, i: usize) -> f32 {
        if i <= 8 { return self.from + (self.lands - self.from) * (i as f32 / 8.).sqrt(); }
        if i <= 15 { let k = (i - 8) as f32 / 7.; return self.lands + (self.through - self.lands) * k * k.sqrt(); }
        self.through + (self.ends - self.through) * (i - 15) as f32 / 3.
    }
    /// How far it has gone from its guard to its line. It leaves at once, a light weapon the faster, and comes there gently.
    pub fn out(&self, u: f32, tool: &Tool) -> f32 {
        let k = (1. - u / self.from).larger(0.).smaller(1.);
        1. - if tool.other.is_none() { k * k * k * k } else { k * k }
    }
    /// How many seconds in that is.
    fn time(&self, u: f32) -> f32 { u.smaller(self.lands) * self.wind + (u - self.lands).larger(0.) * self.back }
}

/// Lays a weapon on that line. Also what share of its length goes away from the eye there: 0 where it only just reaches from the one ray
/// to the other, so that the least change of depth throws it over, and 1 where it points straight ahead.
pub fn lay(sight: Sight, edge: V, tool: &Tool, depth: f32, back: f32, roll: f32) -> (Haft, f32) {
    let one = |v: V| v * (1. / v.0.larger(0.05));
    let (foot, far) = (one(sight.foot), one(sight.end));
    let foot = (far + (foot - far) * back) * depth;
    let far = far.norm();
    let to = tool.end - tool.foot;
    let long = to.len();
    let own = aim(to, V(1., 0., 0.));
    let along = far.dot(foot);
    // The farther of the two places on the ray that are so long from here: the end points away from its wearer.
    let deep = (along * along - foot.dot(foot) + long * long).larger(0.).sqrt();
    let way = (far * (along + deep) - foot).norm();
    let (s, c) = roll.sine_cosine();
    let turn = aim(way, edge * c + way.cross(edge) * s).then(R(own.back(V(1., 0., 0.)), own.back(V(0., 1., 0.)), own.back(V(0., 0., 1.))));
    (Haft { at: foot - turn.go(tool.foot), turn }, deep / long)
}

/// How far a weapon is off that line, as it is seen one tile ahead: its end from the end of the line, and the foot of the line from the weapon.
fn off(h: &Haft, tool: &Tool, sight: &Sight) -> f32 {
    let flat = |v: V| v * (1. / v.0.larger(0.05));
    let (a, b) = (flat(h.at + h.turn.go(tool.foot)), flat(h.at + h.turn.go(tool.end)));
    let (foot, along) = (flat(sight.foot), b - a);
    let k = ((foot - a).dot(along) / along.dot(along).larger(1e-6)).larger(0.).smaller(1.);
    (b - flat(sight.end)).len().larger((a + along * k - foot).len())
}

pub fn hold(left: bool, tool: &Tool, h: &Haft, up: f32, trunk: f32) -> Hold {
    Hold { fist: mirror(left, h.at + h.turn.2 * up), haft: mirror(left, h.turn.2), edge: mirror(left, h.turn.0), round: tool.round, trunk: if left { -trunk } else { trunk } }
}

/// One arm at one moment: what is asked of its hand, and where its elbow is, also as seen along the line to the hand.
#[derive(Clone, Copy)]
struct Limbs { ask: Hold, elbow: V, side: Option<(f32, f32)> }
/// One way to be at a moment, with both arms as far as there are two.
#[derive(Clone, Copy)]
struct Way { knot: Knot, edge: V, arms: [Option<Limbs>; 2] }

/// A plan while it is worked out.
#[derive(Clone)]
pub struct Planning {
    tool: Tool, beats: Beats, has: [bool; 2], lead: usize,
    /// The line at every fine moment, and what the body is to do there. How it stands before and after.
    sights: [(Sight, V); FINE], bodies: [Body; FINE], /// Which way the end goes there, the longer the faster.
    cuts: [V; FINE], guard: Way,
    plan: Plan, stage: Stage,
    /// The search looks back over all ways of the moment before: each with the best sum up to there, and from which way it came.
    were: [(Way, f32); WAYS], now: [(Way, f32); WAYS], from: [[usize; WAYS]; MOMENTS], knots: [[Knot; WAYS]; MOMENTS],
    /// How far each thing is changed at first when a moment is smoothed: more after it helped, less after it did not.
    steps: [[f32; FREE]; MOMENTS],
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage { Search(usize, usize), Swarm(usize, usize), Smooth(usize, usize), Done }

impl Planning {
    /// `line`: where the weapon is at a moment of the blow, and how its edge looks. `has`: which arms there are.
    pub fn new(tool: &Tool, stance: &Stance, blow: &Blow, beats: Beats, has: [bool; 2], line: impl Fn(f32) -> (Sight, V)) -> Planning {
        let at: [f32; MOMENTS] = std::array::from_fn(|i| beats.moment(i));
        let fine: [f32; FINE] = std::array::from_fn(|i| (at[i / 2] + at[i.div_ceil(2)]) * 0.5);
        let blank = Knot { depth: 0.4, back: 1., trunk: stance.trunk, up: [0.; 2], roll: 0., habits: [Habit::default(); 2] };
        let sights = fine.map(line);
        let cuts = std::array::from_fn(|i: usize| {
            let (a, b) = (i.saturating_sub(1), if i + 1 < FINE { i + 1 } else { i });
            (sights[b].0.end.norm() - sights[a].0.end.norm()) * (1. / (beats.time(fine[b]) - beats.time(fine[a])))
        });
        let none = Way { knot: blank, edge: V::default(), arms: [None; 2] };
        let mut p = Planning { tool: *tool, beats, has, lead: usize::from(has[1]), sights, cuts, bodies: fine.map(|u| blow.at(u, &beats)), guard: none, plan: Plan { at, knots: [blank; MOMENTS] },
            stage: Stage::Search(0, 0), were: [(none, 0.); WAYS], now: [(none, 0.); WAYS], from: [[0; WAYS]; MOMENTS], knots: [[blank; WAYS]; MOMENTS], steps: [[1.; FREE]; MOMENTS] };
        let resting = Knot { up: p.ups(stance.slide, stance.other), ..blank };
        let asks = p.asks(&stance.haft, &resting);
        p.guard = p.afresh(resting, &stance.haft, asks).0;
        // The plain way: the hand as far out as the blow would have it, and every joint as it likes it at that moment.
        for i in 0..SEARCHED {
            let mut best = (f32::MAX, blank, [None; 2], stance.haft);
            for back in BACKS { for d in 0..DEPTHS {
                let knot = Knot { depth: depth(d), back, ..p.bidden(4 * i) };
                let (asks, away) = p.laid(4 * i, &knot);
                let cost = p.place(4 * i, &knot, &asks, away);
                if cost < best.0 { best = (cost, knot, asks, away.1); }
            } }
            p.plan.knots[2 * i] = p.afresh(best.1, &best.3, best.2).0.knot;
        }
        p.halfway();
        p
    }
    /// The best that is known by now.
    pub fn plan(&self) -> &Plan { &self.plan }
    pub fn done(&self) -> bool { self.stage == Stage::Done }
    /// Whether it is good enough to strike with already: as long as its edge is live, the arms that go by it have the weapon on its line. `line`
    /// is the one it was made with. That is so long before the plan is done. To look costs as much as some bits of work, and less while it is
    /// not good enough.
    pub fn sound(&self, line: impl Fn(f32) -> (Sight, V)) -> bool { self.keeps(&line, false) && self.keeps(&line, true) }
    /// Twice as often as the arms step, since nobody knows between which moments they do. Where a joint of the leading arm is close to its end
    /// it may touch it and be off again within a step, and there it looks much `closer`, and so it does where the line begins.
    fn keeps(&self, line: &impl Fn(f32) -> (Sight, V), closer: bool) -> bool {
        let (b, lead) = (&self.beats, self.lead);
        let mut trunk = self.guard.knot.trunk;
        let (mut t, mut near) = (0., true);
        let last = b.time(b.through) + 1. / STEPS;
        while t < last {
            let dt = 1. / STEPS / if closer && near { 16. } else { 2. };
            t += dt;
            let early = b.lands * b.wind;
            let u = if t < early { t / b.wind } else { b.lands + (t - early) / b.back }.smaller(b.through);
            let k = self.plan.at(u.larger(b.from));
            // The trunk goes no faster than it can, and the arms make up for it.
            let to = lerp(self.guard.knot.trunk, k.trunk, b.out(u, &self.tool));
            trunk += (to - trunk).larger(-TRUNK_TURNS * dt).smaller(TRUNK_TURNS * dt);
            if u < b.from { continue; }
            near = false;
            let (sight, edge) = line(u);
            let haft = lay(sight, edge, &self.tool, k.depth, k.back, k.roll).0;
            let mut held = haft;
            for s in [lead, 1 - lead] {
                if !self.has[s] || s != lead && (closer || self.tool.other.is_none()) { continue; }
                let left = s == 0;
                let ask = hold(left, &self.tool, &held, k.up[s], trunk);
                let root = shoulder(ask.trunk, ask.fist);
                let mut bent = k.habits[s].mended(root, &ask);
                near |= s == lead && bent.strained(ask.trunk).iter().any(|&x| x > 0.9);
                let is = bent.put(root);
                bent.hold_back(ask.trunk);
                let now = bent.put(root);
                // The other hand only has to keep hold.
                if s != lead { if (now.fist - ask.fist).len() > LETS_GO * 0.5 { return false; } continue; }
                let turn = mirrored(left, now.hand.then(into(is.hand, mirrored(left, haft.turn))));
                held = Haft { at: mirror(left, now.fist) - turn.2 * k.up[s], turn };
                if off(&held, &self.tool, &sight) > SOUND { return false; }
            }
        }
        true
    }
    /// Goes on by so many bits of work, all of them small, and says whether that was all. How many are done at once changes nothing in
    /// what comes out.
    pub fn work(&mut self, bits: usize) -> bool {
        for _ in 0..bits { match self.stage {
            Stage::Done => break,
            Stage::Search(i, way) => self.search(i, way),
            Stage::Swarm(round, i) => self.swarm(round, i),
            Stage::Smooth(round, i) => self.smooth(round, i),
        } }
        self.done()
    }

    /// What the plan costs as it is by now, all moments together: what every change of it is measured by.
    pub fn cost(&self) -> f32 {
        let (mut sum, mut was, mut then) = (0., self.guard, self.beats.time(self.beats.from) * (1. - APPROACH));
        for i in 0..MOMENTS {
            let (it, cost) = self.stood(2 * i, &self.plan.knots[i]);
            let now = self.beats.time(self.plan.at[i]);
            sum += cost + self.between(&was, &it, now - then);
            if i > 0 { sum += self.stood(2 * i - 1, &self.plan.knots[i - 1].toward(&self.plan.knots[i], 0.5)).1; }
            (was, then) = (it, now);
        }
        sum
    }

    fn ups(&self, slide: f32, other: f32) -> [f32; 2] { std::array::from_fn(|s| if s == self.lead { slide } else { other }) }
    /// What the body is bidden there, before anything makes way.
    fn bidden(&self, fine: usize) -> Knot { let b = &self.bodies[fine]; Knot { trunk: b.trunk, up: self.ups(b.slide, b.other), ..self.guard.knot } }
    fn asks(&self, haft: &Haft, k: &Knot) -> [Option<(V, Hold)>; 2] {
        std::array::from_fn(|side| {
            if side != self.lead { self.tool.other.filter(|_| self.has[side])?; }
            let ask = hold(side == 0, &self.tool, haft, k.up[side], k.trunk);
            Some((shoulder(ask.trunk, ask.fist), ask))
        })
    }
    /// `fine`: which of the `FINE` moments.
    fn laid(&self, fine: usize, k: &Knot) -> ([Option<(V, Hold)>; 2], (f32, Haft)) {
        let (haft, away) = lay(self.sights[fine].0, self.sights[fine].1, &self.tool, k.depth, k.back, k.roll);
        (self.asks(&haft, k), (away, haft))
    }
    /// What is wrong with a place, besides how the joints are: too far off, too much on the brink of its line, too far back along it, and
    /// the trunk not where it would be.
    fn place(&self, fine: usize, k: &Knot, asks: &[Option<(V, Hold)>; 2], (away, haft): (f32, Haft)) -> f32 {
        let body = &self.bodies[fine];
        let far = asks.iter().enumerate().fold(0., |sum, (side, a)| sum + a.map_or(0., |(root, ask)| {
            let far = (ask.fist - root).len();
            let off = if side == self.lead { (far - body.reach) * REACHED } else { 0. };
            let hidden = if self.tool.other.is_none() { hidden(ask.fist) } else { 0. };
            off * off + hidden * hidden * HIDDEN + (far - (UPPER + FORE + FIST) * STRETCH * NEARLY).larger(0.) * BEYOND
        }));
        let round = k.trunk - body.trunk;
        let slid = self.tool.other.map_or(0., |(low, high)| {
            let (lead, other, want) = (k.up[self.lead], k.up[1 - self.lead], self.ups(body.slide, body.other));
            let (a, b) = (k.up[0] - want[0], k.up[1] - want[1]);
            (a * a + b * b) * SLIDES + ((other + FISTS - lead).larger(0.) + (low - other).larger(0.) + (lead.larger(other) - high).larger(0.)) * BEYOND
        });
        // An edge looks where it goes, the more the faster it goes, and either edge of a sword is one.
        let cut = self.cuts[fine];
        let fast = (cut.len() / CUTS).smaller(1.);
        let lies = haft.turn.0.dot(level(cut, haft.turn.2).norm());
        let edge = (1. - lies * lies) * fast * EDGES + (k.roll.abs() - self.tool.rolls).larger(0.) * WALL;
        slid + edge + far + (BRINK - away).larger(0.) * WALL * 8. + (k.back - 1.) * BACK + round * round * TWISTS
    }
    fn way(&self, knot: Knot, haft: &Haft, asks: [Option<(V, Hold)>; 2], bent: [Option<Bent>; 2]) -> Way {
        Way { knot, edge: haft.turn.0, arms: std::array::from_fn(|s| { let ((root, ask), b) = (asks[s]?, bent[s]?); let elbow = root + b.upper.2 * UPPER; Some(Limbs { ask, elbow, side: off_line(root, knot.habits[s].pole, ask.fist) }) }) }
    }
    /// Both arms as each likes it best there, and how much they are strained.
    fn afresh(&self, mut knot: Knot, haft: &Haft, asks: [Option<(V, Hold)>; 2]) -> (Way, f32) {
        let mut cost = 0.;
        let bent = std::array::from_fn(|s| { let (root, ask) = asks[s]?; let (c, h, b) = Habit::afresh(root, &ask); cost += c; knot.habits[s] = h; Some(b) });
        (self.way(knot, haft, asks, bent), cost)
    }
    /// The same as the knot has them.
    fn stood(&self, fine: usize, knot: &Knot) -> (Way, f32) {
        let (asks, away) = self.laid(fine, knot);
        let mut cost = self.place(fine, knot, &asks, away);
        let bent = std::array::from_fn(|s| { let (root, ask) = asks[s]?; let (c, b) = knot.habits[s].cost(root, &ask); cost += c; Some(b) });
        (self.way(*knot, &away.1, asks, bent), cost)
    }
    /// What it takes to get from one moment to another in so many seconds. Hands and elbows have weight, and the less time there is the
    /// more it costs; and an elbow is not to come round the arm in a flash, nor the trunk to turn faster than one can.
    fn between(&self, a: &Way, b: &Way, time: f32) -> f32 { self.across(a, b, time, FLASH) }
    fn across(&self, a: &Way, b: &Way, time: f32, flash: f32) -> f32 {
        let mean = (self.beats.time(self.beats.ends) - self.beats.time(self.beats.from)) / (MOMENTS - 1) as f32;
        let mut sum = 0.;
        for s in 0..2 { if let (Some(x), Some(y)) = (a.arms[s], b.arms[s]) {
            let (d, e) = (y.ask.fist - x.ask.fist, y.elbow - x.elbow);
            sum += (d.dot(d) + e.dot(e) * ELBOWS) * HASTE / (time / mean).larger(0.25);
            let (h, g) = (&a.knot.habits[s], &b.knot.habits[s]);
            let round = h.round - g.round;
            sum += LEAPS * (1. - h.pole.norm().dot(g.pole.norm())) + round * round * TURNED;
            if let (Some(p), Some(q)) = (x.side, y.side) {
                // The square of the angle, near enough, against that of the angle there is time for.
                let turned = 2. * (1. - p.0 * q.0 - p.1 * q.1) / (SWIVELS * time * SWIVELS * time);
                sum += (turned * 0.1 + (turned - 0.6).larger(0.)) * flash;
            }
        } }
        let fast = (b.knot.trunk - a.knot.trunk).abs() / time;
        sum += (1. - a.edge.dot(b.edge)) * TURNED * 2.;
        sum + (fast / TRUNK_TURNS - 0.9).larger(0.) * WALL
    }

    /// One way at one of the moments that are searched.
    fn search(&mut self, i: usize, way: usize) {
        let knot = Knot { depth: depth(way % DEPTHS), back: BACKS[way / DEPTHS], ..self.bidden(4 * i) };
        let (asks, away) = self.laid(4 * i, &knot);
        let here = self.place(4 * i, &knot, &asks, away);
        // Where no hand can be there is no need to look how an elbow would like it.
        let (it, strain) = if here > HOPELESS { (self.way(knot, &away.1, [None; 2], [None; 2]), WALL * WALL) } else { self.afresh(knot, &away.1, asks) };
        let at = |i: usize| self.beats.time(self.plan.at[i]);
        let (mut best, mut whence) = (f32::MAX, 0);
        if i == 0 { best = self.across(&self.guard, &it, at(0) * APPROACH, ROUGH); }
        else { for (was, (before, sum)) in self.were.iter().enumerate() {
            let sum = sum + self.across(before, &it, at(2 * i) - at(2 * i - 2), ROUGH);
            if sum < best { (best, whence) = (sum, was); }
        } }
        self.now[way] = (it, best + here + strain);
        (self.from[i][way], self.knots[i][way]) = (whence, it.knot);
        if way + 1 < WAYS { self.stage = Stage::Search(i, way + 1); return; }
        self.were = self.now;
        if i + 1 < SEARCHED { self.stage = Stage::Search(i + 1, 0); return; }
        let mut way = (0..WAYS).fold(0, |best, k| if self.were[k].1 < self.were[best].1 { k } else { best });
        for i in (0..SEARCHED).rev() { self.plan.knots[2 * i] = self.knots[i][way]; way = self.from[i][way]; }
        self.halfway();
        self.stage = Stage::Swarm(0, 0);
    }
    /// One moment of a throw. Some ways are thrown aside alike at every moment, so that a whole path can move over, some each on its own, and
    /// two are what the moments beside it do.
    fn swarm(&mut self, round: usize, i: usize) {
        let time = |i: usize| self.beats.time(self.plan.at[i]);
        for way in 0..LANES {
            let here = self.plan.knots[i];
            let knot = match way {
                0 => here,
                1 => Knot { trunk: here.trunk, ..self.plan.knots[i.saturating_sub(1)] },
                2 => Knot { trunk: here.trunk, ..self.plan.knots[if i + 1 < MOMENTS { i + 1 } else { i }] },
                _ => self.thrown(i, &here, round, way),
            };
            let (it, cost) = self.stood(2 * i, &knot);
            let (mut best, mut whence) = (f32::MAX, 0);
            if i == 0 { best = self.between(&self.guard, &it, time(0) * APPROACH); }
            else { for (was, (before, sum)) in self.were[..LANES].iter().enumerate() {
                let sum = sum + self.between(before, &it, time(i) - time(i - 1));
                if sum < best { (best, whence) = (sum, was); }
            } }
            self.now[way] = (it, best + cost);
            (self.from[i][way], self.knots[i][way]) = (whence, knot);
        }
        self.were = self.now;
        if i + 1 < MOMENTS { self.stage = Stage::Swarm(round, i + 1); return; }
        let mut way = (0..LANES).fold(0, |best, k| if self.were[k].1 < self.were[best].1 { k } else { best });
        for i in (0..MOMENTS).rev() { self.plan.knots[i] = self.knots[i][way]; way = self.from[i][way]; }
        self.stage = if round + 1 < SWARMS { Stage::Swarm(round + 1, 0) } else { Stage::Smooth(0, 0) };
    }
    fn thrown(&self, i: usize, k: &Knot, round: usize, way: usize) -> Knot {
        let alike = way % 2 == 0;
        let mut dice = (round * 64 + way + if alike { 0 } else { (i + 1) * 4096 }) as u32 ^ 0x9e37_79b9;
        let mut roll = || { for _ in 0..2 { dice ^= dice << 13; dice ^= dice >> 17; dice ^= dice << 5; dice = dice.wrapping_mul(0x2545_f491); } (dice >> 8) as f32 / 8_388_608. - 1. };
        let far = [1., 0.5, 0.25, 0.1][way / 2 % 4] * (1. - 0.7 * round as f32 / SWARMS as f32);
        let mut by = |far: f32| { let (yes, x) = (roll(), roll()); if yes > 0. { 0. } else { x * far } };
        let mut k = *k;
        k.depth = (k.depth + by(0.12 * far)).larger(0.12).smaller(0.70);
        k.back = (k.back * (1. + by(0.5 * far))).larger(1.).smaller(5.);
        k.trunk += by(degrees(15.) * far);
        k.roll += by(degrees(90.) * far);
        for s in 0..2 { if self.tool.other.is_some() { k.up[s] += by(0.08 * far); } }
        let asks = self.laid(2 * i, &k).0;
        for s in 0..2 { if let Some((root, ask)) = asks[s] { k.habits[s] = k.habits[s].nudged(root, &ask, by(degrees(70.) * far), by(degrees(60.) * far)); } }
        k
    }
    /// The moments that were not searched lie between those that were.
    fn halfway(&mut self) { for i in 0..SEARCHED - 1 { self.plan.knots[2 * i + 1] = self.plan.knots[2 * i].toward(&self.plan.knots[2 * i + 2], 0.5); } }

    /// One moment looks at the ones before and after it, so that in the end everything goes round evenly.
    fn smooth(&mut self, round: usize, i: usize) {
        let p = &*self;
        let time = |a: usize, b: usize| p.beats.time(p.plan.at[b]) - p.beats.time(p.plan.at[a]);
        let before = i.checked_sub(1).map(|k| (p.stood(2 * k, &p.plan.knots[k]).0, time(k, i)));
        let after = Some(i + 1).filter(|&k| k < MOMENTS).map(|k| (p.stood(2 * k, &p.plan.knots[k]).0, time(i, k)));
        let whole = |k: &Knot| {
            let (it, mut cost) = p.stood(2 * i, k);
            match &before { Some((b, t)) => cost += p.between(b, &it, *t), None => cost += p.between(&p.guard, &it, p.beats.time(p.beats.from) * APPROACH) }
            if let Some((a, t)) = &after { cost += p.between(&it, a, *t); }
            // Halfway to the ones beside it no joint is to be past its end either.
            if let Some((b, _)) = &before { cost += p.stood(2 * i - 1, &b.knot.toward(k, 0.5)).1; }
            if let Some((a, _)) = &after { cost += p.stood(2 * i + 1, &k.toward(&a.knot, 0.5)).1; }
            cost
        };
        let mut steps = self.steps[i];
        let mut best = (whole(&p.plan.knots[i]), p.plan.knots[i]);
        for (free, step) in steps.iter_mut().enumerate() {
            let side = 1 - free % 2;
            if (free == 7 || free == 8) && p.tool.other.is_none() { continue; }
            if (3..9).contains(&free) && !(p.has[side] && (side == p.lead || p.tool.other.is_some())) { continue; }
            // Where it went last time it goes on.
            let mut helped = false;
            for by in [*step, -*step] {
                let mut k = best.1;
                match free {
                    0 => k.depth = (k.depth + by * 0.03).larger(0.12).smaller(0.70),
                    1 => k.back = (k.back * (1. + by * 0.15)).larger(1.).smaller(5.),
                    2 => k.trunk += by * degrees(4.),
                    9 => k.roll += by * degrees(12.),
                    7 | 8 => k.up[side] += by * 0.02,
                    _ => { let Some((root, ask)) = p.laid(2 * i, &k).0[side] else { continue; };
                        k.habits[side] = if free < 5 { k.habits[side].nudged(root, &ask, by * degrees(12.), 0.) } else { k.habits[side].nudged(root, &ask, 0., by * degrees(12.)) }; }
                }
                let cost = whole(&k);
                if cost < best.0 { best = (cost, k); *step = by * 1.3; helped = true; break; }
            }
            if !helped { *step *= 0.5; }
        }
        let knot = best.1;
        self.steps[i] = steps;
        self.plan.knots[i] = knot;
        self.stage = if i + 1 < MOMENTS { Stage::Smooth(round, i + 1) } else if round + 1 < SMOOTHED { Stage::Smooth(round + 1, 0) } else { Stage::Done };
    }
}
fn level(a: V, n: V) -> V { a - n * a.dot(n) }
/// How far a fist is out of the picture, one tile ahead.
fn hidden(V(x, y, z): V) -> f32 { let one = 1. / x.larger(0.05); ((y.abs() + HALF_FIST) * one - PICTURE.0).larger((z.abs() + HALF_FIST) * one - PICTURE.1).larger(0.) }
fn depth(d: usize) -> f32 { 0.20 + 0.08 * d as f32 }

impl Plan {
    /// All of it at once.
    pub fn of(tool: &Tool, stance: &Stance, blow: &Blow, beats: Beats, has: [bool; 2], line: impl Fn(f32) -> (Sight, V)) -> Plan {
        let mut p = Planning::new(tool, stance, blow, beats, has, line);
        while !p.work(64) {}
        p.plan
    }
    /// How it is held at that moment.
    pub fn at(&self, u: f32) -> Knot {
        let i = (1..MOMENTS - 1).find(|&i| u < self.at[i]).unwrap_or(MOMENTS - 1);
        let k = ((u - self.at[i - 1]) / (self.at[i] - self.at[i - 1])).larger(0.).smaller(1.);
        let (a, b) = (&self.knots[i - 1], &self.knots[i]);
        a.toward(b, k)
    }
}
