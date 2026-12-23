//! What is rooted in the open: grass and flowers, a height to every tile, and trees and bushes, which are things on the floor
//! made of grains like any others. Grass is eaten, mown, trodden and burnt, and comes again; it swallows steps, hides what is
//! small and whoever crouches in it, and carries fire when it is dry. A tree is chipped, falls the way it was struck, lies
//! there, and leaves its stump. What the weather does is `sky`'s; what fire does is what it always did.

use crate::ether::{Cut, Grain};
use crate::land::Soil;
use crate::map::*;
use crate::nav::clear;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::{DT, green::*};
use gem_matter::{Part, R, Stuff, V, green::CUT};
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[repr(u8)]
pub enum Sort { #[default] Bare, Grass, /// Grass with flowers in it. They open by day.
    Flowers, /// High, and in the shade.
    Fern, /// By the water.
    Reed }
/// What grows on one tile: how high it stands, 0 to 1, how high it would, how trodden the ground is, and how black.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Tuft { pub sort: Sort, pub high: f32, pub full: f32, pub worn: f32, pub burnt: f32 }
#[derive(Clone, Default)]
pub struct Green { /// One for each tile of the floor, or none at all where nothing of the kind grows.
    pub tufts: Vec<Tuft>, /// Goes up whenever any of it looks otherwise.
    pub rev: u32, next: usize, under: usize }

fn dice(seed: u32, a: u32, b: u32) -> f32 { let h = (seed ^ a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0xc2b2_ae35)).wrapping_mul(0x9e37_79b1); let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); ((h ^ h >> 13) >> 8) as f32 / 16777216. }
fn lumps(seed: u32, x: f32, y: f32) -> f32 {
    let at = |a: i32, b: i32| dice(seed, a as u32, b as u32);
    let (i, j, u, v) = (x.floor() as i32, y.floor() as i32, x - x.floor(), y - y.floor());
    let (u, v) = (u * u * (3. - 2. * u), v * v * (3. - 2. * v));
    let (a, b) = (at(i, j) + (at(i + 1, j) - at(i, j)) * u, at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * u);
    a + (b - a) * v
}

pub fn is_tree(k: ThingKind) -> bool { matches!(k, ThingKind::Oak | ThingKind::Pine | ThingKind::Birch) }
/// Everything that is a thing and grew.
pub fn is_wood(k: ThingKind) -> bool { is_tree(k) || matches!(k, ThingKind::Bush | ThingKind::Stump | ThingKind::Log) }
/// How a falling tree has been falling for `t` seconds: slowly, and then not.
fn tilt(t: f32) -> f32 { ((t / FALLS).clamp(0., 1.)).powf(2.6) * (FRAC_PI_2 - 0.08) }
/// Leans a tree that is on its way down over its stump. `parts` stand in the world, their floor at `h`.
pub(crate) fn lean(t: &Thing, h: f32, parts: &mut [Part]) {
    if !is_tree(t.kind) || t.state != 1 { return; }
    let (dir, a) = (t.n as f32 / 1000., tilt(t.t));
    let (over, up, side) = (V(dir.cos(), dir.sin(), 0.), V(0., 0., 1.), V(-dir.sin(), dir.cos(), 0.));
    let (s, c) = a.sin_cos();
    let go = |v: V| { let (k, l, m) = (v.dot(over), v.dot(up), v.dot(side)); over * (k * c + l * s) + up * (l * c - k * s) + side * m };
    let foot = V(t.x, t.y, h + CUT);
    for p in parts.iter_mut().filter(|p| p.at.2 - h > CUT - 0.03) { *p = Part { at: foot + go(p.at - foot), turn: R(go(p.turn.0), go(p.turn.1), go(p.turn.2)) }; }
}

