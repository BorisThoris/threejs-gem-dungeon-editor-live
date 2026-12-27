//! How two creatures meet at the parts they put in one another's way.

use std::sync::OnceLock;
use crate::ether::Body;
use crate::state::{Mob, Mode, World};
use crate::tuning::{DT, crowd::*};
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, Part, V, Zone, plan};

#[path = "delver_contact.rs"] mod delver_contact;
#[path = "crowd_support.rs"] mod support;
pub(crate) use support::Bearing;
#[path = "crowd_turns.rs"] mod turns;
pub(crate) use turns::CrowdBefore;
pub(crate) use turns::current::{CurrentHit, CurrentPeers, CurrentPose};

type Edges = [Vec<u16>; 6];

fn edge(p: &gem_matter::Plan, i: u16, k: usize) -> f32 {
    let s = &p.slots[i as usize];
    let r = p.grain * s.big * 0.5;
    [s.at.0, s.at.1, s.at.2][k % 3] + if k < 3 { -r } else { r }
}

/// Of the places on each part, the ones farthest out in each direction come first.
fn edges(f: Figure) -> &'static [Edges] {
    static ALL: [OnceLock<Vec<Edges>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let p = plan(f);
        let mut edges = vec![[const { Vec::new() }; 6]; p.parts];
        for (i, s) in p.slots.iter().enumerate() {
            if s.thin || s.zone == Zone::Held || s.zone == Zone::Loose && !s.plate() { continue; }
            let i = u16::try_from(i).expect("a blueprint has fewer than 65536 places");
            for side in &mut edges[s.part as usize] { side.push(i); }
        }
        for part in &mut edges {
            for (k, side) in part.iter_mut().enumerate() {
                side.sort_by(|&a, &b| {
                    let (a, b) = (edge(p, a, k), edge(p, b, k));
                    if k < 3 { a.against(&b) } else { b.against(&a) }
                });
            }
        }
        edges
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(13, make), None => ALL[f as usize].get_or_init(make) }
}

/// The box carried by a part, with the half edges in the same frame the grains are in.
#[derive(Clone, Copy)]
struct Volume { part: Part, local: V, half: V, at: V, edges: [V; 3], faces: [V; 3], extent: V, reach: f32 }

#[derive(Clone, Copy)]
pub(crate) struct Meeting { pub at: V, pub n: V, pub time: f32, pub deep: f32 }

#[path = "crowd_refit.rs"]
mod refit;

impl Volume {
    fn of(part: Part, base: V, body: &Body, p: &gem_matter::Plan, sides: &Edges) -> Option<Self> {
        let end = |k: usize| sides[k].iter().copied().find(|i| body.skin.get(*i as usize).is_none_or(|s| s.held)).map(|i| edge(p, i, k));
        let lo = V(end(0)?, end(1)?, end(2)?);
        let hi = V(end(3)?, end(4)?, end(5)?);
        let mut v = Self::new(part, (lo + hi) * 0.5, (hi - lo) * 0.5);
        v.at = v.at + base;
        v.part.at = v.part.at + base;
        Some(v)
    }

    fn new(part: Part, local: V, half: V) -> Self {
        let [a, b, c] = [part.turn.0, part.turn.1, part.turn.2];
        let edges = [a * half.0, b * half.1, c * half.2];
        let faces = [b.cross(c), c.cross(a), a.cross(b)];
        let extent = edges.into_iter().fold(V::default(), |size, e| size + V(e.0.abs(), e.1.abs(), e.2.abs()));
        let reach = edges.iter().map(|a| a.len()).sum();
        Self { part, local, half, at: part.put(local), edges, faces, extent, reach }
    }

    fn width(&self, n: V) -> f32 {
        let [a, b, c] = self.edges;
        a.dot(n).abs() + b.dot(n).abs() + c.dot(n).abs()
    }

