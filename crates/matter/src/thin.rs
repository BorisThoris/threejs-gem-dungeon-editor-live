//! In what order the grains of a figure are given up from afar, when there is no need for all of them: however many are drawn,
//! they lie evenly over all of its surface, so that, drawn wider, they still cover it. Every so-manieth would leave stripes.

use crate::V;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Coarse to fine: no two of the first few lie nearer than the first of these, in the distance from one grain to the next,
/// then than the second... With the last about every fourth is one of them, and every other has one within that.
const APART: [f32; 3] = [3.8, 2.7, 1.9];
/// How far off others crowd a grain, for each step of that they are kept apart.
const CROWDS: f32 = 1.3;
/// How much wider a grain is drawn that stands for its neighbours too: with about a quarter of them, with half, with all.
pub const WIDER: [f32; 3] = [2., 1.6, 1.];

/// All grains, those that count most first; and how many of them are enough to cover it, `WIDER[0]` as wide.
pub struct Thin { pub order: Vec<u16>, pub few: usize }

/// Of some grains, which are near which.
struct Grid { lo: V, cell: f32, size: [usize; 3], from: Vec<u32>, of: Vec<u32> }
impl Grid {
    fn new(at: &[V], all: &[u32], cell: f32) -> Grid {
        let (lo, hi) = all.iter().fold((at[all[0] as usize], at[all[0] as usize]), |(a, b), &i| { let p = at[i as usize]; (V(a.0.min(p.0), a.1.min(p.1), a.2.min(p.2)), V(b.0.max(p.0), b.1.max(p.1), b.2.max(p.2))) });
        let mut g = Grid { lo, cell, size: [hi.0 - lo.0, hi.1 - lo.1, hi.2 - lo.2].map(|v| (v / cell) as usize + 1), from: vec![], of: vec![0; all.len()] };
        g.from = vec![0; g.size[0] * g.size[1] * g.size[2] + 1];
        for &i in all { let c = g.place(g.cell(at[i as usize])); g.from[c + 1] += 1; }
        for c in 1..g.from.len() { g.from[c] += g.from[c - 1]; }
        let mut next = g.from.clone();
        for &i in all { let c = g.place(g.cell(at[i as usize])); g.of[next[c] as usize] = i; next[c] += 1; }
        g
    }
    fn cell(&self, p: V) -> [usize; 3] { let p = p - self.lo; [p.0, p.1, p.2].map(|v| (v / self.cell) as usize) }
    fn place(&self, c: [usize; 3]) -> usize { (c[2] * self.size[1] + c[1]) * self.size[0] + c[0] }
    /// All that may be within a cell's width of there.
    fn about(&self, p: V, mut f: impl FnMut(usize)) {
        let c = self.cell(p);
        let span = |k: usize| c[k].saturating_sub(1)..(c[k] + 2).min(self.size[k]);
        for z in span(2) { for y in span(1) {
            let (a, b) = (self.place([span(0).start, y, z]), self.place([span(0).end - 1, y, z]));
            for &j in &self.of[self.from[a] as usize..self.from[b + 1] as usize] { f(j as usize); }
        } }
    }
}

