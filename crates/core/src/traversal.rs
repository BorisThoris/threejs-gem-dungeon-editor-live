//! What a delver does between steps, and the space their body needs to do it.

use crate::heights::{CLIMB, HEAD};
use crate::map::{ThingKind, Tile};
use crate::nav;
use crate::state::*;
use crate::tuning::{DT, EYE_H, PLAYER_R, traversal::*};
use gem_matter::same::{Alike, Same};

/// A seat's movement, including what is still in progress when a run is saved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub low: bool,
    pub bend: f32,
    pub slide: bool,
    pub swim: bool,
    pub air_kick: bool,
    pub rope: Option<usize>,
    pub mantle: Option<(f32, f32, f32)>,
    pub(crate) buffer: f32,
    pub(crate) grace: f32,
    surface_for: f32,
}
crate::pack::pack!(Motion { low, bend, slide, swim, air_kick, rope, mantle, buffer, grace, surface_for });

impl Motion {
    pub(crate) fn sane(&self, things: usize, on: impl Fn(f32, f32) -> bool) -> bool {
        (0. ..=1.).contains(&self.bend)
            && (0. ..=BUFFER).contains(&self.buffer)
            && (0. ..=GRACE).contains(&self.grace)
            && (0. ..=SURFACE_TIME).contains(&self.surface_for)
            && self.rope.is_none_or(|id| id < things)
            && self.mantle.is_none_or(|(x, y, z)| on(x, y) && z.is_finite())
    }
}

impl Player {
    pub fn kick_windup(&self) -> f32 { if self.motion.air_kick { AIR_KICK_WINDUP } else { crate::tuning::kick::WINDUP } }
    pub fn eyes(&self) -> f32 { EYE_H - FOLD * self.motion.bend }
    pub fn headroom(&self) -> f32 { HEAD - FOLD * self.motion.bend }
    pub fn moves_vertically(&self) -> bool { self.vz != 0. || self.z != self.pz || self.motion.swim || self.climbing() }
    fn can_traverse(&self) -> bool { matches!(self.act, Act::Idle | Act::Walk | Act::Run) && self.using.is_none() }
    pub fn climbing(&self) -> bool { self.motion.rope.is_some() || self.motion.mantle.is_some() }
}

impl World {
    /// The rendered water surface and the bed it covers. Ice and the tops of bridges have their own footing.
    fn swim_water(&self) -> Option<(f32, f32)> {
        let p = &self.player;
        let f = &self.floor;
        let i = f.idx(p.x, p.y);
        if self.frozen_over(p.x, p.y) || f.place(p.x, p.y, p.z) != i { return None; }
        let ground = f.ground_at(p.x, p.y);
        let (surface, bed) = if f.tiles[i] == Tile::Water && self.deep_water(i) {
            (ground - crate::land::SUNK, ground - LAKE_DEPTH)
        } else {
            let r = self.streams.at(f, p.x, p.y)?;
            (r.z, r.bed)
        };
        (surface - bed >= SWIM_DEPTH).then_some((surface, bed))
    }

    pub(crate) fn swim_floats(&mut self, input: &Input, handling: f32) -> Option<f32> {
        let water = self.swim_water();
        let p = &mut self.player;
        let was = p.motion.swim;
        p.motion.swim = water.is_some_and(|(surface, _)| p.z <= surface + CLIMB && p.vz <= 0.);
        if !p.motion.swim { p.motion.surface_for = 0.; return None; }
        let (surface, bed) = water.unwrap();
        // Looking down and swimming forward dives. One press gives a full stroke towards air.
        p.motion.surface_for = if input.jump { SURFACE_TIME } else { (p.motion.surface_for - DT).larger(0.) };
        let dive = if p.motion.surface_for > 0. { 0. } else { (-input.pitch - DIVE_FROM).larger(0.) * input.mx.hypotenuse(input.my) };
        let goal = (surface - FLOAT - (1. - handling) * SINK - dive).larger(bed);
        let goal = goal.smaller(self.floor.roof_over(p.x, p.y, p.z) - p.headroom());
        p.pz = p.z;
        if !was && p.z > surface - FLOAT { p.z = (surface - FLOAT).larger(bed); }
        p.z += (goal - p.z).clamp(-STROKE * DT, STROKE * DT);
        (p.vz, p.stood) = (0., (p.x, p.y));
        (p.motion.slide, p.motion.air_kick, p.motion.grace, p.motion.buffer) = (false, false, 0., 0.);
        if !was { let (x, y) = (p.x, p.y); self.emit(Ev::Splash, x, y, 1.); }
        Some(surface)
    }

    fn rope(&self, id: usize) -> Option<(f32, f32, f32)> {
        let t = self.floor.things.get(id)?;
        if t.gone || t.kind != ThingKind::Rope || t.v != 1 { return None; }
        Some((t.x, t.y, self.floor.ground_at(t.x, t.y) + t.t))
    }

