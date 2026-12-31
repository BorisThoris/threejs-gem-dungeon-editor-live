//! Solid planks and fittings carried in the same frame as the shield's damageable boards.

use super::{Vertex, array, face, grip, round, vector};
use super::handheld::{EDGE, IRON, OAK, STEEL, ring, wrap};
use gem_core::ether::Body;
use gem_matter::{Figure, Part, V, Zone, bank, hands, plan, shields::{GRIP_DEPTH, GRIP_HALF, NEAR, RADIUS}};
use std::{f32::consts::TAU, sync::OnceLock};

const PLANKS: usize = 6;
const PATCHES: usize = 9;
const R: f32 = RADIUS * NEAR;
const THICK: f32 = 0.024 * NEAR;

fn chord(y: f32) -> f32 { (R * R - y * y).max(0.).sqrt() }

/// Use the same board coordinates for the mesh pieces and their structural samples.
fn patch(V(x, y, _): V) -> usize {
    let band = |u: f32, count| (((u + 1.) * 0.5 * count as f32) as usize).min(count - 1);
    band(y / R, PLANKS) * PATCHES + band(x / chord(y).max(0.001), PATCHES)
}

struct Boards {
    panels: Vec<Vec<Vertex>>,
    slots: Vec<Option<usize>>,
    fittings: Vec<Vertex>,
}

fn build() -> Boards {
    let mut panels = vec![Vec::new(); PLANKS * PATCHES];
    let (r, thick) = (R, THICK);
    // The seams run along the grain. Cutouts can uncover both faces of the same plank.
    for (plank, tint) in [0.94, 1.12, 0.89, 1.02, 0.92, 1.09].into_iter().enumerate() {
        let limits = |i| -r + 2. * r * i as f32 / PLANKS as f32;
        let a = limits(plank) + 0.003;
        let b = limits(plank + 1) - 0.003;
        for column in 0..PATCHES {
            let mesh = &mut panels[plank * PATCHES + column];
            let across = |i| -1. + 2. * i as f32 / PATCHES as f32;
            let (left, right) = (across(column), across(column + 1));
            for i in 0..8 {
                let at = |i| a + (b - a) * i as f32 / 8.;
                let (y0, y1) = (at(i), at(i + 1));
                let (x0, x1) = (chord(y0), chord(y1));
                let tile = [(left * x0, y0), (right * x0, y0), (right * x1, y1), (left * x1, y1)];
                let row = |z| tile.map(|(x, y)| V(x, y, z));
                let front = row(thick);
                let back = row(-thick);
                let wood = [OAK[0] * tint, OAK[1] * tint, OAK[2] * tint, OAK[3]];
                face(mesh, front, wood);
                face(mesh, [back[3], back[2], back[1], back[0]], wood);
                if i == 0 { face(mesh, [back[0], back[1], front[1], front[0]], OAK); }
                if i == 7 { face(mesh, [back[2], back[3], front[3], front[2]], OAK); }
            }
        }
    }

    let mut mesh = Vec::new();
    // A broad flat rim with narrow bevels and low, peened rivets on both sides.
    let rim: [(f32, f32); 8] = [(r - 0.026, -0.027), (r - 0.019, -0.038), (r + 0.012, -0.047),
        (r + 0.033, -0.026), (r + 0.033, 0.027), (r + 0.012, 0.046), (r - 0.019, 0.038), (r - 0.026, 0.027)];
    let at = |(r, z): (f32, f32), i| {
        let (s, c) = (TAU * i as f32 / 72.).sin_cos();
        V(r * c, r * s, z)
    };
    for edge in 0..rim.len() {
        let next = (edge + 1) % rim.len();
        let finish = match edge { 1 | 5 => STEEL, 2 | 4 => EDGE, _ => IRON };
        for i in 0..72 {
            face(&mut mesh, [at(rim[edge], i), at(rim[edge], i + 1), at(rim[next], i + 1), at(rim[next], i)], finish);
        }
    }
    let rivet = |mesh: &mut Vec<Vertex>, x, y, z: f32, size, side| {
        let rows = [(0., size), (0.008, size * 0.88), (0.014, size * 0.47)].map(|(h, r)| (V(x, y, z + h * side), r, r));
        // Round expects the rows to ascend in z.
        let rows = if side < 0. { [rows[2], rows[1], rows[0]] } else { rows };
        round(mesh, &rows, &[IRON, STEEL]);
    };
    for i in 0..18 {
        let V(x, y, _) = at((r + 0.004, 0.), i * 4 + 2);
        for side in [-1., 1.] { rivet(&mut mesh, x, y, side * 0.041, 0.012, side); }
    }

    // A cupped boss outside and two bracing strips across the planks.
    let boss = [(-0.027, 0.15), (-0.009, 0.149), (0.035, 0.145), (0.053, 0.147), (0.064, 0.114),
        (0.103, 0.088), (0.129, 0.058), (0.141, 0.024), (0.144, 0.009)];
    round(&mut mesh, &boss.map(|(z, r)| ring(z, r, r)), &[IRON, STEEL, IRON, EDGE, IRON]);
    for x in [-0.27, 0.27] {
        for side in [-1., 1.] {
            let z = thick * side;
            let y = 0.435;
            let corners = [[x - 0.025, -y], [x + 0.025, -y], [x + 0.025, y], [x - 0.025, y]];
            let bed = corners.map(|[x, y]| V(x, y, z));
            let cap = corners.map(|[x, y]| V(x + (if x < 0. { 0.27 } else { -0.27 } - x) * 0.18, y * 0.98, z + side * 0.010));
            let ordered = |points: [V; 4]| if side < 0. { [points[3], points[2], points[1], points[0]] } else { points };
            face(&mut mesh, ordered(cap), IRON);
            for i in 0..4 {
                let j = (i + 1) % 4;
                face(&mut mesh, ordered([bed[i], bed[j], cap[j], cap[i]]), STEEL);
            }
            for y in [-0.36, 0., 0.36] { rivet(&mut mesh, x, y, z + side * 0.01, 0.014, side); }
        }
    }

    // The gloved hand wraps the leather bar. Its steel mounts are bolted through the boards.
    let from = mesh.len();
    wrap(&mut mesh, -GRIP_HALF, GRIP_HALF, 0.022, 10);
    for v in &mut mesh[from..] {
        let V(x, y, z) = vector(v.at);
        let V(nx, ny, nz) = vector(v.normal);
        v.at = array(V(z, y, -GRIP_DEPTH - x));
        v.local = v.at;
        v.normal = array(V(nz, ny, -nx));
    }
    for x in [-GRIP_HALF, GRIP_HALF] {
        round(&mut mesh, &[(V(x, 0., -GRIP_DEPTH - 0.013), 0.019, 0.021),
            (V(x, 0., -GRIP_DEPTH + 0.018), 0.019, 0.021),
            (V(x, 0., -0.033), 0.024, 0.025)], &[IRON, STEEL]);
    }
    let slots = plan(Figure::ArmShield).slots.iter().map(|slot| {
        (slot.part == 0 && slot.zone == Zone::Held).then(|| patch(slot.at))
    }).collect();
    Boards { panels, slots, fittings: mesh }
}