impl Floor {
    /// Trees, bushes and stumps where there is room for them, by dice of their own: `much` 0 to 1. `shy` says how much of a wood it is
    /// at a point, 0 to 1, and nothing grows where that is 0. No two trees are so near that nobody gets between them.
    pub fn plant(&mut self, seed: u32, much: f32, wood: impl Fn(f32, f32) -> f32) {
        let mut all: Vec<(f32, usize)> = (0..self.tiles.len()).filter(|i| self.tiles[*i] == Tile::Floor && self.flags[*i] & SOLID == 0 && self.ceil[*i] >= crate::land::SKY && !matches!(self.soil[*i], Soil::Built | Soil::Path)).map(|i| (dice(seed, 1, i as u32), i)).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut taken: Vec<(f32, f32, f32)> = self.things.iter().filter(|t| !t.gone).map(|t| (t.x, t.y, 1.6)).chain([(self.start.0, self.start.1, 3.), (self.exit.0, self.exit.1, 3.)]).chain(self.doors.iter().map(|d| { let c = d.center(); (c.0, c.1, 2.5) })).collect();
        let (mut trees, mut low) = ((TREES as f32 * much) as usize, (BUSHES as f32 * much) as usize);
        for (_, i) in all {
            let (tx, ty) = (i as i32 % self.w, i as i32 / self.w);
            let roll = |k: u32| dice(seed, k, i as u32);
            let (x, y) = (tx as f32 + 0.5, ty as f32 + 0.5);
            let deep = wood(x, y);
            if deep <= 0. || taken.iter().any(|t| (t.0 - x).hypot(t.1 - y) < t.2) { continue; }
            // Hard by a wall the crown would be in it.
            let walled = |r: i32| (-r..=r).any(|b| (-r..=r).any(|a| { let (a, b) = (tx + a, ty + b); a < 0 || b < 0 || a >= self.w || b >= self.h || !self.tiles[(b * self.w + a) as usize].open() }));
            let wet = (-3..=3).any(|b| (-3..=3).any(|a| self.tile(x + a as f32, y + b as f32) == Tile::Water));
            let tree = roll(2) < 0.25 + 0.75 * deep;
            if tree && trees > 0 && !walled(1) && roll(3) < deep * 0.8 {
                let kind = if wet || roll(4) > 0.78 { ThingKind::Birch } else if self.ground_at(x, y) > 0.3 && roll(5) < 0.8 || roll(5) < 0.2 { ThingKind::Pine } else { ThingKind::Oak };
                let (face, v) = (roll(6) * TAU, (roll(7) * 4.) as u8);
                let room = self.room_at[i].max(0) as usize;
                let t = self.add_thing(kind, x, y, room);
                (t.face, t.v) = (face, v);
                taken.push((x, y, 2.3));
                trees -= 1;
            } else if !tree && low > 0 {
                let kind = if roll(8) < 0.08 { ThingKind::Stump } else { ThingKind::Bush };
                let room = self.room_at[i].max(0) as usize;
                let face = roll(6) * TAU;
                self.add_thing(kind, x, y, room).face = face;
                taken.push((x, y, 1.5));
                low -= 1;
            }
            if trees == 0 && low == 0 { break; }
        }
    }
    /// What grows on the land by what its ground is: the wood is a wood, and elsewhere a tree stands alone.
    pub(crate) fn plant_land(&mut self, seed: u32) {
        let soil = self.soil.clone();
        let (w, woods) = (self.w, Floor::woods(seed));
        self.plant(seed, 1., |x, y| match soil[(y as i32 * w + x as i32) as usize] { Soil::Wood => 0.35 + 0.65 * woods(x, y), Soil::Meadow => 0.3 * (woods(x, y) - 0.3).max(0.02), Soil::Marsh => 0.15, Soil::Rock => 0.08, _ => 0. });
    }
    /// How a wood lies over open ground, for whoever has no better idea: thick here and there, clear between.
    pub fn woods(seed: u32) -> impl Fn(f32, f32) -> f32 { move |x, y| ((lumps(seed ^ 0x51, x / 9., y / 9.) - 0.42) * 3.2).clamp(0., 1.).max(0.06) }
}