    /// The live segment is checked each step so a severed line releases every hand that held it.
    fn climbs_rope(&mut self, input: &Input, handling: f32) -> bool {
        let p = &self.player;
        if let Some(id) = p.motion.rope {
            if let Some((x, y, z)) = self.rope(id).filter(|(x, y, _)| {
                !input.low && !input.jump && p.act != Act::Hurt && (p.x - x).hypotenuse(p.y - y) < ROPE_REACH
            }) {
                let (s, c) = p.face.sine_cosine();
                let along = (input.mx * c + input.my * s).clamp(-1., 1.);
                let hand = p.z + ROPE_HAND;
                let wants = hand + along * ROPE_SPEED * handling * DT;
                // At a join, take the next segment only if both pieces still touch.
                let next = self.floor.things.iter().filter_map(|t| {
                    let (a, b, mid) = self.rope(t.id)?;
                    (a == x && b == y && (mid - z).abs() <= 2. * ROPE_HALF && (wants - mid).abs() < (wants - z).abs()).then_some((t.id, mid))
                }).min_by(|a, b| (wants - a.1).abs().against(&(wants - b.1).abs()));
                let (id, z) = next.unwrap_or((id, z));
                let low = (z - ROPE_HALF - ROPE_HAND).larger(self.floor.bears(p.x, p.y, p.z));
                let high = (z + ROPE_HALF - ROPE_HAND).smaller(self.floor.roof_over(p.x, p.y, p.z) - p.headroom());
                if high >= low && (along >= 0. || p.z > low) {
                    let p = &mut self.player;
                    p.pz = p.z;
                    p.z = (wants - ROPE_HAND).clamp(low, high);
                    p.motion.rope = Some(id);
                    (p.vx, p.vy, p.vz, p.stood) = (0., 0., 0., (p.x, p.y));
                    return true;
                }
            }
            self.player.motion.rope = None;
            return false;
        }
        if !input.jump || !p.can_traverse() || p.motion.swim { return false; }
        let hand = p.z + ROPE_HAND;
        let face = input.aim.unwrap_or(p.face);
        let id = self.floor.things.iter().filter_map(|t| {
            let (x, y, z) = self.rope(t.id)?;
            let d = (x - p.x).hypotenuse(y - p.y);
            let behind = (x - p.x) * face.cosine() + (y - p.y) * face.sine();
            (d < ROPE_REACH && behind >= 0. && (hand - z).abs() <= ROPE_HALF
                && nav::clear(&self.floor, p.x, p.y, x, y, false)).then_some((t.id, (hand - z).abs() + d))
        }).min_by(|a, b| a.1.against(&b.1)).map(|(id, _)| id);
        let p = &mut self.player;
        p.motion.rope = id;
        if id.is_none() { return false; }
        p.face = face;
        (p.vx, p.vy, p.vz, p.pz, p.stood) = (0., 0., 0., p.z, (p.x, p.y));
        (p.motion.buffer, p.motion.grace, p.motion.slide) = (0., 0., false);
        true
    }

    /// A short haul over a reachable lip, with the path checked again as the hands pull.
    fn climbs_lip(&mut self, input: &Input, handling: f32) -> bool {
        let p = &self.player;
        let f = &self.floor;
        if p.motion.mantle.is_none() && (p.vz == 0. && !(p.motion.swim && input.jump) || !p.can_traverse()) { return false; }
        let clear = |x, y, z| {
            let i = f.idx(x, y);
            f.door_at[i] < 0 && !self.sim.walk[i] && !nav::bumps_at(f, (x, y, z), PLAYER_R, p.headroom(), &self.sim.walk)
        };
        let roof = f.roof_over(p.x, p.y, p.z) - p.headroom();
        if let Some((x, y, z)) = p.motion.mantle {
            if p.act != Act::Hurt && !input.low && input.mx.hypotenuse(input.my) > AXIS
                && z <= roof && clear(x, y, z)
                && f.bears(x, y, z) >= z - STEP_EPSILON {
                let p = &mut self.player;
                p.pz = p.z;
                p.z = (p.z + HAUL_SPEED * handling * DT).smaller(z);
                if p.z >= z {
                    (p.x, p.y, p.motion.mantle) = (x, y, None);
                    // The last part of the haul is the short step over the lip.
                    p.px = x;
                    p.py = y;
                }
                (p.vx, p.vy, p.vz, p.stood) = (0., 0., 0., (p.x, p.y));
                return true;
            }
            self.player.motion.mantle = None;
            return false;
        }
        let len = input.mx.hypotenuse(input.my);
        if len <= AXIS { return false; }
        let (dx, dy) = (input.mx / len, input.my / len);
        // Steering through an opening is a descent. An explicit jump can still
        // reach for the opposite lip.
        if !input.jump && f.floor_hole(f.idx(p.x, p.y))
            && f.floor_hole(f.idx(p.x + dx * PLAYER_R, p.y + dy * PLAYER_R)) { return false; }
        let (x, y) = (p.x + dx * HAUL_REACH, p.y + dy * HAUL_REACH);
        let ground = f.bare_at(x, y);
        let z = f.deck_over(f.idx(x, y)).map(|k| f.deck_faces(k).1)
            .filter(|&top| top > ground && top <= p.z + HAUL_HIGH).unwrap_or(ground);
        if z - p.z <= CLIMB || z - p.z > HAUL_HIGH || z > roof || !clear(x, y, z)
            || !clear(p.x + dx * PLAYER_R, p.y + dy * PLAYER_R, z)
            || self.grips(x, y) < HAND_GRIP { return false; }
        let p = &mut self.player;
        p.motion.mantle = Some((x, y, z));
        p.motion.swim = false;
        (p.vx, p.vy, p.vz, p.pz, p.stood) = (0., 0., 0., p.z, (p.x, p.y));
        true
    }

