//! What holds something back, or up. As in `props`: x is right, y towards the viewer, z up.

use crate::same::Same;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Zone};
use std::f32::consts::{FRAC_PI_2, TAU};

/// How high the middle of a hook's board is.
pub const HOOK: f32 = 2.2;
/// Parts of a roadside lantern's hood and wick. The idle plan keeps their positions in older saves.
pub const ROAD_HOOD: u16 = 9;
pub const ROAD_WICK: u16 = 15;
pub const ROAD_LENS_OFFSET: f32 = 0.42;
/// Height of the cap that meets the joists of a meadow shelter.
pub const SHELTER_CAP: f32 = 2.45;
/// The run of the grain in a board.
fn boards(p: V) -> f32 { hash2((p.0 * 5.).floor() as i32, 0, 21) * 0.8 - 0.4 + if (p.2 * 7. + p.0 * 3.).sine() > 0.86 { -0.7 } else { 0. } }

/// Two stones out of a wall, half a unit each way, with what is left of their bed on them.
pub fn stones(m: &mut Model) {
    for (k, x) in [-0.25, 0.25].into_iter().enumerate() {
        let up = 0.15 - 0.4 * k as f32;
        m.put(mt(STONE, up).pat(|p| if hash2((p.0 * 9.).floor() as i32, (p.2 * 9.).floor() as i32, 5) > 0.8 { -0.6 } else { 0. }), block(0.24, 0.24, 0.24, 0.035), v(x, 0., 0.25));
    }
}
pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    use Figure::*;
    let open = if act == Act::Open { smooth(0., 1., t) } else { 0. };
    match f {
        // A gate of oak in a frame of stone, strapped with iron, and the wheel that lifts it.
        Sluice => {
            let stone = mt(STONE, -0.3);
            for x in [-0.46, 0.46] { m.put(stone, block(0.08, 0.10, 0.68, 0.015), v(x, 0.05, 0.68)); }
            m.put(stone.up(0.4), block(0.56, 0.13, 0.09, 0.02), v(0., 0.06, 1.42)).put(stone.up(-0.5), block(0.50, 0.12, 0.05, 0.015), v(0., 0.06, 0.05));
            m.put(if m.lit { mat(FIRE).up(-0.2).glow(1.) } else { mt(BLUE, -0.8).spec(3.) }, block(0.40, 0.03, 0.64, 0.), v(0., 0.0, 0.72));
            m.within(v(0., 0.075, 0.62 * open), R::ID, |m| {
                for i in 0..4 { m.put(mat(WOOD).up(-0.3 + 0.25 * (i % 2) as f32).pat(boards), block(0.092, 0.03, 0.61, 0.008), v(-0.288 + 0.192 * i as f32, 0., 0.72)); }
                for z in [0.30, 1.10] { m.put(PLATE.up(0.5), block(0.385, 0.045, 0.045, 0.01), v(0., 0.01, z)); }
            });
            m.limb(PLATE.up(0.2), v(0., 0.08, 1.42), v(0., 0.25, 1.42), 0.04, 0.035);
            m.on(Zone::Held).within(v(0., 0.24, 1.42), pitch(open * 4.), |m| {
                m.turn(PLATE.up(1.), Shape::Ring(0.17, 0.028), v(0., 0., 0.), roll(FRAC_PI_2));
                for a in [0., TAU / 6., TAU / 3.] { m.limb(PLATE.up(0.7), v(a.cosine() * 0.17, 0., a.sine() * 0.17), v(-a.cosine() * 0.17, 0., -a.sine() * 0.17), 0.02, 0.02); }
            });
        }
        // A trunk under a beam, with a brace each way, and wedges at the foot.
        Post => {
            let wood = mat(WOOD).up(-0.1).pat(|p| if (p.2 * 3. + p.0 * 9.).sine() > 0.8 { -0.8 } else { 0. });
            m.put(wood, Shape::Cyl(0.11, 1.42, 0.01), v(0., 0., 1.42)).put(wood.up(0.5), block(0.62, 0.11, 0.09, 0.015), v(0., 0., 2.88));
            for k in [-1., 1.] { m.limb(wood.up(0.3), v(0., 0., 2.30), v(0.48 * k, 0., 2.84), 0.055, 0.055).put(wood.up(-0.7), block(0.10, 0.08, 0.05, 0.01), v(0.14 * k, 0.03, 0.05)); }
            m.put(PLATE.up(0.4), Shape::Cyl(0.125, 0.03, 0.), v(0., 0., 1.05));
            // The roof has begun to come through.
            for i in 0..5u32 { m.put(mt(STONE, -0.4), Shape::Rock(v(0.10, 0.09, 0.05), i), v(-0.44 + 0.22 * i as f32, 0.05 * (i % 2) as f32, 2.985)); }
        }
        ShelterPost | ShelterScreen => {
            let wood = mt(WOOD, 0.4).big(if f == ShelterPost { 4.5 } else { 7.6 }).pat(boards);
            if f == ShelterPost {
                m.put(wood, block(0.095, 0.095, SHELTER_CAP * 0.5, 0.01), v(0., 0., SHELTER_CAP * 0.5));
                for y in [-0.30, 0.30] { m.limb(wood.up(0.3), v(0., 0., SHELTER_CAP - 0.52), v(0., y, SHELTER_CAP - 0.08), 0.045, 0.045); }
                m.put(wood.up(-0.4), block(0.105, 0.36, 0.055, 0.008), v(0., 0., SHELTER_CAP - 0.055));
            } else {
                for (i, x) in [-0.31, 0., 0.31].into_iter().enumerate() {
                    m.put(wood.up(0.2 * i as f32 - 0.4), block(0.098, 0.056, 1.15, 0.006), v(x, 0., 1.17));
                }
                for h in [0.23, SHELTER_CAP - 0.07] { m.put(wood.up(-0.45), block(0.455, 0.10, 0.07, 0.008), v(0., 0., h)); }
                m.limb(wood.up(0.25), v(-0.34, 0.065, 0.36), v(0.34, 0.065, SHELTER_CAP - 0.16), 0.043, 0.043);
            }
        }
        // An iron hoop on three chains and a rope, with pots of oil alight on it. The hoop hangs at 0.
        Lamp => {
            m.put(PLATE.up(0.3), Shape::Ring(0.36, 0.035), v(0., 0., 0.));
            for i in 0..3 { let a = i as f32 * TAU / 3. + 0.4; m.limb(PLATE.up(0.8), v(a.cosine() * 0.36, a.sine() * 0.36, 0.), v(0., 0., 0.52), 0.017, 0.02); }
            for i in 0..5 {
                let a = i as f32 * TAU / 5.;
                let (x, y) = (a.cosine() * 0.36, a.sine() * 0.36);
                m.put(BRASS, Shape::Cone(0.045, 0.075, 0.045), v(x, y, 0.05));
                m.put(if m.lit { mat(FIRE).glow(1.) } else { mt(BLACK, 1.4) }, Shape::Rock(v(0.038, 0.038, 0.06), i as u32), v(x, y, 0.13));
            }
            m.limb(mt(LINEN, -1.2), v(0., 0., 0.50), v(0., 0., 1.60), 0.026, 0.026);
        }
        // An oak post with an arm and a brace, and a lantern on a hook: iron at the corners, a hat on it, and glass between.
        Lamppost => {
            let wood = mat(WOOD).up(-0.4).pat(|p| if (p.2 * 3. + p.0 * 9.).sine() > 0.8 { -0.8 } else { 0. });
            m.put(wood, block(0.065, 0.065, 1.24, 0.012), v(0., 0., 1.24)).put(wood.up(0.4), block(0.045, 0.30, 0.045, 0.01), v(0., 0.22, 2.38));
            m.limb(wood.up(0.2), v(0., 0.05, 2.02), v(0., 0.34, 2.34), 0.035, 0.035);
            for i in 0..5u32 { let a = i as f32 * TAU / 5.; m.put(mt(STONE, -0.4), Shape::Rock(v(0.09, 0.08, 0.07), i), v(a.cosine() * 0.12, a.sine() * 0.12, 0.04)); }
            m.limb(PLATE.up(0.4), v(0., 0.42, 2.34), v(0., 0.42, 2.22), 0.014, 0.014);
            let hood = Shape::Cone(0.13, 0.06, 0.03);
            if act == Act::Open {
                // Tilt the hood away from the opening so it hangs between the flame and the road behind it.
                let turn = yaw(t).then(roll(1.05));
                m.turn(PLATE.up(0.2), hood, v(0., ROAD_LENS_OFFSET, 2.04) + turn.go(v(0., 0., 0.13)), turn);
            } else {
                m.put(PLATE.up(0.2), hood, v(0., ROAD_LENS_OFFSET, 2.17));
            }
            m.put(PLATE.up(0.1), block(0.10, 0.10, 0.018, 0.004), v(0., ROAD_LENS_OFFSET, 1.86));
            for (x, y) in [(-0.085, -0.085), (0.085, -0.085), (-0.085, 0.085), (0.085, 0.085)] { m.limb(PLATE.up(0.5), v(x, 0.42 + y, 1.86), v(x, 0.42 + y, 2.13), 0.014, 0.014); }
            // White where the flame stands behind the glass, so that it is a point of light from far off.
            m.put(if m.lit { mat(FIRE).up(1.8).glow(1.).pat(|p| if p.2.abs() < 0.07 { 1. } else { -0.7 }) } else { mt(BLACK, 1.4) }, block(0.078, 0.078, 0.125, 0.01), v(0., 0.42, 1.99));
        }
        // A board of its own for each, so that one can be told from the next, and iron bent up at the end.
        Hook | HookLamp => {
            m.put(mt(WOOD, 0.2).pat(boards), block(0.125, 0.026, 0.25, 0.01), v(0., 0.022, HOOK));
            m.limb(PLATE.up(0.6), v(0., 0.04, HOOK + 0.07), v(0., 0.17, HOOK + 0.07), 0.024, 0.024).limb(PLATE.up(0.9), v(0., 0.17, HOOK + 0.07), v(0., 0.20, HOOK + 0.15), 0.024, 0.02);
            if f == HookLamp { crate::rig::lantern(m, v(0., 0.16, HOOK + 0.08), (0., 0.)); }
        }
        // Two horns of oak on an iron plate, the rope wound on them in a figure of eight and gone up the wall.
        Cleat | CleatBare => {
            let rope = |up: f32| mt(LINEN, -1.1 + up);
            m.put(PLATE, block(0.10, 0.025, 0.20, 0.01), v(0., 0.02, 1.15)).put(mt(WOOD, 0.4), block(0.05, 0.06, 0.05, 0.01), v(0., 0.08, 1.15)).limb(mt(WOOD, 0.4), v(-0.05, 0.13, 0.95), v(0.05, 0.13, 1.35), 0.035, 0.035);
            if f == CleatBare { return; }
            for i in 0..4 { let z = 1.03 + 0.08 * i as f32; m.limb(rope(0.3 * (i % 2) as f32), v(-0.11, 0.14, z - 0.04), v(0.11, 0.14, z + 0.04), 0.028, 0.028); }
            m.turn(rope(0.1), Shape::Ring(0.12, 0.028), v(0., 0.12, 0.86), roll(FRAC_PI_2));
            m.limb(rope(0.2), v(0.06, 0.12, 1.20), v(0.02, 0.05, 2.95), 0.024, 0.024);
        }
        // Laid in three strands, that show as a slant along it.
        Rope | RopeShort => { let half = if f == Rope { 0.5 } else { 0.24 }; m.limb(mt(LINEN, -0.9).pat(|p| if (p.1 * 9. + p.0 * 14.).fract().abs() < 0.4 { -0.8 } else { 0.2 }), v(0., -half, 0.), v(0., half, 0.), 0.026, 0.026); }
        RopeUp => { m.limb(mt(LINEN, -0.9).pat(|p| if (p.2 * 9. + p.0 * 14.).fract().abs() < 0.4 { -0.8 } else { 0.2 }), v(0., 0., -0.5), v(0., 0., 0.5), 0.026, 0.026); }
        // Dressed below, as whoever stood under it knew it, and rough where nobody ever saw it.
        Slab => {
            let stone = mt(STONE, -0.2);
            m.put(stone.pat(|p| if (p.0 * 2. + 0.5).fract().abs() < 0.06 || (p.1 * 2. + 0.5).fract().abs() < 0.06 { -0.5 } else { 0. }), block(0.47, 0.46, 0.07, 0.03), v(0., 0., 0.08));
            for (x, y, r) in [(-0.2, 0.15, 0.2), (0.22, -0.2, 0.17), (0.15, 0.25, 0.14), (-0.25, -0.25, 0.15)] { m.put(stone.up(-0.3), ball(r, r, 0.09), v(x, y, 0.15)); }
        }
        // Four planks on two joists, laid flush, and no two of one age.
        Boards | RepairBoards => {
            // New planks are cut in thicker grains but laid over the same joins as the old ones.
            let (big, fresh) = if f == RepairBoards { (4.2, 0.65) } else { (1., 0.) };
            for y in [-0.32, 0.32] { m.put(mt(WOOD, -1.2 + fresh).big(big), block(0.495, 0.05, 0.03, 0.), v(0., y, 0.0)); }
            for i in 0..4 { m.put(mat(WOOD).up([0.1, -0.5, 0.4, -0.2][i] + fresh).big(big).pat(|p| if (p.1 * 6. + p.0 * 20.).sine() > 0.85 { -0.8 } else { 0. }), block(0.117, 0.495, 0.022, 0.006), v(-0.372 + 0.248 * i as f32, 0., 0.045)); }
            for x in [-0.372, 0.124] { for y in [-0.32, 0.32] { m.dot(v(x, y, 0.067), v(0., 0., 1.), 0x2a2624, 0.); } }
        }
        other => unreachable!("no model for {other:?}"),
    }
}

#[cfg(test)]
mod repair_tests {
    use crate::{Figure, Stuff, plan};

    #[test]
    fn repair_boards_are_their_own_affordable_stock() {
        let p = plan(Figure::RepairBoards);
        let stock = p.slots.iter().filter(|s| s.stuff == Stuff::Wood).count();
        println!("{stock} wood grains in a tile of new boards ({} places, extent {:?})", p.slots.len(), p.size);
        assert!(p.slots.len() == stock && (85..=138).contains(&stock));
        assert_eq!(p.size, plan(Figure::Boards).size);
    }
}
