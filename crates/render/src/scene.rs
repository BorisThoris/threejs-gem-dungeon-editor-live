//! Turns the world into instances: which picture, where, how visible, and which lights burn. Reads, never decides.

use crate::company::Company;
use crate::fx::{Fx, LIT, Mark, ground, mark};
use crate::camera::{Camera, V3, dot};
use crate::level::Level;
use crate::pools::Pools;
use crate::flame::{Flames, Source};
use crate::glide::{Glide, What, dive};
use gem_core::burning;
use crate::cast::{Casts, FAR, Near};
use crate::beside::Beside;
use crate::sky::Day;
use crate::lit::{Lamp, Lit};
use bytemuck::{Pod, Zeroable};
use crate::gpu::Gpu;
use crate::grains::{Grains, Pose, still};
use gem_core::map::{Door, DoorKind, Floor, Goods, DOOR_H, MobKind, OPAQUE, Puzzle, Thing, ThingKind, is_hung};
use gem_core::nav::clear;
use gem_core::places::Which;
use gem_core::props::{askew, stance, stand};
use gem_core::doors::{DoorPose, figure, hang_at, placement};
use gem_core::{DrawnMob, Light, LightKind, Mob, Mode, Relic, Weapon, World, tuning::{*, growth::CAP_SWELLS, building::{DOOR_FOLDS, ROOF_WARNS}}};
use gem_core::ether::Body;
use gem_core::lying;
use gem_core::shards::rubble::Patch;
use gem_core::shine::{Rest, Shine, share, strength};
use gem_core::tuning::wet::BARREL_HOLDS;
use gem_matter::{Act, Figure, Part, V, light, yaw};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[path = "courtyard.rs"]
mod courtyard;

#[cfg(test)]
#[path = "scene_door_tests.rs"]
mod door_tests;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub struct Glow { pub at: [f32; 4], pub color: [f32; 4], /// Where on the picture it can fall.
    pub cover: [f32; 4], /// Out to where it is worked out: `beside`.
    pub ends: f32, /// How many times as strong it is just now as it is on the whole: a flame wavers.
    pub gain: f32 }

pub(crate) mod laid_weapon;
mod shaft_flight;
pub(crate) use shaft_flight::ReadyShaft;

const MAX_LIGHTS: usize = 48;

/// The viewer needs room for a shaft to pass the eye without covering the view.
fn shaft_is_clear(eye: V, tail: V, length: V) -> bool {
    const CLEARANCE: f32 = 0.48;
    let from = eye - tail;
    let along = (from.dot(length) / length.dot(length)).clamp(0., 1.);
    (from - length * along).len() > CLEARANCE
}

/// Whether a leaf that is so far open stands still there: shut, open, or folded back into the wall.
fn rests(open: f32) -> bool { [0., 1., DOOR_FOLDS].contains(&open) }
/// What the picture is taken of this frame.
pub struct Shot<'a> { pub(crate) struck: &'a crate::shaken::Struck, pub(crate) ready_shaft: Option<ReadyShaft>, pub(crate) placing: Option<u32>, pub pack: Option<usize>, pub(crate) pack_motion: &'a crate::pack_motion::PackMotion, pub floor: &'a Floor, pub world: Option<&'a World>, pub(crate) events: &'a [gem_core::Event], pub level: &'a Level, pub cam: &'a Camera, pub pools: &'a Pools, pub glide: &'a Glide, pub day: Option<&'a Day>, pub time: f32, pub dt: f32, pub alpha: f32, /// No light flickers or flashes; and nothing that only stirs stirs.
    pub even: bool, pub still: bool, /// Where the lamp hangs when the hand is still in another place.
    pub lamp: Option<(V3, f32)>, pub(crate) socket_lit: bool, pub(crate) departing: bool }
impl Shot<'_> {
    fn door_pose(&self, i: usize) -> DoorPose {
        let d = &self.floor.doors[i];
        let (x, y) = d.center();
        let down = d.grate_until > self.world.map_or(self.time, |w| w.time);
        // The recorded parts were fitted against the stopped leaf and grate.
        if let Some(w) = self.world.filter(|w| w.draws_solved_flight_room(self.alpha)) {
            return DoorPose { open: d.open, ground: w.floor.ground_at(x, y), grate: down as u8 as f32 };
        }
        DoorPose {
            open: self.world.map_or(d.open, |w| self.glide.door(w, i)).clamp(0., DOOR_FOLDS),
            ground: self.level.ground_at(x, y),
            grate: self.glide.grate(i, down).clamp(0., 1.),
        }
    }

    fn fit_mob(&self, world: &World, m: &Mob, drawn: DrawnMob, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        if let Some(parts) = self.struck.of(m.id, gem_matter::plan(m.figure()).parts) { out.clone_from(parts); return; }
        m.stand_drawn(world, drawn, &|i| self.door_pose(i), out, spare);
    }

    fn fit_mob_shield(&self, world: &World, m: &Mob, drawn: DrawnMob, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        m.stand_shield_drawn(world, drawn, &|i| self.door_pose(i), out, spare);
    }

    /// How far flames get in this frame.
    fn flames(&self) -> f32 { if self.still { self.dt * 0.25 } else { self.dt } }
}

fn leaf_pose(f: &Floor, d: &Door, ground: f32, open: f32) -> Pose {
    let (at, face) = placement(f, d, open);
    let figure = figure(f, d);
    let pose = Pose { cut: ground + DOOR_H, ..still(figure, [at.0, at.1, ground + at.2], face) };
    if figure == Figure::DoorFlesh && open > 0. { Pose { act: Act::Open, t: open, ..pose } } else { pose }
}

fn grate_pose(d: &Door, ground: f32, drop: f32) -> Pose {
    let (x, y) = d.center();
    let z = ground + DOOR_H * (1. - drop);
    let at = if d.across { [x - 0.2, y, z] } else { [x, y - 0.2, z] };
    Pose { cut: ground + DOOR_H, ..still(Figure::Grate, at, if d.across { 0. } else { FRAC_PI_2 }) }
}

#[derive(Default)]
pub struct Scene {
    writing: crate::lime::Writing,
    pub glows: Vec<Glow>, pub marks: Vec<Mark>,
    /// x, y, radius, height of bodies that throw shadows.
    pub movers: [[f32; 4]; 8], /// The height each begins at and how dark its shadow is, by twos.
    pub under: [[f32; 4]; 4], casts: Casts, near: Near, lit: Lit, beside: Beside, flames: Flames, /// Whole furniture that glows.
    glowing: Vec<(u64, Shine, V3)>, parts: Vec<Part>, shaft_flight: [Option<shaft_flight::Flight>; gem_core::party::PARTY_MAX],
    /// Light on the player's hands, in the camera's axes: the strongest by direction, and the rest.
    pub hand_dir: [[f32; 4]; 2], pub hand_color: [[f32; 4]; 2],
    /// How clearly each vein can be made out, easing as the lamp goes up and down.
    keys: Vec<u64>, /// Seconds since each room was last in sight, and how often that was asked.
    unseen: Vec<f32>, asked: usize, /// Doors between the eye and each room.
    deep: Vec<u8>, /// What burning left of a barrel (false) or a crate (true).
    offers: (Option<Which>, usize, usize, [Option<Relic>; 3], Option<Weapon>),
    lights: Vec<Light>, bed: Vec<V>, gives: Vec<f32>,
    /// How many lights what is small and shines by night may have: `Step::small`.
    pub small: usize,
    pub(crate) nights: crate::flies::Night, company: Company,
    /// Grains that are nowhere in the world: the way that something would take if it were thrown now.
    pub shown: Vec<gem_core::ether::Grain>,
}

/// Bodies are told apart by number; these keep furniture and lost weapons clear of the creatures'.
const PROPS: u32 = 1 << 30;
pub(crate) const LOST: u32 = 1 << 29;
pub(crate) const LEAVES: u32 = 1 << 28;
const SHIELDS: u32 = 1 << 27;
/// And flames that are not drawn clear of those on things: the rules' lights, and heaps that burn.
const UNSEEN: u64 = 1 << 40;
/// How far a rune that is lit lights the stones round it, how brightly, and how high over it that stands: among torches it has to be plain
/// across the room which of them it is.
const RUNE_FAR: f32 = 3.6;
const RUNE: f32 = 46.;
const RUNE_UP: f32 = 0.9;
/// And of a floor that burns, by its tile.
const FLOOR: u64 = 1 << 31;
/// How restless a flame is behind glass, beside one in still air.
const STILL: f32 = 0.25;
/// How wide a tongue is that stands in the middle of a floor that burns, how much there is of one at its very rim, and how many tiles
/// may have as many grains as they like, if they are no further than that.
const TILE_WIDE: f32 = 0.29;
const RIM: f32 = 0.18;
const TILES_FINE: f32 = 6.;
const TILE_NEAR: f32 = 3.;
const LOOSE: u64 = 1 << 41;

/// Light on the hand that holds it, before the lamp's own strength.
const IN_HAND: f32 = 0.085;

impl Scene {
    pub fn forget(&mut self) { self.writing = Default::default(); self.unseen.clear(); self.casts.forget(); self.near.forget(); self.lit.forget(); self.beside.forget(); self.flames.forget(); self.nights = Default::default(); self.company.forget(); self.shaft_flight.fill(None); }
    fn shade(&mut self, x: f32, y: f32, h: f32, r: f32, a: f32) { self.marks.push(ground(1, x, y, h + 0.02, r, [r, r, 0., 0.], [0, 0, 0], 0., a)); }

    pub fn build(&mut self, s: &Shot, _gpu: &Gpu, fx: &mut Fx, m: &mut Grains) {
        self.glows.clear(); self.marks.clear();
        (self.movers, self.under) = ([[0.; 4]; 8], [[0.; 4]; 4]);
        self.near.begin();
        self.fires(s);
        self.floor_fires(s, m);
        self.glowing.clear();
        if let Some(w) = s.world {
            let seat = w.seated();
            // The player throws a shadow like anybody else, just not from the lamp in their own hand.
            let g = s.level.ground_at(s.cam.eye[0], s.cam.eye[1]);
            (self.movers[0], self.under[0]) = ([s.cam.eye[0], s.cam.eye[1], 0.25, g + 1.6], [g - 1., 1., 0., 0.]);
            for (k, p) in w.everybody() {
                let ready = if k == seat { s.ready_shaft.filter(|shaft| shaft.seat == seat) }
                    else { self.company.ready_shafts[k] };
                let bridge = &mut self.shaft_flight[k];
                if let Some(ready) = ready
                    && let Some(e) = s.events.iter().rev().find(|e| {
                        let weapon = if ready.figure == Figure::CrossbowBolt { Weapon::Crossbow } else { Weapon::Bow };
                        e.shaft_release() == Some((k, weapon))
                    })
                {
                    let start = V(e.x, e.y, p.z + e.h);
                    *bridge = p.arms.shot.last().and_then(|shaft| shaft_flight::Flight::start(ready, start, shaft, s.time));
                }
                *bridge = bridge.and_then(|flight|
                    p.arms.shot.last().and_then(|shaft| flight.follow(k, shaft, s.time)));
                if let Some((x, y, face)) = w.planted_by(p) {
                    let ground = s.level.ground_at(x, y);
                    m.put(still(Figure::WStaff, [x, y, ground], face + FRAC_PI_2));
                    if let Some(head) = crate::hands::staff_head(p) { m.put(still(head, [x, y, ground + gem_matter::hands::STAFF_GRIP], face + FRAC_PI_2)); }
                }
                for (i, a) in p.arms.shot.iter().enumerate() {
                    let turn = gem_matter::aim(a.v, V(0., 0., 1.));
                    let f = a.figure();
                    let length = gem_matter::hands::shaft_length(f);
                    let tip = a.at + a.v * ((s.alpha - 1.) * DT);
                    let eye = V(s.cam.eye[0], s.cam.eye[1], s.cam.eye[2]);
                    let ready = bridge.filter(|_| i + 1 == p.arms.shot.len());
                    let clear = |pose: &Part| shaft_is_clear(eye, pose.at, pose.turn.2 * length);
                    let bridge = ready.and_then(|flight| flight.pose(tip, turn)).filter(clear);
                    let pose = bridge.unwrap_or(Part { at: tip - turn.2 * length, turn });
                    let tail = pose.at;
                    if k == seat && bridge.is_some() && ready.is_some_and(|flight| flight.leaving_hand(tip)) {
                        m.leaving_hand(f, pose);
                    } else if clear(&pose) {
                        m.world_shaft(f, pose);
                    } else { continue; }
                    if f == Figure::LineArrow && k == w.seated() {
                        let hand = |i: usize| s.cam.eye[i] + s.cam.fwd[i] * 0.55 + s.cam.right[i] * 0.17 - s.cam.up[i] * 0.19;
                        let from = V(hand(0), hand(1), hand(2));
                        let n = ((tail - from).len() / 0.025).ceil().clamp(1., 640.) as usize;
                        for i in 0..n {
                            let t = i as f32 / n as f32;
                            let at = from.lerp(tail, t) - V(0., 0., 0.56 * t * (1. - t));
                            m.live.push(crate::grains::dot(at, 0.027, 0, [188, 157, 110], 0, V(0., 0., 1.), 0, 0));
                        }
                    }
                }
            }
            let eye = V(s.cam.eye[0], s.cam.eye[1], s.cam.eye[2]);
            for flight in w.flying_shafts() {
                let shot = &flight.shot;
                let figure = shot.figure();
                let turn = gem_matter::aim(shot.v, V(0., 0., 1.));
                let along = turn.2 * gem_matter::hands::shaft_length(figure);
                let tail = flight.before.lerp(shot.at, s.alpha) - along;
                if shaft_is_clear(eye, tail, along) { m.world_shaft(figure, Part { at: tail, turn }); }
            }
            self.creatures(s, w, fx, m);
            self.others(s, w, m);
            self.broken(s, w, m);
            self.prints(s, w);
            m.free(&w.grains, s.alpha, s.cam.eye, s.cam.fwd, |x, y| s.level.ground_at(x, y));
            m.shown(&self.shown, s.cam.eye, s.cam.fwd, |x, y| s.level.ground_at(x, y));
        }
        m.free(&s.level.heaps.bits, s.alpha, s.cam.eye, s.cam.fwd, |x, y| s.level.ground_at(x, y));
        self.furniture(s, m);
        self.standing(s, m);
        self.doors(s, m);
        if let Some(w) = s.world { for d in w.darts() { let (x, y, face) = d.stands(s.alpha); m.put(still(d.figure(), [x, y, s.level.ground_at(x, y) + gem_core::tuning::traps::DART_H], face)); } }
        self.burning(s, fx);
        self.courtyard(s, m);
        if let Some(w) = s.world {
            self.night(s, w, m);
            self.lanterns(s, w);
            self.shining(s, w);
        }
        self.beside.trim(s.floor, s.day, s.world.map_or(0., |w| w.sky.soaked), s.cam, &mut self.glows, s.dt);
        if let Some(w) = s.world {
            self.casts.pick(&self.near.seen, &self.glows, s.cam.eye, s.dt, &mut self.movers, &mut self.under);
            self.warnings(s, w, m);
            crate::falling::draw(w, s.cam.eye, s.cam.fwd, (s.alpha - 1.) * gem_core::tuning::DT, s.still, &mut m.live);
        }
    }

