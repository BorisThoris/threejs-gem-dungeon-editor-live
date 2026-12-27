//! The nock, wood, fletching and head follow one flight pose from the hand to the place they land.

use super::{Vertex, face, grip, round};
use super::handheld::{BRASS, EDGE, IRON, OAK, STEEL};
use gem_matter::{Figure, Part, V, hands::shaft_length, plan};
use std::f32::consts::TAU;
use std::sync::OnceLock;

type Finish = [f32; 4];
const WRAP: Finish = [0.32, 0.25, 0.17, 0.20];
const WOOD: Finish = [0.53, 0.34, 0.17, 0.28];
const DARK: Finish = [0.22, 0.14, 0.10, 0.16];

pub(super) fn draws(f: Figure) -> bool { super::is_arrow(f) || f == Figure::CrossbowBolt }

pub(super) fn draw(out: &mut Vec<Vertex>, f: Figure, parts: &[Part]) -> u32 {
    let count = plan(f).parts;
    if parts.len() != count { return 0; }
    let shaft = parts[0];
    let bolt = f == Figure::CrossbowBolt;
    let tail = shaft.at - shaft.turn.2 * if bolt { 0.01 } else { 0.015 };
    static SHAFTS: [OnceLock<Vec<Vertex>>; 10] = [const { OnceLock::new() }; 10];
    let index = if bolt { 9 } else { f as usize - Figure::Arrow as usize };
    let mesh = SHAFTS[index].get_or_init(|| make(f, bolt));
    out.extend(mesh.iter().map(|&v| grip::set(v, tail, shaft.turn, [1.; 4])));
    count as u32
}

fn row(z: f32, radius: f32) -> (V, f32, f32) { (V(0., 0., z), radius, radius) }

fn make(f: Figure, bolt: bool) -> Vec<Vertex> {
    let mut mesh = vec![];
    let length = shaft_length(f);
    let wood = if bolt { OAK } else { WOOD };
    let (radius, fletch) = if bolt { (0.0105, 0.61) } else { (0.014, 1.) };
    let shoulder = length - if bolt { 0.061 } else { 0.083 };
    round(&mut mesh, &[
        row(0., radius * 0.70), row(0.022, radius), row(0.12 * fletch, radius),
        row(shoulder - 0.021, radius * 1.07), row(shoulder + 0.014, radius * 1.12),
    ], &[DARK, wood, wood, wood]);
    round(&mut mesh, &[
        row(shoulder - 0.036, radius), row(shoulder - 0.027, radius * 1.22),
        row(shoulder + 0.014, radius * 1.22), row(shoulder + 0.020, radius),
    ], &[WRAP, WRAP, wood]);
    for i in 0..3 {
        let (s, c) = (TAU * i as f32 / 3.).sin_cos();
        let at = |r, z| V(c * r, s * r, z * fletch);
        let width = if bolt { 0.024 } else { 0.031 };
        let surface = if i == 0 { [0.53, 0.25, 0.16, 0.14] } else { [0.66, 0.57, 0.42, 0.14] };
        let root = [at(radius * 0.9, 0.029), at(radius * 0.9, 0.157)];
        let edge = [at(width, 0.055), at(width * 0.83, 0.112)];
        face(&mut mesh, [root[0], edge[0], edge[1], root[1]], surface);
        for j in 0..5 {
            let t = j as f32 * 0.167 + 0.10;
            let crest = edge[0].lerp(edge[1], t);
            let spine = root[0].lerp(root[1], t + 0.12);
            let lift = V(-s * 0.0007, c * 0.0007, 0.);
            let stroke = V(0., 0., 0.004 * fletch);
            face(&mut mesh, [spine + lift, crest + lift, crest + stroke + lift, spine + stroke + lift],
                [surface[0] * 0.80, surface[1] * 0.80, surface[2] * 0.80, surface[3]]);
        }
    }
    head(&mut mesh, f, length);
    mesh
}

