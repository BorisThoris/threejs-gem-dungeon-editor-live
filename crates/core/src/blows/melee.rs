//! The grains of a creature's blow, from where they were to where the joints carry them.

use crate::blow::{Met, energy};
use crate::contact::Touch;
use crate::ether::{Body, Cut};
use crate::map::MobKind;
use crate::minds::Move;
use crate::state::{Mob, Mode, World};
use crate::tumble::{LimbStop, PalmLoad};
use crate::tuning::{DT, PLAYER_R, arms::RECOVER, minds::*, tumble::{PARTS, WALL_GAP}};
use crate::wall_pose::{Room, breadth, clusters};
use crate::wounds::Strike;
use gem_matter::same::{Alike, Same};
use gem_matter::{Act, Can, Figure, GRAIN, Part, Stuff, V, Zone, anatomy, plan, strike};

/// Parts posed at the start of this step, in world space.
#[derive(Clone, Debug, Default)]
pub(crate) struct Swings {
    parts: Vec<Part>,
    by: Vec<(u32, std::ops::Range<usize>)>,
    palms: Vec<(u32, PalmLoad)>,
}

impl Swings {
    pub(crate) fn clear(&mut self) { self.parts.clear(); self.by.clear(); self.palms.clear(); }
    pub(crate) fn palm(&mut self, id: u32, at: PalmLoad) { self.palms.push((id, at)); }
    pub(crate) fn occupied(&self, m: &Mob, floor: &crate::map::Floor, pose: &[Part], foot: f32) -> Option<(Zone, usize)> {
        let load = self.palms.iter().find(|(id, _)| *id == m.id)?.1;
        load.still_planted(m, floor, pose, foot)?;
        let slot = &plan(load.figure).slots[load.slot];
        Some((slot.zone, slot.part as usize))
    }
    fn of(&self, id: u32) -> Option<&[Part]> {
        let (_, range) = self.by.iter().find(|(who, _)| *who == id)?;
        Some(&self.parts[range.clone()])
    }
}

impl Mob {
    /// Whoever deals a direct blow. A winged one's dive uses its talons and front.
    pub(crate) fn foe_blows(&self) -> bool {
        matches!(self.kind, MobKind::Bonehand | MobKind::Husk | MobKind::Warden | MobKind::Keeper | MobKind::Harrier) || crate::beings::made(self.kind)
    }

    fn diving_blow(&self) -> bool { self.kind == MobKind::Harrier && !self.flag }

    /// How far round the whole of it is, that far through an act. Who strikes to one side of where they look turns until what they
    /// strike with comes down on whom they face, and turns back afterwards.
    pub(crate) fn turns_in(&self, act: Act, t: f32) -> f32 {
        if act != Act::Attack || !matches!(self.wits.by, Move::Blow | Move::Rake) || !self.foe_blows() || self.diving_blow() { return 0.; }
        let falls = strike(self.figure());
        let over = falls + (1. - falls) * (SWING_TOUCH / SWING_S).smaller(1.);
        let share = if t < falls { t / (falls * DRAWN) } else if t <= over { 1. } else { (1. - t) / (1. - over) };
        self.lane() * share.clamp(0., 1.)
    }

    /// It draws back for a blow or leans into one that has not come down yet, and is not on its way anywhere.
    pub(crate) fn leans_in(&self) -> bool {
        let draws = self.mode == Mode::Windup && self.foe_blows() && self.blow_can_land();
        (draws || self.active_foe_blow()) && !self.diving_blow() && self.wits.by.reach().dash == 0.
    }

    fn blow_falls_for(&self) -> f32 {
        if self.diving_blow() { return crate::tuning::minds::DIVE_TOUCH; }
        match self.wits.by {
            Move::Ram => DASH_S,
            Move::Lunge => crate::tuning::footing::LOW_DASH,
            _ => SWING_TOUCH,
        }
    }

    fn blow_can_land(&self) -> bool {
        !self.gone && !self.wits.landed && (!self.falling() || self.diving_blow())
            && (self.kind == MobKind::Keeper || self.diving_blow() || self.can_use(self.wits.by))
    }

