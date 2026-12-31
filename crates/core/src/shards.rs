//! What comes off the things that stand about, as it comes off: a piece with its own weight, middle, speed and spin, that
//! falls, knocks into whatever is there, breaks again if it lands hard, and lies. It is a `Lost` like a dropped sword, and
//! `lost.rs` keeps them all; here is how a stiff piece of something moves, and when one comes off.
//!
//! Joined-ness is asked only where something was cut: a flood from the feet through whoever holds whom. The smallest
//! pieces give way to the shard budget first. Laid roof grains stay in their bodies while they have nowhere to settle.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Blow, Body, Cut};
use crate::lost::Lost;
use crate::map::*;
use crate::nav;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{DT, ether::{CRUMBS, GRAINS_MAX}, shards::*, snow::LANDS, tossing::{STAR_FLIGHT, STAR_HARM, STAR_HIT_MIN}};
use crate::wounds::Strike;
use gem_matter::arms::Force;
use gem_matter::breaks::Breaks;
use gem_matter::{Figure, GRAIN, NONE, Part, Plan, R, Stuff, V, plan, yaw};

/// What a push has done to a thing that stood there: it takes it, turns over the edge of its foot so many radians a second, goes from
/// under what it holds up, or is off, so many tiles a second.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Push { Stands, Over(f32), Under, Goes(f32) }

mod cover;
mod roof_ray;
pub mod rubble;
mod settle;

/// Where a line first meets loose material, with a slot for a piece of laid roofing.
#[derive(Clone, Copy)]
pub(crate) struct ShardHit { pub piece: usize, pub along: f32, pub grain: Option<usize> }

/// Where a star first knocks into something hard, before it bounces off.
#[derive(Clone, Copy)]
struct StarStop { at: V, plane: V, normal: V, v: V, spin: V }

/// The stiff side of a `Lost`: what it weighs, how it resists being turned, and the few points of it that touch things.
#[derive(Clone)]
pub struct Shard {
    pub mass: f32, /// Its parts from its middle, before it turned; and how it has turned since.
    base: Vec<Part>, pub turn: R, /// What a push that turns it comes to, for each unit it weighs, in its own frame.
    ease: R, /// Its outermost points, and the box round all of it.
    hull: Vec<V>, lo: V, hi: V, /// The same in slices along its longest way (0 to 2), each as wide as it is there.
    cuts: Slices, pub(crate) reach: f32, /// Going over, and not off yet.
    hinge: Option<Hinge>, /// It has a foot in the ground, and stays.
    pub rooted: bool, /// Seconds it has hardly moved; how often it has broken already; seconds somebody has leant on it.
    still: f32, worn: u8, leant: f32, /// It has hit somebody on this way down.
    struck: bool, /// The player has set it going, and is not hurt by it.
    yours: bool, /// Those that broke off each other together lie in each other's way until they have come apart.
    kin: u32, /// It is about to break, from here: so much is broken in a step and no more, and the rest waits its turn.
    due: Option<V>, /// How fast it was going there.
    hard: f32, pub of: Stuff, /// What it weighs against how hard it is to get going: 1, but for what has light stone in it, and less than 0 falls upwards.
    pub falls: f32, /// How far off its middle that pulls: whatever is lightest comes up. Nothing, where all of it falls one way.
    pub(crate) heavy: V, /// It is a chain, and holds something; and so many chains hold it.
    pub(crate) tie: Option<crate::aloft::Tie>, pub moored: u8, /// What lies on it, if it would rise without: which, what that weighs, and where on it.
    pub(crate) laden: Vec<(u32, f32, V)>,
    /// It is a thing that lies about to be taken: its place in `floor.things`. See `lying`.
    pub goods: Option<usize>,
}
crate::pack::pack!(Shard { mass, base, turn, ease, hull, lo, hi, cuts, reach, hinge, rooted, still, worn, leant, struck, yours, kin, due, hard, of, goods, falls, heavy, tie, moored, laden });
/// A tree with the last of its trunk under it: it turns about that, slowly at first.
#[derive(Clone, Copy)]
struct Hinge { at: V, axis: V, far: f32, lean: f32, v: f32, /// Seconds until its foot is ground away. Till then only as much of its weight tips it as that has let go of.
    foot: f32 }
crate::pack::pack!(Hinge { at, axis, far, lean, v, foot });
/// So many boxes one behind the other are near enough to the shape of anything here: a pillar has a foot, a shaft and a head.
#[derive(Clone, Copy)]
pub(crate) struct Slices { along: usize, of: [(V, V); SLICES] }
crate::pack::pack!(Slices { along, of });
const SLICES: usize = 5;
fn part(v: V, k: usize) -> f32 { [v.0, v.1, v.2][k] }
/// Something for a piece to knock into, its foot on the ground `g` high.
#[derive(Clone, Copy)]
pub(crate) struct Block { id: u32, thing: Option<usize>, at: V, turn: R, cuts: Slices, reach: f32, v: V, g: f32, kin: u32, rubs: f32 }
#[derive(Clone, Copy)]
enum Surface { Rock, Ground, Deck, Fixture(usize), Shard(u32) }
struct Touch { r: V, n: V, deep: f32, jn: f32, back: f32, v: V, surface: Surface, rubs: f32 }
struct Landed { at: V, ground: f32, speed: f32, normal: V, surface: Surface }

pub(crate) const G: f32 = 14.;
/// A grain of something made of bigger ones weighs so much more, and of finer ones so much less. What is carried weighs less only by
/// the face it covers: it was made finer to be looked at from near, and is no lighter for that.
fn harm_of_shard(mass: f32, speed: f32) -> i32 { ((mass / WHOLE).sqrt() * speed * 1.6).round().clamp(1., 8.) as i32 }
fn big(f: Figure, p: &Plan) -> f32 { let k = p.grain / GRAIN; if k < 1. && gem_matter::carried(f) { k * k } else { k.raised(3) } }
/// A turn about an axis, `s` seconds of `spin`.
fn turned(spin: V, s: f32) -> R {
    let a = spin.len() * s;
    let (n, (s, c)) = (spin.norm(), a.sine_cosine());
    let of = |p: V| p * c + n.cross(p) * s + n * (n.dot(p) * (1. - c));
    R(of(V(1., 0., 0.)), of(V(0., 1., 0.)), of(V(0., 0., 1.)))
}
/// A rotation that many turns have worn is one again.
fn square(r: R) -> R { let a = r.0.norm(); let b = (r.1 - a * a.dot(r.1)).norm(); R(a, b, a.cross(b)) }
fn each(a: V, b: V, f: fn(f32, f32) -> f32) -> V { V(f(a.0, b.0), f(a.1, b.1), f(a.2, b.2)) }
/// Where every place of a body is; only of those that are held is it asked.
fn spot(p: &Plan, parts: &[Part], i: usize) -> V { let s = &p.slots[i]; parts[s.part as usize].put(s.at) }
pub(crate) fn held(b: &Body) -> impl Iterator<Item = usize> + Clone + '_ { (0..b.skin.len()).filter(|i| b.skin[*i].held) }
/// The other way round of a matrix that is the same across its diagonal.
fn undone(m: R) -> R {
    let (a, b, c) = (m.1.cross(m.2), m.2.cross(m.0), m.0.cross(m.1));
    let k = 1. / m.0.dot(a).larger(1e-6);
    R(a * k, b * k, c * k)
}

impl Shard {
    /// Works out how what is held of a body moves, posed as `parts` says. `frame`: how the thing it is of stood.
    pub(crate) fn of(f: Figure, b: &Body, held: &[usize], parts: &[Part], frame: R) -> Option<(Shard, V)> {
        let p = plan(f);
        // Every grain is gone through once for each of three things, and a falling hall has many thousands: so nothing is asked twice.
        let big = big(f, p);
        // Leaves give way: a crown lies on its boughs. What is nothing but leaves lies on those.
        let leafy = held.iter().all(|i| p.slots[*i].thin);
        let mut at: Vec<(V, f32, bool)> = Vec::with_capacity(held.len());
        let (mut mid, mut mass, mut up) = (V::default(), 0., 0.);
        for &i in held {
            let s = b.skin[i].stuff;
            let w = big * s.heft() * if p.slots[i].core { CORE_WEIGHS } else { 1. };
            let q = spot(p, parts, i);
            (mid, mass) = (mid + q * w, mass + w);
            if s.rises() { up += w; }
            at.push((q, w, leafy || !p.slots[i].thin));
        }
        if mass <= 0. { return None; }
        let mid = mid * (1. / mass);
        let (mut lo, mut hi, mut reach) = (V(9., 9., 9.), V(-9., -9., -9.), 0f32);
        let (mut d, mut e, mut heavy) = (V::default(), V::default(), V::default());
        for (&i, (q, w, firm)) in held.iter().zip(&mut at) {
            let (r, w) = (frame.back(*q - mid), *w);
            *q = r;
            // All of it is balanced about its middle: what rises pulls the other way, and so counts twice.
            if b.skin[i].stuff.rises() { heavy = heavy - r * (2. * w); }
            // A grain is not a point, or a splinter would spin for nothing.
            let rr = r.0 * r.0 + r.1 * r.1 + r.2 * r.2 + 0.004;
            d = V(d.0 + (rr - r.0 * r.0) * w, d.1 + (rr - r.1 * r.1) * w, d.2 + (rr - r.2 * r.2) * w);
            e = V(e.0 - r.0 * r.1 * w, e.1 - r.0 * r.2 * w, e.2 - r.1 * r.2 * w);
            if *firm { (lo, hi, reach) = (V(lo.0.smaller(r.0), lo.1.smaller(r.1), lo.2.smaller(r.2)), V(hi.0.larger(r.0), hi.1.larger(r.1), hi.2.larger(r.2)), reach.larger(rr)); }
        }
        let m = R(V(d.0, e.0, e.1), V(e.0, d.1, e.2), V(e.1, e.2, d.2));
        let long = hi - lo;
        let along = if long.2 >= long.0.larger(long.1) { 2 } else if long.0 >= long.1 { 0 } else { 1 };
        let mut of = [(V(9., 9., 9.), V(-9., -9., -9.)); SLICES];
        // Of every slice, the furthest out to each side: nothing else can be the outermost of anything.
        let mut rim = [(-1f32, V::default()); SLICES * 4 * 8];
        for (r, ..) in at.into_iter().filter(|q| q.2) {
            let u = (part(r, along) - part(lo, along)) / part(long, along).larger(GRAIN);
            let c = &mut of[((u * SLICES as f32) as usize).smaller(SLICES - 1)];
            *c = (each(c.0, r, Alike::smaller), each(c.1, r, Alike::larger));
            let (a, b) = (part(r, (along + 1) % 3), part(r, (along + 2) % 3));
            let e = &mut rim[((u * (SLICES * 4) as f32) as usize).smaller(SLICES * 4 - 1) * 8 + (a > 0.) as usize + 2 * (b > 0.) as usize + 4 * (a.abs() > b.abs()) as usize];
            if a * a + b * b > e.0 { *e = (a * a + b * b, r); }
        }
        let mut hull = [(f32::MIN, V::default()); WAYS];
        for (k, h) in hull.iter_mut().enumerate() { let w = way(k); for (_, r) in rim.iter().filter(|e| e.0 >= 0.) { let d = w.dot(*r); if d > h.0 { *h = (d, *r); } } }
        let k = 1. / mass;
        let mut far: Vec<V> = vec![];
        for (_, h) in hull { if far.iter().all(|o| (*o - h).len() > GRAIN * 1.5) { far.push(h); } }
        if f == Figure::RoofTile {
            // The outside points can miss a piece of furniture directly under the middle of a slab.
            let side = gem_matter::ROOF_TILE_SIDE;
            for y in ROOF_FEET { for x in ROOF_FEET {
                if let Some(i) = (0..gem_matter::ROOF_TILE_LAYERS).map(|z| (z * side + y) * side + x)
                    .find(|&i| b.skin[i].held) {
                    let r = frame.back(spot(p, parts, i) - mid);
                    if far.iter().all(|q| (*q - r).len() > GRAIN * 1.5) { far.push(r); }
                }
            } }
        }
        let base = parts.iter().map(|q| Part { at: frame.back(q.at - mid), turn: R(frame.back(q.turn.0), frame.back(q.turn.1), frame.back(q.turn.2)) }).collect();
        Some((Shard { mass, base, turn: frame, ease: undone(R(m.0 * k, m.1 * k, m.2 * k)), hull: far, lo, hi, cuts: Slices { along, of }, reach: reach.sqrt(), hinge: None, rooted: false, still: 0., worn: 0, leant: 0., struck: false, yours: false, kin: 0, due: None, hard: 0., of: b.mostly(f), goods: None, falls: 1. - 2. * up * k, heavy: heavy * k, tie: None, moored: 0, laden: vec![] }, mid))
    }
    /// It strikes nobody until it has lain.
    pub(crate) fn spares(&mut self) { self.struck = true; }
    /// The player threw it: it is their blow, and does not fall on them.
    pub(crate) fn sent_by_you(&mut self) { self.yours = true; }
    /// The fastest it has come down on anything since it was set going, in tiles a second, straight on.
    pub(crate) fn landed(&self) -> f32 { self.hard }
    /// Whatever happens to it, it stays whole and is there.
    fn keeps(&self) -> bool { self.goods.is_some() }
    /// Where it is on its way down: going over, about to break, or one of several that broke off together.
    /// Nothing ties it to where it is, and it is no thing of the floor's.
    pub(crate) fn goes_free(&self) -> bool { self.hinge.is_none() && !self.rooted && self.tie.is_none() && self.moored == 0 && self.laden.is_empty() && self.goods.is_none() }
    pub fn stage(&self) -> [bool; 3] { [self.hinge.is_some(), self.due.is_some(), self.kin != 0] }
    /// Whether a save may say this of what `l` is.
    pub(crate) fn sane(&self, l: &Lost) -> bool {
        let small = |v: &V| v.0.abs().larger(v.1.abs()).larger(v.2.abs()) < 100.;
        let R(a, b, c) = self.turn;
        let feet = if l.figure == Figure::RoofTile { ROOF_FEET.len() * ROOF_FEET.len() } else { 0 };
        self.mass > 0. && self.falls.abs() <= 1.01 && small(&self.heavy) && self.laden.iter().all(|q| q.1 >= 0. && small(&q.2)) && self.tie.is_none_or(|t| small(&(t.at - l.at)) && small(&(t.end - l.at))) && self.base.len() == l.parts.len() && self.cuts.along < 3 && !self.hull.is_empty() && self.hull.len() <= WAYS + feet && self.hull.iter().all(small)
            && [a, b, c].iter().all(|v| (v.len() - 1.).abs() < 0.1) && self.hinge.as_ref().is_none_or(|h| small(&(h.at - l.at)) && (h.axis.len() - 1.).abs() < 0.1 && h.far < 100. && h.v.abs() < 1e4 && h.lean.abs() < 100.) && self.due.is_none_or(|d| small(&(d - l.at)))
            && self.reach < 100. && l.at.2.abs() < 1e4 && l.v.len() < 1e4 && l.spin.len() < 1e4
    }
    /// What a push of `j` at its edge does to how it turns.
    /// It hangs by nothing any more, so all of it is where it is.
    pub(crate) fn hinge_free(&self) -> bool { self.hinge.is_none() }
    pub fn far(&self) -> f32 { self.reach }
    pub(crate) fn woken(&mut self) { if !self.rooted { self.still = 0.; } }
    fn yields(&self, j: V) -> V { self.turn.go(self.ease.go(self.turn.back(j))) }
    pub(crate) fn wakes(&mut self) { self.still = 0.; }
    /// How hard it pulls down with all that lies on it, against how much there is of it: 1, but for what has light stone in it.
    fn pull(&self) -> f32 { let (load, stuff) = self.laden.iter().fold((self.falls * self.mass, self.mass), |a, q| (a.0 + q.1, a.1 + q.1.abs())); load / stuff }
    /// Whether it goes up with all that lies on it, and `id` is some of that.
    pub fn carries(&self, id: u32) -> bool { self.pull() < 0. && self.laden.iter().any(|q| q.0 == id) }
    /// How a push at its edge turns it.
    pub(crate) fn turns(&self, j: V) -> V { self.yields(j) }
    /// How high the top of it is over its middle.
    fn top(&self) -> f32 { self.hull.iter().map(|h| self.turn.go(*h).2).fold(0., Alike::larger) }
    /// And how low the foot of it is under that.
    fn foot(&self) -> f32 { self.hull.iter().map(|h| -self.turn.go(*h).2).fold(0., Alike::larger) }
    fn block(&self, id: u32, at: V, v: V, g: f32) -> Block { Block { id, thing: None, at, turn: self.turn, cuts: self.cuts, reach: self.reach, v, g, kin: self.kin, rubs: if self.rooted && self.of.breaks() == Breaks::Splinters { SLIPS } else { RUBS } } }
}
/// So many ways to look for its outermost points in: the six straight ones, and the rest spread evenly round.
const WAYS: usize = 54;
const ROOF_FEET: [usize; 3] = {
    let side = gem_matter::ROOF_TILE_SIDE;
    [side / 6, side / 2, side * 5 / 6]
};
fn way(k: usize) -> V {
    if k < 6 { let s = if k % 2 == 0 { 1. } else { -1. }; return [V(s, 0., 0.), V(0., s, 0.), V(0., 0., s)][k / 2]; }
    let (n, k) = ((WAYS - 6) as f32, (k - 6) as f32);
    let z = 1. - (2. * k + 1.) / n;
    let (s, c) = (k * 2.399_963).sine_cosine();
    let r = (1. - z * z).sqrt();
    V(r * c, r * s, z)
}
impl Slices {
    /// Of a thing that stands, as much as there is of it. A slice with nothing in it holds nothing.
    fn standing(f: Figure, b: &Body) -> Slices {
        let (p, mut parts) = (plan(f), vec![]);
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let mut of = [(V(9., 9., 9.), V(-9., -9., -9.)); SLICES];
        for i in held(b) { let q = spot(p, &parts, i); let c = &mut of[((q.2 / p.size.1 * SLICES as f32).larger(0.) as usize).smaller(SLICES - 1)]; *c = (each(c.0, q, Alike::smaller), each(c.1, q, Alike::larger)); }
        Slices { along: 2, of }
    }
}
/// What is asked of two that are in each other: the outermost points of one, how much of it falls, and which way it pulls with all
/// that lies on it.
struct Edge { hull: Vec<V>, falls: f32, pull: f32 }
impl Block {
    /// How deep inside it a point is, and the shortest way out.
    fn holds(&self, p: V) -> Option<(f32, V)> {
        let q = p - self.at;
        if q.dot(q) > self.reach * self.reach { return None; }
        let q = self.turn.back(q);
        let inside = |s: usize, q: V| { let (a, b) = (q - self.cuts.of[s].0, self.cuts.of[s].1 - q); a.0.smaller(a.1).smaller(a.2).smaller(b.0).smaller(b.1).smaller(b.2) > 0. };
        let s = (0..SLICES).find(|s| inside(*s, q))?;
        let (a, b) = (q - self.cuts.of[s].0, self.cuts.of[s].1 - q);
        let ways = [(a.0, -self.turn.0), (b.0, self.turn.0), (a.1, -self.turn.1), (b.1, self.turn.1), (a.2, -self.turn.2), (b.2, self.turn.2)];
        // Out of one slice and into the next is not out.
        let blocked = |k: usize| k / 2 == self.cuts.along && {
            let d = ways[k].0 + GRAIN * 1.5;
            let to = q + [V(-d, 0., 0.), V(d, 0., 0.), V(0., -d, 0.), V(0., d, 0.), V(0., 0., -d), V(0., 0., d)][k];
            (0..SLICES).any(|o| inside(o, to))
        };
        (0..6).filter(|k| !blocked(*k)).map(|k| ways[k]).min_by(|a, b| a.0.against(&b.0))
    }
    /// Whether any of the points `hull` of `o` is in this one and gets out of it upwards.
    fn lifts(&self, o: &Block, hull: &[V]) -> bool { hull.iter().any(|q| self.holds(o.at + o.turn.go(*q) + V(0., 0., o.g - self.g)).is_some_and(|(_, n)| n.2 > 0.3)) }
    /// Of two that got into each other so that each would lift the other, the lower one lies under it and is not lifted: or both
    /// would go up together with nothing under them.
    fn bears(&self, hull: &[V], o: &Block, its: &[V]) -> bool { (self.at.2 + self.g, self.id) < (o.at.2 + o.g, o.id) && o.lifts(self, hull) && self.lifts(o, its) }
    /// Whether this one, that goes up, has got into one that goes down and is the higher of the two already: they are on their way
    /// out of each other, and neither keeps the other.
    fn past(&self, hull: &[V], o: &Block, its: &[V]) -> bool {
        let has = |a: &Block, b: &Block, hull: &[V]| hull.iter().any(|q| a.holds(b.at + b.turn.go(*q) + V(0., 0., b.g - a.g)).is_some());
        self.at.2 + self.g > o.at.2 + o.g && has(o, self, hull) && has(self, o, its)
    }
}
impl Lost {
    /// It moves no more, until somebody wakes it.
    pub(crate) fn lies(&mut self) {
        (self.rests, self.v, self.spin, self.t) = (true, V::default(), V::default(), 0.);
        if let Some(s) = &mut self.shard { (s.struck, s.yours) = (false, false); }
    }
    /// Its place in `floor.things`, if it is one of those that lie about to be taken.
    pub fn goods(&self) -> Option<usize> { self.shard.as_ref()?.goods }
    /// A chain from one place to another: straight if it is as far as it is long, and else as slack as it must be. Each link by itself.
    pub(crate) fn links(&mut self, at: V, to: V) {
        use gem_matter::{aim, aloft::{CHAIN, LINKS, LINK_PARTS}};
        let Some(s) = &mut self.shard else { return };
        let (far, edge) = (to - at, V(1., 0., 0.));
        (s.turn, self.at) = (aim(far, edge), at + far * 0.5);
        let c = far.len().larger(0.05);
        let hangs = V(0., 0., -1.) - far.norm() * -far.norm().2;
        let sag = hangs.norm() * if hangs.len() < 0.05 { 0. } else { (c * (CHAIN - c).larger(0.)).sqrt() * std::f32::consts::FRAC_2_PI };
        let on = |u: f32| { let q = at + far * u + sag * (u * std::f32::consts::PI).sine(); V(q.0, q.1, q.2.larger(GRAIN * 0.5)) };
        gem_matter::pose(self.figure, gem_matter::Act::Idle, 0., &mut self.parts);
        for (i, q) in self.parts.iter_mut().enumerate() {
            let k = (i / LINK_PARTS).smaller(LINKS - 1) as f32;
            // The bolt stays as it was driven in.
            if i >= LINKS * LINK_PARTS { q.at = q.at + at; continue; }
            let (a, b) = (on(k / LINKS as f32), on((k + 1.) / LINKS as f32));
            let r = aim(b - a, edge);
            *q = Part { at: a + r.go(q.at - V(0., 0., k * CHAIN / LINKS as f32)), turn: r.then(q.turn) };
        }
        let (t, mid) = (s.turn, self.at);
        for (b, q) in s.base.iter_mut().zip(&self.parts) { *b = Part { at: t.back(q.at - mid), turn: R(t.back(q.turn.0), t.back(q.turn.1), t.back(q.turn.2)) }; }
    }
    fn poses(&mut self) { let at = self.at; if let Some(s) = &self.shard { for (p, b) in self.parts.iter_mut().zip(&s.base) { *p = Part { at: at + s.turn.go(b.at), turn: s.turn.then(b.turn) }; } } }
}

