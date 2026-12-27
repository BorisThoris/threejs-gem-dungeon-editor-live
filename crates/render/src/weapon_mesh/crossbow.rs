//! Walnut, plates, and cord around the existing stock and draw positions.

use super::{Vertex, face, firearms::beam, grip, round};
use super::handheld::{BRASS, EDGE, IRON, OAK, STEEL};
use gem_matter::{Figure, Part, V, hands};
use std::f32::consts::TAU;
use std::sync::OnceLock;

const FIRST_LIMB: [usize; 2] = [10, 19];
const STOCK_PARTS: u32 = 25;
const STOCK_ANCHOR: V = V(0.008, 0., 0.34);
const WALNUT: [f32; 4] = [0.28, 0.145, 0.076, 0.22];
const LEATHER: [f32; 4] = [0.16, 0.115, 0.09, 0.24];
const CORD: [f32; 4] = [0.58, 0.47, 0.33, 0.22];

fn stock() -> &'static [Vertex] {
    static MESH: OnceLock<Vec<Vertex>> = OnceLock::new();
    MESH.get_or_init(|| {
        let mut mesh = vec![];
        let row = |x, z, h, w| (V(x, 0., z), h, w);
        round(&mut mesh, &[
            row(0.061, -0.39, 0.065, 0.048), row(0.056, -0.36, 0.073, 0.051),
            row(0.049, -0.22, 0.068, 0.050), row(0.012, -0.07, 0.052, 0.042),
            row(0.008, 0.09, 0.062, 0.044), row(0.008, 0.34, 0.060, 0.044),
            row(0.004, 0.58, 0.050, 0.041), row(0.004, 0.72, 0.042, 0.038),
        ], &[WALNUT, OAK, WALNUT, WALNUT, OAK, WALNUT]);
        round(&mut mesh, &[
            row(0.061, -0.399, 0.064, 0.047), row(0.061, -0.394, 0.073, 0.051),
            row(0.054, -0.369, 0.075, 0.052), row(0.054, -0.364, 0.070, 0.049),
        ], &[EDGE, IRON, STEEL]);
        round(&mut mesh, &[
            row(0.048, 0.206, 0.032, 0.045), row(0.048, 0.225, 0.042, 0.055),
            row(0.048, 0.375, 0.042, 0.055), row(0.048, 0.393, 0.032, 0.046),
        ], &[BRASS, LEATHER, BRASS]);
        round(&mut mesh, &[
            row(0., 0.581, 0.060, 0.064), row(0., 0.595, 0.067, 0.081),
            row(0., 0.706, 0.067, 0.081), row(0., 0.722, 0.059, 0.063),
        ], &[EDGE, IRON, STEEL]);
        beam(&mut mesh, V(0.021, 0., -0.046), V(0.158, 0., -0.162), 0.043, 0.033, LEATHER);
        let guard = [V(0.062, 0., -0.095), V(0.128, 0., -0.071),
            V(0.132, 0., 0.024), V(0.067, 0., 0.069)];
        for pair in guard.windows(2) {
            beam(&mut mesh, pair[0], pair[1], 0.010, 0.010, BRASS);
        }
        for side in [-1., 1.] {
            let at = |z| V(-0.066, 0.028 * side, z);
            beam(&mut mesh, at(-0.028), at(0.658), 0.012, 0.009, STEEL);
            for z in [0.09, 0.56, 0.68] {
                beam(&mut mesh, V(0., 0.043 * side, z), V(0., 0.053 * side, z), 0.014, 0.013, BRASS);
            }
        }
        mesh
    })
}

pub(super) fn draw(out: &mut Vec<Vertex>, parts: &[Part]) -> u32 {
    if parts.len() < STOCK_PARTS as usize { return 0; }
    let base = parts[0];
    let origin = base.at - base.turn.go(STOCK_ANCHOR);
    out.extend(stock().iter().map(|&v| grip::set(v, origin, base.turn, [1.; 4])));
    for first in FIRST_LIMB {
        let radii = [0.030, 0.026, 0.020, 0.013];
        for i in 0..3 {
            beam(out, parts[first + i].at, parts[first + i + 1].at, radii[i], radii[i + 1], STEEL);
        }
        let cord = parts[first + 4];
        let axis = cord.turn.2;
        // The modeled string segment ends on the rail's centre plane.
        let across = base.turn.1;
        let centre = cord.at + axis * ((origin - cord.at).dot(across) / axis.dot(across));
        let toward = (centre - cord.at).norm();
        beam(out, cord.at - toward * 0.018, cord.at + toward * 0.035, 0.020, 0.014, BRASS);
        beam(out, cord.at, centre, 0.0065, 0.0065, CORD);
    }
    STOCK_PARTS
}

pub(super) fn bolt(out: &mut Vec<Vertex>, parts: &[Part]) -> u32 {
    let Some(shaft) = parts.first() else { return 0; };
    static BOLT: OnceLock<Vec<Vertex>> = OnceLock::new();
    let mesh = BOLT.get_or_init(|| {
        let mut mesh = vec![];
        let length = hands::shaft_length(Figure::CrossbowBolt);
        round(&mut mesh, &[(V::default(), 0.010, 0.010), (V(0., 0., 0.025), 0.012, 0.012),
            (V(0., 0., length - 0.055), 0.012, 0.012)], &[LEATHER, OAK]);
        for i in 0..3 {
            let (s, c) = (TAU * i as f32 / 3.).sin_cos();
            let at = |r, z| V(c * r, s * r, z);
            let tint = if i == 0 { [0.62, 0.24, 0.15, 0.17] } else { CORD };
            face(&mut mesh, [at(0.010, 0.024), at(0.030, 0.041),
                at(0.026, 0.083), at(0.010, 0.104)], tint);
        }
        let corners = [V(0.019, 0., 0.), V(0., 0.012, 0.), V(-0.019, 0., 0.), V(0., -0.012, 0.)];
        let heel = V(0., 0., length - 0.059);
        let tip = V(0., 0., length);
        for i in 0..corners.len() {
            let next = (i + 1) % corners.len();
            face(&mut mesh, [heel + corners[i], heel + corners[next], tip, heel + corners[i]], EDGE);
        }
        mesh
    });
    let tail = shaft.at - shaft.turn.2 * 0.01;
    out.extend(mesh.iter().map(|&v| grip::set(v, tail, shaft.turn, [1.; 4])));
    5
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, moves::{Grip, hold_during}};

    #[test]
    fn crossbow_stock_and_strings_follow_both_world_poses() {
        let grip = Grip { at: V(5., 8., 1.4), turn: gem_matter::yaw(0.7) };
        let mut parts = vec![];
        let mut mesh = vec![];
        let mut centres = vec![];
        for act in [Act::Idle, Act::Carry] {
            hold_during(Figure::WCrossbow, &grip, act, 0., &mut parts);
            assert_eq!(parts.len(), STOCK_PARTS as usize);
            assert_eq!(draw(&mut mesh, &parts), STOCK_PARTS);
            let nock = |first: usize| {
                let cord = parts[first + 4];
                let axis = cord.turn.2;
                let across = parts[0].turn.1;
                cord.at + axis * ((grip.at - cord.at).dot(across) / axis.dot(across))
            };
            assert!((nock(FIRST_LIMB[0]) - nock(FIRST_LIMB[1])).len() < 0.0001);
            centres.push(nock(FIRST_LIMB[0]));
        }
        assert!((centres[0] - centres[1]).len() > 0.5);
        assert!(mesh.iter().all(|v| v.at.iter().all(|x| x.is_finite())));
    }
}
