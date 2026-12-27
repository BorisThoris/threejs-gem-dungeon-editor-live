//! The near bow bends on its posed limb sections. Its two lengths of string meet at the nock.

use super::{Vertex, face};
use gem_matter::{Part, V};

const FIRST_LIMB: usize = 8;
const SECTIONS: usize = 5;
pub(super) const PARTS: u32 = 20;

type Finish = [f32; 4];
type Ring = [V; 8];
const BEVEL: [(f32, f32); 8] = [
    (-1., -0.65), (-0.65, -1.), (0.65, -1.), (1., -0.65),
    (1., 0.65), (0.65, 1.), (-0.65, 1.), (-1., 0.65),
];

fn ring(part: Part, x: f32, y: f32, z: f32) -> Ring {
    BEVEL.map(|(a, b)| part.put(V(a * x, b * y, z)))
}

fn shell(out: &mut Vec<Vertex>, lower: Ring, upper: Ring, key: f32, finish: impl Fn(usize) -> Finish) {
    for j in 0..lower.len() {
        let k = (j + 1) % lower.len();
        let start = out.len();
        face(out, [lower[j], lower[k], upper[k], upper[j]], finish(j));
        let j = j as f32 * 0.018;
        let k = j + 0.018;
        for (v, local) in out[start..].iter_mut().zip([
            [j, 0., key], [k, 0., key], [k, 0., key + 0.14],
            [j, 0., key], [k, 0., key + 0.14], [j, 0., key + 0.14],
        ]) { v.local = local; }
    }
}

fn end(out: &mut Vec<Vertex>, at: V, ring: Ring, finish: Finish) {
    for j in 0..ring.len() { face(out, [at, ring[j], ring[(j + 1) % ring.len()], at], finish); }
}

fn string_side(side: usize) -> f32 { if side == 0 { -1. } else { 1. } }

fn string_length(side: usize) -> f32 {
    // At rest the string runs from (+/-0.86) on the stave to 0.13 at the nock.
    0.054_f32.hypot(0.13 - string_side(side) * 0.86)
}

fn string_part(side: usize) -> usize { FIRST_LIMB + side * (SECTIONS + 1) + SECTIONS }

pub(crate) fn nock(parts: &[Part]) -> Option<V> {
    let a = parts.get(string_part(0))?.put(V(0., 0., string_length(0)));
    let b = parts.get(string_part(1))?.put(V(0., 0., string_length(1)));
    Some(a.lerp(b, 0.5))
}

pub(super) fn draw(out: &mut Vec<Vertex>, parts: &[Part]) -> u32 {
    let Some(nock) = nock(parts) else { return 0; };
    let grip = parts[0];
    let hide = [0.26, 0.16, 0.10, 0.25];
    let trim = [0.51, 0.35, 0.19, 0.41];
    let wood = [0.39, 0.23, 0.11, 0.31];
    let horn = [0.63, 0.49, 0.34, 0.46];
    let cord = [0.70, 0.66, 0.55, 0.17];
    let binding = [0.47, 0.40, 0.33, 0.15];

    let bottom = ring(grip, 0.034, 0.039, 0.01);
    let top = ring(grip, 0.034, 0.039, 0.35);
    shell(out, bottom, top, 0., |_| hide);
    for j in 1..8 {
        let z = 0.039 + 0.035 * j as f32;
        shell(out, ring(grip, 0.036, 0.042, z), ring(grip, 0.035, 0.041, z + 0.008), z, |_| trim);
    }

    for side in 0..2 {
        let start = FIRST_LIMB + side * (SECTIONS + 1);
        let string = parts[string_part(side)];
        let tip = Part { at: string.at, turn: parts[start + SECTIONS - 1].turn };
        let limb = |j| {
            let frame = if j == SECTIONS { tip } else { parts[start + j] };
            let u = j as f32 / SECTIONS as f32;
            ring(frame, 0.030 - 0.017 * u, 0.051 - 0.039 * u, 0.)
        };
        let mut lower = limb(0);
        for j in 1..=SECTIONS {
            let upper = limb(j);
            shell(out, lower, upper, j as f32 * 0.14, |flat| {
                if j == SECTIONS { trim }
                else if flat == 1 || flat == 5 { horn }
                else if flat % 2 == 0 { trim } else { wood }
            });
            lower = upper;
        }
        end(out, tip.at, lower, trim);
        // Keep both halves on the same centre even after a release or a view reflection.
        let z = string_length(side);
        let mut strand = |a, b, radius, finish| {
            let mut last = string;
            last.at = nock;
            shell(out, ring(string, radius, radius, a), ring(last, radius, radius, b), 0., |_| finish);
        };
        strand(0., 0., 0.0055, cord);
        strand(z * 0.91, 0., 0.008, binding);
    }
    PARTS
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, Figure, Zone, hands, plan, pose};

    #[test]
    fn both_string_halves_follow_the_arrow_nock_through_the_bow_pose() {
        let mut parts = vec![];
        let mut mesh = vec![];
        let bow = Figure::ArmBow;
        let p = plan(bow);
        assert!(p.slots.iter().filter(|s| s.zone == Zone::Held).all(|s| u32::from(s.part) < PARTS));
        assert!(p.slots.iter().filter(|s| matches!(s.zone, Zone::ArmL | Zone::ArmR)).all(|s| u32::from(s.part) >= PARTS));
        for pull in [0., 0.25, 0.6, 1.] {
            pose(bow, Act::Cast, pull, &mut parts);
            let (tail, _) = hands::nocked(Act::Cast, pull);
            assert!((nock(&parts).unwrap() - tail).len() < 0.001);
            for phase in [0., 0.12, 0.19, 0.43, 1.] {
                hands::bow_release(pull, phase, &mut parts);
                let n = nock(&parts).unwrap();
                for side in 0..2 {
                    let p = parts[string_part(side)];
                    assert!((p.put(V(0., 0., string_length(side))) - n).len() < 0.001);
                }
                mesh.clear();
                assert_eq!(draw(&mut mesh, &parts), PARTS);
                assert!(mesh.iter().all(|v| v.at.iter().all(|a| a.is_finite())));
            }
        }
    }
}
