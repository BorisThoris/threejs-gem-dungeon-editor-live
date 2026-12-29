//! Clearance for quiet contact corrections, including shape changes during a fitted slide.

use super::{Standing, Volume, crosses_bound};
use crate::pose_sweep::{PartPath, path_clear};
use crate::tuning::crowd::SEAM;
use gem_matter::V;
use gem_matter::same::{Alike, Same};

fn pairs<'a>(from: &'a Standing, to: &'a Standing) -> impl Iterator<Item = (&'a Volume, &'a Volume)> + Clone {
    from.parts.iter().zip(&to.parts).filter_map(|(a, b)| a.as_ref().zip(b.as_ref()))
}

fn translates(a: &Volume, b: &Volume) -> bool {
    a.part.turn == b.part.turn && a.local == b.local && a.half == b.half
}

fn changed(a: &Volume, b: &Volume, by: V) -> bool {
    let extra = b.part.at - a.part.at - by;
    !translates(a, b) || extra.dot(extra) > SEAM * SEAM
}

fn refitted(from: &Standing, to: &Standing) -> bool {
    let by = to.center - from.center;
    pairs(from, to).any(|(a, b)| changed(a, b, by))
}

/// The ordinary root sweep already checked the parts that kept the root path.
pub(super) fn refit_paths<'a>(from: &'a Standing, to: &'a Standing) -> Vec<VolumePath<'a>> {
    let by = to.center - from.center;
    pairs(from, to).filter(|(a, b)| changed(a, b, by)).map(VolumePath::new).collect()
}

/// Two accepted slides share a clock, even when their trial poses were staged in sequence.
pub(super) fn crossing_paths(a: &Standing, a_end: &Standing, b: &Standing, b_end: &Standing) -> bool {
    let da = a_end.center - a.center;
    let db = b_end.center - b.center;
    if !refitted(a, a_end) && !refitted(b, b_end) {
        let by = da - db;
        return by.dot(by) > SEAM * SEAM
            && a.parts.iter().flatten().any(|a| b.parts.iter().flatten().any(|b| a.crosses_in_transit(b, by)));
    }

    let a: Vec<_> = pairs(a, a_end).map(VolumePath::new).collect();
    let b: Vec<_> = pairs(b, b_end).map(VolumePath::new).collect();
    a.iter().any(|a| b.iter().any(|b| a.crosses(b)))
}

pub(super) struct VolumePath<'a> {
    from: &'a Volume,
    to: &'a Volume,
    path: Option<PartPath>,
    by: V,
    extent: V,
    shape_speed: f32,
}

impl<'a> VolumePath<'a> {
    fn new((from, to): (&'a Volume, &'a Volume)) -> Self {
        let by = to.part.at - from.part.at;
        if translates(from, to) {
            return Self { from, to, path: None, by, extent: from.extent, shape_speed: 0. };
        }
        let path = PartPath::new(from.part, to.part);
        let edge = |a: f32, b: f32, c: f32, d: f32| (a.abs() + b).larger(c.abs() + d);
        let span = V(edge(from.local.0, from.half.0, to.local.0, to.half.0),
            edge(from.local.1, from.half.1, to.local.1, to.half.1),
            edge(from.local.2, from.half.2, to.local.2, to.half.2));
        let local = to.local - from.local;
        let half = to.half - from.half;
        let change = V(local.0.abs() + half.0.abs(), local.1.abs() + half.1.abs(), local.2.abs() + half.2.abs());
        Self { from, to, path: Some(path), by, extent: from.turn_extent(to), shape_speed: path.shape_speed(span, change) }
    }

    fn at(&self, t: f32) -> Volume {
        if let Some(path) = self.path {
            return Volume::new(path.at(t), self.from.local.lerp(self.to.local, t), self.from.half.lerp(self.to.half, t));
        }
        let by = self.by * t;
        let mut v = *self.from;
        v.at = v.at + by;
        v.part.at = v.part.at + by;
        v
    }

    fn origin(&self) -> V { if self.path.is_some() { self.from.part.at } else { self.from.at } }

    pub(super) fn crosses_fixed(&self, fixed: &Standing) -> bool {
        fixed.parts.iter().flatten().any(|b| self.crosses(&VolumePath::new((b, b))))
    }

