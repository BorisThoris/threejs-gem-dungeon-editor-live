//! Which grains of a figure are drawn from afar, when there is no need for all of them: some that lie evenly over all of its
//! surface, so that what is left, drawn wider, still covers it. Every so-manieth would leave stripes.

use crate::V;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// No two of the first lie nearer than this, in the distance from one grain to the next: about every fourth is one of them.
const APART: f32 = 1.9;
/// How far from a grain another counts as beside it.
const BESIDE: f32 = 2.4;
/// How much wider a grain is drawn that stands for its neighbours too: with all of them, with half, with the first alone.
pub const WIDER: [f32; 3] = [2., 1.6, 1.];

/// For every grain 0 if it is drawn however far off it is, 1 if up to the middle distance, 2 if only near. `at` and `n`: where
/// it is and which way it faces with the figure at rest; `layer`: what is worn may be gone, and covers nothing for what is
/// under it; none for what is no surface.
pub fn thin(at: &[V], n: &[V], layer: &[Option<u16>], gap: f32) -> Vec<u8> {
    let all: Vec<usize> = (0..at.len()).filter(|i| layer[*i].is_some()).collect();
    let mut out = vec![2; at.len()];
    let Some(&first) = all.first() else { return out };
    let far = gap * BESIDE;
    let (lo, hi) = all.iter().fold((at[first], at[first]), |(a, b), &i| { let p = at[i]; (V(a.0.min(p.0), a.1.min(p.1), a.2.min(p.2)), V(b.0.max(p.0), b.1.max(p.1), b.2.max(p.2))) });
    let cell = |i: usize| { let p = at[i] - lo; [p.0, p.1, p.2].map(|v| (v / far) as usize) };
    let size = [hi.0 - lo.0, hi.1 - lo.1, hi.2 - lo.2].map(|v| (v / far) as usize + 1);
    let mut cells: Vec<Vec<u32>> = vec![vec![]; size[0] * size[1] * size[2]];
    for &i in &all { let c = cell(i); cells[(c[2] * size[1] + c[1]) * size[0] + c[0]].push(i as u32); }
    // Those beside it on the same surface, and how far.
    let beside = |i: usize, f: &mut dyn FnMut(usize, f32)| {
        let c = cell(i);
        let span = |k: usize| c[k].saturating_sub(1)..(c[k] + 2).min(size[k]);
        for z in span(2) { for y in span(1) { for x in span(0) { for &j in &cells[(z * size[1] + y) * size[0] + x] {
            let j = j as usize;
            let d = (at[j] - at[i]).len();
            if j != i && d < far && layer[j] == layer[i] && n[j].dot(n[i]) > 0.5 { f(j, d / gap); }
        } } } }
    };
    // How crowded a place is by those that are drawn.
    let mut crowd = vec![0f32; at.len()];
    let mut near = vec![f32::MAX; at.len()];
    let mut some = 0;
    for &i in &all {
        if near[i] < APART { continue; }
        out[i] = 0;
        some += 1;
        beside(i, &mut |j, d| { near[j] = near[j].min(d); crowd[j] += press(d); });
    }
    // Then always where there is most room.
    let key = |c: f32, i: usize| Reverse(((c * 65536.) as u32, i as u32));
    let mut room: BinaryHeap<_> = all.iter().filter(|i| out[**i] == 2).map(|&i| key(crowd[i], i)).collect();
    while some < all.len() / 2 {
        let Some(Reverse((c, i))) = room.pop() else { break };
        let i = i as usize;
        if out[i] != 2 || c != (crowd[i] * 65536.) as u32 { continue; }
        out[i] = 1;
        some += 1;
        beside(i, &mut |j, d| { if out[j] == 2 { crowd[j] += press(d); room.push(key(crowd[j], j)); } });
    }
    out
}
fn press(d: f32) -> f32 { let k = 1. - (d / BESIDE).powi(2); k * k * k }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{COVER, Figure, Plan, plan};

    /// How much of the front of a leaf can be seen through where only grains up to `most` are drawn, so much `wider`; and how
    /// far a grain of it is from the next that is drawn, at the most.
    fn open(p: &Plan, rank: &dyn Fn(usize) -> u8, most: u8, wider: f32) -> (f32, f32) {
        // Every part has a frame of its own; a plank has its face in one.
        let (mut bare, mut of, mut gap) = (0, 0, 0f32);
        for part in 0..p.parts as u16 {
            for side in [V(1., 0., 0.), V(0., 1., 0.), V(0., 0., 1.)] {
                let face: Vec<usize> = (0..p.slots.len()).filter(|i| { let s = &p.slots[*i]; !s.core && s.part == part && s.normal.dot(side) > 0.95 }).collect();
                if face.len() < 60 { continue; }
                let flat = |i: usize| { let q = p.slots[i].at; if side.0 > 0. { (q.1, q.2) } else if side.1 > 0. { (q.0, q.2) } else { (q.0, q.1) } };
                let kept: Vec<(f32, f32)> = face.iter().filter(|i| rank(**i) <= most).map(|i| flat(*i)).collect();
                let half = p.grain * COVER * wider * 0.5;
                for &i in &face {
                    let q = flat(i);
                    gap = gap.max(kept.iter().map(|k| (k.0 - q.0).hypot(k.1 - q.1)).fold(9., f32::min) / p.grain);
                    for (x, y) in [(0., 0.), (0.4, 0.1), (-0.1, 0.4), (-0.4, -0.1), (0.1, -0.4)] {
                        let (x, y) = (q.0 + x * p.grain, q.1 + y * p.grain);
                        of += 1;
                        bare += !kept.iter().any(|k| (k.0 - x).abs() <= half && (k.1 - y).abs() <= half) as u32;
                    }
                }
            }
        }
        assert!(of > 500, "a door has a front");
        (bare as f32 / of as f32, gap)
    }

    /// Every fourth and every second in the order they were made lie in slanting lines, and between those one sees through.
    #[test]
    fn a_door_has_no_stripes_from_afar() {
        let stripes = |i: usize| ((i as u32).wrapping_mul(0x9e37_79b1) >> 30) as u8;
        let mut bad = 0;
        for f in [Figure::DoorTimber, Figure::DoorStone, Figure::DoorMoss, Figure::DoorCistern, Figure::DoorEmber, Figure::DoorVault] {
            let p = plan(f);
            let new = |i: usize| p.thin[i];
            let (far, mid) = (open(p, &new, 0, WIDER[0]), open(p, &new, 1, WIDER[1]));
            let (was, half) = (open(p, &stripes, 0, 2.), open(p, &stripes, 1, 1.42));
            println!("{f:?}: open {:.3} and {:.3}, were {:.3} and {:.3}; gaps {:.2} and {:.2}, were {:.2} and {:.2}", far.0, mid.0, was.0, half.0, far.1, mid.1, was.1, half.1);
            assert!(far.0 < 0.01 && mid.0 < 0.03 && far.1 < 2.3 && mid.1 < 2.3, "{f:?}");
            bad += (was.0 > 0.03 && half.0 > 0.03 && was.1 > 2.3) as u32;
        }
        assert!(bad >= 4, "what was there before does not pass: {bad}");
    }
    /// From the middle distance half are drawn, and from afar about a quarter: no more work than there was.
    #[test]
    fn about_as_many_are_drawn_as_there_were() {
        let (mut all, mut far) = (0, 0);
        for &f in Figure::ALL {
            let p = plan(f);
            let n = p.slots.iter().filter(|s| !s.core).count();
            let up = |r: u8| (0..p.slots.len()).filter(|i| !p.slots[*i].core && p.thin[*i] <= r).count();
            assert_eq!(p.thin.len(), p.slots.len());
            assert!(up(1) >= n / 2 && up(1) <= (n / 2).max(up(0)) && up(0) > 0, "{f:?}: {} of {n}", up(1));
            all += n;
            far += up(0);
        }
        println!("{far} of {all}");
        assert!((0.2..0.34).contains(&(far as f32 / all as f32)), "{far} of {all}");
    }
}
