//! Roots. Each is runs of wood in bark (`gem_matter::roots`), one following the other, grown fast to the stone they lie on. Water
//! goes up them from the foot, a length at a time, and everything else about them follows from that: what gets none dries,
//! shrinks, grows brittle, lets go of the wall and comes down; what has plenty swells, hardly burns and heals. Poison goes
//! the same way as water does. A run nobody has touched has no body, and one in which nothing is going on is not looked at.

mod earth;
mod lay;

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::blame::Spark;
use crate::ether::{Blow, Body, Cut, Grain, lean};
use crate::map::*;
use crate::rng::Rng;
use crate::state::*;
use crate::damp::Damp;
use crate::tuning::damp::{DAMP, DRY, FULL};
use crate::tuning::roots::*;
use crate::tuning::seeps::{SHRUNK, SWOLLEN};
use crate::tuning::{DT, EYE_H, noise};
use gem_matter::bank::ALIGHT;
use gem_matter::damp::harms;
use gem_matter::roots::{Bead, LENGTHS, girth, lay, lengths};
use gem_matter::{Figure, Meet, NONE, Part, Stuff, V, meet, plan};

#[derive(Clone, Debug)]
pub struct Run {
    pub f: Figure, /// Its path, heights over `ground`.
    pub way: [Bead; LENGTHS + 1], pub ground: f32, pub room: i16,
    /// The run it grows out of, and from which length of that. None: its foot is in the earth.
    pub up: Option<(u32, u8)>, /// The lengths that are grown to the stone, a bit each.
    pub grips: u8, pub body: Body,
    /// How full of water each length is, how bad that is, and how frozen: 0 to 1.
    pub sap: [f32; LENGTHS], pub bad: [f32; LENGTHS], pub cold: [f32; LENGTHS],
    /// The lengths that hang together with its foot; what the skin of each was last coloured for.
    joined: u8, /// No water comes to it from its foot, for there is a cut somewhere on the way.
    severed: bool, shown: [u8; LENGTHS], /// The lengths that stood in something when it was last looked at, and those that stood in poison.
    stood: (u8, u8), /// The lengths that are as thick as they get, or were and have not shrunk since.
    swollen: u8,
    pub gone: bool, awake: bool, /// How it swings, if it hangs: how far to each side, and how fast.
    pub sway: (f32, f32), pull: (f32, f32),
}
crate::pack::pack!(Run { f, way, ground, room, up, grips, sap, bad, cold, joined, severed, shown, stood, swollen, gone, awake, sway, pull } body { body: Some(*f) });
impl Run {
    fn new(f: Figure, way: [Bead; LENGTHS + 1], up: Option<(u32, u8)>, room: i16, ground: f32, grips: u8) -> Run {
        Run { f, way, ground, room, up, grips, body: Body::default(), sap: [DAMP; LENGTHS], bad: [0.; LENGTHS], cold: [0.; LENGTHS], joined: 0xff, severed: false, shown: [0; LENGTHS], stood: (0, 0), swollen: 0, gone: false, awake: false, sway: (0., 0.), pull: (0., 0.) }
    }
    /// The lengths that press on the stone they are grown to.
    pub(crate) fn swollen(&self) -> u8 { self.swollen }
    pub fn mid(&self) -> V { self.way[LENGTHS / 2].at }
    /// It is held only at its foot.
    fn hangs(&self) -> bool { self.grips == 0 && self.f == Figure::Vine }
    /// Where every part of it is, heights over its ground: swollen or shrunk as it is, and swung as it swings.
    pub fn pose(&self, parts: &mut Vec<Part>) {
        let mut way = self.way;
        for (k, b) in way.iter_mut().enumerate() {
            // The mean of the lengths on either side.
            let s = (self.sap[k.smaller(LENGTHS - 1)] + self.sap[k.saturating_sub(1)]) * 0.5;
            b.thick *= Damp { wet: s, ..Damp::default() }.thick(self.stuff());
            let u = k as f32 / LENGTHS as f32;
            (b.at.0, b.at.1) = (b.at.0 + self.sway.0 * u * u, b.at.1 + self.sway.1 * u * u);
        }
        lay(self.f, &way, parts);
    }
    fn alight(&self) -> bool { self.body.hot > 0 }
    /// What it is made of on the outside, and how length `k` of it is: all that the law of stuffs asks for.
    fn stuff(&self) -> Stuff { gem_matter::roots::skin(self.f) }
    pub fn damp(&self, k: usize) -> Damp { Damp { wet: self.sap[k], bad: self.bad[k], cold: self.cold[k] } }
    fn set(&mut self, k: usize, d: Damp) { (self.sap[k], self.bad[k], self.cold[k]) = (d.wet, d.bad, d.cold); }
}

#[derive(Clone, Debug, Default)]
pub struct Roots { pub runs: Vec<Run>, /// How many tiles had been opened when the walls behind them were last looked at.
    opened: usize, /// Which of them are not at rest.
    awake: Vec<u32>, /// The cells of the floor about them where they hold what is heaped, in order, and how high that has to lie to reach them.
    held: std::sync::OnceLock<Vec<earth::Contact>> }
