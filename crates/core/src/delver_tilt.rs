//! A vertical delver meets the exposed horizontal footprint of a tilted grain.

use super::{Bounds, Placed};
use gem_matter::same::{Alike, Same};
use gem_matter::{R, V};

// Eight corners and at most two cuts per each of the twelve edges.
const MAX_POINTS: usize = 32;

struct Footprint {
    hull: [V; 2 * MAX_POINTS],
    count: usize,
}

fn horizontal(v: V) -> V { V(v.0, v.1, 0.) }

fn side(a: V, b: V, c: V) -> f32 {
    let (u, v) = (b - a, c - a);
    u.0 * v.1 - u.1 * v.0
}

impl Footprint {
    fn clipped(corners: [V; 8], bottom: f32, top: f32) -> Option<Self> {
        if corners.iter().all(|p| p.2 <= bottom) || corners.iter().all(|p| p.2 >= top) { return None; }
        let mut points = [V::default(); MAX_POINTS];
        let mut count = 0;
        let mut add = |point| { points[count] = horizontal(point); count += 1; };
        for p in corners {
            if bottom <= p.2 && p.2 <= top { add(p); }
        }
        for (i, &a) in corners.iter().enumerate() {
            for bit in [1, 2, 4] {
                if i & bit != 0 { continue; }
                let b = corners[i | bit];
                for plane in [bottom, top] {
                    if a.2.smaller(b.2) < plane && plane < a.2.larger(b.2) {
                        add(a.lerp(b, (plane - a.2) / (b.2 - a.2)));
                    }
                }
            }
        }
        let points = &mut points[..count];
        points.sort_by(|a, b| a.0.against(&b.0).then_with(|| a.1.against(&b.1)));
        let mut hull = Self { hull: [V::default(); 2 * MAX_POINTS], count: 0 };
        if points.is_empty() { return None; }
        for &p in points.iter() { hull.append(p, 0); }
        if hull.count == 1 { return Some(hull); }
        let lower = hull.count - 1;
        for &p in points.iter().rev().skip(1) { hull.append(p, lower); }
        hull.count -= 1;
        Some(hull)
    }

    fn append(&mut self, p: V, floor: usize) {
        if self.count > 0 && self.hull[self.count - 1] == p { return; }
        while self.count >= floor + 2 && side(self.hull[self.count - 2], self.hull[self.count - 1], p) <= 0. {
            self.count -= 1;
        }
        self.hull[self.count] = p;
        self.count += 1;
    }

    fn edges(&self) -> impl Iterator<Item = (V, V)> + '_ {
        let hull = &self.hull[..self.count];
        hull.iter().copied().zip(hull.iter().copied().cycle().skip(1))
    }

    fn contains(&self, p: V) -> bool {
        self.count > 2 && self.edges().all(|(a, b)| side(a, b, p) >= 0.)
    }

    fn meets(&self, p: V, radius: f32) -> bool {
        self.contains(p) || self.edges().any(|(a, b)| {
            let edge = b - a;
            let length = edge.dot(edge);
            let t = if length > 0. { ((p - a).dot(edge) / length).clamp(0., 1.) } else { 0. };
            let gap = p - a.lerp(b, t);
            gap.dot(gap) < radius * radius
        })
    }

    fn travel(&self, from: V, to: V, radius: f32, until: f32) -> f32 {
        if self.contains(from) { return 0.; }
        self.edges().fold(until, |clear, (a, b)| {
            let edge = b - a;
            let length = edge.len();
            let along = if length > 0. { edge * (1. / length) } else { V(1., 0., 0.) };
            let across = V(-along.1, along.0, 0.);
            let local = |p: V| { let p = p - a; V(p.dot(along), p.dot(across), 0.) };
            let line = Bounds { low: V(0., 0., -1.), high: V(length, 0., 1.) };
            line.crosses(local(from), local(to), radius, clear).map_or(clear, |hit| hit.at)
        })
    }
}

fn footprints<'a>(leaf: &'a Placed<'_>, from: V, to: V, height: f32, radius: f32) -> impl Iterator<Item = Footprint> + 'a {
    let mut lane = Bounds::along(from, to, radius);
    let (bottom, top) = (from.2, (from.2 + height).smaller(leaf.roof));
    (lane.low.2, lane.high.2) = (bottom, top);
    let nearby = bottom < top && leaf.bounds.overlaps(lane);
    let R(a, b, c) = leaf.part.turn;
    let (x, y, z) = (b.cross(c), c.cross(a), a.cross(b));
    let det = a.dot(x);
    let scan = (nearby && det.abs() > f32::EPSILON).then(|| {
        let mut scan = Bounds::empty();
        for p in lane.corners() {
            let p = p - leaf.part.at;
            scan.add(V(p.dot(x), p.dot(y), p.dot(z)) * (1. / det));
        }
        scan
    });
    let raw = Placed { roof: f32::MAX, ..*leaf };
    // A flat transform still has a footprint, but has no inverse for the bin lookup.
    let all = nearby && scan.is_none();
    let local = scan.into_iter().flat_map(|b| leaf.grains.near(b));
    local.chain(leaf.grains.cells.iter().zip(&leaf.grains.boxes).take(if all { leaf.grains.cells.len() } else { 0 }).map(|(&(_, i), &b)| (i, b)))
        .filter_map(move |(i, b)| {
            let corners = raw.grain(i, b)?.corners().map(|p| raw.part.put(p));
            Footprint::clipped(corners, bottom, top)
        })
}

pub(super) fn stops(leaf: &Placed<'_>, at: V, height: f32, radius: f32) -> bool {
    footprints(leaf, at, at, height, radius).any(|footprint| footprint.meets(horizontal(at), radius))
}

pub(super) fn travel(leaf: &Placed<'_>, from: V, to: V, height: f32, radius: f32, until: f32) -> f32 {
    if until <= 0. { return until; }
    let (a, b) = (horizontal(from), horizontal(to));
    footprints(leaf, from, from.lerp(to, until), height, radius)
        .try_fold(until, |clear, footprint| {
            let at = footprint.travel(a, b, radius, clear);
            if at > 0. { Some(at) } else { None }
        }).unwrap_or(0.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilted_grain_has_a_narrower_footprint_at_the_lintel() {
        use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};
        let grain = Bounds { low: V(-1., -0.3, -1.), high: V(1., 0.3, 1.) };
        let corners = grain.corners().map(|V(x, y, z)| V((x + z) * FRAC_1_SQRT_2, y, (z - x) * FRAC_1_SQRT_2));
        let footprint = Footprint::clipped(corners, 1., 1.2).expect("the grain crosses the delver's height band");
        assert!(Footprint::clipped(corners, -2., 2.).unwrap().meets(V(0.8, 0., 0.), 0.1));
        assert!(!footprint.meets(V(0.8, 0., 0.), 0.1));
        assert!(footprint.meets(V(0.5, 0., 0.), 0.1));

        let at = footprint.travel(V(1.2, 0., 0.), V::default(), 0.1, 1.);
        let contact = (1.2 - (SQRT_2 - 1. + 0.1)) / 1.2;
        assert!((at - contact).abs() < 1e-5, "the circle first meets the clipped grain at {at}");
    }
}