    /// Bounds for the whole turn about the moving part origin, including its off-centre grains.
    fn turn_extent(&self, next: &Self) -> V {
        let basis = |p: &Part| [p.turn.0, p.turn.1, p.turn.2];
        let axes = basis(&self.part).into_iter().zip(basis(&next.part));
        let along_chords = axes.clone().all(|(a, b)| a.dot(b) > 0.);
        let edge = |from: f32, to: f32, half: f32, other: f32| (from.abs() + half).larger(to.abs() + other);
        let local = [edge(self.local.0, next.local.0, self.half.0, next.half.0),
            edge(self.local.1, next.local.1, self.half.1, next.half.1),
            edge(self.local.2, next.local.2, self.half.2, next.half.2)];
        axes.zip(local).fold(V::default(), |sum, ((a, b), local)| {
            if along_chords && a == b { return sum + V(a.0.abs(), a.1.abs(), a.2.abs()) * local; }
            let (na, nb) = (a.len(), b.len());
            let length = na.larger(nb);
            let mut extent = V(1., 1., 1.);
            if along_chords && na > SEAM && nb > SEAM {
                let (a, b) = (a * (1. / na), b * (1. / nb));
                // Unit endpoints make a chord whose closest point to the origin is its midpoint.
                let stretch = 1. / ((1. + a.dot(b).clamp(0., 1.)) * 0.5).sqrt();
                let wide = |x: f32, y: f32| (x.abs().larger(y.abs()) * stretch).smaller(1.);
                extent = V(wide(a.0, b.0), wide(a.1, b.1), wide(a.2, b.2));
            }
            sum + extent * (length * local)
        })
    }

    /// The separating planes of two boxes also say when the parts first touched over a step.
    fn meets(&self, b: &Self, a_shift: V, b_shift: V, travel: V, way: V, levels: bool) -> Option<Meeting> {
        let (a_at, b_at) = (self.at + a_shift, b.at + b_shift);
        let delta = b_at - a_at;
        let start = delta + travel;
        let extent = self.extent + b.extent;
        if !crosses_bound(start.0, delta.0, extent.0) || !crosses_bound(start.1, delta.1, extent.1)
            || !crosses_bound(start.2, delta.2, extent.2) { return None; }
        let reach = self.reach + b.reach + travel.len();
        if delta.dot(delta) > reach * reach { return None; }
        let mut enters = -f32::MAX;
        let mut leaves = 1.;
        let mut first = V::default();
        let mut nearest = V::default();
        let mut depth = f32::MAX;
        let mut up = f32::MAX;
        let mut overlaps = true;
        let cross = self.edges.into_iter().flat_map(|x| b.edges.map(|y| x.cross(y)));
        for axis in self.faces.into_iter().chain(b.faces).chain(cross) {
            let span = axis.len();
            if span <= SEAM { continue; }
            let axis = axis * (1. / span);
            let wide = self.width(axis) + b.width(axis);
            let now = delta.dot(axis);
            let was = start.dot(axis);
            let by = travel.dot(axis);
            let left = wide - now.abs();
            overlaps &= left > 0.;
            if levels && axis.2.abs() >= crate::tuning::falls::BEARS_UP { up = up.smaller(left / axis.2.abs()); }
            let flat = V(axis.0, axis.1, 0.);
            let flatness = flat.len();
            if flatness > SEAM && left / flatness < depth {
                let sense = if now.abs() > SEAM { now } else { way.dot(flat) };
                nearest = flat * (sense.signum() / flatness);
                depth = left / flatness;
            }
            if by.abs() < SEAM {
                if was.abs() >= wide { return None; }
                continue;
            }
            let a = (was - wide) / by;
            let b = (was + wide) / by;
            let enter = a.smaller(b);
            if enter > enters {
                enters = enter;
                first = flat.norm() * by.signum();
            }
            leaves = leaves.smaller(a.larger(b));
            if enters > leaves || leaves < 0. { return None; }
        }
        // Leave a shallow standing contact to the solver that can move bodies up and down.
        let (n, time, deep) = if enters >= 0. && first.len() > SEAM {
            (first, enters, travel.dot(first).larger(0.) * (1. - enters))
        } else if overlaps && nearest.len() > SEAM && depth < up {
            (nearest, 0., depth)
        } else { return None };
        let at = (a_at + b_at + n * (self.width(n) - b.width(n))) * 0.5;
        Some(Meeting { at, n, time, deep })
    }