    fn active_foe_blow(&self) -> bool {
        let landing = self.diving_blow() && self.mode == Mode::Down && self.t == 0.;
        let striking = self.mode == Mode::Attack && self.t <= self.blow_falls_for();
        (landing || striking) && self.foe_blows() && self.blow_can_land()
    }

    /// The striking grains have their own narrower contact pass. The rest of the pose still meets the crowd normally.
    pub(crate) fn striking_part(&self, part: usize) -> bool { self.striking_parts()(part) }

    pub(crate) fn striking_parts(&self) -> impl Fn(usize) -> bool + '_ { self.striking_parts_for(None) }

    pub(crate) fn striking_parts_for(&self, occupied: Option<(Zone, usize)>) -> impl Fn(usize) -> bool + '_ {
        let zones = if self.active_foe_blow() { self.release_zones(self.wits.by, occupied.map(|p| p.0)) } else { 0 };
        move |part| {
            if zones == 0 || occupied.is_some_and(|p| part == p.1) { return false; }
            let f = self.figure();
            let p = plan(f);
            clusters(f).get(part).into_iter().flatten().flat_map(|group| &group.slots).any(|&i| {
                zones & (1 << p.slots[i].zone as u8) != 0 && self.body.skin.get(i).is_none_or(|g| g.held)
            })
        }
    }

    pub(crate) fn striking_zones(&self, by: Move) -> u16 {
        let bit = |z: Zone| 1u16 << z as u8;
        let arms = bit(Zone::ArmL) | bit(Zone::ArmR);
        if self.diving_blow() { return bit(Zone::Head) | bit(Zone::Torso) | bit(Zone::LegL) | bit(Zone::LegR); }
        if self.kind == MobKind::Keeper { return bit(Zone::Held); }
        let organs = |can| anatomy(self.figure()).organs.iter().filter(|o| o.can == can).flat_map(|o| o.of).copied().fold(0, |all, z| all | bit(z));
        match by {
            Move::Blow => organs(Can::Strike),
            Move::Rake => { let claws = organs(Can::Claw); if claws == 0 { arms } else { claws } }
            Move::Ram => bit(Zone::Head) | bit(Zone::Torso),
            Move::Lunge => bit(Zone::Head) | bit(Zone::Torso) | arms,
        }
    }

    /// A planted arm cannot also swing. The same arm can still be what gives a lunge its purchase.
    fn release_zones(&self, by: Move, palm: Option<Zone>) -> u16 {
        let z = self.striking_zones(by);
        let Some(arm) = palm else { return z };
        let owns_held = anatomy(self.figure()).organs.iter().find(|o| o.can == Can::Grip)
            .map_or(arm == Zone::ArmR, |o| o.of.contains(&arm));
        let busy = (1 << arm as u8) | if owns_held { 1 << Zone::Held as u8 } else { 0 };
        z & !busy
    }

    fn blow_name(&self) -> &'static str {
        match self.kind {
            MobKind::Warden => "the Warden",
            MobKind::Keeper => "the Keeper",
            MobKind::Husk => "the pieces you left",
            MobKind::Harrier => "the Harrier",
            k => crate::beings::nature(k).map_or("a Bonehand", |n| n.who),
        }
    }
}

#[derive(Clone, Copy)]
struct Sweep { from: V, to: V, r: f32, stuff: Stuff, part: usize, local: V }

#[derive(Clone, Copy)]
struct Impact { touch: Touch, t: f32, speed: f32, by: Stuff, on: Stuff, strike: Sweep, normal: V, flow: f32, overlap: f32 }

