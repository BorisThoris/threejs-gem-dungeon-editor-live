//! Close blades and hafts follow the same parts as the weapons on the floor.

use super::{Vertex, array, face, round, vector};
use gem_matter::{Figure, V, hands};
use std::sync::OnceLock;

type Finish = [f32; 4];
type Ring = (V, f32, f32);
pub(super) const STEEL: Finish = [0.61, 0.65, 0.67, 0.82];
pub(super) const EDGE: Finish = [0.76, 0.79, 0.79, 0.91];
const FULLER: Finish = [0.40, 0.46, 0.49, 0.72];
pub(super) const IRON: Finish = [0.38, 0.42, 0.44, 0.73];
pub(super) const BRASS: Finish = [0.56, 0.39, 0.18, 0.58];
pub(super) const OAK: Finish = [0.37, 0.24, 0.14, 0.22];
const HIDE: [Finish; 3] = [[0.24, 0.14, 0.09, 0.18], [0.33, 0.20, 0.11, 0.24], [0.28, 0.17, 0.10, 0.19]];

pub(super) fn ring(z: f32, x: f32, y: f32) -> Ring { (V(0., 0., z), x, y) }

pub(super) fn wrap(out: &mut Vec<Vertex>, bottom: f32, top: f32, wide: f32, bands: usize) {
    let rows: Vec<_> = (0..=bands * 3).map(|i| {
        let r = wide + if i % 3 == 1 { 0.004 } else { 0. };
        ring(bottom + (top - bottom) * i as f32 / (bands * 3) as f32, r, r * 0.88)
    }).collect();
    round(out, &rows, &HIDE);
}

/// The bevel, flats and central ridge or fuller follow the taper of the blade.
pub(super) fn blade(out: &mut Vec<Vertex>, rows: &[(f32, f32, f32)], hollow: f32) {
    let section = [(-1., 0.), (-0.64, 0.76), (-0.22, 1.), (-0.10, hollow),
        (0.10, hollow), (0.22, 1.), (0.64, 0.76), (1., 0.),
        (0.64, -0.76), (0.22, -1.), (0.10, -hollow), (-0.10, -hollow),
        (-0.22, -1.), (-0.64, -0.76)];
    let at = |(z, x, y): (f32, f32, f32), i: usize| { let (a, b) = section[i % section.len()]; V(a * x, b * y, z) };
    for pair in rows.windows(2) {
        for i in 0..section.len() {
            let color = match i {
                0 | 6 | 7 | 13 => EDGE,
                2..=4 | 9..=11 if hollow < 1. => FULLER,
                _ => STEEL,
            };
            face(out, [at(pair[0], i + 1), at(pair[0], i), at(pair[1], i), at(pair[1], i + 1)], color);
        }
    }
}

fn sword(out: &mut Vec<Vertex>, knife: bool) {
    let (butt, base, spread) = if knife { (-0.15, 0.15, 0.105) } else { (-0.207, 0.180, 0.202) };
    if knife {
        blade(out, &[(0.145, 0.043, 0.013), (0.24, 0.044, 0.014), (0.43, 0.038, 0.011),
            (0.56, 0.024, 0.009), (0.64, 0.001, 0.001)], 1.18);
    } else {
        blade(out, &[(0.175, 0.051, 0.016), (0.28, 0.056, 0.016), (0.56, 0.053, 0.015),
            (0.83, 0.049, 0.013), (1.01, 0.038, 0.011), (1.12, 0.021, 0.008),
            (1.174, 0.001, 0.001)], 0.57);
    }
    wrap(out, butt + 0.06, base - 0.045, 0.033, 8);
    round(out, &[ring(butt - 0.022, 0.031, 0.022), ring(butt, 0.049, 0.031),
        ring(butt + 0.032, 0.047, 0.030), ring(butt + 0.060, 0.034, 0.027)], &[BRASS, IRON, BRASS]);
    round(out, &[ring(base - 0.055, 0.034, 0.029), ring(base - 0.041, 0.047, 0.035),
        ring(base + 0.024, 0.057, 0.031)], &[BRASS, IRON]);
    for sign in [-1., 1.] {
        let from = out.len();
        let quillon = |z, x, y, sweep| (V(sweep, 0., z), x, y);
        round(out, &[quillon(0.02, 0.029, 0.026, 0.),
            quillon(spread * 0.52, 0.021, 0.021, -0.009),
            quillon(spread * 0.87, 0.014, 0.016, 0.003),
            quillon(spread, 0.024, 0.024, 0.017),
            quillon(spread + 0.016, 0.009, 0.010, 0.02)], &[IRON, IRON, BRASS, BRASS]);
        for v in &mut out[from..] {
            let V(x, y, z) = vector(v.at);
            let V(nx, ny, nz) = vector(v.normal);
            v.at = array(V(sign * z, y, base + x));
            v.local = v.at;
            v.normal = array(V(sign * nz, ny, nx));
        }
    }
}

