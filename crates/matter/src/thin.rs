//! In what order the grains of a figure are given up from afar, when there is no need for all of them: however many are drawn,
//! they lie evenly over all of its surface, so that, drawn wider, they still cover it. Every so-manieth would leave stripes.

use crate::same::Alike;
use crate::V;
use crate::slow::breath;

/// Coarse to fine: no two of the first few lie nearer than the first of these, in the distance from one grain to the next,
/// then than the second... With the third about every fourth is one of them, and every other has one within that; the last
/// takes every other one of the rest.
const APART: [f32; 4] = [3.8, 2.7, 1.9, 1.3];
/// How much wider a grain is drawn that stands for its neighbours too: with about a quarter of them, with half, with all.
pub const WIDER: [f32; 3] = [2.25, 1.75, 1.];

/// All grains, those that count most first; and how many of them are enough to cover it, `WIDER[0]` as wide. Down to half of
/// those they still lie evenly, if drawn 1.3 times as much wider as the root of what is missing says; with fewer it has holes.
#[derive(PartialEq)]
pub struct Thin { pub order: Vec<u16>, pub few: usize }

/// How alike two must face for one to stand for the other: a rounded edge does not cover the face beside it.
const ALIKE: f32 = 0.8;
/// A part of fewer grains than this gets no more places than are its share: a berry faces every way at once, and would else be
/// drawn with nearly all it has, each as wide as the berry.
const SMALL: usize = 60;

#[derive(Clone, Copy, Default)]
struct Grain { at: V, n: V, of: u16, i: u32 }
/// Some grains, those that are near each other side by side.
struct Grid { lo: V, cell: f32, size: [usize; 3], from: Vec<u32>, grains: Vec<Grain> }
impl Grid {
    fn new(all: impl Iterator<Item = Grain> + Clone, cell: f32) -> Grid {
        let (lo, hi) = all.clone().fold((V(f32::MAX, f32::MAX, f32::MAX), V(f32::MIN, f32::MIN, f32::MIN)), |(a, b), g| { let p = g.at; (V(a.0.smaller(p.0), a.1.smaller(p.1), a.2.smaller(p.2)), V(b.0.larger(p.0), b.1.larger(p.1), b.2.larger(p.2))) });
        let mut g = Grid { lo, cell, size: [hi.0 - lo.0, hi.1 - lo.1, hi.2 - lo.2].map(|v| (v / cell) as usize + 1), from: vec![], grains: vec![] };
        g.from = vec![0; g.size[0] * g.size[1] * g.size[2] + 1];
        let mut many = 0;
        for q in all.clone() { let c = g.place(g.cell(q.at)); g.from[c + 1] += 1; many += 1; }
        for c in 1..g.from.len() { g.from[c] += g.from[c - 1]; }
        g.grains = vec![Grain::default(); many];
        let mut next = g.from.clone();
        for q in all { let c = g.place(g.cell(q.at)); g.grains[next[c] as usize] = q; next[c] += 1; }
        g
    }
    fn cell(&self, p: V) -> [usize; 3] { let p = p - self.lo; [p.0, p.1, p.2].map(|v| (v / self.cell) as usize) }
    fn place(&self, c: [usize; 3]) -> usize { (c[2] * self.size[1] + c[1]) * self.size[0] + c[0] }
    /// Takes this one, and with it all nearer than `far`, a cell at most, that it may stand for.
    fn take(&self, g: &Grain, far: f32, taken: &mut [bool]) {
        taken[g.i as usize] = true;
        let c = self.cell(g.at);
        let span = |k: usize| c[k].saturating_sub(1)..(c[k] + 2).smaller(self.size[k]);
        for z in span(2) { for y in span(1) {
            let (a, b) = (self.place([span(0).start, y, z]), self.place([span(0).end - 1, y, z]));
            for o in &self.grains[self.from[a] as usize..self.from[b + 1] as usize] {
                let d = o.at - g.at;
                if d.dot(d) < far * far && o.of == g.of && o.n.dot(g.n) > ALIKE { taken[o.i as usize] = true; }
            }
        } }
    }
}