impl Impact {
    /// Recover the moving body from the latest pose that fits both the contacted peer and the room.
    fn stops(self, m: &mut Mob, before: &[Part], after: &[Part], room: &Room, foot: f32) {
        let lift = V(0., 0., foot);
        let point = self.strike.from.lerp(self.strike.to, self.t) - lift;
        let origin = V(m.x, m.y, foot + m.h);
        let f = m.figure();
        let parts = plan(f).parts;
        if before.len() != parts || after.len() != parts || self.strike.part >= parts { return; }
        let hits_room = |m: &Mob, pose: &[Part]| room.stops_pose_with_floor(f, &m.body, pose, lift, origin);
        let margin = WALL_GAP + self.overlap - (self.flow * DT * (1. - self.t)).smaller(0.);
        let plane = point + self.normal * (self.strike.r - margin);
        let surface = |pose: &[Part]| pose[self.strike.part].put(self.strike.local) + self.normal * self.strike.r;
        let mut end = after.to_vec();
        for p in &mut end { p.at = p.at + lift; }
        let (mut safe, mut drawn, mut spare) = (Vec::new(), Vec::new(), Default::default());
        let action = (m.mode, m.t, m.timer, m.since, m.was);
        // A body boxed against the room may need to keep an earlier bend instead of translating at the point of impact.
        for k in (0..=PARTS).rev() {
            let t = self.t * (k as f32 / PARTS as f32);
            safe.clear();
            safe.extend(before.iter().zip(&end).map(|(a, b)| Part {
                at: a.at.lerp(b.at, t) - lift, turn: a.turn.blend(b.turn, t),
            }));
            // The narrow-phase grain and the interpolated part differ slightly. Fix only their separation along the normal.
            let deep = (surface(&safe) - plane).dot(self.normal).larger(0.);
            for p in &mut safe { p.at = p.at - self.normal * deep; }
            if hits_room(m, &safe) { continue; }
            let stop = LimbStop { part: self.strike.part, at: surface(&safe), into: self.normal, flow: self.flow };
            let Some(limp) = m.limb_contact(&safe, stop, Some((before, &end))) else { break };
            let old = m.limp.replace(limp);
            if m.mode == Mode::Attack { m.reel(crate::tuning::crowd::REELS_FOR); }
            // The new motor goal can move a grain that is offset from its bone. Only accept that correction if the body fits.
            m.stand(1., &mut drawn, &mut spare);
            let deep = (surface(&drawn) - plane).dot(self.normal).larger(0.);
            let back = self.normal * deep;
            for p in &mut drawn { p.at = p.at - back; }
            if !hits_room(m, &drawn) {
                if let Some(l) = &mut m.limp { for b in &mut l.limbs { b.at = b.at - back; } }
                return;
            }
            m.limp = old;
            (m.mode, m.t, m.timer, m.since, m.was) = action;
        }
        // The impact still ends the blow when there is no place for its recoil. Leave the existing physical pose to the room solver.
        if m.mode == Mode::Attack { m.reel(crate::tuning::crowd::REELS_FOR); }
    }

}

impl PalmLoad {
    /// A later fall, joint correction, or removed grain can take the hand off what it had borne against.
    fn still_planted(self, m: &Mob, floor: &crate::map::Floor, pose: &[Part], foot: f32) -> Option<Zone> {
        if self.figure != m.figure() || m.body.skin.get(self.slot).is_some_and(|g| !g.held) { return None; }
        let s = plan(self.figure).slots.get(self.slot)?;
        let at = pose.get(s.part as usize)?.put(s.at) + V(0., 0., foot);
        let ground = floor.bears(at.0, at.1, self.floor);
        ((ground - self.floor).abs() <= WALL_GAP && (at.2 - self.radius - ground).abs() <= GRAIN * 0.5
            && (at.0 - self.at.0).hypotenuse(at.1 - self.at.1) <= GRAIN).then_some(s.zone)
    }
}

enum Target { Delver { seat: usize, h: f32, stuff: Stuff }, Peer { index: usize, impact: Impact, shield: bool } }

fn at_foot(floor: &crate::map::Floor, m: &Mob, ahead: f32) -> f32 {
    if floor.tall { return m.pz + (m.z - m.pz) * ahead; }
    floor.ground_at(m.px + (m.x - m.px) * ahead, m.py + (m.y - m.py) * ahead)
}

impl Sweep {
    fn open(self, room: &Room, at: V, on: V) -> bool {
        !room.shut(self.from, self.r) && !room.shut(at, self.r) && room.sweep(self.from, at, self.r).is_none() && room.sweep(at, on, 0.).is_none()
    }
}

