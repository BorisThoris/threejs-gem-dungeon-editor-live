//! Alcoves behind bars, for whoever wants what is in them. Bars are made of a stuff, and whatever gets through that stuff
//! gets through them; or they are lifted, by a chain over a wheel, which weight on a pan in the floor pulls at, or somebody's hands. Nothing a run needs is ever behind any.
//!
//! Bars are furniture (`props`) and come apart as it does; what works on them where they stand (bile, a flame near ice, water
//! on hot iron) is asked of the bank here. A pan asks everything that lies or stands on it what it is made of, and how much.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::asks::Ask;
use crate::building::SIDES;
use crate::ether::{Body, Mind, flammable};
use crate::map::*;
use crate::nav::clear;
use crate::props::{stance, stand};
use crate::rng::Rng;
use crate::shards::{weight, weight_over, whole};
use crate::state::*;
use crate::tuning::cages::*;
use crate::tuning::heat::{HEARTH, THAWS};
use crate::tuning::{DT, wet::CELLS};
use crate::wet::douses;
use gem_matter::bank::AIR;
use gem_matter::{Figure, GRAIN, Meet, Stuff, meet, plan};
use std::collections::VecDeque;

/// What bars are made of, by their `n`.
const OF: [(Stuff, Figure); 3] = [(Stuff::Iron, Figure::CageIron), (Stuff::Wood, Figure::CageWood), (Stuff::Ice, Figure::CageIce)];
/// `state` of bars that have gone, once it has been said.
const TOLD: u8 = 9;
/// `state` of a pan with enough on it, and of the bars it lifts.
const ENOUGH: u8 = 3;
/// `v` of bars: somebody hauls on their chain, or has let go of it, and it runs back over its wheel.
pub(crate) const HAULED: u8 = 1;
const RUNS_BACK: u8 = 2;
/// `v` of a pan that was trodden down past where it comes up from.
const JAMMED: u8 = 1;

pub fn stuff(t: &Thing) -> Stuff { OF[t.n.rem_euclid(3) as usize].0 }
pub fn made(t: &Thing) -> Figure { OF[t.n.rem_euclid(3) as usize].1 }
/// They stand in slots in the wall and do not come down when their feet are gone.
pub fn hangs(f: Figure) -> bool { OF.iter().any(|o| o.1 == f) }
/// Everything bars are made of.
pub(crate) fn kinds() -> impl Iterator<Item = Stuff> { OF.iter().map(|o| o.0) }
/// How far off the ground a thing is held: only bars and ropes are.
pub fn lift(t: &Thing) -> f32 { match t.kind { ThingKind::Bars | ThingKind::Cage => t.t * HIGH, ThingKind::Rope => t.t, _ => 0. } }
/// Whether fire takes to a thing. Of most it is enough to know what they are.
pub fn burns(t: &Thing) -> bool { flammable(t.kind) || t.kind == ThingKind::Bars && stuff(t).row().tinder > 0. }
/// Where a point is from bars: how far out in front of them, and how far to the side.
fn from(t: &Thing, x: f32, y: f32) -> (f32, f32) { let (o, dx, dy) = (t.out(), x - t.x, y - t.y); (dx * o.0 + dy * o.1, dx * o.1 - dy * o.0) }
/// Shut in: bars are down, and this is on the wrong side of them.
pub(crate) fn behind(t: &Thing, x: f32, y: f32) -> bool { let (out, off) = from(t, x, y); !t.on && (-1.6..-0.2).contains(&out) && off.abs() < 0.9 }
/// The share of what is left that a blow takes out, before what each grain costs it. Against what is as hard as a blade it
/// is hardly anything, unless that has gone brittle.
pub(crate) fn bite(t: &Thing, b: &Body, damage: i32) -> f32 {
    let brittle = b.skin.iter().filter(|s| s.held && s.frail > 0).count() as f32 > b.left as f32 * BRITTLE_SHARE;
    (damage as f32 * BITE * if crate::gear::turns(stuff(t)) && !brittle { HARD } else { 1. } * b.skin.len() as f32 / b.left.max(1) as f32).smaller(1.)
}

/// What is left of a body weighs so much, or all of it if nothing has touched it.
fn weighs(f: Figure, b: &Body) -> f32 { if b.skin.is_empty() { whole(f) } else { weight(f, b) } }