    /// Whether a pair that starts clear overlaps later during their relative straight-line travel.
    fn crosses_in_transit(&self, b: &Self, travel: V) -> bool {
        let start = b.at - self.at;
        let end = start - travel;
        let extent = self.extent + b.extent;
        if !crosses_bound(start.0, end.0, extent.0) || !crosses_bound(start.1, end.1, extent.1)
            || !crosses_bound(start.2, end.2, extent.2) { return false; }
        let cross = self.edges.into_iter().flat_map(|x| b.edges.map(|y| x.cross(y)));
        let (mut enter, mut exit) = (0., 1.);
        let mut clear = false;
        for axis in self.faces.into_iter().chain(b.faces).chain(cross) {
            let span = axis.len();
            if span <= SEAM { continue; }
            let n = axis * (1. / span);
            let wide = self.width(n) + b.width(n) - SEAM;
            if wide <= 0. { return false; }
            let was = start.dot(n);
            let by = travel.dot(n);
            clear |= was.abs() >= wide;
            if by.abs() <= SEAM {
                if was.abs() >= wide { return false; }
                continue;
            }
            let a = (was - wide) / by;
            let b = (was + wide) / by;
            enter = enter.larger(a.smaller(b));
            exit = exit.smaller(a.larger(b));
            if enter >= exit { return false; }
        }
        clear
    }
}

/// A translating box cannot touch if its projected span stays clear for the whole step.
fn crosses_bound(from: f32, to: f32, extent: f32) -> bool {
    from.smaller(to) <= extent + SEAM && from.larger(to) >= -extent - SEAM
}

/// The collision volumes follow the fitted pose and the attached grains. A body can be flat or missing a part.
#[derive(Clone)]
struct Standing { parts: Vec<Option<Volume>>, center: V, reach: (f32, f32) }
impl Standing {
    fn of(world: &World, m: &Mob, pose: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) -> Self {
        m.stand_in(world, 1., pose, spare);
        let floor = &world.floor;
        let base = V(0., 0., if floor.tall { m.z } else { floor.ground_at(m.x, m.y) });
        Self::from_parts(m, V(m.x, m.y, base.2), pose)
    }

    fn set_pose(&mut self, pose: &[Part]) {
        let rise = V(0., 0., self.center.2);
        for (&part, v) in pose.iter().zip(&mut self.parts) {
            if let Some(body) = v { *body = Volume::new(Part { at: part.at + rise, ..part }, body.local, body.half); }
        }
    }

    fn from_parts(m: &Mob, center: V, pose: &[Part]) -> Self {
        let f = m.figure();
        let p = plan(f);
        let base = V(0., 0., center.2);
        let parts: Vec<_> = pose.iter().zip(edges(f)).map(|(&part, sides)| Volume::of(part, base, &m.body, p, sides)).collect();
        let reach = parts.iter().flatten().fold((0f32, 0f32), |(x, y), v| {
            let at = v.at - center;
            (x.larger(at.0.abs() + v.extent.0), y.larger(at.1.abs() + v.extent.1))
        });
        Self { parts, center, reach }
    }

    fn neighbors(&self, b: &Self, gap: V) -> bool {
        gap.0.abs() <= self.reach.0 + b.reach.0 + CHAIN_MARGIN && gap.1.abs() <= self.reach.1 + b.reach.1 + CHAIN_MARGIN
    }

    fn meets(&self, b: &Self, a: &Mob, other: &Mob, motion: V, flying: bool, tall: bool) -> Option<Meeting> {
        self.meets_with_rise(b, a, other, motion, flying, tall, 0.)
    }

    fn meets_with_rise(&self, b: &Self, a: &Mob, other: &Mob, motion: V, flying: bool, tall: bool, rise: f32) -> Option<Meeting> {
        self.part_meeting(b, a, other, motion, flying, tall, rise).map(|(_, met)| met)
    }

