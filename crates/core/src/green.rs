//! What is rooted in the open: grass and flowers, a height to every tile, and trees and bushes, which are things on the floor
//! made of grains like any others. Grass is eaten, mown, trodden and burnt, and comes again; it swallows steps, hides what is
//! small and whoever crouches in it, and carries fire when it is dry. A tree is cut
//! through and goes over like whatever else is cut through: `shards`. What the weather does is `sky`'s; what fire does is what it always did.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Grain;
use crate::land::Soil;
use crate::map::*;
use crate::nav::clear;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::{DT, green::*};
use gem_matter::Stuff;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[repr(u8)]
pub enum Sort { #[default] Bare, Grass, /// Grass with flowers in it. They open by day.
    Flowers, /// High, and in the shade.
    Fern, /// By the water.
    Reed }
crate::pack::pack_enum!(Sort { Bare, Grass, Flowers, Fern, Reed });
/// What grows on one tile: how high it stands, 0 to 1, how high it would, how trodden the ground is, and how black.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Tuft { pub sort: Sort, pub high: f32, pub full: f32, pub worn: f32, pub burnt: f32, /// How damp its ground is: low, or by water.
    pub damp: f32, /// Which sixteenths of its ground have lost their blades to feet or a pick, and which to fire: `blades` says so.
    pub bare: u16, pub black: u16 }
crate::pack::pack!(Tuft { sort, high, full, worn, burnt, damp, bare, black });
#[derive(Clone, Default)]
pub struct Green { /// One for each tile of the floor, or none at all where nothing of the kind grows.
    pub tufts: Vec<Tuft>, /// Goes up whenever any of it looks otherwise.
    pub rev: u32, next: usize, pub(crate) under: usize, /// Where somebody has cut or trodden single blades, in order of the tiles: `blades`.
    pub touched: Vec<crate::blades::Touched>, /// How green all of it is that no warm ground keeps so: `season::sward_at`.
    pub fresh: f32 }
// `rev` is for whoever draws it: see `past::takes_over`.
crate::pack::pack!(Green { tufts, next, under, touched, fresh } anew { rev: 0 });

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

