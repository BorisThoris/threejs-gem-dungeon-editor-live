//! Contacts of posed bodies with the room. A limb gives at its joint before the whole body gives.

use std::sync::OnceLock;
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, GRAIN, Part, R, V, Zone, bones::frame, plan, yaw};
use crate::ether::Body;
use crate::map::{DOOR_H, DoorKind, Floor, OPAQUE, ROUND, ROUND_R, SOLID};
use crate::state::Mob;
use crate::tuning::wall_pose::*;

#[derive(Clone, Copy)]
struct Bounds { low: V, high: V }

impl Bounds {
    fn empty() -> Self { Self { low: V(f32::MAX, f32::MAX, f32::MAX), high: V(f32::MIN, f32::MIN, f32::MIN) } }
    fn add(&mut self, p: V) {
        self.low = V(self.low.0.smaller(p.0), self.low.1.smaller(p.1), self.low.2.smaller(p.2));
        self.high = V(self.high.0.larger(p.0), self.high.1.larger(p.1), self.high.2.larger(p.2));
    }
    fn around(p: V, r: f32) -> Self { let by = V(r, r, r); Self { low: p - by, high: p + by } }
    fn overlaps(self, q: Self) -> bool { self.low.0 < q.high.0 && self.high.0 > q.low.0 && self.low.1 < q.high.1 && self.high.1 > q.low.1 && self.low.2 < q.high.2 && self.high.2 > q.low.2 }
    fn corners(self) -> [V; 8] { std::array::from_fn(|k| V(if k & 1 == 0 { self.low.0 } else { self.high.0 }, if k & 2 == 0 { self.low.1 } else { self.high.1 }, if k & 4 == 0 { self.low.2 } else { self.high.2 })) }
    fn posed(self, p: Part) -> Self { let mut b = Self::empty(); for q in self.corners() { b.add(p.put(q)); } b }
}

struct Shape { bounds: Vec<Bounds>, slots: Vec<Vec<usize>> }

fn shape(f: Figure) -> &'static Shape {
    static ALL: [OnceLock<Shape>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let p = plan(f);
        let mut a = Shape { bounds: vec![Bounds::empty(); p.parts], slots: vec![vec![]; p.parts] };
        for (i, s) in p.slots.iter().enumerate() {
            let k = s.part as usize;
            let r = p.grain * s.big * SKIN;
            let s = Bounds::around(s.at, r);
            a.bounds[k].add(s.low);
            a.bounds[k].add(s.high);
            a.slots[k].push(i);
        }
        a
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(12, make), None => ALL[f as usize].get_or_init(make) }
}

#[derive(Clone, Copy)]
struct Door { at: V, turn: R, bounds: Bounds }
#[derive(Clone, Copy)]
struct Hit { at: V, by: V }
pub(crate) struct Room<'a> { f: &'a Floor, doors: Vec<Door> }

