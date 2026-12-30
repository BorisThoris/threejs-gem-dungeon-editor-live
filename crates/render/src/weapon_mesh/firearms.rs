//! Close firearm surfaces in the same frame as the shot and the hands that load it.

use super::{Vertex, face, grip, round};
use super::handheld::{BRASS, EDGE, IRON, OAK, STEEL};
use gem_core::ether::Body;
use gem_matter::{Act, Figure, Part, R, Stuff, V, Zone, aim, hands, plan, pose};
use std::f32::consts::TAU;
use std::sync::OnceLock;

const BLACK: [f32; 4] = [0.105, 0.100, 0.092, 0.29];
const WALNUT: [f32; 4] = [0.32, 0.18, 0.095, 0.22];
const GUNS: [Figure; 6] = [Figure::ArmPistol, Figure::ArmBlunderbuss, Figure::ArmBailiff,
    Figure::ArmSurveyor, Figure::ArmRam, Figure::ArmCaster];

/// Its middle, and half as wide as it is along the first axis and the second.
pub(super) type Ring = (V, f32, f32);
type Finish = [f32; 4];

/// What a gun is drawn from. `lofts`: the rows of rings along the barrel that a hand can lie on.
#[derive(Default)]
struct Solid { mesh: Vec<Vertex>, lofts: Vec<Vec<Ring>> }
impl Solid {
    fn round(&mut self, rows: &[Ring], colors: &[Finish]) { round(&mut self.mesh, rows, colors); self.lofts.push(rows.to_vec()); }
    fn barrel(&mut self, centre: V, rows: &[(f32, f32)], inner: f32, recess: Option<f32>, rim: Finish) {
        barrel(&mut self.mesh, centre, rows, inner, recess, rim);
        self.lofts.push(rows.iter().map(|&(z, r)| (centre + V(0., 0., z), r, r)).collect());
    }
}

fn row(x: f32, y: f32, z: f32, rx: f32, ry: f32) -> Ring { (V(x, y, z), rx, ry) }

pub(super) fn beam(out: &mut Vec<Vertex>, from: V, to: V, a: f32, b: f32, color: Finish) {
    let len = (to - from).len();
    let turn = aim(to - from, V(1., 0., 0.));
    let before = out.len();
    round(out, &[row(0., 0., 0., a, a), row(0., 0., len, b, b)], &[color]);
    for v in &mut out[before..] { *v = grip::set(*v, from, turn, [1.; 4]); v.local = v.at; }
}

/// An open bore with an inner wall and a recessed, shaded back.
fn barrel(out: &mut Vec<Vertex>, centre: V, rows: &[(f32, f32)], inner: f32, recess: Option<f32>, rim: Finish) {
    let V(x, y, end) = centre;
    let point = |(z, r): (f32, f32), i: usize| {
        let (s, c) = (TAU * i as f32 / 16.).sin_cos();
        V(x + r * c, y + r * s, end + z)
    };
    for (j, pair) in rows.windows(2).enumerate() {
        let finish = if j + 2 == rows.len() { rim } else if j % 3 == 0 { IRON } else { STEEL };
        for i in 0..16 {
            face(out, [point(pair[0], i), point(pair[0], i + 1), point(pair[1], i + 1), point(pair[1], i)], finish);
        }
    }
    let lip = rows[rows.len() - 1];
    let near = (0., inner);
    let far = recess.map_or((rows[0].0, inner), |depth| (-depth, inner * 0.71));
    for i in 0..16 {
        let ring = |a, b| [point(a, i), point(a, i + 1), point(b, i + 1), point(b, i)];
        face(out, ring(lip, near), rim);
        face(out, ring(near, far), BLACK);
        if recess.is_some() {
            let back = V(x, y, end + far.0);
            face(out, [back, point(far, i), point(far, i + 1), back], BLACK);
        } else { face(out, ring(far, rows[0]), rim); }
    }
}

