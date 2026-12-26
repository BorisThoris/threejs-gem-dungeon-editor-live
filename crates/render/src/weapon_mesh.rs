//! Close steel surfaces share the held weapon's pose and the scene's lights.

use bytemuck::{Pod, Zeroable};
use gem_core::ether::Body;
use gem_matter::{Figure, Part, V, Zone, plan};
use std::f32::consts::TAU;
use std::sync::OnceLock;

/// The broad blade in the greatsword figure. Its centre sits above the grip.
const BLADE_PART: usize = 11;
const BLADE_CENTRE: f32 = 0.835;
pub(crate) const GREATSWORD_PARTS: u32 = 17;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Vertex {
    at: [f32; 3],
    normal: [f32; 3],
    local: [f32; 3],
    color: [f32; 4],
}

fn array(v: V) -> [f32; 3] { [v.0, v.1, v.2] }
fn vector(v: [f32; 3]) -> V { V(v[0], v[1], v[2]) }

fn face(out: &mut Vec<Vertex>, points: [V; 4], color: [f32; 4]) {
    let n = (points[1] - points[0]).cross(points[2] - points[0]).norm();
    let indices = [0, 1, 2, 0, 2, 3];
    let count = if (points[3] - points[0]).len() > 0.00001 { 6 } else { 3 };
    for &i in &indices[..count] {
        let p = array(points[i]);
        out.push(Vertex { at: p, local: p, normal: array(n), color });
    }
}

/// Rings around a swept shaft. The inner faces at either end are closed.
fn round(out: &mut Vec<Vertex>, rows: &[(V, f32, f32)], colors: &[[f32; 4]]) {
    let ring = |row: (V, f32, f32), i| {
        let a = i as f32 * TAU / 12.;
        row.0 + V(row.1 * a.cos(), row.2 * a.sin(), 0.)
    };
    for (j, pair) in rows.windows(2).enumerate() {
        for i in 0..12 {
            face(out, [ring(pair[0], i), ring(pair[0], i + 1), ring(pair[1], i + 1), ring(pair[1], i)], colors[j % colors.len()]);
        }
    }
    for (row, sign) in [(rows[0], -1), (rows[rows.len() - 1], 1)] {
        for i in 0..12 {
            face(out, [row.0, ring(row, i), ring(row, i + sign), row.0], colors[0]);
        }
    }
}

fn blade(out: &mut Vec<Vertex>) {
    // The cutting edges, the sloped bevels and the hollow run down both sides.
    let rows = [(0.145, 0.075, 0.018), (0.25, 0.078, 0.020), (0.52, 0.074, 0.018),
        (0.90, 0.065, 0.016), (1.19, 0.051, 0.013), (1.38, 0.035, 0.010), (1.53, 0.001, 0.001)];
    let section = [(-1., 0.), (-0.68, 0.91), (-0.29, 0.96), (-0.14, 0.58), (0.14, 0.58), (0.29, 0.96), (0.68, 0.91),
        (1., 0.), (0.68, -0.91), (0.29, -0.96), (0.14, -0.58), (-0.14, -0.58), (-0.29, -0.96), (-0.68, -0.91)];
    let p = |row: (f32, f32, f32), i: usize| { let (x, y) = section[i % section.len()]; V(x * row.1, y * row.2, row.0) };
    for pair in rows.windows(2) {
        for i in 0..section.len() {
            let steel = match i {
                0 | 6 | 7 | 13 => [0.78, 0.81, 0.82, 0.91],
                2..=4 | 9..=11 => [0.46, 0.52, 0.57, 0.69],
                _ => [0.64, 0.69, 0.72, 0.82],
            };
            face(out, [p(pair[0], i + 1), p(pair[0], i), p(pair[1], i), p(pair[1], i + 1)], steel);
        }
    }
}

