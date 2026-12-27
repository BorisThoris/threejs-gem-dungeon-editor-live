//! An attached leaf gives at a creature instead of stepping through its held grains.

use super::{Bounds, DOOR_H, DOOR_REACH, Room, SKIN, breadth, clusters};
use crate::doors::{figure, placement, swing_hinge};
use crate::map::{Door, DoorKind, MobKind};
use crate::pose_sweep::path_clear;
use crate::state::{Mob, World};
use crate::tuning::crowd::{SEAM, TURN_REFINE};
use gem_matter::same::{Alike, Same};
use gem_matter::{Act, Part, R, V, plan, pose, yaw};

struct Probe { at: V, radius: f32, reach: f32 }

struct Swing<'a> {
    door: &'a Door,
    leaf: Room<'a>,
    pin: V,
    ground: f32,
}

impl Swing<'_> {
    fn frame(&self, open: f32) -> (V, R) {
        let (at, face) = placement(self.leaf.f, self.door, open);
        (at + V(0., 0., self.ground), yaw(face))
    }

    fn meets(&self, at: V, radius: f32) -> bool {
        self.leaf.placed.iter().any(|leaf| leaf.push(at, radius, at).is_some())
    }

    fn may_meet(&self, at: V, radius: f32, (origin, turn): (V, R), angle: f32) -> bool {
        let in_leaf = turn.back(at - origin);
        let reach = radius + self.reach(at) * angle;
        self.leaf.placed.iter().any(|leaf| leaf.bounds.overlaps(Bounds::around(in_leaf, reach)))
    }

    fn reach(&self, at: V) -> f32 { (at.0 - self.pin.0).hypotenuse(at.1 - self.pin.1) }

    fn clear(&self, probes: &[Probe], to: f32) -> bool {
        let from = self.door.open;
        let angle = std::f32::consts::FRAC_PI_2 * (to - from).abs();
        path_clear(|t, half| {
            let (origin, turn) = self.frame(from + (to - from) * t);
            let mut clear = true;
            for probe in probes {
                let at = turn.back(probe.at - origin);
                // In leaf coordinates a stationary grain follows the inverse circle about the pin.
                let wide = probe.radius + probe.reach * angle * half;
                if self.meets(at, wide) {
                    if self.meets(at, probe.radius) { return Some(false); }
                    clear = false;
                }
            }
            clear.then_some(true)
        })
    }

    fn gather(&self, m: &Mob, parts: &[Part], probes: &mut Vec<Probe>, mid: (V, R), angle: f32) {
        let z = if self.leaf.f.tall { m.z } else { self.leaf.f.ground_at(m.x, m.y) };
        let base = V(0., 0., z);
        let f = m.figure();
        let p = plan(f);
        for (part, cells) in parts.iter().zip(clusters(f)) {
            let scale = breadth(part);
            for cell in cells {
                let at = part.put(cell.at) + base;
                let reach = cell.reach * scale * 3f32.sqrt();
                if !self.may_meet(at, reach * (1. + angle), mid, angle) { continue; }
                for &i in &cell.slots {
                    if m.body.skin.get(i).is_some_and(|s| !s.held) { continue; }
                    let slot = &p.slots[i];
                    let at = part.put(slot.at) + base;
                    let radius = (p.grain * slot.big * scale * SKIN - SEAM).larger(0.);
                    if radius > 0. && self.may_meet(at, radius, mid, angle) {
                        probes.push(Probe { at, radius, reach: self.reach(at) });
                    }
                }
            }
        }
    }
}

impl World {
    pub(crate) fn swing_clearance(&self, i: usize, next: f32) -> f32 {
        let d = &self.floor.doors[i];
        if matches!(d.kind, DoorKind::Arch | DoorKind::Crack) { return next; }
        let Some(pin) = swing_hinge(&self.floor, d) else { return next };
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
        let f = figure(&self.floor, d);
        pose(f, Act::Idle, 0., &mut parts);
        let mut leaf = Room { f: &self.floor, placed: vec![], shaped: vec![], tile_boxes: None };
        leaf.place(f, &parts, 0., skin, DOOR_H, Bounds::around(V::default(), f32::MAX));
        let swing = Swing { door: d, leaf, pin, ground: pin.2 };
        let mid = swing.frame((d.open + next) * 0.5);
        let angle = std::f32::consts::FRAC_PI_4 * (next - d.open).abs();
        let mut probes = vec![];
        let mut spare = [vec![], vec![]];
        for m in mobs {
            m.stand_in(self, 1., &mut parts, &mut spare);
            swing.gather(m, &parts, &mut probes, mid, angle);
        }
        if probes.is_empty() || swing.clear(&probes, next) { return next; }

        let (mut clear, mut blocked) = (d.open, next);
        for _ in 0..TURN_REFINE {
            let middle = (clear + blocked) * 0.5;
            if swing.clear(&probes, middle) { clear = middle; } else { blocked = middle; }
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
        let pin = swing_hinge(&w.floor, door).unwrap();
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let mut leaf = Room { f: &w.floor, placed: vec![], shaped: vec![], tile_boxes: None };
        leaf.place(f, &parts, 0., None, DOOR_H, Bounds::around(V::default(), f32::MAX));
        let swing = Swing { door, leaf, pin, ground: pin.2 };

        let end = 0.6;
        let (origin, turn) = swing.frame(end * 0.5);
        let radius = gem_matter::GRAIN / 4.;
        let hits = |at, open| {
            let (origin, turn) = swing.frame(open);
            swing.meets(turn.back(at - origin), radius)
        };
        let at = plan(f).slots.iter()
            .map(|s| origin + turn.go(parts[s.part as usize].put(s.at)))
            .find(|&at| hits(at, end * 0.5) && !hits(at, 0.) && !hits(at, end))
            .expect("a held grain in the middle of the swing clears both endpoints");
        let probe = Probe { at, radius, reach: swing.reach(at) };
        assert!(!swing.clear(&[probe], end));
    }
}
