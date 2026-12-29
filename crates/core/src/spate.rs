//! Falling water as what it is: lumps of it, each with a place, a speed and so much water. Every tile's width of a fall
//! (`stream::Fall`) lets go of as much as comes to its lip. A lump goes by its own weight from there, breaks on whoever stands in its
//! way, runs off them, and throws up drops where it comes down hard. What stands under somebody's shoulders stays dry for that reason
//! and no other.
//!
//! The lip keeps count: a river that is held back goes on running for a while and dwindles, and when it is let go what has gathered
//! behind comes in a surge. What went over the lip has come down again, is in the air, or has been thrown out (`Spate::sums`).

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::state::*;
use crate::stream::Fall;
use crate::tuning::{DT, EYE_H, PLAYER_R, spate::*};
use crate::tuning::icefall::ACROSS;
use crate::wet::whim;
use gem_matter::{Act, Figure, Stuff, V, plan};
use std::sync::OnceLock;

/// So much falling water that keeps together.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lump { pub at: V, pub v: V, /// Tiles of water.
    pub much: f32, /// What it carries most of, if that is not water.
    pub of: Stuff, /// Seconds since it was whole: since the lip, or since it broke on something.
    pub age: f32, /// How often it has been broken: 0 comes straight from the lip. `FINE`: the finest drops, that hang in the air.
    pub broke: u8, /// A number of its own.
    pub one: u32 }
crate::pack::pack!(Lump { at, v, much, of, age, broke, one });

/// One tile's width of an edge that water goes over, and how much of it does now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lip { pub x: f32, pub y: f32, pub dir: (f32, f32), z: f32, /// How fast it leaves, and what comes over in a second.
    out: f32, pub now: f32, /// When it was last free: that much. What has gathered behind it since, and what is due but not let go of yet.
    full: f32, kept: f32, owed: f32, /// Whose turn it is of its strands.
    turn: u32 }
crate::pack::pack!(Lip { x, y, dir, z, out, now, full, kept, owed, turn });

#[derive(Clone, Default, Debug)]
pub struct Spate { pub lumps: Vec<Lump>, pub lips: Vec<Lip>, n: u32, /// Tiles of water: what has gone over the lips, what of it has come to water below, and what to dry ground.
    pub sums: [f64; 3], /// Tiles where somebody or something is under it, and for how many steps they are still wet.
    under: Vec<(u32, u32)> }
crate::pack::pack!(Spate { lumps, lips, n, sums, under });

#[derive(Clone, Copy)]
enum Body { Player(usize), Mob(usize) }

/// Something that stands in the way: an upright round, from its foot to its top.
struct Stands { x: f32, y: f32, r: f32, foot: f32, top: f32,
    who: Option<Body> }

/// How high a figure stands over its feet.
fn tall(f: Figure) -> f32 {
    static ALL: [OnceLock<f32>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| {
        let mut parts = vec![];
        gem_matter::pose(f, Act::Idle, 0., &mut parts);
        plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at).2).fold(0.2, Alike::larger)
    })
}
/// One of a lump's own numbers, even over many of them.
fn die(one: u32, k: u32) -> f32 { whim(one.wrapping_mul(8).wrapping_add(k).wrapping_mul(0x2545_f491) ^ 0x5bd1_e995) }
/// From -1 to 1.
fn sway(one: u32, k: u32) -> f32 { die(one, k) * 2. - 1. }

