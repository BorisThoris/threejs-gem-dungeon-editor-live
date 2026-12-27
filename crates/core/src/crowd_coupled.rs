//! Share travel between the standing bodies reached by a single push.

use crate::tuning::crowd::{COUPLED_PASSES, SEAM};
use gem_matter::V;
use gem_matter::same::Alike;

type Flat = [f64; 2];

fn flat(v: V) -> Flat { [f64::from(v.0), f64::from(v.1)] }
fn dot(a: Flat, b: Flat) -> f64 { a[0] * b[0] + a[1] * b[1] }

#[derive(Clone, Copy)]
pub(super) struct Node {
    pub(super) by: V,
    pub(super) weight: f32,
    pub(super) cap: f32,
    /// The driving body moves along its requested direction. Receivers can give sideways.
    pub(super) axis: Option<V>,
}

impl Node {
    fn along(self, n: Flat) -> Flat {
        self.axis.map_or(n, |axis| {
            let axis = flat(axis);
            axis.map(|v| v * dot(axis, n))
        })
    }

    fn ease(self) -> f64 {
        if self.weight > 0. && self.cap > 0. { f64::from(self.weight).sqrt() } else { 0. }
    }

    fn limit(self, by: V) -> V {
        let square = by.dot(by);
        if square > self.cap * self.cap { by * (self.cap / square.sqrt()) } else { by }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Face {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) n: V,
    pub(super) gap: f32,
    /// Load on this face in the current trial.
    pub(super) reaction: f32,
}

// Roundoff in the normalized double-precision solve, below the fitted seam tolerance.
const ROUND: f64 = 1e-10;
const REGULARITY: f64 = 1e-15;

struct Row { terms: [(usize, Flat); 2], room: f64, scale: f64 }

impl Row {
    fn new(mut terms: [(usize, Flat); 2], room: f64) -> Self {
        let square = terms.iter().map(|(_, a)| dot(*a, *a)).sum::<f64>();
        let scale = if square > 0. { 1. / square.sqrt() } else { 1. };
        for (_, a) in &mut terms { *a = a.map(|v| v * scale); }
        Self { terms, room: room * scale, scale }
    }

    fn bound(k: usize, n: Flat, room: f64) -> Self { Self::new([(k, n), (k, [0.; 2])], room) }

    fn at(&self, x: &[Flat]) -> f64 { self.terms.iter().map(|(k, a)| dot(x[*k], *a)).sum() }

    fn gram(&self, other: &Self) -> f64 {
        let mut sum = 0.;
        for &(i, a) in &self.terms {
            for &(j, b) in &other.terms {
                if i == j { sum += dot(a, b); }
            }
        }
        sum
    }

