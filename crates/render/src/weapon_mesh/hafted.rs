//! Close polearms use their posed hafts. The flail also uses each posed link and the striking head.

use super::{Vertex, face, grip, handheld::{BRASS, EDGE, IRON, OAK, STEEL, blade, ring, wrap}, round, steel_grain};
use gem_matter::{Figure, Part, V, hands, plan};
use std::f32::consts::TAU;
use std::sync::OnceLock;

const FIRST_LINK: usize = 9;
const HEAD: usize = 16;
const FIRST_STUD: usize = HEAD + 1;
const STUDS: usize = 6;
const LINK_RINGS: usize = 12;
const LINK_FACES: usize = 6;

fn pole(out: &mut Vec<Vertex>, butt: f32, top: f32, wide: f32) {
    round(out, &[ring(butt - 0.012, wide * 0.79, wide * 0.77), ring(butt + 0.018, wide * 1.10, wide * 0.97),
        ring(butt + 0.064, wide, wide * 0.92), ring(-0.15, wide, wide * 0.91),
        ring(0.20, wide * 0.98, wide * 0.92), ring(top * 0.83, wide * 0.91, wide * 0.89),
        ring(top, wide * 0.91, wide * 0.89)], &[IRON, BRASS, OAK, OAK, OAK, OAK]);
    wrap(out, -0.13, 0.16, wide * 1.03, 7);
}

fn socket(out: &mut Vec<Vertex>, z: f32, wide: f32, half: f32) {
    round(out, &[ring(z - half - 0.018, wide * 0.75, wide * 0.73),
        ring(z - half, wide, wide * 0.94), ring(z - half + 0.021, wide, wide * 0.94),
        ring(z + half - 0.012, wide * 0.79, wide * 0.76), ring(z + half, wide * 0.77, wide * 0.74)],
        &[BRASS, IRON, STEEL, IRON]);
}

/// Bevel a head between sections defined by distance across the haft, lower lip, upper lip and thickness.
fn cheek(out: &mut Vec<Vertex>, rows: &[(f32, f32, f32, f32)]) {
    let rim = [(0.70, 0.), (1., 0.18), (1., 0.82), (0.70, 1.),
        (-0.70, 1.), (-1., 0.82), (-1., 0.18), (-0.70, 0.)];
    let at = |(x, low, high, y): (f32, f32, f32, f32), i: usize| {
        let (thick, high_side) = rim[i % rim.len()];
        V(x, y * thick, low + (high - low) * high_side)
    };
    for (i, pair) in rows.windows(2).enumerate() {
        for j in 0..rim.len() {
            let surface = if i == 0 || i + 2 == rows.len() || j % 4 == 3 { EDGE } else { STEEL };
            face(out, [at(pair[0], j), at(pair[0], j + 1), at(pair[1], j + 1), at(pair[1], j)], surface);
        }
    }
    for row in [rows[0], rows[rows.len() - 1]] {
        let middle = V(row.0, 0., (row.1 + row.2) * 0.5);
        for j in 0..rim.len() {
            face(out, [middle, at(row, j), at(row, j + 1), middle], IRON);
        }
    }
}

fn bill(out: &mut Vec<Vertex>) {
    pole(out, -0.62, 1.06, 0.034);
    socket(out, 1.04, 0.054, 0.105);
    blade(out, &[(1.074, 0.042, 0.021), (1.20, 0.057, 0.022), (1.35, 0.054, 0.017),
        (1.49, 0.035, 0.011), (1.566, 0.001, 0.001)], 1.16);
    cheek(out, &[(-0.118, 1.224, 1.245, 0.008), (-0.070, 1.173, 1.257, 0.024),
        (0.006, 1.115, 1.239, 0.022), (0.074, 1.080, 1.233, 0.018)]);
    cheek(out, &[(0.031, 1.032, 1.217, 0.023), (0.095, 1.072, 1.243, 0.024),
        (0.177, 1.075, 1.238, 0.022), (0.236, 1.022, 1.203, 0.017),
        (0.275, 0.946, 1.126, 0.011), (0.249, 0.911, 1.006, 0.006),
        (0.226, 0.886, 0.897, 0.0015)]);
}

fn pick(out: &mut Vec<Vertex>) {
    pole(out, -0.36, 0.633, 0.033);
    socket(out, 0.577, 0.054, 0.064);
    cheek(out, &[(-0.332, 0.504, 0.537, 0.044), (-0.270, 0.509, 0.561, 0.046),
        (-0.182, 0.535, 0.608, 0.036), (-0.076, 0.550, 0.638, 0.043),
        (0., 0.549, 0.643, 0.048), (0.115, 0.534, 0.629, 0.039),
        (0.218, 0.516, 0.599, 0.036), (0.308, 0.475, 0.534, 0.020),
        (0.363, 0.454, 0.471, 0.003)]);
}

