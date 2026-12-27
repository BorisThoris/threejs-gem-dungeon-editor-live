//! The near bow bends on its posed limb sections. Its two lengths of string meet at the nock.

use super::{Vertex, face, grip, round};
use gem_matter::{Figure, Part, V, hands::SHAFT};
use std::f32::consts::TAU;
use std::sync::OnceLock;

const FIRST_LIMB: usize = 8;
const SECTIONS: usize = 5;
pub(super) const PARTS: u32 = 20;
const ARROW_SHAFT_PARTS: u32 = 5;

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

/// The same shaft, collar, and three feather vanes fit every head. The special tips
/// keep their own material and shape data.
pub(super) fn arrow(out: &mut Vec<Vertex>, f: Figure, parts: &[Part]) -> u32 {
    let Some(shaft) = parts.first().copied() else { return 0; };
    let broad = f == Figure::Arrow;
    let (mesh, count) = arrow_mesh(broad);
    let tail = shaft.at - shaft.turn.2 * 0.015;
    out.extend(mesh.iter().map(|v| grip::set(*v, tail, shaft.turn, [1.; 4])));
    count
}

fn arrow_mesh(broad: bool) -> (&'static [Vertex], u32) {
    static ARROWS: [OnceLock<Vec<Vertex>>; 2] = [const { OnceLock::new() }; 2];
    let geometry = ARROWS[usize::from(broad)].get_or_init(|| {
        let mut out = vec![];
        let row = |z, x, y| (V(0., 0., z), x, y);
        let wood = [0.53, 0.34, 0.17, 0.28];
        let sinew = [0.32, 0.25, 0.17, 0.20];
        let steel = [0.59, 0.61, 0.62, 0.84];
        round(&mut out, &[row(0., 0.010, 0.011), row(0.022, 0.014, 0.014),
            row(0.11, 0.014, 0.014), row(0.65, 0.015, 0.015), row(SHAFT - 0.051, 0.016, 0.016)],
            &[sinew, wood, wood, wood]);
        round(&mut out, &[row(SHAFT - 0.142, 0.015, 0.015), row(SHAFT - 0.120, 0.021, 0.021),
            row(SHAFT - 0.062, 0.021, 0.021), row(SHAFT - 0.050, 0.017, 0.017)], &[sinew, wood, sinew]);
        for i in 0..3 {
            let (s, c) = (TAU * i as f32 / 3.).sin_cos();
            let at = |r, z| V(c * r, s * r, z);
            let surface = if i == 0 { [0.59, 0.24, 0.14, 0.14] } else { [0.71, 0.61, 0.43, 0.14] };
            let outline = [at(0.012, 0.030), at(0.036, 0.060), at(0.032, 0.114), at(0.012, 0.164)];
            face(&mut out, outline, surface);
            for j in 0..5 {
                let t = j as f32 * 0.16 + 0.10;
                let top = outline[1].lerp(outline[2], t);
                let root = outline[0].lerp(outline[3], t + 0.12);
                let rise = V(-s * 0.002, c * 0.002, 0.);
                face(&mut out, [root + rise, top + rise, top + V(0., 0., 0.005) + rise,
                    root + V(0., 0., 0.006) + rise], surface.map(|v| v * 0.75));
            }
        }
        if broad {
            let base = SHAFT - 0.109;
            for k in [-1., 1.] {
                let lead = V(0., 0., SHAFT);
                let barb = V(k * 0.041, 0., base);
                let heel = V(0., 0., base + 0.019);
                for s in [-1., 1.] {
                    let ridge = V(0., s * 0.010, base + 0.063);
                    face(&mut out, [lead, barb, ridge, lead], steel);
                    face(&mut out, [barb, heel, ridge, barb], steel.map(|v| v * 0.81));
                }
            }
        }
        out
    });
    (geometry, ARROW_SHAFT_PARTS + u32::from(broad))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, Zone, hands, plan, pose};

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

    #[test]
    fn an_arrow_mesh_keeps_the_shaft_and_preserves_special_heads() {
        let mut parts = vec![];
        for i in 0..9 {
            let f = Figure::Arrow.look(i);
            pose(f, Act::Idle, 0., &mut parts);
            let mut mesh = vec![];
            let count = arrow(&mut mesh, f, &parts);
            assert_eq!(count, ARROW_SHAFT_PARTS + u32::from(i == 0));
            assert_eq!(parts.len() == count as usize, i == 0);
            assert!(mesh.iter().any(|v| v.at[2] < 0.005));
        }
    }
}
