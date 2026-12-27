//! An attached leaf gives at a creature instead of stepping through its held grains.

use super::{Bounds, DOOR_H, DOOR_REACH, Placed, Room, SKIN, breadth, clusters};
use crate::doors::{figure, placement, swing_hinge};
use crate::ether::Body;
use crate::map::{Door, DoorKind, Floor, MobKind};
use crate::pose_sweep::path_clear;
use crate::state::{Mob, World};
use crate::tuning::crowd::{SEAM, TURN_REFINE};
use gem_matter::same::{Alike, Same};
use gem_matter::{Act, Figure, Part, R, V, plan, pose, yaw};

struct Probe { at: V, radius: f32, speed: f32 }

enum Travel { Hinge(V), Along(V) }

impl Travel {
    fn speed(&self, at: V) -> f32 {
        match *self {
            Self::Hinge(pin) => std::f32::consts::FRAC_PI_2 * (at.0 - pin.0).hypotenuse(at.1 - pin.1),
            Self::Along(by) => by.len(),
        }
    }

    fn rise(&self) -> f32 { match *self { Self::Along(by) => by.2.abs(), Self::Hinge(_) => 0. } }
}

#[derive(Clone, Copy)]
struct Frame { origin: V, turn: R, roof: f32 }

impl Frame {
    fn local(self, at: V) -> V { self.turn.back(at - self.origin) }
}

struct Sweep<'a> {
    door: &'a Door,
    leaf: Room<'a>,
    travel: Travel,
    ground: f32,
}

impl<'a> Sweep<'a> {
    fn of(floor: &'a Floor, door: &'a Door, skin: Option<&'a Body>, parts: &mut Vec<Part>) -> Self {
        let travel = match swing_hinge(floor, door) {
            Some(pin) => Travel::Hinge(pin),
            None => Travel::Along(placement(floor, door, 1.).0 - placement(floor, door, 0.).0),
        };
        let (x, y) = door.center();
        let ground = floor.ground_at(x, y);
        let f = figure(floor, door);
        pose(f, Act::Idle, 0., parts);
        let mut leaf = Room { f: floor, placed: vec![], shaped: vec![], tile_boxes: None };
        leaf.place(f, parts, 0., skin, f32::MAX, Bounds::around(V::default(), f32::MAX));
        Self { door, leaf, travel, ground }
    }

    fn frame(&self, open: f32) -> Frame {
        let (at, face) = placement(self.leaf.f, self.door, open);
        Frame { origin: at + V(0., 0., self.ground), turn: yaw(face), roof: DOOR_H - at.2 }
    }

    fn meets(&self, at: V, radius: f32, roof: f32) -> bool {
        self.leaf.placed.iter().any(|leaf| Placed { roof, ..*leaf }.push(at, radius, at).is_some())
    }

    fn may_meet(&self, at: V, radius: f32, mid: Frame, span: f32) -> bool {
        if at.2 - radius >= self.ground + DOOR_H { return false; }
        let reach = radius + self.travel.speed(at) * span;
        let bounds = Bounds::around(mid.local(at), reach);
        self.leaf.placed.iter().any(|leaf| leaf.bounds.overlaps(bounds))
    }

    fn clear(&self, probes: &[Probe], to: f32) -> bool {
        let from = self.door.open;
        let travel = (to - from).abs();
        path_clear(|t, half| {
            let frame = self.frame(from + (to - from) * t);
            let span = travel * half;
            // The lintel stands still. In leaf coordinates its highest position bounds this interval.
            let roof = frame.roof + self.travel.rise() * span;
            let mut clear = true;
            for probe in probes {
                let at = frame.local(probe.at);
                let wide = probe.radius + probe.speed * span;
                if self.meets(at, wide, roof) {
                    if self.meets(at, probe.radius, frame.roof) { return Some(false); }
                    clear = false;
                }
            }
            clear.then_some(true)
        })
    }