/// What hangs together of `of`, in heaps, the biggest first; those at the same size in the order of their places.
fn heaps(p: &Plan, of: &[usize]) -> Vec<Vec<usize>> {
    let mut on = vec![false; p.slots.len()];
    for i in of { on[*i] = true; }
    let mut out: Vec<Vec<usize>> = vec![];
    for &i in of {
        if !std::mem::take(&mut on[i]) { continue; }
        let (mut heap, mut k) = (vec![i], 0);
        while k < heap.len() { for n in p.near[heap[k]] { if n != NONE && std::mem::take(&mut on[n as usize]) { heap.push(n as usize); } } k += 1; }
        out.push(heap);
    }
    out.sort_by_key(|h| (std::cmp::Reverse(h.len()), h[0]));
    out
}
/// Where what stands is nearest to going, and how near.
#[derive(Clone, Copy, Debug)]
pub struct Weak { /// How much of what it bears there is asked of it: over 1 it goes. How much of its narrowest place is left.
    pub share: f32, pub left: f32, /// How high, the middle of what is left there, how far that reaches, and which way the rest goes.
    neck: (f32, V, f32), to: V, /// How far all that is over it lies out from where the middle of that place was when it was whole, against how wide that was.
    out: V }
const ROW: f32 = GRAIN * 2.5;
/// What a slice of a thing bears pressed and pulled, how many grains it has, where they are and how far spread, and what they weigh.
#[derive(Clone, Copy, Default)]
struct Slice { pressed: f32, pulled: f32, n: f32, mid: V, wide: V, weighs: f32, over: V }
/// How much of what it bears is asked of each slice of a thing that stands on a floor, with places at `at`: `roof` times what
/// it was made to have on its head, and a blow that would bend it so much. Its grains say all of it. What is over a slice
/// presses on it, the more on one side the further that lies from its middle; and once it lies far enough out, or something
/// knocks against it, the other side is pulled, and holds as its stuff does. What it was made to carry when it was whole that
/// it carries: a crooked tree stands until somebody cuts it.
fn strained(p: &Plan, b: &Body, at: &[V], roof: f32, knock: f32) -> (Vec<f32>, Weak) {
    let (big, row) = ((p.grain / GRAIN).larger(1.), row_of(p));
    let top = at.iter().zip(&b.skin).filter(|q| q.1.held).map(|q| q.0.2).fold(0., Alike::larger);
    let high = at.iter().map(|q| q.2).fold(top, Alike::larger);
    let (mut made, mut is) = (vec![Slice::default(); (high / row) as usize + 1], vec![Slice::default(); (high / row) as usize + 1]);
    for (i, s) in b.skin.iter().enumerate() {
        let (q, k) = (at[i], if p.slots[i].core { CORE_WEIGHS } else { 1. });
        let add = |r: &mut Slice, stuff: Stuff, (pressed, pulled): (f32, f32)| {
            // Bigger grains carry by their face and weigh by all of them.
            let (w, k2) = (stuff.weighs() * k * big.raised(3), k * big * big);
            *r = Slice { pressed: r.pressed + pressed * k2, pulled: r.pulled + pulled * k2, n: r.n + k, mid: r.mid + q * k, wide: r.wide + V(q.0 * q.0, q.1 * q.1, 0.) * k, weighs: r.weighs + w, over: r.over + q * w };
        };
        let r = (q.2 / row).larger(0.) as usize;
        add(&mut made[r], p.slots[i].stuff, p.slots[i].stuff.holds(0, 0));
        if s.held { add(&mut is[r], s.stuff, s.stuff.holds(s.heat, s.frail)); }
    }
    // It was made for what its narrowest place bears; its cap and its foot are not that.
    let shaft = made.iter().zip(&is).enumerate().filter(|(k, (m, _))| *k > 0 && m.pressed > 0. && (*k as f32 + 1.) * row < top * 0.85);
    let (narrow, left) = shaft.fold((f32::MAX, 1f32), |a, (_, (m, r))| (a.0.smaller(m.pressed), a.1.smaller(r.pressed / m.pressed)));
    // The roof lies on the middle of its head, wherever that was.
    let load = if narrow < f32::MAX { crate::tuning::frame::SAFE * narrow } else { 0. };
    let head = { let (n, m) = at.iter().fold((0., V::default()), |a, q| (a.0 + 1., a.1 + *q)); m * (1. / Alike::larger(n, 1.)) };
    let bore = asked(&made, row, load * roof.smaller(1.), head, 0.).0;
    let (mut out, how) = asked(&is, row, load * roof, head, knock);
    let mut worst = Weak { share: 0., left, neck: (0., V::default(), 0.), to: V::default(), out: V::default() };
    let frays = frayed(p, b, at, row, out.len());
    let mut goes = 0;
    for (k, s) in out.iter_mut().enumerate() {
        *s /= (bore[k] * LEANS_ON).larger(1.);
        *s = s.larger(frays[k]);
        if *s > worst.share { (worst.share, worst.neck, worst.to, goes) = (*s, how[k].0, how[k].1, k); }
    }
    // A notch moves the middle of what is left, but not the weight over it.
    if worst.share > 0. {
        let (up, over) = is[goes + 1..].iter().fold((0., V::default()), |a, r| (a.0 + r.weighs, a.1 + r.over));
        let m = made[goes];
        let (mid, wide) = (m.mid * (1. / m.n), ((m.wide.0 + m.wide.1) / m.n - (m.mid * (1. / m.n)).0.raised(2) - (m.mid * (1. / m.n)).1.raised(2)).larger(GRAIN * GRAIN).sqrt());
        if up > 0. { let o = over * (1. / up) - mid; worst.out = V(o.0, o.1, 0.) * (1. / wide); }
    }
    (out, worst)
}
/// A lid does not hang by a splinter, nor a head by a sliver of its neck: how much is asked of every slice that has a
/// layer of grains in it of which less than half is left, with something over it; over 1 where that is next to nothing. By the layer, for a blade makes a slit.
fn frayed(p: &Plan, b: &Body, at: &[V], row: f32, n: usize) -> Vec<f32> {
    let g = p.grain.larger(GRAIN);
    let mut of = vec![(0f32, 0f32, 0f32); (n as f32 * row / g) as usize + 2];
    for (i, s) in b.skin.iter().enumerate() {
        let (l, k) = (&mut of[(at[i].2 / g).larger(0.) as usize], if p.slots[i].core { CORE_WEIGHS } else { 1. });
        l.0 += k;
        if s.held { (l.1, l.2) = (l.1 + k, l.2 + k * s.stuff.weighs()); }
    }
    let all: f32 = of.iter().map(|l| l.2).sum();
    let (mut out, mut up) = (vec![0f32; n], 0.);
    for (k, l) in of.iter().enumerate().rev() {
        let left = l.1 / l.0.larger(1.);
        // One with nothing in it at all is only how the grains lie.
        if k > 1 && l.1 > 0. && left < 0.5 && up > all * FRAYED.1 { let r = &mut out[((k as f32 + 0.5) * g / row) as usize]; *r = r.larger(FRAYED.0 / left); }
        up += l.2;
    }
    out
}
fn row_of(p: &Plan) -> f32 { ROW * (p.grain / GRAIN).larger(1.) }
/// Of every slice, from the top down: how much of what it bears is asked of it, where it would give, and which way.
#[allow(clippy::type_complexity)]
fn asked(rows: &[Slice], row: f32, load: f32, head: V, knock: f32) -> (Vec<f32>, Vec<((f32, V, f32), V)>) {
    let all: f32 = rows.iter().map(|r| r.weighs.abs()).sum();
    let (mut out, mut how) = (vec![0.; rows.len()], vec![((0., V::default(), 0.), V::default()); rows.len()]);
    let (mut up, mut over) = (0., V::default());
    for k in (0..rows.len()).rev() {
        let r = rows[k];
        if r.n == 0. { continue; }
        // What stands on the floor is held by all of that, unless it pulls upwards; next to nothing over it is held by whatever there is.
        if k > 0 || up + r.weighs < 0. {
            let mid = r.mid * (1. / r.n);
            let wide = V((r.wide.0 / r.n - mid.0 * mid.0).larger(0.).sqrt(), (r.wide.1 / r.n - mid.1 * mid.1).larger(0.).sqrt(), 0.);
            // Its own weight leans freely. The roof holds the head it lies on where it is, and bends it by half.
            let (own, lies) = (over - mid * up, head - mid);
            let off = V(own.0 + lies.0 * load * HELD, own.1 + lies.1 * load * HELD, 0.);
            let to = off.norm();
            let reach = V(to.0 * wide.0, to.1 * wide.1, 0.).len().larger(GRAIN * 0.5);
            let (n, bends) = (up + load, off.len() / reach);
            // A knock takes whatever way it is thinnest.
            let knocked = knock / (wide.0.smaller(wide.1).larger(GRAIN * 0.5) / GRAIN);
            if up.abs() > all * TRIFLE { out[k] = ((n + bends) / r.pressed).larger((bends + knocked - n) / r.pulled).larger(0.); }
            how[k] = (((k as f32 + 0.5) * row, mid, reach), to);
        }
        over = over + r.over;
        up += r.weighs;
    }
    (out, how)
}
/// The same for every grain of a figure as it stands: for a lens.
pub fn strains(f: Figure, b: &Body, roof: f32) -> Vec<f32> {
    let (p, mut parts) = (plan(f), vec![]);
    gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
    let at: Vec<V> = (0..p.slots.len()).map(|i| spot(p, &parts, i)).collect();
    if hangs(f) { return vec![0.; at.len()]; }
    if crate::boughs::has(p) { let by = crate::boughs::asked(p, b, &parts, &at, row_of(p), 0.).0; return p.of.iter().map(|s| by[*s as usize]).collect(); }
    let rows = strained(p, b, &at, roof, 0.).0;
    at.iter().map(|q| rows.get((q.2 / row_of(p)).larger(0.) as usize).copied().unwrap_or(0.)).collect()
}

/// How many grains a point of harm takes out of a thing, before what they cost is counted. It is so much stuff whatever is struck, so of
/// bigger grains it is fewer; and of what is small it is no more than a share.
pub(crate) fn bites(f: Figure, all: f32) -> f32 { (BITE / (plan(f).grain / GRAIN).larger(1.).raised(3)).smaller(BITE_MOST * all) }
/// What one weighs when whole, in grains of stone: the ones inside of what is solid stand for more than themselves.
pub fn made_weight(f: Figure) -> f32 { let p = plan(f); big(f, p) * p.slots.iter().map(|s| s.stuff.weighs() * if s.core { CORE_WEIGHS } else { 1. }).sum::<f32>() }
/// And what is left of one.
pub fn weight(f: Figure, b: &Body) -> f32 { let p = plan(f); big(f, p) * held(b).map(|i| b.skin[i].stuff.weighs() * if p.slots[i].core { CORE_WEIGHS } else { 1. }).sum::<f32>() }
/// The same of only those of its grains that are over a place.
pub(crate) fn weight_over(f: Figure, b: &Body, parts: &[Part], on: impl Fn(f32, f32) -> bool) -> f32 {
    let p = plan(f);
    big(f, p) * held(b).filter(|&i| { let at = spot(p, parts, i); on(at.0, at.1) }).map(|i| b.skin[i].stuff.weighs() * if p.slots[i].core { CORE_WEIGHS } else { 1. }).sum::<f32>()
}
/// The same for one that has no body of its own yet.
pub fn whole(f: Figure) -> f32 { let p = plan(f); big(f, p) * p.slots.iter().map(|s| s.stuff.weighs() * if s.core { CORE_WEIGHS } else { 1. }).sum::<f32>() }

impl World {
    fn dice(&self, id: u32) -> Rng { Rng::named(self.seed ^ id.wrapping_mul(0x9e37_79b1), "shard") }
    /// Some of these places as loose crumbs, thrown about `v`; the rest are only seen to fly.
    fn crumbs(&mut self, b: &mut Body, p: &Plan, parts: &[Part], of: &[usize], v: V, share: f32) {
        let Some(first) = of.first() else { return };
        let mid = spot(p, parts, *first);
        let within = self.within(mid.0, mid.1);
        let mut unkept = crate::flakes::Tally::default();
        for &i in of {
            let s = b.drop(&p.slots[i], i);
            let w = |k: usize| ((i as u32 ^ (k as u32) << 13).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536.;
            if s.worth <= 0. && w(1) > share { unkept.add(&s); continue; }
            let at = spot(p, parts, i);
            let (x, y) = self.home(at.0, at.1, at.2, within);
            self.free(s.loose(x, y, at.2.larger(GRAIN * 0.5), (v.0 + w(2) * 1.6 - 0.8, v.1 + w(3) * 1.6 - 0.8, v.2 + w(4) * 1.4), false));
        }
        self.off_all(&unkept, (mid.0, mid.1, mid.2), (v.0, v.1, v.2 + 0.6));
    }
    /// These places of a body are a piece by themselves from now on. None if there is too little of it to be one.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cast(&mut self, f: Figure, b: &mut Body, parts: &[Part], frame: R, of: &[usize], v: V, spin: V, worn: u8) -> Option<usize> {
        let p = plan(f);
        if of.len() < LEAST {
            if f != Figure::RoofTile { self.crumbs(b, p, parts, of, v, 1.); return None; }
            if of.len() <= self.splinter_room() as usize && of.iter().all(|&i| b.skin[i].worth == 0.) {
                self.roof_chips(b, p, parts, of, v);
                return None;
            }
        }
        let mut body = Body::of(f, false, 0);
        for &i in of { let s = b.drop(&p.slots[i], i); body.put(p, i, s); body.inherits(b, i); if s.heat > gem_matter::bank::ALIGHT { body.light(i); } }
        self.cast_body(f, body, parts.to_vec(), frame, of, v, spin, worn)
    }

