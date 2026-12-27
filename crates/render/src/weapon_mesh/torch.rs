//! The wall fixture stays on the wall. The close torch keeps the pose of its shaft and fuel.

use super::handheld::{EDGE, IRON, OAK, ring, wrap};
use super::{Vertex, face, grip, round};
use gem_core::ether::Body;
use gem_matter::{Act, Figure, Part, R, V, plan, pose};
use std::{f32::consts::TAU, sync::OnceLock};

const MOUNT_PARTS: u32 = 2;
const SHAFT: usize = MOUNT_PARTS as usize;
const CUP: usize = SHAFT + 1;
const FUEL: u32 = CUP as u32 + 1;
const HANDLE: f32 = 0.145;

/// A carried torch is grasped at the leather wrap, regardless of its wall mount or missing embers.
pub(crate) fn held_grip() -> (V, R) {
    static GRIP: OnceLock<(V, R)> = OnceLock::new();
    *GRIP.get_or_init(|| {
        let mut parts = vec![];
        pose(Figure::Torch, Act::Idle, 0., &mut parts);
        let shaft = parts[SHAFT];
        (shaft.put(V(0., 0., HANDLE)), shaft.turn)
    })
}

fn build() -> (Vec<Vertex>, Vec<Vertex>) {
    let mut shaft = vec![];
    let ash = [0.26, 0.17, 0.10, 0.18];
    let soot = [0.21, 0.15, 0.11, 0.13];
    let rows = [(-0.027, 0.020, 0.018), (-0.016, 0.033, 0.030),
        (0.040, 0.032, 0.029), (0.067, 0.023, 0.023), (0.224, 0.023, 0.023),
        (0.268, 0.038, 0.035), (0.336, 0.047, 0.042), (0.392, 0.048, 0.044)];
    round(&mut shaft, &rows.map(|(z, x, y)| ring(z, x, y)), &[ash, OAK, OAK, ash, OAK, soot, soot]);
    wrap(&mut shaft, HANDLE - 0.077, HANDLE + 0.076, 0.026, 8);

    // A flared iron cup surrounds the original coal bed. Its inside remains open.
    let mut cup = vec![];
    let rim = [(-0.062, 0.046), (-0.062, 0.056), (-0.039, 0.064), (0.043, 0.099),
        (0.053, 0.108), (0.063, 0.104), (0.063, 0.091), (0.046, 0.086), (-0.038, 0.048)];
    let at = |(z, r), i| {
        let (s, c) = (TAU * i as f32 / 20.).sin_cos();
        V(r * c, r * s, z)
    };
    for (j, &section) in rim.iter().enumerate() {
        let next = rim[(j + 1) % rim.len()];
        let finish = if (4..=5).contains(&j) { EDGE } else { IRON };
        for i in 0..20 {
            face(&mut cup, [at(section, i), at(section, i + 1), at(next, i + 1), at(next, i)], finish);
        }
    }
    (shaft, cup)
}

pub(super) fn draw(out: &mut Vec<Vertex>, body: &Body, parts: &[Part], hot: f32) -> u32 {
    let slots = &plan(Figure::Torch).slots;
    if parts.len() <= FUEL as usize { return 0; }

    // The portable item has no wall bracket. For damaged, recoated or heated material,
    // the same posed parts keep their real grains, including missing pieces and embers.
    let intact = body.skin.len() == slots.len() && slots.iter().zip(&body.skin)
        .filter(|(slot, _)| (MOUNT_PARTS..FUEL).contains(&u32::from(slot.part)))
        .all(|(slot, grain)| grain.held && grain.heat == 0 && grain.stuff == slot.stuff
            && grain.glow == slot.glow && grain.rgb == slot.rgb);
    if hot > 0. || !intact { return MOUNT_PARTS; }

    static MODEL: OnceLock<(Vec<Vertex>, Vec<Vertex>)> = OnceLock::new();
    let (shaft, cup) = MODEL.get_or_init(build);
    for (mesh, i) in [(shaft, SHAFT), (cup, CUP)] {
        let part = parts[i];
        out.extend(mesh.iter().map(|&v| grip::set(v, part.at, part.turn, [1.; 4])));
    }
    FUEL
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::takes::in_grip;
    use crate::weapon_mesh::{draw as close, vector};

    #[test]
    fn held_torch_wrap_follows_either_hand_and_leaves_the_fuel_visible() {
        let f = Figure::Torch;
        let mut body = Body::whole(f);
        let handle = V(1.2, 0.7, -0.5);
        let (start, orientation) = held_grip();
        let bed = gem_matter::light::bed(f);
        assert!(!bed.is_empty() && bed.iter().all(|&(i, _)| u32::from(plan(f).slots[i].part) >= FUEL));
        for hand in [R::ID, R(V(1., 0., 0.), V(0., -1., 0.), V(0., 0., 1.))] {
            let parts = in_grip(f, (start, orientation), handle, hand, 1.3);
            assert!((parts[SHAFT].put(V(0., 0., HANDLE)) - handle).len() < 0.0001);
            let mut torch = vec![];
            assert_eq!(close(&mut torch, f, &body, &parts, 0.11, 0.), FUEL);
            assert!(!torch.is_empty() && torch.iter().all(|v| vector(v.at).len().is_finite()
                && (vector(v.normal).len() - 1.).abs() < 0.001));
            let (i, _) = bed[0];
            let slot = &plan(f).slots[i];
            assert!((parts[slot.part as usize].put(slot.at) - handle).dot(hand.2) > 0.25);
        }

        let parts = in_grip(f, (start, orientation), handle, R::ID, 1.3);
        let mut torch = vec![];
        let slot = plan(f).slots.iter().position(|s| s.part as usize == SHAFT).unwrap();
        body.skin[slot].heat = 120;
        assert_eq!(close(&mut torch, f, &body, &parts, 0., 0.), MOUNT_PARTS);
        body.skin[slot].heat = 0;
        body.skin[slot].held = false;
        assert_eq!(close(&mut torch, f, &body, &parts, 0.11, 0.), MOUNT_PARTS);
        assert!(torch.is_empty());
    }
}
