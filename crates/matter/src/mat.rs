//! What lies thick on a stone where something grows: leaves over leaves, and caps on their threads, grain by grain. One piece of it, eight
//! units each way like the pages of `lay`, that goes on at its edges where it began. Where there is any, and how thick, the world says.

use crate::same::Same;
use crate::same::Alike;
use crate::lay::ROUND;
use crate::space::hash2;
use std::sync::OnceLock;

/// A grain of it: how light its leaf is there, 0 to 255, and how high that lies over the stone; how round a cap is there, 0 for none; and
/// whether a thread runs through it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Tuft { pub leaf: u8, pub high: u8, pub cap: u8, pub thread: bool }

/// Grains from one leaf to the next, and how long and how broad half of one is; the same for caps, by how round they are.
const APART: i32 = 4;
const LONG: f32 = 4.2;
const BROAD: f32 = 2.2;
const CAPS: i32 = 8;
const CAP: f32 = 3.4;

/// The square of cells round a grain that something could reach it from, each by its number on the piece and how far its middle is from there.
fn about(u: i32, v: i32, apart: i32, salt: u32) -> impl Iterator<Item = ((i32, i32), (f32, f32))> {
    let (a, b) = (u.div_euclid(apart), v.div_euclid(apart));
    (-2..=2).flat_map(move |j| (-2..=2).map(move |i| (a + i, b + j))).map(move |(i, j)| {
        let n = (i.rem_euclid(ROUND / apart), j.rem_euclid(ROUND / apart));
        let at = |k: i32, w: u32| (k as f32 + hash2(n.0, n.1, salt + w)) * apart as f32;
        (n, (u as f32 + 0.5 - at(i, 0), v as f32 + 0.5 - at(j, 1)))
    })
}
/// `v` goes up a wall, or south on a floor.
pub fn at(u: i32, v: i32) -> Tuft {
    let mut o = Tuft::default();
    let mut top = 0.;
    for (n, (x, y)) in about(u, v, APART, 71) {
        let (turn, lies) = (hash2(n.0, n.1, 73) * std::f32::consts::TAU, hash2(n.0, n.1, 74));
        // From its stalk to its tip, and across.
        let (l, w) = ((x * turn.cosine() + y * turn.sine()) / LONG, (y * turn.cosine() - x * turn.sine()) / BROAD);
        let edge = 1. - l * l - (w * (1. + 0.6 * l)).abs();
        if edge <= 0. { continue; }
        // The tip stands off, and what lies higher covers what lies lower.
        let high = 0.15 + 0.6 * lies + 0.2 * l + 0.05 * edge;
        if high <= top { continue; }
        top = high;
        // Lighter the higher it is, dark along its rib and lighter to one side of that.
        let light = 0.18 + 0.7 * lies + 0.12 * l + if w.abs() < 0.22 { -0.12 } else if w > 0. { 0.08 } else { 0. };
        (o.leaf, o.high) = ((light.clamp(0., 1.) * 255.) as u8, (high.clamp(0., 1.) * 255.) as u8);
    }
    let mut far = [f32::MAX; 2];
    for (n, (x, y)) in about(u, v, CAPS, 81) {
        let d = x.hypotenuse(y);
        if d < far[0] { far = [d, far[0]]; } else if d < far[1] { far[1] = d; }
        let r = CAP * (0.3 + 0.7 * hash2(n.0, n.1, 83));
        // Lit from over its left.
        if d < r { o.cap = o.cap.larger(((1. - (x + r * 0.3).hypotenuse(y - r * 0.3) / (r * 1.6)).clamp(0.1, 1.) * 255.) as u8); }
    }
    // They run half way between two caps.
    o.thread = far[1] - far[0] < 0.9;
    o
}
/// All of it, row by row; it is laid once.
pub fn page() -> &'static [Tuft] { static ALL: OnceLock<Vec<Tuft>> = OnceLock::new(); ALL.get_or_init(|| (0..ROUND * ROUND).map(|i| at(i % ROUND, i / ROUND)).collect()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaves_lie_over_all_of_it_and_go_on_past_its_edges() {
        let p = page();
        let share = |is: fn(&Tuft) -> bool| p.iter().filter(|t| is(t)).count() as f32 / p.len() as f32;
        let (leaves, caps, threads) = (share(|t| t.leaf > 0), share(|t| t.cap > 0), share(|t| t.thread));
        println!("{leaves:.2} under leaves, {caps:.2} under caps, {threads:.2} threads");
        assert!(leaves > 0.9 && (0.1..0.5).contains(&caps) && (0.05..0.5).contains(&threads));
        for k in 0..ROUND { assert_eq!((at(-1, k), at(k, ROUND)), (p[(k * ROUND + ROUND - 1) as usize], p[k as usize])); }
    }
}