impl World {
    /// The frame before a blow, including the last frame of its windup. A cut that takes a part off during this step leaves
    /// that part out of the hit.
    pub(crate) fn before_foe_blow(&mut self, m: &Mob, all: &mut Swings) {
        if !matches!(m.mode, Mode::Windup | Mode::Attack) || !m.foe_blows() || !m.blow_can_land() { return; }
        let next = m.t + DT;
        let draws = if m.kind == MobKind::Keeper { KEEPER_TELL } else if m.diving_blow() { DIVE_TELL } else { m.tell() };
        if m.mode == Mode::Windup && next < draws || m.mode == Mode::Attack && m.t > m.blow_falls_for() { return; }
        let z = V(0., 0., at_foot(&self.floor, m, 1.));
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut self.sim.pose, &mut self.sim.spare);
        let start = all.parts.len();
        all.parts.extend(self.sim.pose.iter().map(|p| Part { at: p.at + z, turn: p.turn }));
        all.by.push((m.id, start..all.parts.len()));
    }

    /// The blow is asked of the pose that actually moved, after slipping, body contact and joints meeting the room.
    pub(crate) fn foe_blows(&mut self, mobs: &mut [Mob], all: &Swings) {
        for index in 0..mobs.len() {
            let (left, rest) = mobs.split_at_mut(index);
            let Some((m, right)) = rest.split_first_mut() else { break };
            let Some(before) = all.of(m.id) else { continue };
            if !m.active_foe_blow() { continue; }
            let foot = at_foot(&self.floor, m, 1.);
            let p = plan(m.figure());
            let reach = p.size.0 + p.size.1 + PLAYER_R;
            m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut self.sim.pose, &mut self.sim.spare);
            let room = Room::around_with(&self.floor, &self.props, &self.building.leaves, self.time, V(m.x, m.y, foot + m.h), reach);
            let palm = all.occupied(m, &self.floor, &self.sim.pose, foot).map(|p| p.0);
            let zones = m.release_zones(m.wits.by, palm);
            let peers = left.iter().chain(right.iter());
            let Some(target) = self.first_foe_contact(m, before, peers, &room, foot, reach, zones) else { continue };
            m.wits.landed = true;
            match target {
                Target::Delver { seat, h, stuff } => self.delver_blow(m, seat, h, stuff),
                Target::Peer { index, impact, shield } => {
                    let peer = if index < left.len() { &mut left[index] } else { &mut right[index - left.len()] };
                    impact.stops(m, before, &self.sim.pose, &room, foot);
                    self.peer_blow(m, peer, impact, shield);
                }
            }
        }
    }

    fn first_foe_contact<'a>(&self, m: &Mob, before: &[Part], peers: impl Iterator<Item = &'a Mob>, room: &Room, foot: f32, reach: f32, zones: u16) -> Option<Target> {
        let p = plan(m.figure());
        if zones == 0 { return None; }
        let lift = V(0., 0., foot);
        let sweeps: Vec<_> = p.slots.iter().enumerate().filter_map(|(i, slot)| {
            if zones & (1 << slot.zone as u8) == 0 { return None; }
            let stuff = match m.body.skin.get(i) { Some(g) if g.held => g.stuff, None if m.body.skin.is_empty() => slot.stuff, _ => return None };
            let k = slot.part as usize;
            let (a, b) = (before.get(k)?, self.sim.pose.get(k)?);
            let from = a.put(slot.at);
            let to = b.put(slot.at) + lift;
            if (to - from).len() < MIN_SWING_STEP { return None; }
            Some(Sweep { from, to, r: p.grain * slot.big * 0.5, stuff, part: k, local: slot.at })
        }).collect();
        if sweeps.is_empty() { return None; }
        let (s, c) = m.face.sine_cosine();
        let fronts = |at: V, t: f32| {
            let root = V(m.px, m.py, 0.).lerp(V(m.x, m.y, 0.), t);
            m.diving_blow() || (at - root).dot(V(c, s, 0.)) > 0.
        };
        let mut met = None;
        let mut best = f32::INFINITY;
        for (seat, player) in self.everybody().filter(|(_, p)| p.stands()) {
            let from_feet = V(player.px, player.py, player.pz);
            let feet = V(player.x, player.y, player.z);
            let head = player.headroom();
            for &s in &sweeps {
                let Some(t) = through_delver(s.from - from_feet, s.to - feet, head, s.r) else { continue };
                if t >= best { continue; }
                let at = s.from.lerp(s.to, t);
                let base = from_feet.lerp(feet, t);
                let h = (at.2 - base.2).clamp(0., head);
                if !fronts(at, t) || !s.open(room, at, base + V(0., 0., h)) { continue; }
                (best, met) = (t, Some(Target::Delver { seat, h, stuff: s.stuff }));
            }
        }
        let (mut was, mut now, mut spare) = (Vec::new(), Vec::new(), Default::default());
        for (index, peer) in peers.enumerate() {
            if !peer.fightable() { continue; }
            let f = peer.figure();
            let size = plan(f).size;
            let reach = reach + size.0 + size.1;
            let a = V(peer.px - m.px, peer.py - m.py, 0.);
            let b = V(peer.x - m.x, peer.y - m.y, 0.);
            if through_grain(a, b, reach, false).is_none() { continue; }
            let feet = (at_foot(&self.floor, peer, 0.), at_foot(&self.floor, peer, 1.));
            // The shield can intercept the blow before there is anybody behind it to strike.
            if let Some(h) = &peer.shield {
                peer.stand_shield(self, 0., &mut was, &mut spare);
                peer.stand_shield(self, 1., &mut now, &mut spare);
                if let Some(impact) = peer_contact(Figure::Shield, &h.body, &was, &now, feet, &sweeps, room, best, fronts) {
                    (best, met) = (impact.t, Some(Target::Peer { index, impact, shield: true }));
                }
            }
            peer.stand_in(self, 0., &mut was, &mut spare);
            peer.stand_in(self, 1., &mut now, &mut spare);
            if let Some(impact) = peer_contact(f, &peer.body, &was, &now, feet, &sweeps, room, best, fronts) {
                (best, met) = (impact.t, Some(Target::Peer { index, impact, shield: false }));
            }
        }
        met
    }

    fn delver_blow(&mut self, m: &mut Mob, seat: usize, h: f32, stuff: Stuff) {
        let f = m.figure();
        self.by(seat, |w| {
            let mut blow = if m.kind == MobKind::Keeper { Strike::HALBERD } else { m.strikes() };
            (blow.h, blow.stuff) = (h, stuff);
            let special = matches!(m.kind, MobKind::Keeper | MobKind::Warden) || m.diving_blow();
            w.sim.rung = 0.;
            if !special && m.wits.by == Move::Blow && gem_matter::wields(f) && w.deflects(m) { return w.blades_meet(m, stuff); }
            let had = w.player.lives;
            let hit = w.struck(m.blow_name(), m.x, m.y, blow);
            if m.kind == MobKind::Warden && m.wits.by.reach().dash == 0. {
                if w.player.lives < had { w.warden_struck(); }
            } else if hit && m.kind != MobKind::Keeper && !m.diving_blow() { w.struck_home(); }
            if !special && m.wits.by.reach().dash == 0. { w.weapon_gives(m); w.charge_climbs_to(m); }
        });
    }

    fn peer_blow(&mut self, m: &Mob, peer: &mut Mob, impact: Impact, shield: bool) {
        let strike = if m.kind == MobKind::Keeper { Strike::HALBERD } else { m.strikes() };
        let force = strike.force;
        let damage = 1 + force.weight as i32;
        let way = impact.touch.way;
        let angle = if way.0 != 0. || way.1 != 0. { way.1.arctangent2(way.0) } else { m.face };
        let on = Met { on: impact.on, by: impact.by, force: energy(m.heft() * force.weight, impact.speed) };
        let old_force = self.sim.force.replace(force);
        let old_touch = self.sim.touch.replace(impact.touch);
        let old_wild = std::mem::replace(&mut self.sim.wild, true);
        let cut = Cut::Ball { eye: impact.touch.at, dir: way };
        if shield { self.shield_met(peer, damage, cut, impact.touch.at, way); }
        else { self.wound_peer(peer, damage, angle, RECOVER, cut, on); }
        (self.sim.force, self.sim.touch, self.sim.wild) = (old_force, old_touch, old_wild);
    }
}