impl Spate {
    pub(crate) fn sane(&self, w: i32, h: i32) -> bool {
        let inside = |x: f32, y: f32| x >= 0. && y >= 0. && x < w as f32 && y < h as f32;
        self.lumps.len() <= MOST && self.lips.len() <= LIPS && self.lumps.iter().all(|l| inside(l.at.0, l.at.1) && l.at.2.abs() < 100. && l.v.len() < 100. && (0. ..=100.).contains(&l.much))
            && self.under.iter().all(|u| (u.0 as i64) < w as i64 * h as i64)
            && self.lips.iter().all(|l| inside(l.x, l.y) && [l.now, l.full, l.kept, l.owed].iter().all(|n| (0. ..=1000.).contains(n)))
    }
    /// Whether water comes down on whatever is on that tile.
    pub fn showers(&self, tile: usize) -> bool { self.under.iter().any(|u| u.0 as usize == tile) }
    /// What is in the air.
    pub fn aloft(&self) -> f64 { self.lumps.iter().map(|l| l.much as f64).sum() }
    fn one(&mut self) -> u32 { self.n = self.n.wrapping_add(1); self.n }
    /// How much goes over there now, a second.
    pub fn flows(&self, f: &Fall) -> Option<f32> { self.lips.iter().find(|l| (l.x, l.y, l.dir) == (f.x, f.y, f.dir)).map(|l| l.now) }
    /// How much goes over each lip, by what comes to it now.
    fn lips_run(&mut self, falls: &[Fall]) {
        let begins = self.lips.is_empty();
        for f in falls {
            let i = match self.lips.iter().position(|l| (l.x, l.y, l.dir) == (f.x, f.y, f.dir)) {
                Some(i) => i,
                None if self.lips.len() < LIPS || self.lip_forgotten(falls) => { self.lips.push(Lip { x: f.x, y: f.y, dir: f.dir, z: f.lip, out: 0., now: if begins { f.much } else { 0. }, full: f.much, kept: 0., owed: 0., turn: 0 }); self.lips.len() - 1 }
                None => continue,
            };
            let l = &mut self.lips[i];
            (l.z, l.out) = (f.lip, f.throw / (2. * f.drop().larger(0.1) / FALLS_BY).sqrt());
        }
        for l in &mut self.lips {
            let comes = falls.iter().find(|f| (l.x, l.y, l.dir) == (f.x, f.y, f.dir));
            match comes {
                Some(f) => {
                    // Ice holds nothing back: under it the river finds its way.
                    l.full = f.runs();
                    let surge = (l.kept / SURGES).smaller(l.full * SURGE);
                    l.kept = (l.kept - surge * DT).larger(0.);
                    l.now += (l.full + surge - l.now) * (DT / COMES).smaller(1.);
                }
                None => { l.now -= l.now * (DT / EBBS).smaller(1.); l.kept = (l.kept + (l.full - l.now).larger(0.) * DT).smaller(l.full * HOLDS); if l.now < 0.01 { l.now = 0.; } }
            }
            l.owed += l.now * DT;
        }
    }
    /// Room for one more lip: a dry one nothing comes to any more is forgotten, and what was held back behind it. Not before there is
    /// need, or the longest dam would let go the least.
    fn lip_forgotten(&mut self, falls: &[Fall]) -> bool {
        let dry = self.lips.iter().position(|l| l.now <= 0. && !falls.iter().any(|f| (l.x, l.y, l.dir) == (f.x, f.y, f.dir)));
        if let Some(i) = dry { self.lips.remove(i); }
        dry.is_some()
    }
}

