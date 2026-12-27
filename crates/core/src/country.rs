//! The lie of the country over the dungeon, before anybody built on it: how high it is at a point, and where its hills, its valley and
//! its falling water are. `land.rs` builds on it and makes tiles of it; who else needs a place takes it from here.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ravine;
use crate::land::{H, SLOPE, TOWER_H, W, YARD_H, dice, lumps, smooth};

/// Where the river comes over the mountain, falls, and goes to the lake. Downhill all the way.
pub const STREAM: [(f32, f32); 6] = [(77., 4.), (77., 14.5), (77., 19.5), (75., 25.), (78., 30.5), (82., 38.)];
/// How many tiles wide its bed is, and how deep it is over the middle of that.
pub const RIVER: (i32, f32) = (6, 0.85);
/// A runnel across the valley floor, with its spring on the shelf and its mouth in the lake.
pub fn stream(seed: u32) -> [(f32, f32); 6] {
    let mut path = STREAM;
    for (i, p) in path.iter_mut().enumerate().skip(3) {
        p.0 += (dice(seed, -82, i as i32) - 0.5) * 4.;
    }
    path
}
/// The keeper's three stations must all fit inside the surviving ring of stone.
pub fn tower(seed: u32) -> (i32, i32) {
    (55 + i32::from(dice(seed, -81, 0) > 0.5), 16 + i32::from(dice(seed, -81, 1) > 0.5))
}
/// How high its bed is at each of them.
const BED: [f32; 6] = [16.6, 16., 2.05, 2., 1., -0.5];
/// The rock it springs on: x, y, width, depth. Over its south side it falls.
pub const SHELF: (i32, i32, i32, i32) = (70, 3, 12, 12);
/// The pool under it: half of how wide and how deep it is on the map.
pub const POOL: (f32, f32) = (6.2, 4.6);
/// How far from the middle of that, 1 at its shore.
/// How high it stands in it.
const STANDS: f32 = BED[3] + RIVER.1;
pub fn pool(x: f32, y: f32) -> f32 { let x = x - STREAM[2].0; (x / if x < 0. { POOL.0 + 1.4 } else { POOL.0 }).hypotenuse((y - STREAM[2].1) / POOL.1) }
/// Rises with a level top, for a tree that can be seen from far away; the last lies low, in the wood.
pub const ELDERS: [(f32, f32); 4] = [(37., 60.), (66., 24.), (94., 59.), (27., 40.)];
/// Ground kept free in the middle, by the mountains, the wood and the shore; and how far round something may be felt of what is there.
pub const SCARS: [(f32, f32, f32); 3] = [(20., 52., 20.), (20., 21., 12.), (50., 73., 13.)];
/// Where the village goes down a step, west and east of `x`; and its walls' gaps.
pub const TERRACE: [(i32, i32, i32); 2] = [(77, 87, 76), (88, 98, 74)];
pub const STEPS: [i32; 2] = [86, 87];

/// Dips in the western meadow; the ground under the last of them is hollow.
pub const DIPS: [(f32, f32); 3] = [(42., 42.), (40., 46.), (41., 56.)];
/// A round place south of the crag on the watch hill's shoulder, where snow does not lie; and the foot of a rock face west of that, which has a crack.
pub const WARM: (f32, f32) = (48.5, 32.);
pub const CRACK: (f32, f32) = (39., 21.);
/// An island in the lake, and how far it is across from its middle.
pub const ISLE: (f32, f32, f32) = (89., 43., 2.4);
/// How deep the lake is there, `lake` counted from its middle.
pub fn depth(lake: f32) -> f32 { 2.4 * smooth(1. - lake) + 0.2 }

