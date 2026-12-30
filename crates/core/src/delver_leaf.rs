//! An upright delver's movement cylinder meets the surviving grains of a door.

use super::{Bounds, GAP, Placed, Room};
use crate::doors::{Leaf, placement};
use crate::map::{Door, Floor};
use crate::nav::{self, Point};
use crate::state::World;
use crate::tuning::{PLAYER_R, crowd::SEAM, wall_pose::{EASES_PAST, EASE_TRIES, STOPPED}};
use gem_matter::same::{Alike, Same};
use gem_matter::{V, yaw};
use std::ops::Range;

pub(super) const RADIUS: f32 = PLAYER_R - SEAM;

fn plane(v: V) -> V { V(v.0, v.1, 0.) }

fn lane(from: V, to: V, height: f32, radius: f32) -> Bounds {
    let mut bounds = Bounds::along(from, to, radius);
    bounds.low.2 = from.2;
    bounds.high.2 = from.2 + height;
    bounds
}

impl Placed<'_> {
    fn upright(&self) -> bool {
        let turn = self.part.turn;
        turn.0.2 == 0. && turn.1.2 == 0. && turn.2 == V(0., 0., 1.)
    }

    fn delver_grains(&self, from: V, to: V, height: f32, radius: f32) -> impl Iterator<Item = Bounds> + '_ {
        let lane = lane(from, to, height, radius);
        self.grains.near(lane).filter_map(|(i, b)| self.grain(i, b)).filter_map(move |mut grain| {
            if !lane.overlaps(grain) { return None; }
            (grain.low.2, grain.high.2) = (-1., 1.);
            Some(grain)
        })
    }

    pub(super) fn stops_delver(&self, at: V, height: f32, radius: f32) -> bool {
        if at.2 >= self.roof || !self.bounds.overlaps(lane(at, at, height, radius)) { return false; }
        if !self.upright() { return super::delver_tilt::stops(self, at, height, radius); }
        let foot = self.part.turn.back(at - self.part.at);
        let center = plane(foot);
        self.delver_grains(foot, foot, height, radius).any(|grain| {
            let miss = center - grain.nearest(center);
            miss.dot(miss) < radius * radius
        })
    }

    fn delver_travel(&self, from: V, to: V, height: f32, until: f32) -> f32 {
        if until <= 0. || from.2 >= self.roof || !self.bounds.overlaps(lane(from, from.lerp(to, until), height, RADIUS)) { return until; }
        if !self.upright() { return super::delver_tilt::travel(self, from, to, height, RADIUS, until); }
        let a = self.part.turn.back(from - self.part.at);
        let b = self.part.turn.back(to - self.part.at);
        let (start, end) = (plane(a), plane(b));
        let mut clear = until;
        for grain in self.delver_grains(a, a.lerp(b, until), height, RADIUS) {
            if let Some(hit) = grain.crosses(start, end, RADIUS, clear) { clear = hit.at; }
        }
        clear
    }
}

struct Panel { origin: V, normal: V, parts: Range<usize> }

impl Panel {
    fn leaves(&self, from: V, to: V) -> bool {
        let by = to - from;
        let away = self.normal.dot(by);
        // An imported overlap can leave through the nearer face of this leaf.
        // Orthogonal or inward motion still meets the boards.
        let side = self.normal.dot(from - self.origin);
        away != 0. && side * away >= 0. && away.abs() * 2f32.sqrt() + SEAM >= by.len()
    }
}

fn doors<'a>(f: &'a Floor, leaves: &'a [Leaf], bounds: Bounds, note: impl FnMut(&Door, Range<usize>)) -> Room<'a> {
    let mut room = Room { f, placed: vec![], shaped: vec![], tile_boxes: None };
    room.place_doors(leaves, None, bounds, &mut vec![], None, note);
    room
}

pub(crate) fn delver_fits(f: &Floor, leaves: &[Leaf], at: V, head: f32) -> bool {
    if f.doors.is_empty() { return true; }
    !doors(f, leaves, lane(at, at, head, RADIUS), |_, _| {}).placed.iter().any(|leaf| leaf.stops_delver(at, head, RADIUS))
}

/// Sweep the leading face of a vertically moving delver through the attached door grains.
pub(crate) fn delver_vertical(f: &Floor, leaves: &[Leaf], at: V, to: f32, head: f32) -> Option<f32> {
    if f.doors.is_empty() || at.2 == to { return None; }
    let rising = to > at.2;
    let span = |z: f32| if rising { (at.2 + head, z - at.2) } else { (z, at.2 - z) };
    let (bottom, height) = span(to);
    let bottom = V(at.0, at.1, bottom);
    let room = doors(f, leaves, lane(bottom, bottom, height, RADIUS), |_, _| {});
    let meets = |z: f32| {
        let (bottom, height) = span(z);
        height > 0. && room.placed.iter().any(|leaf| leaf.stops_delver(V(at.0, at.1, bottom), height, RADIUS))
    };
    if !meets(to) { return None; }
    // Each probe grows from the same starting plane, retaining thin surfaces that
    // a test of the final cylinder alone could skip.
    let (mut clear, mut blocked) = (at.2, to);
    while (blocked - clear).abs() > GAP * 0.25 {
        let mid = clear + (blocked - clear) * 0.5;
        if mid == clear || mid == blocked { break; }
        if meets(mid) { blocked = mid; } else { clear = mid; }
    }
    Some(clear)
}