crate::pack::pack!(Roots { runs, opened, awake } anew { held: Default::default() });
impl Roots {
    /// For what a save says: whether each hangs on one there is, and lies where `on` says there is a floor.
    pub(crate) fn sane(&self, on: impl Fn(f32, f32) -> bool) -> bool {
        self.runs.len() <= RUNS_MAX && self.runs.iter().enumerate().all(|(i, r)| gem_matter::roots::is_run(r.f) && r.up.is_none_or(|u| (u.0 as usize) < i && (u.1 as usize) < LENGTHS) && r.way.iter().all(|b| on(b.at.0, b.at.1)) && r.awake == self.awake.contains(&(i as u32)))
            && self.awake.len() == self.runs.iter().filter(|r| r.awake).count()
    }
    fn add(&mut self, r: Run) -> u32 { self.runs.push(r); self.runs.len() as u32 - 1 }
    fn wake(&mut self, i: usize) { if !self.runs[i].awake && !self.runs[i].gone { self.runs[i].awake = true; self.awake.push(i as u32); } }
    /// How many are being looked at: none, where nobody has done anything.
    pub fn busy(&self) -> usize { self.awake.len() }
}

/// What a length looks like: fresh, going dry, poisoned, frozen. Only a few steps of each, so that it is seldom painted.
fn looks(sap: f32, bad: f32, cold: f32) -> u8 { let q = |v: f32| (v.clamp(0., 1.) * 3.99) as u8; q(1. - sap / DAMP) | q(bad) << 2 | q(cold) << 4 }
fn coloured(own: [u8; 3], look: u8) -> [u8; 3] {
    let k = |s: u8| (look >> s & 3) as f32 / 3.;
    let mut c = own.map(|c| c as f32);
    let grey = c[0] * 0.35 + c[1] * 0.45 + c[2] * 0.2;
    let mut to = |by: f32, want: [f32; 3]| for i in 0..3 { c[i] += (want[i] - c[i]) * by; };
    to(k(0) * 0.7, [grey * 1.22 + 16., grey * 1.14 + 12., grey + 10.]);
    to(k(2) * 0.6, [grey * 0.75 + 10., grey * 1.25 + 26., grey * 0.4]);
    to(k(4) * 0.62, [grey * 0.5 + 100., grey * 0.5 + 124., grey * 0.5 + 142.]);
    c.map(|c| c.clamp(0., 255.) as u8)
}

impl World {
    /// The lab's: roots over every wall there is.
    pub fn roots_lab(&mut self) { let mut r = Roots::default(); let mut d = Rng::named(self.seed, "roots"); r.overrun(&self.floor, &mut d, 0, 1.); r.opened = self.floor.opened.len(); self.roots = r; self.roots_settle(); }
    /// What stands in water has stood there for years: it is full of it before anybody comes.
    fn roots_settle(&mut self) {
        for i in 0..self.roots.runs.len() { if self.root_stood(i) != (0, 0) { self.roots.wake(i); } }
        for _ in 0..SETTLES {
            if self.roots.awake.is_empty() { return; }
            let mut k = 0;
            while k < self.roots.awake.len() { let i = self.roots.awake[k] as usize; if self.root_look(i, YEARS) { k += 1; } else { self.roots.runs[i].awake = false; self.roots.awake.swap_remove(k); } }
        }
    }

    /// The nearest point of a living root to a place by the floor.
    pub fn root_near(&self, x: f32, y: f32, within: f32) -> Option<(f32, f32, f32)> {
        self.roots.runs.iter().filter(|r| !r.gone).flat_map(|r| r.way.iter().zip(r.sap.iter().chain([&r.sap[LENGTHS - 1]])).filter(|b| *b.1 > DRY).map(|b| b.0.at))
            .filter(|p| p.2 < 0.6).map(|p| ((p.0 - x).hypotenuse(p.1 - y), p)).filter(|p| p.0 < within).min_by(|a, b| a.0.against(&b.0)).map(|p| (p.1.0, p.1.1, p.1.2))
    }
    /// How low the lowest root over a point is, over the floor there, as it is now: swollen, or with a gap cut in it. Not what
    /// lies along a wall, which stands out of that by no more than its own thickness, nor what only hangs and gives way.
    pub fn root_over(&self, x: f32, y: f32, r: f32) -> Option<f32> {
        const BESIDE: f32 = 0.5;
        let here = self.floor.ground_at(x, y);
        let mut low: Option<f32> = None;
        for (i, q) in self.roots.runs.iter().enumerate().filter(|(_, q)| !q.gone && !q.hangs()) {
            let m = q.mid();
            if (m.0 - x).hypotenuse(m.1 - y) > r + LENGTHS as f32 * gem_matter::roots::LONG { continue; }
            for k in 0..LENGTHS {
                let (a, b) = (q.way[k], q.way[k + 1]);
                if a.out.2.abs() < 0.5 { continue; }
                let d = b.at - a.at;
                let u = (((x - a.at.0) * d.0 + (y - a.at.1) * d.1) / (d.0 * d.0 + d.1 * d.1).larger(1e-6)).clamp(0., 1.);
                let p = a.at + d * u;
                let thick = girth(q.f) * (a.thick + (b.thick - a.thick) * u) * q.damp(k).thick(q.stuff());
                if (p.0 - x).hypotenuse(p.1 - y) > r + thick || self.root_lost(i, k) { continue; }
                let under = p.2 - thick + q.ground - here;
                if under >= BESIDE && low.is_none_or(|l| under < l) { low = Some(under); }
            }
        }
        low
    }
    fn root_body(&mut self, i: usize) { let r = &mut self.roots.runs[i]; if r.body.skin.is_empty() { r.body = Body::of(r.f, true, r.body.rev); } }

