//! The grains of a creature's blow, from where they were to where the joints carry them.

use crate::blow::{Met, energy};
use crate::contact::Touch;
use crate::ether::{Body, Cut};
use crate::map::MobKind;
use crate::minds::Move;
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, PLAYER_R, arms::RECOVER, minds::*};
use crate::wall_pose::{Room, breadth, clusters};
use crate::wounds::Strike;
use gem_matter::same::{Alike, Same};
use gem_matter::{Can, Figure, Part, Stuff, V, Zone, anatomy, plan};

/// Parts posed at the start of this step, in world space.
#[derive(Clone, Debug, Default)]
pub(crate) struct Swings {
    parts: Vec<Part>,
    by: Vec<(u32, std::ops::Range<usize>)>,
}

impl Swings {
    pub(crate) fn clear(&mut self) { self.parts.clear(); self.by.clear(); }
    fn of(&self, id: u32) -> Option<&[Part]> {
        let (_, range) = self.by.iter().find(|(who, _)| *who == id)?;
        Some(&self.parts[range.clone()])
    }
}

impl Mob {
    /// Whoever deals a direct blow. A winged one's dive uses its talons and front.
    fn foe_blows(&self) -> bool {
        matches!(self.kind, MobKind::Bonehand | MobKind::Husk | MobKind::Warden | MobKind::Keeper | MobKind::Harrier) || crate::beings::made(self.kind)
    }

    fn diving_blow(&self) -> bool { self.kind == MobKind::Harrier && !self.flag }

    fn blow_falls_for(&self) -> f32 {
        if self.diving_blow() { return crate::tuning::minds::DIVE_TOUCH; }
        match self.wits.by {
            Move::Ram => DASH_S,
            Move::Lunge => crate::tuning::footing::LOW_DASH,
            _ => SWING_TOUCH,
        }
    }

    fn blow_can_land(&self) -> bool {
        !self.gone && !self.wits.landed && (self.kind == MobKind::Keeper || self.diving_blow() || self.can_use(self.wits.by))
    }

    fn striking_zones(&self) -> u16 {
        let bit = |z: Zone| 1u16 << z as u8;
        let arms = bit(Zone::ArmL) | bit(Zone::ArmR);
        if self.diving_blow() { return bit(Zone::Head) | bit(Zone::Torso) | bit(Zone::LegL) | bit(Zone::LegR); }
        if self.kind == MobKind::Keeper { return bit(Zone::Held); }
        let organs = |can| anatomy(self.figure()).organs.iter().filter(|o| o.can == can).flat_map(|o| o.of).copied().fold(0, |all, z| all | bit(z));
        match self.wits.by {
            Move::Blow => organs(Can::Strike),
            Move::Rake => { let claws = organs(Can::Claw); if claws == 0 { arms } else { claws } }
            Move::Ram => bit(Zone::Head) | bit(Zone::Torso),
            Move::Lunge => bit(Zone::Head) | bit(Zone::Torso) | arms,
        }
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
struct Sweep { from: V, to: V, r: f32, stuff: Stuff }

#[derive(Clone, Copy)]
struct Impact { touch: Touch, t: f32, speed: f32, by: Stuff, on: Stuff }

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
            let diving_landed = m.diving_blow() && m.mode == Mode::Down && m.t == 0.;
            if !m.blow_can_land() || !diving_landed && (m.mode != Mode::Attack || m.t > m.blow_falls_for()) { continue; }
            let peers = left.iter().chain(right.iter());
            let Some(target) = self.first_foe_contact(m, before, peers) else { continue };
            m.wits.landed = true;
            match target {
                Target::Delver { seat, h, stuff } => self.delver_blow(m, seat, h, stuff),
                Target::Peer { index, impact, shield } => {
                    let peer = if index < left.len() { &mut left[index] } else { &mut right[index - left.len()] };
                    self.peer_blow(m, peer, impact, shield);
                }
            }
        }
    }

    fn first_foe_contact<'a>(&mut self, m: &Mob, before: &[Part], peers: impl Iterator<Item = &'a Mob>) -> Option<Target> {
        let (f, zones, ground) = (m.figure(), m.striking_zones(), at_foot(&self.floor, m, 1.));
        if zones == 0 { return None; }
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut self.sim.pose, &mut self.sim.spare);
        let p = plan(f);
        let lift = V(0., 0., ground);
        let reach = p.size.0 + p.size.1 + PLAYER_R;
        let room = Room::around_with(&self.floor, &self.props, &self.building.leaves, self.time, V(m.x, m.y, ground + m.h), reach);
        let sweeps: Vec<_> = p.slots.iter().enumerate().filter_map(|(i, slot)| {
            if zones & (1 << slot.zone as u8) == 0 { return None; }
            let stuff = match m.body.skin.get(i) { Some(g) if g.held => g.stuff, None if m.body.skin.is_empty() => slot.stuff, _ => return None };
            let k = slot.part as usize;
            let (a, b) = (before.get(k)?, self.sim.pose.get(k)?);
            let from = a.put(slot.at);
            let to = b.put(slot.at) + lift;
            if (to - from).len() < MIN_SWING_STEP { return None; }
            Some(Sweep { from, to, r: p.grain * slot.big * 0.5, stuff })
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
                if !fronts(at, t) || !s.open(&room, at, base + V(0., 0., h)) { continue; }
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
                if let Some(impact) = peer_contact(Figure::Shield, &h.body, &was, &now, feet, &sweeps, &room, best, fronts) {
                    (best, met) = (impact.t, Some(Target::Peer { index, impact, shield: true }));
                }
            }
            peer.stand_in(self, 0., &mut was, &mut spare);
            peer.stand_in(self, 1., &mut now, &mut spare);
            if let Some(impact) = peer_contact(f, &peer.body, &was, &now, feet, &sweeps, &room, best, fronts) {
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
            if !special && m.wits.by == Move::Blow && gem_matter::wields(f) && w.deflects(m) { return; }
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
                    let normal = (on_grain - from).norm();
                    let at = v - normal * r - offset.1;
                    let touch = Touch { at, way: way.norm(), far: 0., stopped: 0., when: t };
                    let speed = way.dot(normal).larger(0.) / DT;
                    (best, met) = (t, Some(Impact { touch, t, speed, by: s.stuff, on }));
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
fn through_delver(from: V, to: V, head: f32, radius: f32) -> Option<f32> {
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