impl<'a> Room<'a> {
    pub(crate) fn around(f: &'a Floor, at: V, reach: f32) -> Self { Self::of(f, Bounds::around(at, reach)) }
    fn of(f: &'a Floor, b: Bounds) -> Self {
        let mut doors = vec![];
        if !f.doors.is_empty() {
            let mut ids = vec![];
            let (x0, x1) = ((b.low.0 - DOOR_REACH).floor() as i32, (b.high.0 + DOOR_REACH).floor() as i32);
            let (y0, y1) = ((b.low.1 - DOOR_REACH).floor() as i32, (b.high.1 + DOOR_REACH).floor() as i32);
            for y in y0.max(0)..=y1.smaller(f.h - 1) { for x in x0.max(0)..=x1.smaller(f.w - 1) {
                let k = f.door_at[(y * f.w + x) as usize];
                if k < 0 || ids.contains(&k) { continue; }
                ids.push(k);
                let d = &f.doors[k as usize];
                if matches!(d.kind, DoorKind::Arch | DoorKind::Crack) || d.broken && d.open >= 1. { continue; }
                let (at, face) = crate::doors::placement(f, d, d.open);
                let turn = yaw(face);
                let half = gem_matter::doors::DOOR_W / 2. + DOOR_RIM;
                let local = Bounds { low: V(-DOOR_SIDE, -half, -DOOR_RIM), high: V(DOOR_SIDE, half, DOOR_H + DOOR_RIM) };
                let bounds = local.posed(Part { at, turn });
                if bounds.overlaps(b) { doors.push(Door { at, turn, bounds }); }
            } }
        }
        Self { f, doors }
    }

    fn tile(&self, x: i32, y: i32) -> Option<usize> { (x >= 0 && y >= 0 && x < self.f.w && y < self.f.h).then_some((y * self.f.w + x) as usize) }

    /// The cheap test against a posed grain box before any of its grains are read.
    fn near(&self, b: Bounds) -> bool {
        if self.doors.iter().any(|d| d.bounds.overlaps(b)) { return true; }
        let (x0, x1) = (b.low.0.floor() as i32, b.high.0.floor() as i32);
        let (y0, y1) = (b.low.1.floor() as i32, b.high.1.floor() as i32);
        for y in y0..=y1 { for x in x0..=x1 {
            let Some(i) = self.tile(x, y) else { return true };
            let f = self.f;
            if !f.tiles[i].open() || f.flags[i] & OPAQUE != 0 && f.door_at[i] < 0 { return true; }
            if f.walls.kept(i).is_some() { return true; }
            let g = f.ground[i];
            if b.high.2 > f.ceil[i] || f.deck_over(i).is_some_and(|k| { let (under, top) = f.deck_faces(k); b.high.2 > under && b.low.2 < top }) { return true; }
            if f.lies_level(i) {
                if b.low.2 < g - SOLE || f.flags[i] & SOLID != 0 && b.low.2 < g + FURNITURE { return true; }
            } else { return true; }
        } }
        false
    }

    fn hit(&self, p: V, r: f32, from: V, bed: bool) -> Option<Hit> {
        let f = self.f;
        let x0 = (p.0 - r).floor() as i32;
        let x1 = (p.0 + r).floor() as i32;
        let y0 = (p.1 - r).floor() as i32;
        let y1 = (p.1 + r).floor() as i32;
        let mut by = V::default();
        for y in y0..=y1 { for x in x0..=x1 {
            let i = self.tile(x, y);
            let (u, v) = (p.0.clamp(x as f32, (x + 1) as f32), p.1.clamp(y as f32, (y + 1) as f32));
            let closed = i.is_none_or(|i| !f.tiles[i].open() || f.flags[i] & OPAQUE != 0 && f.door_at[i] < 0);
            if closed {
                if i.is_some() && crate::masonry::room_in(f, u, v).is_some_and(|(lo, hi)| p.2 - r >= lo && p.2 + r <= hi) { continue; }
                let exits = [(V(x as f32 - r - p.0, 0., 0.), from.0 <= x as f32), (V((x + 1) as f32 + r - p.0, 0., 0.), from.0 >= (x + 1) as f32), (V(0., y as f32 - r - p.1, 0.), from.1 <= y as f32), (V(0., (y + 1) as f32 + r - p.1, 0.), from.1 >= (y + 1) as f32)];
                let d = exits.iter().filter(|(_, facing)| *facing || !exits.iter().any(|(_, yes)| *yes)).min_by(|a, b| a.0.dot(a.0).against(&b.0.dot(b.0))).unwrap().0;
                if d.len() > by.len() { by = d; }
                continue;
            }
            for block in crate::masonry::remaining(f, x, y) {
                let [lx, ly, lz] = block.from.map(|v| v as f32 * GRAIN - r);
                let [hx, hy, hz] = block.to.map(|v| v as f32 * GRAIN + r);
                if p.0 <= lx || p.0 >= hx || p.1 <= ly || p.1 >= hy || p.2 <= lz || p.2 >= hz { continue; }
                let faces = [V(lx - p.0, 0., 0.), V(hx - p.0, 0., 0.), V(0., ly - p.1, 0.), V(0., hy - p.1, 0.), V(0., 0., lz - p.2), V(0., 0., hz - p.2)];
                let d = faces.into_iter().min_by(|a, b| a.dot(*a).against(&b.dot(*b))).unwrap();
                if d.len() > by.len() { by = d; }
            }
            let i = i.unwrap();
            let g = f.ground_in(i, u - x as f32, v - y as f32);
            let down = p.2 + r - f.ceil[i];
            let up = g - SOLE + r - p.2;
            if down > by.len() { by = V(0., 0., -down); }
            if bed && up > by.len() { by = V(0., 0., up); }
            if let Some(k) = f.deck_over(i) {
                let (under, top) = f.deck_faces(k);
                if p.2 + r > under && p.2 - r < top {
                    let rise = if from.2 > (under + top) * 0.5 { top + r - p.2 } else { under - r - p.2 };
                    if rise.abs() > by.len() { by = V(0., 0., rise); }
                }
            }
            if f.flags[i] & SOLID != 0 && p.2 - r < g + FURNITURE && p.2 + r > g {
                let center = V(x as f32 + 0.5, y as f32 + 0.5, p.2);
                let to = p - center;
                let radius = if f.flags[i] & ROUND != 0 { ROUND_R } else { FURNITURE_W };
                let deep = radius + r - to.len();
                if deep > 0. {
                    let up = g + FURNITURE + r - p.2;
                    let dir = if to.len() > 0. { to.norm() } else { (V(from.0, from.1, p.2) - center).norm() };
                    let push = if up < deep { V(0., 0., up) } else if dir.len() > 0. { dir * deep } else { V(deep, 0., 0.) };
                    if push.len() > by.len() { by = push; }
                }
            }
        } }
        for d in &self.doors {
            let q = d.turn.back(p - d.at);
            let half = gem_matter::doors::DOOR_W / 2. + DOOR_RIM + r;
            if q.0.abs() >= DOOR_SIDE + r || q.1.abs() >= half || q.2 <= -DOOR_RIM - r || q.2 >= DOOR_H + DOOR_RIM + r { continue; }
            let was = d.turn.back(from - d.at);
            let x = if was.0 < 0. { -DOOR_SIDE - r - q.0 } else { DOOR_SIDE + r - q.0 };
            if x.abs() > by.len() { by = d.turn.0 * x; }
        }
        (by.len() > 0.).then_some(Hit { at: p, by })
    }

    pub(crate) fn near_ball(&self, at: V, radius: f32) -> bool { self.near(Bounds::around(at, radius)) }
    pub(crate) fn shut(&self, at: V, radius: f32) -> bool { self.hit(at, radius, at, false).is_some() }
    pub(crate) fn shut_with_floor(&self, at: V, radius: f32) -> bool { self.hit(at, radius, at, true).is_some() }
}

impl Floor {
    /// Whether a round probe in world space meets a wall, door, deck, roof, or furniture.
    pub fn body_shut(&self, at: V, radius: f32) -> bool { Room::around(self, at, radius).shut_with_floor(at, radius) }
}

fn rot(axis: V, a: f32) -> R {
    let (s, c) = a.sine_cosine();
    let turn = |q: V| q * c + axis.cross(q) * s + axis * (axis.dot(q) * (1. - c));
    R(turn(R::ID.0), turn(R::ID.1), turn(R::ID.2))
}

fn turn(q: Part, pivot: V, how: R) -> Part { Part { at: pivot + how.go(q.at - pivot), turn: how.then(q.turn) } }

struct Fitting<'a> { room: Room<'a>, figure: Figure, shape: &'static Shape, body: &'a Body, root: V }