    fn reacts(&self, x: &mut [Flat], load: f64) {
        for &(k, a) in &self.terms {
            x[k][0] -= a[0] * load;
            x[k][1] -= a[1] * load;
        }
    }
}

/// Solve the active plane reactions as one weighted block.
fn reactions(rows: &[Row], active: &[usize], preferred: &[Flat]) -> Option<Vec<f64>> {
    let count = active.len();
    let stride = count + 1;
    let mut system = vec![0.; count * stride];
    for (i, &a) in active.iter().enumerate() {
        for (j, &b) in active.iter().enumerate() {
            system[i * stride + j] = rows[a].gram(&rows[b]);
        }
        // A redundant face can touch within roundoff of an already active plane.
        system[i * stride + i] += REGULARITY;
        system[i * stride + count] = rows[a].at(preferred) - rows[a].room;
    }
    for i in 0..count {
        let pivot = (i..count).fold(i, |best, k| {
            if system[k * stride + i].abs() > system[best * stride + i].abs() { k } else { best }
        });
        if system[pivot * stride + i].abs() < ROUND * ROUND { return None; }
        for j in i..stride { system.swap(pivot * stride + j, i * stride + j); }
        for k in i+1..count {
            let share = system[k * stride + i] / system[i * stride + i];
            for j in i+1..stride { system[k * stride + j] -= share * system[i * stride + j]; }
        }
    }
    let mut loads = vec![0.; count];
    for i in (0..count).rev() {
        let right = (i+1..count).fold(system[i * stride + count], |sum, j| sum - system[i * stride + j] * loads[j]);
        loads[i] = right / system[i * stride + i];
    }
    Some(loads)
}

/// Start at rest, which is feasible, and add planes only when the preferred motion reaches them.
fn projection(rows: &[Row], preferred: &[Flat], left: &mut usize) -> Option<(Vec<Flat>, Vec<(usize, f64)>)> {
    let mut at = vec![[0.; 2]; preferred.len()];
    let mut active = Vec::new();
    while *left > 0 {
        *left -= 1;
        let loads = reactions(rows, &active, preferred)?;
        let mut aim = preferred.to_vec();
        for (&row, &load) in active.iter().zip(&loads) { rows[row].reacts(&mut aim, load); }
        let mut first = None;
        let mut when = 1.;
        for (i, row) in rows.iter().enumerate() {
            let there = row.at(&aim);
            if there <= row.room + ROUND || active.contains(&i) { continue; }
            let here = row.at(&at);
            if there <= here + ROUND { return None; }
            let reach = ((row.room - here) / (there - here)).larger(0.);
            if reach < when {
                when = reach;
                first = Some(i);
            }
        }
        if let Some(first) = first {
            for (p, q) in at.iter_mut().zip(aim) {
                for j in 0..2 { p[j] += (q[j] - p[j]) * when; }
            }
            active.push(first);
            continue;
        }
        if let Some(remove) = (0..loads.len()).filter(|&i| loads[i] < -ROUND)
            .min_by(|&a, &b| loads[a].partial_cmp(&loads[b]).unwrap_or(std::cmp::Ordering::Equal)) {
            active.remove(remove);
            at = aim;
            continue;
        }
        return Some((aim, active.into_iter().zip(loads).collect()));
    }
    None
}

/// Project preferred movement onto the fitted face planes and each body's travel limit.
/// Normals and any driving axis are unit horizontal vectors. Gaps are nonnegative.
pub(super) fn solve(nodes: &mut [Node], faces: &mut [Face]) -> bool {
    for face in &mut *faces { face.reaction = 0.; }
    if faces.iter().any(|face| face.gap < 0.) { return false; }
    let ease: Vec<_> = nodes.iter().map(|m| m.ease()).collect();
    let shifted = |k: usize, n: Flat| nodes[k].along(n).map(|v| v * ease[k]);
    let preferred: Vec<_> = nodes.iter().zip(&ease).map(|(m, &ease)| {
        if ease > 0. { m.along(flat(m.by)).map(|d| d / ease) } else { [0.; 2] }
    }).collect();
    let mut rows: Vec<_> = faces.iter().map(|f| {
        let n = flat(f.n);
        Row::new([(f.from, shifted(f.from, n)), (f.to, shifted(f.to, n).map(|v| -v))], f64::from(f.gap))
    }).collect();
    for (i, m) in nodes.iter().enumerate() {
        if let Some(axis) = m.axis && ease[i] > 0. {
            let n = flat(axis).map(|v| v * ease[i]);
            rows.push(Row::bound(i, n, f64::from(m.cap)));
            rows.push(Row::bound(i, n.map(|v| -v), 0.));
        }
    }
    let mut left = COUPLED_PASSES;
    while let Some((by, reactions)) = projection(&rows, &preferred, &mut left) {
        let count = rows.len();
        let mut moves = Vec::with_capacity(nodes.len());
        for (i, m) in nodes.iter().enumerate() {
            let motion = by[i].map(|d| d * ease[i]);
            let len = dot(motion, motion).sqrt();
            if m.axis.is_none() && len > f64::from(m.cap + SEAM * 0.125) {
                // Add a supporting plane where the trial reaches the edge of this body's travel disc.
                let n = motion.map(|d| d * ease[i] / len);
                rows.push(Row::bound(i, n, f64::from(m.cap)));
            }
            moves.push(m.limit(V(motion[0] as f32, motion[1] as f32, 0.)));
        }
        if rows.len() != count { continue; }
        if faces.iter().any(|f| (moves[f.from] - moves[f.to]).dot(f.n) > f.gap + SEAM) { return false; }
        for (row, load) in reactions {
            if let Some(face) = faces.get_mut(row) { face.reaction = (load.larger(0.) * rows[row].scale) as f32; }
        }
        for (node, by) in nodes.iter_mut().zip(moves) { node.by = by; }
        return true;
    }
    false
}
#[cfg(test)]
mod tests {
    use super::*;