    /// The others who go down, and what they stand on is darker for it.
    fn others(&mut self, s: &Shot, w: &World, out: &mut Grains) {
        self.company.begin();
        for (k, p) in w.everybody() {
            let (x, y, height) = w.drawn_delver_at(k, s.alpha);
            let g = height.unwrap_or_else(|| if s.floor.tall || p.moves_vertically() { p.pz + (p.z - p.pz) * s.alpha } else { s.level.ground_at(x, y) });
            self.company.draw(k as u32, w, s, (x, y, g), &mut self.near, out);
        }
        for k in 0..self.company.feet.len() { let (x, y, g) = self.company.feet[k]; self.shade(x, y, g, 0.45, 0.6); }
        for fire in &self.company.held_torches {
            let [x, y, _] = fire.at;
            let fuel = burning::Fuel { of: gem_matter::Stuff::Tallow, much: 0.8, wide: 0.06, on: Some(Figure::Torch) };
            self.flames.burn(&Source { key: fire.key, fuel, air: w.air_for(x, y), at: fire.at, bed: &[V::default()], draught: drawn(s, x, y),
                restless: if s.even { 0. } else { sways(s, x, y) }, fine: 0.7, row: 0, gives: &[] }, s.flames());
            self.flames.draw(fire.key, s.cam.eye, 0.7, &mut out.live);
        }
    }
    /// Their lanterns light a room as one's own does, from where they hang in their hands; and so do their blades, when they burn.
    fn lanterns(&mut self, s: &Shot, w: &World) {
        for k in 0..self.company.flames.len() {
            let (at, sees) = self.company.flames[k];
            let wide = burning::wide(LightKind::Lamp);
            let waver = if s.even { 1. } else { self.unseen(s, UNSEEN - 2 - k as u64 * 2, at, wide, STILL).0 };
            let c = w.light_color(&Light { x: at[0], y: at[1], h: at[2], radius: sees, kind: LightKind::Lamp }).map(|c| c * waver);
            self.wavering(s, at, sees * 1.5, c, wide, waver);
            self.near_hands(s, at, sees * 1.5, c);
        }
        for k in 0..self.company.torches.len() {
            let at = self.company.torches[k];
            let w = if s.even { 1. } else { self.unseen(s, UNSEEN - 3 - k as u64 * 2, at, 0.06, 1.).0 };
            self.wavering(s, at, 6.5, [4.2 * w, 1.7 * w, 0.45 * w], 0.12, w);
        }
    }

    fn creatures(&mut self, s: &Shot, w: &World, fx: &mut Fx, out: &mut Grains) {
        w.shown();
        for m in &w.mobs {
            // Hidden entirely while it is waiting somewhere else.
            if m.gone && w.icehouse_held(m.id) && s.cam.sees([m.x, m.y, 1.], 1.6) { out.body(m.id, m.figure(), &m.body, s.level.ground_at(m.x, m.y), 0., 0., |parts, _| m.icehouse_stands(parts)); }
            if m.gone || m.mode == Mode::Away && matches!(m.kind, MobKind::Harrier | MobKind::Cutpurse) { continue; }
            let drawn = w.drawn_mob_at(m, s.alpha);
            let V(x, y, at) = drawn.at;
            let g = if w.floor.tall { at + s.level.drifted(&w.floor, x, y) } else { s.level.ground_at(x, y) } - w.mire.mob(m);
            let far = (x - s.cam.eye[0]).hypot(y - s.cam.eye[1]);
            if m.kind == MobKind::Sentry && far < 26. {
                let hot = m.mode != Mode::Idle;
                let (rgb, gain) = if hot { ([255, 74, 34], 0.9) } else { ([255, 190, 84], 0.45) };
                let v = s.glide.at(What::Beam, m.id, m.v);
                let mid = [x + v.cos() * SENTRY_RANGE * 0.5, y + v.sin() * SENTRY_RANGE * 0.5, g + 1.7];
                if s.cam.sees(mid, SENTRY_RANGE * 0.56) { self.marks.push(mark(3, mid, [SENTRY_RANGE * 0.56; 2], [v, SENTRY_HALF, SENTRY_RANGE, 0.], rgb, gain, 1., 0)); }
            }
            self.creature(w, m, drawn, g, s, fx, far, out);
        }
    }

    /// Furniture that has been hit, and what was struck out of somebody's hand: bodies like any other, that nobody is in.
    fn broken(&mut self, s: &Shot, w: &World, out: &mut Grains) {
        for p in &w.props {
            let t = &w.floor.things[p.thing];
            let footing = (t.kind == ThingKind::Ore && w.floor.is_country()).then(|| foot(t, s.floor, s.level));
            let h = footing.unwrap_or(0.) + 0.6;
            let Some((f, _)) = stance(t).filter(|_| !t.gone && s.cam.sees([t.x, t.y, h], if gem_core::elder::is_elder(t.kind) { 11. } else if gem_core::green::is_tree(t.kind) { 8.5 } else { 1.6 })) else { continue };
            let (id, g) = (PROPS | p.thing as u32, footing.unwrap_or_else(|| foot(t, s.floor, s.level)));
            out.load = Some(w.roof_on(p.thing));
            out.body(id, f, &p.body, g, 0., 0., |parts, _| { stand(t, p.sunk, parts); self.near.note(id, f, &p.body, parts, g, false); });
            if t.kind == ThingKind::Lamppost {
                if !t.on { out.snuff(); }
                // The lamp's spill, if any, is already drawn from the simulation's glass light.
                if let Some(n) = self.near.seen.last_mut().filter(|n| n.id == id) { n.is.shine = Default::default(); }
            }
            if gem_core::elder::is_elder(t.kind) { out.wakes(self.nights.awake(p.thing)); }
            // One that has been struck is as green as those nobody has touched.
            out.leafs(w.leaves.of(p.thing));
            out.load = None;
            // It shines by what is in it.
            if let (Some(n), Some(_)) = (self.near.seen.last_mut().filter(|n| n.id == id), p.holds) { let (l, k) = (&mut n.is.shine, (p.left / BARREL_HOLDS).min(1.)); l.glow *= k; l.rgb = l.rgb.map(|c| c * k); }
        }
        // A star on its way down, as hot as it will lie there.
        if let (Some((x, y, h, t)), Some(b)) = (s.glide.star(w), w.star_body()) {
            let turn = gem_matter::yaw(t * 9.);
            // No piece has the number 0.
            out.body(LOST, Figure::Fallen, b, s.level.ground_at(x, y), 0., 0., |parts, _| {
                gem_matter::pose(Figure::Fallen, Act::Idle, 0., parts);
                for q in parts.iter_mut() { *q = Part { at: gem_matter::V(x, y, h) + turn.go(q.at), turn: turn.then(q.turn) }; }
            });
        }
        // Nobody has touched these, and what is on them may have shifted all the same.
        if out.looks_at_load() { for (i, t) in w.floor.things.iter().enumerate().filter(|(i, t)| bears_roof(w, *i, t) && s.cam.sees([t.x, t.y, 0.6], 1.6)) {
            let Some((f, _)) = stance(t) else { continue };
            out.load = Some(w.roof_on(i));
            out.body(PROPS | i as u32, f, &Body::whole(f), foot(t, s.floor, s.level), 0., 0., |parts, _| { stand(t, 0., parts); });
            out.load = None;
        } }
        // Half out of the ice.
        for z in w.secrets.frozen.iter().filter(|z| s.cam.sees([z.at.0, z.at.1, 0.2], 1.)) {
            let Some(what) = put_by(s, z.what) else { continue };
            out.put(still(what, [z.at.0, z.at.1, s.level.ground_at(z.at.0, z.at.1) - 0.1], z.at.0 + z.at.1));
        }
        // What is inside one, for whoever looks in through the hole.
        for k in w.secrets.stowed.iter().filter(|k| w.prop(k.thing).is_some()) {
            let t = &w.floor.things[k.thing];
            if t.gone || !s.cam.sees([t.x, t.y, 0.6], 1.6) { continue; }
            let Some(what) = put_by(s, k.what) else { continue };
            let h = match t.kind { ThingKind::Statue => 0.62, ThingKind::Pillar => 0.9, _ => 0.16 };
            out.put(still(what, [t.x, t.y, foot(t, s.floor, s.level) + h], t.id as f32));
        }
        // And in one that is open, whatever lies on top.
        for c in &w.hoard {
            let t = &w.floor.things[c.thing];
            if t.gone || !t.on || !s.cam.sees([t.x, t.y, 0.6], 1.6) { continue; }
            if let Some(f) = c.holds.iter().find_map(|h| put_by(s, *h)) { out.put(still(f, [t.x, t.y, foot(t, s.floor, s.level) + 0.12], t.face + std::f32::consts::PI)); }
        }
        for l in &w.building.leaves {
            let d = &w.floor.doors[l.door];
            let (x, y) = d.center();
            let DoorPose { ground: g, open, .. } = s.door_pose(l.door);
            if s.cam.sees([x, y, 1.3], 2.4) {
                out.body(LEAVES | l.door as u32, figure(&w.floor, d), &l.body, g, 0., 0., |parts, _| { hang_at(&w.floor, d, open, parts); });
                out.trim(g + DOOR_H);
            }
        }
        crate::roots::draw(s, w, &self.unseen, out);
        for l in &w.lost {
            if s.placing == Some(l.id) || self.company.placed.contains(&l.id) { continue; }
            let (id, g) = (LOST | l.id, s.level.ground_at(l.at.0, l.at.1));
            let far = (l.at.0 - s.cam.eye[0]).hypot(l.at.1 - s.cam.eye[1]);
            let close = far < FAR;
            let seen = s.cam.sees([l.at.0, l.at.1, l.at.2 + g], if gem_matter::green::coarse(l.figure) > 1. { 2.6 } else { 1.2 });
            let shade = l.at.2 > 0. && l.shard.as_ref().is_some_and(|p| {
                let reach = p.far() + 1.;
                far < s.cam.reach() + reach && (far < 3. + reach || s.cam.sees([l.at.0, l.at.1, g], reach))
            });
            if !close && !seen && !shade { continue; }
            match s.struck.falls(w, l) { Some(parts) => self.parts.clone_from(parts), None => w.lost_parts(l, s.alpha, &mut self.parts) }
            if shade && let Some(p) = l.patch(&self.parts) { self.under_piece(s, &p, g); }
            if !close && !seen { continue; }
            crate::hands::slim_arrow(l.figure, &mut self.parts);
            // A sword in the air throws a shadow and one that lies does not; a pillar throws one either way. `cast` goes by how high it stands.
            if close { self.near.note(id, l.figure, &l.body, &self.parts, g, true); }
            if seen {
                let snow = w.snow_loose(l.id);
                if snow > 0. || (!out.loose_shaft(l.figure, &l.body, &self.parts, g)
                    && !out.loose_weapon(l.figure, &l.body, &self.parts, g, 1.))
                {
                    out.body(id, l.figure, &l.body, g, 0., 0., |parts, _| parts.clone_from(&self.parts));
                    out.bears(snow);
                    if gem_matter::tree::is(l.figure) { out.leafs(w.leaf_by(l.figure, l.at.0, l.at.1)); }
                }
                if let Some(fitting) = l.attachment()
                    && let Some(grip) = gem_core::takes::floor_grip(l.figure, &self.parts, g)
                {
                    out.world_fitting(fitting, grip.at, grip.turn);
                }
            }
            if l.goods().is_some() { self.glints(s, l.figure, l.at, l.shard.as_ref().map_or(gem_matter::R::ID, |q| q.turn), g); }
        }
    }

