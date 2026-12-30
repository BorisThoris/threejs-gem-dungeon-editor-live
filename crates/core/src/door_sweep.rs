//! An attached leaf gives at a creature instead of stepping through its held grains.

use super::{Bounds, DOOR_H, DOOR_REACH, Placed, Room, SKIN, breadth, clusters};
use super::delver_leaf::RADIUS;
use crate::doors::{Leaf, figure, opens_ahead, placement, swing_hinge};
use crate::ether::Body;
use crate::map::{Door, DoorKind, Floor, MobKind};
use crate::pose_sweep::path_clear;
use crate::state::{Mob, Player, World};
use crate::tuning::{DT, building::DOOR_OPEN_SPEED, crowd::{SEAM, TURN_REFINE}};
use gem_matter::doors::DOOR_W;
use gem_matter::same::{Alike, Same};
use gem_matter::{Act, Figure, Part, R, V, plan, pose, yaw};

struct Probe { at: V, radius: f32, speed: f32 }
struct Delver { at: V, height: f32, speed: f32 }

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
    /// The probe that stood in the way last: at the next opening it most often is the same.
    last: std::cell::Cell<usize>,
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
        Self { door, leaf, travel, ground, last: Default::default() }
    }

    fn frame(&self, open: f32) -> Frame {
        let (at, face) = placement(self.leaf.f, self.door, open);
        Frame { origin: at + V(0., 0., self.ground), turn: yaw(face), roof: DOOR_H - at.2 }
    }

    fn meets(&self, at: V, radius: f32, roof: f32) -> bool {
        self.leaf.placed.iter().any(|leaf| Placed { roof, ..*leaf }.touches(at, radius))
    }

    fn may_meet(&self, at: V, radius: f32, mid: Frame, span: f32) -> bool {
        if at.2 - radius >= self.ground + DOOR_H { return false; }
        let reach = radius + self.travel.speed(at) * span;
        let bounds = Bounds::around(mid.local(at), reach);
        self.leaf.placed.iter().any(|leaf| leaf.bounds.overlaps(bounds))
    }

    fn clear(&self, probes: &[Probe], delvers: &[Delver], to: f32) -> bool {
        let from = self.door.open;
        let travel = (to - from).abs();
        // What a stretch of the way leaves in question, for the two halves of it. Whatever is clear of the leaf over all of a stretch
        // is clear of it over each half.
        let mut open: Vec<(f32, Vec<usize>)> = vec![];
        path_clear(|t, half| {
            let frame = self.frame(from + (to - from) * t);
            let span = travel * half;
            // The lintel stands still. In leaf coordinates its highest position bounds this interval.
            let roof = frame.roof + self.travel.rise() * span;
            let mut clear = true;
            let stands = |probe: &Probe| { let at = frame.local(probe.at); self.meets(at, probe.radius + probe.speed * span, roof) && self.meets(at, probe.radius, frame.roof) };
            if probes.get(self.last.get()).is_some_and(stands) { return Some(false); }
            while open.last().is_some_and(|(of, _)| *of <= half) { open.pop(); }
            let mut left = vec![];
            let mut ask = |i: usize| {
                let probe = &probes[i];
                let at = frame.local(probe.at);
                let wide = probe.radius + probe.speed * span;
                // A little wider than it has to be, so that no rounding brings it back in one of the halves.
                if !self.meets(at, wide + SEAM, roof + SEAM) { return true; }
                left.push(i);
                if self.meets(at, wide, roof) {
                    if self.meets(at, probe.radius, frame.roof) { self.last.set(i); return false; }
                    clear = false;
                }
                true
            };
            let free = match open.last() { Some((_, of)) => of.iter().all(|&i| ask(i)), None => (0..probes.len()).all(ask) };
            if !free { return Some(false); }
            open.push((half, left));
            for delver in delvers {
                let at = frame.local(delver.at);
                let rise = self.travel.rise() * span;
                let drift = if rise == 0. { delver.speed * span } else { 0. };
                let foot = at - V(0., 0., rise);
                let touches = |at, height, r, roof| {
                    self.leaf.placed.iter().any(|leaf| Placed { roof, ..*leaf }.stops_delver(at, height, r))
                };
                if touches(foot, delver.height + 2. * rise, RADIUS + drift, roof) {
                    if touches(at, delver.height, RADIUS, frame.roof) { return Some(false); }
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

/// How far from its pin an open leaf still meets a body that is so wide.
fn swing_reach(sweep: &Sweep, pin: V, wide: f32) -> f32 {
    let hinge = sweep.frame(0.).local(pin);
    sweep.leaf.placed.iter().flat_map(|part| part.bounds.corners())
        .map(|at| (at.0 - hinge.0).hypotenuse(at.1 - hinge.1)).fold(0., Alike::larger) + wide + super::GAP
}

/// Whoever walks at a leaf that is still opening onto them steps straight back from the doorway until it has room. Otherwise the
/// leaf holds against them and they against the leaf, for good.
pub(crate) fn steps_out_of_swing(f: &Floor, leaves: &[Leaf], shut_at: &[f32], time: f32, at: V, wide: f32, by: V) -> Option<(f32, f32)> {
    let mut parts = vec![];
    for (i, d) in f.doors.iter().enumerate() {
        if d.open <= 0. || d.open >= 1. || d.broken || d.locked || d.barred || !shut_at.get(i).is_some_and(|&t| t > time) { continue; }
        let (x, y) = d.center();
        if (at.0 - x).hypotenuse(at.1 - y) > DOOR_REACH || (at.2 - f.ground_at(x, y)).abs() >= DOOR_H { continue; }
        let Some(pin) = swing_hinge(f, d) else { continue };
        let (middle, face) = placement(f, d, 0.);
        let turn = yaw(face);
        let flat = V(at.0, at.1, 0.);
        let offset = turn.back(flat - middle);
        let swing = turn.back(placement(f, d, 1.).0 - middle);
        if offset.0 * swing.0 <= 0. || offset.0 * turn.back(by).0 >= 0. || offset.1.abs() >= DOOR_W * 0.5 + wide { continue; }
        // What the leaf has gone past already is not in its way.
        let pin = V(pin.0, pin.1, 0.);
        let from_pin = |open: f32| placement(f, d, open).0 - pin;
        let cross = |a: V, b: V| a.0 * b.1 - a.1 * b.0;
        let (shut, now) = (from_pin(0.), from_pin(d.open));
        if cross(now, flat - pin) * cross(shut, from_pin(1.)) <= 0. { continue; }
        let skin = leaves.iter().find(|l| l.door == i).map(|l| &l.body);
        let sweep = Sweep::of(f, d, skin, &mut parts);
        if (at.0 - pin.0).hypotenuse(at.1 - pin.1) >= swing_reach(&sweep, pin, wide) { continue; }
        let back = turn.go(V(offset.0.signum() * by.len(), 0., 0.));
        return Some((back.0, back.1));
    }
    None
}

/// Whoever leans on a leaf that slides or lifts away under them holds it by what stands out from its face, and would for as long as they
/// lean. They give way by as much as they meant to go, back from the face, until it has room for its next step. `None` where nothing of
/// the kind is so near.
fn gives_to_slide(f: &Floor, leaves: &[Leaf], shut_at: &[f32], time: f32, p: &Player, by: V) -> Option<(f32, f32)> {
    let mut parts = vec![];
    for (i, d) in f.doors.iter().enumerate() {
        if d.open >= 1. || d.broken || d.locked || d.barred || !shut_at.get(i).is_some_and(|&t| t > time) { continue; }
        let (x, y) = d.center();
        if (p.x - x).hypotenuse(p.y - y) > DOOR_REACH || matches!(d.kind, DoorKind::Arch | DoorKind::Crack) { continue; }
        let (middle, face) = placement(f, d, 0.);
        let turn = yaw(face);
        let offset = turn.back(V(p.x, p.y, 0.) - middle);
        if offset.0 * turn.back(by).0 >= 0. || offset.1.abs() >= DOOR_W * 0.5 + RADIUS { continue; }
        let skin = leaves.iter().find(|l| l.door == i).map(|l| &l.body);
        let sweep = Sweep::of(f, d, skin, &mut parts);
        // One that only draws itself aside goes nowhere.
        if !matches!(sweep.travel, Travel::Along(way) if way.len() > 0.) { continue; }
        let at = V(p.x, p.y, p.z);
        let leans = Delver { at, height: p.headroom(), speed: sweep.travel.speed(at) };
        if sweep.clear(&[], &[leans], (d.open + DOOR_OPEN_SPEED * DT).smaller(1.)) { continue; }
        let back = turn.go(V(offset.0.signum() * by.len(), 0., 0.));
        return Some((back.0, back.1));
    }
    None
}

/// A walking delver who is still clear of an opening swing can wait for its path to clear.
pub(crate) fn wait_for_swing(f: &Floor, leaves: &[Leaf], shut_at: &[f32], time: f32, p: &Player, dx: f32, dy: f32) -> (f32, f32) {
    if dx == 0. && dy == 0. { return (dx, dy); }
    let from = V(p.x, p.y, 0.);
    let by = V(dx, dy, 0.);
    if let Some(back) = steps_out_of_swing(f, leaves, shut_at, time, V(p.x, p.y, p.z), RADIUS, by) { return back; }
    if let Some(back) = gives_to_slide(f, leaves, shut_at, time, p, by) { return back; }
    let mut parts = vec![];
    let mut clear = 1.;
    for (i, d) in f.doors.iter().enumerate() {
        if d.open == 0. || d.locked || d.barred || !shut_at.get(i).is_some_and(|&t| t > time) || !opens_ahead(f, d, p) { continue; }
        let skin = leaves.iter().find(|l| l.door == i).map(|l| &l.body);
        let sweep = Sweep::of(f, d, skin, &mut parts);
        let Travel::Hinge(pin) = sweep.travel else { continue };
        let reach = swing_reach(&sweep, pin, RADIUS);
        let clears = |along| {
            let at = from + by * along;
            (at.0 - pin.0).hypotenuse(at.1 - pin.1) >= reach
        };
        if clears(clear) || !clears(0.) { continue; }
        let (mut free, mut blocked) = (0., clear);
        for _ in 0..TURN_REFINE {
            let middle = (free + blocked) * 0.5;
            if clears(middle) { free = middle; } else { blocked = middle; }
        }
        clear = free;
    }
    (dx * clear, dy * clear)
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
        let nearby_delvers = |(_, p): &(usize, &crate::state::Player)| {
            p.stands() && (p.x - x).hypotenuse(p.y - y) < DOOR_REACH + RADIUS
        };
        let mut delvers = self.everybody().filter(nearby_delvers).peekable();
        if mobs.peek().is_none() && delvers.peek().is_none() { return next; }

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
        let delvers: Vec<_> = delvers.filter_map(|(_, p)| {
            let at = V(p.x, p.y, p.z);
            let height = p.headroom();
            let middle = at + V(0., 0., height * 0.5);
            sweep.may_meet(middle, height * 0.5 + RADIUS, mid, span)
                .then(|| Delver { at, height, speed: sweep.travel.speed(at) })
        }).collect();
        if probes.is_empty() && delvers.is_empty() || sweep.clear(&probes, &delvers, next) { return next; }

        let (mut clear, mut blocked) = (d.open, next);
        for _ in 0..TURN_REFINE {
            let middle = (clear + blocked) * 0.5;
            if sweep.clear(&probes, &delvers, middle) { clear = middle; } else { blocked = middle; }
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
        assert!(!sweep.clear(&[probe], &[], end));
    }

    /// The way of a leaf is halved until every stretch is settled, and each half asks only for what the whole left open.
    #[test]
    fn what_is_clear_over_a_stretch_of_the_swing_is_not_asked_for_again_and_nothing_is_missed() {
        let mut w = World::lab(5);
        w.lab_leaf(9., 7.);
        w.floor.rooms[0].biome = Biome::Timber;
        let door = w.floor.doors.last().unwrap();
        let mut parts = vec![];
        let (x, y) = door.center();
        let (mut free, mut shut) = (0, 0);
        for (i, to) in (0..14 * 14).flat_map(|i| [0.1, 0.45, 1.].map(|to| (i, to))) {
            let sweep = Sweep::of(&w.floor, door, None, &mut parts);
            let at = V(x + (i % 14) as f32 * 0.15 - 1., y + (i / 14) as f32 * 0.15 - 1., sweep.ground + 0.6);
            let near: Vec<_> = (0..6).map(|k| { let at = at + V(0.03 * k as f32, 0., 0.05 * k as f32); Probe { at, radius: 0.03, speed: sweep.travel.speed(at) } }).collect();
            let got = sweep.clear(&near, &[], to);
            // Each of them alone, by a sweep that remembers nothing.
            let alone = near.iter().all(|p| Sweep::of(&w.floor, door, None, &mut parts).clear(&[Probe { ..*p }], &[], to));
            let hit = (0..=400).any(|k| { let f = sweep.frame(to * k as f32 / 400.); near.iter().any(|p| sweep.meets(f.local(p.at), p.radius, f.roof)) });
            assert!(!(got && hit), "a leaf that swings to {to} goes through a grain at {at:?}");
            assert!(alone || !got, "together they are clear at {at:?} and one of them is not");
            if got { free += 1; } else { shut += 1; }
        }
        assert!(free > 50 && shut > 50, "{free} clear and {shut} in the way");
    }
}