fn hilt(out: &mut Vec<Vertex>) {
    let iron = [0.33, 0.38, 0.43, 0.78];
    let edge = [0.55, 0.59, 0.62, 0.85];
    let brass = [0.51, 0.38, 0.19, 0.68];
    let leather = [[0.21, 0.13, 0.08, 0.12], [0.30, 0.19, 0.12, 0.24]];
    let at = |z, x, y| (V(0., 0., z), x, y);
    let mut wrap = Vec::new();
    for i in 0..=48 {
        let z = -0.405 + i as f32 * 0.011;
        let r = 0.034 + if i % 4 == 2 { 0.0025 } else { 0. };
        wrap.push(at(z, r, r * 0.91));
    }
    round(out, &wrap, &leather);
    round(out, &[at(-0.455, 0.028, 0.025), at(-0.441, 0.057, 0.040), at(-0.413, 0.060, 0.044),
        at(-0.390, 0.040, 0.037), at(-0.379, 0.034, 0.032)], &[brass, iron, iron, edge]);
    round(out, &[at(0.106, 0.036, 0.034), at(0.115, 0.050, 0.039), at(0.173, 0.062, 0.038),
        at(0.196, 0.052, 0.031)], &[brass, iron, brass]);
    for sign in [-1., 1.] {
        let begin = out.len();
        let quillon = |z: f32, x: f32, y: f32, sweep: f32| (V(sweep, 0., z), x, y);
        round(out, &[quillon(0.020, 0.032, 0.032, 0.),
            quillon(0.104, 0.032, 0.025, 0.006), quillon(0.199, 0.026, 0.019, 0.025),
            quillon(0.260, 0.018, 0.019, 0.057), quillon(0.278, 0.010, 0.012, 0.065)],
            &[iron, iron, edge, brass]);
        for v in &mut out[begin..] {
            let V(x, y, z) = vector(v.at);
            let V(nx, ny, nz) = vector(v.normal);
            v.at = array(V(sign * z, y, 0.15 + x));
            v.local = v.at;
            v.normal = array(V(sign * nz, ny, nx));
        }
    }
    for sign in [-1., 1.] {
        face(out, [V(sign * 0.051, -0.018, 0.39), V(sign * 0.145, 0., 0.53),
            V(sign * 0.075, -0.015, 0.46), V(sign * 0.051, -0.018, 0.39)], iron);
        face(out, [V(sign * 0.051, 0.018, 0.39), V(sign * 0.075, 0.015, 0.46),
            V(sign * 0.145, 0., 0.53), V(sign * 0.051, 0.018, 0.39)], edge);
    }
}

fn greatsword() -> &'static [Vertex] {
    static STEEL: OnceLock<Vec<Vertex>> = OnceLock::new();
    STEEL.get_or_init(|| {
        let mut v = Vec::new();
        blade(&mut v);
        hilt(&mut v);
        v
    })
}

/// The drawn steel sits in the same grip as the figure, including forged dimensions and the point's movement at contact.
pub(crate) fn draw(out: &mut Vec<Vertex>, figure: Figure, skin: &Body, parts: &[Part], glow: f32, hot: f32) -> bool {
    if figure != Figure::ArmGreatsword || glow > 0. || hot > 0. || skin.share(Zone::Held) < 1. { return false; }
    let Some(part) = parts.get(BLADE_PART) else { return false; };
    let Some(steel) = steel_grain(figure).and_then(|i| skin.skin.get(i)) else { return false; };
    let color = steel.rgb.map(|c| (c as f32 / 150.).clamp(0.60, 1.20));
    let at = part.at - part.turn.2 * BLADE_CENTRE;
    let r = part.turn;
    let (a, b, c) = (r.1.cross(r.2), r.2.cross(r.0), r.0.cross(r.1));
    let sign = if r.0.dot(a) < 0. { -1. } else { 1. };
    out.extend(greatsword().iter().map(|v| {
        let V(x, y, z) = vector(v.normal);
        let mut surface = v.color;
        if v.local[2] > 0.15 && surface[3] > 0.6 { for i in 0..3 { surface[i] *= color[i]; } }
        Vertex { at: array(at + r.go(vector(v.at))), normal: array((a * x + b * y + c * z).norm() * sign), color: surface, ..*v }
    }));
    true
}

fn steel_grain(figure: Figure) -> Option<usize> {
    static STEEL: OnceLock<Option<usize>> = OnceLock::new();
    *STEEL.get_or_init(|| plan(figure).slots.iter().position(|s| s.part as usize == BLADE_PART && s.normal.1.abs() > 0.9))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, hands, pose};

    #[test]
    fn the_solid_blade_uses_the_grip_and_keeps_the_arms_separate() {
        let f = Figure::ArmGreatsword;
        let p = plan(f);
        assert!(p.slots.iter().filter(|s| s.zone == Zone::Held).all(|s| u32::from(s.part) < GREATSWORD_PARTS));
        assert!(p.slots.iter().filter(|s| matches!(s.zone, Zone::ArmL | Zone::ArmR)).all(|s| u32::from(s.part) >= GREATSWORD_PARTS));
        assert!(steel_grain(f).is_some());
        assert!(greatsword().iter().all(|v| vector(v.at).len().is_finite() && vector(v.normal).len() > 0.9));
        let mut parts = vec![];
        for (act, step) in [(Act::Idle, 0.), (Act::Charge, 3. / 7.), (Act::Open, 3. / 7.)] {
            pose(f, act, step, &mut parts);
            let (at, turn) = hands::grip(f, act, step);
            assert!((parts[BLADE_PART].at - turn.2 * BLADE_CENTRE - at).len() < 0.005);
        }
    }
}