    /// The dark under a piece, the fainter and wider the higher it is. The shadows from the lights are in `cast`.
    fn under_piece(&mut self, s: &Shot, p: &Patch, g: f32) {
        let far = (p.x - s.cam.eye[0]).hypot(p.y - s.cam.eye[1]);
        // It shows round the edge of what lies on it, about a hand wide whatever the size.
        let floor = s.level.ground_at(p.x, p.y);
        let height = (p.low + g - floor).max(0.);
        let (near, rim) = (1. - height / 1.8, 0.2 + height * 0.25);
        if near <= 0. || far > s.cam.reach() { return; }
        let (long, wide) = (p.long + rim, p.wide + rim);
        if far < 3. || s.cam.sees([p.x, p.y, floor], long) { self.marks.push(ground(12, p.x, p.y, floor + 0.02, long.max(wide), [p.face, long, wide, 0.], [0, 0, 0], 0., 0.8 * near)); }
    }

    fn creature(&mut self, w: &World, m: &Mob, drawn: DrawnMob, g: f32, s: &Shot, fx: &mut Fx, far: f32, out: &mut Grains) {
        use MobKind::*;
        // The heaps and the mire under it are known here. The fitted pose brings its own height over them.
        let (V(x, y, _), at) = (drawn.at, g);
        // Its footprint.
        let r = match m.kind {
            Warden | Keeper => 0.6, Bonehand | Husk => 0.4, Cutpurse => 0.34, Harrier => 0.6, Golem => 0.7, Clockwork => 0.45, Slime => 0.65, Gob => 0.36,
            Smith | Lamplighter | Watcher | Outfitter => 0.4,
            Cinder | Prism | Mimic => 0.5, Briar => 0.6,
            Reaper => 0.5, Crown => 1., Sentry => 0.36, Rat | Toad | Louse | Stoat => 0.24, Olm => 0.4, Chiton => 0.32, Moth | Wisp => 0.18, Bats => 0.14,
            k => gem_core::kept::kept(k).map_or(0.45, |b| b.wide),
        };
        // There is nobody in a Reaper's cloak.
        let (close, casts) = (far < FAR, m.kind != Reaper);
        // The articulated pose supplies the body height, including the contact response.
        let h = s.glide.at(What::Height, m.id, m.h);
        if !s.cam.sees([x, y, g + h + 1.3], 2.6) && far > 3. {
            // Its shadow and its light can be in the picture when it is not.
            if close { s.fit_mob(w, m, drawn, &mut self.parts, &mut out.spare); self.near.note(m.id, m.figure(), &m.body, &self.parts, at, casts); }
            return;
        }
        let dead = m.mode == Mode::Dead;
        let flash = if s.time < m.hurt_until { 0.7 } else { 0. };
        // A blow about to land glimmers, so it can be read in the dark.
        let warn = if m.mode == Mode::Windup && m.kind != Sentry { 0.16 * (0.5 + 0.5 * (m.t * 30.).sin()) } else { 0. };
        if m.kind == Sentry {
            out.put(Pose { glow: if m.mode == Mode::Idle { 0. } else { 0.1 }, ..still(Figure::Sentry, [x, y, g], s.glide.at(What::Beam, m.id, m.v)) });
            if close { s.fit_mob(w, m, drawn, &mut self.parts, &mut out.spare); self.near.note(m.id, m.figure(), &m.body, &self.parts, at, casts); }
        } else if m.body.skin.is_empty() || m.body.left > 0 {
            if let Some(w) = s.world { out.wet = if m.body.damped() { 0. } else { w.tread.wet(m.id) }; }
            out.sick = m.body.ill;
            out.body(m.id, m.figure(), &m.body, at, flash, warn, |parts, spare| { s.fit_mob(w, m, drawn, parts, spare); if close { self.near.note(m.id, m.figure(), &m.body, parts, at, casts); } }); }
        if let Some(l) = &m.shield { out.body(SHIELDS | m.id, Figure::Shield, &l.body, at, 0., 0., |parts, spare| { s.fit_mob_shield(w, m, drawn, parts, spare); }); }
        let up = (1. - h * 0.2).max(0.3) * if m.body.skin.is_empty() { 1. } else { (m.body.left as f32 / m.body.skin.len() as f32).sqrt() };
        if up > 0.05 { self.shade(x, y, g, r * up * 1.2, 0.6 * up); }
        if dead { return; }
        if m.kind == Warden { fx.embers(x, y, g + 1.9, 5. * share(m.figure(), &m.body), s.dt); }
        if let Some(k) = m.molten().filter(|k| *k > 0.1) { fx.embers(x, y, g + h + 1.3, 3. * k, s.dt); }
        if let Some(k) = dive(m) {
            let k = s.glide.at(What::Dive, m.id, k);
            self.marks.push(ground(9, m.tx, m.ty, g + 0.03, 1.1, [1.1 - 0.5 * k, 0.05, 1., 0.], [255, 80, 50], 1.3, 0.4 + 0.5 * k));
        }
    }

    /// Where wet feet have been.
    fn prints(&mut self, s: &Shot, w: &World) {
        for p in &w.tread.prints {
            let (g, shows) = (s.level.ground_at(p.x, p.y), p.shows(w.time));
            // Soot is black off a sole as it is in the air.
            let r = p.stuff.row();
            let Some(rgb) = r.flow.map(|f| f.rgb).or(r.airs.map(|a| a.rgb)).filter(|_| shows > 0.04 && s.cam.sees([p.x, p.y, g], 0.4)) else { continue };
            // What can be seen through only darkens the stone.
            let clear = p.stuff.row().gloss > 13;
            self.marks.push(mark(10, [p.x, p.y, g + 0.02], [p.long * 0.62; 2], [p.face, p.long, p.sole[0] as f32, p.sole[1] as f32], if clear { [10, 12, 14] } else { rgb }, 1., if clear { 0.5 } else { 0.85 } * shows, LIT));
        }
    }
    /// Light out of whatever is there: bodies and loose grains that are hot, burn or glow.
    fn shining(&mut self, s: &Shot, w: &World) {
        let shown: Vec<[u8; 3]> = s.pools.lights.iter().map(|l| l.2).collect();
        let mut lit = std::mem::take(&mut self.lit);
        lit.frame(w, &self.near.seen, &self.glowing, &shown, s.cam.eye, s.dt, |x, y| s.level.ground_at(x, y), |at, r| s.cam.sees(at, r));
        for (l, k) in lit.now() {
            let Lamp { at, r, color, fire } = l;
            // As much of it as is flame moves as a flame does.
            let waver = if s.even || fire < 0.05 { 1. } else { 1. + fire * (self.unseen(s, LOOSE | at[1] as u64 * s.floor.w as u64 + at[0] as u64, at, 0.2, 1.).0 - 1.) };
            let c = color.map(|c| c * k * waver);
            self.wavering(s, at, r, c, 0.15, waver);
            self.near_hands(s, at, r, c);
        }
        self.lit = lit;
        // Where the sun is drawn together it is brighter than day.
        // A light so near to what it falls on is dimmed, or lamps would burn holes in walls: so the spot itself is drawn too.
        for b in &w.gathered.beams {
            let (x, y, z) = (b.to.0, b.to.1, b.to.2);
            self.glow(s, [x, y, z + 0.22], 1.1, [11. * b.much, 9.6 * b.much, 6. * b.much], 0.2);
            if b.down { self.marks.push(ground(9, x, y, z + 0.03, 0.24, [0.09, 0.13, 1., 0.], [255, 244, 206], 2.6, (0.35 + b.much).min(1.))); }
            self.marks.push(mark(6, [x, y, z + 0.08], [0.45, 0.45], [0.45, 0.45, 0., 0.], [255, 226, 160], 1.8, b.much.min(1.), 0));
        }
        if let Some((x, y, h, _)) = s.glide.star(w) { self.glow(s, [x, y, h + s.level.ground_at(x, y)], 14., [3., 2.2, 1.4], 0.6); }
        let k = w.player.blade_heat(w.time);
        if k > 0.1 && w.player.blade_lit_until <= w.time { self.on_hands([0.2, 0.7, 0.4], [0.3 * k, 0.08 * k, 0.02 * k]); }
    }

    /// What the shop is offering. Asked again only when something was bought or the floor changed.
    fn offers(&mut self, w: &World) {
        let key = (Some(w.floor.which()), w.player.relics.len(), w.player.weapons.len());
        if (self.offers.0, self.offers.1, self.offers.2) == key { return; }
        let mut relics = [None; 3];
        let mut weapon = None;
        for t in &w.floor.things {
            if let Goods::Relic(n) = t.goods { if (n as usize) < 3 { relics[n as usize] = w.relic_on(t); } }
            if t.goods == Goods::Weapon { weapon = w.weapon_on(t); }
        }
        self.offers = (key.0, key.1, key.2, relics, weapon);
    }