    fn gather(&self, (f, body): (Figure, &Body), parts: &[Part], base: V, probes: &mut Vec<Probe>, mid: Frame, span: f32) {
        let p = plan(f);
        let turn = if matches!(self.travel, Travel::Hinge(_)) { std::f32::consts::FRAC_PI_2 * span } else { 0. };
        for (part, cells) in parts.iter().zip(clusters(f)) {
            let scale = breadth(part);
            for cell in cells {
                let at = part.put(cell.at) + base;
                let reach = cell.reach * scale * 3f32.sqrt();
                if !self.may_meet(at, reach * (1. + turn), mid, span) { continue; }
                for &i in &cell.slots {
                    if body.skin.get(i).is_some_and(|s| !s.held) { continue; }
                    let slot = &p.slots[i];
                    let at = part.put(slot.at) + base;
                    let radius = (p.grain * slot.big * scale * SKIN - SEAM).larger(0.);
                    if radius > 0. && self.may_meet(at, radius, mid, span) {
                        probes.push(Probe { at, radius, speed: self.travel.speed(at) });
                    }
                }
            }
        }
    }
}

impl World {
    pub(crate) fn leaf_clearance(&self, i: usize, next: f32) -> f32 {
        let d = &self.floor.doors[i];
        if matches!(d.kind, DoorKind::Arch | DoorKind::Crack) { return next; }
        let skin = self.building.leaves.iter().find(|l| l.door == i).map(|l| &l.body);
        if d.broken && skin.is_none() { return next; }

        let (x, y) = d.center();
        let nearby = |m: &&Mob| {
            !m.gone && m.kind != MobKind::Bats && (m.body.skin.is_empty() || m.body.left > 0)
                && (m.x - x).hypotenuse(m.y - y) < 2. * DOOR_REACH
        };
        let mut mobs = self.mobs.iter().filter(nearby).peekable();
        if mobs.peek().is_none() { return next; }

        let mut parts = vec![];
        let sweep = Sweep::of(&self.floor, d, skin, &mut parts);
        let mid = sweep.frame((d.open + next) * 0.5);
        let span = (next - d.open).abs() * 0.5;
        let mut probes = vec![];
        let mut spare = [vec![], vec![]];
        for m in mobs {
            let z = if self.floor.tall { m.z } else { self.floor.ground_at(m.x, m.y) };
            let base = V(0., 0., z);
            m.stand_in(self, 1., &mut parts, &mut spare);
            sweep.gather((m.figure(), &m.body), &parts, base, &mut probes, mid, span);
            if let Some(shield) = &m.shield {
                m.fit_shield(self, 1., &mut parts);
                sweep.gather((Figure::Shield, &shield.body), &parts, base, &mut probes, mid, span);
            }
        }
        if probes.is_empty() || sweep.clear(&probes, next) { return next; }

        let (mut clear, mut blocked) = (d.open, next);
        for _ in 0..TURN_REFINE {
            let middle = (clear + blocked) * 0.5;
            if sweep.clear(&probes, middle) { clear = middle; } else { blocked = middle; }
        }
        clear
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Biome;

    #[test]
    fn a_clear_start_and_end_do_not_clear_the_arc() {
        let mut w = World::lab(5);
        w.lab_leaf(9., 7.);
        w.floor.rooms[0].biome = Biome::Timber;
        let door = w.floor.doors.last().unwrap();
        let f = figure(&w.floor, door);
        let mut parts = vec![];
        let sweep = Sweep::of(&w.floor, door, None, &mut parts);

        let end = 0.6;
        let middle = sweep.frame(end * 0.5);
        let radius = gem_matter::GRAIN / 4.;
        let hits = |at, open| {
            let frame = sweep.frame(open);
            sweep.meets(frame.local(at), radius, frame.roof)
        };
        let at = plan(f).slots.iter()
            .map(|s| middle.origin + middle.turn.go(parts[s.part as usize].put(s.at)))
            .find(|&at| hits(at, end * 0.5) && !hits(at, 0.) && !hits(at, end))
            .expect("a held grain in the middle of the swing clears both endpoints");
        let probe = Probe { at, radius, speed: sweep.travel.speed(at) };
        assert!(!sweep.clear(&[probe], end));
    }
}