impl Fitting<'_> {
    fn part(&self, i: usize, p: Part, joint: V) -> Option<(Hit, u16)> {
        let mut b = self.shape.bounds[i].posed(p);
        b.add(joint);
        if !self.room.near(b) { return None; }
        let plan = plan(self.figure);
        let stretch = p.turn.0.len().larger(p.turn.1.len()).larger(p.turn.2.len());
        let mut hit = None;
        let (mut zones, mut held_zones) = (0, 0);
        for &k in &self.shape.slots[i] {
            if self.body.skin.get(k).is_some_and(|s| !s.held) { continue; }
            let s = &plan.slots[k];
            held_zones |= 1 << s.zone as u8;
            let at = p.put(s.at);
            if let Some(h) = self.room.hit(at, plan.grain * s.big * SKIN * stretch, self.root, true) {
                zones |= 1 << s.zone as u8;
                if hit.is_none_or(|best: Hit| h.by.len() > best.by.len()) { hit = Some(h); }
            }
        }
        if let Some(h) = hit { return Some((h, zones)); }
        if held_zones == 0 { return None; }
        // The middle of a far part can have passed right through a thin leaf.
        let d = p.at - joint;
        let n = (d.len() / (DOOR_SIDE * 0.75)).ceil() as usize;
        for k in 1..n {
            let at = joint + d * (k as f32 / n as f32);
            if let Some(h) = self.room.hit(at, GRAIN * SKIN, self.root, true) {
                return Some((h, held_zones));
            }
        }
        None
    }

    fn bone(&self, i: usize, poses: &[Part], joint: V, how: R) -> Option<(Hit, u16)> {
        let b = frame(self.figure);
        let mut best = None;
        let mut zones = 0;
        for (k, &p) in poses.iter().enumerate().filter(|&(k, _)| b.of[k] as usize == i && !self.shape.slots[k].is_empty()) {
            let p = if how == R::ID { p } else { turn(p, joint, how) };
            if let Some((h, z)) = self.part(k, p, if i == 0 { p.at } else { joint }) {
                zones |= z;
                if best.is_none_or(|q: Hit| h.by.len() > q.by.len()) { best = Some(h); }
            }
        }
        best.map(|h| (h, zones))
    }
}