    /// Everything that stands still, room by room. Each room is put together again only when something in it has changed.
    fn standing(&mut self, s: &Shot, out: &mut Grains) {
        let f = s.floor;
        let veins = s.world.is_some_and(|w| w.sees_veins());
        // One key for each room, of all that could make it look different.
        self.keys.clear();
        self.keys.resize(f.rooms.len(), 0xcbf2_9ce4_8422_2325);
        let mix = |k: &mut u64, v: u64| *k = (*k ^ v).wrapping_mul(0x100_0000_01b3);
        for t in &f.things {
            mix(&mut self.keys[t.room], t.gone as u64 | (t.on as u64) << 1 | (t.state.min(3) as u64) << 2 | (t.n as u64 & 255) << 4 | ((veins && t.kind == ThingKind::Vein) as u64) << 12 | (t.id as u64) << 16);
            // A board on a deck stands where the simulation puts it, even after the span is relaid.
            if t.kind == ThingKind::Boards && !t.gone && let Some(k) = f.deck_over(f.idx(t.x, t.y)) {
                let d = f.decks[k];
                mix(&mut self.keys[t.room], (d.tile as u64) << 40 | (d.stuff as u64) << 32 | f.deck_faces(k).1.to_bits() as u64);
            }
        }
        // Both halves of a plate stand with the room. Only its pressure or the sign being shown changes them.
        if let Some(m) = s.world.and_then(|w| w.memory.as_ref()).filter(|m| m.show >= 0)
            && let Some(key) = self.keys.get_mut(m.room as usize) { mix(key, 0x100 + m.show as u64); }
        // Parts of machines move a little at a time, and are seen to.
        for t in f.things.iter().filter(|t| matches!(t.kind, ThingKind::Wallbow | ThingKind::Sinker | ThingKind::Lever | ThingKind::Sluice | ThingKind::Chime)) { mix(&mut self.keys[t.room], (t.t.clamp(0., 1.) * 40.) as u64 | (t.v as u64) << 8 | (t.id as u64) << 16); }
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Cart) { mix(&mut self.keys[t.room], (gem_core::carts::turned(t) * 4000.) as u64 | (t.id as u64) << 16); }
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Grate) { mix(&mut self.keys[t.room], (gem_core::grates::foot(t) * 4000.) as u64 | (t.id as u64) << 16); }
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Pendulum) { mix(&mut self.keys[t.room], (gem_core::pendulums::share(t) * 4000.) as u64 | (t.id as u64) << 16); }
        // A leaf's year goes on slowly, and is looked at again now and then.
        if let Some(w) = s.world { for (i, leaf) in w.leaves.all() { if let Some(t) = f.things.get(i) { mix(&mut self.keys[t.room], gem_core::season::leaf_step(leaf) as u64); } } }
        if let Some(w) = s.world { for p in &w.props { mix(&mut self.keys[f.things[p.thing].room], 91 + p.thing as u64); } }
        // The lens draws some of them by themselves.
        let load = out.looks_at_load();
        if load { for k in &mut self.keys { mix(k, 113); } out.bear(f.things.iter().filter_map(stance).map(|s| s.0)); }
        self.look_about(s);
        let (ex, ey) = (s.cam.eye[0], s.cam.eye[1]);
        let unseen = &self.unseen;
        for (i, r) in f.rooms.iter().enumerate() {
            let mid = [r.x as f32 + r.w as f32 * 0.5, r.y as f32 + r.h as f32 * 0.5, 1.4];
            let round = (r.w as f32).hypot(r.h as f32) * 0.5;
            if (mid[0] - ex).hypot(mid[1] - ey) - round > s.cam.reach() { continue; }
            out.room(i, self.keys[i], unseen[i] < 0.6, |to| {
                for (_, t) in f.things.iter().enumerate().filter(|(k, t)| t.room == i && s.world.is_none_or(|w| w.prop(*k).is_none() && !(load && bears_roof(w, *k, t)))) { dress(t, f, s.level, veins, plate_lit(s.world, t), s.world.map_or(1., |w| w.leaves.of(t.id)), to); }
            });
        }
        // A doorway shows from both its sides, so it stands by itself.
        for (i, d) in f.doors.iter().enumerate().filter(|(_, d)| !matches!(d.kind, DoorKind::Crack | DoorKind::Arch)) {
            let (x, y) = d.center();
            if (x - ex).hypot(y - ey) > s.cam.reach() { continue; }
            let own = s.world.is_some_and(|w| w.building.leaves.iter().any(|l| l.door == i));
            let DoorPose { ground: g, open, grate: drop } = s.door_pose(i);
            let key = 1 | (own as u64) << 5 | (d.broken as u64) << 6 | ((open == 0.) as u64) << 1 | ((open == 1.) as u64) << 2 | (d.barred as u64) << 3 | ((drop >= 1.) as u64) << 4 | ((open == DOOR_FOLDS) as u64) << 7 | (i as u64) << 8 | (g.to_bits() as u64) << 32;
            let face = if d.across { 0. } else { FRAC_PI_2 };
            let at = |k: f32| if d.across { [x + k, y, g] } else { [x, y + k, g] };
            out.room(f.rooms.len() + i, key, unseen[d.room] < 0.6 || unseen[d.other] < 0.6, |to| {
                to.push(still(Figure::Frame, at(0.5), face));
                to.push(still(Figure::Frame, at(-0.5), face + PI));
                if rests(open) && !d.broken && !own { to.push(leaf_pose(f, d, g, open)); }
                if d.barred { to.push(still(Figure::Bars, at(0.2), face)); }
                if drop >= 1. { to.push(grate_pose(d, g, 1.)); }
            });
        }
    }

    /// Which rooms could be seen from here: through doors that are not shut, three deep, and with a clear line into them.
    fn look_about(&mut self, s: &Shot) {
        let f = s.floor;
        let (ex, ey) = (s.cam.eye[0], s.cam.eye[1]);
        self.unseen.resize(f.rooms.len(), 9.);
        self.deep.clear();
        self.deep.resize(f.rooms.len(), 9);
        // In a passage the eye belongs to every room whose doorway it can be in.
        let here = f.room_of(ex, ey);
        // Under a sky one place is open to the next.
        if f.is_land() { self.unseen.fill(0.); return; }
        if here >= 0 { self.deep[here as usize] = 0; }
        for d in &f.doors {
            // Standing in a doorway, both sides are here; a shut door hides the other side, however near.
            let (x, y) = d.center();
            let near = (x - ex).hypot(y - ey) < 1.6 || here < 0 && clear(f, ex, ey, x, y, false);
            if near && (d.open > 0. || here < 0) { self.deep[d.room] = 0; self.deep[d.other] = 0; }
        }
        // A gap in a wall is seen through like a doorway, into its room and out to the doors that open beyond it.
        if !f.opened.is_empty() {
            for i in &f.opened { if let (r @ 0.., x, y) = (f.room_at[*i], (*i as i32 % f.w) as f32 + 0.5, (*i as i32 / f.w) as f32 + 0.5) && clear(f, ex, ey, x, y, false) { self.deep[r as usize] = 0; } }
            for d in f.doors.iter().filter(|d| d.open > 0.) { let (x, y) = d.center(); if clear(f, ex, ey, x, y, false) { (self.deep[d.room], self.deep[d.other]) = (0, 0); } }
        }
        for step in 0..3 { for d in f.doors.iter().filter(|d| d.open > 0.) {
            let (a, b) = (self.deep[d.room], self.deep[d.other]);
            if a.min(b) == step { (self.deep[d.room], self.deep[d.other]) = (a.min(step + 1), b.min(step + 1)); }
        } }
        self.asked = self.asked.wrapping_add(1);
        for (i, r) in f.rooms.iter().enumerate() {
            self.unseen[i] += s.dt;
            if self.deep[i] > 3 { self.unseen[i] = 9.; continue; }
            // A few looks into it each frame, at other places every time, and at its doorways. Once seen it stays a while.
            let k = self.asked * 5;
            let into = |j: usize| { let q = |m: usize| ((k + j) as f32 * [0.7549, 0.5698][m]).fract(); clear(f, ex, ey, r.x as f32 + q(0) * r.w as f32, r.y as f32 + q(1) * r.h as f32, false) };
            let door = |d: &Door| { let (x, y) = d.center(); [-0.8, 0.8].iter().any(|o| if d.across { clear(f, ex, ey, x + o, y, false) } else { clear(f, ex, ey, x, y + o, false) }) };
            if self.deep[i] == 0 || (0..5).any(into) || f.doors.iter().any(|d| (d.room == i || d.other == i) && door(d)) { self.unseen[i] = 0.; }
        }
    }

    /// What lies flat, what moves, and the shadows and gleams of all of it.
    fn furniture(&mut self, s: &Shot, out: &mut Grains) {
        use ThingKind::*;
        let f = s.floor;
        let eye = s.cam.eye;
        if let Some(w) = s.world { self.offers(w); }
        let veins = s.world.is_some_and(|w| w.sees_veins());
        if let Some((w, m)) = s.world.and_then(|w| w.wonder.as_ref().map(|m| (w, m))) {
            for (k, p) in m.lights.iter().enumerate().filter(|(_, p)| s.cam.sees([p.0, p.1, 4.], 2.4)) {
                let roof = f.ceil_at(p.0, p.1);
                out.put(Pose { dead: !w.wonder_shines(*p), ..still(Figure::Stars, [p.0, p.1, roof], k as f32 * 1.7) });
            }
        }
        let pockets = s.pack.zip(s.world).map(|(i, w)| (i, w, w.satchel_holds(i)));
        for (i, t) in f.things.iter().enumerate().filter(|(_, t)| !t.gone) {
            let far = (t.x - eye[0]).hypot(t.y - eye[1]);
            if far > s.cam.reach() || far > 3. && !s.cam.sees([t.x, t.y, 1.4], 2.) { continue; }
            let (x, y) = (t.x, t.y);
            let g = foot(t, s.floor, s.level);
            if t.kind == Wallbow {
                // One lies before the string, and the rest over it.
                let o = t.out();
                if let Some(f) = gem_core::casts::load(t) {
                    let d = gem_core::tuning::machines::HUNG + gem_core::tuning::traps::STAND_OFF;
                    out.put(still(f, [x + o.0 * d, y + o.1 * d, g + if f == Figure::Roundstone { gem_core::tuning::traps::RELEASE } else { gem_core::tuning::traps::DART_H }], t.face));
                } else { for k in 0..t.v { let d = if k == 0 { gem_matter::machines::BOLT_OUT } else { gem_matter::machines::BOLT_OUT - 0.03 }; out.put(still(Figure::DartBolt, [x + o.0 * d, y + o.1 * d, g + gem_matter::machines::BOLT_H + if k == 0 { 0. } else { 0.01 + 0.09 * k as f32 }], t.face)); } }
            }
            let r = match t.kind {
                Pillar => 0.62, Barrel => 0.52, Crate => 0.6, Urn => 0.42, Statue => 0.58, Table => 0.62, Lectern => 0.45, Charges => 0.25, Stand => 0.55, Plinth => 0.58, Nest => 0.6, Rattle => 0.2,
                Rubble => 0.4, Mushroom | Bomb => 0.3, Chest => 0.55, Forge => 0.75, Anvil | Tub | Cauldron => 0.55, Cask | Sac => 0.6, Sporecap => 0.35,
                Jar => 0.3, Lodestone => 0.5, Scuttle => 0.45,
                Brazier => 0.45, Font => 0.6, Shopkeeper => 0.5, Gem | Key | Drop => 0.22, Post | Lamppost => 0.3, Lamp => 0.45,
                Icefast => 0.62, Gland => 0.6, Lode => 0.5,
                Coffer => 0.55, Wonder | Bulge => 0.7, Oak | Pine | Birch => 0.5, Bush => 0.6, Satchel => 0.6, Stump => 0.4, Cabbage | Herbs => 0.24, Sunflower => 0.18, Beans => 0.5, Trellis => 0.3, Well => 0.62, _ => 0.,
            };
            if r > 0. { self.shade(x, y, g, r, 0.55); }
            // Whole ones have no body to ask.
            if far < 10. && t.kind != Lamppost && s.world.is_some_and(|w| w.prop(t.id).is_none()) {
                let of = if t.kind == Mushroom { Some(Figure::Mushroom0.look(t.v as usize % 4)) } else { stance(t).map(|f| f.0) };
                if let Some(of) = of { let l = Rest::whole(of).shines(); if l.glow > 0. { self.glowing.push(((PROPS | t.id as u32) as u64, l, [x, y, g + gem_matter::plan(of).size.1 * 0.7])); } }
            }
            match t.kind {
                // Pictures on the ground and on the walls.
                Stairs => out.put(still(Figure::StairArch, [x, y, g], t.face)),
                Writing => self.writing.show(f, s.world, i, g, eye, &mut out.live),
                // The cover and what remains after its fall use the same material as the floor.
                Slab => {}
                // The ether in the cut lights the room like a small lamp, in the colour of a glim's.
                Plate if plate_lit(s.world, t) => self.glow(s, [x, y, g + RUNE_UP], RUNE_FAR, light::shown(Figure::Glim).map(|c| c * RUNE), 0.1),
                // They go up into the wall over them, and that hides them.
                Bars | Cage if s.world.is_none_or(|w| w.prop(t.id).is_none()) => out.put(still(gem_core::cages::made(t), [x, y, g + gem_core::cages::lift(t)], t.face)),
                Banner => out.put(banner(s.world, t, g)),
                Shopkeeper => out.put(shopkeeper(s.world, t, g, s.alpha)),
                _ if self.flames.has(t.id as u64) => self.flames.draw(t.id as u64, s.cam.eye, 1., &mut out.live),
                Vein if veins => { let o = t.out(); self.glint(s, x + o.0 * 0.2, y + o.1 * 0.2, g + 1.25, t.id, 0.55, 6., [130, 235, 255], 1.); }
                // One that has been struck has a body, and is drawn with those.
                Spikes | Flag if t.state >= 2 && s.world.is_none_or(|w| w.prop(t.id).is_none()) => {
                    let rise = if t.kind == Flag { 1. } else { (t.t / 0.09).min(1.) };
                    out.put(Pose { act: Act::Open, t: rise, ..still(Figure::Spikes, [x, y, g], 0.) });
                }
                Stand => self.goods(s, t, g, far, out),
                Plinth if !t.on => for k in 0..t.n.clamp(0, 4) as usize {
                    let (at, turn) = lying::set_on(Figure::Plinth, Figure::Gem, k, t.n as usize, t.face);
                    self.lies(s, t, Figure::Gem, V(x, y, 0.) + at, turn, g, far, out);
                },
                Ward => {
                    out.put(Pose { t: s.time, ..still(Figure::Ward, [x, y, g], s.time * 0.5) });
                    self.marks.push(ground(9, x, y, g + 0.03, 1., [0.8 + 0.06 * (s.time * 2.).sin(), 0.03, 1., 0.], [130, 180, 255], 1.1, 0.7));
                }
                // It swings for as long as it is heard.
                Wonder if t.n == 0 => {
                    let gone = s.world.and_then(|w| w.wonder.as_ref()).map_or(99., |m| s.time - m.since);
                    let k = if (0. ..12.).contains(&gone) { (gone * 2.1).sin() * (-gone * 0.35).exp() } else { 0. };
                    out.put(Pose { act: Act::Open, t: 0.5 + 0.5 * k, ..still(Figure::Bell, [x, y, g], t.face) });
                }
                Bomb if t.on && gem_core::tossing::thrown_bomb(t) => {
                    if let Some((what, at, turn)) = s.world.and_then(|w| w.goods_lie(t.id)) {
                        self.lies(s, t, what, at, turn, g, far, out);
                    }
                }
                Bomb if t.on => {
                    // It blinks faster as the fuse runs down.
                    let blink = (t.t * (9. - t.t * 2.)).fract() < 0.3;
                    out.put(Pose { flash: if blink { 0.35 } else { 0. }, ..still(Figure::Bomb, [x, y, g], t.face) });
                    // What it will reach, and how long there is.
                    self.marks.push(ground(9, x, y, g + 0.03, BOMB_RADIUS, [BOMB_RADIUS, 0.035, 1., 0.], [255, 110, 50], 0.7, 0.55));
                    self.marks.push(ground(9, x, y, g + 0.03, 0.7, [0.55, 0.07, (t.t / BOMB_FUSE).clamp(0., 1.), 0.], [255, 190, 90], 2.2, 1.));
                }
                // Taut, and shaking a little.
                Sporecap if t.state == 1 && s.world.is_none_or(|w| w.prop(t.id).is_none()) => { let k = (t.t / CAP_SWELLS).min(1.); out.put(Pose { act: Act::Open, t: k, glow: 0.15 * k, ..still(Figure::Sporecap, [x + if s.even { 0. } else { (s.time * 60.).sin() * 0.012 * k }, y, g], askew(t)) }); }
                Gland | Rind if s.world.is_none_or(|w| w.prop(t.id).is_none()) => { let (act, k) = gem_core::gullet::pulse(t).unwrap_or((Act::Idle, 0.)); out.put(Pose { act, t: k, ..still(if t.kind == Gland { Figure::Gland } else { Figure::Rind }, [x, y, g], if t.kind == Gland { askew(t) } else { t.face }) }); }
                Drop | Charges if s.world.is_some_and(|w| w.overgrown(x, y)) => {}
                Keepsake => if let Some(d) = gem_core::Deed::from_index(t.n as usize) { out.put(Pose { size: gem_core::house::SMALL, ..still(gem_core::house::keepsake(d), [x, y, g + f.keepsake_lies(t)], t.face) }); },
                // It lies as it came to lie. On the move it is one of the lost.
                Gem | Key | Drop | Charges | Slip | Satchel => {
                    if s.pack_motion.covers(t.id) { continue; }
                    let Some((what, at, turn)) = s.world.and_then(|w| w.goods_lie(t.id)) else { continue };
                    // Looking into the satchel, lay each find face up in its own pocket. A tall flask
                    // must not hide the pocket behind it. Outside this view it stands as it was set down.
                    if t.kind == Drop && let Some((i, w, all)) = &pockets
                        && let Some(&(_, j)) = all.iter().find(|h| h.0 == t.id)
                        && let Some((x, y)) = w.satchel_spot(*i, j) {
                        let (at, turn) = s.pack_motion.pocket(t.id, V(x, y, gem_core::tuning::bags::BOTTOM + 0.09), f.things[*i].face, what);
                        out.body(0, what, &Body::default(), g, 0., 0., |parts, _| lying::posed(what, at, turn, parts));
                    } else {
                        self.lies(s, t, what, at, turn, g, far, out);
                        if let Some(arm) = s.world.and_then(|w| w.satchel_arm(t.id)) {
                            crate::pack_motion::mounted_arm(out, arm, at, turn, g);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// A thing at rest, on the floor or on what bears it, with the light it gives and the light it throws back.
    #[allow(clippy::too_many_arguments)]
    fn lies(&mut self, s: &Shot, t: &Thing, what: Figure, at: V, turn: gem_matter::R, g: f32, far: f32, out: &mut Grains) {
        out.body(0, what, &Body::default(), g, 0., 0., |parts, _| lying::posed(what, at, turn, parts));
        self.glints(s, what, at, turn, g);
        let l = Rest::whole(what).shines();
        if l.glow <= 0. || far >= 10. { return; }
        // Several on one plinth are one light.
        let key = (PROPS | t.id as u32) as u64;
        if let Some(o) = self.glowing.last_mut().filter(|o| o.0 == key) { return o.1.add(&l); }
        self.glowing.push((key, l, [at.0, at.1, at.2 + g + GLOWS_OVER]));
    }
    /// A loose thing throws back the light that falls on it, by the faces it has and what they are of.
    fn glints(&mut self, s: &Shot, f: Figure, at: V, turn: gem_matter::R, g: f32) {
        let faces = mirrors(f);
        let Some(w) = s.world else { return };
        let eye = V(s.cam.eye[0], s.cam.eye[1], s.cam.eye[2]);
        let mid = V(at.0, at.1, at.2 + g);
        let to = eye - mid;
        if faces.is_empty() || to.len() > GLINTS_FAR || !s.cam.sees([mid.0, mid.1, mid.2], 0.4) { return; }
        // From the lantern in the left hand, and from whatever else burns near.
        let r = s.cam.right;
        let hand = (eye - V(r[0], r[1], r[2]) * 0.3 - V(0., 0., 0.35), if w.player.lamp_up { w.player.sees } else { 0. });
        let mut best = (0f32, V::default());
        for (from, reach) in std::iter::once(hand).chain(w.lights.iter().filter(|o| o.kind != LightKind::Lamp).map(|o| (V(o.x, o.y, o.h + s.level.ground_at(o.x, o.y)), o.radius))) {
            let way = from - mid;
            if way.len() > reach || way.len() < 0.2 { continue; }
            let half = (way.norm() + to.norm()).norm();
            for (p, n) in faces {
                let k = ((turn.go(*n).dot(half) - GLINTS_FROM) / (1. - GLINTS_FROM)).min(1.) * (1. - way.len() / reach);
                if k > best.0 { best = (k, mid + turn.go(*p)); }
            }
        }
        if best.0 <= 0.02 { return; }
        let p = best.1 + to.norm() * 0.06;
        let size = 2. + 5. * best.0;
        self.marks.push(mark(7, [p.0, p.1, p.2], [(size + 2.) / 32.; 2], [size, 0., 0., 0.], [255, 255, 255], 2.4, best.0.sqrt(), 0));
    }

    /// A star that opens and closes now and then.
    fn glint(&mut self, s: &Shot, x: f32, y: f32, h: f32, id: usize, rate: f32, size: f32, rgb: [u8; 3], show: f32) {
        let k = (s.time * rate + id as f32 * 0.313).fract();
        if k < 0.22 { self.marks.push(mark(7, [x, y, h], [(size + 2.) / 32.; 2], [(k / 0.22 * PI).sin() * size, 0., 0., 0.], rgb, 2.8, show, 0)); }
    }

    fn goods(&mut self, s: &Shot, t: &Thing, g: f32, far: f32, out: &mut Grains) {
        let what = match t.goods {
            Goods::None => return,
            Goods::Relic(_) if t.on => return,
            Goods::Relic(n) => match self.offers.3.get(n as usize).copied().flatten() { Some(r) => Figure::RChit.look(r as usize), None => return },
            Goods::Bomb => Figure::Bomb, Goods::Oil => Figure::Oil,
            Goods::Weapon => match self.offers.4 { Some(w) => w.figure(), None => return },
        };
        let (at, turn) = lying::set_on(Figure::Stand, what, 0, 1, t.face);
        self.lies(s, t, what, V(t.x, t.y, 0.) + at, turn, g, far, out);
    }

    /// Doors on their way up or down. A door that rests stands with its room.
    fn doors(&mut self, s: &Shot, out: &mut Grains) {
        let f = s.floor;
        for (i, d) in f.doors.iter().enumerate() {
            let (x, y) = d.center();
            let (dx, dy) = (s.cam.eye[0] - x, s.cam.eye[1] - y);
            if dx.hypot(dy) > s.cam.reach() || dx.hypot(dy) > 3. && !s.cam.sees([x, y, 1.3], 2.4) { continue; }
            if d.kind != DoorKind::Crack {
                let DoorPose { ground: g, open, grate: drop } = s.door_pose(i);
                if !d.broken && !rests(open) && s.world.is_none_or(|w| w.building.leaves.iter().all(|l| l.door != i)) { out.put(leaf_pose(f, d, g, open)); }
                if drop > 0. && drop < 1. { out.put(grate_pose(d, g, drop)); }
            }
        }
    }

    /// Every fire near enough that stands on something goes on burning, in sight or not: its light is seen before it is.
    fn fires(&mut self, s: &Shot) {
        self.flames.begin();
        let eye = s.cam.eye;
        for t in s.floor.things.iter() {
            let Some(mut fuel) = burning::fuel(t) else { continue };
            let far = (t.x - eye[0]).hypot(t.y - eye[1]);
            if far > 26. { continue; }
            let at = [t.x, t.y, foot(t, s.floor, s.level)];
            let (bed, turn) = (fuel.on.map_or(&[][..], light::bed), yaw(t.face));
            // What has been struck out of the bed burns no more.
            if let Some(p) = s.world.and_then(|w| w.prop(t.id)).filter(|_| !bed.is_empty()) { fuel.much *= bed.iter().filter(|b| p.body.skin.get(b.0).is_some_and(|s| s.held)).count() as f32 / bed.len() as f32; }
            let mid = bed.iter().fold(V::default(), |a, b| a + b.1) * (1. / bed.len().max(1) as f32);
            self.bed.clear();
            self.bed.extend(bed.iter().map(|b| turn.go(b.1 - mid)));
            let mid = turn.go(mid);
            let at = [at[0] + mid.0, at[1] + mid.1, at[2] + if bed.is_empty() { 0.05 } else { mid.2 }];
            let fine = if far > 7. { 0.38 } else { 1. };
            self.flames.burn(&Source { key: t.id as u64, fuel, air: s.world.map_or(1., |w| w.air_for(t.x, t.y)), at, bed: &self.bed, draught: drawn(s, t.x, t.y), restless: if s.even { 0. } else { sways(s, t.x, t.y) }, fine, row: 0, gives: &[] }, s.flames());
        }
    }
    /// A floor that burns does so in tongues like anything else, of whatever lies on it: they stand where that is, and are lower and thinner
    /// towards the edge of it. What is further off has fewer and larger grains.
    fn floor_fires(&mut self, s: &Shot, out: &mut Grains) {
        let Some(w) = s.world else { return };
        let eye = s.cam.eye;
        let far = |f: &gem_core::Fire| (f.x as f32 + 0.5 - eye[0]).hypot(f.y as f32 + 0.5 - eye[1]);
        let near = |f: &&gem_core::Fire| far(f) < 20.;
        // As many as can be told apart from here, and all of them together no more than there may be.
        let told = |f: &gem_core::Fire| (TILE_NEAR / far(f).max(0.1)).min(1.);
        let share = (TILES_FINE / w.fires.iter().filter(near).map(|f| told(f).powi(2)).sum::<f32>().max(0.1)).min(1.);
        const N: i32 = gem_core::tuning::wet::CELLS;
        let k = 1. / N as f32;
        for f in w.fires.iter().filter(near) {
            let (fine, size) = (told(f).powi(2) * share, told(f).powf(-0.4));
            let (x, y) = (f.x as f32, f.y as f32);
            let lies = |i: i32, j: i32| w.pools.at(x + (i as f32 + 0.5) * k, y + (j as f32 + 0.5) * k).map(|p| p.0).filter(|p| light::flame(*p).is_some());
            let of = (0..N * N).find_map(|c| lies(c % N, c / N));
            let beside = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|d| w.fires.iter().any(|o| (o.x, o.y) == (f.x + d.0, f.y + d.1)));
            // Where nothing has run out, what burns is all over the tile.
            let burns = |i: i32, j: i32| (i >= 0 || beside[0]) && (i < N || beside[1]) && (j >= 0 || beside[2]) && (j < N || beside[3]) && (of.is_none() || lies(i, j).is_some());
            self.bed.clear();
            self.gives.clear();
            for (i, j) in (0..N * N).map(|c| (c % N, c / N)).filter(|c| burns(c.0, c.1)) {
                let round = [(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (-2, 0), (0, 2), (0, -2)].iter().filter(|d| burns(i + d.0, j + d.1)).count() as f32 / 8.;
                self.bed.push(V((i as f32 + 0.5) * k - 0.5, (j as f32 + 0.5) * k - 0.5, 0.));
                self.gives.push(RIM + (1. - RIM) * round.powf(1.5));
            }
            let (x, y) = (x + 0.5, y + 0.5);
            let key = FLOOR | (f.y * s.floor.w + f.x) as u64;
            let at = [x, y, s.level.ground_at(x, y) + 0.03];
            let fuel = burning::Fuel { of: of.unwrap_or(gem_matter::Stuff::Wood), much: f.heat.max(0.05), wide: TILE_WIDE, on: None };
            self.flames.burn(&Source { key, fuel, air: w.air_for(x, y), at, bed: &self.bed, draught: drawn(s, x, y), restless: if s.even { 0. } else { sways(s, x, y) }, fine, row: 0, gives: &self.gives }, s.flames());
            if s.cam.sees([x, y, at[2] + 0.5], 1.) { self.flames.draw(key, eye, size, &mut out.live); }
        }
    }
    /// The same for one whose flame is behind glass, or drawn by something else: how bright it is now, and where its middle is.
    fn unseen(&mut self, s: &Shot, key: u64, at: V3, wide: f32, restless: f32) -> (f32, (f32, f32)) {
        self.flames.burn(&Source { key, fuel: burning::Fuel { of: gem_matter::Stuff::Oil, much: 1., wide, on: None }, air: 1., at, bed: &[], draught: (0., 0.), restless, fine: 0.25, row: 0, gives: &[] }, s.flames());
        self.flames.light(key).unwrap_or((1., (0., 0.)))
    }

    fn burning(&mut self, s: &Shot, fx: &mut Fx) {
        if let Some(w) = s.world { for (x, y, k) in w.gathered_smokes() { fx.smoulders(x, y, s.level.ground_at(x, y) + 0.05, k, s.dt); } }
        let mut lights = std::mem::take(&mut self.lights);
        lights.clear();
        if let Some(w) = s.world {
            // What the others carry shines from their hands: see `lanterns`.
            lights.extend(w.lights.iter().enumerate().filter(|(i, l)| l.kind != LightKind::Lamp || w.lamp_of(*i).is_none_or(|k| k == w.seated())).map(|(_, l)| *l)); if let Some((at, radius)) = s.lamp { lights.push(Light { x: at[0], y: at[1], h: 0.9, radius, kind: LightKind::Lamp }); }
        } else {
            // Nobody is home: the fires on the title screen are the renderer's own, and so is the lamp going round.
            lights.push(Light { x: 0., y: 0., h: 0.9, radius: 8., kind: LightKind::Lamp });
            for t in s.floor.things.iter().filter(|t| !t.gone) {
                let (h, radius, kind) = match t.kind {
                    ThingKind::Torch => (1.5, 5.2, LightKind::Torch), ThingKind::Brazier if t.on => (0.9, 6.5, LightKind::Brazier),
                    ThingKind::Shopkeeper => (1.4, 6., LightKind::Shop), ThingKind::Font => (0.8, 3.6, LightKind::Font), _ => continue,
                };
                let o = if t.kind == ThingKind::Torch { t.out() } else { (0., 0.) };
                lights.push(Light { x: t.x + o.0 * 0.25, y: t.y + o.1 * 0.25, h, radius, kind });
            }
        }
        // The nearest lights matter most, should there ever be too many.
        let eye = s.cam.eye;
        lights.sort_unstable_by(|a, b| (a.x - eye[0]).hypot(a.y - eye[1]).total_cmp(&(b.x - eye[0]).hypot(b.y - eye[1])));
        (self.hand_dir, self.hand_color) = ([[0.; 4]; 2], [[0.; 4]; 2]);
        // A burning blade lights the room from the right hand.
        if let Some(w) = s.world.filter(|w| w.player.gear.blaze.lit != 0) {
            // As much as there is fire on it: it dies away as that burns off.
            let much = 0.45 + 0.55 * w.player.gear.blaze.lit.count_ones() as f32 / gem_core::blaze::LONG as f32;
            let (c, gain) = (s.cam, if s.even { 1. } else { self.unseen(s, UNSEEN - 1, eye, 0.06, 1.).0 });
            let k = much * gain;
            let at = [eye[0] + c.fwd[0] * 0.3 + c.right[0] * 0.3, eye[1] + c.fwd[1] * 0.3 + c.right[1] * 0.3, eye[2] - 0.2];
            let color = burning::flame_color(w.player.blade_film(), 0.35).map(|c| c * k * 0.88);
            let at = if clear(s.floor, eye[0], eye[1], at[0], at[1], false) { at } else { [eye[0], eye[1], at[2]] };
            self.wavering(s, at, 6.5, color, -0.12, gain);
            self.on_hands([0.2, 0.7, 0.4], color.map(|c| c * 0.16));
        }
        for l in &lights {
            // `sees` is how far the rules let the lamp find things; its light goes on fading for a while beyond that.
            let r = l.radius * if l.kind == LightKind::Lamp { 1.5 } else { 1.15 };
            let lamp = l.kind == LightKind::Lamp;
            let wide = burning::wide(l.kind);
            let held = s.world.and_then(|_| self.company.held_torches.iter().find(|f| f.is(l))).copied();
            let mut color = s.world.map_or_else(|| burning::color(l.kind, 1.), |w| w.light_color(l)).map(|c| c * strength(l));
            // It has the colour of what burns in it.
            if let Some(w) = s.world.filter(|_| lamp) { let (own, oil) = (w.lamp_wick().rgb, gem_matter::light::wick(gem_matter::Stuff::Oil).map_or([1.; 3], |o| o.rgb)); for i in 0..3 { color[i] *= own[i] / oil[i]; } }
            // Air that burns turns the flame blue, a breath of it a little.
            if let (true, Some(t)) = (lamp, s.world.map(|w| w.air_tells()).filter(|t| *t > 0.)) { let top = color[0]; for (c, to) in color.iter_mut().zip([0.42, 0.62, 1.]) { *c += (to * top - *c) * t * 0.75; } }
            // It wavers and wanders as its flame does, and the shadows with it. What shines without one is steady.
            let (gain, (ox, oy)) = if s.even { (1., (0., 0.)) }
            else if let Some(fire) = held { self.flames.light(fire.key).unwrap_or((1., (0., 0.))) }
            else if burning::flares(l.kind) {
                self.flames.near(l.x, l.y).unwrap_or_else(|| {
                    let key = UNSEEN | (l.kind as u64) << 24 | if matches!(l.kind, LightKind::Lamp | LightKind::Sentry | LightKind::Bomb) { 0 } else { l.y as u64 * s.floor.w as u64 + l.x as u64 };
                    self.unseen(s, key, [l.x, l.y, 0.], wide, if burning::shut(l.kind) { STILL } else { sways(s, l.x, l.y) })
                })
            } else { (1., (0., 0.)) };
            // The lamp is in the left hand, so its shadows fall to the right.
            let at = if lamp { self.lamp_at(s) } else { held.map_or_else(|| [l.x, l.y, l.h + s.level.ground_at(l.x, l.y)], |fire| fire.at) };
            let (mut at, color) = (at, color.map(|c| c * gain));
            if !lamp { at = [at[0] + ox, at[1] + oy, at[2]]; }
            let reach = r * (1. + (gain - 1.) * 0.06);
            self.wavering(s, at, reach, color, if lamp { -wide } else { wide }, gain);
            if lamp { self.on_hands([-0.62, 0.1, 0.55], color.map(|c| c * IN_HAND)); } else { self.near_hands(s, at, reach, color); }
            if (at[0] - eye[0]).hypot(at[1] - eye[1]) < 16. { match l.kind {
                LightKind::Brazier => fx.embers(at[0], at[1], at[2] + 0.15, 9., s.dt), LightKind::Torch if held.is_none() => fx.embers(at[0], at[1], at[2] + 0.3, 3.5, s.dt),
                LightKind::Boss => fx.embers(at[0], at[1], at[2], 14., s.dt), _ => {}
            } }
        }
        self.lights = lights;
        // What the beam is worth, and what it has to show itself in.
        const DUST: [f32; 6] = [1.1, 0.8, 1.2, 0.9, 1.5, 1.4];
        let beam = s.world.map_or(0.7, |w| if w.player.lamp_up && w.player.sees > 2.2 { w.player.raise.clamp(0., 1.) * (w.player.sees / 10.5).min(1.) } else { 0. });
        self.hand_color[0][3] = beam;
        self.hand_color[1][3] = DUST[s.level.biomes[s.floor.idx(eye[0], eye[1])] as usize % 6];
        // With the lamp down there is still the ember in it.
        if s.world.is_some_and(|w| w.player.sees <= 2.2) { let at = self.lamp_at(s); self.glow(s, at, 2.6, [0.22, 0.26, 0.36], 0.1); self.on_hands([-0.5, 0.3, 0.6], [0.05, 0.06, 0.085]); }
        // What glows on the floor lights the room from below.
        for (x, y, rgb, much) in &s.pools.lights {
            let k = 0.35 + 0.65 * much;
            let (at, c) = ([*x, *y, s.level.ground_at(*x, *y) + 0.22], rgb.map(|c| (c as f32 / 255.).powf(2.2) * 3.4 * k));
            self.glow(s, at, 2.2 + 2.6 * much, c, 0.3);
            self.near_hands(s, at, 2.2 + 2.6 * much, c);
        }
        for l in fx.flashes.iter().filter(|_| !s.even) {
            let k = (1. - l.age / l.life).powi(2);
            let (at, c) = ([l.x, l.y, l.h], l.rgb.map(|c| c * k));
            self.glow(s, at, l.r, c, 0.12);
            self.near_hands(s, at, l.r, c);
        }
    }

    fn lamp_at(&self, s: &Shot) -> V3 { if let Some(l) = s.lamp { return l.0; } let c = s.cam; let (x, y) = hangs(s.floor, c.eye, c.yaw); [x, y, c.eye[2] - 0.3] }

    pub(crate) fn glow(&mut self, s: &Shot, at: V3, r: f32, c: V3, size: f32) { self.wavering(s, at, r, c, size, 1.); }
    fn wavering(&mut self, s: &Shot, at: V3, r: f32, c: V3, size: f32, gain: f32) {
        if self.glows.len() >= MAX_LIGHTS { return; }
        if let Some(cover) = s.cam.cover(at, r) { self.glows.push(Glow { at: [at[0], at[1], at[2], r], color: [c[0], c[1], c[2], size], cover, ends: r * 2., gain }); }
    }

    /// Light on the hands, `dir` in the camera's axes with the last towards the viewer. The brightest keeps its own direction.
    fn on_hands(&mut self, dir: V3, c: V3) {
        let n = dot(dir, dir).sqrt().max(1e-4);
        let (dir, new) = ([dir[0] / n, dir[1] / n, dir[2] / n, 0.], [c[0], c[1], c[2], 0.]);
        let sum = |c: [f32; 4]| c[0] + c[1] + c[2];
        if sum(new) > sum(self.hand_color[0]) { self.spill(self.hand_dir[0], self.hand_color[0]); (self.hand_dir[0], self.hand_color[0]) = (dir, new); } else { self.spill(dir, new); }
    }
    fn spill(&mut self, dir: [f32; 4], c: [f32; 4]) {
        let (a, b) = (c[0] + c[1] + c[2], self.hand_color[1][0] + self.hand_color[1][1] + self.hand_color[1][2]);
        if a <= 0. { return; }
        for i in 0..3 { self.hand_dir[1][i] = (self.hand_dir[1][i] * b + dir[i] * a) / (a + b); self.hand_color[1][i] += c[i]; }
    }
    fn near_hands(&mut self, s: &Shot, at: V3, r: f32, c: V3) {
        let l = s.cam.local(at);
        let k = dot(l, l) / (r * r);
        if k >= 1. || s.world.is_none() || !clear(s.floor, s.cam.eye[0], s.cam.eye[1], at[0], at[1], true) { return; }
        let fade = (1. - k) * (1. - k) / (1. + 2.5 * k);
        // What burns ahead still catches the edges of what is held up to it.
        self.on_hands([l[0], l[1], (-l[2]).max(l[2].abs() * 0.25)], c.map(|c| c * fade * 0.25));
    }

    /// Things the player is owed a warning of.
    fn warnings(&mut self, s: &Shot, w: &World, out: &mut Grains) {
        let at = |x: f32, y: f32| s.level.ground_at(x, y);
        if let Some(b) = w.boss.as_ref().filter(|b| b.warning) {
            let to = b.crown.to;
            if b.crown.by == gem_core::minds::Move::Ram { let far = gem_core::tuning::crown::RAM_GOES + 1.; self.marks.push(ground(5, b.x, b.y, at(b.x, b.y) + 0.03, far, [to, 0.9, 0.9 + (far - 0.9) * (b.progress * 2.).min(1.), 1.1], [255, 40, 18], 1.4 + b.progress * 1.6, 1.)); }
            else {
            let p = if b.outer { [b.radius, 13., b.progress, 0.] } else { [0., b.radius, b.progress, 0.] };
            self.marks.push(ground(2, b.x, b.y, at(b.x, b.y) + 0.03, p[1], p, [255, 40, 18], 1.4 + b.progress * 1.6, 1.));
            }
        }
        // A roof about to come down: where, and how soon.
        for f in &w.building.falls {
            use gem_core::{support::Load, tuning::support::{BOARDS_IN, DROPS_IN, LAMP_R}};
            // One line round all of it, however many bays that is.
            if let Load::Bay(tile) = f.load {
                let k = 1. - ((f.at - s.time) / ROOF_WARNS).clamp(0., 1.);
                let wide = w.floor.w as usize;
                for (to, x, y, a) in [(tile + 1, 0.5, -0.5, TAU / 4.), (tile - 1, -0.5, -0.5, TAU / 4.), (tile + wide, -0.5, 0.5, 0.), (tile - wide, -0.5, -0.5, 0.)] {
                    if w.building.falls.iter().any(|q| q.load == Load::Bay(to)) { continue; }
                    self.marks.push(ground(5, f.x + x, f.y + y, at(f.x, f.y) + 0.03, 1.1, [a, 0., 1., 0.06], [255, 120, 30], 0.8 + k * 1.4, 0.9));
                }
                continue;
            }
            let (r, warns) = match f.load { Load::Roof | Load::Bay(_) => continue, Load::Hangs(_) => (LAMP_R, DROPS_IN), Load::Boards(_) => (0.7, BOARDS_IN) };
            let k = 1. - ((f.at - s.time) / warns).clamp(0., 1.);
            self.marks.push(ground(2, f.x, f.y, at(f.x, f.y) + 0.03, r, [0., r, k, 0.], [255, 120, 30], 1. + k * 1.4, 1.));
        }
        let Some(a) = &w.arena else { return };
        let g = at(a.x, a.y);
        let wake = 1. - ((a.from - s.time) / ARENA_WINDUP).clamp(0., 1.);
        let last = (a.until - s.time).clamp(0., 1.);
        self.marks.push(ground(9, a.x, a.y, g + 0.04, a.outer + 0.2, [a.outer, 0.05, 1., 0.], [255, 96, 40], 0.8, 0.6 * wake * last));
        for k in 0..a.arms {
            let angle = a.angle + k as f32 * TAU / a.arms as f32;
            if s.time < a.from { self.marks.push(ground(5, a.x, a.y, g + 0.04, a.outer, [angle, a.inner, a.inner + (a.outer - a.inner) * wake, 0.42], [255, 80, 36], 0.9, 0.9)); continue; }
            self.marks.push(ground(4, a.x, a.y, g + 0.04, a.outer, [angle, 0.5, a.outer, a.inner], [255, 96, 40], 0.7, 0.5 * last));
            // Out of the Crown it is fire, and that is the swarm's: see `ether`.
            if w.boss.is_some() { continue; }
            let n = (a.outer - a.inner).ceil() as usize;
            for j in 0..n {
                let r = a.inner + 0.5 + j as f32 * (a.outer - a.inner - 0.5) / n as f32;
                let (x, y) = (a.x + angle.cos() * r, a.y + angle.sin() * r);
                out.put(still(Figure::ArenaArm, [x, y, at(x, y) - 1.5 * (1. - last)], angle));
                self.shade(x, y, at(x, y), 0.4, 0.4);
            }
        }
    }
}



/// Where the ground is for a thing: in front of it, if it hangs.
fn foot(t: &Thing, floor: &Floor, level: &Level) -> f32 {
    if t.kind == ThingKind::Boards { return floor.foot_of(t); }
    if is_hung(t.kind) { let o = t.out(); level.ground_at(t.x + o.0 * 0.5, t.y + o.1 * 0.5) } else { level.ground_at(t.x, t.y) } }


/// How far over a loose thing its light stands, in tiles: in the middle of it, it would only light the floor beneath. How far
/// off a glint is seen, and from how near to the mirror's way it begins.
const GLOWS_OVER: f32 = 0.14;
const GLINTS_FAR: f32 = 9.;
const GLINTS_FROM: f32 = 0.985;
/// What shines at least so much, by its row in the bank, has faces that throw light back.
const MIRRORS: u8 = 11;
/// The faces of a figure that throw light back: where each is from its middle, and which way it looks.
fn mirrors(f: Figure) -> &'static [(V, V)] {
    use std::sync::OnceLock;
    static ALL: [OnceLock<Vec<(V, V)>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let (p, mut parts) = (gem_matter::plan(f), vec![]);
        gem_matter::pose(f, Act::Idle, 0., &mut parts);
        let mid = lying::middle(f);
        let mut faces = Vec::<(V, V, f32)>::new();
        for q in p.slots.iter().filter(|q| !q.core && q.stuff.row().gloss >= MIRRORS) {
            let at = &parts[q.part as usize];
            let (n, r) = (at.face(q.normal), at.put(q.at) - mid);
            match faces.iter_mut().find(|o| o.1.dot(n) > 0.97) { Some(o) => { o.0 = o.0 + r; o.2 += 1.; } None => faces.push((r, n, 1.)) }
        }
        // An edge or a corner is no face.
        let all: f32 = faces.iter().map(|o| o.2).sum();
        faces.into_iter().filter(|o| o.2 > all * 0.03).map(|o| (o.0 * (1. / o.2), o.1)).collect()
    })
}

/// What something that was put away looks like.
fn put_by(s: &Shot, what: gem_core::secrets::What) -> Option<Figure> {
    use gem_core::secrets::What;
    Some(match what { What::Gem => Figure::Gem, What::Key => Figure::Key, What::Item(n) => item(s, n as usize), What::Charges(_) => Figure::Charges, What::Slip(_) | What::Word => Figure::Scroll, What::Bones => return None })
}
/// Where the lamp hangs: ahead and to the left of the eye, and drawn back as a hand would be from a wall or a shut door. `clear` says
/// whether light gets to a tile and not whether there is room in it.
pub(crate) fn hangs(f: &Floor, [x, y, z]: V3, yaw: f32) -> (f32, f32) {
    // Nor in the side of a shaft that he falls down.
    let free = |p: &(f32, f32)| { let i = f.idx(p.0, p.1); f.flags[i] & OPAQUE == 0 && f.ground[i] < z && f.ceil[i] > z - 0.3 };
    // A door that came down on him: the nearest side of it.
    if !free(&(x, y)) {
        return (1..=40).map(|k| (((k + 7) / 8) as f32 * 0.12, k as f32 * TAU / 8.)).map(|(r, a)| (x + a.cos() * r, y + a.sin() * r)).find(free).unwrap_or((x, y));
    }
    let (s, c) = yaw.sin_cos();
    let at = |k: f32| (x + (c * 0.3 + s * 0.32) * k, y + (s * 0.3 - c * 0.32) * k);
    (1..=8).rev().map(|k| at(k as f32 / 8.)).find(|p| free(p) && clear(f, x, y, p.0, p.1, false)).unwrap_or((x, y))
}
/// The trader attends to the closest visitor they can see across the counter.
fn shopkeeper(world: Option<&World>, t: &Thing, ground: f32, alpha: f32) -> Pose {
    let mut pose = still(Figure::Shopkeeper, [t.x, t.y, ground], t.face);
    let Some(w) = world else { return pose };
    const ACROSS: f32 = 2. * USE_REACH;
    let (a, b) = t.out();
    let visitor = w.everybody().filter(|(_, p)| p.stands()).filter_map(|(k, _)| {
        let (x, y) = w.drawn_delver_xy(k, alpha);
        let (dx, dy) = (x - t.x, y - t.y);
        let forward = dx * a + dy * b;
        let distance = dx * dx + dy * dy;
        (forward > 0. && distance < ACROSS * ACROSS && clear(&w.floor, x, y, t.x, t.y, false))
            .then(|| (distance, (dy * a - dx * b).atan2(forward)))
    }).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((distance, turn)) = visitor {
        pose.t = 1. - distance.sqrt() / ACROSS;
        pose.face += turn.clamp(-0.65, 0.65) * pose.t;
    }
    pose
}

/// The gust travels with the sky. Under a roof the cloth follows the pull of a crack or leak;
/// in still air it shares the cached resting pose.
fn banner(world: Option<&World>, t: &Thing, ground: f32) -> Pose {
    let mut p = still(Figure::Banner, [t.x, t.y, ground], t.face);
    let Some(w) = world else { return p };
    let wind = w.wind_at(t.x, t.y);
    let (dx, dy) = if wind == (0., 0.) { w.draught(t.x, t.y) } else {
        p.t = w.sky.drift / PI;
        wind
    };
    // A crosswind tugs less than air blowing straight out from the wall.
    let (nx, ny) = t.out();
    let pull = dx * nx + dy * ny + (dy * nx - dx * ny) * 0.5;
    p.t += 0.25 * pull / (1. + pull.abs());
    p
}

/// Which way a flame is drawn: see `World::draught`.
fn drawn(s: &Shot, x: f32, y: f32) -> (f32, f32) { s.world.map_or((0., 0.), |w| w.draught(x, y)) }

/// And how much of its own accord: see `World::sways`.
fn sways(s: &Shot, x: f32, y: f32) -> f32 { s.world.map_or(1., |w| w.sways(x, y)) }

fn item(s: &Shot, n: usize) -> Figure { gem_core::lying::look(n, s.world.map_or(&[], |w| &w.lore.tint)) }

/// How a thing looks while it does nothing, or nothing yet.
/// Whole, and with a roof on it.
fn bears_roof(w: &World, i: usize, t: &Thing) -> bool { !t.gone && gem_core::map::holds_roof(t.kind) && w.prop(i).is_none() && w.roof_on(i) > 0. }
fn plate_lit(w: Option<&World>, t: &Thing) -> bool {
    t.puzzle == Puzzle::Memory && w.and_then(|w| w.memory.as_ref()).is_some_and(|m| m.room == t.room as i32 && m.show == t.n)
}

/// `leaf`: how far what grows there is through its year, see `Pose::leaf`.
fn dress(t: &Thing, floor: &Floor, level: &Level, veins: bool, lit: bool, leaf: f32, to: &mut Vec<Pose>) {
    use ThingKind::*;
    if t.kind == Boards && floor.deck_over(floor.idx(t.x, t.y)).is_some_and(|k| floor.decks[k].stuff != gem_matter::Stuff::Wood) { return; }
    let at = [t.x, t.y, foot(t, floor, level)];
    if t.gone { return; }
    let v = t.v as usize;
    let askew = askew(t);
    let open = |f: Figure, k: f32| Pose { act: Act::Open, t: k, ..still(f, at, t.face) };
    let p = match t.kind {
        Pillar => still(Figure::Pillar, at, t.face), Barrel => still(Figure::Barrel, at, askew), Crate => still(Figure::Crate, at, askew), Urn => still(Figure::Urn, at, askew),
        Statue => still(Figure::Statue, at, t.face), Table => still(Figure::Table, at, askew), Lectern => still(Figure::Lectern, at, t.face), Shelf => still(Figure::Shelf, at, t.face),
        Stand => still(Figure::Stand, at, t.face), Plinth => still(Figure::Plinth, at, t.face), Rattle => still(Figure::Rattle, at, askew),
        Web => still(Figure::Web, at, askew), Snare => still(Figure::Snare, at, askew),
        Bones => still(Figure::Bones0.look(v % 4), at, askew), Rubble => still(Figure::Rubble0.look(v % 4), at, askew), Mushroom => still(Figure::Mushroom0.look(v % 4), at, askew),
        Vein if veins => still(Figure::Vein, at, t.face),
        Spikes if t.state < 2 => open(Figure::Spikes, if t.state == 1 { 0.16 } else { 0. }),
        // What was under the slab.
        Flag if t.state == 2 => Pose { at: [at[0], at[1], at[2] - 0.12], ..open(Figure::Spikes, 1.) },
        Dart => open(Figure::DartPlate, (t.state > 0) as u8 as f32), Chest => open(Figure::Chest, t.on as u8 as f32),
        Plate if t.puzzle == Puzzle::None && floor.made_of(t.room) != Some(gem_core::made::Made::Cellar) => open(Figure::Plate, t.on as u8 as f32),
        Plate => {
            let sign = if t.puzzle == Puzzle::Memory { t.n.clamp(0, 3) as usize } else { 3 + t.n.clamp(1, 6) as usize };
            let down = t.on as u8 as f32;
            let glow = if lit { 0.5 } else if t.on { 0.25 } else { 0. };
            let z = at[2] + gem_matter::plates::face_at(down);
            to.push(Pose { act: Act::Open, t: down, glow, ..still(Figure::PuzzlePlate, at, FRAC_PI_2) });
            Pose { act: Act::Open, t: gem_matter::plates::position(sign), ..still(Figure::PlateFace, [t.x, t.y, z], FRAC_PI_2) }
        }
        Brazier if gem_core::house::no_coals(t) => still(Figure::Basket, at, t.face),
        Brazier => Pose { dead: !t.on, ..still(Figure::Brazier, at, t.face) }, Font => Pose { dead: t.on, ..still(Figure::Font, at, t.face) },
        Torch => still(Figure::Torch, at, t.face),
        Wallbow => open(Figure::Wallbow, gem_core::machines::drawn(t)),
        Sinker => open(Figure::Sinker, t.t), Lever => open(Figure::Lever, t.t), Chime => open(Figure::Chime, t.t), Pipe => still(Figure::Pipe, at, t.face), Hatch => still(Figure::Hatch, at, 0.), Cart => Pose { act: Act::Open, t: gem_core::carts::turned(t), ..still(gem_core::worksite::cart_figure(t), at, t.face - FRAC_PI_2) }, Grate => still(Figure::Grate, [at[0], at[1], at[2] + gem_core::grates::foot(t)], t.face), Pendulum => Pose { act: Act::Open, t: gem_core::pendulums::share(t), ..still(Figure::Pendulum, at, t.face) }, Line => still(gem_core::machines::made(t), at, t.face),
        Scale => open(Figure::Pan, t.state.min(3) as f32 / 3.),
        // They are drawn as they go up. What lifts them stays.
        Bars => still(Figure::Chain, at, t.face),
        Forge => Pose { dead: !t.on, ..still(Figure::Forge, at, t.face) }, Cauldron => Pose { dead: !t.on, ..open(Figure::Cauldron, !t.on as u8 as f32) },
        Anvil => still(Figure::Anvil, at, askew), Tub => still(gem_core::props::tub(t), at, askew), Cask => still(Figure::Cask, at, t.face), Sac => still(Figure::Sac, at, askew), Sporecap if t.state == 0 => still(Figure::Sporecap, at, askew),
        Jar => still(gem_core::props::jar(t), at, askew), Lodestone => still(Figure::Lodestone, at, askew),
        Ledge => still(Figure::Ledge, at, t.face), Bed => still(Figure::Bed, at, t.face), Scuttle => Pose { dead: t.n == 0, ..still(Figure::Scuttle, at, askew) },
        Sluice => Pose { dead: !gem_core::store::behind(t).is_some_and(gem_matter::bank::sears), ..open(Figure::Sluice, t.t) },
        Wonder if t.n > 0 => still(gem_core::wonders::part(t), at, t.face),
        Lode => Pose { dead: !t.on, ..still(Figure::Lode, at, t.face) },
        Gland | Rind | Cage => return,
        Icefast => still(Figure::Icefast, at, askew),
        Sunk => still(Figure::Sunk, at, askew),
        Vent => Pose { dead: t.state == 3 || !t.on, ..open(Figure::Vent, (t.state % 3) as f32 / 2.) },
        Bulge => Pose { glow: 0.08 * t.state as f32, ..open(Figure::Bulge, t.state as f32 / 3.) },
        Shard => still(Figure::Shard, at, askew),
        Coffer => open(gem_core::hoard::Case::of(t).figure(), t.on as u8 as f32),
        Post => { let (f, face) = gem_core::props::stance(t).expect("a standing post"); still(f, at, face) }
        Cleat => still(if t.on { Figure::CleatBare } else { Figure::Cleat }, at, t.face), Rope => still(gem_core::ropes::figure(t), [at[0], at[1], at[2] + t.t], t.face), Boards => still(gem_core::west::boards_figure(t), at, t.face), Bench => still(gem_core::west::bench_figure(t), at, t.face),
        Lamp => Pose { dead: !t.on, ..still(Figure::Lamp, [t.x, t.y, t.t - 1.15], t.face) },
        Hook => { let Some((f, face)) = stance(t) else { return }; still(f, at, face) }
        Lamppost => Pose {
            dead: !t.on,
            ..gem_core::props::shutter_angle(t).map_or_else(|| still(Figure::Lamppost, at, t.face), |angle| open(Figure::Lamppost, angle))
        },
        Bomb if !t.on => still(Figure::Bomb, at, t.face),
        Oak | Pine | Birch | Bush | Stump | Log | Cabbage | Herbs | Sunflower | Beans | Trellis | Well | Wicket => { let Some((f, face)) = stance(t) else { return }; Pose { dead: t.kind == Stump && t.n == 1, leaf, ..still(f, at, face) } }
        Ore | Glim => still(gem_core::secrets::Ore::of(t).figure(), at, t.face),
        Nest => {
            for k in 0..t.n.clamp(0, 5) { let (a, d) = (k as f32 * 2.4, 0.09 * k as f32); to.push(still(Figure::Gem, [at[0] + a.cos() * d, at[1] + a.sin() * d, at[2] + 0.2], a)); }
            still(Figure::Nest, at, askew)
        }
        _ => return,
    };
    to.push(p);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::map::SOLID;
    use gem_core::nav;

    #[test]
    fn the_shopkeeper_turns_to_a_visible_customer_and_rests_without_one() {
        let mut w = World::lab_glade(1, Default::default());
        let mut t = w.floor.add_thing(ThingKind::Shopkeeper, 18.5, 17.5, 0).clone();
        t.face = 0.;
        let place = |w: &mut World, x, y| { (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y); };
        let draw = |w: Option<&World>| shopkeeper(w, &t, 0., 1.);
        let rest = draw(None);
        assert_eq!((rest.face, rest.t), (0., 0.));

        place(&mut w, 20.5, 18.25);
        let first = draw(Some(&w));
        assert!(first.face > 0. && first.t > 0.);
        let bones = |p: Pose| { let mut out = vec![]; gem_matter::pose(p.f, p.act, p.t, &mut out); out };
        assert_ne!(bones(first), bones(rest));

        let other = w.joins(gem_core::data::Delver::ALL[0]).unwrap();
        w.by(other, |w| place(w, 19.9, 16.9));
        let closer = draw(Some(&w));
        assert!(closer.face < 0. && closer.t > first.t);
        w.by(other, |w| w.player.lives = 0);
        assert_eq!(draw(Some(&w)).face, first.face);

        let between = w.floor.idx(19.5, 17.5);
        w.floor.flags[between] |= OPAQUE;
        let hidden = draw(Some(&w));
        assert_eq!((hidden.face, hidden.t), (rest.face, rest.t));
    }

    #[test]
    fn only_air_moves_the_banner_and_its_rod_stays_fixed() {
        let mut w = World::lab_glade(1, gem_core::sky::Weather { wind: 2., ..Default::default() });
        let cloth = |p: Pose| { let mut parts = vec![]; gem_matter::pose(p.f, p.act, p.t, &mut parts); parts };
        let outside = w.floor.add_thing(ThingKind::Banner, 14.02, 10.5, 0).clone();
        let inside = w.floor.add_thing(ThingKind::Banner, 7.02, 10.5, 0).clone();
        let still = banner(None, &inside, 1.);
        assert_eq!(still.at, [inside.x, inside.y, 1.]);
        assert_eq!(banner(Some(&w), &inside, 1.).t, 0.);
        let first = cloth(banner(Some(&w), &outside, 0.));
        w.sky.drift += PI / 3.;
        let next = cloth(banner(Some(&w), &outside, 0.));
        assert_eq!(first[..3], next[..3]);
        assert_ne!(first[3..], next[3..]);
        assert_eq!(cloth(banner(Some(&w), &inside, 1.)), cloth(still));
        w.sky.wind = 0.;
        assert_eq!(banner(Some(&w), &outside, 0.).t, 0.);
        w.haven.room = w.floor.room_of(inside.x, inside.y);
        w.haven.holds = true;
        w.haven.leak = Some((inside.x + 1., inside.y));
        let pulled = banner(Some(&w), &inside, 1.);
        assert_ne!(cloth(pulled), cloth(still));
        w.haven.leak = Some((inside.x - 1., inside.y));
        assert_eq!(banner(Some(&w), &inside, 1.).t, -pulled.t);
        w.haven.leak = None;
        assert_eq!(banner(Some(&w), &inside, 1.).t, 0.);
    }

    #[test]
    fn the_ravine_bridge_stands_on_its_actual_boards() {
        use gem_core::{land::LAND, ravine::Cut};
        let cut = Cut::new(LAND);
        let mut w = World::lab_on(Floor::land(LAND));
        let level = Level::default();
        let mut crossed = 0;
        let mut where_at = None;
        for d in &w.floor.decks {
            let (x, y) = (d.tile as i32 % w.floor.w, d.tile as i32 / w.floor.w);
            if cut.floor(x, y).is_none() { continue; }
            let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Boards && w.floor.idx(t.x, t.y) == d.tile as usize).unwrap();
            let mut to = vec![];
            dress(t, &w.floor, &level, false, false, 1., &mut to);
            assert_eq!(to.len(), 1);
            assert_eq!(to[0].f, Figure::Boards);
            assert_eq!(gem_core::groan::mostly(to[0].f), d.stuff);
            assert_eq!(to[0].at, [t.x, t.y, d.top - gem_core::decks::PLANKS]);
            assert_eq!(d.top, cut.high);
            where_at = Some((t.id, t.x, t.y));
            crossed += 1;
        }
        assert!(crossed > 1);
        let (id, x, y) = where_at.unwrap();
        w.lab_undeck(x, y);
        let t = w.floor.things.iter().find(|t| t.id == id).unwrap();
        let mut to = vec![];
        dress(t, &w.floor, &level, false, false, 1., &mut to);
        assert!(to.is_empty() && w.floor.deck_over(w.floor.idx(x, y)).is_none());
    }

    #[test]
    fn the_cellar_switch_has_a_physical_ether_face_and_iron_bars() {
        let w = World::lab_room(7, gem_core::made::Made::Cellar);
        let b = w.floor.things.iter().find(|t| t.kind == ThingKind::Cage).unwrap();
        assert_eq!(gem_core::props::stance(b).unwrap().0, Figure::CageIron);
        let t = w.floor.things.iter().find(|t| t.room == b.room && t.kind == ThingKind::Plate).unwrap();
        let mut level = Level::default();
        level.build(&w.floor);
        let mut to = vec![];
        dress(t, &w.floor, &level, false, false, 1., &mut to);
        let [pan, face] = to[..] else { panic!("expected exactly two pieces"); };
        assert_eq!((pan.f, face.f, pan.glow), (Figure::PuzzlePlate, Figure::PlateFace, 0.));
    }

    #[test]
    fn each_puzzle_plate_has_one_pan_and_its_own_moving_face() {
        let w = World::lab_kind(2, gem_core::map::RoomKind::Memory);
        let mut t = w.floor.things.iter().find(|t| t.kind == ThingKind::Plate).unwrap().clone();
        let mut level = Level::default();
        level.build(&w.floor);
        for sign in 0..10 {
            (t.puzzle, t.n) = if sign < 4 { (Puzzle::Memory, sign) } else { (Puzzle::Ledger, sign - 3) };
            for (on, lit, glow) in [(false, false, 0.), (true, false, 0.25), (false, true, 0.5)] {
                t.on = on;
                let mut to = vec![];
                dress(&t, &w.floor, &level, false, lit, 1., &mut to);
                let [pan, face] = to[..] else { panic!("expected exactly two pieces"); };
                assert_eq!((pan.f, pan.t, pan.glow), (Figure::PuzzlePlate, on as u8 as f32, glow));
                assert_eq!((face.f, face.t), (Figure::PlateFace, gem_matter::plates::position(sign as usize)));
                assert_eq!(face.at[2], pan.at[2] + gem_matter::plates::face_at(pan.t));
            }
        }
        t.puzzle = Puzzle::None;
        let mut to = vec![];
        dress(&t, &w.floor, &level, false, false, 1., &mut to);
        assert!(to.len() == 1 && to[0].f == Figure::Plate);
    }

    /// The light of the lamp in the hand on the wall before one, as `light.wgsl` adds it up and with its numbers, from three steps off to
    /// as near as a body gets, looked at straight and aslant. A tenth less is no more than one step of the paint.
    #[test]
    fn a_wall_under_the_nose_is_as_bright_as_three_steps_off() {
        let shader = include_str!("shaders/light.wgsl");
        let number = |name: &str| -> f32 { shader.split_once(&format!("const {name}: f32 = ")).and_then(|(_, r)| r.split_once(';')).and_then(|(v, _)| v.parse().ok()).expect(name) };
        let (least, off, near, gone) = (number("HELD_LEAST"), number("HANGS_OFF"), number("HANGS_NEAR"), number("HANGS_FAR"));
        assert!(shader.contains("max(0.22 + 0.78 * smoothstep(0.5, 9.5, sqrt(d2)), HELD_LEAST)") && shader.contains("max(HANGS_OFF * (1.0 - smoothstep(HANGS_NEAR, HANGS_FAR, sqrt(d2))) - dot(to, n), 0.0)"));
        let mut f = Floor::generate(1, 1, Default::default());
        f.flags.fill(0);
        for y in 0..f.h { f.flags[(y * f.w + 10) as usize] = SOLID | OPAQUE; }
        // The wall's face is at 11, and he looks at it along -x, turned by so much.
        let light = |away: f32, turn: f32, r: f32| {
            let (x, y) = (11. + away, 8.5);
            let at = hangs(&f, [x, y, f.ground_at(x, y) + gem_core::tuning::EYE_H], std::f32::consts::PI + turn);
            let to = [at.0 - 11., at.1 - (y - away * turn.tan()), -0.3];
            let d = dot(to, to).sqrt();
            let ramp = |a: f32, b: f32| { let s = ((d - a) / (b - a)).clamp(0., 1.); s * s * (3. - 2. * s) };
            let nx = to[0].max(off * (1. - ramp(near, gone)));
            let facing = (nx / (nx * nx + to[1] * to[1] + to[2] * to[2]).sqrt() + 0.12) / 1.12;
            let k = d * d / (r * r);
            facing * (0.22 + 0.78 * ramp(0.5, 9.5)).max(least) * (1. - k) * (1. - k) / (1. + 2.5 * k)
        };
        for r in [8., 12., 15.75] { for turn in [-0.5, 0., 0.5] {
            let far = light(3., turn, r);
            for k in 0..=54 {
                let away = PLAYER_R + 0.01 + k as f32 * 0.05;
                assert!(light(away, turn, r) >= far * 0.89, "{away} off, turned {turn}: {} and not {far}", light(away, turn, r));
            }
        } }
    }
    /// As near to a shut door as anybody can stand, whichever way it lies and from both sides: the lamp stays on his side of it, what
    /// he looks at is lit and what is behind it is not.
    #[test]
    fn a_lamp_does_not_go_into_a_door() {
        let mut sides = std::collections::BTreeMap::new();
        for seed in gem_asked::among(1..12) {
            let mut f = Floor::generate(seed, 1, Default::default());
            let shut: Vec<_> = f.doors.iter().filter(|d| matches!(d.kind, DoorKind::Door | DoorKind::Vault)).cloned().collect();
            for (x, y) in shut.iter().flat_map(|d| d.tiles()) { f.flags[(y * f.w + x) as usize] |= OPAQUE; }
            for d in &shut {
                for (tx, ty) in d.tiles() { for side in [-1f32, 1.] {
                    let (cx, cy) = (tx as f32 + 0.5, ty as f32 + 0.5);
                    let to = |k: f32| if d.across { (cx + side * k, cy) } else { (cx, cy + side * k) };
                    let shut: Vec<bool> = f.flags.iter().map(|g| g & (SOLID | OPAQUE) != 0).collect();
                    let (sx, sy) = to(1.);
                    if shut[f.idx(sx, sy)] || shut[f.idx(to(-1.).0, to(-1.).1)] { continue; }
                    let (x, y, hit) = nav::slide(&f, sx, sy, (cx - sx) * 0.9, (cy - sy) * 0.9, PLAYER_R, &shut);
                    assert!(hit);
                    for turn in 0..16 {
                        let (lx, ly) = hangs(&f, [x, y, f.ground_at(x, y) + gem_core::tuning::EYE_H], turn as f32 * TAU / 16.);
                        assert!(f.flags[f.idx(lx, ly)] & OPAQUE == 0 && clear(&f, x, y, lx, ly, false), "seed {seed}: {lx} {ly} from {x} {y}");
                        // From its face, half a tile in, there is nothing in the way; from the other side there is the door.
                        let (face, back) = (to(0.1), to(-0.9));
                        assert!(clear(&f, face.0, face.1, lx, ly, false) && !clear(&f, back.0, back.1, lx, ly, false), "seed {seed}");
                    }
                    // And when it came down on him, a little to this side of its middle.
                    let (x, y) = to(0.1);
                    let (lx, ly) = hangs(&f, [x, y, f.ground_at(x, y) + gem_core::tuning::EYE_H], 1.);
                    assert!(f.flags[f.idx(lx, ly)] & OPAQUE == 0 && (lx - x).hypot(ly - y) < 0.61);
                    *sides.entry((d.across, side > 0.)).or_insert(0) += 1;
                } }
            }
        }
        println!("{sides:?}");
        if gem_asked::all("how many there are of all the seeds") { assert_eq!(sides.len(), 4, "all four sides"); }
    }
}