/// The weight of a traveller as a plant, pan or sheet of ice would feel it.
fn traveller(on: f32, p: &Player) -> f32 { on + YOU + p.limbs.weighs() + p.gear.plates.as_ref().map_or(0., |(f, b)| weighs(*f, b)) }

fn mid(p: (i32, i32)) -> (f32, f32) { (p.0 as f32 + 0.5, p.1 as f32 + 0.5) }
/// Where an alcove goes: the tile in front of it, the way out of it, and the tile the pan is in.
#[derive(Clone, Copy)]
struct Place { front: (i32, i32), side: usize, pan: (i32, i32) }

/// Everywhere that can be walked to without stepping on a trap or on ground that may not hold.
fn safely(f: &Floor) -> Vec<bool> {
    let mut out = vec![false; f.tiles.len()];
    let mut not: Vec<bool> = (0..f.tiles.len()).map(|i| f.flags[i] & SOLID != 0 || !f.tiles[i].open() || f.door_at[i] >= 0 && !matches!(f.doors[f.door_at[i] as usize].kind, DoorKind::Door | DoorKind::Arch)).collect();
    for t in f.things.iter().filter(|t| !t.gone && (is_trap(t.kind) || t.kind == ThingKind::Slab)) { not[f.idx(t.x, t.y)] = true; }
    let mut q = VecDeque::from([f.idx(f.start.0, f.start.1)]);
    out[q[0]] = true;
    while let Some(i) = q.pop_front() { for d in [1, -1, f.w, -f.w] {
        let n = (i as i32 + d) as usize;
        if !out[n] && !not[n] { out[n] = true; q.push_back(n); }
    } }
    out
}