/// The trigger, from its root to its end.
fn trigger(big: bool) -> [V; 2] { let dz = if big { BACK } else { 0. }; [V(0.047, 0., 0.099 + dz), V(0.111, 0., 0.065 + dz)] }
/// How much further back it is on a big gun.
const BACK: f32 = -0.025;

fn action(gun: &mut Solid, wide: f32, big: bool) {
    for s in [-1., 1.] {
        let y = s * wide;
        gun.round(&[row(0., y, -0.035, 0.047, 0.010), row(0., y, 0., 0.060, 0.015),
            row(-0.005, y, 0.17, 0.057, 0.015), row(-0.005, y, 0.195, 0.039, 0.010)], &[EDGE, IRON, EDGE]);
        for z in [0.008, 0.152] {
            beam(&mut gun.mesh, V(0.018, y, z), V(0.018, y + s * 0.020, z), 0.014, 0.011, BRASS);
        }
    }
    let out = &mut gun.mesh;
    let side = -wide - 0.012;
    beam(out, V(-0.022, side, 0.115), V(-0.049, side, 0.145), 0.028, 0.024, BRASS);
    beam(out, V(-0.047, side, 0.130), V(-0.103, side, 0.152), 0.019, 0.014, IRON);
    beam(out, V(-0.006, side, 0.022), V(-0.083, side, -0.005), 0.023, 0.018, IRON);
    beam(out, V(-0.083, side, -0.005), V(-0.102, side, 0.065), 0.018, 0.014, STEEL);
    beam(out, V(-0.102, side, 0.065), V(-0.089, side, 0.093), 0.016, 0.012, WALNUT);
    let dz = if big { BACK } else { 0. };
    let guard = [V(0.051, 0., -0.012 + dz), V(0.123, 0., 0.009 + dz), V(0.150, 0., 0.063 + dz),
        V(0.140, 0., 0.111 + dz), V(0.085, 0., 0.150 + dz), V(0.048, 0., 0.157 + dz)];
    for p in guard.windows(2) { beam(out, p[0], p[1], 0.010, 0.010, BRASS); }
    let [root, end] = trigger(big);
    beam(out, root, end, 0.012, 0.009, IRON);
}

fn stock(gun: &mut Solid, big: bool, long: bool, wide: f32, front: f32) {
    let butt = if long { -0.57 } else if big { -0.49 } else { -0.17 };
    let drop = if long { 0.23 } else if big { 0.17 } else { 0.195 };
    let width = if long || big { 0.073 } else { 0.047 };
    gun.round(&[row(drop, 0., butt - 0.023, width, width * 0.70), row(drop, 0., butt, width * 1.10, width * 0.79),
        row(drop * 0.95, 0., butt + 0.028, width, width * 0.75),
        row(drop * 0.74, 0., if long || big { -0.22 } else { -0.10 }, 0.054, wide * 0.75),
        row(0.043, 0., 0.012, 0.055, wide), row(0.026, 0., 0.19, 0.055, wide),
        row(0.021, 0., front - 0.045, 0.042, wide * 0.84), row(0.020, 0., front, 0.031, wide * 0.66)],
        &[BRASS, IRON, WALNUT, OAK, WALNUT, OAK, WALNUT]);
    let band = |gun: &mut Solid, z: f32, a: f32, b: f32| {
        gun.round(&[row(-0.012, 0., z - 0.018, a * 0.92, b * 0.94), row(-0.012, 0., z - 0.009, a, b),
            row(-0.012, 0., z + 0.013, a, b), row(-0.012, 0., z + 0.018, a * 0.93, b * 0.96)], &[EDGE, BRASS, BRASS]);
    };
    band(gun, 0.23, 0.073, wide * 1.04);
    band(gun, front - 0.021, 0.056, wide * 0.91);
}

fn sphere(out: &mut Vec<Vertex>, centre: V, r: f32, color: Finish) {
    let rows: Vec<_> = (0..=10).map(|i| {
        let z = (i as f32 / 5. - 1.) * 0.997;
        let width = r * (1. - z * z).sqrt();
        (centre + V(0., 0., z * r), width, width)
    }).collect();
    round(out, &rows, &[color]);
}