fn staff(out: &mut Vec<Vertex>) {
    pole(out, -0.70, 0.86, 0.039);
    socket(out, 0.765, 0.062, 0.072);
}

fn flail_haft(out: &mut Vec<Vertex>) {
    pole(out, -0.19, 0.517, 0.035);
    socket(out, 0.467, 0.049, 0.038);
}

/// Each link takes the position and rotation of the corresponding chain part.
fn link() -> &'static [Vertex] {
    static LINK: OnceLock<Vec<Vertex>> = OnceLock::new();
    LINK.get_or_init(|| {
        let mut mesh = vec![];
        let p = |i, j| {
            let (s, c) = (TAU * i as f32 / LINK_RINGS as f32).sin_cos();
            let (h, r) = (TAU * j as f32 / LINK_FACES as f32).sin_cos();
            V(c * (0.031 + r * 0.0095), s * (0.031 + r * 0.0095), h * 0.0095)
        };
        for i in 0..LINK_RINGS {
            for j in 0..LINK_FACES {
                face(&mut mesh, [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)],
                    if j == 1 || j == 4 { STEEL } else { IRON });
            }
        }
        mesh
    })
}

fn head() -> &'static [Vertex] {
    static HEAD: OnceLock<Vec<Vertex>> = OnceLock::new();
    HEAD.get_or_init(|| {
        let mut mesh = vec![];
        round(&mut mesh, &[ring(-0.111, 0.023, 0.023), ring(-0.089, 0.071, 0.071),
            ring(-0.045, 0.104, 0.104), ring(0., 0.112, 0.112), ring(0.045, 0.104, 0.104),
            ring(0.089, 0.071, 0.071), ring(0.111, 0.023, 0.023)], &[IRON, STEEL, IRON, IRON, STEEL, IRON]);
        mesh
    })
}

fn stud() -> &'static [Vertex] {
    static STUD: OnceLock<Vec<Vertex>> = OnceLock::new();
    STUD.get_or_init(|| {
        let mut mesh = vec![];
        round(&mut mesh, &[ring(-0.028, 0.009, 0.009), ring(-0.018, 0.022, 0.022),
            ring(0., 0.028, 0.028), ring(0.018, 0.022, 0.022), ring(0.028, 0.009, 0.009)], &[IRON, STEEL, EDGE, STEEL]);
        mesh
    })
}

struct Model {
    butt: f32,
    iron: usize,
    meshes: &'static [Vertex],
}

fn model(f: Figure) -> Option<Model> {
    static MESHES: [OnceLock<Vec<Vertex>>; 4] = [const { OnceLock::new() }; 4];
    let (kind, butt, iron, build): (_, _, _, fn(&mut Vec<Vertex>)) = match f {
        Figure::ArmBill => (0, -0.62, 10, bill),
        Figure::ArmPick => (1, -0.36, 1, pick),
        Figure::ArmStaff => (2, -0.70, 9, staff),
        Figure::ArmFlail => (3, -0.19, HEAD, flail_haft),
        _ => return None,
    };
    let meshes = MESHES[kind].get_or_init(|| { let mut out = vec![]; build(&mut out); out });
    Some(Model { butt, iron, meshes })
}