    #[allow(clippy::too_many_arguments)]
    fn cast_body(&mut self, f: Figure, body: Body, parts: Vec<Part>, frame: R, of: &[usize], v: V, spin: V, worn: u8) -> Option<usize> {
        let (mut s, mid) = Shard::of(f, &body, of, &parts, frame)?;
        s.worn = worn;
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        // What is a big thing hardly minds a blow that sends a small one flying.
        let k = (LIGHT / s.mass).clamp(0.12, 1.);
        self.lost.push(Lost { id, figure: f, body, parts, at: mid, v: V(v.0 * k, v.1 * k, v.2 * k), spin: spin * k, rests: false, t: 0., owner: u32::MAX, suit: None, shard: Some(Box::new(s)), wear: None, limp: None });
        Some(self.lost.len() - 1)
    }

    /// A loose thing on its way, all of it in one piece.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn goods_cast(&mut self, i: usize, figure: Figure, body: Body, parts: Vec<Part>, turn: R, v: V, spin: V) -> bool {
        let all: Vec<usize> = held(&body).collect();
        let Some((mut s, at)) = Shard::of(figure, &body, &all, &parts, turn) else { return false };
        s.goods = Some(i);
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure, body, parts, at, v, spin, rests: false, t: 0., owner: u32::MAX, suit: None, shard: Some(Box::new(s)), wear: None, limp: None });
        true
    }

    /// What is not joined to any place of a body that `held_by` says is held comes away from it, in pieces. It lies as
    /// `sim.pose` has it, part by part; `frame` is only which way a piece is measured.
    pub(crate) fn comes_off(&mut self, f: Figure, b: &mut Body, frame: R, push: V, held_by: impl Fn(usize) -> bool) {
        let parts = std::mem::take(&mut self.sim.pose);
        let all: Vec<usize> = held(b).collect();
        for heap in heaps(plan(f), &all) { if !heap.iter().any(|i| held_by(*i)) { self.sent(f, b, &parts, frame, &heap, push, 0); } }
        self.sim.pose = parts;
    }
    /// What is no longer joined to the ground comes away from `b`, and nobody asks whether the rest still carries itself.
    /// What stood on the ground when it was whole stands on it; what hangs on a wall, by whatever was nearest to that.
    pub(crate) fn loose_off(&mut self, f: Figure, b: &mut Body, frame: R, push: V) { let feet = &feet(f, plan(f)).0; self.comes_off(f, b, frame, push, |i| feet[i]); }
    /// After a cut: what is no longer joined to the ground comes away from `b`, and so does what the rest cannot carry any
    /// more. `sim.pose` has it as it stands. Says how it stands now.
    /// `roof` is how many times what it was made to hold up it does, and `knock` how hard it was struck.
    pub(crate) fn comes_apart(&mut self, f: Figure, b: &mut Body, frame: R, push: V, roof: f32, knock: f32) -> Weak {
        let p = plan(f);
        self.loose_off(f, b, frame, push);
        let parts = std::mem::take(&mut self.sim.pose);
        let at: Vec<V> = (0..p.slots.len()).map(|i| spot(p, &parts, i)).collect();
        let mut weak = Weak { share: 0., left: 1., neck: (0., V::default(), 0.), to: V::default(), out: V::default() };
        if !hangs(f) && b.left > 0 && crate::boughs::has(p) { weak = self.limbs_give(f, b, &parts, &at, frame, push, knock); }
        else if !hangs(f) && b.left > 0 {
            weak = strained(p, b, &at, roof, knock).1;
            if weak.share > 1. {
                let to = self.goes_over(&weak, push);
                self.topple(f, b, &parts, frame, weak.neck, to, 0.);
                // How the rest of it fares without that, and unstruck.
                weak = Weak { left: 0.05, ..strained(p, b, &at, 0., 0.).1 };
            } else if knock != 0. { weak.share = strained(p, b, &at, roof, 0.).1.share; }
        }
        self.sim.pose = parts;
        weak
    }
    /// The same of what has limbs: a bough goes by itself where it leaves the rest, and the trunk with all that is on it.
    #[allow(clippy::too_many_arguments)]
    fn limbs_give(&mut self, f: Figure, b: &mut Body, parts: &[Part], at: &[V], frame: R, push: V, knock: f32) -> Weak {
        let p = plan(f);
        let mut weak = Weak { share: 0., left: 1., neck: (0., V::default(), 0.), to: V::default(), out: V::default() };
        // What one lets go of the next no longer has to bear; the blow is spent on the first.
        for k in 0..LIMBS {
            let g = crate::boughs::asked(p, b, parts, at, row_of(p), if k == 0 { knock } else { 0. }).1;
            weak = Weak { share: g.share, left: g.left, neck: (g.at.2, g.at, g.reach), to: g.to, out: g.out };
            if g.share <= 1. { break; }
            let far = crate::boughs::beyond(p, g.section);
            let of: Vec<usize> = held(b).filter(|i| far[p.of[*i] as usize]).collect();
            if of.is_empty() { break; }
            let trunk = p.sections[g.section].part == 0;
            let to = self.goes_over(&weak, push);
            for (k, heap) in heaps(p, &of).into_iter().enumerate() {
                if k == 0 && trunk { self.topples(f, b, parts, frame, &heap, weak.neck, to, 0.); continue; }
                // It hangs by its broken end for a moment, and that end is the last to go.
                let mid = heap.iter().fold(V::default(), |a, i| a + at[*i]) * (1. / heap.len() as f32);
                let arm = mid - g.at;
                let spin = V(arm.1, -arm.0, 0.) * (-1. / arm.len().larger(0.3)) * 0.8;
                self.cast(f, b, parts, frame, &heap, V(push.0, push.1, 0.) * 0.3, spin, 0);
            }
            if trunk { weak.left = 0.05; break; }
        }
        // How the rest fares, unstruck.
        weak.share = if b.left > 0 { crate::boughs::asked(p, b, parts, at, row_of(p), 0.).1.share } else { 0. };
        weak
    }
    /// Which way a thing goes that breaks at its narrowest: with the blow, down the slope it stands on, and the way it leaned
    /// before anybody touched it. The notch says little against those, and all there is to say if there was no blow.
    fn goes_over(&self, w: &Weak, push: V) -> V {
        let (x, y) = (w.neck.1.0, w.neck.1.1);
        let g = |dx: f32, dy: f32| { let i = self.floor.idx(x + dx, y + dy); if self.floor.tiles[i] == Tile::Floor { self.floor.ground[i] } else { self.floor.ground_at(x, y) } };
        let down = V(g(-1., 0.) - g(1., 0.), g(0., -1.) - g(0., 1.), 0.) * 0.5;
        // However far a crown hangs out, whoever cuts it has a say; and however steep it is, nothing comes back over them.
        let lean = w.out * (LEANS_MOST / w.out.len().larger(LEANS_MOST));
        let to = V(push.0, push.1, 0.) * WITH_BLOW + down * DOWNHILL + lean + w.to * BY_NOTCH;
        let blow = V(push.0, push.1, 0.);
        if blow.len() < 0.5 { return to.norm(); }
        let (ahead, on) = (blow.norm(), to.dot(blow.norm()));
        let aside = to - ahead * on;
        (aside + ahead * on.larger(aside.len() * AHEAD).larger(0.1)).norm()
    }
    /// How it says it was cut, to the roof it holds if it does.
    pub(crate) fn weakened(&mut self, i: usize, w: &Weak) { self.frame_cut(i, w.left, w.share); }
    /// Whether it is still what it was: any of its far end is joined to what it stands on or hangs by, and so can carry
    /// something, or keep it in. `sim.pose` has it as it stands.
    pub(crate) fn stands_up(&self, f: Figure, b: &Body) -> bool {
        // A rope holds from end to end or not at all.
        if crate::ropes::is_rope(f) { return crate::ropes::whole(f, b); }
        if f == Figure::Cleat && !crate::ropes::whole(f, b) { return false; }
        // Bars are held at both ends: they are in the way for as long as anything reaches from the sill to the lintel.
        let both = crate::cages::hangs(f);
        let p = plan(f);
        let (feet, how) = feet(f, p);
        let far = far_end(f, p, *how);
        let all: Vec<usize> = held(b).collect();
        heaps(p, &all).iter().any(|h| h.iter().any(|i| feet[*i] && !(both && far[*i])) && h.iter().any(|i| far[*i]))
    }
    /// The same of a thing that something has worked at since it was last struck.
    pub(crate) fn prop_fell(&mut self, i: usize) -> bool {
        let Some(k) = self.props.iter().position(|p| p.thing == i) else { return false };
        let sunk = self.props[k].sunk;
        crate::props::stand(&self.floor.things[i], sunk, &mut self.sim.pose).is_some_and(|f| !self.stands_up(f, &self.props[k].body))
    }
    /// A blast by a thing that stands: what is light goes to pieces; what is heavy is struck as hard as that is near, and
    /// goes over if its foot does not bear it. Says whether it did either.
    pub(crate) fn blasted(&mut self, i: usize, from: (f32, f32)) -> bool {
        let t = &self.floor.things[i];
        let d = (t.x - from.0).hypotenuse(t.y - from.1).larger(0.5);
        self.snow_shaken(i, 1.);
        let roof = self.frame_on(i).unwrap_or(0.);
        let p = self.unprop(i);
        let Some((f, _)) = crate::props::stance(&self.floor.things[i]) else { self.props.push(p); return false };
        // How much stuff it is, whichever way that falls.
        let weighs = weight(f, &p.body).abs();
        let share = if weighs < STOUT || hangs(f) { f32::MAX } else {
            let (pl, mut parts) = (plan(f), vec![]);
            gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
            let at: Vec<V> = (0..pl.slots.len()).map(|k| spot(pl, &parts, k)).collect();
            strained(pl, &p.body, &at, roof, BLAST_KNOCKS / (d * d)).1.share
        };
        self.props.push(p);
        if share <= 1. { return false; }
        if weighs < STOUT { self.falls_apart(i, Some(from)); }
        else if !self.sim.felled.iter().any(|f| f.0 == i) { self.sim.felled.push((i, from)); }
        true
    }
    /// What a push does to a thing that stands: `much` is weight times speed, `high` over its foot. It goes off if it is as fast as that
    /// by then; it goes over if that turns it past the edge of its foot, as far as its middle has to rise for that; and with a roof on its
    /// head it goes when what is left of it does not bear the knock.
    pub(crate) fn thing_takes(&mut self, i: usize, to: V, much: f32, high: f32) -> Push {
        let roof = self.frame_on(i);
        let p = self.unprop(i);
        let Some((f, _)) = crate::props::stance(&self.floor.things[i]).filter(|s| !hangs(s.0)) else { self.props.push(p); return Push::Stands };
        let (pl, mut parts) = (plan(f), vec![]);
        crate::props::stand(&self.floor.things[i], p.sunk, &mut parts);
        let at: Vec<V> = (0..pl.slots.len()).map(|k| spot(pl, &parts, k)).collect();
        let weighs = weight(f, &p.body).abs().larger(1.) + crate::bowled::inside(f, &self.floor.things[i], &p);
        let how = if let Some(roof) = roof {
            if strained(pl, &p.body, &at, roof, much * crate::tuning::bowled::KNOCK_OF).1.share > 1. { Push::Under } else { Push::Stands }
        } else if much / weighs > crate::tuning::bowled::GOES { Push::Goes(much / weighs) } else {
            let (n, mid) = held(&p.body).fold((0., V::default()), |a, k| (a.0 + 1., a.1 + at[k]));
            let mid = mid * (1. / Alike::larger(n, 1.));
            let foot = held(&p.body).filter(|k| at[*k].2 < GRAIN * 3.).map(|k| (at[k] - mid).dot(to)).fold(0., Alike::larger);
            let far = mid.2.hypotenuse(foot).larger(0.1);
            // Turned about its edge, and how fast it must turn for its middle to get over that.
            let turns = much * high.smaller(mid.2 * 2.) / (weighs * far * far * 4. / 3.);
            let least = (1.5 * G * (far - mid.2)).sqrt() / far;
            if turns > least { Push::Over(turns) } else { Push::Stands }
        };
        self.props.push(p);
        how
    }
    /// A piece on its way: straight off if it is light, over its own edge if there is something under it.
    #[allow(clippy::too_many_arguments)]
    fn sent(&mut self, f: Figure, b: &mut Body, parts: &[Part], frame: R, of: &[usize], push: V, worn: u8) {
        let p = plan(f);
        let low = of.iter().map(|i| spot(p, parts, *i).2).fold(f32::MAX, Alike::smaller);
        let weighs: f32 = big(f, p) * of.iter().map(|i| b.skin[*i].stuff.weighs()).sum::<f32>();
        // What weighs less than nothing does not go over: it goes.
        if weighs > LIGHT * 2. && low > 0.2 {
            // It sits on what it was part of until it is over the edge of that.
            let foot: Vec<V> = of.iter().map(|i| spot(p, parts, *i)).filter(|q| q.2 < low + GRAIN * 3.).collect();
            let mid = foot.iter().fold(V::default(), |a, q| a + *q) * (1. / foot.len() as f32);
            let to = V(push.0, push.1, 0.).norm();
            let reach = foot.iter().map(|q| (*q - mid).dot(to)).fold(0., Alike::larger) * 0.7;
            self.topples(f, b, parts, frame, of, (low, mid, reach), to, 0.35);
            return;
        }
        let mut d = self.dice(self.sim.next_id);
        let v = V(push.0 * d.between(0.8, 1.7) + d.between(-0.4, 0.4), push.1 * d.between(0.8, 1.7) + d.between(-0.4, 0.4), d.between(0.4, 1.4));
        let spin = V(-push.1, push.0, 0.) * d.between(1., 4.) + V(d.between(-2., 2.), d.between(-2., 2.), d.between(-2., 2.));
        self.cast(f, b, parts, frame, of, v, spin, worn);
    }
    /// Everything above a height goes over towards `to`. Says how much that was.
    #[allow(clippy::too_many_arguments)]
    fn topple(&mut self, f: Figure, b: &mut Body, parts: &[Part], frame: R, neck: (f32, V, f32), to: V, v: f32) -> usize {
        let p = plan(f);
        let of: Vec<usize> = held(b).filter(|i| spot(p, parts, *i).2 > neck.0).collect();
        let mut n = 0;
        for (k, heap) in heaps(p, &of).into_iter().enumerate() {
            n += heap.len();
            // What breaks all at once does not lean first.
            if crate::groan::loudest(heap.iter().map(|i| b.skin[*i].stuff)).is_some_and(|s| s.breaks() == Breaks::Shatters) { self.shatters(f, b, parts, frame, &heap, neck.1, to, V(-to.1, to.0, 0.), 0); continue; }
            if k == 0 { self.topples(f, b, parts, frame, &heap, neck, to, v); } else { self.sent(f, b, parts, frame, &heap, to * 0.5, 0); }
        }
        n
    }
    #[allow(clippy::too_many_arguments)]
    fn topples(&mut self, f: Figure, b: &mut Body, parts: &[Part], frame: R, of: &[usize], (h, mid, reach): (f32, V, f32), to: V, v: f32) {
        let Some(k) = self.cast(f, b, parts, frame, of, V::default(), V::default(), 0) else { return };
        let l = &mut self.lost[k];
        let at = V(mid.0 + to.0 * reach, mid.1 + to.1 * reach, h);
        let far = (l.at - at).len();
        let (x, y, stuff, mass) = (l.at.0, l.at.1, l.body.mostly(f), l.shard.as_ref().map_or(0., |s| s.mass));
        if let Some(s) = &mut l.shard { s.hinge = Some(Hinge { at, axis: V(-to.1, to.0, 0.), far, lean: 0., v: v.larger(0.05), foot: 0. }); }
        self.events.push(Event { kind: Ev::Groan, x, y, h, n: stuff as usize as f32 + 0.95, cells: mass as u64, mob: None });
    }

    /// A piece that stands on its whole foot goes round the edge of that, `turns` as fast: slowly while its middle still has to rise,
    /// and then the further over, the faster.
    pub(crate) fn tips(&mut self, k: usize, to: V, turns: f32) {
        let l = &mut self.lost[k];
        let Some(s) = &mut l.shard else { return };
        let all: Vec<V> = s.hull.iter().map(|q| l.at + s.turn.go(*q)).collect();
        let low = all.iter().map(|q| q.2).fold(f32::MAX, Alike::smaller);
        let edge = all.iter().filter(|q| q.2 < low + GRAIN * 3.).map(|q| (*q - l.at).dot(to)).fold(0., Alike::larger);
        let at = V(l.at.0 + to.0 * edge, l.at.1 + to.1 * edge, low);
        let (far, back) = ((l.at - at).len(), edge.arctangent2(l.at.2 - low));
        // As much as takes its middle over the edge, and not much of what is more than that: the rest went into the foot.
        let least = (2.2 * G / far.larger(0.2) * (1. - back.cosine())).sqrt();
        s.hinge = Some(Hinge { at, axis: V(-to.1, to.0, 0.), far, lean: -back, v: least + (turns - least).clamp(crate::tuning::bowled::SPARE.0, crate::tuning::bowled::SPARE.1), foot: 0. });
        let (x, y, stuff, mass) = (l.at.0, l.at.1, l.body.mostly(l.figure), s.mass);
        self.events.push(Event { kind: Ev::Groan, x, y, h: low, n: stuff as usize as f32 + 0.95, cells: mass as u64, mob: None });
    }
    /// What is left of a thing that is no longer that thing: it stays where it is, in the way as far as it is high.
    pub(crate) fn leaves_stump(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (Some((f, face)), rooted) = (crate::props::stance(t), in_stone(t.kind) || crate::green::is_tree(t.kind)) else { return };
        if crate::map::is_set(t.kind) { return; } // kind: what a seam is worth is paid out where it is torn out, and must not lie there again.
        let Some(k) = self.props.iter().position(|p| p.thing == i && p.body.left > 0) else { return };
        let (mut b, sunk) = { let p = &mut self.props[k]; let rev = p.body.rev; (std::mem::replace(&mut p.body, Body::of(f, false, rev)), p.sunk) };
        let mut parts = vec![];
        crate::props::stand(&self.floor.things[i], sunk, &mut parts);
        let all: Vec<usize> = held(&b).collect();
        for heap in heaps(plan(f), &all) {
            if let Some(k) = self.cast(f, &mut b, &parts, yaw(face), &heap, V::default(), V::default(), 1) { let l = &mut self.lost[k]; l.rests = rooted; if let Some(s) = &mut l.shard { s.rooted = rooted; } }
        }
    }
    /// A block of the building lets go: as much of a figure as `keep` says, by where its grains are in it, with the middle of
    /// its foot at `at`, made of `stuff`. It goes at `v` and turns by `spin`. Says which of `lost` it is.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn block_falls(&mut self, f: Figure, at: V, face: f32, stuff: Stuff, keep: impl Fn(V) -> bool, v: V, spin: V) -> Option<usize> {
        self.built_falls(f, at, face, |q| keep(q).then_some(stuff), v, spin)
    }
    fn built_falls(&mut self, f: Figure, at: V, face: f32, material: impl Fn(V) -> Option<Stuff>, v: V, spin: V) -> Option<usize> {
        let (p, mut parts) = (plan(f), vec![]);
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let mut b = Body::of(f, true, 0);
        let mut of = vec![];
        for i in 0..b.skin.len() {
            if !b.skin[i].held { continue; }
            let Some(stuff) = material(spot(p, &parts, i)) else { continue };
            of.push(i);
            // The blueprint is drawn in stone. Other materials keep its light and dark.
            if stuff != Stuff::Stone {
                let s = &mut b.skin[i];
                let k = s.rgb[0] as f32 / 118.;
                (s.stuff, s.rgb) = (stuff, stuff.rgb().map_or(s.rgb, |c| c.map(|c| (c as f32 * k * 0.8) as u8)));
            }
        }
        for q in &mut parts { *q = Part { at: yaw(face).go(q.at) + at, turn: yaw(face).then(q.turn) }; }
        let k = self.cast(f, &mut b, &parts, yaw(face), &of, V::default(), V::default(), 0)?;
        (self.lost[k].v, self.lost[k].spin) = (v, spin);
        Some(k)
    }
    /// A floor breaks away from its old level. Only grains that were in the paving move with it.
    pub(crate) fn paving_falls(&mut self, tile: usize, top: f32, laid: &[crate::pieces::Piece]) {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let at = V(x as f32 + 0.5, y as f32 + 0.5, top - 4. * GRAIN);
        let mut d = self.dice(tile as u32 ^ 0x51ab);
        let spin = V(d.between(-1.4, 1.4), d.between(-1.4, 1.4), d.between(-0.5, 0.5));
        let v = V(d.between(-0.3, 0.3), d.between(-0.3, 0.3), 0.);
        let rock = laid.is_empty().then(|| self.floor.rock_at(at.0, at.1, at.2));
        let material = |q| {
            let V(x, y, z) = at + q;
            if z >= top { return None; }
            rock.or_else(|| laid.iter().find(|p| p.holds([x, y, z])).map(|p| p.of))
        };
        // Bodies store height above their new ground, but the samples are at the old world height.
        let local = at - V(0., 0., self.floor.ground_at(at.0, at.1));
        if let Some(k) = self.built_falls(Figure::Slab, local, 0., material, v, spin)
            && let Some(s) = &mut self.lost[k].shard
        { s.struck = true; }
    }
    /// That piece was knocked out by a blow. It will not break into others any more: leant on or struck, it is dust. And it costs
    /// nobody a heart who struck it, until it has lain.
    pub(crate) fn shard_spent(&mut self, k: usize) { if let Some(s) = &mut self.lost[k].shard { (s.worn, s.yours) = (WEARS + 1, true); } }
    /// What came out already broken takes its turn with other fractures. Its fragments crumble under another load.
    pub(crate) fn shard_wall_break(&mut self, k: usize, hit: V) {
        if let Some(s) = &mut self.lost[k].shard { (s.due, s.worn, s.yours) = (Some(hit), WEARS, true); }
    }
    /// It goes to dust where it strikes, and does not lie about in pieces. `yours`: as in `shard_spent`.
    pub(crate) fn shard_brittle(&mut self, k: usize, yours: bool) { if let Some(s) = &mut self.lost[k].shard { (s.worn, s.yours) = (WEARS + 1, yours); } }
    /// It came down after what somebody knocked out, and costs them no heart either until it has lain.
    pub(crate) fn shard_theirs(&mut self, k: usize) { if let Some(s) = &mut self.lost[k].shard { s.yours = true; } }
    /// Detach the cap before clearing its source. Return its uppermost body and whether the roof had laid grains.
    pub(crate) fn slab_falls(&mut self, tile: usize) -> (Option<usize>, bool) {
        let (tx, ty) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let (x, y) = (tx as f32 + 0.5, ty as f32 + 0.5);
        let top = self.floor.ceil[tile] - self.floor.ground_at(x, y);
        let mut d = self.dice(tile as u32 ^ 0x51ab);
        let spin = V(d.between(-1.4, 1.4), d.between(-1.4, 1.4), d.between(-0.5, 0.5));
        let fall = (top - 0.3) / crate::tuning::frame::LOOSENS;
        let v = V(d.between(-0.3, 0.3), d.between(-0.3, 0.3), -(fall - 2.).clamp(0., FASTEST * 0.7));
        let Some(grains) = self.floor.roof_grains(tx, ty) else {
            // Some old or hand-set roofs have a height and facing alone.
            let body = self.block_falls(Figure::Slab, V(x, y, top), 0., self.floor.faced(tile), |_| true, v, spin);
            if let Some(k) = body && let Some(s) = &mut self.lost[k].shard { s.struck = true; }
            return (body, false);
        };
        let (f, height) = (Figure::RoofTile, gem_matter::ROOF_TILE_LAYERS);
        let p = plan(f);
        let mut upper = None;
        for (stack, layer) in grains.chunks(p.slots.len()).enumerate() {
            let mut occupied = layer.iter().enumerate().filter_map(|(i, of)| of.map(|s| (i, s))).peekable();
            if occupied.peek().is_none() { continue; }
            let parts = vec![Part { at: V(x, y, top + (stack * height) as f32 * GRAIN), turn: R::ID }];
            let mut body = Body::of(f, false, 0);
            let mut held = Vec::with_capacity(layer.len());
            for (i, stuff) in occupied {
                let rgb = stuff.rgb().unwrap_or(p.slots[i].rgb);
                body.put(p, i, crate::ether::Skin { stuff, rgb, held: true, heat: 0, glow: 0, frail: 0, worth: 0. });
                held.push(i);
            }
            if held.len() < LEAST && held.len() <= self.splinter_room() as usize {
                self.roof_chips(&mut body, p, &parts, &held, v);
            } else if let Some(k) = self.cast_body(f, body, parts, R::ID, &held, v, spin, 0) {
                upper = Some(k);
            }
        }
        (upper, true)
    }
    /// Each connected piece in the released support becomes a body at its old height.
    pub(crate) fn bearer_falls(&mut self, tile: usize, stuff: Stuff, grains: &[[i32; 3]]) {
        use crate::masonry::SUPPORT_DEPTH;
        use crate::paving::TILE;
        if grains.is_empty() { return; }
        const _: () = assert!(SUPPORT_DEPTH as usize <= gem_matter::ROOF_TILE_LAYERS);
        let f = Figure::RoofTile;
        let p = plan(f);
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let mut slots: Vec<_> = grains.iter().map(|&[u, v, z]| {
            (((z + SUPPORT_DEPTH) * TILE + v - y * TILE) * TILE + u - x * TILE) as usize
        }).collect();
        slots.sort_unstable();
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let low = self.floor.roof_was(tile) - self.floor.ground_at(x, y) - SUPPORT_DEPTH as f32 * GRAIN;
        let parts = [Part { at: V(x, y, low), turn: R::ID }];
        let mut d = self.dice(tile as u32 ^ 0x7ab5);
        for group in heaps(p, &slots) {
            let mut body = Body::of(f, false, 0);
            for &i in &group {
                let rgb = stuff.rgb().unwrap_or(p.slots[i].rgb);
                body.put(p, i, crate::ether::Skin { stuff, rgb, held: true, heat: 0, glow: 0, frail: 0, worth: 0. });
            }
            let v = V(d.between(-0.15, 0.15), d.between(-0.15, 0.15), -0.5);
            // A wide blast lets go of every beam in a room at once. What is more than there may be of pieces comes down as loose grains.
            // No wood goes missing while there is room for them, and on a floor that is full of those too dust makes room, as it always does.
            if self.pieces_crowd(&[], 1) {
                if group.len() <= GRAINS_MAX.saturating_sub(self.grains.len()) { self.roof_chips(&mut body, p, &parts, &group, v); } else { self.crumbs(&mut body, p, &parts, &group, v, 1.); }
                continue;
            }
            let spin = V(d.between(-0.9, 0.9), d.between(-0.9, 0.9), d.between(-0.4, 0.4));
            self.cast_body(f, body, parts.to_vec(), R::ID, &group, v, spin, 0);
        }
    }

    /// The stone between the roof and what held it comes down in blocks, with nothing under it any more. Whoever is there the
    /// roof itself has struck already.
    pub(crate) fn pier_falls(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let Some((from, to)) = pier(&self.floor, t) else { return };
        // Of the same stuff as what stood under it.
        let f = crate::props::stance(t).map_or(Figure::Pillar, |s| s.0);
        let (x, y, p) = (t.x, t.y, plan(f));
        // Blocks as thick as the shaft of a pillar, and cut from one; the lowest two, for the rest is dust before it is down.
        const DRUM: (f32, f32) = (0.32, 1.48);
        let tall = DRUM.1 - DRUM.0;
        for k in 0..2u32 {
            let low = from + k as f32 * tall;
            if to - low < 0.2 { break; }
            let mut parts = vec![];
            gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
            for q in &mut parts { q.at = q.at + V(x, y, low - DRUM.0); }
            let mut b = Body::of(f, true, 0);
            let of: Vec<usize> = held(&b).filter(|i| { let z = spot(p, &parts, *i).2; z >= low && z < to.smaller(low + tall) }).collect();
            let a = self.dice(i as u32 * 2 + k).between(-3.1, 3.1);
            if let Some(l) = self.cast(f, &mut b, &parts, R::ID, &of, V::default(), V::default(), 1).map(|n| &mut self.lost[n]) {
                // It lets go on one side first, and so never comes to stand on its end.
                (l.v, l.spin) = (V(a.cosine() * 0.8, a.sine() * 0.8, 0.), V(-a.sine() * 2.2, a.cosine() * 2.2, 0.));
                if let Some(s) = &mut l.shard { s.struck = true; }
            }
        }
    }
    /// A thing goes to pieces where it stands, all that is left of it, away from `from`.
    pub(crate) fn falls_apart(&mut self, i: usize, from: Option<(f32, f32)>) {
        let t = &self.floor.things[i];
        if crate::map::is_set(t.kind) { return; } // kind: what a seam is worth is paid out where it is torn out, and must not lie there again.
        let (x, y, face) = (t.x, t.y, crate::props::stance(t).map_or(t.face, |s| s.1));
        let mut parts = vec![];
        let k = self.props.iter().position(|p| p.thing == i);
        let f = match crate::props::stand(t, k.map_or(0., |k| self.props[k].sunk), &mut parts) {
            Some(f) => f,
            None if t.kind == ThingKind::Urn => { gem_matter::pose(Figure::Urn, gem_matter::Act::Idle, 0., &mut parts); for q in &mut parts { *q = Part { at: yaw(face).go(q.at) + V(x, y, 0.), turn: yaw(face).then(q.turn) }; } Figure::Urn }
            None => return,
        };
        let up = self.floor.foot_of(t) - self.floor.ground_at(x, y);
        for p in &mut parts { p.at.2 += up; }
        let mut b = match k { Some(k) => { let p = &mut self.props[k]; let rev = p.body.rev; std::mem::replace(&mut p.body, Body::of(f, false, rev)) } None => Body::of(f, true, 0) };
        let push = from.map_or(V::default(), |(fx, fy)| { let d = (x - fx).hypotenuse(y - fy).larger(0.1); V((x - fx) / d, (y - fy) / d, 0.6) * (BLOWN / d.larger(0.6)) });
        let all: Vec<usize> = held(&b).collect();
        for heap in heaps(plan(f), &all) {
            let n = self.cast(f, &mut b, &parts, yaw(face), &heap, push, V::default(), 0);
            if let Some(l) = n.map(|n| &mut self.lost[n]) { l.v = push; if let Some(s) = &mut l.shard { (s.due, s.hard) = (Some(V(x, y, 0.4)), push.len()); } }
        }
    }
    /// A pillar whose foot is taken from under it goes over, away from whatever did it.
    pub(crate) fn undermined(&mut self, i: usize, from: Option<(f32, f32)>) {
        let t = &self.floor.things[i];
        let Some((f, face)) = crate::props::stance(t) else { return };
        let (x, y) = (t.x, t.y);
        let p = self.unprop(i);
        if (p.body.left as f32) < p.body.skin.len() as f32 * 0.55 { self.props.push(p); return; }
        self.props.push(p);
        self.snow_shaken(i, 1.);
        let mut p = self.unprop(i);
        let mut parts = vec![];
        crate::props::stand(&self.floor.things[i], p.sunk, &mut parts);
        let a = self.dice(i as u32).between(-3.1, 3.1);
        let to = from.map_or(V(a.cosine(), a.sine(), 0.), |(fx, fy)| V(x - fx, y - fy, 0.).norm());
        let to = if to.len() < 0.5 { V(a.cosine(), a.sine(), 0.) } else { to };
        let pl = plan(f);
        // A bite out of the side of it that was struck, right across.
        let bite: Vec<usize> = held(&p.body).filter(|k| { let q = spot(pl, &parts, *k) - V(x, y, 0.42); let k = q.0 * to.0 + q.1 * to.1; q.2.abs() < 0.1 + 0.25 * (-k).larger(0.) }).collect();
        self.crumbs(&mut p.body, pl, &parts, &bite, V(-to.0, -to.1, 0.3), CRUMBS);
        let first = self.lost.len();
        self.topple(f, &mut p.body, &parts, yaw(face), (0.42, V(x, y, 0.), 0.2), to, 0.);
        for h in self.lost[first..].iter_mut().filter_map(|l| l.shard.as_mut()?.hinge.as_mut()) { h.foot = GRINDS; }
        self.props.push(p);
    }

    /// Places of a body go each its own way: by what they are of, along the grain of it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn shatters(&mut self, f: Figure, b: &mut Body, parts: &[Part], frame: R, of: &[usize], hit: V, v: V, spin: V, worn: u8) -> bool {
        let p = plan(f);
        let Some(first) = of.first() else { return true };
        let stuff = crate::groan::loudest(of.iter().map(|i| b.skin[*i].stuff)).unwrap_or(b.skin[*first].stuff);
        let how = stuff.breaks();
        let at: Vec<V> = of.iter().map(|i| spot(p, parts, *i)).collect();
        let mid = at.iter().fold(V::default(), |a, q| a + *q) * (1. / at.len() as f32);
        let mut d = self.dice(self.sim.next_id ^ 0x55);
        // Its longest way, in the frame it was made in.
        let (mut lo, mut hi) = (V(99., 99., 99.), V(-99., -99., -99.));
        for q in &at { let r = frame.back(*q - mid); (lo, hi) = (each(lo, r, Alike::smaller), each(hi, r, Alike::larger)); }
        let size = hi - lo;
        let axis = if size.2 >= size.0.larger(size.1) { frame.2 } else if size.0 >= size.1 { frame.0 } else { frame.1 };
        let long = size.0.larger(size.1).larger(size.2);
        let n = match how { Breaks::Blocks => (2 + of.len() / 1100).min(4), Breaks::Splinters => 2, Breaks::Shatters => (3 + of.len() / 300).min(7), Breaks::Rings | Breaks::Gives => 1 };
        fn any(d: &mut Rng, k: f32) -> V { V(d.between(-k, k), d.between(-k, k), d.between(-k, k)) }
        // Blocks lie one behind the other, on a slant; splinters side by side.
        let seeds: Vec<V> = (0..n).map(|k| { let u = (k as f32 + 0.5) / n as f32 - 0.5; match how {
            Breaks::Blocks => mid + axis * (long * u) + any(&mut d, 0.16 + 0.05 * long),
            Breaks::Splinters => { let r = any(&mut d, 1.); mid + (r - axis * r.dot(axis)).norm() * (0.12 * if k == 0 { 1. } else { -1. }) + axis * (r.2 * 0.1) }
            _ => at[(d.unit() * (at.len() - 1) as f32) as usize],
        } }).collect();
        // What was joined of planks comes apart into them, and a wide one splits.
        let mut cells: Vec<(u32, Vec<usize>)> = vec![];
        let mut chips = vec![];
        for (i, q) in of.iter().zip(&at) {
            if how == Breaks::Blocks && (*q - hit).len() < CHIPS { chips.push(*i); continue; }
            let near = (0..seeds.len()).min_by(|a, b| { let r = |k: usize| { let r = *q - seeds[k]; if how == Breaks::Splinters { let r = r - axis * r.dot(axis); r.dot(r) } else { r.dot(r) } }; r(*a).against(&r(*b)) }).unwrap_or(0) as u32;
            let key = near + if how == Breaks::Splinters { 8 * p.slots[*i].part as u32 } else { 0 };
            match cells.iter_mut().find(|c| c.0 == key) { Some(c) => c.1.push(*i), None => cells.push((key, vec![*i])) }
        }
        let kin = self.sim.next_id;
        let mut all: Vec<Vec<usize>> = cells.into_iter().flat_map(|c| heaps(p, &c.1)).collect();
        all.sort_by_key(|h| (std::cmp::Reverse(h.len()), h[0]));
        let roof = f == Figure::RoofTile;
        let loose = |k, n| k >= PIECES || how == Breaks::Gives || roof && n < LEAST;
        if roof {
            let count = chips.len() + all.iter().enumerate().filter(|(k, h)| loose(*k, h.len())).map(|(_, h)| h.len()).sum::<usize>();
            if count > self.splinter_room() as usize || of.iter().any(|&i| b.skin[i].worth != 0.) { return false; }
        }
        // What gives makes no sound of its own as it parts, unless it is frozen.
        let damp = b.dampness_of(of);
        let ring = crate::bulk::Bulk::of(of.iter().zip(&at).map(|(i, q)| (*q, b.skin[*i].stuff, b.skin[*i].frail > 0)), p.grain, Some(hit));
        if let Some(r) = ring { self.rung.tell(Ev::ComesApart, mid.0, mid.1, r); }
        if how != Breaks::Rings && (how != Breaks::Gives || damp[2] > 0.4) { self.events.push(Event { kind: Ev::ComesApart, x: mid.0, y: mid.1, h: mid.2.larger(0.05), n: stuff as usize as f32 + crate::soaking::damp_word(damp), cells: (of.len() as f32 * stuff.bears().weighs) as u64, mob: None }); }
        let dust = V(v.0 * 0.5, v.1 * 0.5, 0.8);
        if roof { self.roof_chips(b, p, parts, &chips, dust); }
        else { self.crumbs(b, p, parts, &chips, dust, CRUMBS); }
        for (k, heap) in all.into_iter().enumerate() {
            if loose(k, heap.len()) {
                if roof { self.roof_chips(b, p, parts, &heap, v * 0.5); }
                else { self.crumbs(b, p, parts, &heap, v * 0.5, CRUMBS); }
                continue;
            }
            let own = heap.iter().fold(V::default(), |a, i| a + spot(p, parts, *i)) * (1. / heap.len() as f32) - mid;
            let mut d = self.dice(self.sim.next_id);
            let out = own * d.between(1.2, 2.6);
            let kick = V(d.between(-0.3, 0.3), d.between(-0.3, 0.3), d.between(0., 0.5));
            let n = self.cast(f, b, parts, frame, &heap, v + spin.cross(own) + out + kick, spin * 0.6 + V(d.between(-2., 2.), d.between(-2., 2.), d.between(-1.5, 1.5)), worn + 1);
            if let Some(s) = n.and_then(|n| self.lost[n].shard.as_mut()) { s.kin = kin; }
        }
        true
    }

    // ------------------------------------------------------------ on the move
    /// All of them, a step on.
    pub(crate) fn shards_step(&mut self, lost: &mut Vec<Lost>) {
        self.chains_step(lost);
        self.leans_on(lost);
        if self.sim.beat.is_multiple_of(ASKS_EVERY) { self.shards_drop(lost); if self.pools.soaked() { for l in lost.iter_mut().filter(|l| l.rests) { self.sand_gives(l); } } }
        if lost.iter().any(|l| l.shard.as_ref().is_some_and(|s| !l.rests || s.due.is_some())) {
            let g = |w: &World, x: f32, y: f32| w.floor.ground_at(x, y);
            let (mut blocks, edges) = self.shard_blocks(lost);
            let near = |x: f32, y: f32| lost.iter().any(|l| l.shard.is_some() && !l.rests && (l.at.0 - x).abs().larger((l.at.1 - y).abs()) < 2.5);
            for t in self.floor.things.iter().filter(|t| t.solid && !t.gone && near(t.x, t.y)) {
                let (r, h) = crate::props::stance(t).map_or((0.36, 0.8), |(f, _)| { let s = plan(f).size; ((s.0 * 0.45).smaller(0.4), s.1) });
                let mut cuts = Slices { along: 2, of: [(V(-r, -r, 0.), V(r, r, h)); SLICES] };
                // One that has been cut is only what is left of it. Worked out when that changes.
                if let Some(p) = self.props.iter().find(|p| p.thing == t.id) {
                    let known = &mut self.sim.stumps;
                    let k = known.iter().position(|s| s.0 == t.id).unwrap_or_else(|| { known.push((t.id, u32::MAX, cuts)); known.len() - 1 });
                    if known[k].1 != p.body.left { (known[k].1, known[k].2) = (p.body.left, Slices::standing(crate::props::stance(t).map_or(Figure::Urn, |s| s.0), &p.body)); }
                    cuts = known[k].2;
                }
                blocks.push(Block { id: u32::MAX, thing: Some(t.id), at: V(t.x, t.y, 0.), turn: yaw(crate::props::stance(t).map_or(t.face, |s| s.1)), cuts, reach: r * 1.5 + h, v: V::default(), g: g(self, t.x, t.y), kin: 0, rubs: RUBS });
            }
            let (mut hard, mut woken) = (vec![], vec![]);
            for (k, l) in lost.iter_mut().enumerate().filter(|(_, l)| l.shard.is_some()) {
                l.t += DT;
                if l.rests { continue; }
                if !l.shard.as_ref().is_some_and(|s| s.rooted) { self.adrift_pulls(l.at.0, l.at.1, &mut l.v.0, &mut l.v.1, &mut l.v.2); }
                let star_from = (l.figure == Figure::ThrowingStar).then(|| l.at + V(0., 0., g(self, l.at.0, l.at.1)));
                let (mut stop, wakes) = (None, woken.len());
                let landed = self.shard_moves(l, (&blocks, &edges), &mut woken, &mut stop);
                if let Some(from) = star_from {
                    if self.star_strikes(l, from, stop) { woken.truncate(wakes); continue; }
                } else { self.shard_strikes(l); }
                if let Some(impact) = landed { hard.push((k, impact)); }
            }
            // Of all that touched something at rest, only the hardest knock moves it.
            woken.sort_by(|a: &(u32, V, bool), b| a.0.cmp(&b.0).then(b.1.len().against(&a.1.len())));
            woken.dedup_by_key(|w| w.0);
            for (id, v, yours) in woken { if let Some(l) = lost.iter_mut().find(|l| l.id == id && l.rests) && let Some(s) = &mut l.shard && !s.rooted { (l.rests, s.still, s.yours) = (false, 0., yours); l.v = l.v + v * (1. / s.mass).smaller(1.); } }
            hard.sort_by_key(|h| std::cmp::Reverse(h.0));
            for (k, impact) in hard { self.shard_lands(lost, k, impact); }
            // The oldest first, and never less than one.
            let mut left = if self.sim.felled.is_empty() { BREAKS as i32 } else { 0 };
            while left > 0 && let Some((k, at)) = lost.iter().enumerate().filter_map(|(k, l)| Some((k, l.id, l.shard.as_ref()?.due?))).min_by_key(|d| d.1).map(|d| (d.0, d.2)) {
                let mut l = lost.swap_remove(k);
                left -= l.body.left as i32;
                // A slab stays in one piece if there is no room for half of what it may break into.
                if l.figure == Figure::RoofTile && self.pieces_crowd(lost, PIECES / 2) {
                    if let Some(s) = &mut l.shard { s.due = None; }
                    lost.push(l);
                    continue;
                }
                self.shard_breaks(l, at);
            }
        } else { for l in lost.iter_mut().filter(|l| l.shard.is_some()) { l.t += DT; } }
        // One a step: a blast between four of them has them all over in no time.
        if !self.sim.felled.is_empty() { let (i, from) = self.sim.felled.remove(0); if !self.floor.things[i].gone { self.undermined(i, Some(from)); if holds_roof(self.floor.things[i].kind) { self.give_way(i); } } }
        // What nobody has touched for long enough goes the way of the rest, the small ones first.
        let mut k = 0;
        while k < lost.len() {
            let Some(s) = lost[k].shard.as_ref() else { k += 1; continue };
            let lasts = if s.rooted || s.keeps() || s.tie.is_some() || s.moored > 0 { f32::INFINITY } else if s.mass < SMALL { LASTS.0 } else { LASTS.1 };
            // Up there it is out of sight.
            if s.falls < 0. && !lost[k].rests && lost[k].at.2 > crate::tuning::aloft::GONE { lost.swap_remove(k); continue; }
            if lost[k].t < lasts || !self.sim.beat.is_multiple_of(30) || crate::remains::charred(&lost[k].body) { k += 1; continue; }
            if lost[k].figure == Figure::RoofTile {
                if self.settle_roof(&lost[k], self.splinter_room() as usize) { lost.swap_remove(k); } else { k += 1; }
            } else {
                let l = lost.swap_remove(k);
                self.shard_crumbles(l);
            }
        }
    }
    /// All that others can lie on, and the outermost points of each in the same order: of two that are in each other it is asked
    /// which is the lower.
    fn shard_blocks(&self, lost: &[Lost]) -> (Vec<Block>, Vec<Edge>) {
        lost.iter().filter_map(|l| l.shard.as_ref().filter(|s| s.hinge.is_none() && s.tie.is_none()).map(|s| (s.block(l.id, l.at, l.v, self.floor.ground_at(l.at.0, l.at.1)), Edge { hull: s.hull.clone(), falls: s.falls, pull: s.pull() }))).unzip()
    }
    /// What lay on something that is gone, whatever took it, is on the move again. What pulls upwards is not held from below, `gets_up`
    /// asks that, and what hangs in chains needs nothing under it.
    fn shards_drop(&mut self, lost: &mut [Lost]) {
        let g = |l: &Lost| self.floor.ground_at(l.at.0, l.at.1);
        let lies = |l: &Lost, s: &Shard| {
            let g0 = g(l);
            let under = |p: V| {
                let i = self.floor.idx(p.0, p.1);
                p.2 - self.floor.ground_at(p.0, p.1) < LIES_ON || self.floor.deck_over(i).is_some_and(|d| { let (low, top) = self.floor.deck_faces(d); p.2 > low && p.2 < top + LIES_ON })
            };
            if s.hull.iter().any(|q| under(l.at + s.turn.go(*q) + V(0., 0., g0))) { return true; }
            if self.floor.things.iter().any(|t| t.solid && !t.gone && (t.x - l.at.0).hypotenuse(t.y - l.at.1) < s.reach + 0.6) { return true; }
            // On another only if that is the lower one, or two could hold each other up.
            let me = s.block(l.id, l.at + V(0., 0., g0), l.v, 0.);
            lost.iter().filter(|o| o.id != l.id).any(|o| o.shard.as_ref().is_some_and(|b| {
                let at = o.at + V(0., 0., g(o));
                at.2 < me.at.2 && (at - me.at).len() < b.reach + s.reach + LIES_ON && {
                    let it = b.block(o.id, at, o.v, 0.);
                    s.hull.iter().any(|q| it.holds(me.at + s.turn.go(*q) - V(0., 0., LIES_ON)).is_some()) || b.hull.iter().any(|q| me.holds(at + b.turn.go(*q) + V(0., 0., LIES_ON)).is_some())
                }
            }))
        };
        let off: Vec<usize> = lost.iter().enumerate().filter(|(_, l)| l.rests && l.shard.as_ref().is_some_and(|s| !s.rooted && s.hinge.is_none() && s.tie.is_none() && s.moored == 0 && s.pull() > HANGS && !lies(l, s))).map(|(k, _)| k).collect();
        if off.is_empty() { return; }
        // That was a look at what is right under it. One can also be wedged against the rock or hang over a trunk that
        // leans: whether it moves is for the rule to say by which it came to lie, or it would be woken for ever.
        let (blocks, edges) = self.shard_blocks(lost);
        for k in off {
            let l = &mut lost[k];
            let body = std::mem::take(&mut l.body);
            let mut tried = l.clone();
            l.body = body;
            for _ in 0..TRIES { self.shard_moves(&mut tried, (&blocks, &edges), &mut vec![], &mut None); }
            let pull = l.shard.as_ref().map_or(1., |s| s.pull());
            if tried.v.len() > FALLS_AT * pull.clamp(0.1, 1.) { l.rests = false; if let Some(s) = &mut l.shard { s.woken(); } }
        }
    }
    /// It has given at these places, by itself: what is left of it are pieces of their own.
    pub(crate) fn shard_gives(&mut self, mut l: Lost, gone: impl Fn(usize) -> bool) {
        let Some(s) = l.shard.take() else { return };
        let (f, p) = (l.figure, plan(l.figure));
        let lose: Vec<usize> = held(&l.body).filter(|i| gone(*i)).collect();
        self.crumbs(&mut l.body, p, &l.parts, &lose, V::default(), 1.);
        let all: Vec<usize> = held(&l.body).collect();
        for heap in heaps(p, &all) { self.cast(f, &mut l.body, &l.parts, s.turn, &heap, l.v, l.spin, s.worn); }
    }
    /// What lies on something with light stone in it weighs that down. Nothing else is asked.
    pub(crate) fn shards_laden(&self, lost: &mut [Lost]) {
        for k in 0..lost.len() {
            if lost[k].shard.as_ref().is_none_or(|s| s.falls >= 1. || s.tie.is_some()) { continue; }
            let (id, at) = (lost[k].id, lost[k].at);
            let g = self.floor.ground_at(at.0, at.1);
            let under = lost[k].shard.as_ref().map(|s| s.block(id, at, lost[k].v, g)).expect("it is one");
            // What lies on it, and what lies on that. A stone may lie on a low shoulder of it, with its own middle the lower of the two.
            let mut under = vec![under];
            let mut on: Vec<(u32, f32, V)> = vec![];
            let mut n = 0;
            while n < under.len() {
                let b = under[n];
                n += 1;
                for l in lost.iter().filter(|l| l.id != id && !on.iter().any(|o| o.0 == l.id)).collect::<Vec<_>>() {
                    let Some(s) = l.shard.as_ref().filter(|s| s.tie.is_none() && s.hinge.is_none() && s.falls > 0. && (l.at - b.at).len() < s.reach + b.reach) else { continue };
                    let gl = self.floor.ground_at(l.at.0, l.at.1);
                    // A finger under its lowest points: is that inside what is below?
                    let feet: Vec<V> = s.hull.iter().map(|h| l.at + s.turn.go(*h) + V(0., 0., gl - b.g - GRAIN * 1.5)).filter(|p| b.holds(*p).is_some()).collect();
                    if feet.is_empty() { continue; }
                    let mid = feet.iter().fold(V::default(), |a, p| a + *p) * (1. / feet.len() as f32) + V(0., 0., b.g - g) - at;
                    on.push((l.id, s.mass * s.falls, mid));
                    under.push(s.block(l.id, l.at, l.v, gl));
                }
            }
            on.sort_by_key(|o| o.0);
            let s = lost[k].shard.as_mut().expect("it is one");
            if on.len() == s.laden.len() && on.iter().zip(&s.laden).all(|(a, b)| a.0 == b.0) { s.laden = on; }
            else { s.laden = on; s.wakes(); (lost[k].rests, lost[k].t) = (false, 0.); }
            // What held it down may have slid off, or only leans there, and nobody told either.
            if lost[k].rests && (lost[k].t / crate::tuning::aloft::LOOKS_UP) as u32 != ((lost[k].t - DT) / crate::tuning::aloft::LOOKS_UP) as u32 && let Some(too_light) = self.gets_up(&lost[k], lost) {
                for l in lost.iter_mut().filter(|l| l.id == id || too_light.contains(&l.id)) { if let Some(s) = &mut l.shard { s.wakes(); } (l.rests, l.t) = (false, 0.); }
            }
            // Whoever lies on what moves is not at rest.
            if !lost[k].rests { let ids: Vec<u32> = lost[k].shard.as_ref().map(|s| s.laden.iter().map(|q| q.0).collect()).unwrap_or_default(); for l in lost.iter_mut().filter(|l| ids.contains(&l.id)) { l.rests = false; } }
        }
    }
    /// Whether something at rest that pulls upwards goes on up, and which pieces over some of it are too light to keep it: none,
    /// if a chain, the roof, or enough weight does.
    fn gets_up(&self, l: &Lost, lost: &[Lost]) -> Option<Vec<u32>> {
        let s = l.shard.as_ref()?;
        let (load, stuff) = s.laden.iter().fold((s.falls * s.mass, s.mass), |a, q| (a.0 + q.1, a.1 + q.1.abs()));
        if s.moored > 0 || s.rooted || s.hinge.is_some() || load > -HANGS * stuff { return None; }
        let g = self.floor.ground_at(l.at.0, l.at.1);
        let near = V(0., 0., GRAIN * 1.5);
        let own = s.block(l.id, l.at, l.v, g);
        let up: Vec<V> = s.hull.iter().map(|h| l.at + s.turn.go(*h) + near).collect();
        if up.iter().any(|p| p.2 + g > self.floor.ceil_at(p.0, p.1)) { return None; }
        let (mut over, mut weight) = (vec![], 0f32);
        for o in lost.iter().filter(|o| o.id != l.id && !s.laden.iter().any(|q| q.0 == o.id)) {
            let Some(q) = &o.shard else { continue };
            let go = self.floor.ground_at(o.at.0, o.at.1);
            if (o.at + V(0., 0., go - g) - l.at).len() > q.reach + s.reach + 0.1 { continue; }
            let b = q.block(o.id, o.at, o.v, go);
            let on = up.iter().any(|p| b.holds(*p + V(0., 0., g - go)).is_some_and(|(_, n)| n.2 < 0.)) || q.hull.iter().any(|h| own.holds(o.at + q.turn.go(*h) + V(0., 0., go - g) - near).is_some_and(|(_, n)| n.2 > 0.));
            // What it has come up through is under it.
            if !on || q.falls > 0. && own.past(&s.hull, &b, &q.hull) { continue; }
            // What stands fast, or lies under the roof itself.
            if q.rooted || q.tie.is_some() || q.falls <= 0. { return None; }
            over.push(o.id);
            weight += q.mass * q.falls;
        }
        (weight < -load).then_some(over)
    }
    fn shard_crumbles(&mut self, l: Lost) { self.shard_crumbs(l, CRUMBS * 0.5); }
    pub(crate) fn shard_crumbs(&mut self, mut l: Lost, share: f32) { let all: Vec<usize> = held(&l.body).collect(); let f = l.figure; self.crumbs(&mut l.body, plan(f), &l.parts, &all, V::default(), share); }
    /// Pieces that lie in this room are not held up as they were: each finds its own way down again.
    pub(crate) fn shards_wake(&mut self, room: i32) {
        for l in &mut self.lost { if let Some(s) = &mut l.shard && !s.rooted && self.floor.room_of(l.at.0, l.at.1) == room { (l.rests, s.still, l.t) = (false, 0., 0.); } }
    }

    /// One of them for one step. Says where it hit something hard, and how fast it was going there.
    fn shard_moves(&mut self, l: &mut Lost, (blocks, edges): (&[Block], &[Edge]), woken: &mut Vec<(u32, V, bool)>, star_stop: &mut Option<StarStop>) -> Option<Landed> {
        let g = self.floor.ground_at(l.at.0, l.at.1);
        let id = l.id;
        let mut s = l.shard.take()?;
        if let Some(mut h) = s.hinge.take() {
            // Upside down, a pendulum: the further over, the faster.
            h.foot = (h.foot - DT).larger(0.);
            h.v += 1.1 * G / h.far.larger(0.2) * (h.lean + 0.02).sine() * (1. - h.foot / GRINDS) * DT;
            let a = h.v * DT;
            h.lean += a;
            let r = turned(h.axis, a);
            l.at = h.at + r.go(l.at - h.at);
            s.turn = r.then(s.turn);
            (l.spin, l.v) = (h.axis * h.v, h.axis.cross(l.at - h.at) * h.v);
            let hits = s.hull.iter().map(|q| l.at + s.turn.go(*q)).any(|p| p.2 < h.at.2 - 0.12 && p.2 < 0.03 || self.stone_at(p));
            if h.lean < LETS_GO && !hits { s.hinge = Some(h); }
            l.shard = Some(s);
            l.poses();
            return None;
        }
        let mut hard: Option<Landed> = None;
        // Only what it could reach in this step.
        let (own, pull) = (s.block(id, l.at, l.v, g), s.pull());
        let blocks: Vec<(&Block, bool)> = blocks.iter().enumerate().filter(|(_, b)| b.id != id && !s.laden.iter().any(|q| q.0 == b.id) && (b.kin == 0 || b.kin != s.kin || l.t > PARTS_IN) && { let d = b.at + V(0., 0., b.g - g) - l.at; d.len() < b.reach + s.reach + 0.2 })
            .filter(|(k, b)| edges.get(*k).is_none_or(|e| !(s.falls > 0. && e.falls > 0. && own.bears(&s.hull, b, &e.hull) || pull < 0. && e.pull > 0. && own.past(&s.hull, b, &e.hull) || pull > 0. && e.pull < 0. && b.past(&e.hull, &own, &s.hull))))
            // What goes up and is higher than this lifts nothing of it.
            .map(|(k, b)| (b, pull > 0. && b.at.2 + b.g > l.at.2 + g && edges.get(k).is_some_and(|e| e.pull < 0.))).collect();
        const PARTS: usize = 2;
        let dt = DT / PARTS as f32;
        // In sand that is full of water it goes down slowly, and hardly any other way.
        let sucks = self.sucks(s.of, l.at.0, l.at.1, s.foot() - l.at.2);
        let sinks = sucks > 0. && l.at.2 - s.foot() < GRAIN;
        let mut touching = false;
        for _ in 0..PARTS {
            l.v.2 -= G * s.falls * dt;
            if s.falls < 1. {
                crate::aloft::drifts(l, &s.turn.go(s.heavy), |j| s.yields(j), s.falls, G, dt);
                let all = 1. / (s.mass + s.laden.iter().map(|q| q.1.abs()).sum::<f32>());
                for (_, w, r) in &s.laden { let j = V(0., 0., -G * w * all * dt); l.v = l.v + j; l.spin = l.spin + s.yields(r.cross(j)); }
            }
            let mut on: Vec<Touch> = vec![];
            // Where feet cannot go, nothing that somebody will want goes either.
            let shut = if s.keeps() { OPAQUE | SOLID } else { OPAQUE };
            for q in &s.hull {
                let r = s.turn.go(*q);
                let p = l.at + r;
                let mut meets = |n: V, deep: f32, v: V, surface: Surface, rubs: f32| if deep > 0. { on.push(Touch { r, n, deep, jn: 0., back: 0., v, surface, rubs }) };
                let (i, open) = { let i = self.floor.idx(p.0, p.1); (i, self.floor.tiles[i].open() && self.floor.flags[i] & shut == 0) };
                if open { let top = self.floor.ceil_at(p.0, p.1) - g; if p.2 > top { let (n, deep) = self.out_of_rim(p, l.at, i, g).filter(|r| r.1 < p.2 - top).unwrap_or((V(0., 0., -1.), p.2 - top)); meets(n, deep, V::default(), Surface::Rock, RUBS); } let low = self.floor.ground_at(p.0, p.1) - g; let low = low - self.sucks(s.of, p.0, p.1, low - p.2);
                    // Over a hole whichever face is nearer turns it away: held up by the edge alone it would hang there.
                    let under = low - p.2;
                    let ledge = if self.floor.tall && (under >= BRINK || under > 0. && self.floor.floor_hole(self.floor.idx(l.at.0, l.at.1))) { self.out_of_ledge(p, l.at, i, g).filter(|r| under >= BRINK || r.1 < under) } else { None };
                    if let Some((n, deep)) = ledge { meets(n, deep, V::default(), Surface::Rock, RUBS); } else if under < BRINK { meets(V(0., 0., 1.), under + GRAIN * 0.5, V::default(), Surface::Ground, RUBS); }
                }
                if open && self.floor.tall && let Some((n, deep)) = self.out_of_deck(p, l.at, i, g) { meets(n, deep, V::default(), Surface::Deck, RUBS); }
                if self.floor.is_land() && self.floor.tiles[i] == Tile::Wall && p.2 + g >= self.floor.ceil[i]
                    && self.floor.cap_base(p.0.floor() as i32, p.1.floor() as i32).is_some() {
                    if let Some((low, top)) = self.floor.cap_at(p.0, p.1) && p.2 + g >= low {
                        meets(V(0., 0., 1.), top - g - p.2, V::default(), Surface::Rock, RUBS);
                    }
                } else if !open && let Some((n, deep)) = self.out_of_stone(p, l.at, i, shut) { meets(n, deep, V::default(), Surface::Rock, RUBS); }
                for (b, no_lift) in &blocks {
                    if let Some((deep, n)) = b.holds(p + V(0., 0., g - b.g)) { if deep < 0.3 && !(*no_lift && n.2 > 0.3) { meets(n, deep, b.v, b.thing.map_or(Surface::Shard(b.id), Surface::Fixture), b.rubs); } }
                }
            }
            touching |= !on.is_empty();
            // How fast each was coming in, before any of them pushes.
            for c in &mut on {
                let into = -(l.v + l.spin.cross(c.r) - c.v).dot(c.n);
                if into > BOUNCES { c.back = into * if s.of.breaks() == Breaks::Gives { 0. } else { 0.22 }; }
                if into > 1. {
                    if hard.as_ref().is_none_or(|h| into > h.speed) { hard = Some(Landed { at: l.at + c.r, ground: g, speed: into, normal: c.n, surface: c.surface }); }
                    if l.figure == Figure::ThrowingStar && star_stop.is_none() {
                        let at = l.at + V(0., 0., g);
                        *star_stop = Some(StarStop { at, plane: at + c.r + c.n * c.deep, normal: c.n, v: l.v, spin: l.spin });
                    }
                }
                if into > 1. && let Surface::Shard(id) = c.surface { woken.push((id, c.n * (-into * 0.25 * s.mass.smaller(LIGHT * 20.)), s.yours)); }
            }
            for _ in 0..8 { for c in &mut on {
                let v = l.v + l.spin.cross(c.r) - c.v;
                let give = |n: V| 1. / (1. + n.dot(s.yields(c.r.cross(n)).cross(c.r)));
                let was = c.jn;
                c.jn = (was + (c.back - v.dot(c.n)) * give(c.n)).larger(0.);
                let j = c.n * (c.jn - was);
                (l.v, l.spin) = (l.v + j, l.spin + s.yields(c.r.cross(j)));
                let v = l.v + l.spin.cross(c.r) - c.v;
                let slip = v - c.n * v.dot(c.n);
                let k = slip.len();
                if k > 1e-4 { let t = slip * (1. / k); let j = t * -(k * give(t)).smaller(c.rubs * (c.jn - was).larger(c.jn * 0.125)); (l.v, l.spin) = (l.v + j, l.spin + s.yields(c.r.cross(j))); }
            } }
            if l.spin.len() > 14. { l.spin = l.spin * (14. / l.spin.len()); }
            if l.v.len() > FASTEST { l.v = l.v * (FASTEST / l.v.len()); }
            if sinks { l.v = V(l.v.0 * 0.8, l.v.1 * 0.8, l.v.2.larger(-crate::tuning::sands::SINKS)); l.spin = l.spin * 0.8; }
            l.at = l.at + l.v * dt;
            s.turn = turned(l.spin, dt).then(s.turn);
            // What is too deep in something is moved out of it, and gets no speed from that.
            let mut out = V::default();
            for c in &on { let most = if matches!(c.surface, Surface::Shard(_)) { 0.006 } else { 0.02 }; let d = ((c.deep - GRAIN * 0.25) * 0.3).smaller(most) - out.dot(c.n); if d > 0. { out = out + c.n * d; } }
            l.at = l.at + out;
        }
        s.turn = square(s.turn);
        // Ground that drops or rises under its middle does not move it.
        l.at.2 += g - self.floor.ground_at(l.at.0, l.at.1);
        // The longer it has been at it, the sooner it lies.
        if touching { let tired = (1. - (l.t * 0.02).smaller(0.08)) * if s.yours && s.keeps() { crate::tuning::tossing::STAYS } else { 1. }; (l.v, l.spin) = (l.v * (0.992 * tired), l.spin * (0.975 * tired)); }
        // By a chain that is taut it lies as it would on something, and so does what has the air to lie on: with all that is on it.
        touching |= s.moored > 0 && s.pull() < 0. || s.pull().abs() < HANGS;
        let slow = l.v.dot(l.v) + l.spin.dot(l.spin) * s.reach * s.reach < 0.05;
        s.still = if slow && touching { s.still + DT } else { 0. };
        // A corner in a wall can keep one trembling for ever; it is given so long.
        let lies = s.still > LIES || touching && l.t > SETTLES;
        if lies { (l.rests, l.v, l.spin, s.struck, s.yours, l.t) = (true, V::default(), V::default(), false, false, 0.); }
        let i = self.floor.idx(l.at.0, l.at.1);
        if !self.floor.tiles[i].open() || l.at.2 < -0.5 - sucks { let to = self.within(l.at.0, l.at.1); (l.at.0, l.at.1, l.at.2) = (to.0, to.1, l.at.2.larger(0.2)); l.v = V::default(); }
        l.shard = Some(s);
        l.poses();
        hard
    }
    fn stone_at(&self, p: V) -> bool { let i = self.floor.idx(p.0, p.1); !self.floor.tiles[i].open() || self.floor.flags[i] & OPAQUE != 0 }
    /// The same for a point inside higher ground: the nearest side of it over which there is air at that height. Heights are over `g`.
    fn out_of_ledge(&self, p: V, from: V, i: usize, g: f32) -> Option<(V, f32)> {
        let (u, v, w) = (p.0 - p.0.floor(), p.1 - p.1.floor(), self.floor.w);
        let open = |j: i32| { let j = (i as i32 + j) as usize; self.floor.tiles.get(j).is_some_and(|t| t.open()) && self.floor.ground[j] - g < p.2 + 0.05 };
        [(1. - u, V(1., 0., 0.), 1), (u, V(-1., 0., 0.), -1), (1. - v, V(0., 1., 0.), w), (v, V(0., -1., 0.), -w)].into_iter()
            .filter(|c| open(c.2) && (from - p).dot(c.1) > 0.).min_by(|a, b| a.0.against(&b.0)).map(|c| (c.1, c.0))
    }
    /// And for a point in the roof beside a hole in it: the nearest side over which the roof is higher than that.
    fn out_of_rim(&self, p: V, from: V, i: usize, g: f32) -> Option<(V, f32)> {
        let (u, v, w) = (p.0 - p.0.floor(), p.1 - p.1.floor(), self.floor.w);
        let open = |j: i32| { let j = (i as i32 + j) as usize; self.floor.tiles.get(j).is_some_and(|t| t.open()) && self.floor.ceil[j] - g > p.2 + 0.05 };
        [(1. - u, V(1., 0., 0.), 1), (u, V(-1., 0., 0.), -1), (1. - v, V(0., 1., 0.), w), (v, V(0., -1., 0.), -w)].into_iter()
            .filter(|c| open(c.2) && (from - p).dot(c.1) > 0.).min_by(|a, b| a.0.against(&b.0)).map(|c| (c.1, c.0))
    }
    /// The nearest face of the stone a point is in that has open floor before it, on the side its piece is.
    fn out_of_stone(&self, p: V, from: V, i: usize, shut: u8) -> Option<(V, f32)> {
        let (u, v, w) = (p.0 - p.0.floor(), p.1 - p.1.floor(), self.floor.w);
        let open = |j: i32| self.floor.tiles.get((i as i32 + j) as usize).is_some_and(|t| t.open()) && self.floor.flags[(i as i32 + j) as usize] & shut == 0;
        [(1. - u, V(1., 0., 0.), 1), (u, V(-1., 0., 0.), -1), (1. - v, V(0., 1., 0.), w), (v, V(0., -1., 0.), -w)].into_iter()
            .filter(|c| open(c.2) && (from - p).dot(c.1) > 0.).min_by(|a, b| a.0.against(&b.0)).map(|c| (c.1, c.0))
    }

    /// It has come down on something at that speed: it says so, and breaks if that is more than its stuff bears.
    fn shard_lands(&mut self, lost: &mut [Lost], k: usize, impact: Landed) {
        let Landed { at, ground, speed, normal, surface } = impact;
        let l = &lost[k];
        let Some(s) = &l.shard else { return };
        let (how, mass, x, y, of) = (s.of.breaks(), s.mass, l.at.0, l.at.1, s.of);
        let loud = speed * (mass / LIGHT).sqrt();
        if l.figure == Figure::RoofTile {
            let z = at.2 + ground;
            if normal.2 > 0.3 && loud > 4. && !matches!(surface, Surface::Shard(_)) {
                let (x, y) = self.floor.mid(self.floor.idx(at.0, at.1));
                self.bay_crash(x, y, Some(of));
            }
            let target = match surface {
                Surface::Ground => {
                    self.ground_landed(at.0, at.1, mass, speed);
                    self.trap_at(at.0, at.1)
                }
                Surface::Deck => {
                    let place = self.floor.place(at.0, at.1, z);
                    self.deck_struck(place, mass, speed);
                    None
                }
                Surface::Fixture(i) => Some(i),
                _ => None,
            };
            if mass * speed > HURTS && let Some(i) = target {
                let t = &self.floor.things[i];
                if !t.gone && (is_breakable(t.kind) || in_floor(t.kind)) {
                    let eye = V(at.0, at.1, z - self.floor.foot_of(t)) + normal * GRAIN;
                    self.chip(i, harm_of_shard(mass, speed), (-normal.1).arctangent2(-normal.0), Cut::Ball { eye, dir: -normal });
                }
            }
        } else {
            self.ground_landed(x, y, mass, speed);
            if self.floor.tall { let place = self.floor.place(at.0, at.1, at.2 + self.floor.ground_at(x, y)); self.deck_struck(place, mass, speed); }
        }
        // What somebody is after is small, and is heard as soon as it touches.
        if loud > 1.4 || s.keeps() && speed > crate::tuning::lying::HEARD {
            self.flies_off(of, crate::flakes::colour(of), (loud * 8.).smaller(80.) as u32, (at.0, at.1, at.2.larger(0.05)), None, 1.2, 0.8);
            // It comes down on an end of it.
            let p = plan(l.figure);
            let ring = crate::bulk::Bulk::of(held(&l.body).map(|i| (spot(p, &l.parts, i), l.body.skin[i].stuff, l.body.skin[i].frail > 0)), p.grain, None);
            if let Some(r) = ring { self.rung.tell(Ev::PieceDown, at.0, at.1, crate::bulk::Bulk { at: crate::tuning::bulk::LANDS, ..r }); }
            self.events.push(Event { kind: Ev::PieceDown, x: at.0, y: at.1, h: at.2.larger(0.05), n: of as usize as f32 + (speed * 0.1).smaller(0.99), cells: mass as u64, mob: None });
            self.snow_flung(at.0, at.1, (0.2 + 0.1 * loud).smaller(1.2), LANDS.0, (speed * LANDS.1).smaller(4.));
            if loud > 4. { self.sim.jolts.push((x, y, loud)); self.noise(x, y, crate::tuning::noise::HIT, false); }
        }
        // What somebody is after keeps together here. How hard it came down is asked by whoever knows what it is: see `carried`.
        if s.keeps() { if let Some(s) = &mut lost[k].shard { s.hard = s.hard.larger(speed); } return; }
        let bears = match how { Breaks::Blocks => 2.6, Breaks::Splinters => 3.4, Breaks::Shatters => 1.6, Breaks::Rings | Breaks::Gives => return };
        // A limb gives to far less than it takes to split a plank, and there are many of them.
        let limbs = crate::boughs::has(plan(l.figure));
        let (bears, wears) = if limbs { (LIMB_BEARS, LIMB_WEARS) } else { (bears, WEARS) };
        // It has stood as much before.
        if limbs && speed <= s.hard { return; }
        // The smaller it is the more it stands.
        if speed < bears * (LIGHT * 3. / mass).larger(1.).sqrt() || s.worn >= wears || (l.body.left as usize) < LEAST * 3 { return; }
        if let Some(s) = &mut lost[k].shard { (s.due, s.hard) = (Some(at), speed); }
    }
    fn shard_breaks(&mut self, mut l: Lost, at: V) {
        let Some(mut s) = l.shard.take() else { return };
        let (f, new) = (l.figure, self.sim.next_id);
        if crate::boughs::has(plan(f)) { l.shard = Some(s); return self.limbs_snap(l, at); }
        let all: Vec<usize> = held(&l.body).collect();
        let v = V(l.v.0 * 0.7, l.v.1 * 0.7, l.v.2.larger(0.) + 0.2);
        let first = self.lost.len();
        if !self.shatters(f, &mut l.body, &l.parts, s.turn, &all, at, v, l.spin * 0.5, s.worn) {
            s.due = None;
            l.shard = Some(s);
            self.lost.push(l);
            return;
        }
        self.still_yours(first, s.yours);
        // What was not to strike anybody, or has, does not do it in pieces.
        if s.struck { for s in self.lost[first..].iter_mut().filter_map(|l| l.shard.as_mut()) { s.struck = true; } }
        self.sim.trail.heirs(l.id, new, self.sim.next_id);
        self.load_breaks(l.id, new, self.sim.next_id);
    }
    /// Something with limbs has come down on one of them: what that is too much for snaps off across it, and the rest is one
    /// piece still.
    fn limbs_snap(&mut self, mut l: Lost, hit: V) {
        let (f, p) = (l.figure, plan(l.figure));
        let Some(s) = &mut l.shard else { return };
        let speed = s.due.take().map_or(0., |_| s.hard);
        let (turn, yours, worn) = (s.turn, s.yours, s.worn);
        let all: Vec<usize> = held(&l.body).collect();
        let at: Vec<V> = all.iter().map(|i| spot(p, &l.parts, *i)).collect();
        let cuts = crate::boughs::lands(p, &l.body, &l.parts, &all, &at, row_of(p), hit, speed);
        if cuts.is_empty() { self.lost.push(l); return; }
        // Which of the pieces each section is in: that of the nearest cut on its way to the ground.
        let mut of = vec![0usize; p.sections.len()];
        for k in 0..of.len() { of[k] = if cuts.contains(&k) { k + 1 } else { let on = p.sections[k].towards as usize; if on < k { of[on] } else { 0 } }; }
        let mut heaped: Vec<Vec<usize>> = vec![];
        for kind in std::iter::once(0).chain(cuts.iter().map(|k| k + 1)) {
            let own: Vec<usize> = all.iter().copied().filter(|i| of[p.of[*i] as usize] == kind).collect();
            heaped.extend(heaps(p, &own));
        }
        heaped.sort_by_key(|h| (std::cmp::Reverse(h.len()), h[0]));
        let (id, first, mid, kin) = (l.id, self.lost.len(), l.at, self.sim.next_id);
        // It goes on as it went: it is the same fall. The biggest is what it was, less the rest.
        let (v, spin) = (l.v, l.spin);
        let on = |q: &mut Lost, arm: V| { (q.v, q.spin) = (v + spin.cross(arm), spin * 0.8); if let Some(s) = &mut q.shard { s.kin = kin; } };
        for heap in &heaped[1..] {
            let arm = heap.iter().fold(V::default(), |a, i| a + spot(p, &l.parts, *i)) * (1. / heap.len() as f32) - mid;
            if let Some(n) = self.cast(f, &mut l.body, &l.parts, turn, heap, V::default(), V::default(), worn + 1) { on(&mut self.lost[n], arm); }
        }
        if let Some((mut s, at)) = Shard::of(f, &l.body, &heaped[0], &l.parts, turn) {
            s.worn = worn + 1;
            let arm = at - mid;
            (l.v, l.at, l.shard) = (l.v + l.spin.cross(arm), at, Some(Box::new(s)));
            l.spin = l.spin * 0.8;
            if let Some(s) = &mut l.shard { s.kin = kin; }
            self.lost.push(l);
        }
        self.still_yours(first, yours);
        self.sim.trail.heirs(id, kin, self.sim.next_id);
        self.load_breaks(id, kin, self.sim.next_id);
    }
    /// What breaks off a piece you set going was set going by you as well.
    fn still_yours(&mut self, first: usize, yours: bool) { if yours { for s in self.lost[first..].iter_mut().filter_map(|l| l.shard.as_mut()) { s.yours = true; } } }

    /// The same for a point inside a deck: up out of it, or down if it came from under it.
    fn out_of_deck(&self, p: V, from: V, i: usize, g: f32) -> Option<(V, f32)> {
        let (under, top) = self.floor.deck_faces(self.floor.deck_over(i)?);
        let (under, top) = (under - g, top - g + GRAIN * 0.5);
        if p.2 <= under || p.2 >= top { return None; }
        Some(if from.2 * 2. > under + top { (V(0., 0., 1.), top - p.2) } else { (V(0., 0., -1.), p.2 - under) })
    }
    /// The star can pass over somebody on the ground, or catch the first part of them in its way.
    fn star_strikes(&mut self, l: &mut Lost, from: V, stop: Option<StarStop>) -> bool {
        let Some(s) = &l.shard else { return false };
        if s.struck || !s.yours || l.t > STAR_FLIGHT { return false; }
        let (to, v, spin) = stop.map_or_else(|| (l.at + V(0., 0., self.floor.ground_at(l.at.0, l.at.1)), l.v, l.spin),
            |stop| (stop.at, stop.v, stop.spin));
        let span = (to - from).len();
        if span <= 1e-4 || v.len() < STAR_HIT_MIN { return false; }
        // It spins flat. Use the spread of its points for a trace across the existing body's pose.
        let reach = s.reach;
        let mut mobs = std::mem::take(&mut self.mobs);
        let first = self.first_met(&mobs, &[(from, to)], reach, |m| !m.vast(), |floor, at| {
            // A body near the same point may be in front of the surface, even on the last bit of flight.
            stop.is_none_or(|stop| (at - stop.plane).dot(stop.normal) >= 0.) && crate::lost::hurled::nothing_between(floor, from, at)
        });
        if let Some(met) = &first {
            let at = from + (to - from) * met.share;
            l.at = at - V(0., 0., self.floor.ground_at(at.0, at.1));
            let m = &mut mobs[met.who];
            let dir = (to - from) * (1. / span);
            let eye = at - V(0., 0., m.z) - dir * 0.75;
            let seats = self.seats();
            // The loose star keeps its thrower's player ID until the flight ends. Older
            // saves have no ID there, so only a solo flight has an unambiguous owner.
            let thrower = crate::lost::hurled::thrower(l.owner).filter(|&seat| seat < seats).or_else(|| (seats == 1).then_some(0));
            let (angle, cut) = (dir.1.arctangent2(dir.0), Cut::Ball { eye, dir });
            let was = self.sim.force.replace(Force::POINT);
            if let Some(seat) = thrower { self.wound_from_seat(m, STAR_HARM, angle, 0.10, cut, seat); }
            else { self.wound(m, STAR_HARM, angle, 0.10, cut); }
            self.sim.force = was;
            l.v = v * 0.26;
            l.spin = spin * 0.3;
            if let Some(s) = &mut l.shard { s.struck = true; }
            l.poses();
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        first.is_some()
    }
    /// Whether something heavy enough to hurt is on its way down on this place. What has let go of the roof is that until it is low.
    pub(crate) fn coming_down(&self, x: f32, y: f32) -> bool {
        self.lost.iter().any(|l| !l.rests && l.v.2 <= 0. && l.at.2 > FEARED.0 && l.shard.as_ref().is_some_and(|s| !s.struck && s.mass >= HURTS && (l.at.0 - x).hypotenuse(l.at.1 - y) < s.reach + FEARED.1))
    }
    /// Whoever is under it as it comes down.
    fn shard_strikes(&mut self, l: &mut Lost) {
        let Some(s) = &l.shard else { return };
        if s.struck || s.mass < HURTS { return; }
        let laid = l.figure == Figure::RoofTile;
        // Its height counts from the ground it is over, theirs from the world's.
        let g = self.floor.ground_at(l.at.0, l.at.1);
        let on = |x: f32, y: f32, z: f32, r: f32, tall: f32| {
            let q = V(x, y, 0.) - V(l.at.0, l.at.1, 0.);
            let bounds = r + if laid { GRAIN } else { 0. };
            if q.0.hypotenuse(q.1) > s.reach + bounds { return None; }
            (1..=6).map(|k| V(x, y, z - g + tall * k as f32 / 6.)).find_map(|p| {
                let c = s.turn.back(p - l.at);
                let far = c - each(each(c, s.lo, Alike::larger), s.hi, Alike::smaller);
                if far.len() >= bounds { return None; }
                let v = l.v + l.spin.cross(p - l.at);
                let speed = v.len();
                if speed <= 1.8 { return None; }
                let stuff = if laid { l.roof_touches(p, r)? } else { s.of };
                Some((speed, stuff))
            })
        };
        let (x, y) = (l.at.0, l.at.1);
        let force = |of: Stuff| if of.breaks() == Breaks::Shatters { Force::EDGE } else { Force { weight: (s.mass / HURTS).clamp(1., 3.), ..Force::BLUNT } };
        let mut struck = false;
        let player_contact = |p: &Player| on(p.x, p.y, p.z, 0.2, if laid { p.headroom() } else { 1.6 })
            .filter(|(v, _)| s.mass * v > HURTS_YOU);
        let under = if s.yours { 0 } else { self.those(|p| player_contact(p).is_some()) };
        if under != 0 {
            struck = true;
            self.each_of(under, |w| {
                if let Some((_, of)) = player_contact(&w.player) {
                    w.felled_on(match of.breaks() { _ if l.figure == Figure::Roundstone => "a stone from a wall bow", Breaks::Blocks => "falling stone", Breaks::Splinters => "falling timber", _ => "something that fell" }, x, y, Strike::of(force(of), of, 1.7));
                }
            });
        }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead) {
            if m.vast() {
                if !laid || !on(m.x, m.y, m.z, m.girth(), plan(m.figure()).size.1).is_some_and(|(v, _)| s.mass * v > HURTS_YOU) { continue; }
                struck |= self.weighed_down(m);
                continue;
            }
            if !m.fightable() || m.h >= 1.2 { continue; }
            let Some((v, of)) = on(m.x, m.y, m.z, m.girth().larger(0.15), 1.5) else { continue };
            struck = true;
            self.sim.force = Some(force(of));
            self.wound(m, harm_of_shard(s.mass, v), (m.y - y).arctangent2(m.x - x), 0.4, Cut::Ball { eye: V(m.x, m.y, 2.5), dir: V(0., 0., -1.) });
        }
        self.sim.force = None;
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        if struck && let Some(s) = &mut l.shard { s.struck = true; }
    }

    // ------------------------------------------------------------ in the way
    /// What lies across over somebody's head there: how high its underside is over the ground, and its top. By its grains, not
    /// by its box: a slab that leans is higher at one end. None where nothing does, or where it is a wall and no lintel.
    pub fn lies_over(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let ground = self.floor.ground_at(x, y);
        let mut over: Option<(f32, f32)> = None;
        for l in self.lost.iter().filter(|l| l.rests) {
            let Some(s) = &l.shard else { continue };
            // How much higher the ground is here than under its middle, from where its own height counts.
            let g = ground - self.floor.ground_at(l.at.0, l.at.1);
            if (l.at.0 - x).hypotenuse(l.at.1 - y) > s.reach + GRAIN || l.at.2 + s.top() < g + STEPS { continue; }
            let (p, wide) = (plan(l.figure), plan(l.figure).grain.larger(GRAIN) * 1.2);
            let here = held(&l.body).filter(|i| !p.slots[*i].thin).map(|i| spot(p, &l.parts, i)).filter(|q| (q.0 - x).abs().larger((q.1 - y).abs()) < wide);
            let (lo, hi) = here.fold((f32::MAX, f32::MIN), |a, q| (a.0.smaller(q.2), a.1.larger(q.2)));
            if lo < f32::MAX && lo - wide * 0.5 > g + STEPS && over.is_none_or(|o| lo - wide * 0.5 - g < o.0) { over = Some((lo - wide * 0.5 - g, hi + wide * 0.5 - g)); }
        }
        over
    }
    /// Something shakes the place: a great noise, a tremor. `by` is the share of what a thing bears that it adds for a moment.
    /// Only what is overburdened or cut already gives by that; one call for one tile and one noise.
    pub fn shaken(&mut self, tile: usize, by: f32) {
        let (x, y) = ((tile % self.floor.w as usize) as f32 + 0.5, (tile / self.floor.w as usize) as f32 + 0.5);
        // Within its own tile, and all of it there.
        self.bay_shaken(tile, by);
        for p in &self.props {
            let t = &self.floor.things[p.thing];
            if t.gone || p.strain <= 0. || p.body.left as usize >= p.body.skin.len() || p.strain + by <= 1. || (t.x - x).abs().larger((t.y - y).abs()) > 0.5 { continue; }
            if !self.sim.felled.iter().any(|f| f.0 == p.thing) { self.sim.felled.push((p.thing, (t.x, t.y))); }
        }
    }
    /// What lies on sand that has gone quick goes down in it.
    fn sand_gives(&self, l: &mut Lost) {
        let Some(s) = l.shard.as_mut().filter(|s| !s.rooted && s.hinge.is_none() && s.tie.is_none()) else { return };
        let sucks = self.sucks(s.of, l.at.0, l.at.1, 0.);
        if sucks > 0. && l.at.2 - s.foot() > GRAIN * 2. - sucks { l.rests = false; s.still = 0.; }
    }
    /// A piece too high to step over is in the way of whoever walks. Leant on it slides, and one that has nowhere to go
    /// gives in the end: nobody is ever shut in by something they knocked down.
    fn leans_on(&mut self, lost: &mut Vec<Lost>) {
        let mut done = vec![];
        // Where each of them stood: a heap of pieces moves nobody further in a step than one piece does.
        let mut stood = [None; crate::party::PARTY_MAX];
        for l in lost.iter_mut() {
            let (at, id) = (l.at, l.id);
            let Some(s) = &mut l.shard else { continue };
            let g = self.floor.ground_at(at.0, at.1);
            if s.hinge.is_some() || s.keeps() || !l.rests && l.v.len() > 1. || s.tie.is_some() || s.falls < 1. && at.2 - s.foot() > HEAD { continue; }
            let reach = s.reach + 0.4;
            let near = |x: f32, y: f32| (x - at.0).hypotenuse(y - at.1) < reach;
            // How far out of it, and which way, somebody of that width and height has to go. What is all over their head is in nobody's way.
            let out = |s: &Shard, x: f32, y: f32, z: f32, r: f32, tall: f32| {
                // Its height counts from the ground it is over, theirs from the world's.
                let foot = z - g;
                if at.2 + s.top() < foot + STEPS { return None; }
                let c = s.turn.back(V(x, y, at.2.clamp(foot + 0.15, foot + tall.larger(0.15))) - at);
                let q = each(each(c, s.lo, Alike::larger), s.hi, Alike::smaller);
                let d = s.turn.go(c - q);
                let far = d.0.hypotenuse(d.1);
                if d.2 < -0.05 && at.2 > foot + tall || d.2.abs() > 0.3 || far > r { return None; }
                if far > 1e-3 { return Some((d.0 / far, d.1 / far, r - far)); }
                let d = (x - at.0).hypotenuse(y - at.1).larger(1e-3);
                Some(((x - at.0) / d, (y - at.1) / d, 0.06))
            };
            let mut push = V::default();
            let mut leant = false;
            self.each(|w| {
                let (px, py, pz, tall) = (w.player.x, w.player.y, w.player.z, TALL);
                let was = *stood[w.seated()].get_or_insert((px, py));
                if near(px, py) && let Some((nx, ny, deep)) = out(s, px, py, pz, crate::tuning::PLAYER_R * 0.8, tall) {
                    let mut to = (px + nx * deep.smaller(PUSHES), py + ny * deep.smaller(PUSHES));
                    let far = (to.0 - was.0).hypotenuse(to.1 - was.1);
                    if was != (px, py) && far > PUSHES { to = (was.0 + (to.0 - was.0) * (PUSHES / far), was.1 + (to.1 - was.1) * (PUSHES / far)); }
                    if !nav::bumps_at(&w.floor, (to.0, to.1, w.player.z), crate::tuning::PLAYER_R * 0.9, crate::heights::HEAD, &w.sim.walk) { (w.player.x, w.player.y) = to; }
                }
                // Held between it and a wall one does not move, and leans on it all the same: it counts where one wants to go.
                if near(px, py) && let Some((nx, ny, _)) = out(s, px, py, pz, crate::tuning::PLAYER_R * 1.4, tall) {
                    let into = -(w.sim.wants.0 * nx + w.sim.wants.1 * ny);
                    if into > 0.3 { (leant, s.yours) = (true, true); push = push - V(nx, ny, 0.) * into.smaller(3.); }
                }
            });
            for m in self.mobs.iter_mut().filter(|m| m.h < 0.4 && !m.gone && !matches!(m.mode, Mode::Dead | Mode::Sleep | Mode::Away) && near(m.x, m.y)) {
                let Some((nx, ny, deep)) = out(s, m.x, m.y, m.z, m.girth().larger(0.15), plan(m.figure()).size.1) else { continue };
                let to = (m.x + nx * deep.smaller(0.05), m.y + ny * deep.smaller(0.05));
                if !m.rooted() && !nav::bumps_at(&self.floor, (to.0, to.1, m.z), 0.2, crate::heights::HEAD, &self.sim.walk) { (m.x, m.y) = to; }
                if m.moving { leant = true; push = push - V(nx, ny, 0.) * 1.5; }
            }
            if !leant { s.leant = (s.leant - DT * 0.25).larger(0.); continue; }
            s.leant += DT;
            // What is left standing was cut through once: its foot has cracked, and gives like the rest.
            if s.rooted { if s.leant > GIVES { (s.rooted, s.leant, s.yours) = (false, 0., true); } continue; }
            // It has to be got going, and then it grates along.
            if s.leant > 0.15 { let k = (LIGHT * 4. / s.mass).smaller(1.); (l.rests, s.still) = (false, 0.); l.v = V(push.0 * k, push.1 * k, l.v.2.smaller(0.)); }
            if s.leant > GIVES && s.moored == 0 { done.push(id); s.leant = 0.; }
        }
        for id in done {
            let Some(k) = lost.iter().position(|l| l.id == id) else { continue };
            let mut l = lost.swap_remove(k);
            let Some(s) = l.shard.take() else { continue };
            let all: Vec<usize> = held(&l.body).collect();
            let (f, at, new) = (l.figure, l.at, self.sim.next_id);
            if s.worn > WEARS || s.of.breaks() == Breaks::Rings {
                l.shard = Some(s);
                if f == Figure::RoofTile { lost.push(l); continue; }
                self.shard_crumbles(l);
            } else {
                let first = self.lost.len();
                if !self.shatters(f, &mut l.body, &l.parts, s.turn, &all, at, V::default(), V::default(), s.worn) {
                    l.shard = Some(s);
                    lost.push(l);
                    continue;
                }
                self.still_yours(first, s.yours);
            }
            self.sim.trail.heirs(id, new, self.sim.next_id);
            self.load_breaks(id, new, self.sim.next_id);
        }
    }

    // ------------------------------------------------------------ struck
    /// The piece a blow from the player along `angle` would meet first within `reach`, and how far off it is.
    pub(crate) fn shard_ahead(&self, angle: f32, reach: f32) -> Option<ShardHit> {
        let p = &self.player;
        let base = if self.floor.tall || p.moves_vertically() { p.z } else { self.floor.ground_at(p.x, p.y) };
        self.shard_along(p.x, p.y, angle, reach, base + p.eyes() - 0.1)
    }
    pub(crate) fn shard_along(&self, x: f32, y: f32, angle: f32, reach: f32, eye: f32) -> Option<ShardHit> {
        let (d, tilt) = (V(angle.cosine(), angle.sine(), 0.), self.sim.pitch.tangent());
        let far = nav::ray(&self.floor, x, y, angle, reach);
        let mut roof_far = None;
        self.lost.iter().enumerate().filter_map(|(k, l)| {
            let s = l.shard.as_ref()?;
            let roof = l.figure == Figure::RoofTile;
            if s.keeps() || (l.at.0 - x).hypotenuse(l.at.1 - y) > reach + s.reach + if roof { GRAIN } else { 0. } { return None; }
            let local = eye - self.floor.ground_at(l.at.0, l.at.1);
            if roof {
                let limit = *roof_far.get_or_insert_with(|| nav::shot(&self.floor, (x, y, eye), (d.0, d.1, tilt), reach).line());
                return l.roof_ray(V(x, y, local), V(d.0, d.1, tilt), limit)
                    .map(|(along, grain)| ShardHit { piece: k, along, grain: Some(grain) });
            }
            // Along the line of sight, a hand to either side of it.
            (1..=(far / 0.06) as i32).map(|k| k as f32 * 0.06).find(|k| {
                let p = V(x + d.0 * k, y + d.1 * k, local + tilt * k);
                let c = s.turn.back(p - l.at);
                (c - each(each(c, s.lo, Alike::larger), s.hi, Alike::smaller)).len() < 0.12
            }).map(|along| ShardHit { piece: k, along, grain: None })
        }).min_by(|a, b| a.along.against(&b.along).then(self.lost[a.piece].id.cmp(&self.lost[b.piece].id)))
    }
    /// A blow on a piece that lies there, or is on its way: it is cut like what it came off.
    pub(crate) fn shard_cut(&mut self, k: usize, damage: i32, angle: f32, cut: Cut, grain: Option<usize>) {
        let mut l = self.lost.swap_remove(k);
        let Some(s) = l.shard.take() else { return self.lost.push(l) };
        let f = l.figure;
        if f == Figure::Bell && damage > 0 && crate::works::rings(&l.body) {
            self.emit(Ev::Toll, l.at.0, l.at.1, 1.);
            self.noise(l.at.0, l.at.1, crate::tuning::noise::BOMB, true);
        }
        let mut cut = cut;
        let mut contact = None;
        let mut material = s.of;
        if f == Figure::RoofTile {
            let way = match cut { Cut::Ball { dir, .. } => dir, _ => V(angle.cosine(), angle.sine(), self.sim.pitch.tangent()) };
            let mut found = grain.map(|slot| (0., slot));
            if let Cut::Blade { eye, normal } = cut {
                let g = self.floor.ground_at(eye.0, eye.1) - self.floor.ground_at(l.at.0, l.at.1);
                let eye = eye + V(0., 0., g);
                found = found.or_else(|| l.roof_ray(eye, way, (l.at.0 - eye.0).hypotenuse(l.at.1 - eye.1) + s.reach + GRAIN));
                if found.is_none() {
                    l.shard = Some(s);
                    self.lost.push(l);
                    return;
                }
                cut = Cut::Blade { eye, normal };
            }
            if let Some((far, slot)) = found {
                let at = spot(plan(f), &l.parts, slot);
                material = l.body.skin[slot].stuff;
                if matches!(cut, Cut::Ball { .. }) { cut = Cut::Ball { eye: at - way * GRAIN, dir: way }; }
                contact = Some(crate::contact::Touch { at, way, far, stopped: 0., when: crate::contact::LANDS });
            }
        }
        // A pick that finds the stone still drives into it after the stone comes loose.
        let picked = matches!(cut, Cut::Blade { .. }) && !s.rooted && s.moored == 0 && s.tie.is_none()
            && gem_matter::bank::brittle(material) && self.digs() > 0.;
        let bite = if picked { self.digs_into(material) } else { 1. };
        let share = (bite * damage as f32 * bites(l.figure, l.body.skin.len() as f32) / l.body.left.max(1) as f32).smaller(1.);
        self.sim.pose.clone_from(&l.parts);
        let push = V(angle.cosine(), angle.sine(), 0.);
        let edge = self.sim.edge.filter(|_| picked);
        let before = l.body.left;
        let touch = self.sim.touch;
        if contact.is_some() { self.sim.touch = contact; }
        self.carve(f, &mut l.body, &Blow { share, cut, push: (push.0, push.1), at: l.at, iron: false, built: true, apart: true, weight: 0, who: None }, |_| false);
        if contact.is_some() { self.sim.touch = touch; }
        if f == Figure::RoofTile && l.body.left == before {
            self.noise(l.at.0, l.at.1, crate::tuning::noise::HIT, true);
            l.shard = Some(s);
            self.lost.push(l);
            return;
        }
        if let (Some((_, was)), Some((_, met))) = (edge, &mut self.sim.edge) { *met = was.larger(*met * crate::tuning::picks::LOOSE_WEAR); }
        self.noise(l.at.0, l.at.1, crate::tuning::noise::HIT, true);
        l.shard = Some(s);
        self.shard_again(l, push);
    }
    /// A piece that has less in it than it had, whatever took that: what still hangs together is weighed and measured anew,
    /// the biggest of it goes on as the piece it was, and the rest is pieces of its own, or crumbs. `push` sends it off, or
    /// nothing does.
    pub(crate) fn shard_again(&mut self, mut l: Lost, push: V) {
        let Some(s) = l.shard.take() else { return self.lost.push(l) };
        let (f, p, moves) = (l.figure, plan(l.figure), push != V::default());
        let foot = feet(f, p);
        let all: Vec<usize> = held(&l.body).collect();
        let (parts, was) = (l.parts, l.id);
        let mut holds = false;
        for (n, heap) in heaps(p, &all).into_iter().enumerate() {
            let stays = s.rooted && heap.iter().any(|i| foot.0[*i]);
            let v = if stays { V::default() } else { l.v + push * if n == 0 { 0.5 } else { 1.2 } };
            let tie = s.tie.filter(|_| crate::aloft::whole(p, &heap));
            holds |= tie.is_some();
            let (stays, v) = if tie.is_some() { (true, V::default()) } else { (stays, v) };
            let Some(k) = self.cast(f, &mut l.body, &parts, s.turn, &heap, v, l.spin, s.worn) else { continue };
            let new = &mut self.lost[k];
            // Nothing that lay still is set going by having less of it, but for what has come off.
            new.rests = stays || n == 0 && l.rests && !moves;
            if let Some(q) = &mut new.shard { (q.rooted, q.struck, q.yours, q.leant, q.tie) = (stays && tie.is_none(), s.struck, s.yours, s.leant, tie); if n == 0 && !s.rooted { q.hinge = s.hinge; } }
            if n == 0 { (new.id, new.t) = (was, l.t); }
        }
        if let Some(t) = s.tie.filter(|_| !holds) { self.unmoored(t.on); }
    }
    /// A blast throws what lies about, and breaks what is near.
    pub(crate) fn shards_blown(&mut self, push: &crate::shove::Shove) {
        let (x, y) = push.at;
        let mut lost = std::mem::take(&mut self.lost);
        let mut k = 0;
        while k < lost.len() {
            let at = lost[k].at;
            let Some(p) = push.on(at.0, at.1).filter(|_| lost[k].shard.is_some()) else { k += 1; continue };
            let v = V(p.way.0, p.way.1, 0.8) * (BLOWN * (0.3 + 0.7 * p.hard));
            let near = p.hard > 0.4 && !(lost[k].figure == Figure::RoofTile && self.pieces_crowd(&lost, PIECES / 2));
            let l = &mut lost[k];
            if near && let Some(s) = &l.shard && s.worn <= WEARS && !s.keeps() {
                let all: Vec<usize> = held(&l.body).collect();
                if self.shatters(l.figure, &mut l.body, &l.parts, s.turn, &all, V(x, y, 0.2), v, l.spin, s.worn) {
                    lost.swap_remove(k);
                    continue;
                }
            }
            if let Some(s) = &mut l.shard && !s.rooted { (l.rests, s.still, l.t, s.hinge) = (false, 0., 0., None); l.v = v * (LIGHT * 2. / s.mass).clamp(0.15, 1.); l.spin = V(-v.1, v.0, 0.) * 1.5; }
            k += 1;
        }
        lost.append(&mut self.lost);
        self.lost = lost;
        self.goods_blown(push);
    }
    /// A kick at what lies in front of the player. Returns the struck piece, as it was when the boot met it.
    pub(crate) fn shard_kicked(&mut self, reach: f32) -> Option<(V, Stuff, f32)> {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let near = |l: &Lost| { let s = l.shard.as_ref()?; let d = (l.at.0 - x).hypotenuse(l.at.1 - y); (!s.rooted && s.hinge.is_none() && d - s.reach < reach && crate::sim::angle_gap((l.at.1 - y).arctangent2(l.at.0 - x), face) < 0.8).then_some(d) };
        let (k, _) = self.lost.iter().enumerate().filter_map(|(k, l)| Some((k, near(l)?))).min_by(|a, b| a.1.against(&b.1))?;
        let l = &mut self.lost[k];
        let met = (l.at, l.body.mostly(l.figure), l.shard.as_ref()?.mass);
        if let Some(s) = &mut l.shard {
            let k = (LIGHT * 3. / s.mass).sqrt().clamp(0.2, 1.);
            // Whoever kicks it in the same moment as somebody else adds to what they do, or takes from it.
            let both = !self.party.alone() && s.yours && !l.rests && l.t == 0.;
            let had = if both { (l.v, l.spin) } else { Default::default() };
            (l.rests, s.still, s.yours, l.t) = (false, 0., true, 0.);
            (l.v, l.spin) = (had.0 + V(face.cosine() * 4., face.sine() * 4., if both { 0. } else { 1.2 }) * k, had.1 + V(-face.sine(), face.cosine(), 0.) * (3. * k));
        }
        Some(met)
    }

    // ------------------------------------------------------------ kept
    /// One of them in words and numbers, for `scene`: whose blueprint, where, how it is turned, and whether it is rooted.
    pub(crate) fn shard_text(l: &Lost) -> Option<String> {
        let s = l.shard.as_ref().filter(|s| !s.keeps())?;
        let q = |v: V| format!("{:.4},{:.4},{:.4}", v.0, v.1, v.2);
        let tie = s.tie.map_or(String::new(), |t| format!(",{},{}", q(t.at), q(t.end)));
        Some(format!("{},{},{},{},{},{},{}{tie}", l.figure as usize, q(l.at), q(s.turn.0), q(s.turn.1), q(s.turn.2), s.rooted as u8, s.worn))
    }
    /// And back; `body` is what is held of it.
    pub(crate) fn shard_from(&mut self, n: &[f32], body: impl FnOnce(Figure) -> Option<Body>) -> Option<()> {
        let [f, x, y, z, a, b, c, d, e, g, h, i, j, rooted, worn, ref tie @ ..] = *n else { return None };
        // What a chain is made fast to it finds by itself: whatever is at the end of it.
        let tie = match *tie { [] => None, [a, b, c, x, y, z] if f as usize == Figure::Mooring as usize => Some(crate::aloft::Tie::from(V(a, b, c), V(x, y, z))), _ => return None };
        let f = *Figure::ALL.get(f as usize)?;
        let b_ = body(f)?;
        // Lab text stores four decimals. Re-normalizing a rounded rotation can move the
        // last digit on each load. Keep valid rounded frames, repair only larger drift.
        let saved = R(V(a, b, c), V(d, e, g), V(h, i, j));
        let fixed = square(saved);
        let turn = if [(saved.0, fixed.0), (saved.1, fixed.1), (saved.2, fixed.2)].iter().all(|(v, u)| (*v - *u).len() < 0.0003) { saved } else { fixed };
        if [turn.0, turn.1, turn.2].iter().any(|v| (v.len() - 1.).abs() > 0.01) { return None; }
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        for q in &mut parts { *q = Part { at: turn.go(q.at), turn: turn.then(q.turn) }; }
        let all: Vec<usize> = held(&b_).collect();
        let (_, mid) = Shard::of(f, &b_, &all, &parts, turn)?;
        for q in &mut parts { q.at = q.at + V(x, y, z) - mid; }
        let (mut s, _) = Shard::of(f, &b_, &all, &parts, turn)?;
        // Do not re-average thousands of translated points to recover the position just read.
        let at = V(x, y, z);
        (s.rooted, s.worn, s.tie) = (rooted > 0., worn as u8, tie);
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure: f, body: b_, parts, at, v: V::default(), spin: V::default(), rests: true, t: 0., owner: u32::MAX, suit: None, shard: Some(Box::new(s)), wear: None, limp: None });
        Some(())
    }
}
/// From how high to how high there is stone let down from the roof onto the head of what holds it, over its ground: no pillar
/// is as high as every room.
pub fn pier(f: &Floor, t: &Thing) -> Option<(f32, f32)> {
    if t.gone || !holds_roof(t.kind) { return None; }
    let (from, to) = (plan(crate::props::stance(t)?.0).size.1 - GRAIN, f.ceil_at(t.x, t.y) - f.ground_at(t.x, t.y));
    (to > from + GRAIN).then_some((from, to))
}
/// What holds a thing up, found from where its grains are: the floor if any of it is on that, or else the wall at its back,
/// or else the roof over it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Holds { Floor, Wall, Roof }
/// The places of it that are furthest from what holds it: its top, or its front.
fn far_end(f: Figure, p: &Plan, how: Holds) -> &'static [bool] {
    use std::sync::OnceLock;
    static ALL: [OnceLock<Vec<bool>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let far: Vec<f32> = (0..p.slots.len()).map(|i| { let q = spot(p, &parts, i); match how { Holds::Floor => q.2, Holds::Wall => q.1, Holds::Roof if crate::cages::hangs(f) => q.2, Holds::Roof => -q.2 } }).collect();
        let most = far.iter().fold(f32::MIN, |a, b| a.larger(*b));
        far.iter().map(|d| *d > most - GRAIN * 3.).collect()
    })
}
/// What has no foot.
pub fn hangs(f: Figure) -> bool { !plan(f).slots.is_empty() && feet(f, plan(f)).1 != Holds::Floor }
/// The places a thing stands on or hangs by.
fn feet(f: Figure, p: &Plan) -> &'static (Vec<bool>, Holds) {
    use std::sync::OnceLock;
    static ALL: [OnceLock<(Vec<bool>, Holds)>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let at: Vec<V> = (0..p.slots.len()).map(|i| spot(p, &parts, i)).collect();
        let top = at.iter().map(|q| q.2).fold(0., Alike::larger);
        // Bars stand in slots, in the sill and in the lintel.
        if crate::cages::hangs(f) { return (at.iter().map(|q| q.2 < GRAIN * 2. || q.2 > top - GRAIN * 2.).collect(), Holds::Roof); }
        let by = |h: Holds| at.iter().map(|q| match h { Holds::Floor => q.2 < GRAIN * 2., Holds::Wall => q.1 < GRAIN * 1.5, Holds::Roof => q.2 > top - GRAIN * 2. }).collect::<Vec<bool>>();
        [Holds::Floor, Holds::Wall, Holds::Roof].into_iter().map(|h| (by(h), h)).find(|b| b.0.contains(&true)).unwrap_or((vec![], Holds::Floor))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cut through but for a strip at the back: whatever it is, what is over the cut comes down, and what stands under it does not.
    #[test]
    fn nothing_hangs_by_a_splinter() {
        for kind in [ThingKind::Barrel, ThingKind::Crate, ThingKind::Statue, ThingKind::Pillar] { for (low, high) in [(0.4, 0.55), (0.75, 0.85)] { for leaves in [0.12f32, 0.6] {
            let mut w = World::lab(5);
            w.mobs.clear();
            let i = w.floor.add_thing(kind, 8.5, 7.5, 0).id;
            let mut b = w.unprop(i);
            let (f, face) = crate::props::stance(&w.floor.things[i]).unwrap();
            let (p, mut parts) = (plan(f), vec![]);
            crate::props::stand(&w.floor.things[i], 0., &mut parts);
            let at: Vec<V> = (0..p.slots.len()).map(|k| spot(p, &parts, k)).collect();
            let top = at.iter().map(|q| q.2).fold(0., Alike::larger);
            // Row by row, as many as `leaves` says of those furthest to one side.
            for r in 0..(top / GRAIN) as usize + 1 {
                let h = (r as f32 + 0.5) * GRAIN;
                if h < top * low || h > top * high { continue; }
                let mut row: Vec<usize> = held(&b.body).filter(|k| (at[*k].2 / GRAIN) as usize == r).collect();
                row.sort_by(|a, c| at[*a].0.against(&at[*c].0));
                let n = (row.len() as f32 * (1. - leaves)) as usize;
                for &k in &row[..n] { b.body.drop(&p.slots[k], k); }
            }
            let over = |b: &Body| held(b).filter(|k| at[*k].2 > top * high + GRAIN).count();
            let had = over(&b.body);
            w.sim.pose = parts;
            let weak = w.comes_apart(f, &mut b.body, yaw(face), V(1., 0., 0.), 0., 0.);
            println!("{kind:?} cut at {low}, {leaves} left: {had} over it, {} still up, {:.2}", over(&b.body), weak.share);
            if leaves < 0.2 { assert!(had > 0 && over(&b.body) == 0, "{kind:?} hangs in the air"); } else if kind != ThingKind::Pillar { assert_eq!(over(&b.body), had, "{kind:?} stands on more than half"); }
        } } }
    }

    /// No figure is written down here: whatever is drawn from a sheet comes apart, by where its grains are and what they are of.
    #[test]
    fn a_figure_nobody_thought_of_comes_apart_like_the_rest() {
        let mut fell = 0;
        for &f in Figure::ALL {
            let p = plan(f);
            if p.slots.len() < 600 || p.size.1 < 0.5 || hangs(f) { continue; }
            let mut w = World::lab(5);
            let mut parts = vec![];
            gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
            for q in &mut parts { q.at = q.at + V(8.5, 7.5, 0.); }
            let mut b = Body::of(f, true, 0);
            let had = b.left;
            // Right across, half way up.
            let top = (0..p.slots.len()).map(|i| spot(p, &parts, i).2).fold(0., Alike::larger);
            // Spikes are drawn in the ground, and rise out of it when they are wanted.
            if top < 0.5 { continue; }
            for (i, s) in p.slots.iter().enumerate() { if (spot(p, &parts, i).2 - top * 0.5).abs() < GRAIN * 2.5 { b.drop(s, i); } }
            let cut = b.left;
            w.sim.pose = parts;
            w.comes_apart(f, &mut b, R::ID, V(1., 0., 0.), 0., 0.);
            let came: u32 = w.lost.iter().filter(|l| l.shard.is_some()).map(|l| l.body.left).sum();
            // Nothing hangs in the air over the cut, and only what is too small to be a piece is crumbs.
            let gone = cut - b.left;
            assert!(gone > 0 && came <= gone && (came * 2 > gone || gone < 500) && !w.stands_up(f, &b), "{f:?}: of {gone} over the cut {came} in pieces, {} stands of {had}", b.left);
            for l in w.lost.iter().filter_map(|l| l.shard.as_ref()) { assert!(l.mass.is_finite() && l.mass > 0. && !l.hull.is_empty(), "{f:?}"); }
            fell += 1;
        }
        println!("{fell} figures");
        assert!(fell > 30, "{fell}");
    }
}