impl World {
    /// Horizontal motion of the seated delver, including externally applied pushes.
    pub(crate) fn slide_player(&mut self, z: f32, dx: f32, dy: f32, careful: bool) -> bool {
        let seat = self.seated();
        let p = &mut self.player;
        let (x, y, hit) = slide_delver(&self.floor, &self.building.leaves, (p.x, p.y, p.z), z, dx, dy, p.headroom(), &self.sim.walk, careful, &mut self.sim.delver_motion.tracks[seat]);
        (p.x, p.y) = (x, y);
        hit
    }
}

fn slide_delver(f: &Floor, leaves: &[Leaf], at: Point, probe: f32, dx: f32, dy: f32, head: f32, blocked: &[bool], careful: bool, path: &mut crate::delver_path::Track) -> (f32, f32, bool) {
    let (x, y, z) = at;
    let at = (x, y, probe);
    if dx == 0. && dy == 0. {
        return nav::slide_at(f, at, dx, dy, PLAYER_R, head, blocked, careful);
    }
    let from = V(at.0, at.1, at.2);
    // Room enough to look beside a leaf that is in the way, and a little past it.
    let mut bounds = Bounds::along(from, from + V(dx, dy, 0.), PLAYER_R + 2. * EASES_PAST);
    // Terrain can change the delver's height between successive axis steps.
    (bounds.low.2, bounds.high.2) = (f32::MIN, f32::MAX);
    let mut panels = vec![];
    let room = doors(f, leaves, bounds, |door, parts| {
        let (origin, face) = placement(f, door, door.open);
        panels.push(Panel { origin, normal: yaw(face).0, parts });
    });
    // Where a step from there ends, whether anything stopped it, and whether that was a leaf.
    let goes = |at: Point, dx: f32, dy: f32, mut path: Option<&mut crate::delver_path::Track>| {
        let mut caught = false;
        let (x, y, hit) = nav::slide_at_with(f, at, dx, dy, PLAYER_R, head, blocked, careful, |a, b| {
            let (from, to) = (V(a.0, a.1, a.2), V(b.0, b.1, b.2));
            let mut stop = 1.;
            for panel in &panels {
                let parts = &room.placed[panel.parts.clone()];
                if panel.leaves(from, to) && parts.iter().any(|leaf| leaf.stops_delver(from, head, RADIUS)) { continue; }
                stop = parts.iter().fold(stop, |until, leaf| leaf.delver_travel(from, to, head, until));
            }
            caught |= stop < 1.;
            let accepted = if stop == 1. { b } else {
                let at = from.lerp(to, (stop - GAP / (to - from).len()).larger(0.));
                (at.0, at.1, at.2)
            };
            if let Some(path) = path.as_deref_mut() { path.leg((a.0, a.1, z), (accepted.0, accepted.1, z)); }
            accepted
        });
        (x, y, hit, caught)
    };
    let (x1, y1, hit, caught) = goes(at, dx, dy, Some(&mut *path));
    let length = dx.hypotenuse(dy);
    let ahead = V(dx / length, dy / length, 0.);
    if !caught || (x1 - x) * ahead.0 + (y1 - y) * ahead.1 >= length * STOPPED { return (x1, y1, hit); }
    // The shoulder has caught on the edge of a leaf. If there is a way past close beside it, that is where the step goes.
    let here = (x1, y1, probe);
    let far = length.larger(EASES_PAST);
    // A step goes along one axis and then along the other. Where the corner of the leaf is in the way of the one, the other goes first.
    let aside = |sx: f32, sy: f32, other: bool, mut path: Option<&mut crate::delver_path::Track>| {
        if !other { return goes(here, sx, sy, path); }
        let (x, y, hit, caught) = goes(here, 0., sy, path.as_deref_mut());
        let (x, y, hits, catches) = goes((x, y, probe), sx, 0., path);
        (x, y, hit || hits, caught || catches)
    };
    for k in 1..=EASE_TRIES { for side in [1., -1.] { for other in [false, true] {
        let shift = EASES_PAST * k as f32 / EASE_TRIES as f32;
        let (sx, sy) = (-ahead.1 * side, ahead.0 * side);
        let (bx, by, _, snags) = aside(sx * shift, sy * shift, other, None);
        if snags || (bx - x1 - sx * shift).hypotenuse(by - y1 - sy * shift) > GAP { continue; }
        let (cx, cy, _, snags) = goes((bx, by, probe), ahead.0 * far, ahead.1 * far, None);
        if snags || (cx - bx) * ahead.0 + (cy - by) * ahead.1 < length * STOPPED { continue; }
        let step = shift.smaller(length);
        let (x2, y2, ..) = aside(sx * step, sy * step, other, Some(&mut *path));
        return (x2, y2, true);
    } } }
    (x1, y1, hit)
}