    fn part_meeting(&self, b: &Self, a: &Mob, other: &Mob, motion: V, flying: bool, tall: bool, rise: f32) -> Option<([usize; 2], Meeting)> {
        let a_shift = V(a.x - self.center.0, a.y - self.center.1, rise);
        let b_shift = V(other.x - b.center.0, other.y - b.center.1, 0.);
        let gap = b.center + b_shift - self.center - a_shift;
        if !crosses_bound(gap.0, gap.0 + motion.0, self.reach.0 + b.reach.0)
            || !crosses_bound(gap.1, gap.1 + motion.1, self.reach.1 + b.reach.1) { return None; }
        let way = if gap.len() > SEAM { gap } else if motion.len() > SEAM { motion } else { V(if a.id < other.id { 1. } else { -1. }, 0., 0.) };
        let a_strikes = a.striking_parts();
        let b_strikes = &other.striking_parts();
        let b_center = b.center + b_shift;
        let reaches_peer = |x: &Volume| {
            let gap = b_center - (x.at + a_shift);
            crosses_bound(gap.0, gap.0 + motion.0, x.extent.0 + b.reach.0 + SEAM)
                && crosses_bound(gap.1, gap.1 + motion.1, x.extent.1 + b.reach.1 + SEAM)
        };
        let parts: Vec<_> = b.parts.iter().enumerate().filter(|(i, _)| flying || !b_strikes(*i)).filter_map(|(i, v)| Some((i, v.as_ref()?))).collect();
        let levels = tall && !flying && (self.center.2 - b.center.2).abs() > SEAM;
        self.parts.iter().enumerate().filter(|(i, _)| flying || !a_strikes(*i)).filter_map(|(i, v)| {
            let v = v.as_ref()?;
            reaches_peer(v).then_some((i, v))
        }).flat_map(|(i, x)| parts.iter().filter_map(move |&(j, y)| Some(([i, j], x.meets(y, a_shift, b_shift, motion, way, levels)?))))
            .filter(|(_, m)| !flying || motion.dot(m.n) > SEAM)
            .min_by(|(_, a), (_, b)| if flying { a.time.against(&b.time).then_with(|| b.deep.against(&a.deep)) } else { b.deep.against(&a.deep) })
    }
}

struct Step { k: usize, by: V, broad: f32, radius: f32, body: Option<Standing> }
impl Step {
    fn of(k: usize, m: &Mob) -> Self {
        let (wide, tall) = plan(m.figure()).size;
        Self { k, by: V(m.x - m.px, m.y - m.py, 0.), broad: wide + tall, radius: (wide * 0.5).clamp(RADIUS.0, RADIUS.1), body: None }
    }
    fn close(&self, b: &Self, a: &Mob, other: &Mob, motion: V) -> bool {
        let d = V(other.x - a.x, other.y - a.y, 0.);
        let reach = self.broad + b.broad + motion.len();
        d.dot(d) < reach * reach
    }
}

/// A pair's last known relative position, including the space it just made.
struct Link { a: usize, b: usize, gap: V }

fn roots(a: &Mob, b: &Mob) -> V { V(b.x - a.x, b.y - a.y, 0.) }

impl World {
    pub(crate) fn crowd_step(&mut self, mobs: &mut [Mob], before: &mut CrowdBefore) {
        // The throw already carries motion through the same contact test in flung_step.
        let mut people: Vec<_> = mobs.iter().enumerate().filter(|(_, m)| m.fightable() && m.flung == (0., 0.)).map(|(i, m)| Step::of(i, m)).collect();
        let mut pose = std::mem::take(&mut self.sim.pose);
        let mut spare = std::mem::take(&mut self.sim.spare);
        let mut links = vec![];
        let has_chain = people.len() > 2;
        for i in 0..people.len() {
            let (left, right) = people.split_at_mut(i + 1);
            let a = &mut left[i];
            for (j, b) in right.iter_mut().enumerate() {
                let (left, right) = mobs.split_at_mut(b.k);
                let (one, other) = (&mut left[a.k], &mut right[0]);
                let motion = a.by - b.by;
                if !a.close(b, one, other, motion) { continue; }
                let sa = a.body.get_or_insert_with(|| Standing::of(self, one, &mut pose, &mut spare));
                let sb = b.body.get_or_insert_with(|| Standing::of(self, other, &mut pose, &mut spare));
                if let Some(met) = sa.meets(sb, one, other, motion, false, self.floor.tall) {
                    let closing = motion.dot(met.n).larger(0.);
                    if self.crowd_pair(one, other, a.radius, b.radius, closing, met) {
                        before.remember_resolution(one.id, other.id);
                    }
                }
                let gap = roots(one, other);
                if has_chain && sa.neighbors(sb, gap) { links.push(Link { a: i, b: i + 1 + j, gap }); }
            }
        }
        self.crowd_chains(mobs, &people, &mut links, before);
        (self.sim.pose, self.sim.spare) = (pose, spare);
        for b in people {
            let m = &mut mobs[b.k];
            if V(m.x - m.px, m.y - m.py, 0.) == b.by { continue; }
            let did = m.act();
            m.moving = (m.x - m.px).hypotenuse(m.y - m.py) > 0.002;
            if m.act().0 != did.0 { m.leave(did); }
            self.stops_at_the_shop(m);
            m.room = self.floor.room_of(m.x, m.y);
        }
    }

