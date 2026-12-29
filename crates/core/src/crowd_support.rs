//! What a falling creature meets before it meets the ground.

use super::{Meeting, Standing, Step, Volume, edges};
use crate::blows::through_delver;
use crate::state::{Mob, World};
use crate::tuning::{PLAYER_R, crowd::SEAM, falls::BEARS_UP};
use crate::wall_pose::{Room, breadth, clusters};
use gem_matter::same::{Alike, Same};
use gem_matter::{V, Zone, plan};

#[derive(Clone, Copy)]
pub(crate) enum Bearing { Alive(usize), Rest(usize), Delver(usize) }

impl Volume {
    /// A vertical sweep meets the first face which can hold weight from above.
    fn bears(&self, b: &Self, lift: f32, fall: f32) -> Option<Meeting> {
        let at = self.at + V(0., 0., lift);
        let start = b.at - at;
        let reach = self.reach + b.reach + fall;
        if start.dot(start) > reach * reach { return None; }
        let mut enters = -f32::MAX;
        let mut leaves = 1.;
        let mut n = V::default();
        let cross = self.edges.into_iter().flat_map(|x| b.edges.map(|y| x.cross(y)));
        for axis in self.faces.into_iter().chain(b.faces).chain(cross) {
            let span = axis.len();
            if span <= SEAM { continue; }
            let axis = axis * (1. / span);
            let wide = self.width(axis) + b.width(axis);
            let was = start.dot(axis);
            if axis.2.abs() <= SEAM {
                if was.abs() >= wide { return None; }
                continue;
            }
            let by = -fall * axis.2;
            let a = (was - wide) / by;
            let b = (was + wide) / by;
            let enter = a.smaller(b);
            if enter > enters { (enters, n) = (enter, axis * by.signum()); }
            leaves = leaves.smaller(a.larger(b));
            if enters > leaves || leaves < 0. { return None; }
        }
        if enters < -SEAM || n.2 > -BEARS_UP { return None; }
        let time = enters.larger(0.);
        let at = (at + V(0., 0., -fall * time) + b.at + n * (self.width(n) - b.width(n))) * 0.5;
        Some(Meeting { at, n, time, deep: 0. })
    }
}

impl Standing {
    /// Whether this fitted body will meet a face of the other within the gravity pass's settling sweep.
    pub(super) fn settles_on(&self, lower: &Self, lift: f32, reach: f32) -> bool {
        self.parts.iter().flatten().any(|a| lower.parts.iter().flatten().any(|b| a.bears(b, lift, lift + reach).is_some()))
    }
}

impl World {
    pub(crate) fn crowd_support(&self, mobs: &[Mob], i: usize, lift: f32, down: f32, unborne: &[bool]) -> Option<(Bearing, Meeting)> {
        let a = &mobs[i];
        let sa = Step::of(i, a);
        let mut pose = Vec::new();
        let mut spare = [const { Vec::new() }; 2];
        let mut body = None;
        let mut first: Option<(Bearing, Meeting, u32)> = None;
        let mut meet = |who, id: u32, parts: &[Option<Volume>]| {
            let a = body.get_or_insert_with(|| Standing::of(self, a, &mut pose, &mut spare));
            for x in a.parts.iter().flatten() { for y in parts.iter().flatten() {
                let Some(m) = x.bears(y, lift, down + lift) else { continue };
                if first.is_none_or(|(_, p, before)| m.time.against(&p.time).then_with(|| id.cmp(&before)).is_lt()) { first = Some((who, m, id)); }
            } }
        };
        let mut pose = Vec::new();
        let mut spare = [const { Vec::new() }; 2];
        for (j, b) in mobs.iter().enumerate() {
            if j == i || unborne.get(j).copied().unwrap_or(false) || !b.fightable() || b.flies() || b.falling() || b.z >= a.z || !sa.close(&Step::of(j, b), a, b, V::default()) { continue; }
            let b_pose = Standing::of(self, b, &mut pose, &mut spare);
            meet(Bearing::Alive(j), b.id, &b_pose.parts);
        }
        for (j, b) in self.lost.iter().enumerate() {
            if !b.rests || b.limp.is_none() { continue; }
            let p = plan(b.figure);
            let (wide, tall) = p.size;
            if (a.x - b.at.0).hypotenuse(a.y - b.at.1) >= sa.broad + wide + tall { continue; }
            let base = V(0., 0., self.floor.ground_at(b.at.0, b.at.1));
            let parts: Vec<_> = b.parts.iter().zip(edges(b.figure)).map(|(&part, sides)| Volume::of(part, base, &b.body, p, sides)).collect();
            meet(Bearing::Rest(j), b.id, &parts);
        }
        first.map(|(who, met, _)| (who, met))
    }
}

/// The nearest point on the delver's foot or head disc, in the frame of that disc.
fn on_disc(at: V) -> V {
    let r = at.0.hypotenuse(at.1);
    V(at.0, at.1, 0.) * (PLAYER_R / r.larger(PLAYER_R))
}