/// The higher of two, without a seam where they meet.
fn over(a: f32, b: f32, soft: f32) -> f32 { let h = (0.5 + 0.5 * (a - b) / soft).clamp(0., 1.); b + (a - b) * h + soft * h * (1. - h) }
fn under(a: f32, b: f32, soft: f32) -> f32 { -over(-a, -b, soft) }
/// Where nothing grows that would hide the stream, its fall, or the first look at the lake from the yard's east gap.
pub(crate) fn bare(seed: u32, x: f32, y: f32) -> bool { along((x, y), &STREAM[..3]).0 < 7. || along((x, y), &stream(seed)[2..]).0 < 3.5 || (65. ..77.).contains(&x) && (49. ..56.).contains(&y) }
/// How far a point is from a line through some others, and how far along: in pieces, and parts of one.
pub(crate) fn along(at: (f32, f32), line: &[(f32, f32)]) -> (f32, f32) {
    let mut best = (f32::MAX, 0.);
    for (k, p) in line.windows(2).enumerate() {
        let (d, q) = ((p[1].0 - p[0].0, p[1].1 - p[0].1), (at.0 - p[0].0, at.1 - p[0].1));
        let t = ((d.0 * q.0 + d.1 * q.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0., 1.);
        let off = (q.0 - d.0 * t).hypotenuse(q.1 - d.1 * t);
        if off < best.0 { best = (off, k as f32 + t); }
    }
    best
}

/// The hollow under that, and its floor: a hand over the water in the basin.
pub fn behind(x: i32, y: i32) -> bool { (73..=80).contains(&x) && (13..=14).contains(&y) || y == 12 && [75, 76, 79].contains(&x) }
pub const BEHIND_H: f32 = 3.25;
/// Where the river runs over the ground: nothing but what it has not carried off.
pub(crate) fn scoured(x: i32, y: i32) -> bool { let at = (x as f32 + 0.5, y as f32 + 0.5); y >= SHELF.1 + SHELF.3 && (pool(at.0, at.1) < 1.05 || along(at, &STREAM[2..]).0 < RIVER.0 as f32 * 0.5) }
/// A channel water once ran in, from the back wall of it down to the pool: in which column, from where, and how high its bed is there.
/// It is dry until somebody comes out there (`World::hollow_runs`), out of a hole so far over it.
#[allow(clippy::approx_constant, reason = "The river bed is measured in tiles.")]
pub const RUN: (i32, i32, [f32; 3]) = (76, 12, [3.2, 3.14, 3.08]);
const SPOUTS: f32 = 0.95;
pub fn spout() -> crate::stream::Spring { crate::stream::Spring { x: RUN.0, y: RUN.1 - 1, wide: 1, high: Some(RUN.2[0] + SPOUTS), deep: crate::tuning::stream::STANDS } }
/// The floor of it, which nobody has made even.
pub(crate) fn hollow(seed: u32, x: i32, y: i32) -> f32 {
    if x == RUN.0 && let Some(z) = usize::try_from(y - RUN.1).ok().and_then(|k| RUN.2.get(k)) { return *z; }
    BEHIND_H + 0.24 * (lumps(seed ^ 20, x, y, 1.6) - 0.3)
}
/// The way in there beside the water: rock with a drop to the pool, that nothing has worn down.
pub fn ledge(x: i32, y: i32) -> bool { behind(x, y) || (80..=82).contains(&x) && y == 15 || (82..=84).contains(&x) && (16..=24).contains(&y) }
/// Whether the first of two tiles is that rock and the other the pool under it.
pub fn worn(a: (i32, i32), b: (i32, i32)) -> bool { ledge(a.0, a.1) && !ledge(b.0, b.1) && pool(b.0 as f32 + 0.5, b.1 as f32 + 0.5) < 1.1 }
pub fn on_shelf(x: i32, y: i32) -> bool { (SHELF.0..SHELF.0 + SHELF.2).contains(&x) && (SHELF.1..SHELF.1 + SHELF.3).contains(&y) }

/// Above the drop the stream spreads out on the shelf. The high bank on the east
/// keeps the way behind it dry. A harder rib left in the wider western shallows
/// divides off a strand, fed from above the point where the rib surfaces.
fn lip(seed: u32, x: i32, y: i32) -> f32 {
    let (spring, brink) = (STREAM[0], STREAM[1]);
    let along = ((y as f32 + 0.5 - spring.1) / (brink.1 - spring.1)).clamp(0., 1.);
    let bed = BED[0] + (BED[1] - BED[0]) * along;
    let half = RIVER.0 as f32 * 0.5;
    let across = x as f32 + 0.5 - brink.0;
    let grain = dice(seed ^ 0x726f_636b, x, brink.1 as i32);
    if across > half { return bed + RIVER.1 * (1. + across - half + 0.65 * grain); }
    // Leave two tiles for the side channel so the outer bank cannot pinch it shut.
    let first = SHELF.0 + 2;
    let width = (brink.0 - half) as i32 - first;
    let rib = first + ((dice(seed, SHELF.0, SHELF.1) * width as f32) as i32).smaller(width - 1);
    let rise = if x == rib { 2. + 1.5 * grain } else {
        // A shallow, rough bed, scoured deepest on the line of the spring.
        let bank = if across < 0. { brink.0 - SHELF.0 as f32 } else { half };
        let off = across / bank;
        (0.12 + 0.3 * grain) * off * off
    };
    bed + RIVER.1 * rise * smooth((along - 0.3) / 0.55)
}

fn even(at: (f32, f32), h: f32, to: f32, (l, t, r, b): (f32, f32, f32, f32)) -> f32 {
    let d = (l - at.0).larger(at.0 - r).larger(0.).hypotenuse((t - at.1).larger(at.1 - b).larger(0.));
    h + (to - h) * smooth(1. - d / 6.)
}

/// The uncut hills, before the survey picks a place for the bridge.
pub(crate) fn upland(seed: u32, x: i32, y: i32) -> f32 {
    let at = (x as f32 + 0.5, y as f32 + 0.5);
    let far = |p: (f32, f32)| (at.0 - p.0).hypotenuse(at.1 - p.1);
    let roll = |salt: u32, size: f32| lumps(seed ^ salt, x, y, size) - 0.5;
    let mut h = 1.5 + 1.5 * roll(5, 11.) + 1.3 * roll(12, 19.) + 2.6 * smooth((34. - at.1) / 24.);
    // The yard on its shoulder, and the watch hill over it.
    let (a, b) = ((46. - at.0).larger(at.0 - 66.).larger(0.), (36. - at.1).larger(at.1 - 62.).larger(0.));
    h = over(h, YARD_H - 0.3 * (a.hypotenuse(b) - 0.5).larger(0.), 0.8);
    let (tx, ty) = tower(seed);
    h = over(h, TOWER_H - (SLOPE - 0.05) * (far((tx as f32, ty as f32)) - 6.5).larger(0.) - 0.6 * roll(13, 6.) * smooth((far((tx as f32, ty as f32)) - 7.) / 4.), 1.);
    // West of it a long ridge with a saddle where the road goes over, and another in the north-east.
    let shift = |k| (dice(seed, -80, k) - 0.5) * 9.;
    let (off, k) = along(at, &[(32. + shift(0), 41. + shift(1)), (35. + shift(2), 52.), ELDERS[0]]);
    h = over(h, 4.3 - 1.5 * smooth(1. - (at.1 - 51.).abs() / 6.) - (SLOPE - 0.05) * (off - 1.2 - 1.8 * smooth(k - 1.)).larger(0.), 0.8);
    h = over(h, 6. - (SLOPE - 0.03) * (along(at, &[(65., 19.), ELDERS[1], (67., 30.)]).0 - 2.).larger(0.), 0.7);
    h = over(h, 2.7 - 0.25 * (far(ELDERS[2]) - 3.).larger(0.), 0.6);
    for (i, p) in DIPS.into_iter().enumerate() {
        let center = (p.0 - shift(3 + 2 * i as i32).abs() * 0.55, p.1 + shift(4 + 2 * i as i32) * 0.6);
        h -= 0.7 * smooth(1.4 - far(center) / 2.6);
    }
    // Low and even, where something is to lie.
    h = even(at, h, 1.6, (73., 59., 85., 67.));
    h = even(at, h, 0.9, (27., 70., 42., 80.));
    h = even(at, h, 0.6, (45., 69., 55., 78.));
    if (77..=98).contains(&x) && y >= 68 { h = even(at, h, if y < TERRACE[(x > TERRACE[0].1) as usize].2 { 2.4 } else { 1. }, (78., 69., 98., 82.)); }
    h
}

/// `lake` counts from its middle, 1 at the shore; `inland` is tiles from the sea.
pub fn height(seed: u32, x: i32, y: i32, lake: f32, inland: f32) -> f32 {
    height_in(seed, x, y, lake, inland, &ravine::Cut::new(seed))
}
pub(crate) fn height_in(seed: u32, x: i32, y: i32, lake: f32, inland: f32, cut: &ravine::Cut) -> f32 {
    let at = (x as f32 + 0.5, y as f32 + 0.5);
    if on_shelf(x, y) { return lip(seed, x, y); }
    if ledge(x, y) { return BEHIND_H - 0.11 * (y as f32 - 18.).larger(0.); }
    if let Some(deep) = cut.floor(x, y) { return deep; }
    let far = |p: (f32, f32)| (at.0 - p.0).hypotenuse(at.1 - p.1);
    let mut h = valley(seed, x, y, even(at, upland(seed, x, y), cut.high, cut.heads()));
    // Down to the lake and the sea.
    if far((ISLE.0, ISLE.1)) < ISLE.2 { return 0.5 - 0.35 * far((ISLE.0, ISLE.1)); }
    h = under(h, -0.4 + (lake - 1.) * 4.2, 0.4);
    under(h, -1.35 + inland * 0.42, 0.5)
}

pub(crate) fn valley(seed: u32, x: i32, y: i32, mut h: f32) -> f32 {
    let at = (x as f32 + 0.5, y as f32 + 0.5);
    let roll = |salt: u32, size: f32| lumps(seed ^ salt, x, y, size) - 0.5;
    // The valley: its water has cut down into whatever was there.
    let (off, k) = along(at, &stream(seed)[2..]);
    let i = (k as usize).min(2);
    let bed = BED[i + 2] + (BED[i + 3] - BED[i + 2]) * (k - i as f32);
    let basin = pool(at.0, at.1);
    let half = RIVER.0 as f32 * 0.5 - 0.6;
    h = under(h, bed + RIVER.1 + 0.15 + (SLOPE - 0.05) * (off - half - 0.9).larger(0.) + 0.3 * roll(14, 4.).larger(0.), 0.3);
    // It has thrown up its own banks, where the land lies lower than it.
    if off < 9. { h = h.larger(bed + RIVER.1 + 0.12 - (SLOPE - 0.05) * (off - half - 2.).larger(0.)); }
    // Deepest in the middle, where most of it runs.
    let bed = bed + 0.5 * (off / half).raised(2);
    if off < half { h = bed; }
    // Water lands in front of the hollow, and beside that one gets in with dry feet.
    if basin < if at.0 < STREAM[2].0 { 1.15 } else { 1.45 } {
        // What comes down has dug its hole right where it lands.
        h = if basin < 1. && at.1 < 18. && (72. ..80.).contains(&at.0) { STANDS - 1.8 + 0.3 * roll(14, 3.) } else if basin < 1. { STANDS - 0.1 - 1.5 * smooth((1. - basin) * 1.6) } else if at.1 > STREAM[2].1 && off < half { bed.smaller(STANDS) } else { STANDS + 0.3 };
    }
    h
}
const _: () = assert!(W == 112 && H == 96);