impl World {
    // ------------------------------------------------------------ where they are
    /// Cuts the alcoves into a floor that is drawn, with dice of their own.
    pub(crate) fn cages_lay(&mut self, shed: &mut crate::crumbs::Off) {
        if self.floor.depth == 0 || self.floor.depth > crate::tuning::FLOORS { return; }
        let mut rng = Rng::named(self.floor.seed, &format!("cage{}", self.floor.depth));
        let asks = self.floor_asks();
        let wants = match asks { Some(Ask::Weight | Ask::Bars(_)) => asks, _ => None };
        if !rng.chance(CHANCE) && wants.is_none() { return; }
        let way = safely(&self.floor);
        let mut found = self.cage_place(&way, &mut rng, if wants.is_some() { usize::MAX } else { TRIES }, false);
        // A floor that has to have one also looks in rooms that are something already, and further off for the pan.
        if wants.is_some() && found.is_none() { found = self.cage_place(&way, &mut rng, usize::MAX, true); }
        let Some(p) = found else { return };
        let (x, y) = mid(p.front);
        let suits = match self.floor.rooms[self.floor.room_of(x, y) as usize].biome { Biome::Stone | Biome::Ember => 0, Biome::Timber | Biome::Moss => 1, Biome::Cistern | Biome::Bone => 2 };
        let n = if rng.chance(SUITS) { suits } else { rng.int(0, 2) };
        // Ice is not kept beside a flame.
        let flame = self.floor.things.iter().any(|t| (is_alight(t) || matches!(t.kind, ThingKind::Brazier | ThingKind::Forge)) && (t.x - x).hypotenuse(t.y - y) < THAWS + 1.5);
        shed.forget(&self.floor.rooms[self.floor.room_of(x, y) as usize]);
        if let Some(Ask::Bars(s)) = wants { return self.cage_build(p, OF.iter().position(|o| o.0 == s).unwrap_or(0) as i32); }
        self.cage_build(p, if n == 2 && flame { 0 } else { n });
    }
    fn cage_place(&self, way: &[bool], rng: &mut Rng, tries: usize, any: bool) -> Option<Place> {
        let f = &self.floor;
        let mut all = vec![];
        for y in 4..f.h - 4 { for x in 4..f.w - 4 { all.extend((0..4).filter(|side| self.cage_fits(way, (x, y), SIDES[*side], any)).map(|side| ((x, y), side))); } }
        rng.shuffle(&mut all);
        let far = if any { PAN_FAR } else { PAN_REACH };
        all.into_iter().take(tries).find_map(|(front, side)| Some(Place { front, side, pan: self.cage_pan_near(way, front, SIDES[side], far, rng)? }))
    }
    /// Whether an alcove two deep can go into the wall behind a tile of floor, `d` being the way out of it: all stone round
    /// it, nothing on that, and nothing near that opens.
    fn cage_fits(&self, way: &[bool], p: (i32, i32), d: (i32, i32), any: bool) -> bool {
        let f = &self.floor;
        let id = |x: i32, y: i32| (y * f.w + x) as usize;
        let i = id(p.0, p.1);
        let r = f.room_at[i];
        if !way[i] || r < 0 || f.tiles[i] != Tile::Floor || f.ceil[i] - f.ground[i] < DOOR_H { return false; }
        if f.rooms[r as usize].kind != RoomKind::Normal || !any && f.made_of(r as usize).is_some() { return false; }
        let (a, b) = ((p.0 - d.0, p.1 - d.1), (p.0 - 2 * d.0, p.1 - 2 * d.1));
        // The front of it is open where the room is.
        let stone = |q: (i32, i32)| (-1..=1).all(|y| (-1..=1).all(|x| { let (x, y) = (q.0 + x, q.1 + y); (d.0 != 0 && x == p.0 || d.1 != 0 && y == p.1 || !f.tiles[id(x, y)].open()) && f.door_at[id(x, y)] < 0 }));
        if !stone(a) || !stone(b) || !self.cage_bare(p) { return false; }
        let near = |x: i32, y: i32, far: i32| [a, b].iter().any(|q| (q.0 - x).abs().larger((q.1 - y).abs()) <= far);
        let (cx, cy) = mid(a);
        f.doors.iter().all(|d| { let c = d.center(); (c.0 - cx).hypotenuse(c.1 - cy) > 2.8 })
            && self.building.weak.iter().all(|w| !near(w.x, w.y, 2))
            && self.secrets.hollows.iter().all(|h| !near(h.seam.0, h.seam.1, 2) && h.cells.iter().all(|c| !near(c.0, c.1, 2))) && !self.secrets.keeps(r as i32)
            && f.things.iter().filter(|t| is_hung(t.kind)).all(|t| { let o = t.out(); !near((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32, if t.kind == ThingKind::Stairs { 4 } else { 1 }) })
    }
    /// Nothing stands, lies or sleeps there.
    fn cage_bare(&self, p: (i32, i32)) -> bool {
        let here = |x: f32, y: f32| (x.floor() as i32, y.floor() as i32) == p;
        !self.floor.things.iter().any(|t| !t.gone && here(t.x, t.y)) && !self.mobs.iter().any(|m| here(m.x, m.y))
    }
    /// A place for the pan a step or so off, level with the bars and in sight of them.
    fn cage_pan_near(&self, way: &[bool], p: (i32, i32), d: (i32, i32), far: i32, rng: &mut Rng) -> Option<(i32, i32)> {
        let f = &self.floor;
        let (i, (x, y)) = (f.idx(p.0 as f32, p.1 as f32), mid(p));
        let (bx, by) = (x - d.0 as f32 * 0.45, y - d.1 as f32 * 0.45);
        let good = |q: &(i32, i32)| {
            let (x, y) = mid(*q);
            if *q == p || q.0 < 1 || q.1 < 1 || q.0 >= f.w - 1 || q.1 >= f.h - 1 { return false; }
            let j = f.idx(x, y);
            way[j] && f.room_at[j] == f.room_at[i] && self.cage_bare(*q) && clear(f, x, y, bx, by, false)
                && f.doors.iter().all(|d| { let c = d.center(); (c.0 - x).hypotenuse(c.1 - y) > 1.8 })
                && (0..=8).all(|k| { let k = k as f32 / 8.; let j = f.idx(x + (bx - x) * k, y + (by - y) * k); f.tiles[j] == Tile::Floor && f.ground[j] == f.ground[i] })
        };
        let all: Vec<_> = (-far..=far).flat_map(|b| (-far..=far).map(move |a| (p.0 + a, p.1 + b))).filter(good).collect();
        if all.is_empty() { return None; }
        // The one that is drawn, unless no chain can lie from there.
        let first = rng.pick(&all);
        std::iter::once(first).chain(&all).find(|q| self.chain_goes(**q, p)).copied()
    }
    /// The floor is only just being set up: nobody has yet worked anything out from it, so nothing counts as opened.
    fn cage_build(&mut self, p: Place, n: i32) {
        let d = SIDES[p.side];
        let (x, y) = mid(p.front);
        let (room, ground, had) = (self.floor.room_of(x, y), self.floor.bare_at(x, y), self.floor.opened.len());
        for k in 1..=2 {
            let (tx, ty) = (p.front.0 - d.0 * k, p.front.1 - d.1 * k);
            self.floor.open_up(tx, ty, room as i16, ground);
            for b in -1..=1 { for a in -1..=1 { let i = ((ty + b) * self.floor.w + tx + a) as usize; if self.floor.tiles[i] == Tile::Void { self.floor.tiles[i] = Tile::Wall; self.floor.flags[i] = SOLID | OPAQUE; } } }
        }
        self.floor.opened.truncate(had);
        let (ox, oy, face, room) = (d.0 as f32, d.1 as f32, p.side as f32 * std::f32::consts::FRAC_PI_2, room.max(0) as usize);
        self.floor.add_thing(ThingKind::Chest, x - 2. * ox, y - 2. * oy, room).face = face;
        let t = self.floor.add_thing(ThingKind::Bars, x - ox, y - oy, room);
        (t.face, t.n) = (face, n);
        let bars = t.id;
        let (px, py) = mid(p.pan);
        let pan = self.floor.add_thing(ThingKind::Scale, px, py, room).id;
        self.chain_to(pan, bars);
        self.sim.dirty = true;
    }
    /// The lab with an alcove in its west wall, behind bars of a stuff (of iron, if there are none of that), and a pan that
    /// water out of the barrel runs over. Nobody is about. Says which things the bars and the pan are.
    pub fn lab_cage(seed: u32, of: Stuff) -> (World, usize, usize) {
        let mut w = World::lab(seed);
        w.mobs.clear();
        let (bars, pan) = w.lab_alcove(of);
        (w, bars, pan)
    }
    /// Keep the guard and put a real hanging weight over the scale for practice.
    pub fn lab_counterweight(&mut self) {
        let (_, i) = self.lab_alcove(Stuff::Iron);
        let t = &self.floor.things[i];
        self.hoist(gem_matter::Figure::Roundstone, t.x, t.y);
    }
    fn lab_alcove(&mut self, of: Stuff) -> (usize, usize) {
        let w = self;
        // The room has to have something to be cut into.
        for t in w.floor.things.iter_mut().filter(|t| t.x < 6.) { t.gone = true; }
        for y in 2..12 { for x in 2..6 { let i = (y * w.floor.w + x) as usize; (w.floor.tiles[i], w.floor.room_at[i], w.floor.flags[i]) = (Tile::Wall, -1, SOLID | OPAQUE); } }
        let n = w.floor.things.len();
        w.cage_build(Place { front: (6, 7), side: 0, pan: (7, 5) }, OF.iter().position(|o| o.0 == of).unwrap_or(0) as i32);
        w.rebuild();
        w.light_up();
        (n + 1, n + 2)
    }

    // ------------------------------------------------------------ what becomes of them
    pub(crate) fn cages_step(&mut self) {
        let beat = self.sim.beat;
        for i in 0..self.floor.things.len() {
            match self.floor.things[i].kind {
                ThingKind::Scale if beat.is_multiple_of(WEIGHS) => self.by(self.seated(), |w| w.cage_weigh(i)),
                ThingKind::Plate if beat.is_multiple_of(WEIGHS) => self.plate_feels(i),
                ThingKind::Bars | ThingKind::Cage => {
                    if !self.floor.things[i].gone && beat.is_multiple_of(EVERY) { self.cage_weathers(i); }
                    if !self.floor.things[i].gone && beat.is_multiple_of(WEIGHS) { self.cage_pulled(i); }
                    self.cage_moves(i);
                }
                _ => {}
            }
        }
    }

    /// What pulls at bars: whatever pan has a whole chain to them, and somebody who hauls and has not walked off.
    fn cage_pulled(&mut self, i: usize) {
        if self.floor.things[i].kind == ThingKind::Cage { return; }
        let all = &self.floor.things;
        let pans = all.iter().filter(|t| t.kind == ThingKind::Scale && !t.gone && t.state > 0 && self.pull_ends(t.id) == Some(i)).map(|t| t.state).max().unwrap_or(0);
        let mut v = all[i].v;
        if v > 0 {
            let held = |reach: f32| all.iter().any(|t| t.kind == ThingKind::Line && self.anybody(|p| (t.x - p.x).hypotenuse(t.y - p.y) < reach) && self.pull_ends(t.id) == Some(i));
            // Cut, there is nothing to hold them, and nothing that could run back slowly.
            v = if v == HAULED && held(HAULS_FROM) { HAULED } else if held(f32::MAX) && all[i].t > 0. { RUNS_BACK } else { 0 };
        }
        let t = &mut self.floor.things[i];
        (t.state, t.v) = (pans, v);
    }
    /// Bars go up while there is enough on their pan, and come down after, but never on anybody, nor in front of anybody who
    /// is in there.
    fn cage_moves(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y, of) = (t.x, t.y, stuff(t));
        if t.gone {
            if t.state != TOLD { self.floor.things[i].state = TOLD; self.emit(Ev::BarsGive, x, y, of as usize as f32); }
            return;
        }
        let goal = if t.state >= ENOUGH || t.v == HAULED || t.on && self.cage_under(t) { 1. } else { t.state as f32 * STIRS };
        let up = t.t + (goal - t.t).clamp(-if t.v == RUNS_BACK { SLIPS } else { DROPS } * DT, if t.state < ENOUGH && t.v == HAULED { HAULS } else { RISES } * DT);
        let (on, k) = (up > CLEARS, self.floor.idx(x, y));
        let was = t.on;
        self.floor.things[i].t = up;
        // `on`: out of the way.
        if on == (self.floor.flags[k] & SOLID != 0) {
            if on { self.floor.flags[k] &= !SOLID; } else { self.floor.flags[k] |= SOLID; }
            self.sim.dirty = true;
        }
        (self.floor.things[i].on, self.floor.things[i].solid) = (on, !on);
        if on && !was && self.floor.things[i].kind == ThingKind::Cage { self.cellar_prize(i); }
        if on != was { self.emit(if on { Ev::GrateLift } else { Ev::GrateDrop }, x, y, 0.); self.noise(x, y, HEARD, false); }
    }
    fn cage_under(&self, t: &Thing) -> bool {
        let in_it = |x: f32, y: f32, r: f32| { let (out, off) = from(t, x, y); out < 0.5 + r && out > -1.6 && off.abs() < 0.5 + r };
        self.anybody(|p| in_it(p.x, p.y, crate::tuning::PLAYER_R)) || self.mobs.iter().any(|m| !m.gone && m.mode != Mode::Dead && in_it(m.x, m.y, 0.4))
    }
    /// By hand, from inside.
    pub(crate) fn cage_heave(&mut self, i: usize) {
        self.floor.things[i].t = 1.;
        self.say("They were only made to be heavy from the other side.");
        self.cage_moves(i);
    }