    /// A later contact can push a body back into an earlier one. Revisit only the links whose relative position changed.
    fn crowd_chains(&mut self, mobs: &mut [Mob], people: &[Step], links: &mut [Link], before: &mut CrowdBefore) {
        let shifted = |link: &Link, a: &Mob, b: &Mob| { let by = roots(a, b) - link.gap; by.dot(by) > SEAM * SEAM };
        if !links.iter().any(|link| shifted(link, &mobs[people[link.a].k], &mobs[people[link.b].k])) { return; }
        links.sort_by_key(|link| {
            let (a, b) = (mobs[people[link.a].k].id, mobs[people[link.b].k].id);
            (a.smaller(b), a.larger(b))
        });
        let mut travel = vec![SEPARATE; people.len()];
        for _ in 0..CHAIN_PASSES {
            let mut moved = false;
            for link in &mut *links {
                let (a, b) = (&people[link.a], &people[link.b]);
                let (left, right) = mobs.split_at_mut(b.k);
                let (one, other) = (&mut left[a.k], &mut right[0]);
                if !shifted(link, one, other) { continue; }
                let gap = roots(one, other);
                link.gap = gap;
                let (Some(sa), Some(sb)) = (&a.body, &b.body) else { continue };
                if !sa.neighbors(sb, gap) { continue; }
                let Some(met) = sa.meets(sb, one, other, V::default(), false, self.floor.tall) else { continue };
                // This is the space left by a push already accounted for. It cannot strike anyone a second time.
                let (left, right) = travel.split_at_mut(link.b);
                let limits = [&mut left[link.a], &mut right[0]];
                if self.crowd_separates(one, other, [a.radius, b.radius], 0., met, limits) {
                    before.remember_resolution(one.id, other.id);
                    link.gap = roots(one, other);
                    moved |= (link.gap - gap).len() > SEAM;
                }
            }
            if !moved { break; }
        }
    }

    /// Whoever a thrown body first meets along the step it could make.
    pub(crate) fn crowd_impact(&self, mobs: &[Mob], i: usize, motion: V) -> Option<(usize, Meeting)> {
        let a = &mobs[i];
        let sa = Step::of(i, a);
        let mut posed = None;
        let mut pose = vec![];
        let mut spare = [vec![], vec![]];
        let speed = V(a.flung.0, a.flung.1, 0.);
        let mut first = None::<(usize, Meeting)>;
        for (j, b) in mobs.iter().enumerate() {
            if i == j || !b.fightable() || !sa.close(&Step::of(j, b), a, b, motion) { continue; }
            let sa = posed.get_or_insert_with(|| Standing::of(self, a, &mut pose, &mut spare));
            let sb = Standing::of(self, b, &mut pose, &mut spare);
            let Some(met) = sa.meets(&sb, a, b, motion, true, self.floor.tall) else { continue };
            let closing = (speed - V(b.flung.0, b.flung.1, 0.)).dot(met.n);
            if closing < crate::tuning::kick::STOPS || !self.crowd_clear(a, b, met.at.2) { continue; }
            if first.is_none_or(|(k, was)| met.time < was.time || met.time == was.time && b.id < mobs[k].id) { first = Some((j, met)); }
        }
        first
    }