fn spear(out: &mut Vec<Vertex>) {
    round(out, &[ring(-0.85, 0.023, 0.024), ring(-0.80, 0.029, 0.027),
        ring(-0.42, 0.030, 0.027), ring(0.25, 0.029, 0.027), ring(0.72, 0.029, 0.026),
        ring(1.055, 0.027, 0.025)], &[IRON, OAK, OAK, OAK, OAK]);
    wrap(out, -0.17, 0.17, 0.031, 5);
    round(out, &[ring(0.925, 0.033, 0.029), ring(0.952, 0.044, 0.036),
        ring(1.004, 0.040, 0.032), ring(1.130, 0.030, 0.024)], &[BRASS, IRON, STEEL]);
    blade(out, &[(1.096, 0.027, 0.013), (1.17, 0.060, 0.017), (1.27, 0.072, 0.016),
        (1.38, 0.060, 0.011), (1.48, 0.034, 0.007), (1.535, 0.001, 0.001)], 1.22);

    let red = [0.52, 0.16, 0.10, 0.16];
    round(out, &[ring(0.932, 0.043, 0.039), ring(0.947, 0.048, 0.039), ring(0.969, 0.039, 0.037)],
        &[red, [0.41, 0.12, 0.08, 0.14]]);
    face(out, [V(0.038, -0.012, 0.954), V(0.036, 0.020, 0.950), V(0.09, 0.024, 0.844), V(0.102, -0.015, 0.849)], red);
    face(out, [V(0.102, -0.015, 0.849), V(0.09, 0.024, 0.844), V(0.107, 0.033, 0.791), V(0.134, 0.01, 0.808)],
        [0.43, 0.13, 0.08, 0.15]);
}