    /// What lies about bars does to them what the bank says it does: it eats them, it melts them, or it cools them too fast.
    fn cage_weathers(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let (x, y, of, f) = (t.x, t.y, stuff(t), made(t));
        let (tx, ty, w, secs) = (x.floor() as i32, y.floor() as i32, of.row().warmth, EVERY as f32 * DT);
        let warm = self.prop(i).is_some_and(|p| p.body.warm > 0);
        let eats = Stuff::ALL.into_iter().find(|s| meet(*s, of) == Some((Meet::Eat, true)) && self.pools.on(tx, ty, |o| o == *s) > LEAST);
        // The share of it that goes: as far as it would have warmed, of all the way from as cold as it came.
        let melts = w.melts.map_or(0., |(at, _)| { let to = if self.hot(x, y) { HEARTH } else { self.about(x, y) }; if to > AIR + 1. { (to - at) * w.takes * secs / (at - w.comes) } else { 0. } });
        // It takes warmth from what it stands in; `props` sees to the rest once there is a body to warm.
        let heats = w.takes > 0. && w.melts.is_none() && self.fierce(x, y).is_some();
        if !warm && !heats && eats.is_none() && melts <= 0. { return; }
        let mut p = self.unprop(i);
        if warm && (self.doused_at(x, y) || self.pools.on(tx, ty, douses) > LEAST) { self.quench(&mut p.body, x, y, 0.6); }
        if eats.is_some() || melts > 0. {
            let mut pose = std::mem::take(&mut self.sim.pose);
            stand(&self.floor.things[i], p.sunk, &mut pose);
            let (slots, within) = (&plan(f).slots, self.within(x, y));
            let (n, from) = (slots.len(), self.rng().int(0, slots.len() as i32 - 1) as usize);
            let many = if melts > 0. { (melts * n as f32).ceil() as usize } else { GNAWS };
            let height = |k: usize| pose[slots[k].part as usize].put(slots[k].at).2;
            let mut goes: Vec<usize> = (0..n).map(|k| (from + k * 7919) % n).filter(|&k| p.body.skin[k].held && p.body.skin[k].stuff == of && (melts > 0. || height(k) < GNAWS_TO)).take(many).collect();
            if let Some(s) = eats.filter(|_| melts <= 0.) { goes.truncate(self.acid_bites(x, y, s, goes.len())); }
            for (k, &j) in goes.iter().enumerate() {
                let (s, at) = (p.body.drop(&slots[j], j), pose[slots[j].part as usize].put(slots[j].at));
                if melts > 0. || k % 3 > 0 { continue; }
                let (gx, gy) = self.home(at.0, at.1, at.2, within);
                self.free(s.loose(gx, gy, at.2.larger(GRAIN * 0.5), (0., 0., 0.), false));
            }
            if melts > 0. { if let Some((_, into)) = w.melts { self.pour(into, x, y, goes.len() as f32 / n as f32 * MELTWATER); } self.came(of, Stuff::Ember, x, y); }
            else if let Some(s) = eats { self.came(s, of, x, y); }
            self.come_down(f, &mut p.body, &pose, within);
            self.sim.pose = pose;
        }
        self.props.push(p);
        if self.prop_fell(i) { self.smash(i); }
    }