    fn crowd_clear(&self, a: &Mob, b: &Mob, z: f32) -> bool { crate::nav::sees(&self.floor, (a.x, a.y, z), (b.x, b.y, z), false) }

    fn crowd_pair(&mut self, a: &mut Mob, b: &mut Mob, ar: f32, br: f32, closing: f32, met: Meeting) -> bool {
        let (mut al, mut bl) = (f32::INFINITY, f32::INFINITY);
        self.crowd_separates(a, b, [ar, br], closing, met, [&mut al, &mut bl])
    }

    fn crowd_separates(&mut self, a: &mut Mob, b: &mut Mob, [ar, br]: [f32; 2], closing: f32, met: Meeting, [al, bl]: [&mut f32; 2]) -> bool {
        let Meeting { at, n, time, deep } = met;
        if !self.crowd_clear(a, b, at.2) { return false; }
        let (wa, wb) = (self.crowd_weight(a), self.crowd_weight(b));
        if wa + wb == 0. { return false; }
        let a_takes = wa / (wa + wb);
        let b_takes = 1. - a_takes;
        let room = deep.smaller(SEPARATE + closing * YIELDS);
        let slide = |m: &mut Mob, dir: V, radius: f32, asked: f32, left: &mut f32| {
            let can = asked.smaller(*left);
            let start = V(m.x, m.y, 0.);
            let still = self.crowd_slide(m, dir, radius, can);
            if left.is_finite() { *left = (*left - (V(m.x, m.y, 0.) - start).len()).larger(0.); }
            asked - can + still
        };
        let left = slide(a, -n, ar, room * a_takes, al);
        let right = if b_takes > 0. { slide(b, n, br, room * b_takes + left, bl) } else { left };
        if a_takes > 0. { slide(a, -n, ar, right, al); }

        // A queue pressing against a wall cannot make the same impact on every step.
        if time > 0. {
            let speed = closing / DT;
            self.crowd_reel(a, at, -n, speed * a_takes);
            self.crowd_reel(b, at, n, speed * b_takes);
        }
        true
    }

    /// What a given push can move, less when a load-bearing foot grips the floor.
    pub(crate) fn crowd_weight(&self, m: &Mob) -> f32 {
        let mass = crate::kick::unmoved(m);
        if !mass.is_finite() || m.stuck > 0. { return 0.; }
        let hold = if m.grounded() && !m.falling() && m.mode != Mode::Down { m.ground_support() * self.grips(m.x, m.y) } else { 0. };
        1. / (mass.larger(1.) * (1. + hold * BRACES))
    }

    /// Make room through the same walls and edges as a step, and return what those stopped.
    fn crowd_slide(&self, m: &mut Mob, n: V, radius: f32, far: f32) -> f32 {
        if far <= SEAM { return 0.; }
        let (x, y) = (m.x, m.y);
        self.mob_slides(m, n.0 * far, n.1 * far, radius, true);
        (far - ((m.x - x) * n.0 + (m.y - y) * n.1)).larger(0.)
    }