    // ------------------------------------------------------------ blows
    /// The run that a line from the eye comes nearest to within `reach`, which of its lengths, and how far off that is.
    pub(crate) fn root_ahead(&self, angle: f32, reach: f32, near: f32) -> Option<(usize, usize, f32)> {
        self.root_along(V(self.player.x, self.player.y, self.player.z + EYE_H - 0.1), angle, reach, near)
    }
    pub(crate) fn root_along(&self, from: V, angle: f32, reach: f32, near: f32) -> Option<(usize, usize, f32)> {
        let (up, flat) = self.sim.pitch.sine_cosine();
        let dir = V(angle.cosine() * flat, angle.sine() * flat, up);
        let mut best: Option<(f32, usize, usize, f32)> = None;
        for (i, r) in self.roots.runs.iter().enumerate().filter(|(_, r)| !r.gone) {
            let (m, eye) = (r.mid(), from - V(0., 0., r.ground));
            if (m.0 - eye.0).hypotenuse(m.1 - eye.1) > reach + 1. { continue; }
            for k in 0..LENGTHS {
                if self.root_lost(i, k) { continue; }
                let d = (r.way[k].at + r.way[k + 1].at) * 0.5 - eye;
                let along = d.dot(dir);
                if along < 0. || along > reach { continue; }
                let off = (d - dir * along).len() - girth(r.f) * r.way[k].thick;
                // The nearer to where one looks, and then the nearer.
                let v = off.larger(0.) * 3. + along * 0.2;
                if off < near && best.is_none_or(|b| v < b.0) { best = Some((v, i, k, along)); }
            }
        }
        best.map(|b| (b.1, b.2, b.3))
    }
    /// Next to nothing is left of one of its lengths.
    fn root_lost(&self, i: usize, k: usize) -> bool { let r = &self.roots.runs[i]; r.gone || !r.body.skin.is_empty() && share(r, k) < GAP }

    /// A blow lands on length `k` of a run.
    pub(crate) fn root_struck(&mut self, i: usize, k: usize, damage: i32, angle: f32, cut: Cut, lit: bool) {
        self.root_body(i);
        self.roots.wake(i);
        let mut b = std::mem::take(&mut self.roots.runs[i].body);
        let r = &self.roots.runs[i];
        let (f, at, stuff, damp) = (r.f, r.way[k].at, r.stuff(), r.damp(k));
        let brittle = damp.brittle(stuff);
        r.pose(&mut self.sim.pose);
        // What gets the blow is where it was aimed: the cut goes through the middle of that length.
        let mid = (r.way[k].at + r.way[k + 1].at) * 0.5;
        let cut = match cut { Cut::Blade { eye, normal } => { let d = (mid - eye).norm(); Cut::Blade { eye: mid - d * 0.3, normal: (normal - d * d.dot(normal)).norm() } } Cut::Ball { eye, .. } => Cut::Ball { eye, dir: (mid - eye).norm() }, c => c };
        let share = (damage as f32 * BITE * brittle * b.skin.len() as f32 / b.left.max(1) as f32).smaller(1.);
        let push = (angle.cosine(), angle.sine());
        self.carve(f, &mut b, &Blow { share, cut, push, at, iron: false, built: true, apart: true, weight: damage, who: None }, |_| false);
        if lit && damp.takes_fire(stuff) { let of = lengths(f); for (j, s) in plan(f).slots.iter().enumerate() { if of[s.part as usize] as usize == k && b.skin[j].held && b.skin[j].heat <= ALIGHT && j % 3 == 0 { b.light(j); } } }
        self.roots.runs[i].body = b;
        self.root_bleeds(i, k, at);
        let r = &mut self.roots.runs[i];
        if r.hangs() { r.pull = (r.pull.0 + push.0 * 1.6, r.pull.1 + push.1 * 1.6); }
        self.root_parts(i, V(push.0, push.1, 0.));
        self.noise(at.0, at.1, noise::HIT, true);
    }
    /// Water comes out where it is cut, and what was in it.
    fn root_bleeds(&mut self, i: usize, k: usize, at: V) {
        let r = &mut self.roots.runs[i];
        let Some((stuff, out)) = r.damp(k).bleeds(r.stuff()) else { return };
        // A wide root holds more.
        let much = out * (girth(r.f) * r.way[k].thick / 0.12).smaller(1.);
        r.sap[k] -= out;
        let to = self.within(at.0 + r_out(&self.roots.runs[i], k).0 * 0.15, at.1 + r_out(&self.roots.runs[i], k).1 * 0.15);
        self.pour(stuff, to.0, to.1, much * DROPS);
        let rgb = stuff.row().flow.map_or([200, 140, 50], |f| f.rgb);
        for j in 0..(much * 24.) as u32 { let a = j as f32 * 2.4; self.free(Grain::dust(to.0, to.1, at.2.larger(0.05), (a.cosine() * 0.5, a.sine() * 0.5, 0.4 + 0.1 * (j % 5) as f32), stuff, rgb)); }
    }

