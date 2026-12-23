//! What comes off the things that stand about, as it comes off: a piece with its own weight, middle, speed and spin, that
//! falls, knocks into whatever is there, breaks again if it lands hard, and lies. It is a `Lost` like a dropped sword, and
//! `lost.rs` keeps them all; here is how a stiff piece of something moves, and when one comes off.
//!
//! Joined-ness is asked only where something was cut: a flood from the feet through whoever holds whom. Nothing at rest
//! costs anything, and there are never more than `MOST` of them: the smallest that lies there falls to crumbs for the next.

use crate::ether::{Blow, Body, Cut};
use crate::lost::Lost;
use crate::map::*;
use crate::nav;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{DT, building::PILLAR_BITE, ether::CRUMBS, shards::*, wet::PROP_BITE};
use gem_matter::breaks::Breaks;
use gem_matter::{Figure, GRAIN, NONE, Part, Plan, R, Stuff, V, plan, yaw};

/// The stiff side of a `Lost`: what it weighs, how it resists being turned, and the few points of it that touch things.
#[derive(Clone)]
pub struct Shard {
    pub mass: f32, /// Its parts from its middle, before it turned; and how it has turned since.
    base: Vec<Part>, pub turn: R, /// What a push that turns it comes to, for each unit it weighs, in its own frame.
    ease: R, /// Its outermost points, and the box round all of it.
    hull: Vec<V>, lo: V, hi: V, /// The same in slices along its longest way (0 to 2), each as wide as it is there.
    cuts: Slices, reach: f32, /// Going over, and not off yet.
    hinge: Option<Hinge>, /// It has a foot in the ground, and stays.
    pub rooted: bool, /// Seconds it has hardly moved; how often it has broken already; seconds somebody has leant on it.
    still: f32, worn: u8, leant: f32, /// It has hit somebody on this way down.
    struck: bool, /// Those that broke off each other together lie in each other's way until they have come apart.
    kin: u32, /// It is about to break, from here: so much is broken in a step and no more, and the rest waits its turn.
    due: Option<V>, pub of: Stuff, /// What it weighs against how hard it is to get going: 1, but for what has light stone in it, and less than 0 falls upwards.
    pub falls: f32, /// How far off its middle that pulls: whatever is lightest comes up. Nothing, where all of it falls one way.
    pub(crate) heavy: V, /// It is a chain, and holds something; and so many chains hold it.
    pub(crate) tie: Option<crate::aloft::Tie>, pub moored: u8, /// What lies on it, if it would rise without: which, what that weighs, and where on it.
    pub(crate) laden: Vec<(u32, f32, V)>,
}
/// A tree with the last of its trunk under it: it turns about that, slowly at first.
#[derive(Clone, Copy)]
struct Hinge { at: V, axis: V, far: f32, lean: f32, v: f32 }
/// So many boxes one behind the other are near enough to the shape of anything here: a pillar has a foot, a shaft and a head.
#[derive(Clone, Copy)]
pub(crate) struct Slices { along: usize, of: [(V, V); SLICES] }
const SLICES: usize = 5;
fn part(v: V, k: usize) -> f32 { [v.0, v.1, v.2][k] }
/// Something for a piece to knock into, its foot on the ground `g` high.
#[derive(Clone, Copy)]
pub(crate) struct Block { id: u32, at: V, turn: R, cuts: Slices, reach: f32, v: V, g: f32, kin: u32 }
struct Touch { r: V, n: V, deep: f32, jn: f32, back: f32, v: V, who: u32 }

pub(crate) const G: f32 = 14.;
/// A grain of something made of bigger ones weighs so much more.
fn big(p: &Plan) -> f32 { (p.grain / GRAIN).max(1.).powi(3) }
/// A turn about an axis, `s` seconds of `spin`.
fn turned(spin: V, s: f32) -> R {
    let a = spin.len() * s;
    let (n, (s, c)) = (spin.norm(), a.sin_cos());
    let of = |p: V| p * c + n.cross(p) * s + n * (n.dot(p) * (1. - c));
    R(of(V(1., 0., 0.)), of(V(0., 1., 0.)), of(V(0., 0., 1.)))
}
/// A rotation that many turns have worn is one again.
fn square(r: R) -> R { let a = r.0.norm(); let b = (r.1 - a * a.dot(r.1)).norm(); R(a, b, a.cross(b)) }
fn each(a: V, b: V, f: fn(f32, f32) -> f32) -> V { V(f(a.0, b.0), f(a.1, b.1), f(a.2, b.2)) }
/// Where every place of a body is; only of those that are held is it asked.
fn spot(p: &Plan, parts: &[Part], i: usize) -> V { let s = &p.slots[i]; parts[s.part as usize].put(s.at) }
fn held(b: &Body) -> impl Iterator<Item = usize> + '_ { (0..b.skin.len()).filter(|i| b.skin[*i].held) }
fn slate() -> R { R(V::default(), V::default(), V::default()) }
/// The other way round of a matrix that is the same across its diagonal.
fn undone(m: R) -> R {
    let (a, b, c) = (m.1.cross(m.2), m.2.cross(m.0), m.0.cross(m.1));
    let k = 1. / m.0.dot(a).max(1e-6);
    R(a * k, b * k, c * k)
}