    // ------------------------------------------------------------ the pan
    /// Every pan in a room that pulls at nothing gets a chain to the nearest bars there, for whoever in the lab has put one of them down.
    pub(crate) fn pans_chained(&mut self, room: usize) {
        let of = |w: &World, k: ThingKind| -> Vec<usize> { w.floor.things.iter().filter(|t| t.kind == k && !t.gone && t.room == room).map(|t| t.id).collect() };
        for p in of(self, ThingKind::Scale) {
            if self.floor.things[p].n > 0 { continue; }
            let t = &self.floor.things;
            let mut bars = of(self, ThingKind::Bars);
            bars.sort_by(|a, b| { let far = |i: usize| (t[i].x - t[p].x).hypotenuse(t[i].y - t[p].y); far(*a).against(&far(*b)) });
            for b in bars { if self.chain_to(p, b) { break; } }
        }
    }
    /// What lies and stands on a tile, in grains of stone (`Stuff::weighs`). It is asked what it is made of, not what it is.
    pub fn weight_on(&self, tx: i32, ty: i32) -> f32 {
        let on = |x: f32, y: f32| (x.floor() as i32, y.floor() as i32) == (tx, ty);
        let me = self.everybody().filter(|(_, p)| on(p.x, p.y)).fold(0., |n, (_, p)| traveller(n, p));
        me + self.mobs.iter().filter(|m| !m.gone && m.mode != Mode::Dead && m.h < 0.3 && on(m.x, m.y)).map(|m| weighs(m.figure(), &m.body)).sum::<f32>() + self.weight_lying(tx, ty, 0., false)
    }
    pub(crate) fn walking_weight(&self) -> f32 { traveller(0., &self.player) }