    /// What is held by nothing comes down: neither by its foot nor by stone it has grown to. And what still hangs together
    /// with the foot is worked out again, for the water.
    fn root_parts(&mut self, i: usize, push: V) {
        if self.roots.runs[i].body.skin.is_empty() { self.root_body(i); }
        let mut b = std::mem::take(&mut self.roots.runs[i].body);
        let r = &self.roots.runs[i];
        let (f, grips, foot) = (r.f, r.grips, self.root_foot(i));
        let (of, p) = (lengths(f), plan(f));
        let on = |j: usize| of[p.slots[j].part as usize] as usize;
        r.pose(&mut self.sim.pose);
        let frame = self.sim.pose[0].turn;
        let frame = gem_matter::R(frame.0.norm(), frame.1.norm(), frame.2.norm());
        let had = b.left;
        // Of a length that is as good as gone the crumbs do not cling on.
        let (mut has, mut all) = ([0u32; LENGTHS], [0u32; LENGTHS]);
        for (j, s) in b.skin.iter().enumerate() { all[on(j)] += 1; has[on(j)] += s.held as u32; }
        let there: [bool; LENGTHS] = std::array::from_fn(|k| has[k] as f32 >= all[k] as f32 * GAP);
        self.comes_off(f, &mut b, frame, push, |j| there[on(j)] && (grips >> on(j) & 1 == 1 || foot && on(j) == 0));
        // What of it the water still reaches.
        let mut seen = vec![false; b.skin.len()];
        let mut todo: Vec<usize> = (0..b.skin.len()).filter(|j| b.skin[*j].held && on(*j) == 0).collect();
        for j in &todo { seen[*j] = true; }
        let mut n = [0u32; LENGTHS];
        while let Some(j) = todo.pop() { n[on(j)] += 1; for q in p.near[j] { if q != NONE && b.skin[q as usize].held && !std::mem::replace(&mut seen[q as usize], true) { todo.push(q as usize); } } }
        let joined = (0..LENGTHS).fold(0u8, |m, k| m | ((n[k] as f32 > all[k] as f32 * GAP) as u8) << k);
        let gone = b.left < (b.skin.len() / 24) as u32;
        let r = &mut self.roots.runs[i];
        r.body = b;
        r.joined = joined;
        r.gone = gone;
        self.root_releases(i);
        let r = &self.roots.runs[i];
        if gone || had != r.body.left { for c in 0..self.roots.runs.len() { if self.roots.runs[c].up.is_some_and(|u| u.0 == i as u32) { self.roots.wake(c); } } }
    }
    /// Whether its foot still has something to stand in: earth, or the run it grew out of.
    fn root_foot(&self, i: usize) -> bool { self.roots.runs[i].up.is_none_or(|(u, k)| !self.root_lost(u as usize, k as usize)) }

    // ------------------------------------------------------------ what comes to them
    /// `secs` of cold at a point.
    pub(crate) fn root_chill(&mut self, x: f32, y: f32, r: f32, secs: f32) {
        for i in 0..self.roots.runs.len() {
            let q = &mut self.roots.runs[i];
            if q.gone { continue; }
            let mut any = false;
            for k in 0..LENGTHS { let p = q.way[k].at; if p.2 < 1.8 && (p.0 - x).hypotenuse(p.1 - y) < r { let mut d = q.damp(k); d.chilled(secs); q.set(k, d); any = true; } }
            if any { self.roots.wake(i); }
        }
    }
    /// A blast tears at whatever is near it.
    pub(crate) fn root_blown(&mut self, x: f32, y: f32, radius: f32) {
        for i in 0..self.roots.runs.len() {
            if self.roots.runs[i].gone { continue; }
            let up = self.floor.ground_at(x, y) - self.roots.runs[i].ground + 0.3;
            let near = (0..LENGTHS).map(|k| { let p = self.roots.runs[i].way[k].at; ((p.0 - x).hypotenuse(p.1 - y).hypotenuse(p.2 - up), k) }).min_by(|a, b| a.0.against(&b.0));
            let Some((d, k)) = near.filter(|n| n.0 < radius) else { continue };
            let p = self.roots.runs[i].way[k].at;
            let eye = V(x, y, up);
            self.root_struck(i, k, ((1. - d / radius) * 9.).ceil() as i32, (p.1 - y).arctangent2(p.0 - x), Cut::Ball { eye, dir: (p - eye).norm() }, false);
        }
    }
    /// Someone takes a bite: what of, if there is anything within `reach`.
    pub fn root_bitten(&mut self, x: f32, y: f32, h: f32, reach: f32) -> Option<Stuff> {
        let near = |r: &Run| (0..LENGTHS).map(|k| ((r.way[k].at - V(x, y, h)).len(), k)).min_by(|a, b| a.0.against(&b.0)).expect("it has lengths");
        let (_, i, k) = (0..self.roots.runs.len()).filter(|i| !self.roots.runs[*i].gone).map(|i| { let n = near(&self.roots.runs[i]); (n.0, i, n.1) }).filter(|n| n.0 < reach && !self.root_lost(n.1, n.2)).min_by(|a, b| a.0.against(&b.0))?;
        self.root_body(i);
        self.roots.wake(i);
        let r = &mut self.roots.runs[i];
        let (of, p) = (lengths(r.f), plan(r.f));
        let bits: Vec<usize> = (0..p.slots.len()).filter(|j| r.body.skin[*j].held && of[p.slots[*j].part as usize] as usize == k).take(4).collect();
        let what = bits.first().map(|j| r.body.skin[*j].stuff);
        for j in bits { r.body.drop(&p.slots[j], j); }
        self.root_parts(i, V::default());
        what
    }