    /// One good contact spends the slide. A body with more footing takes less of it.
    pub(crate) fn slide_meets(&mut self) {
        use gem_matter::Can;
        let p = &self.player;
        let speed = p.vx.hypotenuse(p.vy);
        if speed < SLIDE_FROM { return; }
        let Some(k) = self.mobs.iter().position(|m| {
            let (dx, dy) = (m.x - p.x, m.y - p.y);
            m.fightable() && m.vz == 0. && m.can(Can::Walk) > 0.3 && (m.z - p.z).abs() <= CLIMB
                && dx.hypotenuse(dy) < PLAYER_R + m.girth()
                && dx * p.vx + dy * p.vy > 0. && nav::clear(&self.floor, p.x, p.y, m.x, m.y, false)
        }) else { return };
        let weight = self.player_heft();
        let m = &mut self.mobs[k];
        if m.heft() <= weight { m.reel(SLIDE_TRIP); }
        let (x, y) = (m.x, m.y);
        let p = &mut self.player;
        (p.vx, p.vy, p.motion.slide) = (p.vx * SLIDE_CONTACT, p.vy * SLIDE_CONTACT, false);
        self.emit(Ev::Step, x, y, 1.);
        self.noise(x, y, crate::tuning::noise::HIT, true);
    }

    /// The jump edge is held briefly for landings and for the moment after stepping off a lip.
    pub(crate) fn starts_move(&mut self, input: &Input, handling: f32, grip: f32) -> bool {
        let grounded = self.player_has_footing();
        let p = &mut self.player;
        (p.px, p.py) = (p.x, p.y);
        if input.low { p.motion.low = !p.motion.low; }
        let can_rise = p.motion.bend == 0. || !nav::bumps_at(&self.floor, (p.x, p.y, p.z), PLAYER_R, HEAD, &self.sim.walk)
            && crate::wall_pose::delver_fits(&self.floor, &self.building.leaves, gem_matter::V(p.x, p.y, p.z), HEAD);
        let fast = p.vx.hypotenuse(p.vy);
        let had_slide = p.motion.slide;
        if input.low && p.motion.low && grounded && p.sprinting && fast > SLIDE_FROM * handling && p.act != Act::Hurt {
            p.motion.slide = true;
        }
        p.motion.slide &= p.motion.low && grounded && fast > SLIDE_END && p.act != Act::Hurt;
        let held = p.motion.low || !can_rise;
        p.motion.bend = (p.motion.bend + if held { DT / FOLD_TIME } else { -DT / FOLD_TIME }).clamp(0., 1.);
        if p.motion.slide && !had_slide {
            let (x, y) = (p.x, p.y);
            self.sim.stride = 0.;
            self.emit(Ev::Step, x, y, 1.);
            self.noise(x, y, crate::tuning::noise::SPRINT * grip, true);
        }
        let hands = handling / self.player.wounds.slowness();
        if self.climbs_rope(input, hands) || self.climbs_lip(input, hands) {
            (self.player.moving, self.player.sprinting) = (false, false);
            return true;
        }
        let p = &mut self.player;
        p.motion.grace = if grounded { GRACE } else { (p.motion.grace - DT).larger(0.) };
        p.motion.buffer = if input.jump { BUFFER } else { (p.motion.buffer - DT).larger(0.) };
        if p.motion.buffer > 0. && p.motion.grace > 0. && !p.motion.swim
            && !matches!(p.act, Act::Dead | Act::Hurt)
            && self.floor.roof_over(p.x, p.y, p.z) > p.z + p.headroom() + STEP_EPSILON {
            p.vz = LEAP * handling * if p.motion.low && !p.motion.slide { LOW_LEAP } else { 1. };
            (p.motion.buffer, p.motion.grace, p.motion.slide) = (0., 0., false);
            let (x, y, speed) = (p.x, p.y, p.vz);
            self.emit(Ev::Jump, x, y, speed);
        }
        false
    }
}