/// Each part first carries small groups of grains past the blow. Only grains that are still attached can intercept it.
fn peer_contact(f: Figure, body: &Body, was: &[Part], now: &[Part], feet: (f32, f32), sweeps: &[Sweep], room: &Room,
    mut best: f32, fronts: impl Fn(V, f32) -> bool) -> Option<Impact> {
    let p = plan(f);
    let offset = (V(0., 0., feet.0), V(0., 0., feet.1));
    let mut met = None;
    for ((a, b), clusters) in was.iter().zip(now).zip(clusters(f)) {
        let scale = breadth(a).larger(breadth(b));
        for group in clusters {
            let Some((center, r)) = group.held(f, body) else { continue };
            let center = (a.put(center) + offset.0, b.put(center) + offset.1);
            for &s in sweeps {
                let Some(t) = through_grain(s.from - center.0, s.to - center.1, s.r + r * scale, false) else { continue };
                if t >= best { continue; }
                for &i in &group.slots {
                    let slot = &p.slots[i];
                    let on = match body.skin.get(i) { Some(g) if g.held => g.stuff, None if body.skin.is_empty() => slot.stuff, _ => continue };
                    let r = p.grain * slot.big * scale * 0.5;
                    let (u, v) = (a.put(slot.at) + offset.0, b.put(slot.at) + offset.1);
                    let Some(t) = through_grain(s.from - u, s.to - v, s.r + r, true) else { continue };
                    if t >= best { continue; }
                    let from = s.from.lerp(s.to, t);
                    let on_grain = u.lerp(v, t);
                    if !fronts(from, t) || !s.open(room, from, on_grain) { continue; }
                    let way = (s.to - s.from) - (v - u);
                    let delta = on_grain - from;
                    let normal = if delta.dot(delta) > 0. { delta.norm() } else { way.norm() };
                    let at = v - normal * r - offset.1;
                    let touch = Touch { at, way: way.norm(), far: 0., stopped: 0., when: t };
                    let speed = way.dot(normal).larger(0.) / DT;
                    let flow = (v - u).dot(normal) / DT;
                    let overlap = (s.r + r - delta.len()).larger(0.);
                    (best, met) = (t, Some(Impact { touch, t, speed, by: s.stuff, on, strike: s, normal, flow, overlap }));
                }
            }
        }
    }
    met
}