impl Floor {
    /// Trees, bushes and stumps where there is room for them, by dice of their own: `much` 0 to 1. `shy` says how much of a wood it is
    /// at a point, 0 to 1, and nothing grows where that is 0. No two trees are so near that nobody gets between them.
    pub fn plant(&mut self, seed: u32, much: f32, wood: impl Fn(f32, f32) -> f32) {
        let mut all: Vec<(f32, usize)> = (0..self.tiles.len()).filter(|i| self.tiles[*i] == Tile::Floor && self.flags[*i] & SOLID == 0 && self.ceil[*i] >= crate::land::SKY && !matches!(self.soil[*i], Soil::Built | Soil::Path | Soil::Bed)).map(|i| (dice(seed, 1, i as u32), i)).collect();
        all.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
        let mut taken: Vec<(f32, f32, f32)> = self.things.iter().filter(|t| !t.gone).map(|t| (t.x, t.y, 1.6)).chain([(self.start.0, self.start.1, 3.), (self.exit.0, self.exit.1, 3.)]).chain(self.doors.iter().map(|d| { let c = d.center(); (c.0, c.1, 2.5) })).collect();
        let (mut trees, mut low) = ((TREES as f32 * much) as usize, (BUSHES as f32 * much) as usize);
        for (_, i) in all {
            let (tx, ty) = (i as i32 % self.w, i as i32 / self.w);
            let roll = |k: u32| dice(seed, k, i as u32);
            let (x, y) = (tx as f32 + 0.5, ty as f32 + 0.5);
            let deep = wood(x, y);
            if deep <= 0. || taken.iter().any(|t| (t.0 - x).hypotenuse(t.1 - y) < t.2) { continue; }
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
    pub(crate) fn plant_land(&mut self, seed: u32, cut: &crate::ravine::Cut) {
        let soil = self.soil.clone();
        let (w, woods, mut bare) = (self.w, Floor::woods(seed), crate::stream::washed(self));
        // A watch post or trading place can lie a few steps off the road.
        for person in &crate::folk::PEOPLE { for stop in person.day { bare[self.idx(stop.at.0, stop.at.1)] = true; } }
        self.plant(seed, 1., |x, y| if bare[(y as i32 * w + x as i32) as usize] || cut.clear(x as i32, y as i32) || crate::country::bare(seed, x, y) || crate::garden::clear(seed, x as i32, y as i32) { 0. } else { match soil[(y as i32 * w + x as i32) as usize] { Soil::Wood => 0.35 + 0.65 * woods(x, y), Soil::Meadow => 0.3 * (woods(x, y) - 0.3).larger(0.02), Soil::Marsh => 0.15, Soil::Rock => 0.08, _ => 0. } });
    }
    /// How a wood lies over open ground, for whoever has no better idea: thick here and there, clear between.
    pub fn woods(seed: u32) -> impl Fn(f32, f32) -> f32 { move |x, y| ((lumps(seed ^ 0x51, x / 9., y / 9.) - 0.42) * 3.2).clamp(0., 1.).larger(0.06) }
}

impl World {
    /// Grass where the sky is open. It is higher away from where people walk, and by water it is reeds.
    pub(crate) fn green_lay(&mut self) {
        self.green = Green { rev: self.green.rev + 1, under: usize::MAX, fresh: crate::season::sward_at(self.sky.days(), 0.), ..Default::default() };
        if !self.sky.on { return; }
        let (f, seed) = (&self.floor, self.floor.seed ^ 0x6a55);
        let mut all = vec![Tuft::default(); f.tiles.len()];
        for i in (0..all.len()).filter(|i| self.sky.over(*i) && f.tiles[*i] == Tile::Floor && self.streams.deep(f, (*i as i32 % f.w) as f32 + 0.5, (*i as i32 / f.w) as f32 + 0.5) == 0. && f.door_at[*i] < 0) {
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            let (n, m, k) = (lumps(seed, x / 5., y / 5.), lumps(seed ^ 9, x / 7., y / 7.), dice(seed, 3, i as u32));
            let near = |r: i32| (-r..=r).any(|b| (-r..=r).any(|a| self.watery(x + a as f32, y + b as f32)));
            let shade = f.things.iter().any(|t| is_tree(t.kind) && !t.gone && (t.x - x).hypotenuse(t.y - y) < 1.8);
            let soil = f.soil[i];
            if matches!(soil, Soil::Built | Soil::Path | Soil::Bed) || matches!(soil, Soil::Rock | Soil::Shore) && !near(1) && k < 0.9 { continue; }
            let shade = shade || soil == Soil::Wood && m > 0.6;
            let drift = f.drift(i as i32 % f.w, i as i32 / f.w);
            let sort = if drift.is_some() && soil == Soil::Meadow && !shade { Sort::Flowers } else if (near(1) || soil == Soil::Marsh && n > 0.55) && m > 0.35 { Sort::Reed } else if shade && m > 0.45 { Sort::Fern } else if n > 0.6 && !shade { Sort::Flowers } else if n + 0.2 * k > 0.2 { Sort::Grass } else { Sort::Bare };
            // Low ground is damp and so is what lies by water, and a hilltop is dry.
            // A cliff near by says no more than a bank does.
            let (mut sum, mut many, here) = (0., 0., f.ground_at(x, y));
            for b in -2..=2 { for a in -2..=2 { let p = (x + a as f32 * 1.5, y + b as f32 * 1.5); if f.tile(p.0, p.1).open() { (sum, many) = (sum + (f.ground_at(p.0, p.1) - here).clamp(-0.5, 0.5), many + 1.); } } }
            let hollow = if many > 0. { sum / many } else { 0. };
            let damp = (0.35 + 0.4 * (n - 0.5) + hollow * HOLLOWS + if near(1) { 0.5 } else if near(3) { 0.3 } else { 0. } + if shade { 0.15 } else { 0. }).clamp(0., 1.);
            let full = match sort { Sort::Bare => 0., Sort::Grass => (0.1 + 0.35 * n * (0.7 + 0.3 * k) + 0.55 * damp).smaller(1.), Sort::Flowers if drift.is_some() => 0.6 + 0.25 * k, Sort::Flowers => 0.35 + 0.2 * k, Sort::Fern => 0.6 + 0.2 * k, Sort::Reed => 0.8 + 0.2 * k };
            all[i] = Tuft { sort, high: full, full, worn: 0., burnt: 0., damp, bare: 0, black: 0 };
        }
        self.green.tufts = all;
    }
    /// What grows there, as high as it is on the whole: see `blades` for the single ones.
    pub fn tuft(&self, x: f32, y: f32) -> Tuft {
        if self.green.tufts.is_empty() { return Tuft::default(); }
        let i = self.floor.idx(x, y);
        let t = self.green.tufts.get(i).copied().unwrap_or_default();
        if self.green.touched.is_empty() && t.worn <= 0. { t } else { Tuft { high: self.blades_mean(i, &t), ..t } }
    }
    fn bush_at(&self, x: f32, y: f32) -> bool { !self.green.tufts.is_empty() && self.floor.things.iter().any(|t| t.kind == ThingKind::Bush && !t.gone && (t.x - x).hypotenuse(t.y - y) < 0.6) }
    /// How much of whoever keeps low and still here cannot be seen, 0 to 1.
    pub fn green_hides(&self, x: f32, y: f32) -> f32 { if self.green.tufts.is_empty() { 0. } else if self.bush_at(x, y) { 0.85 } else { ((self.tuft(x, y).high - 0.4) * 1.6).clamp(0., 0.75) } }
    /// Whether whoever looks from here misses the player, who keeps still in what grows. From near by nobody does.
    pub(crate) fn green_veils(&self, x: f32, y: f32) -> bool {
        if self.green.tufts.is_empty() || self.sim.still < STILL { return false; }
        let (px, py) = (self.player.x, self.player.y);
        let hid = self.green_hides(px, py);
        hid > 0. && (px - x).hypotenuse(py - y) > 1.5 + SEEN * (1. - hid)
    }
    /// How much is left of a footstep.
    pub(crate) fn green_hush(&self, x: f32, y: f32) -> f32 { 1. - HUSH * self.tuft(x, y).high }
    /// How dry everything out here is: 0 in the wet, 1 after a fair day.
    fn dry(&self, x: f32, y: f32) -> f32 { ((0.5 - self.sky.soaked) * 2.5).clamp(0., 1.) * (1. - self.snow_at(x, y)) }
    /// How green what grows is there, 0 straw to 1.
    pub fn green_fresh(&self, x: f32, y: f32) -> f32 { self.green.fresh.larger(KEPT_GREEN * self.sky.hearth(x, y)) }
    /// How long what grows on a tile would burn, in seconds.
    pub(crate) fn green_fuel(&self, tx: i32, ty: i32) -> f32 {
        if self.green.tufts.is_empty() { return 0.; }
        let t = self.tuft(tx as f32 + 0.5, ty as f32 + 0.5);
        let wood = if self.trees_on(tx, ty).next().is_some() { TREE_BURNS } else { 0. };
        let dry = self.dry(tx as f32 + 0.5, ty as f32 + 0.5);
        wood.larger(if t.high > 0.12 { GRASS_BURNS * t.high * dry } else { 0. }).larger(self.litter_fuel(tx, ty) * dry)
    }
    /// Grass does not hand on fire as readily as oil: green grass hardly at all, dry grass well enough.
    pub(crate) fn green_slows(&self, tx: i32, ty: i32) -> f32 { if self.green.tufts.is_empty() { return 1.; } let t = self.tuft(tx as f32 + 0.5, ty as f32 + 0.5); if t.sort == Sort::Bare { 1. } else { CATCHES.0 + CATCHES.1 * t.high } }
    fn trees_on(&self, tx: i32, ty: i32) -> impl Iterator<Item = usize> + '_ { self.floor.things.iter().filter(move |t| !t.gone && is_tree(t.kind) && t.x.floor() as i32 == tx && t.y.floor() as i32 == ty).map(|t| t.id) }
    pub(crate) fn green_burnt(&mut self, tx: i32, ty: i32) {
        self.litter_burnt(tx, ty);
        if self.green.tufts.is_empty() { return; }
        let i = self.floor.idx(tx as f32 + 0.5, ty as f32 + 0.5);
        let t = self.green.tufts[i];
        if t.sort != Sort::Bare && t.high > 0. { self.blades_burnt(i); self.green.tufts[i].high = 0.; self.green.rev += 1; }
    }
    /// Somebody bites it off, next to its mouth. Says how much there was.
    pub fn green_graze(&mut self, x: f32, y: f32, by: f32) -> f32 {
        if self.green.tufts.is_empty() { return 0.; }
        let (i, snow) = (self.floor.idx(x, y), self.snow_at(x, y));
        let high = self.green.tufts[i].high;
        if high <= STUBBLE { return 0.; }
        // Under snow there is little to be had.
        self.blades_bitten(i, x, y, by * (1. - 0.8 * snow) / high) * (high - STUBBLE)
    }
    /// A foot has come down here: a little less grows where many do.
    pub(crate) fn green_trod(&mut self, x: f32, y: f32, heavy: f32) {
        if self.green.tufts.is_empty() { return; }
        let i = self.floor.idx(x, y);
        let t = &mut self.green.tufts[i];
        if t.sort == Sort::Bare { return; }
        t.worn = (t.worn + TREADS * heavy).smaller(0.85);
        self.green.rev += 1;
        // Feet say themselves where they come down: `blades_pressed`. A pick has it all out at once.
        if heavy > 1. { self.blades_worn(i, x, y); }
    }
    /// A blade goes through it.
    pub(crate) fn green_cut(&mut self, reach: f32, arc: f32) {
        if self.green.tufts.is_empty() { return; }
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let mut n = 0.;
        for j in -3..=3 { for i in -3..=3 {
            let (cx, cy) = (x.floor() + i as f32 + 0.5, y.floor() + j as f32 + 0.5);
            let (dx, dy) = (cx - x, cy - y);
            let d = dx.hypotenuse(dy);
            // Some of a tile may be within reach when its middle is not.
            if d > reach.smaller(MOWS) + 0.75 || self.green.tufts.get(self.floor.idx(cx, cy)).is_none_or(|t| t.high <= STUBBLE) || !clear(&self.floor, x, y, cx, cy, false) { continue; }
            n += self.blades_cut(self.floor.idx(cx, cy), |bx, by| { let (dx, dy) = (bx - x, by - y); let d = dx.hypotenuse(dy); d < reach.smaller(MOWS) && (d < 0.35 || angle_gap(dy.arctangent2(dx), face) < arc) });
        } }
        if n > 0. { self.emit(Ev::Reap, x + face.cosine(), y + face.sine(), n * 4.); }
    }

    pub(crate) fn green_step(&mut self) {
        if self.green.tufts.is_empty() { return; }
        // Where the player goes a path comes of it.
        self.each(|w| {
            let i = w.floor.idx(w.player.x, w.player.y);
            if i != w.green.under { w.green.under = i; let (x, y) = (w.player.x, w.player.y); w.green_trod(x, y, 1.); }
        });
        // A few tiles a step come on by as much as they have in the time since they were last looked at.
        let n = self.green.tufts.len();
        if self.green.next + GROWN_AT_ONCE >= n { self.green.fresh = crate::season::sward_at(self.sky.days(), 0.); }
        let secs = n as f32 / GROWN_AT_ONCE as f32 * DT;
        let much = secs * (1. + self.sky.soaked) * if self.sky.warm > 4. { 1. } else { 0.1 };
        for _ in 0..GROWN_AT_ONCE {
            self.green.next = (self.green.next + 1) % n;
            // Straw does not grow, and what is left of it in winter lies low.
            let (x, y) = ((self.green.next as i32 % self.floor.w) as f32 + 0.5, (self.green.next as i32 / self.floor.w) as f32 + 0.5);
            let fresh = self.green_fresh(x, y);
            self.blades_grow(self.green.next, fresh);
            let t = &mut self.green.tufts[self.green.next];
            if t.sort == Sort::Bare { continue; }
            let was = (t.high * 16.) as i32;
            t.worn = (t.worn - secs / WORN_LASTS).larger(0.);
            t.burnt = (t.burnt - much / BURNT_LASTS).larger(0.);
            t.high = (t.high + much / GROWS * (1. - 0.6 * t.burnt) * fresh).smaller(t.full * (0.55 + 0.45 * fresh)).larger(0.);
            if (t.high * 16.) as i32 != was { self.green.rev += 1; }
        }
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
            let (tx, ty) = (x + a.cosine() * d + w.0 * 0.5, y + a.sine() * d + w.1 * 0.5);
            let mut g = Grain::dust(x, y, 2., ((tx - x) * 0.8, (ty - y) * 0.8, 0.8), Stuff::Leaf, [240, 120, 40]);
            g.heat = 1.;
            self.free(g);
            if r(3) < SPARKS * self.dry(x, y) && clear(&self.floor, x, y, tx, ty, false) { let by = self.lit_by(f.x, f.y); self.ignite_by(tx, ty, 0., by); }
        }
    }

    // ------------------------------------------------------------ trees
    /// Fire has had all of it: a tree leaves a black stump.
    pub(crate) fn tree_burnt(&mut self, i: usize) -> bool {
        if !is_tree(self.floor.things[i].kind) { return false; }
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        self.props.retain(|p| p.thing != i);
        self.unblock(x, y);
        let t = &mut self.floor.things[i];
        (t.kind, t.state, t.t, t.n, t.solid) = (ThingKind::Stump, 0, 0., 1, false);
        for k in 0..30 { let a = k as f32 * 2.4; self.free(Grain::dust(x + a.cosine() * 0.3, y + a.sine() * 0.3, 0.3 + 0.08 * k as f32, (a.cosine() * 0.5, a.sine() * 0.5, 0.3), Stuff::Ash, [60, 54, 56])); }
        self.emit(Ev::Consumed, x, y, ThingKind::Oak as usize as f32);
        true
    }
    /// For the lab: fells one towards `dir` at once, as a blast on its other side would.
    pub fn lab_fell(&mut self, i: usize, dir: f32) { let t = &self.floor.things[i]; let from = (t.x - dir.cosine(), t.y - dir.sine()); if is_tree(t.kind) { self.undermined(i, Some(from)); } }
}
pub(crate) fn leaf_rgb(s: Sort) -> [u8; 3] { match s { Sort::Reed => [150, 156, 84], Sort::Fern => [62, 104, 48], _ => [104, 140, 62] } }