    fn crosses(&self, other: &VolumePath<'_>) -> bool {
        let by = self.by - other.by;
        if self.path.is_none() && other.path.is_none() {
            return by.dot(by) > SEAM * SEAM && self.from.crosses_in_transit(other.from, by);
        }
        let gap = other.origin() - self.origin();
        let end = gap - by;
        let extent = self.extent + other.extent;
        if !crosses_bound(gap.0, end.0, extent.0) || !crosses_bound(gap.1, end.1, extent.1)
            || !crosses_bound(gap.2, end.2, extent.2) { return false; }

        let initial = self.from.extent + other.from.extent;
        let between = other.from.at - self.from.at;
        // A world axis can prove the initial gap before a part-plane search.
        let mut best = [(V(1., 0., 0.), between.0.abs() - initial.0),
            (V(0., 1., 0.), between.1.abs() - initial.1), (V(0., 0., 1.), between.2.abs() - initial.2)]
            .into_iter().max_by(|a, b| a.1.against(&b.1)).unwrap();
        if best.1 < -SEAM {
            let start = separation(self.from, other.from, V::default(), 0., 0.);
            // An existing load is handled by the contact correction.
            if start.0 < -SEAM { return false; }
            best = (start.2, start.0);
        }
        let shape_speed = self.shape_speed + other.shape_speed;
        if best.1 >= by.dot(best.0).abs() + shape_speed - SEAM { return false; }
        !path_clear(|t, half| {
            let (a, b) = (self.at(t), other.at(t));
            let (n, _) = best;
            let gap = (b.at - a.at).dot(n).abs() - a.width(n) - b.width(n);
            if gap - (by.dot(n).abs() + shape_speed) * half >= -SEAM { return Some(true); }
            let (gap, least, n) = separation(&a, &b, by, shape_speed, half);
            best.0 = n;
            if least >= -SEAM { return Some(true); }
            if gap < -SEAM { Some(false) } else { None }
        })
    }
}

/// A separating axis can certify the whole interval before the remaining axes are needed.
fn separation(a: &Volume, b: &Volume, by: V, shape_speed: f32, half: f32) -> (f32, f32, V) {
    let from = b.at - a.at;
    let mut gap = -f32::MAX;
    let mut least = -f32::MAX;
    let mut best = V::default();
    let axes = |p: &Volume| [p.part.turn.0.norm(), p.part.turn.1.norm(), p.part.turn.2.norm()];
    let cross = axes(a).into_iter().flat_map(|x| axes(b).map(|y| x.cross(y)));
    for axis in a.faces.into_iter().chain(b.faces).chain(cross) {
        let span = axis.len();
        if span <= SEAM { continue; }
        let n = axis * (1. / span);
        let apart = from.dot(n).abs() - a.width(n) - b.width(n);
        gap = gap.larger(apart);
        let bound = apart - (by.dot(n).abs() + shape_speed) * half;
        if bound >= -SEAM { return (gap, bound, n); }
        if bound > least { (least, best) = (bound, n); }
    }
    (gap, least, best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Part, R, yaw};

    fn pose(part: Volume) -> Standing {
        Standing { parts: vec![Some(part)], center: V::default(), reach: (1., 1.) }
    }

    #[test]
    fn a_thin_neighbour_between_clear_sample_times_stops_a_turn() {
        let arm = |angle| Volume::new(Part { at: V::default(), turn: yaw(angle) }, V(0.7, 0., 0.), V(0.01, 0.001, 0.005));
        let (start, end) = (arm(-0.2), arm(0.2));
        let path = VolumePath::new((&start, &end));
        let at = path.at(0.271).at;
        let peer = |h| Volume::new(Part { at: at + V(0., 0., h), turn: R::ID }, V::default(), V(0.001, 0.001, 0.005));
        let obstacle = peer(0.);
        for i in 0..=12 {
            assert!(separation(&path.at(i as f32 / 12.), &obstacle, V::default(), 0., 0.).0 > 0.);
        }
        let (a, end_a, b, above) = (pose(start), pose(end), pose(obstacle), pose(peer(0.035)));
        assert!(crossing_paths(&a, &end_a, &b, &b));
        assert!(!crossing_paths(&a, &end_a, &above, &above));
    }

    #[test]
    fn a_part_can_slide_even_with_a_stationary_root() {
        let at = |x| pose(Volume::new(Part { at: V(x, 0., 0.), turn: R::ID }, V::default(), V(0.004, 0.004, 0.004)));
        let (a, end, b) = (at(-0.025), at(0.025), at(0.));
        assert!(crossing_paths(&a, &end, &b, &b));
        assert!(!crossing_paths(&a, &a, &b, &b));
    }

    #[test]
    fn a_loaded_arm_can_turn_away() {
        let arm = |angle| pose(Volume::new(Part { at: V::default(), turn: yaw(angle) }, V(0.5, 0., 0.), V(0.03, 0.02, 0.02)));
        let b = pose(Volume::new(Part { at: V(0.5, 0.02, 0.), turn: R::ID }, V::default(), V(0.01, 0.01, 0.01)));
        assert!(!crossing_paths(&arm(0.), &arm(-0.15), &b, &b));
    }
}