    /// The player with nothing on, and what they are made of.
    pub(crate) fn own_weight(&self) -> f32 { YOU + self.player.limbs.weighs() }
    /// Whether they are so heavy by themselves that what is made to give under a foot gives as far as it goes.
    pub fn treads_down(&self) -> bool { self.own_weight() >= LIFTS }
    /// The same without anybody who is alive. Any one thing counts from so much on, and so does what is in the pools; `still`
    /// leaves out what flows and what is about to get up again: grains that some creature wants back, and a body that is still all of them.
    pub fn weight_lying(&self, tx: i32, ty: i32, from: f32, still: bool) -> f32 {
        let pools = self.pooled(tx, ty, |s| !still || s.row().warmth.melts.is_some());
        self.lying(tx, ty, from, still) + if pools >= from { pools } else { 0. }
    }
    /// What the pools on a tile weigh, of the stuffs that `is` says.
    pub(crate) fn pooled(&self, tx: i32, ty: i32, is: impl Fn(Stuff) -> bool) -> f32 {
        let at = |k: i32| (k as f32 + 0.5) / CELLS as f32;
        (0..CELLS * CELLS).filter_map(|k| self.pools.at(tx as f32 + at(k % CELLS), ty as f32 + at(k / CELLS))).filter(|(s, _)| is(*s)).map(|(s, deep)| s.weighs() * deep * CELL).sum()
    }
    /// The same of what is not in the pools.
    pub(crate) fn lying(&self, tx: i32, ty: i32, from: f32, still: bool) -> f32 {
        let on = |x: f32, y: f32| (x.floor() as i32, y.floor() as i32) == (tx, ty);
        let dead = self.mobs.iter().filter(|m| !m.gone && m.mode == Mode::Dead && m.h < 0.3 && on(m.x, m.y)).map(|m| weighs(m.figure(), &m.body));
        let lost = self.lost.iter().filter(|l| l.rests && (!still || l.limp.is_none()) && !l.shard.as_ref().is_some_and(|s| s.moored > 0 || s.tie.is_some())).filter_map(|l| {
            // Whoever lies there lies across more than one tile, and each bears what is over it.
            if l.limp.is_some() && !l.body.skin.is_empty() {
                let (wide, high) = plan(l.figure).size;
                let near = |at: f32, tile: i32| (at - tile as f32 - 0.5).abs() < wide + high + 0.5;
                return (near(l.at.0, tx) && near(l.at.1, ty)).then(|| weight_over(l.figure, &l.body, &l.parts, on));
            }
            on(l.at.0, l.at.1).then(|| weighs(l.figure, &l.body))
        });
        // What is part of the floor or hangs over it does not lie there.
        let things = self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && t.kind != ThingKind::Bars && !is_hung(t.kind) && !in_floor(t.kind) && t.kind != ThingKind::Slab && on(t.x, t.y)).map(|(i, t)| match (stance(t), t.kind) {
            (Some((f, _)), _) => self.prop(i).map_or_else(|| whole(f), |q| weighs(f, &q.body)),
            (None, ThingKind::Rubble) => whole(Figure::Rubble0.look(t.v as usize % 4)) * HEAP,
            (None, ThingKind::Bones) => whole(Figure::Bones0.look(t.v as usize % 4)),
            // What lies about loose, unless it is on its way, or only just down and still counted among the pieces.
            (None, _) if !self.goes(i) => crate::lying::figure(t, &self.lore.tint).map_or(0., whole),
            _ => 0.,
        });
        let one: f32 = dead.chain(lost).chain(things).filter(|w| *w >= from).sum();
        one + self.grains.iter().filter(|g| g.h < 0.3 && on(g.x, g.y) && (!still || g.mind == Mind::Lie && g.worth <= 0. && !g.iron)).map(|g| g.stuff.weighs()).sum::<f32>()
    }
    fn cage_weigh(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if t.gone { return; }
        let (x, y, was, told) = (t.x, t.y, t.state, t.on);
        let w = self.weight_on(x.floor() as i32, y.floor() as i32);
        // It does not dither: what lifted them may lose a little before they come down.
        if !self.party.alone() { let who = self.party_least(|p| (self.floor.idx(p.x, p.y) == self.floor.idx(x, y)).then(|| if p.vz == 0. { -p.limbs.weighs() } else { f32::MAX })); self.sit(who); }
        let t = &self.floor.things[i];
        let under = self.floor.idx(self.player.x, self.player.y) == self.floor.idx(x, y);
        let jams = under && self.player.vz == 0. && self.treads_down() && t.v != JAMMED;
        if jams { self.floor.things[i].v = JAMMED; self.emit(Ev::TrapJams, x, y, Figure::Spikes as usize as f32); }
        let now = if self.floor.things[i].v == JAMMED || w >= LIFTS || was == ENOUGH && w >= LIFTS * KEEPS { ENOUGH } else if w < FEELS { 0 } else if w < LIFTS * 0.5 { 1 } else { 2 };
        let bars = self.pull_ends(i);
        if now != was {
            self.floor.things[i].state = now;
            self.events.push(Event { kind: Ev::PanMoves, x, y, n: (now > was) as u8 as f32, cells: (w / LIFTS * 100.) as u64, ..Default::default() });
            self.noise(x, y, HEARD * 0.5, false);
        }
        if jams { self.floor.things[i].on = true; if bars.is_some() { self.say("It goes down under you further than it was made to, and stays down. The bars are up for good."); } return; }
        if told || self.floor.idx(self.player.x, self.player.y) != self.floor.idx(x, y) { return; }
        self.floor.things[i].on = true;
        if bars.is_some() { self.say(if now == ENOUGH { "The floor sinks under you, a chain runs, and the bars go up." } else { "The floor sinks a little under you, and the bars stir. It wants more than you weigh." }); }
    }
}