impl Shard {
    /// Works out how what is held of a body moves, posed as `parts` says. `frame`: how the thing it is of stood.
    fn of(f: Figure, b: &Body, held: &[usize], parts: &[Part], frame: R) -> Option<(Shard, V)> {
        let p = plan(f);
        let (mut mid, mut mass, mut up) = (V::default(), 0., 0.);
        for &i in held { let s = b.skin[i].stuff; let w = big(p) * s.heft() * if p.slots[i].core { CORE_WEIGHS } else { 1. }; mid = mid + spot(p, parts, i) * w; mass += w; if s.rises() { up += w; } }
        if mass <= 0. { return None; }
        let mid = mid * (1. / mass);
        let (mut m, mut lo, mut hi, mut reach) = (slate(), V(9., 9., 9.), V(-9., -9., -9.), 0f32);
        let mut at = Vec::with_capacity(held.len());
        let mut heavy = V::default();
        for &i in held {
            let w = big(p) * b.skin[i].stuff.heft() * if p.slots[i].core { CORE_WEIGHS } else { 1. };
            let r = frame.back(spot(p, parts, i) - mid);
            // All of it is balanced about its middle: what rises pulls the other way, and so counts twice.
            if b.skin[i].stuff.rises() { heavy = heavy - r * (2. * w); }
            at.push(r);
            // A grain is not a point, or a splinter would spin for nothing.
            let rr = r.dot(r) + 0.004;
            for (k, c) in [&mut m.0, &mut m.1, &mut m.2].into_iter().enumerate() { let e = [r.0, r.1, r.2][k]; *c = *c + (V((k == 0) as u8 as f32 * rr, (k == 1) as u8 as f32 * rr, (k == 2) as u8 as f32 * rr) - r * e) * w; }
            (lo, hi, reach) = (each(lo, r, f32::min), each(hi, r, f32::max), reach.max(rr));
        }
        let long = hi - lo;
        let along = if long.2 >= long.0.max(long.1) { 2 } else if long.0 >= long.1 { 0 } else { 1 };
        let mut of = [(V(9., 9., 9.), V(-9., -9., -9.)); SLICES];
        // Of every slice, the furthest out to each side: nothing else can be the outermost of anything.
        let mut rim = [(-1f32, V::default()); SLICES * 4 * 8];
        for r in at {
            let u = (part(r, along) - part(lo, along)) / part(long, along).max(GRAIN);
            let c = &mut of[((u * SLICES as f32) as usize).min(SLICES - 1)];
            *c = (each(c.0, r, f32::min), each(c.1, r, f32::max));
            let (a, b) = (part(r, (along + 1) % 3), part(r, (along + 2) % 3));
            let e = &mut rim[((u * (SLICES * 4) as f32) as usize).min(SLICES * 4 - 1) * 8 + (a > 0.) as usize + 2 * (b > 0.) as usize + 4 * (a.abs() > b.abs()) as usize];
            if a * a + b * b > e.0 { *e = (a * a + b * b, r); }
        }
        let mut hull = [(f32::MIN, V::default()); WAYS];
        for (k, h) in hull.iter_mut().enumerate() { let w = way(k); for (_, r) in rim.iter().filter(|e| e.0 >= 0.) { let d = w.dot(*r); if d > h.0 { *h = (d, *r); } } }
        let k = 1. / mass;
        let mut far: Vec<V> = vec![];
        for (_, h) in hull { if far.iter().all(|o| (*o - h).len() > GRAIN * 1.5) { far.push(h); } }
        let base = parts.iter().map(|q| Part { at: frame.back(q.at - mid), turn: R(frame.back(q.turn.0), frame.back(q.turn.1), frame.back(q.turn.2)) }).collect();
        Some((Shard { mass, base, turn: frame, ease: undone(R(m.0 * k, m.1 * k, m.2 * k)), hull: far, lo, hi, cuts: Slices { along, of }, reach: reach.sqrt(), hinge: None, rooted: false, still: 0., worn: 0, leant: 0., struck: false, kin: 0, due: None, of: b.mostly(f), falls: 1. - 2. * up * k, heavy: heavy * k, tie: None, moored: 0, laden: vec![] }, mid))
    }
    /// What a push of `j` at its edge does to how it turns.
    fn yields(&self, j: V) -> V { self.turn.go(self.ease.go(self.turn.back(j))) }
    pub(crate) fn wakes(&mut self) { self.still = 0.; }
    /// How a push at its edge turns it.
    pub(crate) fn turns(&self, j: V) -> V { self.yields(j) }
    /// How high the top of it is over its middle.
    fn top(&self) -> f32 { self.hull.iter().map(|h| self.turn.go(*h).2).fold(0., f32::max) }
    /// And how low the foot of it is under that.
    fn foot(&self) -> f32 { self.hull.iter().map(|h| -self.turn.go(*h).2).fold(0., f32::max) }
    fn block(&self, id: u32, at: V, v: V, g: f32) -> Block { Block { id, at, turn: self.turn, cuts: self.cuts, reach: self.reach, v, g, kin: self.kin } }
}
/// So many ways to look for its outermost points in: the six straight ones, and the rest spread evenly round.
const WAYS: usize = 54;
fn way(k: usize) -> V {
    if k < 6 { let s = if k % 2 == 0 { 1. } else { -1. }; return [V(s, 0., 0.), V(0., s, 0.), V(0., 0., s)][k / 2]; }
    let (n, k) = ((WAYS - 6) as f32, (k - 6) as f32);
    let z = 1. - (2. * k + 1.) / n;
    let (s, c) = (k * 2.399_963).sin_cos();
    let r = (1. - z * z).sqrt();
    V(r * c, r * s, z)
}
impl Slices {
    /// Of a thing that stands, as much as there is of it. A slice with nothing in it holds nothing.
    fn standing(f: Figure, b: &Body) -> Slices {
        let (p, mut parts) = (plan(f), vec![]);
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let mut of = [(V(9., 9., 9.), V(-9., -9., -9.)); SLICES];
        for i in held(b) { let q = spot(p, &parts, i); let c = &mut of[((q.2 / p.size.1 * SLICES as f32).max(0.) as usize).min(SLICES - 1)]; *c = (each(c.0, q, f32::min), each(c.1, q, f32::max)); }
        Slices { along: 2, of }
    }
}
impl Block {
    /// How deep inside it a point is, and the shortest way out.
    fn holds(&self, p: V) -> Option<(f32, V)> {
        let q = p - self.at;
        if q.dot(q) > self.reach * self.reach { return None; }
        let q = self.turn.back(q);
        let inside = |s: usize, q: V| { let (a, b) = (q - self.cuts.of[s].0, self.cuts.of[s].1 - q); a.0.min(a.1).min(a.2).min(b.0).min(b.1).min(b.2) > 0. };
        let s = (0..SLICES).find(|s| inside(*s, q))?;
        let (a, b) = (q - self.cuts.of[s].0, self.cuts.of[s].1 - q);
        let ways = [(a.0, -self.turn.0), (b.0, self.turn.0), (a.1, -self.turn.1), (b.1, self.turn.1), (a.2, -self.turn.2), (b.2, self.turn.2)];
        // Out of one slice and into the next is not out.
        let blocked = |k: usize| k / 2 == self.cuts.along && {
            let d = ways[k].0 + GRAIN * 1.5;
            let to = q + [V(-d, 0., 0.), V(d, 0., 0.), V(0., -d, 0.), V(0., d, 0.), V(0., 0., -d), V(0., 0., d)][k];
            (0..SLICES).any(|o| inside(o, to))
        };
        (0..6).filter(|k| !blocked(*k)).map(|k| ways[k]).min_by(|a, b| a.0.total_cmp(&b.0))
    }
}
impl Lost {
    /// A chain from one place to another: straight if it is as far as it is long, and else as slack as it must be. Each link by itself.
    pub(crate) fn links(&mut self, at: V, to: V) {
        use gem_matter::{aim, aloft::{CHAIN, LINKS, LINK_PARTS}};
        let Some(s) = &mut self.shard else { return };
        let (far, edge) = (to - at, V(1., 0., 0.));
        (s.turn, self.at) = (aim(far, edge), at + far * 0.5);
        let c = far.len().max(0.05);
        let hangs = V(0., 0., -1.) - far.norm() * -far.norm().2;
        let sag = hangs.norm() * if hangs.len() < 0.05 { 0. } else { (c * (CHAIN - c).max(0.)).sqrt() * std::f32::consts::FRAC_2_PI };
        let on = |u: f32| { let q = at + far * u + sag * (u * std::f32::consts::PI).sin(); V(q.0, q.1, q.2.max(GRAIN * 0.5)) };
        gem_matter::pose(self.figure, gem_matter::Act::Idle, 0., &mut self.parts);
        for (i, q) in self.parts.iter_mut().enumerate() {
            let k = (i / LINK_PARTS).min(LINKS - 1) as f32;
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
/// Where the weight of what stands is more than what is left under it can carry: how high, the middle of what is left there,
/// how far that reaches, and which way the rest goes. However it was made to lean, that it could carry: only what leans further
/// than that goes over, so that a crooked tree stands until somebody cuts it.
fn weakest(p: &Plan, b: &Body, at: &[V]) -> Option<(f32, V, f32, V)> {
    const ROW: f32 = GRAIN * 2.5;
    type Row = (f32, V, V, f32);
    let top = held(b).map(|i| at[i].2).fold(0., f32::max);
    let rows = (top / ROW) as usize + 1;
    // Of each row, as it was made and as it is: how many there are, where they are, how that spreads, and what they weigh.
    let (mut made, mut row) = (vec![Row::default(); rows], vec![Row::default(); rows]);
    // What has been taken off the top was on it once.
    let (mut had, mut had_over) = (0., V::default());
    let weighs = |i: usize| b.skin[i].stuff.weighs() * if p.slots[i].core { CORE_WEIGHS } else { 1. };
    for i in 0..b.skin.len() {
        let (q, k) = (at[i], (at[i].2 / ROW).max(0.) as usize);
        let add = |r: &mut Row| *r = (r.0 + 1., r.1 + q, r.2 + V(q.0 * q.0, q.1 * q.1, 0.), r.3 + weighs(i));
        if k >= rows { (had, had_over) = (had + weighs(i), had_over + q * weighs(i)); continue; }
        add(&mut made[k]);
        if b.skin[i].held { add(&mut row[k]); }
    }
    // Where the middle of a row is, how far it reaches that way, how far off the weight over it is, and which way.
    let leans = |r: &Row, over: V| {
        let mid = r.1 * (1. / r.0);
        let wide = V((r.2.0 / r.0 - mid.0 * mid.0).max(0.).sqrt(), (r.2.1 / r.0 - mid.1 * mid.1).max(0.).sqrt(), 0.);
        let off = V(over.0 - mid.0, over.1 - mid.1, 0.);
        let to = off.norm();
        (mid, V(to.0 * wide.0, to.1 * wide.1, 0.).len().max(GRAIN * 0.5), off.len(), to)
    };
    let all: f32 = row.iter().map(|r| r.3).sum();
    let (mut up, mut over) = (0., V::default());
    let mut worst: Option<(f32, usize, V, f32, V)> = None;
    for k in (1..rows).rev() {
        let (r, m) = (&row[k], &made[k]);
        // Next to nothing on it: whatever holds that up will do.
        if up > all * TRIFLE && r.0 > 0. {
            let (mid, reach, off, to) = leans(r, over * (1. / up));
            let limit = if had > 0. { let (_, reach, off, _) = leans(m, had_over * (1. / had)); LEANS_OUT.max(off / reach * LEANS_ON) } else { LEANS_OUT };
            let bad = (off / reach / limit).max(NECK * m.0 / r.0);
            if bad > 1. && worst.is_none_or(|w| bad > w.0) { worst = Some((bad, k, mid, reach, to)); }
        }
        if r.0 > 0. { over = over + r.1 * (r.3 / r.0); up += r.3; }
        if m.0 > 0. { had_over = had_over + m.1 * (m.3 / m.0); had += m.3; }
    }
    worst.map(|(_, k, mid, reach, to)| ((k as f32 + 0.5) * ROW, mid, reach, to))
}

/// What is left of a body weighs so much, in grains of stone: the ones inside of what is solid stand for more than themselves.
pub fn weight(f: Figure, b: &Body) -> f32 { let p = plan(f); held(b).map(|i| b.skin[i].stuff.weighs() * if p.slots[i].core { CORE_WEIGHS } else { 1. }).sum() }

impl World {
    fn dice(&self, id: u32) -> Rng { Rng::named(self.seed ^ id.wrapping_mul(0x9e37_79b1), "shard") }
    /// Some of these places as loose crumbs, thrown about `v`; the rest are only seen to fly.
    fn crumbs(&mut self, b: &mut Body, p: &Plan, parts: &[Part], of: &[usize], v: V, share: f32) {
        let Some(first) = of.first() else { return };
        let mid = spot(p, parts, *first);
        let within = self.within(mid.0, mid.1);
        for &i in of {
            let s = b.drop(&p.slots[i], i);
            let w = |k: usize| ((i as u32 ^ (k as u32) << 13).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536.;
            if s.worth <= 0. && w(1) > share { continue; }
            let at = spot(p, parts, i);
            let (x, y) = self.home(at.0, at.1, at.2, within);
            self.free(s.loose(x, y, at.2.max(GRAIN * 0.5), (v.0 + w(2) * 1.6 - 0.8, v.1 + w(3) * 1.6 - 0.8, v.2 + w(4) * 1.4), false));
        }
    }
    /// These places of a body are a piece by themselves from now on. None if there is too little of it to be one.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cast(&mut self, f: Figure, b: &mut Body, parts: &[Part], frame: R, of: &[usize], v: V, spin: V, worn: u8) -> Option<usize> {
        let p = plan(f);
        if of.len() < LEAST { self.crumbs(b, p, parts, of, v, 1.); return None; }
        let mut body = Body::of(f, false, 0);
        for &i in of { let s = b.drop(&p.slots[i], i); body.put(p, i, s); }
        let (mut s, mid) = Shard::of(f, &body, of, parts, frame)?;
        s.worn = worn;
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        // What is a big thing hardly minds a blow that sends a small one flying.
        let k = (LIGHT / s.mass).clamp(0.12, 1.);
        self.lost.push(Lost { id, figure: f, body, parts: parts.to_vec(), at: mid, v: V(v.0 * k, v.1 * k, v.2 * k), spin: spin * k, rests: false, t: 0., owner: u32::MAX, suit: None, shard: Some(Box::new(s)) });
        Some(self.lost.len() - 1)
    }

    /// After a cut: what is no longer joined to the ground comes away from `b`, and so does what the rest cannot carry any
    /// more. `sim.pose` has it as it stands. Says whether any of it that matters came down.
    pub(crate) fn comes_apart(&mut self, f: Figure, b: &mut Body, frame: R, push: V) -> bool {
        let p = plan(f);
        let parts = std::mem::take(&mut self.sim.pose);
        let at: Vec<V> = (0..p.slots.len()).map(|i| spot(p, &parts, i)).collect();
        let had = b.left;
        // What stood on the ground when it was whole stands on it; what hangs on a wall, by whatever was nearest to that.
        let feet = &feet(f, p).0;
        let all: Vec<usize> = held(b).collect();
        let mut fell = 0;
        for heap in heaps(p, &all) {
            if heap.iter().any(|i| feet[*i]) { continue; }
            fell += heap.len();
            self.sent(f, b, &parts, frame, &heap, push, 0);
        }
        if !hangs(f) && let Some((h, mid, reach, to)) = weakest(p, b, &at) {
            fell += self.topple(f, b, &parts, frame, (h, mid, reach), (to + push * 0.12).norm(), 0.);
        }
        self.sim.pose = parts;
        fell as f32 > had as f32 * 0.25
    }
    /// Whether what rests on a thing still has something under it: any of its top that is joined to its foot. What was not
    /// joined any more has gone already.
    pub(crate) fn bears(&self, f: Figure, b: &Body) -> bool { let (p, top) = (plan(f), plan(f).size.1 - GRAIN * 3.); held(b).any(|i| spot(p, &self.sim.pose, i).2 > top) }
    /// A blast by a thing that stands: what is light goes to pieces, and what is heavy loses its foot on that side and goes over.
    pub(crate) fn blasted(&mut self, i: usize, from: (f32, f32)) {
        let p = self.unprop(i);
        let weighs: f32 = held(&p.body).map(|k| p.body.skin[k].stuff.heft()).sum();
        self.props.push(p);
        if weighs < STOUT { self.falls_apart(i, Some(from)); }
        else if !self.sim.felled.iter().any(|f| f.0 == i) { self.sim.felled.push((i, from)); }
    }
    /// A piece on its way: straight off if it is light, over its own edge if there is something under it.
    #[allow(clippy::too_many_arguments)]
    fn sent(&mut self, f: Figure, b: &mut Body, parts: &[Part], frame: R, of: &[usize], push: V, worn: u8) {
        let p = plan(f);
        let low = of.iter().map(|i| spot(p, parts, *i).2).fold(f32::MAX, f32::min);
        let weighs: f32 = big(p) * of.iter().map(|i| b.skin[*i].stuff.weighs()).sum::<f32>();
        // What weighs less than nothing does not go over: it goes.
        if weighs > LIGHT * 2. && low > 0.2 {
            // It sits on what it was part of until it is over the edge of that.
            let foot: Vec<V> = of.iter().map(|i| spot(p, parts, *i)).filter(|q| q.2 < low + GRAIN * 3.).collect();
            let mid = foot.iter().fold(V::default(), |a, q| a + *q) * (1. / foot.len() as f32);
            let to = V(push.0, push.1, 0.).norm();
            let reach = foot.iter().map(|q| (*q - mid).dot(to)).fold(0., f32::max) * 0.7;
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
        let (x, y, stuff) = (l.at.0, l.at.1, l.body.mostly(f));
        if let Some(s) = &mut l.shard { s.hinge = Some(Hinge { at, axis: V(-to.1, to.0, 0.), far, lean: 0., v: v.max(0.05) }); }
        self.events.push(Event { kind: Ev::Groan, x, y, h, n: stuff as usize as f32 + 0.95, cells: 0, mob: None });
    }

    /// What is left of a thing that is no longer that thing: it stays where it is, in the way as far as it is high.
    pub(crate) fn leaves_stump(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (Some((f, face)), rooted) = (crate::props::stance(t), in_stone(t.kind) || crate::green::is_tree(t.kind)) else { return };
        if t.kind == ThingKind::Ore { return; }
        let Some(k) = self.props.iter().position(|p| p.thing == i && p.body.left > 0) else { return };
        let (mut b, sunk) = { let p = &mut self.props[k]; let rev = p.body.rev; (std::mem::replace(&mut p.body, Body::of(f, false, rev)), p.sunk) };
        let mut parts = vec![];
        crate::props::stand(&self.floor.things[i], sunk, &mut parts);
        let all: Vec<usize> = held(&b).collect();
        for heap in heaps(plan(f), &all) {
            if let Some(k) = self.cast(f, &mut b, &parts, yaw(face), &heap, V::default(), V::default(), 1) { let l = &mut self.lost[k]; l.rests = rooted; if let Some(s) = &mut l.shard { s.rooted = rooted; } }
        }
    }
    /// The stone between the roof and what held it comes down in blocks, with nothing under it any more. Whoever is there the
    /// roof itself has struck already.
    pub(crate) fn pier_falls(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let Some((from, to)) = pier(&self.floor, t) else { return };
        let (x, y, f, p) = (t.x, t.y, Figure::Pillar, plan(Figure::Pillar));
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
            let of: Vec<usize> = held(&b).filter(|i| { let z = spot(p, &parts, *i).2; z >= low && z < to.min(low + tall) }).collect();
            let a = self.dice(i as u32 * 2 + k).between(-3.1, 3.1);
            if let Some(l) = self.cast(f, &mut b, &parts, R::ID, &of, V::default(), V::default(), 1).map(|n| &mut self.lost[n]) {
                // It lets go on one side first, and so never comes to stand on its end.
                (l.v, l.spin) = (V(a.cos() * 0.8, a.sin() * 0.8, 0.), V(-a.sin() * 2.2, a.cos() * 2.2, 0.));
                if let Some(s) = &mut l.shard { s.struck = true; }
            }
        }
    }
    /// A thing goes to pieces where it stands, all that is left of it, away from `from`.
    pub(crate) fn falls_apart(&mut self, i: usize, from: Option<(f32, f32)>) {
        let t = &self.floor.things[i];
        if t.kind == ThingKind::Ore { return; }
        let (x, y, face) = (t.x, t.y, crate::props::stance(t).map_or(t.face, |s| s.1));
        let mut parts = vec![];
        let k = self.props.iter().position(|p| p.thing == i);
        let f = match crate::props::stand(t, k.map_or(0., |k| self.props[k].sunk), &mut parts) {
            Some(f) => f,
            None if t.kind == ThingKind::Urn => { gem_matter::pose(Figure::Urn, gem_matter::Act::Idle, 0., &mut parts); for q in &mut parts { *q = Part { at: yaw(face).go(q.at) + V(x, y, 0.), turn: yaw(face).then(q.turn) }; } Figure::Urn }
            None => return,
        };
        let mut b = match k { Some(k) => { let p = &mut self.props[k]; let rev = p.body.rev; std::mem::replace(&mut p.body, Body::of(f, false, rev)) } None => Body::of(f, true, 0) };
        let push = from.map_or(V::default(), |(fx, fy)| { let d = (x - fx).hypot(y - fy).max(0.1); V((x - fx) / d, (y - fy) / d, 0.6) * (BLOWN / d.max(0.6)) });
        let all: Vec<usize> = held(&b).collect();
        for heap in heaps(plan(f), &all) {
            let n = self.cast(f, &mut b, &parts, yaw(face), &heap, push, V::default(), 0);
            if let Some(l) = n.map(|n| &mut self.lost[n]) { l.v = push; if let Some(s) = &mut l.shard { s.due = Some(V(x, y, 0.4)); } }
        }
    }
    /// A pillar whose foot is taken from under it goes over, away from whatever did it.
    pub(crate) fn undermined(&mut self, i: usize, from: Option<(f32, f32)>) {
        let t = &self.floor.things[i];
        let Some((f, face)) = crate::props::stance(t) else { return };
        let (x, y) = (t.x, t.y);
        let mut p = self.unprop(i);
        if (p.body.left as f32) < p.body.skin.len() as f32 * 0.55 { self.props.push(p); return; }
        let mut parts = vec![];
        crate::props::stand(&self.floor.things[i], p.sunk, &mut parts);
        let a = self.dice(i as u32).between(-3.1, 3.1);
        let to = from.map_or(V(a.cos(), a.sin(), 0.), |(fx, fy)| V(x - fx, y - fy, 0.).norm());
        let to = if to.len() < 0.5 { V(a.cos(), a.sin(), 0.) } else { to };
        let pl = plan(f);
        // A bite out of the side of it that was struck, right across.
        let bite: Vec<usize> = held(&p.body).filter(|k| { let q = spot(pl, &parts, *k) - V(x, y, 0.42); let k = q.0 * to.0 + q.1 * to.1; q.2.abs() < 0.1 + 0.25 * (-k).max(0.) }).collect();
        self.crumbs(&mut p.body, pl, &parts, &bite, V(-to.0, -to.1, 0.3), CRUMBS);
        self.topple(f, &mut p.body, &parts, yaw(face), (0.42, V(x, y, 0.), 0.2), to, 0.5);
        self.props.push(p);
    }

    /// Places of a body go each its own way: by what they are of, along the grain of it.
    #[allow(clippy::too_many_arguments)]
    fn shatters(&mut self, f: Figure, b: &mut Body, parts: &[Part], frame: R, of: &[usize], hit: V, v: V, spin: V, worn: u8) {
        let p = plan(f);
        let Some(first) = of.first() else { return };
        let stuff = crate::groan::loudest(of.iter().map(|i| b.skin[*i].stuff)).unwrap_or(b.skin[*first].stuff);
        let how = stuff.breaks();
        let at: Vec<V> = of.iter().map(|i| spot(p, parts, *i)).collect();
        let mid = at.iter().fold(V::default(), |a, q| a + *q) * (1. / at.len() as f32);
        let mut d = self.dice(self.sim.next_id ^ 0x55);
        // Its longest way, in the frame it was made in.
        let (mut lo, mut hi) = (V(99., 99., 99.), V(-99., -99., -99.));
        for q in &at { let r = frame.back(*q - mid); (lo, hi) = (each(lo, r, f32::min), each(hi, r, f32::max)); }
        let size = hi - lo;
        let axis = if size.2 >= size.0.max(size.1) { frame.2 } else if size.0 >= size.1 { frame.0 } else { frame.1 };
        let long = size.0.max(size.1).max(size.2);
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
            let near = (0..seeds.len()).min_by(|a, b| { let r = |k: usize| { let r = *q - seeds[k]; if how == Breaks::Splinters { let r = r - axis * r.dot(axis); r.dot(r) } else { r.dot(r) } }; r(*a).total_cmp(&r(*b)) }).unwrap_or(0) as u32;
            let key = near + if how == Breaks::Splinters { 8 * p.slots[*i].part as u32 } else { 0 };
            match cells.iter_mut().find(|c| c.0 == key) { Some(c) => c.1.push(*i), None => cells.push((key, vec![*i])) }
        }
        self.crumbs(b, p, parts, &chips, V(v.0 * 0.5, v.1 * 0.5, 0.8), CRUMBS);
        let kin = self.sim.next_id;
        let mut all: Vec<Vec<usize>> = cells.into_iter().flat_map(|c| heaps(p, &c.1)).collect();
        all.sort_by_key(|h| (std::cmp::Reverse(h.len()), h[0]));
        for (k, heap) in all.into_iter().enumerate() {
            if k >= PIECES || how == Breaks::Gives { self.crumbs(b, p, parts, &heap, v * 0.5, CRUMBS); continue; }
            let own = heap.iter().fold(V::default(), |a, i| a + spot(p, parts, *i)) * (1. / heap.len() as f32) - mid;
            let mut d = self.dice(self.sim.next_id);
            let out = own * d.between(1.2, 2.6);
            let kick = V(d.between(-0.3, 0.3), d.between(-0.3, 0.3), d.between(0., 0.5));
            let n = self.cast(f, b, parts, frame, &heap, v + spin.cross(own) + out + kick, spin * 0.6 + V(d.between(-2., 2.), d.between(-2., 2.), d.between(-1.5, 1.5)), worn + 1);
            if let Some(s) = n.and_then(|n| self.lost[n].shard.as_mut()) { s.kin = kin; }
        }
    }

    // ------------------------------------------------------------ on the move
    /// All of them, a step on.
    pub(crate) fn shards_step(&mut self, lost: &mut Vec<Lost>) {
        self.chains_step(lost);
        self.leans_on(lost);
        if lost.iter().any(|l| l.shard.as_ref().is_some_and(|s| !l.rests || s.due.is_some())) {
            let g = |w: &World, x: f32, y: f32| w.floor.ground_at(x, y);
            let mut blocks: Vec<Block> = lost.iter().filter_map(|l| l.shard.as_ref().filter(|s| s.hinge.is_none() && s.tie.is_none()).map(|s| s.block(l.id, l.at, l.v, g(self, l.at.0, l.at.1)))).collect();
            let near = |x: f32, y: f32| lost.iter().any(|l| l.shard.is_some() && !l.rests && (l.at.0 - x).abs().max((l.at.1 - y).abs()) < 2.5);
            for t in self.floor.things.iter().filter(|t| t.solid && !t.gone && near(t.x, t.y)) {
                let (r, h) = crate::props::stance(t).map_or((0.36, 0.8), |(f, _)| { let s = plan(f).size; ((s.0 * 0.45).min(0.4), s.1) });
                let mut cuts = Slices { along: 2, of: [(V(-r, -r, 0.), V(r, r, h)); SLICES] };
                // One that has been cut is only what is left of it. Worked out when that changes.
                if let Some(p) = self.props.iter().find(|p| p.thing == t.id) {
                    let known = &mut self.sim.stumps;
                    let k = known.iter().position(|s| s.0 == t.id).unwrap_or_else(|| { known.push((t.id, u32::MAX, cuts)); known.len() - 1 });
                    if known[k].1 != p.body.left { (known[k].1, known[k].2) = (p.body.left, Slices::standing(crate::props::stance(t).map_or(Figure::Urn, |s| s.0), &p.body)); }
                    cuts = known[k].2;
                }
                blocks.push(Block { id: u32::MAX, at: V(t.x, t.y, 0.), turn: yaw(crate::props::stance(t).map_or(t.face, |s| s.1)), cuts, reach: r * 1.5 + h, v: V::default(), g: g(self, t.x, t.y), kin: 0 });
            }
            let (mut hard, mut woken) = (vec![], vec![]);
            for (k, l) in lost.iter_mut().enumerate().filter(|(_, l)| l.shard.is_some()) {
                l.t += DT;
                if l.rests { continue; }
                if let Some((at, speed)) = self.shard_moves(l, &blocks, &mut woken) { hard.push((k, at, speed)); }
                self.shard_strikes(l);
            }
            // Of all that touched something at rest, only the hardest knock moves it.
            woken.sort_by(|a: &(u32, V), b| a.0.cmp(&b.0).then(b.1.len().total_cmp(&a.1.len())));
            woken.dedup_by_key(|w| w.0);
            for (id, v) in woken { if let Some(l) = lost.iter_mut().find(|l| l.id == id && l.rests) && let Some(s) = &mut l.shard && !s.rooted { (l.rests, s.still) = (false, 0.); l.v = l.v + v * (1. / s.mass).min(1.); } }
            hard.sort_by_key(|h| std::cmp::Reverse(h.0));
            for (k, at, speed) in hard { self.shard_lands(lost, k, at, speed); }
            // The oldest first, and never less than one.
            let mut left = if self.sim.felled.is_empty() { BREAKS as i32 } else { 0 };
            while left > 0 && let Some((k, at)) = lost.iter().enumerate().filter_map(|(k, l)| Some((k, l.id, l.shard.as_ref()?.due?))).min_by_key(|d| d.1).map(|d| (d.0, d.2)) {
                let l = lost.swap_remove(k);
                left -= l.body.left as i32;
                self.shard_breaks(l, at);
            }
        } else { for l in lost.iter_mut().filter(|l| l.shard.is_some()) { l.t += DT; } }
        // One a step: a blast between four of them has them all over in no time.
        if !self.sim.felled.is_empty() { let (i, from) = self.sim.felled.remove(0); if !self.floor.things[i].gone { self.undermined(i, Some(from)); } }
        // What nobody has touched for long enough goes the way of the rest, the small ones first.
        let mut k = 0;
        while k < lost.len() {
            let Some(s) = lost[k].shard.as_ref() else { k += 1; continue };
            let lasts = if s.rooted || s.tie.is_some() || s.moored > 0 { f32::INFINITY } else if s.mass < SMALL { LASTS.0 } else { LASTS.1 };
            // Up there it is out of sight.
            if s.falls < 0. && !lost[k].rests && lost[k].at.2 > crate::tuning::aloft::GONE { lost.swap_remove(k); continue; }
            if lost[k].t < lasts { k += 1; continue; }
            let l = lost.swap_remove(k);
            self.shard_crumbles(l);
        }
    }
    /// Never more than there is room for: whatever is smallest of those that lie there is crumbs, or else of all.
    pub(crate) fn shards_trim(&mut self) {
        loop {
            let all = self.lost.iter().enumerate().filter_map(|(k, l)| l.shard.as_ref().map(|s| (k, l.rests, s)));
            let moving = all.clone().filter(|a| !a.1).count() > MOVING;
            if all.clone().count() <= MOST && !moving { return; }
            let Some((k, ..)) = all.filter(|a| !moving || !a.1).min_by(|a, b| (a.2.rooted || a.2.moored > 0 || a.2.tie.is_some(), !a.1).cmp(&(b.2.rooted || b.2.moored > 0 || b.2.tie.is_some(), !b.1)).then(a.2.mass.total_cmp(&b.2.mass)).then(self.lost[a.0].id.cmp(&self.lost[b.0].id))) else { return };
            let l = self.lost.swap_remove(k);
            self.shard_crumbles(l);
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
            // What lies on it, and what lies on that.
            let mut under = vec![under];
            let mut on: Vec<(u32, f32, V)> = vec![];
            let mut n = 0;
            while n < under.len() {
                let b = under[n];
                n += 1;
                for l in lost.iter().filter(|l| l.id != id && l.at.2 > at.2 && !on.iter().any(|o| o.0 == l.id)).collect::<Vec<_>>() {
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
            // Whoever lies on what moves is not at rest.
            if !lost[k].rests { let ids: Vec<u32> = lost[k].shard.as_ref().map(|s| s.laden.iter().map(|q| q.0).collect()).unwrap_or_default(); for l in lost.iter_mut().filter(|l| ids.contains(&l.id)) { l.rests = false; } }
        }
    }
    fn shard_crumbles(&mut self, mut l: Lost) { let all: Vec<usize> = held(&l.body).collect(); let f = l.figure; self.crumbs(&mut l.body, plan(f), &l.parts, &all, V::default(), CRUMBS * 0.5); }

    /// One of them for one step. Says where it hit something hard, and how fast it was going there.
    fn shard_moves(&mut self, l: &mut Lost, blocks: &[Block], woken: &mut Vec<(u32, V)>) -> Option<(V, f32)> {
        let g = self.floor.ground_at(l.at.0, l.at.1);
        let id = l.id;
        let mut s = l.shard.take()?;
        if let Some(mut h) = s.hinge.take() {
            // Upside down, a pendulum: the further over, the faster.
            h.v += 1.1 * G / h.far.max(0.2) * (h.lean + 0.02).sin() * DT;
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
        let mut hard: Option<(V, f32)> = None;
        // Only what it could reach in this step.
        let blocks: Vec<&Block> = blocks.iter().filter(|b| b.id != id && !s.laden.iter().any(|q| q.0 == b.id) && (b.kin == 0 || b.kin != s.kin || l.t > PARTS_IN) && { let d = b.at + V(0., 0., b.g - g) - l.at; d.len() < b.reach + s.reach + 0.2 }).collect();
        const PARTS: usize = 2;
        let dt = DT / PARTS as f32;
        let mut touching = false;
        for _ in 0..PARTS {
            l.v.2 -= G * s.falls * dt;
            if s.falls < 1. {
                crate::aloft::drifts(l, &s.turn.go(s.heavy), |j| s.yields(j), s.falls, G, dt);
                let all = 1. / (s.mass + s.laden.iter().map(|q| q.1.abs()).sum::<f32>());
                for (_, w, r) in &s.laden { let j = V(0., 0., -G * w * all * dt); l.v = l.v + j; l.spin = l.spin + s.yields(r.cross(j)); }
            }
            let mut on: Vec<Touch> = vec![];
            for q in &s.hull {
                let r = s.turn.go(*q);
                let p = l.at + r;
                let mut meets = |n: V, deep: f32, v: V, who: u32| if deep > 0. { on.push(Touch { r, n, deep, jn: 0., back: 0., v, who }) };
                let (i, open) = { let i = self.floor.idx(p.0, p.1); (i, self.floor.tiles[i].open() && self.floor.flags[i] & OPAQUE == 0) };
                if open { let top = self.floor.ceil_at(p.0, p.1) - g; if p.2 > top { meets(V(0., 0., -1.), p.2 - top, V::default(), u32::MAX); } let low = self.floor.ground_at(p.0, p.1) - g; if low - p.2 < 0.45 { meets(V(0., 0., 1.), low + GRAIN * 0.5 - p.2, V::default(), u32::MAX); } }
                else if let Some((n, deep)) = self.out_of_stone(p, l.at, i) { meets(n, deep, V::default(), u32::MAX); }
                for b in &blocks {
                    if let Some((deep, n)) = b.holds(p + V(0., 0., g - b.g)) { if deep < 0.3 { meets(n, deep, b.v, b.id); } }
                }
            }
            touching |= !on.is_empty();
            // How fast each was coming in, before any of them pushes.
            for c in &mut on {
                let into = -(l.v + l.spin.cross(c.r) - c.v).dot(c.n);
                if into > BOUNCES { c.back = into * if s.of.breaks() == Breaks::Gives { 0. } else { 0.22 }; }
                if into > 1. && hard.is_none_or(|h| into > h.1) { hard = Some((l.at + c.r, into)); }
                if into > 1. && c.who != u32::MAX { woken.push((c.who, c.n * (-into * 0.25 * s.mass.min(LIGHT * 20.)))); }
            }
            for _ in 0..8 { for c in &mut on {
                let v = l.v + l.spin.cross(c.r) - c.v;
                let give = |n: V| 1. / (1. + n.dot(s.yields(c.r.cross(n)).cross(c.r)));
                let was = c.jn;
                c.jn = (was + (c.back - v.dot(c.n)) * give(c.n)).max(0.);
                let j = c.n * (c.jn - was);
                (l.v, l.spin) = (l.v + j, l.spin + s.yields(c.r.cross(j)));
                let v = l.v + l.spin.cross(c.r) - c.v;
                let slip = v - c.n * v.dot(c.n);
                let k = slip.len();
                if k > 1e-4 { let t = slip * (1. / k); let j = t * -(k * give(t)).min(RUBS * (c.jn - was).max(c.jn * 0.125)); (l.v, l.spin) = (l.v + j, l.spin + s.yields(c.r.cross(j))); }
            } }
            if l.spin.len() > 14. { l.spin = l.spin * (14. / l.spin.len()); }
            if l.v.len() > FASTEST { l.v = l.v * (FASTEST / l.v.len()); }
            l.at = l.at + l.v * dt;
            s.turn = turned(l.spin, dt).then(s.turn);
            // What is too deep in something is moved out of it, and gets no speed from that.
            let mut out = V::default();
            for c in &on { let most = if c.who == u32::MAX { 0.02 } else { 0.006 }; let d = ((c.deep - GRAIN * 0.25) * 0.3).min(most) - out.dot(c.n); if d > 0. { out = out + c.n * d; } }
            l.at = l.at + out;
        }
        s.turn = square(s.turn);
        // Ground that drops or rises under its middle does not move it.
        l.at.2 += g - self.floor.ground_at(l.at.0, l.at.1);
        // The longer it has been at it, the sooner it lies.
        if touching { let tired = 1. - (l.t * 0.02).min(0.08); (l.v, l.spin) = (l.v * (0.992 * tired), l.spin * (0.975 * tired)); }
        // By a chain it lies as it would on something, and so does what has the air to lie on.
        touching |= s.moored > 0 || s.falls.abs() < HANGS;
        let slow = l.v.dot(l.v) + l.spin.dot(l.spin) * s.reach * s.reach < 0.05;
        s.still = if slow && touching { s.still + DT } else { 0. };
        // A corner in a wall can keep one trembling for ever; it is given so long.
        if s.still > LIES || touching && l.t > SETTLES { (l.rests, l.v, l.spin, s.struck, l.t) = (true, V::default(), V::default(), false, 0.); }
        let i = self.floor.idx(l.at.0, l.at.1);
        if !self.floor.tiles[i].open() || l.at.2 < -0.5 { let to = self.within(l.at.0, l.at.1); (l.at.0, l.at.1, l.at.2) = (to.0, to.1, l.at.2.max(0.2)); l.v = V::default(); }
        l.shard = Some(s);
        l.poses();
        hard
    }
    fn stone_at(&self, p: V) -> bool { let i = self.floor.idx(p.0, p.1); !self.floor.tiles[i].open() || self.floor.flags[i] & OPAQUE != 0 }
    /// The nearest face of the stone a point is in that has open floor before it, on the side its piece is.
    fn out_of_stone(&self, p: V, from: V, i: usize) -> Option<(V, f32)> {
        let (u, v, w) = (p.0 - p.0.floor(), p.1 - p.1.floor(), self.floor.w);
        let open = |j: i32| self.floor.tiles.get((i as i32 + j) as usize).is_some_and(|t| t.open()) && self.floor.flags[(i as i32 + j) as usize] & OPAQUE == 0;
        [(1. - u, V(1., 0., 0.), 1), (u, V(-1., 0., 0.), -1), (1. - v, V(0., 1., 0.), w), (v, V(0., -1., 0.), -w)].into_iter()
            .filter(|c| open(c.2) && (from - p).dot(c.1) > 0.).min_by(|a, b| a.0.total_cmp(&b.0)).map(|c| (c.1, c.0))
    }

    /// It has come down on something at that speed: it says so, and breaks if that is more than its stuff bears.
    fn shard_lands(&mut self, lost: &mut [Lost], k: usize, at: V, speed: f32) {
        let l = &lost[k];
        let Some(s) = &l.shard else { return };
        let (how, mass, x, y, f) = (s.of.breaks(), s.mass, l.at.0, l.at.1, l.figure);
        let loud = speed * (mass / LIGHT).sqrt();
        if loud > 1.4 {
            self.events.push(Event { kind: Ev::Chip, x: at.0, y: at.1, h: at.2.max(0.05), n: f as usize as f32, cells: (loud * 25.).min(260.) as u64, mob: None });
            if loud > 4. { self.noise(x, y, crate::tuning::noise::HIT, false); }
        }
        let bears = match how { Breaks::Blocks => 2.6, Breaks::Splinters => 3.4, Breaks::Shatters => 1.6, Breaks::Rings | Breaks::Gives => return };
        // The smaller it is the more it stands.
        if speed < bears * (LIGHT * 3. / mass).max(1.).sqrt() || s.worn >= WEARS || (l.body.left as usize) < LEAST * 3 { return; }
        if let Some(s) = &mut lost[k].shard { s.due = Some(at); }
    }
    fn shard_breaks(&mut self, mut l: Lost, at: V) {
        let Some(s) = l.shard.take() else { return };
        let f = l.figure;
        let all: Vec<usize> = held(&l.body).collect();
        let v = V(l.v.0 * 0.7, l.v.1 * 0.7, l.v.2.max(0.) + 0.2);
        self.shatters(f, &mut l.body, &l.parts, s.turn, &all, at, v, l.spin * 0.5, s.worn);
    }

    /// Whoever is under it as it comes down.
    fn shard_strikes(&mut self, l: &mut Lost) {
        let Some(s) = &l.shard else { return };
        if s.struck || s.mass < HURTS { return; }
        let on = |x: f32, y: f32, r: f32, tall: f32| {
            let q = V(x, y, 0.) - V(l.at.0, l.at.1, 0.);
            if q.0.hypot(q.1) > s.reach + r { return None; }
            (1..=6).map(|k| V(x, y, tall * k as f32 / 6.)).find_map(|p| {
                let c = s.turn.back(p - l.at);
                let far = c - each(each(c, s.lo, f32::max), s.hi, f32::min);
                let v = l.v + l.spin.cross(p - l.at);
                (far.len() < r).then_some(v.len()).filter(|v| *v > 1.8)
            })
        };
        let (x, y) = (l.at.0, l.at.1);
        let harm = |v: f32| ((s.mass / WHOLE).sqrt() * v * 1.6).round().clamp(1., 8.) as i32;
        let mut struck = false;
        if on(self.player.x, self.player.y, 0.2, 1.6).is_some_and(|v| s.mass * v > HURTS_YOU) {
            struck = true;
            self.hurt(match s.of.breaks() { Breaks::Blocks => "falling stone", Breaks::Splinters => "falling timber", _ => "something that fell" }, x, y);
        }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.fightable() && !m.gone && m.mode != Mode::Dead && m.h < 1.2 && !matches!(m.kind, MobKind::Warden | MobKind::Crown)) {
            let Some(v) = on(m.x, m.y, m.girth().max(0.15), 1.5) else { continue };
            struck = true;
            self.wound(m, harm(v), (m.y - y).atan2(m.x - x), 0.4, Cut::Ball { eye: V(m.x, m.y, 2.5), dir: V(0., 0., -1.) });
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        if struck && let Some(s) = &mut l.shard { s.struck = true; }
    }

    // ------------------------------------------------------------ in the way
    /// A piece too high to step over is in the way of whoever walks. Leant on it slides, and one that has nowhere to go
    /// gives in the end: nobody is ever shut in by something they knocked down.
    fn leans_on(&mut self, lost: &mut Vec<Lost>) {
        let mut done = vec![];
        for l in lost.iter_mut() {
            let (at, id) = (l.at, l.id);
            let Some(s) = &mut l.shard else { continue };
            if s.hinge.is_some() || !l.rests && l.v.len() > 1. || at.2 + s.top() < STEPS || s.tie.is_some() || s.falls < 1. && at.2 - s.foot() > HEAD { continue; }
            let near = |x: f32, y: f32| (x - at.0).hypot(y - at.1) < s.reach + 0.4;
            // How far out of it, and which way, somebody of that width has to go.
            let out = |s: &Shard, x: f32, y: f32, r: f32| {
                let c = s.turn.back(V(x, y, at.2.max(0.15)) - at);
                let q = each(each(c, s.lo, f32::max), s.hi, f32::min);
                let d = s.turn.go(c - q);
                let far = d.0.hypot(d.1);
                if d.2.abs() > 0.3 || far > r { return None; }
                if far > 1e-3 { return Some((d.0 / far, d.1 / far, r - far)); }
                let d = (x - at.0).hypot(y - at.1).max(1e-3);
                Some(((x - at.0) / d, (y - at.1) / d, 0.06))
            };
            let mut push = V::default();
            let mut leant = false;
            let (px, py) = (self.player.x, self.player.y);
            if near(px, py) && let Some((nx, ny, deep)) = out(s, px, py, crate::tuning::PLAYER_R * 0.8) {
                let to = (px + nx * deep.min(0.08), py + ny * deep.min(0.08));
                if !nav::bumps(&self.floor, to.0, to.1, crate::tuning::PLAYER_R * 0.9, &self.sim.walk) { (self.player.x, self.player.y) = to; }
            }
            // Held between it and a wall one does not move, and leans on it all the same: it counts where one wants to go.
            if near(px, py) && let Some((nx, ny, _)) = out(s, px, py, crate::tuning::PLAYER_R * 1.4) {
                let into = -(self.sim.wants.0 * nx + self.sim.wants.1 * ny);
                if into > 0.3 { leant = true; push = push - V(nx, ny, 0.) * into.min(3.); }
            }
            for m in self.mobs.iter_mut().filter(|m| m.h < 0.4 && !m.gone && !matches!(m.mode, Mode::Dead | Mode::Sleep | Mode::Away) && near(m.x, m.y)) {
                let Some((nx, ny, deep)) = out(s, m.x, m.y, m.girth().max(0.15)) else { continue };
                let to = (m.x + nx * deep.min(0.05), m.y + ny * deep.min(0.05));
                if !nav::bumps(&self.floor, to.0, to.1, 0.2, &self.sim.walk) { (m.x, m.y) = to; }
                if m.moving { leant = true; push = push - V(nx, ny, 0.) * 1.5; }
            }
            if !leant { s.leant = (s.leant - DT * 0.25).max(0.); continue; }
            s.leant += DT;
            // What is left standing was cut through once: its foot has cracked, and gives like the rest.
            if s.rooted { if s.leant > GIVES { (s.rooted, s.leant) = (false, 0.); } continue; }
            // It has to be got going, and then it grates along.
            if s.leant > 0.15 { let k = (LIGHT * 4. / s.mass).min(1.); (l.rests, s.still) = (false, 0.); l.v = V(push.0 * k, push.1 * k, l.v.2.min(0.)); }
            if s.leant > GIVES && s.moored == 0 { done.push(id); s.leant = 0.; }
        }
        for id in done {
            let Some(k) = lost.iter().position(|l| l.id == id) else { continue };
            let mut l = lost.swap_remove(k);
            let Some(s) = l.shard.take() else { continue };
            let all: Vec<usize> = held(&l.body).collect();
            let (f, at) = (l.figure, l.at);
            if s.worn > WEARS || s.of.breaks() == Breaks::Rings { l.shard = Some(s); self.shard_crumbles(l); } else { self.shatters(f, &mut l.body, &l.parts, s.turn, &all, at, V::default(), V::default(), s.worn); }
        }
    }

    // ------------------------------------------------------------ struck
    /// The piece a blow from the player along `angle` would meet first within `reach`, and how far off it is.
    pub(crate) fn shard_ahead(&self, angle: f32, reach: f32) -> Option<(usize, f32)> {
        let (x, y) = (self.player.x, self.player.y);
        let (d, tilt) = (V(angle.cos(), angle.sin(), 0.), self.sim.pitch.tan());
        let far = nav::ray(&self.floor, x, y, angle, reach);
        self.lost.iter().enumerate().filter_map(|(k, l)| {
            let s = l.shard.as_ref()?;
            if (l.at.0 - x).hypot(l.at.1 - y) > reach + s.reach { return None; }
            let g = self.floor.ground_at(x, y) - self.floor.ground_at(l.at.0, l.at.1);
            // Along the line of sight, a hand to either side of it.
            (1..=(far / 0.06) as i32).map(|k| k as f32 * 0.06).find(|k| {
                let p = V(x + d.0 * k, y + d.1 * k, crate::tuning::EYE_H - 0.1 + tilt * k + g);
                let c = s.turn.back(p - l.at);
                (c - each(each(c, s.lo, f32::max), s.hi, f32::min)).len() < 0.12
            }).map(|far| (k, far))
        }).min_by(|a, b| a.1.total_cmp(&b.1).then(self.lost[a.0].id.cmp(&self.lost[b.0].id)))
    }
    /// A blow on a piece that lies there, or is on its way: it is cut like what it came off.
    pub(crate) fn shard_cut(&mut self, k: usize, damage: i32, angle: f32, cut: Cut) {
        let mut l = self.lost.swap_remove(k);
        let Some(s) = l.shard.take() else { return self.lost.push(l) };
        let f = l.figure;
        let bite = if s.of.breaks() == Breaks::Blocks { PILLAR_BITE } else { PROP_BITE };
        let share = (damage as f32 * bite * l.body.skin.len() as f32 / l.body.left.max(1) as f32).min(1.);
        self.sim.pose.clone_from(&l.parts);
        let push = V(angle.cos(), angle.sin(), 0.);
        self.carve(f, &mut l.body, &Blow { share, cut, push: (push.0, push.1), at: l.at, iron: false, built: true, apart: true, weight: 0, who: None }, |_| false);
        self.noise(l.at.0, l.at.1, crate::tuning::noise::HIT, true);
        let p = plan(f);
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
            new.rests = stays;
            if let Some(q) = &mut new.shard { (q.rooted, q.struck, q.leant, q.tie) = (stays && tie.is_none(), s.struck, s.leant, tie); if n == 0 && !s.rooted { q.hinge = s.hinge; } }
            if n == 0 { new.id = was; }
        }
        if let Some(t) = s.tie.filter(|_| !holds) { self.unmoored(t.on); }
    }
    /// A blast throws what lies about, and breaks what is near.
    pub(crate) fn shards_blown(&mut self, x: f32, y: f32, r: f32) {
        let mut lost = std::mem::take(&mut self.lost);
        let mut k = 0;
        while k < lost.len() {
            let (at, far) = (lost[k].at, (lost[k].at.0 - x).hypot(lost[k].at.1 - y));
            if lost[k].shard.is_none() || far > r || !nav::clear(&self.floor, x, y, at.0, at.1, false) { k += 1; continue; }
            let d = far.max(0.2);
            let v = V((at.0 - x) / d, (at.1 - y) / d, 0.8) * (BLOWN * (1. - far / r * 0.7));
            let near = far < r * 0.6;
            let l = &mut lost[k];
            if near && l.shard.as_ref().is_some_and(|s| s.worn <= WEARS) {
                let mut l = lost.swap_remove(k);
                let Some(s) = l.shard.take() else { continue };
                let all: Vec<usize> = held(&l.body).collect();
                self.shatters(l.figure, &mut l.body, &l.parts, s.turn, &all, V(x, y, 0.2), v, l.spin, s.worn);
                continue;
            }
            if let Some(s) = &mut l.shard && !s.rooted { (l.rests, s.still, l.t, s.hinge) = (false, 0., 0., None); l.v = v * (LIGHT * 2. / s.mass).clamp(0.15, 1.); l.spin = V(-v.1, v.0, 0.) * 1.5; }
            k += 1;
        }
        lost.append(&mut self.lost);
        self.lost = lost;
    }
    /// A shove at what lies in front of the player. Says whether there was anything.
    pub(crate) fn shard_shoved(&mut self, reach: f32) -> bool {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let near = |l: &Lost| { let s = l.shard.as_ref()?; let d = (l.at.0 - x).hypot(l.at.1 - y); (!s.rooted && s.hinge.is_none() && d - s.reach < reach && crate::sim::angle_gap((l.at.1 - y).atan2(l.at.0 - x), face) < 0.8).then_some(d) };
        let Some((k, _)) = self.lost.iter().enumerate().filter_map(|(k, l)| Some((k, near(l)?))).min_by(|a, b| a.1.total_cmp(&b.1)) else { return false };
        let l = &mut self.lost[k];
        if let Some(s) = &mut l.shard {
            let k = (LIGHT * 3. / s.mass).sqrt().clamp(0.2, 1.);
            (l.rests, s.still, l.t) = (false, 0., 0.);
            (l.v, l.spin) = (V(face.cos() * 4., face.sin() * 4., 1.2) * k, V(-face.sin(), face.cos(), 0.) * (3. * k));
        }
        true
    }

    // ------------------------------------------------------------ kept
    /// One of them in words and numbers, for `scene`: whose blueprint, where, how it is turned, and whether it is rooted.
    pub(crate) fn shard_text(l: &Lost) -> Option<String> {
        let s = l.shard.as_ref()?;
        let q = |v: V| format!("{:.4},{:.4},{:.4}", v.0, v.1, v.2);
        let tie = s.tie.map_or(String::new(), |t| format!(",{},{}", q(t.at), q(t.end)));
        Some(format!("{},{},{},{},{},{},{}{tie}", l.figure as usize, q(l.at), q(s.turn.0), q(s.turn.1), q(s.turn.2), s.rooted as u8, s.worn))
    }
    /// And back; `body` is what is held of it.
    pub(crate) fn shard_from(&mut self, n: &[f32], body: impl FnOnce(Figure) -> Option<Body>) -> Option<()> {
        let [f, x, y, z, a, b, c, d, e, g, h, i, j, rooted, worn, ref tie @ ..] = *n else { return None };
        // What a chain is made fast to it finds by itself: whatever is at the end of it.
        let tie = match *tie { [] => None, [a, b, c, x, y, z] if f as usize == Figure::Chain as usize => Some(crate::aloft::Tie::from(V(a, b, c), V(x, y, z))), _ => return None };
        let f = *Figure::ALL.get(f as usize)?;
        let b_ = body(f)?;
        let turn = square(R(V(a, b, c), V(d, e, g), V(h, i, j)));
        if [turn.0, turn.1, turn.2].iter().any(|v| (v.len() - 1.).abs() > 0.01) { return None; }
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        for q in &mut parts { *q = Part { at: turn.go(q.at), turn: turn.then(q.turn) }; }
        let all: Vec<usize> = held(&b_).collect();
        let (_, mid) = Shard::of(f, &b_, &all, &parts, turn)?;
        for q in &mut parts { q.at = q.at + V(x, y, z) - mid; }
        let (mut s, at) = Shard::of(f, &b_, &all, &parts, turn)?;
        (s.rooted, s.worn, s.tie) = (rooted > 0., worn as u8, tie);
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure: f, body: b_, parts, at, v: V::default(), spin: V::default(), rests: true, t: 0., owner: u32::MAX, suit: None, shard: Some(Box::new(s)) });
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
/// What has no foot.
fn hangs(f: Figure) -> bool { !plan(f).slots.is_empty() && feet(f, plan(f)).1 != Holds::Floor }
/// The places a thing stands on or hangs by.
fn feet(f: Figure, p: &Plan) -> &'static (Vec<bool>, Holds) {
    use std::sync::OnceLock;
    static ALL: [OnceLock<(Vec<bool>, Holds)>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let at: Vec<V> = (0..p.slots.len()).map(|i| spot(p, &parts, i)).collect();
        let top = at.iter().map(|q| q.2).fold(0., f32::max);
        let by = |h: Holds| at.iter().map(|q| match h { Holds::Floor => q.2 < GRAIN * 2., Holds::Wall => q.1 < GRAIN * 1.5, Holds::Roof => q.2 > top - GRAIN * 2. }).collect::<Vec<bool>>();
        [Holds::Floor, Holds::Wall, Holds::Roof].into_iter().map(|h| (by(h), h)).find(|b| b.0.contains(&true)).unwrap_or((vec![], Holds::Floor))
    })
}