impl World {
    pub(crate) fn spate_step(&mut self) {
        if self.streams.falls.is_empty() && self.streams.spate.lips.is_empty() && self.streams.spate.lumps.is_empty() { return; }
        // It has been falling for ever when somebody first comes by.
        let first = self.streams.spate.n == 0;
        let stands = self.spate_meets();
        let mut loads = vec![V::default(); stands.len()];
        for _ in 0..if first { WARMS } else { 1 } { loads.fill(V::default()); self.spate_goes(&stands, &mut loads); self.swell_step(); self.drench_step(); }
        self.spate_pushes(&stands, &loads);
    }
    /// Whoever it comes down on is wet, and shoved the way it was going: the more the more of it there is and the harder it comes.
    fn spate_pushes(&mut self, stands: &[Stands], loads: &[V]) {
        self.streams.spate.under.retain_mut(|u| { u.1 -= 1; u.1 > 0 });
        let waits = self.landing_waits();
        for (b, l) in stands.iter().zip(loads).filter(|(_, l)| l.2 > 0.) {
            let tile = self.floor.idx(b.x, b.y) as u32;
            match self.streams.spate.under.iter_mut().find(|u| u.0 == tile) { Some(u) => u.1 = STAYS_WET, None => self.streams.spate.under.push((tile, STAYS_WET)) }
            let far = l.0.hypotenuse(l.1);
            if far < 1e-4 { continue; }
            let by = (l.2 * SHOVES).smaller(SHOVES_MOST * DT);
            let (dx, dy) = (l.0 / far * by, l.1 / far * by);
            match b.who {
                Some(Body::Player(k)) => self.by(k, |w| { w.slide_player(w.player.z, dx, dy, false); }),
                Some(Body::Mob(k)) if !waits && !self.mobs[k].rooted() => {
                    let mut mobs = std::mem::take(&mut self.mobs);
                    self.slide_mob_body(&mut mobs[k], dx, dy, 0.25, false);
                    self.mobs = mobs;
                }
                _ => {}
            }
        }
    }
    fn spate_goes(&mut self, stands: &[Stands], loads: &mut [V]) {
        let mut s = std::mem::take(&mut self.streams.spate);
        s.lips_run(&self.streams.falls);
        for i in 0..s.lips.len() {
            let l = s.lips[i];
            let each = (l.now / RATE).larger(LEAST);
            // What else goes over there with it.
            let from = self.floor.idx(l.x - l.dir.0 * 0.5, l.y - l.dir.1 * 0.5) as u32;
            let iced = self.streams.falls.iter().find(|f| f.ice > 0. && (l.x, l.y, l.dir) == (f.x, f.y, f.dir));
            let open: [f32; ACROSS] = std::array::from_fn(|c| iced.map_or(1., |f| f.open(c)));
            let mut left = l.owed;
            while left >= each && s.lumps.len() < MOST {
                let turn = s.lips[i].turn;
                let first = turn % STRANDS;
                let on = |strand: u32| ((1. - (strand as f32 + 0.5) / STRANDS as f32) * ACROSS as f32) as usize;
                // If this strand is shut, the same lump takes the next gap. A shut face holds back the remaining spill.
                let space = |k| open[on(k)];
                let strands = (0..STRANDS).map(|k| (first + k) % STRANDS);
                let one = s.n.wrapping_add(1);
                let Some(strand) = strands.clone().find(|k| space(*k) > die(one, 7)).or_else(|| strands.into_iter().find(|k| space(*k) > 0.)) else { break; };
                left -= each;
                let one = s.one();
                s.lips[i].turn = turn.wrapping_add((strand + STRANDS - first) % STRANDS + 1);
                let of = self.streams.adrift.iter().filter(|a| self.streams.reaches.get(a.on as usize).is_some_and(|r| r.at == from)).find(|a| die(one, 5) < (a.much * TINTS).smaller(0.9)).map_or(Stuff::Water, |a| a.stuff);
                // Strand by strand, none of them quite where it was.
                let across = (strand as f32 + 0.5 + 0.35 * sway(one, 0)) / STRANDS as f32 - 0.5;
                let out = l.out * (1. + 0.18 * sway(one, 1));
                let along = 0.12 * sway(one, 2);
                let (sx, sy) = (-l.dir.1, l.dir.0);
                s.lumps.push(Lump { at: V(l.x + sx * across + l.dir.0 * 0.03, l.y + sy * across + l.dir.1 * 0.03, l.z - 0.12 * die(one, 3)), v: V(l.dir.0 * out + sx * along, l.dir.1 * out + sy * along, 0.), much: each, of, age: 0., broke: 0, one });
                s.sums[0] += each as f64;
            }
            s.lips[i].owed = left.smaller(each * 4.);
        }
        // What goes with the wind, and what of it comes to something.
        let (warm, open) = (!self.sky.on || self.sky.warm > crate::tuning::sky::FREEZES, self.sky.on);
        let beat = self.streams.beat();
        let (mut wets, mut cools): (Vec<(f32, f32)>, Vec<(i32, i32)>) = (vec![], vec![]);
        let mut splashed: Vec<(V, V, f32)> = vec![];
        let (mut more, mut hits): (Vec<Lump>, Vec<(f32, f32, f32, f32)>) = (vec![], vec![]);
        let (w, h) = (self.floor.w as f32, self.floor.h as f32);
        let room = MOST.saturating_sub(s.lumps.len());
        let (mut n, mut sums) = (s.n, s.sums);
        let mut own = || { n = n.wrapping_add(1); n };
        s.lumps.retain_mut(|l| {
            let was = l.at;
            if l.broke == FINE {
                // Not each of them feels at every step how it blows there.
                if (l.one ^ beat).is_multiple_of(FEELS) {
                    let wind = if open { self.wind_at(l.at.0, l.at.1) } else { (0., 0.) };
                    let k = DT * HANGS * FEELS as f32;
                    l.v = V(l.v.0 + (wind.0 - l.v.0) * k, l.v.1 + (wind.1 - l.v.1) * k, l.v.2 + (-SINKS - l.v.2) * k);
                }
                l.at = l.at + l.v * DT;
                l.age += DT;
                let gone = l.at.0 < 0.01 || l.at.1 < 0.01 || l.at.0 >= w - 0.01 || l.at.1 >= h - 0.01;
                if !gone && l.age < DRIES * (0.6 + 0.8 * die(l.one, 1)) {
                    let i = self.floor.idx(l.at.0, l.at.1);
                    let over = l.at.2 - self.floor.ground[i];
                    if over < 1.5 && !self.fires.is_empty() { let t = (l.at.0 as i32, l.at.1 as i32); if self.fires.iter().any(|f| (f.x, f.y) == t) { cools.push(t); } }
                    let rock = self.rock_at(l.at);
                    if over > 0.05 && !rock { return true; }
                    if rock { splashed.push((was, l.at, l.much)); }
                    // The rock or the ground it comes to is wet with it.
                    wets.push((was.0, was.1));
                }
                sums[2] += l.much as f64;
                return false;
            }
            l.v.2 -= FALLS_BY * DT;
            l.at = l.at + l.v * DT;
            l.age += DT;
            if l.at.0 < 0.01 || l.at.1 < 0.01 || l.at.0 >= w - 0.01 || l.at.1 >= h - 0.01 { sums[2] += l.much as f64; return false; }
            // The rock it comes down before throws it out again.
            if self.rock_at(l.at) {
                if self.rock_at(V(was.0, was.1, l.at.2)) { sums[2] += l.much as f64; return false; }
                splashed.push((was, l.at, l.much));
                (l.at.0, l.at.1) = (was.0, was.1);
                (l.v.0, l.v.1) = (l.v.0 * -0.3, l.v.1 * -0.3);
            }
            for (b, load) in stands.iter().zip(loads.iter_mut()) {
                let (dx, dy) = (l.at.0 - b.x, l.at.1 - b.y);
                let far = dx.hypotenuse(dy);
                if far >= b.r || l.at.2 >= b.top || l.at.2 <= b.foot { continue; }
                // Away from the middle of it; right on the middle, anywhere.
                let (ox, oy) = if far > 0.03 { (dx / far, dy / far) } else { let (a, b) = (sway(l.one, 1), sway(l.one, 2)); let k = a.hypotenuse(b).larger(0.05); (a / k, b / k) };
                if was.2 < b.top - 0.15 {
                    // From the side: round it.
                    (l.at.0, l.at.1) = (b.x + ox * b.r, b.y + oy * b.r);
                    let into = (l.v.0 * ox + l.v.1 * oy).smaller(0.);
                    (l.v.0, l.v.1) = (l.v.0 - ox * into, l.v.1 - oy * into);
                    continue;
                }
                let hard = -l.v.2;
                l.at.2 = b.top + 0.01;
                *load = *load + V(l.v.0, l.v.1, hard) * l.much;
                if hard < CLINGS { (l.v.0, l.v.1, l.v.2) = (l.v.0 * 0.9 + ox * RUNS_OFF * DT, l.v.1 * 0.9 + oy * RUNS_OFF * DT, 0.); continue; }
                // It breaks: some of it is thrown up and out, the rest runs off over the edge.
                let parts = if more.len() + 2 < room { 3 } else { 1 };
                l.much /= parts as f32;
                (l.age, l.broke) = (0., l.broke.saturating_add(1));
                let part = |one: u32, of: &Lump| { let (a, up, out) = (sway(one, 1), die(one, 2), 0.4 + 0.6 * die(one, 3)); let (x, y) = (ox - oy * a, oy + ox * a); V(x * hard * BREAKS_OUT * out, y * hard * BREAKS_OUT * out, hard * BREAKS_UP * up + of.v.2 * 0.) };
                for _ in 1..parts { let one = own(); more.push(Lump { v: part(one, l), one, ..*l }); }
                l.v = part(l.one ^ 0x55, l);
            }
            // Water below, or ground. How that lies exactly is asked by what is about to touch it, for that is the dearest sum of all here.
            if l.at.2 > self.floor.ground[self.floor.idx(l.at.0, l.at.1)] + NEARS { return true; }
            let (deep, ground) = (self.streams.at(&self.floor, l.at.0, l.at.1).map(|r| r.z), self.floor.ground_at(l.at.0, l.at.1));
            let wet = deep.is_some() || self.floor.tile(l.at.0, l.at.1) == Tile::Water;
            if l.at.2 > deep.unwrap_or(ground).larger(ground) || self.floor.tile(l.at.0, l.at.1) == Tile::Wall { return true; }
            let hard = -l.v.2;
            if wet { hits.push((l.at.0, l.at.1, l.much, hard)); }
            if wet && l.broke == 0 && hard > THROWS_FROM && more.len() + THROWS < room {
                // A crown of drops, the higher the harder it came.
                let up = l.much * THROWN / THROWS as f32;
                for _ in 0..THROWS {
                    let one = own();
                    let out = (0.25 + 0.75 * die(one, 1)) * hard * THROWN_OUT;
                    let (a, b) = (sway(one, 2), sway(one, 3));
                    let k = out / a.hypotenuse(b).larger(0.2);
                    more.push(Lump { at: V(l.at.0, l.at.1, deep.unwrap_or(ground).larger(ground) + 0.02), v: V(a * k + l.v.0 * 0.5, b * k + l.v.1 * 0.5, hard * THROWN_UP * (0.2 + 0.8 * die(one, 4) * die(one, 6))), much: up, of: l.of, age: 0., broke: 1, one });
                }
                l.much *= 1. - THROWN;
                // And what is too fine to fall hangs over the place, and goes with the wind.
                let one = own();
                if die(one, 1) < FINES && more.len() < room {
                    let fine = l.much * FINE_MUCH;
                    l.much -= fine;
                    more.push(Lump { at: V(l.at.0, l.at.1, deep.unwrap_or(ground) + 0.1), v: V(sway(one, 2) * 1.5 + l.v.0, sway(one, 3) * 1.5 + l.v.1, hard * 0.16 * (0.4 + die(one, 4))), much: fine, of: l.of, age: 0., broke: FINE, one });
                }
            }
            if !wet { wets.push((l.at.0, l.at.1)); }
            sums[1 + !wet as usize] += l.much as f64;
            false
        });
        for (x, y, much, hard) in hits { self.streams.swell.struck(x, y, much, hard); }
        for (from, at, much) in splashed {
            let far = |l: &&Fall| { let (x, y) = l.lands(); (x - at.0).hypotenuse(y - at.1) };
            if let Some(l) = self.streams.falls.iter().min_by(|a, b| far(a).against(&far(b))) { let high = (l.foot, l.lip); self.streams.drench.struck(&self.floor, (from.0, from.1), at, high, much); }
        }
        for (x, y) in wets { if warm { self.damps(x, y, WETS) } else { self.rimes(x, y, WETS, RIMES) } }
        // A small flame goes out in it, a great one does not mind.
        for t in cools { if let Some(f) = self.fires.iter_mut().find(|f| (f.x, f.y) == t && f.heat < SMALL) { f.fuel = (f.fuel - COOLS * DT).larger(0.); } }
        s.lumps.append(&mut more);
        (s.n, s.sums) = (n, sums);
        self.streams.spate = s;
    }
    /// Whether there is rock, and no air, at a point of the world.
    fn rock_at(&self, p: V) -> bool {
        let (f, i) = (&self.floor, self.floor.idx(p.0, p.1));
        if f.over.is_empty() { return !f.tiles[i].open(); }
        p.2 < f.over[i] - 0.02 && (!f.tiles[i].open() || p.2 > f.ceil[i])
    }
    /// Who and what stands where water comes down.
    fn spate_meets(&self) -> Vec<Stands> {
        let falls = &self.streams.falls;
        let near = |x: f32, y: f32| falls.iter().any(|l| { let (a, b) = l.lands(); (a - x).abs().larger((b - y).abs()) < MEETS });
        let mut out = vec![];
        for (k, p) in self.everybody().filter(|(_, p)| near(p.x, p.y)) {
            out.push(Stands { x: p.x, y: p.y, r: PLAYER_R, foot: p.z, top: p.z + EYE_H + 0.12, who: Some(Body::Player(k)) });
        }
        for (k, m) in self.mobs.iter().enumerate().filter(|(_, m)| !m.gone && near(m.x, m.y)) {
            let (foot, high) = (self.floor.ground_at(m.x, m.y) + m.h, tall(m.figure()));
            out.push(Stands { x: m.x, y: m.y, r: m.girth(), foot, top: foot + high, who: Some(Body::Mob(k)) });
        }
        for t in self.floor.things.iter().filter(|t| t.solid && !t.gone && near(t.x, t.y)) { let z = self.floor.ground_at(t.x, t.y); out.push(Stands { x: t.x, y: t.y, r: 0.4, foot: z, top: z + THING, who: None }); }
        for l in self.lost.iter().filter(|l| near(l.at.0, l.at.1)) {
            let slots = &plan(l.figure).slots;
            let (mut r, mut lo, mut hi) = (0f32, f32::MAX, f32::MIN);
            for (_, s) in l.body.skin.iter().zip(slots).filter(|(s, _)| s.held) { let q = l.parts[s.part as usize].put(s.at); r = r.larger((q.0 - l.at.0).hypotenuse(q.1 - l.at.1)); lo = lo.smaller(q.2); hi = hi.larger(q.2); }
            let z = self.floor.ground_at(l.at.0, l.at.1);
            if r > 0.06 { out.push(Stands { x: l.at.0, y: l.at.1, r: r * 0.85, foot: z + lo, top: z + hi + 0.03, who: None }); }
        }
        out
    }
}