    fn fork(cap: f32) -> ([Node; 4], [Face; 4]) {
        let x = V(1., 0., 0.);
        let rest = Node { by: V::default(), weight: 1., cap: 0.035, axis: None };
        let nodes = [Node { by: x * 0.030, axis: Some(x), ..rest }, rest, rest, Node { cap, ..rest }];
        let face = |from, to, n, gap| Face { from, to, n, gap, reaction: 0. };
        let a = V(0.96, 0.28, 0.);
        let b = V(0.96, -0.28, 0.);
        (nodes, [face(0, 1, a, 0.002), face(0, 2, b, 0.002), face(1, 3, b, 0.001), face(2, 3, a, 0.001)])
    }

    #[test]
    fn both_branches_share_one_receiver() {
        let (mut nodes, mut faces) = fork(0.035);
        assert!(solve(&mut nodes, &mut faces));
        assert!(faces.iter().all(|face| face.reaction > SEAM));
        assert!(nodes[3].by.0 > 0.004 && nodes[3].by.1.abs() < SEAM);
        assert!((nodes[1].by.0 - nodes[2].by.0).abs() < SEAM);
        assert!((nodes[1].by.1 + nodes[2].by.1).abs() < SEAM);
        let (mut reversed, mut other_faces) = fork(0.035);
        other_faces.reverse();
        assert!(solve(&mut reversed, &mut other_faces));
        assert!(nodes.iter().zip(reversed).all(|(a, b)| (a.by - b.by).len() < SEAM));
    }

    #[test]
    fn a_shared_receiver_spends_its_travel_once() {
        let (mut open, mut faces) = fork(0.035);
        let (mut limited, mut limited_faces) = fork(0.002);
        let (mut pinned, mut pinned_faces) = fork(0.);
        assert!(solve(&mut open, &mut faces));
        assert!(solve(&mut limited, &mut limited_faces));
        assert!(solve(&mut pinned, &mut pinned_faces));
        assert!(limited[3].by.len() <= 0.002 + SEAM);
        assert!(limited[3].by.0 > SEAM);
        assert_eq!(pinned[3].by, V::default());
        assert!(open[0].by.0 > limited[0].by.0 + SEAM);
        assert!(limited[0].by.0 > pinned[0].by.0 + SEAM);
    }

    #[test]
    fn a_light_branch_can_push_a_shared_heavy_receiver() {
        let n = V(1., 0., 0.);
        let rest = Node { by: V::default(), weight: 5.073024e-5, cap: 0.035, axis: None };
        let light = Node { weight: 0.0054310844, ..rest };
        let bodies = [
            Node { by: n * 0.035, axis: Some(n), ..rest },
            light,
            light,
            Node { cap: 0.0175, ..rest },
        ];
        let base = [
            (0, 1, 0.006546162), (0, 2, 0.006610316),
            (1, 3, 0.016205724), (2, 3, 0.018038511),
        ];
        for redundant in [false, true] {
            let mut rows = base;
            if redundant {
                // Both paths close at the same displacement and the fourth row duplicates a physical constraint.
                rows[3].2 = rows[0].2 + rows[2].2 - rows[1].2;
            }
            let faces = rows.map(|(from, to, gap)| Face { from, to, n, gap, reaction: 0. });
            let (mut nodes, mut faces) = (bodies, faces);
            assert!(solve(&mut nodes, &mut faces));
            assert!(nodes[0].by.0 > 0.025 && nodes[3].by.0 > 0.003);
            assert!(faces.iter().take(2).all(|face| face.reaction > SEAM));
            assert!(faces[2].reaction + faces[3].reaction > SEAM);
            if !redundant { assert_eq!(faces[3].reaction, 0.); }
            assert!(faces.iter().all(|face| (nodes[face.from].by - nodes[face.to].by).dot(face.n) <= face.gap + SEAM));
            let (mut other, mut reversed) = (bodies, faces);
            reversed.reverse();
            assert!(solve(&mut other, &mut reversed));
            assert!(nodes.iter().zip(other).all(|(a, b)| (a.by - b.by).len() < SEAM));
        }
    }

    #[test]
    fn an_infeasible_projection_does_not_change_the_requested_moves() {
        let (mut nodes, mut faces) = fork(0.035);
        let proposed = nodes[0].by;
        nodes[0].weight = 0.;
        nodes[1].weight = 0.;
        faces[0].gap = -0.002;
        assert!(!solve(&mut nodes, &mut faces));
        assert_eq!(nodes[0].by, proposed);
        assert_eq!(nodes[1].by, V::default());
        assert!(faces.iter().all(|face| face.reaction == 0.));
    }
}