/// First contact of a grain approaching a horizontal disc. At the rim it still has to meet the round grain.
fn meets_disc(from: V, to: V, radius: f32) -> Option<f32> {
    let by = to - from;
    if by.2 >= -SEAM { return None; }
    let first = through_delver(from, to, 0., radius)?;
    let last = ((radius * BEARS_UP - from.2) / by.2).smaller(1.);
    if first > last { return None; }
    let distance = |t| { let at = from + by * t; at - on_disc(at) };
    let square = |t| { let d = distance(t); d.dot(d) };
    let r2 = radius * radius;
    let d2 = square(first);
    if first <= SEAM && d2 < r2 - SEAM * SEAM { return None; }
    if d2 <= r2 + SEAM * SEAM { return Some(first); }
    // Squared distance to a disc is convex along the sweep. Find where it stops decreasing, then its first crossing.
    let mut lo = first;
    let mut hi = last;
    for _ in 0..f32::MANTISSA_DIGITS / 2 {
        let t = (lo + hi) * 0.5;
        if distance(t).dot(by) < 0. { lo = t; } else { hi = t; }
    }
    if square(hi) > r2 + SEAM * SEAM { return None; }
    lo = first;
    for _ in 0..f32::MANTISSA_DIGITS / 2 {
        let t = (lo + hi) * 0.5;
        if square(t) > r2 { lo = t; } else { hi = t; }
    }
    Some(hi)
}

impl World {
    /// A delver falls onto the attached grains of the creature, whose step comes after the delver's.
    pub(crate) fn player_bearing(&self, cap: [V; 2]) -> Option<(usize, Meeting)> {
        self.mobs.iter().enumerate().filter(|(_, m)| m.fightable() && !m.flies() && !m.falling())
            .filter_map(|(i, m)| self.body_meets_cap(m, cap, [V::default(); 2], true, false).map(|met| (i, met)))
            .min_by(|(i, a), (j, b)| a.time.against(&b.time).then_with(|| self.mobs[*i].id.cmp(&self.mobs[*j].id)))
    }

    /// A creature comes down where a delver has already moved. Only the delver whose body it meets carries it.
    pub(crate) fn delver_bearing(&self, m: &Mob, lift: f32, down: f32) -> Option<(usize, Meeting)> {
        let shifts = [V(0., 0., lift), V(0., 0., -down)];
        self.everybody().filter(|(_, p)| p.stands() && p.vz == 0. && !p.motion.swim && !p.climbing())
            .filter_map(|(seat, p)| {
                let top = V(p.x, p.y, p.z + p.headroom());
                self.body_meets_cap(m, [top; 2], shifts, false, lift == 0.).map(|met| (seat, met))
            }).min_by(|(i, a), (j, b)| a.time.against(&b.time).then_with(|| i.cmp(j)))
    }

    fn body_meets_cap(&self, m: &Mob, cap: [V; 2], shifts: [V; 2], delver_down: bool, swept: bool) -> Option<Meeting> {
        let f = m.figure();
        let p = plan(f);
        let (wide, tall) = p.size;
        let middle = V(m.x, m.y, m.h + tall * 0.5);
        let reach = (wide + tall).larger(m.limp.iter().flat_map(|l| &l.limbs).filter(|l| l.mass > 0.)
            .map(|l| (l.at - middle).len() + l.round.sqrt() * 2.).fold(0., Alike::larger));
        let (x, y) = if swept { (m.px, m.py) } else { (m.x, m.y) };
        let base = [V(0., 0., if self.floor.tall { m.z } else { self.floor.ground_at(x, y) }),
            V(0., 0., if self.floor.tall { m.z } else { self.floor.ground_at(m.x, m.y) })];
        let relative = |at: V, i: usize| { let d = at + base[i] + shifts[i] - cap[i]; V(d.0, d.1, if delver_down { -d.2 } else { d.2 }) };
        through_delver(relative(V(x, y, middle.2), 0), relative(middle, 1), 0., reach)?;
        let (mut was, mut now, mut spare) = (Vec::new(), Vec::new(), Default::default());
        m.stand_in(self, 1., &mut now, &mut spare);
        if swept { m.stand_in(self, 0., &mut was, &mut spare); } else { was.clone_from(&now); }
        let mut first: Option<Meeting> = None;
        let mut room = None;
        for ((a, b), groups) in was.iter().zip(&now).zip(clusters(f)) {
            let scale = breadth(a).larger(breadth(b));
            for group in groups {
                let r = group.reach * scale;
                if through_delver(relative(a.put(group.at), 0), relative(b.put(group.at), 1), 0., r).is_none() { continue; }
                for &i in &group.slots {
                    let s = &p.slots[i];
                    if s.thin || s.zone == Zone::Held || s.zone == Zone::Loose && !s.plate() || m.body.skin.get(i).is_some_and(|g| !g.held) { continue; }
                    let r = p.grain * s.big * scale * 0.5;
                    let (u, v) = (relative(a.put(s.at), 0), relative(b.put(s.at), 1));
                    let Some(t) = meets_disc(u, v, r) else { continue };
                    if first.is_some_and(|met| t >= met.time) { continue; }
                    let d = u.lerp(v, t);
                    let near = on_disc(d);
                    let base = cap[0].lerp(cap[1], t);
                    let grain = base + V(d.0, d.1, if delver_down { -d.2 } else { d.2 });
                    let point = base + near;
                    let room = room.get_or_insert_with(|| Room::around_world(self, point, reach + (cap[1] - cap[0]).len()));
                    if room.sweep(point, grain, 0.).is_some() || room.shut(grain, r) { continue; }
                    let n = if delver_down { grain - point } else { point - grain };
                    first = Some(Meeting { at: point, n: n.norm(), time: t, deep: 0. });
                }
            }
        }
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cap_only_catches_a_grain_coming_down_on_its_disc() {
        let r = gem_matter::GRAIN;
        let top = V(0., 0., 2. * r);
        let under = V(0., 0., -r);
        let met = meets_disc(top, under, r).expect("the grain lands on the disc");
        assert!((met - 1. / 3.).abs() < SEAM);
        assert!(meets_disc(under, top, r).is_none());
        let rim = V(PLAYER_R + r * 0.95, 0., 0.);
        assert!(meets_disc(top + rim, under + rim, r).is_none());
    }
}