fn axe(out: &mut Vec<Vertex>) {
    let shaft = |z, x, y, a| (V(a, 0., z), x, y);
    round(out, &[shaft(-0.29, 0.030, 0.027, -0.011), shaft(-0.24, 0.037, 0.034, -0.008),
        shaft(-0.05, 0.036, 0.033, 0.), shaft(0.30, 0.031, 0.030, 0.002),
        shaft(0.58, 0.032, 0.028, -0.007), shaft(0.81, 0.036, 0.031, -0.015),
        shaft(0.87, 0.030, 0.027, -0.015)], &[IRON, OAK, OAK, OAK, OAK, IRON]);
    wrap(out, -0.17, 0.135, 0.036, 8);
    round(out, &[ring(0.638, 0.042, 0.036), ring(0.664, 0.057, 0.048),
        ring(0.794, 0.056, 0.049), ring(0.823, 0.041, 0.036)], &[BRASS, IRON, STEEL]);

    let from = out.len();
    let poll = |z, x, y, lift| (V(lift, 0., z), x, y);
    round(out, &[poll(0.040, 0.042, 0.039, 0.012), poll(0.092, 0.036, 0.031, 0.008),
        poll(0.148, 0.022, 0.018, 0.), poll(0.170, 0.009, 0.011, -0.006)], &[IRON, STEEL, EDGE]);
    for v in &mut out[from..] {
        let V(x, y, z) = vector(v.at);
        let V(nx, ny, nz) = vector(v.normal);
        v.at = array(V(-z, y, 0.72 + x));
        v.local = v.at;
        v.normal = array(V(-nz, ny, nx));
    }
    for side in [-1., 1.] {
        for height in [0.687, 0.766] {
            let from = out.len();
            round(out, &[ring(0.044, 0.017, 0.017), ring(0.052, 0.017, 0.017),
                ring(0.060, 0.008, 0.008)], &[IRON, BRASS]);
            for v in &mut out[from..] {
                let V(x, y, z) = vector(v.at);
                let V(nx, ny, nz) = vector(v.normal);
                v.at = array(V(x + 0.016, side * z, height + y));
                v.local = v.at;
                v.normal = array(V(nx, side * nz, ny));
            }
        }
    }

    // The thin cutting lip grows out of the cheeks, broadens and curves toward the toe and heel.
    let rows = [(-0.17, 0.70, 0.725, 0.010), (-0.12, 0.675, 0.75, 0.019),
        (-0.05, 0.65, 0.789, 0.043), (0.025, 0.651, 0.81, 0.047),
        (0.12, 0.621, 0.849, 0.027), (0.207, 0.566, 0.900, 0.025),
        (0.283, 0.529, 0.928, 0.020), (0.333, 0.505, 0.952, 0.013),
        (0.360, 0.517, 0.942, 0.004)];
    let contour = [(0.80, 0.0), (1., 0.11), (1., 0.35), (1., 0.65), (1., 0.88), (0.80, 1.),
        (-0.80, 1.), (-1., 0.88), (-1., 0.65), (-1., 0.35), (-1., 0.11), (-0.80, 0.)];
    let at = |(x, low, high, y): (f32, f32, f32, f32), i: usize| {
        let (thick, along) = contour[i % contour.len()];
        let sweep = ((x - 0.24_f32) / 0.12_f32).clamp(0., 1.);
        let curve = 4. * along * (1. - along);
        V(x + sweep * (0.035 * curve - 0.026), y * thick, low + (high - low) * along)
    };
    for (i, pair) in rows.windows(2).enumerate() {
        for j in 0..contour.len() {
            let color = if i >= 6 { EDGE } else if i > 2 { STEEL } else { IRON };
            face(out, [at(pair[0], j), at(pair[0], j + 1), at(pair[1], j + 1), at(pair[1], j)], color);
        }
    }
    for row in [rows[0], rows[rows.len() - 1]] {
        let centre = V(row.0, 0., (row.1 + row.2) * 0.5);
        for j in 0..contour.len() { face(out, [centre, at(row, j), at(row, j + 1), centre], EDGE); }
    }
}

pub(super) fn model(f: Figure) -> Option<(usize, V, u32, &'static [Vertex])> {
    static MESHES: [OnceLock<Vec<Vertex>>; 4] = [const { OnceLock::new() }; 4];
    // These are the flat iron parts in the figures, before their cutouts.
    let (kind, anchor, centre, build): (_, _, _, fn(&mut Vec<Vertex>)) = match f {
        Figure::ArmSword => (0, 16, V(0., 0., 0.68), |out| sword(out, false)),
        Figure::ArmKnife => (1, 11, V(0., 0., 0.39), |out| sword(out, true)),
        Figure::ArmSpear => (2, 11, V(0., 0., 1.32), spear),
        Figure::ArmAxe => (3, 10, V(0.17, 0., 0.73), axe),
        _ => return None,
    };
    let (hand, _) = hands::limb_anchors(f)[1]?;
    let mesh = MESHES[kind].get_or_init(|| { let mut out = vec![]; build(&mut out); out });
    Some((anchor, centre, hand as u32, mesh))
}