pub(super) fn draw(out: &mut Vec<Vertex>, f: Figure, parts: &[Part], share: f32, tint: bool) -> u32 {
    let Some((hand, _)) = hands::limb_anchors(f)[1] else { return 0; };
    let Some(model) = model(f) else { return 0; };
    let Some(weapon) = parts.get(..hand) else { return 0; };
    let Some(shaft) = weapon.first().copied() else { return 0; };
    if f == Figure::ArmFlail && weapon.len() != FIRST_STUD + STUDS { return 0; }

    let tint = steel_grain(f, model.iron).filter(|_| tint)
        .map_or([1.; 3], |i| plan(f).slots[i].rgb.map(|c| (c as f32 / 150.).clamp(0.60, 1.20)));
    let clean = [tint[0], tint[1], tint[2], 1. - (1. - share) * 2.];
    let mut draw = |mesh: &[Vertex], part: Part, origin: V| {
        let at = part.at - part.turn.go(origin);
        let put = grip::Put::new(at, part.turn);
        out.extend(mesh.iter().map(|&v| put.on(v, if v.color[3] > 0.6 { clean } else { [1.; 4] })));
    };
    draw(model.meshes, shaft, V(0., 0., model.butt));
    if f == Figure::ArmFlail {
        for &p in &weapon[FIRST_LINK..HEAD] { draw(link(), p, V::default()); }
        draw(head(), weapon[HEAD], V::default());
        for &p in &weapon[FIRST_STUD..] { draw(stud(), p, V::default()); }
    }
    hand as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapon_mesh::{draw, vector};
    use gem_core::ether::Body;
    use gem_matter::{Act, R, Zone, plan, pose};

    #[test]
    fn the_hafts_follow_their_grips_and_keep_the_authored_reach() {
        for f in [Figure::ArmBill, Figure::ArmPick, Figure::ArmStaff] {
            let model = model(f).unwrap();
            let body = Body::whole(f);
            let held: Vec<_> = plan(f).slots.iter().filter(|s| s.zone == Zone::Held).collect();
            let mut parts = vec![];
            let mut mesh = vec![];
            for (act, step) in [(Act::Idle, 0.), (Act::Charge, 2. / 7.), (Act::Open, 3. / 7.), (Act::Rise, 0.6)] {
                pose(f, act, step, &mut parts);
                let (at, turn) = hands::grip(f, act, step);
                assert!((parts[0].put(V(0., 0., -model.butt)) - at).len() < 0.004, "{f:?} {act:?}");
                mesh.clear();
                let hidden = draw(&mut mesh, f, &body, &parts, 0., 0.);
                assert_ne!(hidden, 0);
                assert!(held.iter().all(|s| u32::from(s.part) < hidden), "{f:?} held part past the mesh");
                assert!(plan(f).slots.iter().filter(|s| s.zone == Zone::ArmR).all(|s| u32::from(s.part) >= hidden), "{f:?} grip hidden");
                let ends = |v: V| if f == Figure::ArmPick { v.0 } else { v.2 };
                let original = held.iter().map(|s| ends(turn.back(parts[s.part as usize].put(s.at) - at))).fold(0., f32::max);
                let solid = mesh.iter().map(|v| ends(turn.back(vector(v.at) - at))).fold(0., f32::max);
                assert!((original - solid).abs() < 0.065, "{f:?} {act:?} edge: {original} original, {solid} solid");
                assert!(mesh.iter().all(|v| vector(v.at).len().is_finite() && vector(v.normal).len() > 0.9), "{f:?} {act:?}");
            }
        }
    }

    #[test]
    fn the_flail_links_and_head_follow_the_pose_when_reflected_and_resized() {
        let f = Figure::ArmFlail;
        let body = Body::whole(f);
        let held: Vec<_> = plan(f).slots.iter().filter(|s| s.zone == Zone::Held).collect();
        let mut parts = vec![];
        let mut mesh = vec![];
        let shaft_vertices = model(f).unwrap().meshes.len();
        let link_vertices = link().len();
        let head_vertices = head().len();
        let change = |V(x, y, z)| V(x * 1.16, -y * 0.87, z * 1.04);
        let centre = |vertices: &[Vertex]| {
            vertices.iter().map(|v| vector(v.at)).fold(V::default(), |total, v| total + v) * (1. / vertices.len() as f32)
        };
        let mut last = V::default();
        for (act, step) in [(Act::Idle, 0.), (Act::Charge, 2. / 7.), (Act::Attack, 3. / 7.), (Act::Open, 4. / 7.)] {
            pose(f, act, step, &mut parts);
            for p in &mut parts {
                p.at = change(p.at) + V(0.17, 0.12, -0.04);
                p.turn = R(change(p.turn.0), change(p.turn.1), change(p.turn.2));
            }
            mesh.clear();
            let hidden = draw(&mut mesh, f, &body, &parts, 0., 0.);
            assert_eq!(hidden as usize, FIRST_STUD + STUDS);
            assert!(held.iter().all(|s| u32::from(s.part) < hidden));
            assert!(plan(f).slots.iter().filter(|s| s.zone == Zone::ArmR).all(|s| u32::from(s.part) >= hidden));
            for (i, p) in parts[FIRST_LINK..HEAD].iter().enumerate() {
                let from = shaft_vertices + i * link_vertices;
                assert!((centre(&mesh[from..from + link_vertices]) - p.at).len() < 0.002, "{act:?} link {i}");
            }
            let from = shaft_vertices + (HEAD - FIRST_LINK) * link_vertices;
            let at = centre(&mesh[from..from + head_vertices]);
            assert!((at - parts[HEAD].at).len() < 0.002, "{act:?} striking head");
            assert!((at - last).len() > 0.02, "{act:?} head stuck in its previous pose");
            last = at;
            assert!(mesh.iter().all(|v| vector(v.at).len().is_finite() && vector(v.normal).len() > 0.9));
        }
    }
}