fn big(f: Figure) -> bool { matches!(f, Figure::ArmBlunderbuss | Figure::ArmRam) }
fn build(f: Figure) -> Solid {
    use Figure::*;
    let mut gun = Solid::default();
    let big = big(f);
    let long = f == ArmSurveyor;
    let end = hands::mouth(f);
    let front = if long { 1.11 } else if f == ArmBailiff { 0.40 } else { 0.45 };
    let wide = if f == ArmBailiff { 0.092 } else if big { 0.065 } else { 0.050 };
    stock(&mut gun, big, long, wide, front);
    if f == ArmBailiff {
        for chamber in [0, 1] {
            gun.barrel(hands::chamber_mouth(f, chamber), &[(-0.54, 0.051), (-0.48, 0.052),
                (-0.08, 0.042), (-0.022, 0.049), (0., 0.046)], 0.034, Some(0.11), BRASS);
        }
        let plate = |z, x, y| row(-0.048, 0., z, x, y);
        gun.round(&[plate(-0.055, 0.073, 0.079), plate(-0.029, 0.090, 0.107),
            plate(0.117, 0.090, 0.107), plate(0.153, 0.070, 0.083)], &[EDGE, IRON, EDGE]);
    } else if big {
        let bell = if f == ArmRam { 0.157 } else { 0.136 };
        let open = if f == ArmRam { 0.128 } else { 0.104 };
        gun.barrel(end, &[(-0.72, 0.055), (-0.60, 0.063), (-0.32, 0.053), (-0.27, 0.063),
            (-0.13, bell * 0.84), (-0.065, bell * 0.94), (-0.023, bell), (0., bell * 0.97)], open, Some(0.16), BRASS);
        if f == ArmRam {
            for s in [-1., 1.] {
                let (from, to) = (row(0.049, s * 0.092, 0.17, 0.027, 0.027), row(0.050, s * 0.145, 0.63, 0.021, 0.021));
                beam(&mut gun.mesh, from.0, to.0, from.1, to.1, WALNUT);
                gun.lofts.push(vec![from, to]);
            }
        }
    } else {
        gun.barrel(end, &[(-end.2 + 0.020, 0.043), (-end.2 + 0.14, 0.051), (-end.2 + 0.16, 0.040),
            (-0.078, 0.034), (-0.028, 0.044), (0., 0.039)], 0.023, Some(0.093), EDGE);
        let sight = end + V(-0.048, 0., -0.080);
        if long {
            for (p, r) in [(sight, 0.029), (V(-0.117, 0., 0.22), 0.036)] {
                gun.barrel(p + V(-0.032, 0., 0.012), &[(-0.026, r), (0., r)], r * 0.72, None, BRASS);
                beam(&mut gun.mesh, p + V(0.042, 0., 0.), p + V(-0.020, 0., 0.), 0.020, 0.012, STEEL);
            }
        } else { sphere(&mut gun.mesh, sight, 0.014, BRASS); }
        if f == ArmCaster {
            for s in [-1., 1.] {
                let crown = V(-0.168, s * 0.096, 0.29);
                beam(&mut gun.mesh, V(-0.071, s * 0.043, 0.14), crown, 0.023, 0.019, BRASS);
                beam(&mut gun.mesh, crown, V(-0.080, s * 0.041, 0.55), 0.019, 0.023, BRASS);
            }
        }
    }
    action(&mut gun, wide, big);
    gun
}

struct Model {
    solid: Solid,
    load: [Vec<Vertex>; 2],
    stop: usize,
    first: V,
    to_barrel: R,
    structure: Vec<usize>,
    loaded: [Option<usize>; 2],
}