impl World {
    /// Grass where the sky is open. It is higher away from where people walk, and by water it is reeds.
    pub(crate) fn green_lay(&mut self) {
        self.green = Green { rev: self.green.rev + 1, under: usize::MAX, ..Default::default() };
        if !self.sky.on { return; }
        let (f, seed) = (&self.floor, self.floor.seed ^ 0x6a55);
        let mut all = vec![Tuft::default(); f.tiles.len()];
        for i in (0..all.len()).filter(|i| self.sky.over(*i) && f.tiles[*i] == Tile::Floor && f.door_at[*i] < 0) {
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            let (n, m, k) = (lumps(seed, x / 5., y / 5.), lumps(seed ^ 9, x / 7., y / 7.), dice(seed, 3, i as u32));
            let near = |r: i32| (-r..=r).any(|b| (-r..=r).any(|a| f.tile(x + a as f32, y + b as f32) == Tile::Water));
            let shade = f.things.iter().any(|t| is_tree(t.kind) && !t.gone && (t.x - x).hypot(t.y - y) < 1.8);
            let soil = f.soil[i];
            if matches!(soil, Soil::Built | Soil::Path) || matches!(soil, Soil::Rock | Soil::Shore) && !near(1) && k < 0.9 { continue; }
            let shade = shade || soil == Soil::Wood && m > 0.6;
            let sort = if (near(1) || soil == Soil::Marsh && n > 0.55) && m > 0.35 { Sort::Reed } else if shade && m > 0.45 { Sort::Fern } else if n > 0.6 && !shade { Sort::Flowers } else if n + 0.2 * k > 0.2 { Sort::Grass } else { Sort::Bare };
            let full = match sort { Sort::Bare => 0., Sort::Grass => 0.25 + 0.6 * n * (0.7 + 0.3 * k), Sort::Flowers => 0.35 + 0.2 * k, Sort::Fern => 0.6 + 0.2 * k, Sort::Reed => 0.8 + 0.2 * k };
            all[i] = Tuft { sort, high: full, full, worn: 0., burnt: 0. };
        }
        self.green.tufts = all;
    }
    pub fn tuft(&self, x: f32, y: f32) -> Tuft { if self.green.tufts.is_empty() { Tuft::default() } else { self.green.tufts.get(self.floor.idx(x, y)).copied().unwrap_or_default() } }
    fn bush_at(&self, x: f32, y: f32) -> bool { !self.green.tufts.is_empty() && self.floor.things.iter().any(|t| t.kind == ThingKind::Bush && !t.gone && (t.x - x).hypot(t.y - y) < 0.6) }
    /// How much of whoever keeps low and still here cannot be seen, 0 to 1.
    pub fn green_hides(&self, x: f32, y: f32) -> f32 { if self.green.tufts.is_empty() { 0. } else if self.bush_at(x, y) { 0.85 } else { ((self.tuft(x, y).high - 0.4) * 1.6).clamp(0., 0.75) } }
    /// Whether whoever looks from here misses the player, who keeps still in what grows. From near by nobody does.
    pub(crate) fn green_veils(&self, x: f32, y: f32) -> bool {
        if self.green.tufts.is_empty() || self.sim.still < STILL { return false; }
        let (px, py) = (self.player.x, self.player.y);
        let hid = self.green_hides(px, py);
        hid > 0. && (px - x).hypot(py - y) > 1.5 + SEEN * (1. - hid)
    }
    /// How much is left of a footstep.
    pub(crate) fn green_hush(&self, x: f32, y: f32) -> f32 { 1. - HUSH * self.tuft(x, y).high }
    /// How dry everything out here is: 0 in the wet, 1 after a fair day.
    fn dry(&self) -> f32 { ((0.5 - self.sky.soaked) * 2.5).clamp(0., 1.) * (1. - self.sky.lying) }
    /// How long what grows on a tile would burn, in seconds.
    pub(crate) fn green_fuel(&self, tx: i32, ty: i32) -> f32 {
        if self.green.tufts.is_empty() { return 0.; }
        let t = self.tuft(tx as f32 + 0.5, ty as f32 + 0.5);
        let wood = if self.trees_on(tx, ty).next().is_some() { TREE_BURNS } else { 0. };
        wood.max(if t.high > 0.12 { GRASS_BURNS * t.high * self.dry() } else { 0. })
    }
    /// Grass does not hand on fire as readily as oil: green grass hardly at all, dry grass well enough.
    pub(crate) fn green_slows(&self, tx: i32, ty: i32) -> f32 { if self.green.tufts.is_empty() { return 1.; } let t = self.tuft(tx as f32 + 0.5, ty as f32 + 0.5); if t.sort == Sort::Bare { 1. } else { 0.25 + 0.6 * t.high } }
    fn trees_on(&self, tx: i32, ty: i32) -> impl Iterator<Item = usize> + '_ { self.floor.things.iter().filter(move |t| !t.gone && is_tree(t.kind) && t.x.floor() as i32 == tx && t.y.floor() as i32 == ty).map(|t| t.id) }
    pub(crate) fn green_burnt(&mut self, tx: i32, ty: i32) {
        if self.green.tufts.is_empty() { return; }
        let i = self.floor.idx(tx as f32 + 0.5, ty as f32 + 0.5);
        let t = &mut self.green.tufts[i];
        if t.sort != Sort::Bare && t.high > 0. { (t.high, t.burnt) = (0., 1.); self.green.rev += 1; }
    }
    /// Somebody bites it off. Says how much there was.
    pub(crate) fn green_graze(&mut self, x: f32, y: f32, by: f32) -> f32 {
        if self.green.tufts.is_empty() { return 0.; }
        let i = self.floor.idx(x, y);
        let t = &mut self.green.tufts[i];
        let had = t.high.min(by);
        t.high -= had;
        if had > 0. { self.green.rev += 1; }
        had
    }
    /// A foot has come down here: a little less grows where many do.
    pub(crate) fn green_trod(&mut self, x: f32, y: f32, heavy: f32) {
        if self.green.tufts.is_empty() { return; }
        let i = self.floor.idx(x, y);
        let t = &mut self.green.tufts[i];
        if t.sort == Sort::Bare { return; }
        t.worn = (t.worn + TREADS * heavy).min(0.85);
        t.high = t.high.min(t.full * (1. - t.worn));
        self.green.rev += 1;
    }
    /// A blade goes through it.
    pub(crate) fn green_cut(&mut self, reach: f32, arc: f32) -> usize {
        if self.green.tufts.is_empty() { return 0; }
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let mut n = 0;
        for j in -2..=2 { for i in -2..=2 {
            let (cx, cy) = (x.floor() + i as f32 + 0.5, y.floor() + j as f32 + 0.5);
            let (dx, dy) = (cx - x, cy - y);
            let d = dx.hypot(dy);
            if d > reach.min(MOWS) || d > 0.7 && angle_gap(dy.atan2(dx), face) > arc { continue; }
            let t = self.tuft(cx, cy);
            if t.high <= STUBBLE || !clear(&self.floor, x, y, cx, cy, false) { continue; }
            let at = self.floor.idx(cx, cy);
            self.green.tufts[at].high = STUBBLE;
            n += 1;
            for k in 0..4 { let a = dice(self.sim.beat, at as u32, k) * TAU; self.free(Grain::dust(cx + a.cos() * 0.3, cy + a.sin() * 0.3, 0.2 + 0.3 * t.high, (a.cos() * 0.7, a.sin() * 0.7, 1.4), Stuff::Leaf, leaf_rgb(t.sort))); }
        } }
        if n > 0 { self.green.rev += 1; self.emit(Ev::Reap, x + face.cos(), y + face.sin(), n as f32 * 4.); }
        n
    }