impl Mob {
    /// The pose shared by grains, hurtboxes and muscle targets. Returns the zones stopped by the room.
    pub fn stand_on(&self, floor: &Floor, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> u16 {
        self.stand(ahead, out, spare);
        let x = self.px + (self.x - self.px) * ahead;
        let y = self.py + (self.y - self.py) * ahead;
        let z = if floor.tall { self.pz + (self.z - self.pz) * ahead } else { floor.ground_at(x, y) };
        let rise = V(0., 0., z);
        let f = self.figure();
        let shape = shape(f);
        let mut b = Bounds::empty();
        for (i, (&p, &bounds)) in out.iter().zip(&shape.bounds).enumerate() {
            if shape.slots[i].is_empty() { continue; }
            let bounds = bounds.posed(p);
            b.add(bounds.low + rise);
            b.add(bounds.high + rise);
        }
        let room = Room::of(floor, Bounds { low: b.low - V(FIT_MARGIN, FIT_MARGIN, FIT_MARGIN), high: b.high + V(FIT_MARGIN, FIT_MARGIN, FIT_MARGIN) });
        if !room.near(b) { return 0; }

        let fit = Fitting { room, figure: f, shape, body: &self.body, root: V(x, y, z + self.h) };
        for p in out.iter_mut() { p.at = p.at + rise; }
        let frame = frame(f);
        let plan = plan(f);
        let mut stopped = 0;
        let mut least = f32::MAX;
        let best = &mut spare[0];
        for pass in 0..=FITS {
            let mut give = None;
            for (i, bone) in frame.bones.iter().enumerate() {
                let joint = if bone.joint.is_empty() { out[bone.lead as usize].at } else {
                    let at = |s: u16| { let s = &plan.slots[s as usize]; out[s.part as usize].put(s.at) };
                    bone.joint.iter().fold(V::default(), |p, &(a, b)| p + at(a) + at(b)) * (0.5 / bone.joint.len() as f32)
                };
                let Some((hit, z)) = fit.bone(i, out, joint, R::ID) else { continue };
                stopped |= z;
                let arm = hit.at - joint;
                let axis = arm.cross(hit.by).norm();
                let mut clear = None;
                if bone.on.is_some() {
                    let axes = [axis, R::ID.2, -R::ID.2, R::ID.0, -R::ID.0, R::ID.1, -R::ID.1];
                    let parent = &frame.bones[bone.on.unwrap()];
                    let old = gem_matter::bones::square(out[bone.lead as usize].turn);
                    let base = gem_matter::bones::square(out[parent.lead as usize].turn);
                    let (least, most) = crate::tumble::limits(bone, parent, base, old);
                    'find: for a in BENDS { for axis in axes.into_iter().filter(|a| a.len() > 0.5) {
                        let how = rot(axis, a);
                        let bend = crate::tumble::bend(bone, parent, base, how.then(old)).0;
                        if bend < least || bend > most || fit.bone(i, out, joint, how).is_some() { continue; }
                        clear = Some(how);
                        break 'find;
                    } }
                }
                if let Some(how) = clear {
                    for (p, &k) in out.iter_mut().zip(&frame.of) {
                        let mut k = k as usize;
                        while k > i { let Some(on) = frame.bones[k].on else { break }; k = on; }
                        if k == i { *p = turn(*p, joint, how); }
                    }
                } else if give.is_none_or(|by: V| hit.by.len() > by.len()) { give = Some(hit.by); }
            }
            let Some(by) = give else { break };
            let depth = by.len();
            if depth < least { least = depth; best.clone_from(out); }
            if pass == FITS { out.clone_from(best); break; }
            for p in out.iter_mut() { p.at = p.at + by + by.norm() * GAP; }
        }
        for p in out.iter_mut() { p.at = p.at - rise; }
        stopped & ((1 << Zone::COUNT) - 1)
    }
}