impl Model {
    fn new(f: Figure) -> Self {
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let (at, turn) = hands::grip(f, Act::Idle, 0.);
        let first = turn.back(parts[0].at - at);
        let to_barrel = R(parts[0].turn.back(turn.0), parts[0].turn.back(turn.1), parts[0].turn.back(turn.2));
        let stop = hands::limb_anchors(f)[1].unwrap().0;
        let rounds = match f { Figure::ArmBailiff => 2, Figure::ArmRam | Figure::ArmCaster => 1, _ => 0 };
        let slots = &plan(f).slots;
        let structure = slots.iter().enumerate().filter(|(_, s)| (rounds..stop).contains(&(s.part as usize))
            && s.zone == Zone::Held).map(|(i, _)| i).collect();
        let loaded = std::array::from_fn(|p| if p < rounds { slots.iter().position(|s| s.part as usize == p) } else { None });
        let load = std::array::from_fn(|i| {
            let mut out = vec![];
            match f {
                Figure::ArmBailiff => {
                    let y = if i == 0 { -0.052 } else { 0.052 };
                    beam(&mut out, V(-0.121, y, 0.048), V(-0.169, y, 0.048), 0.023, 0.017, BRASS);
                }
                Figure::ArmRam if i == 0 => sphere(&mut out, V(-0.05, 0., 0.665), 0.127, [0.43, 0.40, 0.36, 0.30]),
                Figure::ArmCaster if i == 0 => sphere(&mut out, V(-0.168, 0., 0.29), 0.083, [0.47, 0.69, 0.74, 0.93]),
                _ => {}
            }
            out
        });
        Self { solid: build(f), load, stop, first, to_barrel, structure, loaded }
    }

    fn frame(&self, parts: &[Part]) -> Option<(V, R)> {
        let first = parts.first()?;
        let turn = first.turn.then(self.to_barrel);
        Some((first.at - turn.go(self.first), turn))
    }
}

fn model(f: Figure) -> Option<&'static Model> {
    static MESHES: [OnceLock<Model>; GUNS.len()] = [const { OnceLock::new() }; GUNS.len()];
    let i = GUNS.iter().position(|&gun| gun == f)?;
    Some(MESHES[i].get_or_init(|| Model::new(f)))
}