/// First contact with a relative moving sphere. An already overlapping grain can land if it is moving further into the other.
fn through_grain(from: V, to: V, r: f32, closing: bool) -> Option<f32> {
    let way = to - from;
    let c = from.dot(from) - r * r;
    let b = from.dot(way);
    if c <= 0. { return (!closing || b < 0.).then_some(0.); }
    if b >= 0. { return None; }
    let a = way.dot(way);
    let d = b * b - a * c;
    if d < 0. { return None; }
    let t = c / (-b + d.sqrt());
    (t <= 1.).then_some(t)
}

/// First contact between a moving grain and the delver's upright movement cylinder. Both ends are relative to the moving
/// delver. The height interval rules out crossing the body in plan view while going above the head or below the feet.
pub(crate) fn through_delver(from: V, to: V, head: f32, radius: f32) -> Option<f32> {
    let way = to - from;
    let (z0, z1) = if way.2.abs() < f32::EPSILON {
        if from.2 < -radius || from.2 > head + radius { return None; }
        (0., 1.)
    } else {
        let lo = (-radius - from.2) / way.2;
        let hi = (head + radius - from.2) / way.2;
        (lo.smaller(hi).larger(0.), lo.larger(hi).smaller(1.))
    };
    if z0 > z1 { return None; }
    let r = PLAYER_R + radius;
    let a = way.0 * way.0 + way.1 * way.1;
    let c = from.0 * from.0 + from.1 * from.1 - r * r;
    if a < f32::EPSILON { return (c <= 0.).then_some(z0); }
    let b = from.0 * way.0 + from.1 * way.1;
    let d = b * b - a * c;
    if d < 0. { return None; }
    let u = (-b - d.sqrt()) / a;
    let v = (-b + d.sqrt()) / a;
    let at = u.larger(z0);
    (at <= v.smaller(z1)).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falling_stops_a_blow_from_the_feet_but_not_a_dive() {
        let mut world = World::lab(5);
        let id = world.lab_beast(MobKind::Keeper, 9.5, 6.);
        let keeper = world.mobs.iter_mut().find(|m| m.id == id).unwrap();
        keeper.gone = false;
        keeper.set(Mode::Attack);
        assert!(keeper.active_foe_blow());
        keeper.vz = -1.;
        assert!(!keeper.active_foe_blow());

        let id = world.lab_beast(MobKind::Harrier, 9.5, 5.);
        let harrier = world.mobs.iter_mut().find(|m| m.id == id).unwrap();
        (harrier.gone, harrier.flag, harrier.h, harrier.vz) = (false, false, 1.5, -1.);
        harrier.set(Mode::Attack);
        assert!(harrier.active_foe_blow());
    }

    #[test]
    fn a_loaded_palm_leaves_the_other_hand_free_until_it_is_lifted() {
        let mut world = World::lab(5);
        let id = world.lab_beast(MobKind::Bonehand, 9.5, 5.);
        let index = world.mobs.iter().position(|m| m.id == id).unwrap();
        let m = world.mobs.remove(index);
        let f = m.figure();
        let slot = crate::stance::palms(f, Zone::ArmR)[0];
        let (mut pose, mut spare) = (Vec::new(), Default::default());
        m.stand(1., &mut pose, &mut spare);
        let p = plan(f);
        let s = &p.slots[slot];
        let part = &mut pose[s.part as usize];
        let radius = p.grain * s.big * 0.5;
        let at = part.put(s.at);
        let floor = world.floor.ground_at(at.0, at.1);
        part.at.2 += floor + radius - at.2;
        let load = PalmLoad { figure: f, slot, at: part.put(s.at), floor, radius };
        let bit = |z: Zone| 1u16 << z as u8;
        let palm = load.still_planted(&m, &world.floor, &pose, 0.);
        assert_eq!(palm, Some(Zone::ArmR));
        assert_eq!(m.release_zones(Move::Blow, palm) & bit(Zone::Held), 0);
        assert_eq!(m.release_zones(Move::Rake, palm), bit(Zone::ArmL));
        assert_eq!(m.release_zones(Move::Lunge, palm), bit(Zone::Head) | bit(Zone::Torso) | bit(Zone::ArmL));

        pose[s.part as usize].at.2 += 2. * GRAIN;
        let palm = load.still_planted(&m, &world.floor, &pose, 0.);
        assert_eq!(palm, None);
        assert_eq!(m.release_zones(Move::Blow, palm) & bit(Zone::Held), bit(Zone::Held));
        assert_eq!(m.release_zones(Move::Rake, palm), bit(Zone::ArmL) | bit(Zone::ArmR));
    }

    #[test]
    fn a_blocked_pick_stays_outside_the_contact_plane() {
        let mut world = World::lab(5);
        let id = world.lab_beast(MobKind::Bonehand, 9.5, 5.);
        let index = world.mobs.iter().position(|m| m.id == id).unwrap();
        let mut m = world.mobs.remove(index);
        m.set(Mode::Attack);
        (m.t, m.since) = (DT, 1.);
        let (mut before, mut spare) = (Vec::new(), Default::default());
        m.stand_in(&world, 1., &mut before, &mut spare);
        let mut after = before.clone();
        let slot = plan(m.figure()).slots.iter().find(|s| s.zone == Zone::Held).unwrap();
        let part = slot.part as usize;
        let n = V(1., 0., 0.);
        for p in &mut after { p.at = p.at + n * 0.1; }
        let strike = Sweep { from: before[part].put(slot.at), to: after[part].put(slot.at), r: 0.02, stuff: slot.stuff, part, local: slot.at };
        let t = 0.25;
        let plane = strike.from.lerp(strike.to, t).dot(n) + strike.r;
        let touch = Touch { at: V(plane, 0., 0.), way: n, far: 0., stopped: 0., when: t };
        Impact { touch, t, speed: 0.1 / DT, by: slot.stuff, on: Stuff::Wood, strike, normal: n, flow: 0., overlap: 0. }.stops(&mut m, &before, &after, &Room::around_world(&world, V(9.5, 5., 1.), 3.), 0.);
        let (mut drawn, mut spare) = (Vec::new(), Default::default());
        m.stand(1., &mut drawn, &mut spare);
        assert!(after[part].put(slot.at).dot(n) + strike.r > plane + WALL_GAP);
        let actual = drawn[part].put(slot.at).dot(n) + strike.r;
        assert!(actual <= plane, "the stopped grain crosses the contact plane by {}", actual - plane);
        assert!(actual >= plane - 2. * WALL_GAP, "the stopped grain is still at the point of contact");
        let body = m.limp.as_ref().unwrap();
        let limb = &body.limbs[body.met as usize];
        let contact = drawn[part].put(slot.at) + n * strike.r;
        let speed = (limb.v + limb.spin.cross(contact - limb.at)).dot(n);
        assert!(speed.abs() < WALL_GAP / DT, "the struck point is still moving into the obstacle at {speed}");
    }

    #[test]
    fn a_pick_blocked_beside_a_wall_keeps_an_earlier_free_bend() {
        use crate::map::{OPAQUE, SOLID, Tile};
        use crate::tuning::wall_pose::SKIN;
        let mut world = World::lab(5);
        for y in 4..9 {
            let i = world.floor.idx(8.5, y as f32 + 0.5);
            (world.floor.tiles[i], world.floor.flags[i]) = (Tile::Wall, OPAQUE | SOLID);
        }
        let id = world.lab_beast(MobKind::Bonehand, 9.5, 6.5);
        let index = world.mobs.iter().position(|m| m.id == id).unwrap();
        let mut m = world.mobs.remove(index);
        m.face = 0.;
        m.set(Mode::Attack);
        (m.t, m.since) = (DT, 1.);
        let (mut before, mut spare) = (Vec::new(), Default::default());
        let f = m.figure();
        let p = plan(f);
        m.stand(1., &mut before, &mut spare);
        let rear = p.slots.iter().map(|s| {
            let part = &before[s.part as usize];
            part.put(s.at).0 - p.grain * s.big * SKIN * breadth(part)
        }).fold(f32::INFINITY, Alike::smaller);
        m.x += 9. + WALL_GAP - rear;
        m.px = m.x;
        m.stand(1., &mut before, &mut spare);
        let foot = at_foot(&world.floor, &m, 1.);
        let lift = V(0., 0., foot);
        let origin = V(m.x, m.y, foot + m.h);
        let room = Room::around_world(&world, origin, 3.);
        let n = V(1., 0., 0.);
        let slot = p.slots.iter().filter(|s| s.zone == Zone::Held)
            .max_by(|a, b| before[a.part as usize].put(a.at).0.against(&before[b.part as usize].put(b.at).0)).unwrap();
        let part = slot.part as usize;
        let frame = gem_matter::bones::frame(f);
        let mut after = before.clone();
        for (pose, &k) in after.iter_mut().zip(&frame.of) {
            if k == frame.of[part] { pose.at = pose.at + n * 0.12; }
        }
        let strike = Sweep { from: before[part].put(slot.at) + lift, to: after[part].put(slot.at) + lift, r: 0.02, stuff: slot.stuff, part, local: slot.at };
        let t = 0.75;
        let rewind = 0.04;
        let plane = strike.from.lerp(strike.to, t).dot(n) + strike.r - rewind;
        let touch = Touch { at: V(plane, 0., 0.), way: n, far: 0., stopped: 0., when: t };
        assert!(!room.stops_pose_with_floor(f, &m.body, &before, lift, origin), "the earlier bend fits beside the wall");
        let mut shifted = before.clone();
        for pose in &mut shifted { pose.at = pose.at - n * rewind; }
        assert!(room.stops_pose_with_floor(f, &m.body, &shifted, lift, origin), "moving the whole body back would hit the wall");
        for pose in &mut before { pose.at = pose.at + lift; }
        let flow = -rewind / (DT * (1. - t));
        Impact { touch, t, speed: 0.12 / DT - flow, by: slot.stuff, on: Stuff::Wood, strike, normal: n, flow, overlap: 0. }
            .stops(&mut m, &before, &after, &room, foot);
        assert!(m.limp.is_some(), "an earlier bend can still stop the striking bone");
        m.stand(1., &mut shifted, &mut spare);
        assert!(!room.stops_pose_with_floor(f, &m.body, &shifted, lift, origin), "the active rig stays out of the wall");
        assert!(shifted[part].put(slot.at).dot(n) + strike.r <= plane, "the pick stays on its side of the peer");
    }

}