    pub(crate) fn green_step(&mut self) {
        if self.green.tufts.is_empty() { return; }
        // Where the player goes a path comes of it.
        let i = self.floor.idx(self.player.x, self.player.y);
        if i != self.green.under { self.green.under = i; let (x, y) = (self.player.x, self.player.y); self.green_trod(x, y, 1.); }
        // A few tiles a step come on by as much as they have in the time since they were last looked at.
        let n = self.green.tufts.len();
        let secs = n as f32 / GROWN_AT_ONCE as f32 * DT;
        let much = secs * (1. + self.sky.soaked) * if self.sky.warm > 4. { 1. } else { 0.1 };
        for _ in 0..GROWN_AT_ONCE {
            self.green.next = (self.green.next + 1) % n;
            let t = &mut self.green.tufts[self.green.next];
            if t.sort == Sort::Bare { continue; }
            let was = (t.high * 16.) as i32;
            t.worn = (t.worn - secs / WORN_LASTS).max(0.);
            t.burnt = (t.burnt - much / BURNT_LASTS).max(0.);
            t.high = (t.high + much / GROWS * (1. - 0.6 * t.burnt)).min(t.full * (1. - t.worn)).max(0.);
            if (t.high * 16.) as i32 != was { self.green.rev += 1; }
        }
        self.trees_fall();
        self.trees_burn();
    }
    /// From a crown that burns, sparks go with the wind.
    fn trees_burn(&mut self) {
        if !self.sim.beat.is_multiple_of(SPARKS_EVERY) { return; }
        for k in 0..self.fires.len() {
            let f = self.fires[k];
            if f.heat < 0.6 || self.trees_on(f.x, f.y).next().is_none() { continue; }
            let (x, y) = (f.x as f32 + 0.5, f.y as f32 + 0.5);
            let w = self.wind_at(x, y);
            let beat = self.sim.beat;
            let r = |k| dice(beat, k, (f.x * 512 + f.y) as u32);
            let (a, d) = (r(1) * TAU, 1.2 + r(2));
            let (tx, ty) = (x + a.cos() * d + w.0 * 0.5, y + a.sin() * d + w.1 * 0.5);
            let mut g = Grain::dust(x, y, 2., ((tx - x) * 0.8, (ty - y) * 0.8, 0.8), Stuff::Leaf, [240, 120, 40]);
            g.heat = 1.;
            self.free(g);
            if r(3) < SPARKS * self.dry() && clear(&self.floor, x, y, tx, ty, false) { let by = self.lit_by(f.x, f.y); self.ignite_by(tx, ty, 0., by); }
        }
    }