/// How many are taken between one breath and the next.
const AT_ONCE: usize = 256;
/// Those of `from`, in turn, that are far enough from all of `had` and from each other.
async fn apart(g: &Grid, from: &[u32], had: &[u16], far: f32, grain: &(impl Fn(u32) -> Grain + Sync)) -> Vec<u32> {
    let (mut taken, mut new) = (vec![false; from.iter().map(|i| *i as usize + 1).chain(g.grains.iter().map(|q| q.i as usize + 1)).max().unwrap_or(0)], vec![]);
    for (k, &i) in had.iter().enumerate() { if k % AT_ONCE == 0 { breath().await; } g.take(&grain(i as u32), far, &mut taken); }
    for (k, &i) in from.iter().enumerate() {
        if k % AT_ONCE == 0 { breath().await; }
        if !taken[i as usize] { g.take(&grain(i), far, &mut taken); new.push(i); }
    }
    new
}

/// `at` and `n`: where each grain is and which way it faces with the figure at rest; `of`: the part it is of, for one covers
/// nothing for another: a band lies on a plank, an arm moves and a plate comes off. None for what is no surface, which comes last.
pub async fn thin(at: &[V], n: &[V], of: &[Option<u16>], gap: f32) -> Thin {
    let shown: Vec<u32> = (0..at.len() as u32).filter(|i| of[*i as usize].is_some()).collect();
    let mut order: Vec<u16> = Vec::with_capacity(at.len());
    let mut few = 0;
    let grain = |i: u32| { let k = i as usize; Grain { at: at[k], n: n[k], of: of[k].unwrap_or(0), i } };
    let grid = |all: &[u32], cell: f32| Grid::new(all.iter().map(|i| grain(*i)), cell);
    if !shown.is_empty() {
        let part = |i: u32| of[i as usize].unwrap_or(0) as usize;
        let mut size = vec![0; shown.iter().map(|i| part(*i) + 1).max().unwrap_or(0)];
        for &i in &shown { size[part(i)] += 1; }
        let mut used = vec![0; size.len()];
        let mut had = vec![false; at.len()];
        // Within a step in no order that can be seen, so that any part of it is spread over the whole. `far`: how far apart they are.
        let mut add = |mut new: Vec<u32>, far: f32, order: &mut Vec<u16>| {
            new.sort_by_key(|i| i.wrapping_mul(0x9e37_79b1));
            for i in new {
                let p = part(i);
                if had[i as usize] || size[p] < SMALL && used[p] >= (size[p] as f32 / (far * far)) as usize { continue; }
                (had[i as usize], used[p]) = (true, used[p] + 1);
                order.push(i as u16);
            }
        };
        // Who covers it is chosen first and in one go, which leaves the least open; the coarser steps are chosen from among them.
        breath().await;
        let near = grid(&shown, gap * APART[2]);
        let cover = apart(&near, &shown, &[], gap * APART[2], &grain).await;
        let wide = grid(&cover, gap * APART[0]);
        for far in [APART[0], APART[1]] { let new = apart(&wide, &cover, &order, gap * far, &grain).await; add(new, far, &mut order); }
        add(cover.clone(), APART[2], &mut order);
        few = order.len();
        let mut covers = vec![false; at.len()];
        for &i in &cover { covers[i as usize] = true; }
        let rest: Vec<u32> = shown.iter().copied().filter(|i| !covers[*i as usize]).collect();
        let new = apart(&near, &rest, &[], gap * APART[3], &grain).await;
        add(new, APART[3], &mut order);
        breath().await;
        add(shown, 1., &mut order);
    }
    order.extend((0..at.len()).filter(|i| of[*i].is_none()).map(|i| i as u16));
    Thin { order, few }
}

/// The same for what is grown, by chance: one sees between leaves, and none of them covers another. A quarter of them is few.
pub fn mixed(of: &[Option<u16>]) -> Thin {
    let mut all = all(of);
    let shown = all.few;
    all.order[..shown].sort_by_key(|i| (*i as u32).wrapping_mul(0x9e37_79b1));
    Thin { few: shown / 4, ..all }
}

/// All that shows, and then the rest: for what is only ever seen close by.
pub fn all(of: &[Option<u16>]) -> Thin {
    let (mut order, inside): (Vec<u16>, Vec<u16>) = (0..of.len() as u16).partition(|i| of[*i as usize].is_some());
    let few = order.len();
    order.extend(inside);
    Thin { order, few }
}

