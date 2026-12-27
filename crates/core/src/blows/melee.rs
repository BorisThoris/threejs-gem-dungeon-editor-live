//! The grains of a creature's blow, from where they were to where the joints carry them.

use crate::map::MobKind;
use crate::minds::Move;
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, PLAYER_R, minds::*};
use crate::wall_pose::Room;
use crate::wounds::Strike;
use gem_matter::same::{Alike, Same};
use gem_matter::{Can, Part, Stuff, V, Zone, anatomy, plan};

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

fn foot(floor: &crate::map::Floor, m: &Mob) -> f32 { if floor.tall { m.z } else { floor.ground_at(m.x, m.y) } }

impl World {
    /// The frame before a blow, including the last frame of its windup. A cut that takes a part off during this step leaves
    /// that part out of the hit.
    pub(crate) fn before_foe_blow(&mut self, m: &Mob, all: &mut Swings) {
        if !matches!(m.mode, Mode::Windup | Mode::Attack) || !m.foe_blows() || !m.blow_can_land() { return; }
        let next = m.t + DT;
        let draws = if m.kind == MobKind::Keeper { KEEPER_TELL } else if m.diving_blow() { DIVE_TELL } else { m.tell() };
        if m.mode == Mode::Windup && next < draws || m.mode == Mode::Attack && m.t > m.blow_falls_for() { return; }
        let size = plan(m.figure()).size;
        if self.party_near(m.x, m.y) > size.0 + size.1 + PLAYER_R { return; }
        let z = V(0., 0., foot(&self.floor, m));
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut self.sim.pose, &mut self.sim.spare);
        let start = all.parts.len();
        all.parts.extend(self.sim.pose.iter().map(|p| Part { at: p.at + z, turn: p.turn }));
        all.by.push((m.id, start..all.parts.len()));
    }

    /// The blow is asked of the pose that actually moved, after slipping, body contact and joints meeting the room.
    pub(crate) fn after_foe_blow(&mut self, m: &mut Mob, all: &Swings) {
        let Some(before) = all.of(m.id) else { return };
        let diving_landed = m.diving_blow() && m.mode == Mode::Down && m.t == 0.;
        if !m.blow_can_land() || !diving_landed && (m.mode != Mode::Attack || m.t > m.blow_falls_for()) { return; }
        let (f, zones, ground) = (m.figure(), m.striking_zones(), foot(&self.floor, m));
        if zones == 0 { return; }
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut self.sim.pose, &mut self.sim.spare);
        let p = plan(f);
        let lift = V(0., 0., ground);
        let reach = p.size.0 + p.size.1 + PLAYER_R;
        let room = Room::around_with(&self.floor, &self.props, &self.building.leaves, self.time, V(m.x, m.y, ground + m.h), reach);
        let mut met: Option<(f32, usize, f32, Stuff)> = None;
        for (seat, player) in self.everybody().filter(|(_, p)| p.stands()) {
            let from_feet = V(player.px, player.py, player.pz);
            let feet = V(player.x, player.y, player.z);
            let head = player.headroom();
            let (s, c) = m.face.sine_cosine();
            for (i, slot) in p.slots.iter().enumerate() {
                if zones & (1 << slot.zone as u8) == 0 { continue; }
                let stuff = match m.body.skin.get(i) { Some(g) if g.held => g.stuff, None if m.body.skin.is_empty() => slot.stuff, _ => continue };
                let k = slot.part as usize;
                let (Some(a), Some(b)) = (before.get(k), self.sim.pose.get(k)) else { continue };
                let a = a.put(slot.at);
                let b = b.put(slot.at) + lift;
                if (b - a).len() < MIN_SWING_STEP { continue; }
                let r = p.grain * slot.big * 0.5;
                let Some(t) = through_delver(a - from_feet, b - feet, head, r) else { continue };
                if met.is_some_and(|(best, ..)| t >= best) { continue; }
                let at = a.lerp(b, t);
                let base = from_feet.lerp(feet, t);
                let root = V(m.px, m.py, 0.).lerp(V(m.x, m.y, 0.), t);
                if !m.diving_blow() && (at - root).dot(V(c, s, 0.)) <= 0. { continue; }
                let h = (at.2 - base.2).clamp(0., head);
                if room.shut(a, r) || room.shut(at, r) || room.sweep(a, at, r).is_some() || room.sweep(at, base + V(0., 0., h), 0.).is_some() { continue; }
                met = Some((t, seat, h, stuff));
            }
        }
        let Some((_, seat, h, stuff)) = met else { return };
        m.wits.landed = true;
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