fn head(out: &mut Vec<Vertex>, f: Figure, length: f32) {
    use Figure::*;
    let at = |z| V(0., 0., length - z);
    let profile = |z, r| row(length - z, r);
    match f {
        Arrow => {
            for side in [-1., 1.] {
                let barb = at(0.103) + V(side * 0.036, 0., 0.);
                for bevel in [-1., 1.] {
                    let ridge = at(0.045) + V(0., bevel * 0.008, 0.);
                    face(out, [at(0.), barb, ridge, at(0.)], EDGE);
                    face(out, [barb, at(0.086), ridge, barb], STEEL);
                }
            }
        }
        Bodkin | CrossbowBolt => {
            let (width, base) = if f == Bodkin { (0.019, 0.110) } else { (0.017, 0.072) };
            let corners = [V(width, 0., 0.), V(0., width * 0.72, 0.), V(-width, 0., 0.), V(0., -width * 0.72, 0.)];
            let collar = at(base);
            let heel = at(base * 0.72);
            for (i, &a) in corners.iter().enumerate() {
                let b = corners[(i + 1) % corners.len()];
                face(out, [collar + a * 0.66, collar + b * 0.66, heel + b, heel + a], IRON);
                let tint = if i % 2 == 0 { EDGE } else { STEEL };
                face(out, [heel + a, heel + b, at(0.), heel + a], tint);
            }
        }
        Blunt => round(out, &[profile(0.114, 0.014), profile(0.087, 0.031),
            profile(0.067, 0.044), profile(0.023, 0.046), profile(0., 0.036)], &[OAK, WOOD, WRAP, DARK]),
        TowArrow => {
            round(out, &[profile(0.12, 0.013), profile(0.105, 0.028), profile(0.083, 0.036),
                profile(0.055, 0.038), profile(0.023, 0.031), profile(0., 0.011)],
                &[[0.45, 0.22, 0.14, 0.15], [0.35, 0.16, 0.11, 0.12], [0.55, 0.27, 0.17, 0.14]]);
            for z in [0.102, 0.092, 0.082] {
                let r = 0.029 + (0.102 - z) * 0.36;
                round(out, &[profile(z + 0.002, r), profile(z - 0.001, r * 1.02)], &[WRAP]);
            }
        }
        RattleArrow => {
            round(out, &[profile(0.111, 0.021), profile(0.087, 0.026), profile(0.042, 0.049),
                profile(0.020, 0.044), profile(0.016, 0.037), profile(0.024, 0.033)],
                &[IRON, BRASS, BRASS, EDGE, DARK]);
            round(out, &[profile(0.027, 0.015), profile(0.015, 0.026), profile(0.005, 0.020), profile(0., 0.011)],
                &[IRON, STEEL, IRON]);
        }
        LineArrow => {
            for side in [-1., 1.] {
                let root = at(0.086);
                let tip = at(0.);
                let hook = at(0.119) + V(0.051 * side, 0., 0.);
                let shoulder = at(0.069) + V(0.021 * side, 0., 0.);
                for bevel in [-1., 1.] {
                    let ridge = root + V(0.013 * side, bevel * 0.008, 0.);
                    face(out, [tip, shoulder, ridge, tip], EDGE);
                    face(out, [shoulder, hook, ridge, shoulder], STEEL);
                    face(out, [hook, root, ridge, hook], IRON);
                    face(out, [root, tip, ridge, root], STEEL);
                }
            }
        }
        WaterArrow | BileArrow | BalmArrow => {
            let liquid = match f {
                WaterArrow => [0.25, 0.55, 0.74, 0.88],
                BileArrow => [0.42, 0.55, 0.21, 0.82],
                _ => [0.21, 0.62, 0.52, 0.88],
            };
            round(out, &[profile(0.113, 0.018), profile(0.100, 0.033), profile(0.087, 0.036)], &[WRAP, BRASS]);
            round(out, &[profile(0.098, 0.025), profile(0.082, 0.036), profile(0.054, 0.041),
                profile(0.027, 0.033), profile(0., 0.009)], &[liquid]);
            round(out, &[profile(0.093, 0.035), profile(0.088, 0.039), profile(0.083, 0.038)], &[BRASS, EDGE]);
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, pose};

    #[test]
    fn every_shaft_has_a_finite_head_at_its_scored_tip() {
        let all = (0..9).map(|look| Figure::Arrow.look(look)).chain(std::iter::once(Figure::CrossbowBolt));
        let mut parts = vec![];
        for f in all {
            pose(f, Act::Idle, 0., &mut parts);
            let mut mesh = vec![];
            assert_eq!(draw(&mut mesh, f, &parts) as usize, parts.len());
            assert!(mesh.iter().all(|v| v.at.iter().all(|x| x.is_finite())
                && super::super::vector(v.normal).len() > 0.9), "{f:?} has a degenerate face");
            let (min, max) = mesh.iter().fold((f32::INFINITY, f32::NEG_INFINITY),
                |(min, max), v| (min.min(v.at[2]), max.max(v.at[2])));
            assert!(min.abs() < 0.001 && (max - shaft_length(f)).abs() < 0.001, "{f:?} bounds {min}..{max}");
        }
    }
}