/// Where a gun is, as it is posed.
pub(super) fn frame(f: Figure, parts: &[Part]) -> Option<(V, R)> { model(f)?.frame(parts) }
/// Its rings, and the ends of its trigger, in that frame.
pub(super) fn held(f: Figure) -> Option<(&'static [Vec<Ring>], [V; 2])> { Some((&model(f)?.solid.lofts, trigger(big(f)))) }

/// Which of its loads are not there, a bit for each.
pub(super) fn gaps(f: Figure, skin: &Body) -> u64 {
    let Some(m) = model(f) else { return 0; };
    m.loaded.iter().enumerate().filter(|(_, slot)| !slot.and_then(|i| skin.skin.get(i)).is_some_and(|g| g.held)).map(|(i, _)| 1 << i).sum()
}

pub(super) fn draw(out: &mut Vec<Vertex>, f: Figure, skin: &Body, parts: &[Part]) -> Option<u32> {
    let m = model(f)?;
    let Some((at, turn)) = m.frame(parts) else { return Some(0); };
    let slots = &plan(f).slots;
    // A changed structure still uses grains. Loads are drawn independently from their own slots.
    if !m.structure.iter().all(|&i| skin.skin.get(i).is_some_and(|g| g.held && g.heat == 0 && g.stuff == slots[i].stuff)) { return Some(0); }
    out.extend(m.solid.mesh.iter().map(|&v| grip::set(v, at, turn, [1.; 4])));
    for (load, slot) in m.load.iter().zip(m.loaded) {
        let Some(g) = slot.and_then(|i| skin.skin.get(i)).filter(|g| g.held) else { continue; };
        let tint = match g.stuff {
            Stuff::Bile => [0.65, 1.13, 0.35, 1.],
            Stuff::Balm => [0.51, 1.05, 0.89, 1.],
            _ => [1.; 4],
        };
        out.extend(load.iter().map(|&v| grip::set(v, at, turn, tint)));
    }
    Some(m.stop as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapon_mesh::vector;
    use gem_core::gear;

    #[test]
    fn firearm_meshes_share_the_mouth_and_leave_hands_and_loading_tools_visible() {
        for f in GUNS {
            let m = model(f).unwrap();
            let skin = gear::hand(f, None, &Default::default(), 0);
            let mut parts = vec![];
            let mut out = vec![];
            let slots = &plan(f).slots;
            assert!(slots.iter().any(|s| s.part as usize > m.stop && s.zone == Zone::Held), "{f:?} reload props");
            assert!(slots.iter().filter(|s| matches!(s.zone, Zone::ArmR | Zone::ArmL)).all(|s| s.part as usize >= m.stop), "{f:?} arms");
            for (act, phase) in [(Act::Idle, 0.), (Act::Attack, 0.28), (Act::Carry, 0.8), (Act::Open, 0.53)] {
                pose(f, act, phase, &mut parts);
                let (at, turn) = hands::grip(f, act, phase);
                let reflect = |V(x, y, z)| V(x, -y, z);
                let scale = |p| { let V(x, y, z) = turn.back(p); reflect(turn.go(V(1.12 * x, 1.12 * y, 0.85 * z))) };
                for part in &mut parts {
                    part.at = reflect(at) + scale(part.at - at);
                    part.turn = R(scale(part.turn.0), scale(part.turn.1), scale(part.turn.2));
                }
                let (centre, axes) = m.frame(&parts).unwrap();
                assert!((centre - reflect(at)).len() < 0.002, "{f:?} {act:?}");
                assert!((axes.2 - reflect(turn.2) * 0.85).len() < 0.002, "{f:?} {act:?}");
                out.clear();
                assert_eq!(draw(&mut out, f, &skin, &parts), Some(m.stop as u32), "{f:?} {act:?}");
                if let Some(v) = out.iter().find(|v| !vector(v.at).len().is_finite() || vector(v.normal).len() <= 0.9) {
                    panic!("{f:?} {act:?} vertex {:?} has normal {:?}", v.local, v.normal);
                }
                for chamber in 0..if f == Figure::ArmBailiff { 2 } else { 1 } {
                    let mouth = hands::chamber_mouth(f, chamber);
                    let ring = |v: &Vertex| {
                        let V(x, y, z) = vector(v.local) - mouth;
                        z.abs() < 0.001 && (0.020..0.17).contains(&x.hypot(y))
                    };
                    assert!(out.iter().filter(|v| ring(v)).count() >= 16, "{f:?} {act:?} chamber {chamber}");
                    assert!(out.iter().filter(|v| ring(v)).all(|v| (vector(v.at) - (centre + axes.go(vector(v.local)))).len() < 0.0001));
                }
            }
        }
    }

    #[test]
    fn empty_chambers_and_a_spent_bulb_keep_their_solid_housings() {
        for (f, full) in [(Figure::ArmBailiff, 2), (Figure::ArmRam, 1), (Figure::ArmCaster, 3)] {
            let m = model(f).unwrap();
            let mut parts = vec![];
            pose(f, Act::Idle, 0., &mut parts);
            let body = |loaded| {
                let mut b = gear::hand(f, None, &Default::default(), 0);
                gear::load(&mut b, f, loaded);
                b
            };
            let mut out = vec![];
            assert_eq!(draw(&mut out, f, &body(0), &parts), Some(m.stop as u32), "{f:?}");
            let empty = out.len();
            assert_eq!(empty, m.solid.mesh.len());
            out.clear();
            assert_eq!(draw(&mut out, f, &body(full), &parts), Some(m.stop as u32), "{f:?}");
            assert_eq!(out.len(), empty + m.load.iter().map(Vec::len).sum::<usize>());
            if f == Figure::ArmBailiff {
                out.clear();
                assert_eq!(draw(&mut out, f, &body(1), &parts), Some(m.stop as u32));
                assert_eq!(out.len(), empty + m.load[0].len());
            }
            if f == Figure::ArmCaster {
                let balm = out[empty].color;
                out.clear();
                draw(&mut out, f, &body(2), &parts);
                assert!(out[empty].color[2] < balm[2]);
            }
        }
    }
}