    // ------------------------------------------------------------ living
    pub(crate) fn roots_step(&mut self) {
        if self.roots.runs.is_empty() { return; }
        let beat = self.sim.beat;
        // Walls that are not there any more hold nothing.
        if self.roots.opened != self.floor.opened.len() { self.roots.opened = self.floor.opened.len(); self.roots_unwalled(); }
        // What is at their feet, or beside them, now and then.
        if beat.is_multiple_of(LOOKS) {
            for f in 0..self.fires.len() {
                let (x, y, heat) = { let f = &self.fires[f]; (f.x, f.y, f.heat) };
                if heat > 0.35 {
                    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                    let ground = self.floor.bare_at(x, y);
                    for i in 0..self.roots.runs.len() {
                        let r = &self.roots.runs[i];
                        if !r.gone && r.way.iter().any(|b| by_fire(b.at, x, y, ground - r.ground)) { self.roots.wake(i); }
                    }
                }
            }
        }
        if beat.is_multiple_of(LOOKS * 4) { for i in 0..self.roots.runs.len() { if !self.roots.runs[i].awake && self.root_stood(i) != self.roots.runs[i].stood { self.roots.wake(i); } } }
        let mut k = 0;
        while k < self.roots.awake.len() {
            let i = self.roots.awake[k] as usize;
            self.root_swings(i);
            if (beat.wrapping_add(i as u32)).is_multiple_of(LOOKS) && !self.root_look(i, LOOKS as f32 * DT) { self.roots.runs[i].awake = false; self.roots.awake.swap_remove(k); continue; }
            k += 1;
        }
    }
    fn root_swings(&mut self, i: usize) {
        let r = &mut self.roots.runs[i];
        if !r.hangs() || (r.sway, r.pull) == ((0., 0.), (0., 0.)) { return; }
        let go = |at: &mut f32, v: &mut f32| { *v += (-*at * 11. - *v * 0.9) * DT; *at = (*at + *v * DT).clamp(-0.6, 0.6); };
        go(&mut r.sway.0, &mut r.pull.0);
        go(&mut r.sway.1, &mut r.pull.1);
        if r.sway.0.abs() + r.sway.1.abs() + r.pull.0.abs() + r.pull.1.abs() < 0.004 { (r.sway, r.pull) = ((0., 0.), (0., 0.)); }
    }
    /// The lengths that stand in something, and those that stand in poison, a bit each.
    fn root_stood(&self, i: usize) -> (u8, u8) { (0..LENGTHS).fold((0, 0), |m, k| self.root_stands_in(i, k).map_or(m, |s| (m.0 | 1 << k, m.1 | (harms(s.0) as u8) << k))) }
    /// What length `k` of it stands in.
    fn root_stands_in(&self, i: usize, k: usize) -> Option<(Stuff, f32, f32)> {
        let r = &self.roots.runs[i];
        if r.gone { return None; }
        let b = &r.way[k];
        // The ground is not as high everywhere as at its foot.
        if b.at.2 + r.ground - self.floor.bare_at(b.at.0 + b.out.0 * 0.12, b.at.1 + b.out.1 * 0.12) > 0.4 { return None; }
        let drinks = |s: &(Stuff, f32, f32)| s.0 == Stuff::Water || meet(s.0, Stuff::Water) == Some((Meet::Foul, true));
        // Its own sap may lie between it and the water.
        [0.12, 0.35].into_iter().map(|d| (b.at.0 + b.out.0 * d, b.at.1 + b.out.1 * d)).find_map(|(x, y)| self.pools.at(x, y).map(|p| (p.0, x, y)).or((self.floor.tile(x, y) == Tile::Water).then_some((Stuff::Water, x, y))).filter(drinks))
    }
    fn roots_unwalled(&mut self) {
        for i in 0..self.roots.runs.len() {
            let r = &self.roots.runs[i];
            if r.gone || r.grips == 0 { continue; }
            let holds = (0..LENGTHS).fold(0u8, |m, k| { let b = &r.way[k]; let stone = b.out.2.abs() > 0.5 || !self.floor.tile(b.at.0 - b.out.0 * 0.3, b.at.1 - b.out.1 * 0.3).open(); m | (stone as u8) << k });
            if r.grips & holds != r.grips { self.roots.runs[i].grips &= holds; self.roots.wake(i); self.root_parts(i, V::default()); }
        }
    }