fn boards() -> &'static Boards {
    static GEOMETRY: OnceLock<Boards> = OnceLock::new();
    GEOMETRY.get_or_init(build)
}

/// Which pieces of its boards are not there, a bit for each.
pub(super) fn gaps(body: &Body) -> u64 {
    if body.share(Zone::Held) == 1. { return 0; }
    let mut wear = [(0u32, 0u32); PLANKS * PATCHES];
    for (grain, panel) in body.skin.iter().zip(&boards().slots) {
        if let Some(i) = panel { wear[*i].0 += 1; wear[*i].1 += u32::from(!grain.held); }
    }
    wear.iter().enumerate().filter(|(_, (total, missing))| missing * 2 > *total).map(|(i, _)| 1 << i).sum()
}

pub(super) fn draw(out: &mut Vec<Vertex>, body: &Body, parts: &[Part]) -> u32 {
    // With extensive damage or heat, expose the authoritative grain silhouette.
    let share = body.share(Zone::Held);
    if share < 0.82 { return 0; }
    let Some(shield) = parts.first() else { return 0; };
    let Some((palm, _)) = hands::limb_anchors(Figure::ArmShield)[0] else { return 0; };
    let boards = boards();
    let mut wear = [(0u32, 0u32); PLANKS * PATCHES];
    let mut metal = (0, 0);
    for ((slot, grain), panel) in plan(Figure::ArmShield).slots.iter().zip(&body.skin).zip(&boards.slots) {
        if slot.zone != Zone::Held { continue; }
        if grain.heat > bank::ALIGHT { return 0; }
        let count = if let Some(i) = panel { &mut wear[*i] } else { &mut metal };
        count.0 += 1;
        count.1 += u32::from(!grain.held);
    }
    if metal.1 * 12 > metal.0 { return 0; }
    let put = grip::Put::new(shield.at, shield.turn);
    for (panel, (total, missing)) in boards.panels.iter().zip(wear) {
        if missing * 2 > total { continue; }
        let dim = 1. - 0.6 * missing as f32 / total.max(1) as f32;
        out.extend(panel.iter().map(|&v| put.on(v, [dim, dim, dim, 1.])));
    }
    out.extend(boards.fittings.iter().map(|&v| put.on(v, [1.; 4])));
    palm as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::{Act, pose};

    #[test]
    fn shield_surface_follows_the_board_and_yields_to_damage() {
        let f = Figure::ArmShield;
        let w = gem_core::World::lab(7);
        let mut body = gem_core::shields::hand_in(&w.player.gear, gem_core::wield::Hand::Left, 0);
        let mut parts = Vec::new();
        pose(f, Act::Idle, 0., &mut parts);
        let mut mesh = Vec::new();
        let mask = draw(&mut mesh, &body, &parts);
        assert!(mask > 0 && mask <= u8::MAX as u32);
        assert!(!mesh.is_empty());
        assert!(mesh.iter().all(|v| (vector(v.normal).len() - 1.).abs() < 0.001));
        let grip = parts[0].at - parts[0].turn.2 * GRIP_DEPTH;
        let palm = parts[mask as usize].at;
        assert!((grip - palm).len() < 0.2);

        let count = mesh.len();
        let patch = plan(f).slots.iter().find(|s| s.part == 0).map(|s| super::patch(s.at)).unwrap();
        for (i, slot) in plan(f).slots.iter().enumerate() {
            if slot.part == 0 && super::patch(slot.at) == patch { body.skin[i].held = false; }
        }
        mesh.clear();
        assert_eq!(draw(&mut mesh, &body, &parts), mask);
        assert!(mesh.len() < count);
        let (i, _) = plan(f).slots.iter().enumerate().find(|(_, s)| s.part == 0 && super::patch(s.at) != patch).unwrap();
        body.skin[i].heat = 255;
        mesh.clear();
        assert_eq!(draw(&mut mesh, &body, &parts), 0);
        assert!(mesh.is_empty());
    }
}