    fn crowd_reel(&mut self, m: &mut Mob, at: V, n: V, speed: f32) {
        if speed < REELS_AT { return; }
        if let Some(l) = &mut m.limp {
            let base = if self.floor.tall { m.z } else { self.floor.ground_at(m.x, m.y) };
            l.struck(at - V(0., 0., base), n * (l.mass() * speed * REELS_PUSH));
        } else if !matches!(m.mode, Mode::Down | Mode::Sleep | Mode::Stagger) {
            m.reel(REELS_FOR);
            self.gives_way_at(m, n.1.arctangent2(n.0), speed * REELS_PUSH, at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MobKind;

    #[test]
    fn a_thin_part_can_cross_the_gap_but_passes_clear_above() {
        let flat = V::default();
        let forearm = Volume::new(Part { at: V(0.35, 0., 0.6), turn: gem_matter::yaw(0.25) }, flat, V(0.04, 0.12, 0.035));
        let shoulder = Volume::new(Part { at: V(0., 0., 0.6), turn: gem_matter::R::ID }, flat, V(0.06, 0.08, 0.06));
        let step = V(0.7, 0., 0.);
        let hit = forearm.meets(&shoulder, flat, flat, step, step, true).unwrap();
        assert!(hit.time > 0.25 && hit.time < 0.75 && hit.n.0 > 0.8, "the contact was at {} with {:?}", hit.time, hit.n);
        assert!(forearm.meets(&shoulder, V(0., 0., 0.12), flat, step, step, true).is_none());
    }

    #[test]
    fn the_whole_limb_stays_inside_its_turn_bounds() {
        let still = V::default();
        let make = |turn, local, half| Volume::new(Part { at: still, turn }, local, half);
        let first = make(gem_matter::pitch(-0.2), V(0.18, 0.1, -0.02), V(0.23, 0.1, 0.06));
        for angle in [0.35, 1.8, 3.1] {
            let last = make(gem_matter::yaw(angle).then(gem_matter::pitch(0.4)), V(-0.09, 0.1, 0.), V(0.13, 0.1, 0.08));
            let bounds = first.turn_extent(&last);
            for step in 0..=32 {
                let t = step as f32 / 32.;
                let at = make(first.part.turn.blend(last.part.turn, t), first.local.lerp(last.local, t), first.half.lerp(last.half, t));
                let seen = V(at.at.0.abs(), at.at.1.abs(), at.at.2.abs()) + at.extent;
                assert!(seen.0 <= bounds.0 + SEAM && seen.1 <= bounds.1 + SEAM && seen.2 <= bounds.2 + SEAM,
                    "turn {angle} at {t} needs {seen:?} inside {bounds:?}");
            }
        }
    }

    #[test]
    fn a_later_push_reaches_an_earlier_neighbor_in_the_same_step() {
        for reverse in [false, true] {
            let mut world = World::lab(5);
            world.mobs.clear();
            let mut row = [9., 8.65, 8.247];
            if reverse { row.reverse(); }
            for x in row { world.lab_beast(MobKind::Bonehand, x, 6.5); }
            let mut mobs = std::mem::take(&mut world.mobs);
            let people: Vec<_> = mobs.iter().enumerate().map(|(i, m)| {
                let mut step = Step::of(i, m);
                let center = V(m.x, m.y, 0.);
                let part = Part { at: center + V(0., 0., 1.), turn: gem_matter::R::ID };
                let block = Volume::new(part, V::default(), V(0.2, 0.2, 0.3));
                step.body = Some(Standing { center, parts: vec![Some(block)], reach: (0.2, 0.2) });
                step
            }).collect();
            // The outer two are 0.4 tiles apart from the middle one when each is first solved. A later correction
            // has since displaced the middle one toward the front.
            let (front, rear) = if reverse { (2, 0) } else { (0, 2) };
            let sign = if reverse { 1. } else { -1. };
            let closed = sign * 0.4;
            let at = if reverse { 1 } else { 0 };
            let mut links = [Link { a: 0, b: 1, gap: roots(&mobs[0], &mobs[1]) },
                Link { a: 1, b: 2, gap: roots(&mobs[1], &mobs[2]) }];
            links[at].gap.0 = closed;
            let mut contacts = CrowdBefore::default();
            world.crowd_chains(&mut mobs, &people, &mut links, &mut contacts);
            assert!(mobs[front].x > 9.025, "only the first correction reached the front: {}", mobs[front].x);
            assert!(mobs[rear].x < 8.237, "the middle body could not pass back the pressure: {}", mobs[rear].x);
            assert!(mobs[front].x <= 9. + SEPARATE + SEAM && mobs[rear].x >= 8.247 - SEPARATE - SEAM, "the chain exceeded one body's correction budget");
            assert!((mobs[front].x - mobs[1].x).larger(0.) >= 0.39);
            assert!((mobs[1].x - mobs[rear].x).larger(0.) >= 0.39);
            assert!(mobs.iter().all(|m| m.limp.is_none()), "resting pressure became a new impact");
        }
    }
}