    /// `secs` in the life of a run. False when nothing is going on in it any more.
    fn root_look(&mut self, i: usize, secs: f32) -> bool {
        if self.roots.runs[i].gone { return false; }
        // What there is to drink: at its foot, or in the run it grows out of.
        let foot = self.root_foot(i);
        let (mut wants, mut brings) = (DAMP, 0.);
        let mut fed = foot;
        if let Some((u, k)) = self.roots.runs[i].up && foot { let u = &self.roots.runs[u as usize]; fed = !u.severed && u.joined >> k & 1 == 1; (wants, brings) = (u.sap[k as usize], u.bad[k as usize]); }
        // It drinks wherever it stands in something, and most of them do that with their tips.
        let mut wets: [Option<Damp>; LENGTHS] = [None; LENGTHS];
        self.roots.runs[i].stood = self.root_stood(i);
        for k in 0..LENGTHS {
            let Some((s, x, y)) = self.root_stands_in(i, k) else { continue };
            if self.root_lost(i, k) { continue; }
            let foul = harms(s);
            wets[k] = Some(Damp { wet: FULL, bad: if foul { 1. } else { 0. }, cold: 0. });
            if self.roots.runs[i].sap[k] < 0.97 || foul {
                // A pool with a bottom of its own never runs out.
                if secs < YEARS && self.pools.at(x, y).is_some() { let c = self.pools.cell(x, y); self.pools.lift(c, DRINKS); }
            }
        }
        if let Some(w) = wets[0].filter(|_| self.roots.runs[i].up.is_none()) { (wants, brings) = (w.wet, w.bad); }
        // From what grows out of it water comes back, if there is more of it there.
        let kids: Vec<(usize, Damp)> = self.roots.runs.iter().enumerate().filter(|(_, c)| !c.gone && c.up.is_some_and(|u| u.0 == i as u32)).filter(|(j, _)| !self.root_lost(*j, 0)).map(|(_, c)| (c.up.expect("it has one").1 as usize, c.damp(0))).collect();
        let whole: [bool; LENGTHS] = std::array::from_fn(|k| !self.root_lost(i, k));
        let r = &mut self.roots.runs[i];
        r.severed = !fed;
        let (was_sap, was_bad, was_cold) = (r.sap, r.bad, r.cold);
        for k in 0..LENGTHS {
            let joined = fed && r.joined >> k & 1 == 1;
            let from = if k == 0 { Damp { wet: wants, bad: brings, cold: 0. } } else { Damp { wet: was_sap[k - 1], bad: was_bad[k - 1], cold: 0. } };
            let mut d = r.damp(k).passes(r.stuff(), joined.then_some(from), secs);
            if whole[k] {
                // Cut off, all of it dries, and what water is left still goes from one length to the next.
                if !joined && if k == 0 { foot } else { whole[k - 1] } { d = d.draws(r.stuff(), from, secs); }
                if let Some(w) = wets[k] { d = d.draws(r.stuff(), w, secs); }
                if k + 1 < LENGTHS && whole[k + 1] { d = d.draws(r.stuff(), Damp { wet: was_sap[k + 1], bad: was_bad[k + 1], cold: was_cold[k + 1] }, secs); }
                for (_, c) in kids.iter().filter(|c| c.0 == k) { d = d.draws(r.stuff(), *c, secs); }
            }
            r.set(k, d);
        }
        // As thick as it gets, against the stone it is grown to. What that did in years long ago the stone knows itself.
        let r = &mut self.roots.runs[i];
        let had = r.swollen;
        for k in 0..LENGTHS { if r.sap[k] >= SWOLLEN { r.swollen |= 1 << k; } else if r.sap[k] < SHRUNK { r.swollen &= !(1 << k); } }
        let grew = r.swollen & !had & r.grips;
        for k in (0..LENGTHS).filter(|k| secs < YEARS && grew >> k & 1 == 1 && whole[*k]) {
            let (b, g) = { let r = &self.roots.runs[i]; (r.way[k], r.ground) };
            if b.out.2.abs() < 0.5 { self.wall_wedged([b.at.0, b.at.1, b.at.2 + g], (b.out.0, b.out.1)); }
        }
        self.root_burns(i, secs);
        self.root_heals(i);
        // What has dried right out lets go, a length at a time, and not all of them at once.
        let r = &self.roots.runs[i];
        let mut grips = r.grips;
        for k in 0..LENGTHS { if !r.damp(k).holds(r.stuff(), ((i * 7 + k * 3) % 5) as f32 / 4.) || grips >> k & 1 == 1 && !self.face_holds(r.way[k].at, r.ground, r.way[k].out) { grips &= !(1 << k); } }
        let falls = grips != r.grips || self.root_foot(i) != foot || !foot && r.grips == 0;
        self.roots.runs[i].grips = grips;
        if falls { self.root_parts(i, V::default()); }
        self.root_shows(i);
        let r = &self.roots.runs[i];
        let moves = |a: &[f32; LENGTHS], b: &[f32; LENGTHS]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > RESTS * secs);
        let changed = moves(&r.sap, &was_sap) || moves(&r.bad, &was_bad) || moves(&r.cold, &was_cold);
        // What grows out of it feels that.
        if changed {
            for c in 0..self.roots.runs.len() { if self.roots.runs[c].up.is_some_and(|u| u.0 == i as u32) { self.roots.wake(c); } }
            if let Some((u, _)) = self.roots.runs[i].up { self.roots.wake(u as usize); }
        }
        let r = &self.roots.runs[i];
        let heals = !r.body.skin.is_empty() && (r.body.left as usize) < r.body.skin.len() && (0..LENGTHS).any(|k| r.damp(k).heals(r.stuff()));
        !r.gone && (changed || r.alight() || heals || r.sway != (0., 0.) || self.root_by_fire(i))
    }
    fn root_by_fire(&self, i: usize) -> bool { self.fires.iter().filter(|f| f.heat > 0.35).any(|f| { let up = self.root_rise(i, f.x, f.y); self.roots.runs[i].way.iter().any(|b| by_fire(b.at, f.x as f32 + 0.5, f.y as f32 + 0.5, up)) }) }
    /// How much higher the ground of a tile is than that at the foot of a run.
    fn root_rise(&self, i: usize, x: i32, y: i32) -> f32 { self.floor.bare_at(x as f32 + 0.5, y as f32 + 0.5) - self.roots.runs[i].ground }

    /// Fire beside it, or on it: first the water goes out of a length, and then it takes.
    fn root_burns(&mut self, i: usize, secs: f32) {
        let fires: Vec<(f32, f32, f32)> = self.fires.iter().filter(|f| f.heat > 0.35).map(|f| (f.x as f32 + 0.5, f.y as f32 + 0.5, self.root_rise(i, f.x, f.y))).collect();
        // It goes from a run to what grows out of it, and back.
        let kin = |w: &World, k: usize| -> bool {
            let r = &w.roots.runs[i];
            k == 0 && r.up.is_some_and(|(u, at)| burning(&w.roots.runs[u as usize], at as usize))
                || w.roots.awake.iter().any(|c| { let c = &w.roots.runs[*c as usize]; c.up == Some((i as u32, k as u8)) && burning(c, 0) })
        };
        let by: [bool; LENGTHS] = std::array::from_fn(|k| fires.iter().any(|f| by_fire(self.roots.runs[i].way[k].at, f.0, f.1, f.2)) || kin(self, k));
        if !self.roots.runs[i].alight() && !by.contains(&true) { return; }
        self.root_body(i);
        let mut b = std::mem::take(&mut self.roots.runs[i].body);
        let r = &self.roots.runs[i];
        let f = r.f;
        let takes: [bool; LENGTHS] = std::array::from_fn(|k| r.damp(k).takes_fire(r.stuff()));
        let (p, of) = (plan(f), lengths(f));
        let on = |j: usize| of[p.slots[j].part as usize] as usize;
        // How much of each length is alight.
        let (mut hot, mut held) = ([0u32; LENGTHS], [0u32; LENGTHS]);
        for (j, s) in b.skin.iter().enumerate().filter(|s| s.1.held) { held[on(j)] += 1; hot[on(j)] += (s.heat > ALIGHT) as u32; }
        let had = b.left;
        let share: [f32; LENGTHS] = std::array::from_fn(|k| hot[k] as f32 / held[k].max(1) as f32);
        for j in 0..b.skin.len() {
            let s = b.skin[j];
            if !s.held { continue; }
            let k = on(j);
            if s.heat <= ALIGHT { if by[k] && takes[k] && self.rng().chance(0.05) { b.light(j); } continue; }
            for q in p.near[j] {
                let Some(o) = b.skin.get(q as usize).filter(|o| o.held && o.heat <= ALIGHT) else { continue };
                if takes[on(q as usize)] && self.rng().chance(SPREADS * o.stuff.row().tinder.larger(0.3)) { b.light(q as usize); }
            }
            // The bark goes first, and the wood under it glows for a good while.
            if self.rng().chance(if s.stuff == Stuff::Wood { WOOD_GOES } else { BARK_GOES }) { b.drop(&p.slots[j], j); for q in p.near[j] { b.singe(q as usize, 0.4); } }
        }
        let r = &mut self.roots.runs[i];
        let mut hiss = None;
        for k in 0..LENGTHS {
            let near = share[k].larger(share[k.saturating_sub(1)]).larger(share[(k + 1).smaller(LENGTHS - 1)]);
            let heat = if by[k] { 1f32 } else { 0. }.larger((near * 2.).smaller(1.));
            if heat > 0. { let mut d = r.damp(k); if d.heated(heat, secs) { hiss = Some(r.way[k].at); } r.set(k, d); }
        }
        let burns = (0..LENGTHS).find(|k| share[*k] > 0.2).map(|k| r.way[k].at);
        let fell = b.left != had;
        r.body = b;
        if let Some(h) = hiss && self.sim.beat % 60 < LOOKS { self.steam(h.0, h.1); }
        // Down by the floor it is a fire like any other.
        if let Some(q) = burns.filter(|q| q.2 < 0.35) && self.rng().chance(0.08) { let to = self.within(q.0, q.1); self.ignite_by(to.0, to.1, 0., Spark::Stray); }
        if fell { self.root_parts(i, V::default()); }
    }
    /// One with all the water it can hold grows again what it has lost, from what is left outwards.
    fn root_heals(&mut self, i: usize) {
        let r = &self.roots.runs[i];
        if r.body.skin.is_empty() || !(0..LENGTHS).any(|k| r.damp(k).heals(r.stuff())) || r.alight() || !self.root_foot(i) || r.body.left as usize == r.body.skin.len() { return; }
        let (f, p) = (r.f, plan(r.f));
        let of = lengths(f);
        let on = |j: usize| of[p.slots[j].part as usize] as usize;
        let mut gaps: Vec<usize> = (0..p.slots.len()).filter(|j| !r.body.skin[*j].held && p.near[*j].iter().any(|q| *q != NONE && r.body.skin[*q as usize].held && r.joined >> on(*q as usize) & 1 == 1 && r.damp(on(*q as usize)).heals(r.stuff()))).collect();
        gaps.sort_by_key(|j| (on(*j), *j));
        gaps.truncate(GROWS);
        let r = &mut self.roots.runs[i];
        for j in &gaps { r.body.put(p, *j, lean(f).skin[*j]); if f != Figure::Vine { r.grips |= 1 << on(*j); } }
        // What is new is painted like the rest.
        r.shown = [u8::MAX; LENGTHS];
        if !gaps.is_empty() { let (at, s) = (on(gaps[0]), r.sap.iter().fold(0f32, |a, s| a.larger(*s))); r.sap[at] = r.sap[at].larger(s * 0.8); self.root_parts(i, V::default()); }
    }
    /// Its skin says how it is.
    fn root_shows(&mut self, i: usize) {
        let r = &self.roots.runs[i];
        let now: [u8; LENGTHS] = std::array::from_fn(|k| looks(r.sap[k], r.bad[k], r.cold[k]));
        if now == r.shown || r.gone { return; }
        self.root_body(i);
        let r = &mut self.roots.runs[i];
        let (p, of) = (plan(r.f), lengths(r.f));
        for (j, s) in p.slots.iter().enumerate() {
            let k = of[s.part as usize] as usize;
            // Only its own colour: that it is charred is a stain on top of that, and stays.
            if now[k] != r.shown[k] && r.body.skin[j].held && !s.core { r.body.skin[j].rgb = coloured(s.rgb, now[k]); r.body.touch(j); }
        }
        r.shown = now;
    }
    /// Those that burn, as lights: the nearest few.
    pub(crate) fn root_lights(&self, out: &mut Vec<Light>) {
        let (px, py) = (self.player.x, self.player.y);
        let mut near: Vec<(f32, Light)> = self.roots.awake.iter().map(|i| &self.roots.runs[*i as usize]).filter(|r| r.body.hot > 8 && !r.gone).map(|r| {
            let k = (0..LENGTHS).find(|k| burning(r, *k)).unwrap_or(LENGTHS / 2);
            let (p, o) = (r.way[k].at, r.way[k].out);
            ((p.0 - px).hypotenuse(p.1 - py), Light { x: p.0 + o.0 * 0.25, y: p.1 + o.1 * 0.25, h: p.2.clamp(0.2, 2.4), radius: 1.6 + (r.body.hot as f32 / 60.).smaller(1.6), kind: LightKind::Fire })
        }).collect();
        near.sort_by(|a, b| a.0.against(&b.0));
        out.extend(near.into_iter().take(LIGHTS).map(|n| n.1));
    }
}
fn r_out(r: &Run, k: usize) -> V { r.way[k].out }
fn by_fire(p: V, x: f32, y: f32, rise: f32) -> bool { p.2 - rise < FIRE_H && (p.0 - x).hypotenuse(p.1 - y) < FIRE_R }
/// How much of one of its lengths is left.
fn share(r: &Run, k: usize) -> f32 {
    let (p, of) = (plan(r.f), lengths(r.f));
    let (n, all) = p.slots.iter().zip(&r.body.skin).filter(|(s, _)| of[s.part as usize] as usize == k).fold((0, 0), |a, (_, s)| (a.0 + s.held as u32, a.1 + 1));
    n as f32 / all.max(1) as f32
}
fn burning(r: &Run, k: usize) -> bool {
    if r.body.hot == 0 { return false; }
    let (p, of) = (plan(r.f), lengths(r.f));
    p.slots.iter().zip(&r.body.skin).filter(|(s, k_)| of[s.part as usize] as usize == k && k_.heat > ALIGHT && k_.held).count() > 5
}

/// For the lab and its tests.
impl World {
    /// A blow on length `k` of a run, square across it.
    pub fn lab_root_cut(&mut self, i: usize, k: usize) {
        let r = &self.roots.runs[i];
        let (a, b, o) = (r.way[k].at, r.way[k + 1].at, r.way[k].out);
        let eye = (a + b) * 0.5 + o;
        self.root_struck(i, k, 2, (-o.1).arctangent2(-o.0), Cut::Blade { eye, normal: (b - a).norm() }, false);
    }
    pub fn lab_root_share(&self, i: usize, k: usize) -> f32 { if self.roots.runs[i].body.skin.is_empty() { 1. } else { share(&self.roots.runs[i], k) } }
    /// Sets light to a length of it.
    pub fn lab_root_light(&mut self, i: usize, k: usize) {
        self.root_body(i);
        self.roots.wake(i);
        let r = &mut self.roots.runs[i];
        let (p, of) = (plan(r.f), lengths(r.f));
        for (j, s) in p.slots.iter().enumerate() { if of[s.part as usize] as usize == k && r.body.skin[j].held && r.body.skin[j].heat <= ALIGHT { r.body.light(j); } }
    }
}