    // ------------------------------------------------------------ trees
    /// Whether so little holds it up that it goes. `struck`: which way the last blow went.
    pub(crate) fn tree_gives(&mut self, i: usize, p: &crate::props::Prop, struck: f32) -> bool {
        let t = &self.floor.things[i];
        if !is_tree(t.kind) || t.state != 0 { return false; }
        let Some((f, _)) = crate::props::stance(t) else { return false };
        let hangs = p.body.left as usize - p.body.adrift(f);
        if hangs as f32 > p.body.left as f32 * 0.55 && !p.fell() { return false; }
        self.tree_goes(i, struck);
        true
    }
    /// Whatever would break a barrel at once brings a tree down, away from the player. Whether it was one.
    pub(crate) fn tree_struck_down(&mut self, i: usize) -> bool {
        let t = &self.floor.things[i];
        if t.gone || !is_tree(t.kind) { return false; }
        if t.state == 0 { if self.prop(i).is_none() { let p = self.unprop(i); self.props.push(p); } let t = &self.floor.things[i]; let a = (t.y - self.player.y).atan2(t.x - self.player.x); self.tree_goes(i, a); }
        true
    }
    fn tree_goes(&mut self, i: usize, struck: f32) {
        let t = &self.floor.things[i];
        // With the blow, a little to one side, and with the wind.
        let (x, y) = (t.x, t.y);
        let w = self.wind_at(x, y);
        let d = struck + (dice(self.floor.seed, i as u32, self.sim.beat) - 0.5) * 0.5;
        let dir = (d.sin() + w.1 * 0.12).atan2(d.cos() + w.0 * 0.12);
        let t = &mut self.floor.things[i];
        (t.state, t.t, t.n) = (1, 0., (dir * 1000.) as i32);
        self.emit(Ev::Groan, x, y, Stuff::Wood as usize as f32 + 0.9);
        self.noise(x, y, 14., true);
    }
    fn trees_fall(&mut self) {
        for i in 0..self.floor.things.len() {
            let t = &mut self.floor.things[i];
            if t.gone || t.state != 1 || !is_tree(t.kind) { continue; }
            t.t += DT;
            if t.t >= FALLS { self.tree_lands(i); }
        }
    }
    /// It is down. Whoever stood under it knows it; its leaves are everywhere; the trunk lies there and the stump stands.
    fn tree_lands(&mut self, i: usize) {
        let (x, y, room, dir) = { let t = &self.floor.things[i]; (t.x, t.y, t.room, t.n as f32 / 1000.) };
        let hot = self.props.iter().find(|p| p.thing == i).is_some_and(|p| p.body.hot > 0);
        self.props.retain(|p| p.thing != i);
        let (c, s) = (dir.cos(), dir.sin());
        self.emit(Ev::Timber, x + c * 1.8, y + s * 1.8, 0.);
        self.noise(x + c * 1.8, y + s * 1.8, 24., true);
        let under = |px: f32, py: f32| { let (a, b) = ((px - x) * c + (py - y) * s, (py - y) * c - (px - x) * s); (0.5..3.4).contains(&a) && b.abs() < if a > 1.6 { 0.8 } else { 0.4 } };
        if under(self.player.x, self.player.y) { self.hurt("a tree you felled", x, y); }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.fightable() && m.h < 1.5 && under(m.x, m.y)) { self.wound(m, TREE_HURTS, dir, 0.3, Cut::Ball { eye: V(m.x, m.y, 2.5), dir: V(0., 0., -1.) }); }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        for k in 0..70u32 {
            let r = |j| dice(self.sim.beat ^ i as u32, k, j);
            let (a, b, h) = (1.4 + 1.9 * r(1), (r(2) - 0.5) * 1.6, 0.2 + r(3) * 0.7);
            let (gx, gy) = (x + c * a - s * b, y + s * a + c * b);
            if !clear(&self.floor, x, y, gx, gy, false) { continue; }
            let wood = k % 5 == 0;
            let mut g = Grain::dust(gx, gy, h, ((r(4) - 0.5) * 2., (r(5) - 0.5) * 2., 1. + r(6)), if wood { Stuff::Wood } else { Stuff::Leaf }, if wood { [110, 80, 57] } else { leaf_rgb(Sort::Fern) });
            g.heat = if hot { 1. } else { 0. };
            self.free(g);
        }
        // The stump keeps its place. The log lies as far along as there is room for it.
        self.unblock(x, y);
        let t = &mut self.floor.things[i];
        (t.kind, t.state, t.t, t.n, t.solid) = (ThingKind::Stump, 0, 0., 0, false);
        let lies = [1.9, 1.5, 2.4].into_iter().map(|d| (x + c * d, y + s * d)).find(|p| { let i = self.floor.idx(p.0, p.1); self.floor.tiles[i] == Tile::Floor && self.floor.flags[i] & SOLID == 0 && clear(&self.floor, x, y, p.0, p.1, false) });
        if let Some((lx, ly)) = lies { self.floor.add_thing(ThingKind::Log, lx, ly, room).face = dir - FRAC_PI_2; self.sim.dirty = true; if hot { self.ignite_by(lx, ly, 0., crate::blame::Spark::Stray); } }
    }
    /// Fire has had all of it: a tree leaves a black stump.
    pub(crate) fn tree_burnt(&mut self, i: usize) -> bool {
        if !is_tree(self.floor.things[i].kind) { return false; }
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        self.props.retain(|p| p.thing != i);
        self.unblock(x, y);
        let t = &mut self.floor.things[i];
        (t.kind, t.state, t.t, t.n, t.solid) = (ThingKind::Stump, 0, 0., 1, false);
        for k in 0..30 { let a = k as f32 * 2.4; self.free(Grain::dust(x + a.cos() * 0.3, y + a.sin() * 0.3, 0.3 + 0.08 * k as f32, (a.cos() * 0.5, a.sin() * 0.5, 0.3), Stuff::Ash, [60, 54, 56])); }
        self.emit(Ev::Consumed, x, y, ThingKind::Oak as usize as f32);
        true
    }
    /// For the lab: fells one towards `dir` at once.
    pub fn lab_fell(&mut self, i: usize, dir: f32) { if is_tree(self.floor.things[i].kind) { let p = self.unprop(i); self.props.push(p); self.tree_goes(i, dir); } }
}
fn leaf_rgb(s: Sort) -> [u8; 3] { match s { Sort::Reed => [150, 156, 84], Sort::Fern => [62, 104, 48], _ => [104, 140, 62] } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_falling_tree_turns_over_its_stump_and_lies_down() {
        assert!(tilt(0.) == 0. && tilt(FALLS) > 1.45 && tilt(FALLS) < FRAC_PI_2 && tilt(FALLS * 0.5) < 0.3);
        let mut f = Floor::glade(1);
        f.add_thing(ThingKind::Pine, 10.5, 30.5, 0);
        let t = f.things.last_mut().unwrap();
        (t.state, t.t, t.n) = (1, FALLS, (std::f32::consts::PI * 1000.) as i32);
        let t = t.clone();
        let mut parts = vec![];
        crate::props::stand(&t, 0., &mut parts).unwrap();
        let plan = gem_matter::plan(gem_matter::Figure::Pine);
        let at: Vec<V> = plan.slots.iter().map(|s| parts[s.part as usize].put(s.at)).collect();
        let west = at.iter().map(|p| p.0).fold(f32::MAX, f32::min);
        let high = at.iter().map(|p| p.2).fold(f32::MIN, f32::max);
        assert!(west < 8. && high < 2., "it reaches to {west} and stands {high}");
    }
}