/// `at` and `n`: where each grain is and which way it faces with the figure at rest; `of`: the part it is of, for one covers
/// nothing for another: a band lies on a plank, an arm moves and a plate comes off. None for what is no surface, which comes last.
pub fn thin(at: &[V], n: &[V], of: &[Option<u16>], gap: f32) -> Thin {
    let shown: Vec<u32> = (0..at.len() as u32).filter(|i| of[*i as usize].is_some()).collect();
    let mut order: Vec<u16> = Vec::with_capacity(at.len());
    let mut few = 0;
    let beside = |i: usize, j: usize| i != j && of[i] == of[j] && n[i].dot(n[j]) > 0.5;
    // Those of `from`, in turn, that are far enough from all of `had` and from each other.
    let apart = |from: &[u32], had: &[u16], far: f32| -> Vec<u32> {
        let g = Grid::new(at, from, far);
        let mut taken = vec![false; at.len()];
        let take = |i: usize, taken: &mut Vec<bool>| { taken[i] = true; g.about(at[i], |j| if !taken[j] && beside(i, j) && (at[j] - at[i]).len() < far { taken[j] = true; }); };
        for &i in had { take(i as usize, &mut taken); }
        from.iter().copied().filter(|&i| { let free = !taken[i as usize]; if free { take(i as usize, &mut taken); } free }).collect()
    };
    if !shown.is_empty() {
        // Who covers it is chosen first and in one go, which leaves the least open; the coarser steps are chosen from among them.
        let cover = apart(&shown, &[], gap * APART[2]);
        for step in 0..4 {
            let mut had = vec![false; at.len()];
            for &i in &order { had[i as usize] = true; }
            let new: Vec<u32> = match step { 0 | 1 => apart(&cover, &order, gap * APART[step]), 2 => cover.clone(), _ => shown.clone() }.into_iter().filter(|i| !had[*i as usize]).collect();
            // They come in the order of who has most room at the time, which only ever gets less.
            let reach = gap * CROWDS * APART[step.min(2)];
            let all: Vec<u32> = order.iter().map(|i| *i as u32).chain(new.iter().copied()).collect();
            let g = Grid::new(at, &all, reach);
            let mut crowd = vec![0f32; at.len()];
            let press = |i: usize, crowd: &mut Vec<f32>| g.about(at[i], |j| if beside(i, j) { let k = 1. - (at[j] - at[i]).dot(at[j] - at[i]) / (reach * reach); if k > 0. { crowd[j] += k * k * k; } });
            for &i in &order { press(i as usize, &mut crowd); }
            let key = |c: f32, i: u32| Reverse(((c * 65536.) as u32, i));
            let mut room: BinaryHeap<_> = new.iter().map(|&i| key(crowd[i as usize], i)).collect();
            while let Some(Reverse((c, i))) = room.pop() {
                let now = key(crowd[i as usize], i);
                if now.0.0 != c { room.push(now); continue; }
                order.push(i as u16);
                press(i as usize, &mut crowd);
            }
            if step == 2 { few = order.len(); }
        }
    }
    order.extend((0..at.len()).filter(|i| of[*i].is_none()).map(|i| i as u16));
    Thin { order, few }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{COVER, Figure, Plan, plan};

    /// How much of the front of a leaf can be seen through where only some grains are drawn, so much `wider`; and how
    /// far a grain of it is from the next that is drawn, at the most.
    fn open(p: &Plan, kept: &dyn Fn(usize) -> bool, wider: f32) -> (f32, f32) {
        // Every part has a frame of its own; a plank has its face in one.
        let (mut bare, mut of, mut gap) = (0, 0, 0f32);
        for part in 0..p.parts as u16 {
            for side in [V(1., 0., 0.), V(0., 1., 0.), V(0., 0., 1.)] {
                let face: Vec<usize> = (0..p.slots.len()).filter(|i| { let s = &p.slots[*i]; !s.core && s.part == part && s.normal.dot(side) > 0.95 }).collect();
                if face.len() < 60 { continue; }
                let flat = |i: usize| { let q = p.slots[i].at; if side.0 > 0. { (q.1, q.2) } else if side.1 > 0. { (q.0, q.2) } else { (q.0, q.1) } };
                let kept: Vec<(f32, f32)> = face.iter().filter(|i| kept(**i)).map(|i| flat(*i)).collect();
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
            let n = p.slots.iter().filter(|s| !s.core).count();
            let mut when = vec![0; p.slots.len()];
            for (k, i) in p.thin.order.iter().enumerate() { when[*i as usize] = k; }
            let first = |k: usize| { let when = &when; move |i: usize| when[i] < k };
            let (far, mid) = (open(p, &first(p.thin.few), WIDER[0]), open(p, &first((n / 2).max(p.thin.few)), WIDER[1]));
            let (was, half) = (open(p, &|i| stripes(i) == 0, 2.), open(p, &|i| stripes(i) <= 1, 1.42));
            println!("{f:?}: open {:.3} and {:.3}, were {:.3} and {:.3}; gaps {:.2} and {:.2}, were {:.2} and {:.2}", far.0, mid.0, was.0, half.0, far.1, mid.1, was.1, half.1);
            assert!(far.0 < 0.01 && mid.0 < 0.03 && far.1 < 2.3 && mid.1 < 2.3, "{f:?}");
            let need = |k: usize| (4..40).map(|w| w as f32 * 0.25).find(|w| open(p, &first(k), *w).0 < 0.01).unwrap_or(f32::MAX);
            println!("  wide enough: {} for a sixteenth, {} for an eighth, {} for a quarter, {} for three eighths, {} for three quarters", need(n / 16), need(n / 8), need(p.thin.few), need(n * 3 / 8), need(n * 3 / 4));
            assert!(need(n / 16) < 7.5, "{f:?}");
            bad += (was.0 > 0.03 && half.0 > 0.03 && was.1 > 2.3) as u32;
        }
        assert!(bad >= 4, "what was there before does not pass: {bad}");
    }
    /// From afar about a quarter are drawn: no more work than there was. And all of them have their turn, once.
    #[test]
    fn every_grain_comes_once_and_a_quarter_is_enough() {
        let (mut all, mut few) = (0, 0);
        for &f in Figure::ALL {
            let p = plan(f);
            let n = p.slots.iter().filter(|s| !s.core).count();
            let mut seen = vec![false; p.slots.len()];
            for (k, &i) in p.thin.order.iter().enumerate() { assert!(!std::mem::replace(&mut seen[i as usize], true)); assert_eq!(p.slots[i as usize].core, k >= n, "{f:?}"); }
            assert!(seen.iter().all(|s| *s) && p.thin.few > 0 && p.thin.few <= n, "{f:?}");
            all += n;
            few += p.thin.few;
        }
        println!("{few} of {all}");
        assert!((0.2..0.34).contains(&(few as f32 / all as f32)), "{few} of {all}");
    }
    /// What it costs, to be read and not held to: a machine is as busy as it is.
    #[test]
    #[ignore]
    fn what_the_order_costs() {
        let time = |at: &[V], n: &[V], of: &[Option<u16>], gap: f32| (0..5).map(|_| { let t = std::time::Instant::now(); std::hint::black_box(thin(at, n, of, gap)); t.elapsed().as_secs_f32() * 1000. }).fold(f32::MAX, f32::min);
        // A tree trunk of 20,000.
        let (mut at, mut n) = (vec![], vec![]);
        for z in 0..200 { for a in 0..100 { let t = (a as f32 + 0.5 * (z % 2) as f32) * std::f32::consts::TAU / 100.; n.push(V(t.cos(), t.sin(), 0.)); at.push(V(t.cos() * 100. / std::f32::consts::TAU, t.sin() * 100. / std::f32::consts::TAU, z as f32 * 0.87)); } }
        println!("{} grains: {:.1} ms", at.len(), time(&at, &n, &vec![Some(0); at.len()], 1.));
        // Parts lie apart here as they do not in a figure; it is the number that counts.
        let (mut sum, mut most) = (0., (0., 0, Figure::Crate));
        for &f in Figure::ALL {
            let p = plan(f);
            let at: Vec<V> = p.slots.iter().map(|s| s.at + V(0., 0., s.part as f32 * 0.3)).collect();
            let n: Vec<V> = p.slots.iter().map(|s| s.normal).collect();
            let of: Vec<Option<u16>> = p.slots.iter().map(|s| (!s.core).then_some(s.part)).collect();
            let t = time(&at, &n, &of, p.grain);
            sum += t;
            if t > most.0 { most = (t, at.len(), f); }
        }
        println!("all {} figures: {sum:.1} ms; the longest {:?} of {} grains: {:.1} ms", Figure::ALL.len(), most.2, most.1, most.0);
    }
}