#[cfg(test)]
mod tests {
    use crate::same::Same;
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
                    gap = gap.larger(kept.iter().map(|k| (k.0 - q.0).hypotenuse(k.1 - q.1)).fold(9., Alike::smaller) / p.grain);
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
        let (mut bad, mut open_still) = (0, vec![]);
        for f in [Figure::DoorTimber, Figure::DoorStone, Figure::DoorMoss, Figure::DoorCistern, Figure::DoorEmber, Figure::DoorVault] {
            let p = plan(f);
            let n = p.slots.iter().filter(|s| !s.core).count();
            let mut when = vec![0; p.slots.len()];
            for (k, i) in p.thin.order.iter().enumerate() { when[*i as usize] = k; }
            let first = |k: usize| { let when = &when; move |i: usize| when[i] < k };
            let (far, mid) = (open(p, &first(p.thin.few), WIDER[0]), open(p, &first((n / 2).larger(p.thin.few)), WIDER[1]));
            let (was, half) = (open(p, &|i| stripes(i) == 0, 2.), open(p, &|i| stripes(i) <= 1, 1.42));
            println!("{f:?}: open {:.3} and {:.3}, were {:.3} and {:.3}; gaps {:.2} and {:.2}, were {:.2} and {:.2}", far.0, mid.0, was.0, half.0, far.1, mid.1, was.1, half.1);
            if !(far.0 < 0.03 && mid.0 < 0.04 && far.1 < 2.3 && mid.1 < 2.3) { open_still.push(f); }
            let need = |k: usize| (4..60).map(|w| w as f32 * 0.25).find(|w| open(p, &first(k), *w).0 < 0.03).unwrap_or(99.);
            println!("  wide enough: {} for a sixteenth, {} for an eighth, {} for a quarter, {} for three eighths, {} for three quarters", need(n / 16), need(n / 8), need(p.thin.few), need(n * 3 / 8), need(n * 3 / 4));
            for part in [0.75, 0.6, 0.5f32] {
                let bare = open(p, &first((p.thin.few as f32 * part) as usize), 1.3 * WIDER[0] / part.sqrt()).0;
                assert!(bare < 0.04, "{f:?}: {bare:.3} open with {part} of those that cover it");
            }
            bad += (was.0 > 0.03 && half.0 > 0.03 && was.1 > 2.3) as u32;
        }
        assert!(open_still.is_empty(), "one sees through {open_still:?}");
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
            // What is held in the hand is never seen from afar.
            if p.thin.few == n { continue; }
            all += n;
            few += p.thin.few;
        }
        println!("{few} of {all}");
        assert!((0.2..0.34).contains(&(few as f32 / all as f32)), "{few} of {all}");
    }
    /// The berries on a bush are no redder from afar than they are close by.
    #[test]
    fn what_is_small_stays_small() {
        let p = plan(Figure::Bush);
        let mut size = vec![0; p.parts];
        for s in &p.slots { size[s.part as usize] += 1; }
        let small = |of: &[u16]| of.iter().filter(|i| size[p.slots[**i as usize].part as usize] < 60).count();
        let (all, few) = (small(&p.thin.order), small(&p.thin.order[..p.thin.few]));
        println!("{few} of {all} on small parts, {} of {} in all", p.thin.few, p.slots.len());
        assert!(all > 20 && few > 0 && few * 3 <= all, "{few} of {all}");
    }
    /// What it costs, to be read and not held to: a machine is as busy as it is.
    #[test]
    #[ignore]
    fn what_the_order_costs() {
        let time = |at: &[V], n: &[V], of: &[Option<u16>], gap: f32| (0..5).map(|_| { let t = std::time::Instant::now(); std::hint::black_box(crate::slow::now(thin(at, n, of, gap))); t.elapsed().as_secs_f32() * 1000. }).fold(f32::MAX, Alike::smaller);
        // A tree trunk of 20,000.
        let (mut at, mut n) = (vec![], vec![]);
        for z in 0..200 { for a in 0..100 { let t = (a as f32 + 0.5 * (z % 2) as f32) * std::f32::consts::TAU / 100.; n.push(V(t.cosine(), t.sine(), 0.)); at.push(V(t.cosine() * 100. / std::f32::consts::TAU, t.sine() * 100. / std::f32::consts::TAU, z as f32 * 0.87)); } }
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
        let t = std::time::Instant::now();
        for &f in Figure::ALL { std::hint::black_box(crate::slow::now(crate::grain::blueprint(f))); }
        println!("all blueprints, this and the rest: {:.0} ms", t.elapsed().as_secs_f32() * 1000.);
        println!("all {} figures: {sum:.1} ms; the longest {:?} of {} grains: {:.1} ms", Figure::ALL.len(), most.2, most.1, most.0);
    }
}
