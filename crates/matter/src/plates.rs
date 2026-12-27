//! The plates of the rooms that ask something: a stone pan let into the floor with a plate of iron in it that sinks under a foot. What it
//! stands for is cut into the iron, and ether lies in the cut. As in `props`: x is right, y towards the viewer, z up.

use crate::palette::*;
use crate::sdf::*;

/// The four signs of a room that shows them one after the other.
const RUNES: [&str; 4] = [
    "..###..|.#...#.|#..#..#|#.###.#|#..#..#|.#...#.|..###..",
    "#.....#|.#...#.|..#.#..|...#...|..#.#..|.#...#.|#.....#",
    "...#...|..###..|.#.#.#.|#..#..#|...#...|...#...|.#####.",
    "#######|#.....#|#.###.#|#.#.#.#|#.#...#|#.#####|#......",
];
/// Pips as on a die: three columns and three rows, counted from the top left.
const PIPS: [&[usize]; 6] = [&[4], &[2, 6], &[2, 4, 6], &[0, 2, 6, 8], &[0, 2, 4, 6, 8], &[0, 2, 3, 5, 6, 8]];
// The floor under a pressed plate is still whole. Leave the bottom of the cut clear of it.
const STROKE: f32 = 0.085;
const DEEP: f32 = 0.04;
pub(crate) fn height(down: f32) -> f32 { 0.13 - 0.06 * down }

pub(crate) fn groove(m: &mut Model, z: f32) {
    let ether = mat(ETHER).up(-0.6).glow(0.3);
    m.cut(ether, block(3.5 * STROKE, 3.5 * STROKE, DEEP, 0.), v(0., 0., z));
}

// All figure poses take a position in the unit interval.
const STEPS: f32 = (RUNES.len() + PIPS.len()) as f32;
pub fn position(sign: usize) -> f32 { sign as f32 / STEPS }

/// The same iron face fits every pan. Where a stroke runs, the iron slides below the ether.
/// Keep the parts in their original order so each sign needs only a pose, not a new figure.
pub(crate) fn face(m: &mut Model, position: Option<f32>) {
    let sign = position.map(|t| (t * STEPS).round() as usize);
    let rows = sign.and_then(|n| RUNES.get(n)).map(|r| r.as_bytes());
    let pips = sign.and_then(|n| n.checked_sub(RUNES.len())).and_then(|n| PIPS.get(n));
    for y in 0..7 {
        for x in 0..7 {
            let cut = rows.is_some_and(|r| r[y * 8 + x] == b'#')
                || pips.is_some_and(|p| x % 3 == 0 && y % 3 == 0 && p.contains(&(y + x / 3)));
            let z = if cut { -2. * DEEP } else { 0. };
            let at = |i: usize| (i as f32 - 3.) * STROKE;
            m.put(mt(IRON, -1.4), block(STROKE / 2., STROKE / 2., DEEP / 2., 0.), v(at(x), at(y), z));
        }
    }
}

/// Centre of each iron piece relative to the ground.
pub fn face_at(down: f32) -> f32 { height(down) - DEEP / 2. }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Act, Figure, Stuff, plan, pose};

    #[test]
    fn ten_marks_in_the_iron_stay_above_the_floor_when_pressed() {
        let mut signs = std::collections::BTreeSet::new();
        for sign in 0..10 {
            let mut up = None;
            for down in [0., 1.] {
                // Look straight into the middle of every square of the posed, sampled plate.
                let mut top = [(-1., Stuff::Stone); 49];
                for (f, t, z) in [(Figure::PuzzlePlate, down, 0.), (Figure::PlateFace, position(sign), face_at(down))] {
                    let mut parts = vec![];
                    pose(f, Act::Open, t, &mut parts);
                    for s in &plan(f).slots {
                        let p = yaw(std::f32::consts::FRAC_PI_2).go(parts[s.part as usize].put(s.at));
                        let (x, y) = (p.0 / STROKE + 3., p.1 / STROKE + 3.);
                        if (x - x.round()).abs() > 0.26 || (y - y.round()).abs() > 0.26 || !(0. ..=6.).contains(&x.round()) || !(0. ..=6.).contains(&y.round()) { continue; }
                        let cell = &mut top[y.round() as usize * 7 + x.round() as usize];
                        if p.2 + z > cell.0 { *cell = (p.2 + z, s.stuff); }
                    }
                }
                let mark = top.map(|(h, stuff)| {
                    assert!(h > 0. && matches!(stuff, Stuff::Ether | Stuff::Iron), "{sign}: {h}, {stuff:?}");
                    assert_eq!(h < height(down) - 0.03, stuff == Stuff::Ether);
                    stuff == Stuff::Ether
                });
                if let Some((was, old)) = up {
                    assert_eq!(was, mark);
                    assert!(top.iter().zip(old).all(|(a, b): (&(f32, Stuff), (f32, Stuff))| (b.0 - a.0 - 0.06).abs() < 0.001));
                } else {
                    if sign >= 4 { assert_eq!(mark.iter().filter(|v| **v).count(), sign - 3); }
                    assert!(signs.insert(mark), "duplicate sign {sign}");
                    up = Some((mark, top));
                }
            }
        }
    }
}
