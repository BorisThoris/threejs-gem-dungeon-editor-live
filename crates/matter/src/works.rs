//! What stands in rooms that are made of something. As in `props`: x is right, y towards the viewer, z up.

use crate::same::Same;
use crate::foes::SHADE;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Stuff, Zone};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Dressed blocks: a dark line between courses, and between stones in a course.
fn courses(p: V) -> f32 { let row = (p.2 * 5.).floor(); if (p.2 * 5.).fract() < 0.14 || ((p.0 + p.1) * 3. + row * 0.5).rem_euclid(1.) < 0.10 { -1.6 } else { hash2(row as i32, ((p.0 + p.1) * 3. + row * 0.5).floor() as i32, 8) * 1.1 - 0.5 } }
fn staves(p: V) -> f32 { let a = p.1.arctangent2(p.0) * 14. / TAU; if (a - a.round()).abs() > 0.40 { -1.1 } else { hash2(a.round() as i32, 0, 9) * 0.6 - 0.3 } }
fn polar(a: f32, r: f32, z: f32) -> V { v(a.cosine() * r, a.sine() * r, z) }

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    use Figure::*;
    let open = if act == Act::Open { smooth(0., 1., t) } else { 0. };
    match f {
        // A bucket with a lip to pour from, a bail over it, and as much coal as one fire takes.
        Scuttle => {
            let iron = PLATE.up(-0.2);
            m.put(iron, Shape::Cone(0.20, 0.31, 0.20), v(0., 0., 0.22)).join(0.04, iron, Shape::Cone(0.10, 0.20, 0.13), v(0., 0.22, 0.32)).cut(SHADE, Shape::Cone(0.17, 0.28, 0.18), v(0., 0., 0.27)).join(0., iron.up(0.8), Shape::Cyl(0.215, 0.03, 0.01), v(0., 0., 0.03));
            for k in [-1., 1.] { m.limb(iron.up(0.7), v(0.30 * k, 0., 0.40), v(0.16 * k, -0.06, 0.68), 0.017, 0.017); }
            m.limb(iron.up(0.7), v(-0.16, -0.06, 0.68), v(0.16, -0.06, 0.68), 0.024, 0.024);
            if m.lit { for i in 0..13u32 { let a = i as f32 * 2.4; m.put(mt(BLACK, 1.1 + 0.5 * (i % 3) as f32).spec(1.6), Shape::Rock(v(0.085, 0.075, 0.065), i + 5), v(a.cosine() * 0.019 * i as f32, a.sine() * 0.017 * i as f32, 0.45 - 0.006 * i as f32)); } }
        }
        // Its back to a wall: a hearth of blocks under a hood, and a lip the slag runs out over.
        Forge => {
            let stone = mat(STONE).up(-0.6).pat(courses);
            let hot = if m.lit { mat(FIRE).up(-0.2).glow(1.) } else { mt(BLACK, 1.5) };
            m.put(stone, block(0.48, 0.40, 0.34, 0.02), v(0., -0.06, 0.34)).join(0., stone.up(0.8), block(0.50, 0.42, 0.045, 0.02), v(0., -0.06, 0.70)).cut(SHADE, block(0.32, 0.26, 0.12, 0.02), v(0., 0., 0.72));
            for i in 0..11u32 { let a = i as f32 * 2.4; m.put(if i % 4 == 3 { mt(BLACK, 1.6) } else { hot }, Shape::Rock(v(0.10, 0.09, 0.07), i), v(a.cosine() * 0.022 * i as f32, a.sine() * 0.018 * i as f32, 0.68)); }
            for x in [-0.42, 0.42] { m.put(stone.up(-0.2), block(0.07, 0.10, 0.42, 0.01), v(x, -0.36, 1.12)); }
            m.put(PLATE.up(-0.2), Shape::Cone(0.52, 0.20, 0.26), v(0., -0.22, 1.72)).join(0., PLATE.up(-0.7), Shape::Cyl(0.19, 0.34, 0.01), v(0., -0.22, 2.24)).join(0., PLATE.up(0.8), Shape::Ring(0.52, 0.030), v(0., -0.22, 1.46));
            m.put(PLATE.up(0.4), block(0.13, 0.12, 0.05, 0.01), v(0., 0.42, 0.60)).cut(hot, block(0.075, 0.2, 0.06, 0.), v(0., 0.42, 0.66));
            m.limb(hot, v(0., 0.52, 0.61), v(0., 0.55, 0.02), 0.052, 0.085);
        }
        // Iron on a stump, and the hammer nobody has put away.
        Anvil => {
            m.put(mat(WOOD).pat(staves), Shape::Cone(0.30, 0.27, 0.20), v(0., 0., 0.20)).join(0., PLATE, Shape::Cyl(0.295, 0.03, 0.), v(0., 0., 0.30));
            let iron = mat(IRON).up(-0.3).spec(1.8);
            m.put(iron, block(0.20, 0.14, 0.05, 0.02), v(0., 0., 0.44)).join(0.05, iron, block(0.10, 0.08, 0.09, 0.02), v(0., 0., 0.55)).join(0.05, iron.up(0.4), block(0.26, 0.12, 0.07, 0.015), v(-0.04, 0., 0.69)).join_limb(0.03, iron.up(0.2), v(0.20, 0., 0.70), v(0.46, 0., 0.73), 0.075, 0.015);
            m.limb(mt(WOOD, 0.7), v(-0.10, 0.10, 0.79), v(0.20, -0.09, 0.80), 0.028, 0.028).join(0., PLATE.up(0.8), block(0.055, 0.10, 0.055, 0.01), v(-0.14, 0.12, 0.81));
        }
        // A slab on two blocks, worn hollow in three places. What lies in them is put there by whoever lays it: here it is ash, as dark
        // as a sleeve, so that iron there is the iron of an arm.
        Bench => {
            let stone = mat(STONE).up(0.2).pat(courses);
            for x in [-0.32, 0.32] { m.put(stone.up(-0.8), block(0.10, 0.20, 0.27, 0.02), v(x, 0., 0.27)); }
            m.put(stone.up(0.4), block(0.48, 0.27, 0.06, 0.02), v(0., 0., 0.60));
            for (x, z) in [(0.3, Zone::ArmL), (0., Zone::Torso), (-0.3, Zone::ArmR)] {
                m.on(z).put(mat(STONE).up(-0.9).of(Stuff::Ash), Shape::Rock(v(0.12, 0.12, 0.09), 3 + z as u32), v(x, 0.02, 0.70));
                for i in 0..5u32 { let a = i as f32 * 2.5; m.put(mat(STONE).up(-1.1).of(Stuff::Ash), Shape::Rock(v(0.04, 0.035, 0.03), i), v(x + a.cosine() * 0.10, 0.02 + a.sine() * 0.12, 0.68)); }
            }
            m.on(Zone::Torso);
        }
        TimberSaw => {
            let wood = mat(WOOD).of(Stuff::Wood).up(-0.15).big(4.05);
            let iron = PLATE.of(Stuff::Iron).up(0.65).big(4.2);
            for y in [-0.29, 0.29] {
                for x in [-1., 1.] {
                    m.limb(wood, v(x * 0.32, y, 0.), v(x * 0.19, y, 0.52), 0.07, 0.065);
                }
                m.put(wood.up(0.55), block(0.24, 0.085, 0.065, 0.025), v(0., y, 0.53));
            }
            m.put(wood.up(-0.6), block(0.035, 0.34, 0.05, 0.01), v(0., 0., 0.56));
            m.put(iron, block(0.025, 0.32, 0.054, 0.012), v(0., 0., 0.64));
            for i in -3..=3 {
                let y = i as f32 * 0.077;
                m.limb(iron.up(0.4), v(0., y, 0.685), v(0., y + 0.038, 0.755), 0.023, 0.013);
            }
            m.limb(wood.up(1.2), v(0., 0.29, 0.67), v(0., 0.45, 0.77), 0.075, 0.062);
        }
        // Half a tun, hooped, full to the brim: what is in it can be seen from across the room.
        Tub | OilTub => {
            m.put(mat(WOOD).up(0.2).pat(staves), Shape::Cone(0.36, 0.43, 0.25), v(0., 0., 0.25)).cut(mat(WOOD).up(-1.4), Shape::Cyl(0.37, 0.08, 0.), v(0., 0., 0.49));
            for (z, r) in [(0.12, 0.385), (0.38, 0.425)] { m.put(PLATE.up(0.5), Shape::Cyl(r, 0.032, 0.01), v(0., 0., z)); }
            let oil = f == OilTub;
            let wet = |up: f32| if oil { mt(GOLD, up * 0.5 - 1.7).spec(3.5).of(Stuff::Oil) } else { mt(BLUE, up).spec(3.).glow(0.12).of(Stuff::Water) };
            m.put(wet(0.6), Shape::Cyl(0.375, 0.02, 0.), v(0., 0., 0.435)).put(wet(2.), Shape::Ring(0.14, 0.012), v(0.05, 0.03, 0.455)).put(wet(1.5), Shape::Ring(0.27, 0.012), v(0.02, 0., 0.455));
            m.limb(PLATE.up(0.9), v(0.30, 0.10, 0.40), v(0.46, 0.24, 1.02), 0.022, 0.022).join_limb(0., PLATE.up(0.9), v(0.46, 0.24, 1.02), v(0.52, 0.16, 1.02), 0.022, 0.022);
        }
        // On its side in a cradle, a tap at the front, and what has run from the tap down the wood for years.
        Cask => {
            for y in [-0.22, 0.20] { m.put(mt(WOOD, -0.8), block(0.34, 0.05, 0.10, 0.01), v(0., y, 0.10)); }
            let wood = mat(WOOD).up(0.6).pat(staves);
            m.within(v(0., 0., 0.48), roll(FRAC_PI_2), |m| {
                m.put(wood, Shape::Cone(0.29, 0.36, 0.20), v(0., 0., -0.20)).join(0.05, wood, Shape::Cone(0.36, 0.29, 0.20), v(0., 0., 0.20));
                for (z, r) in [(-0.27, 0.335), (-0.06, 0.365), (0.12, 0.365), (0.30, 0.325)] { m.put(mt(GOLD, -1.2).spec(1.), Shape::Cyl(r, 0.028, 0.01), v(0., 0., z)); }
                m.put(mt(WOOD, -0.4).pat(|p| if (p.0 * 7.).fract().abs() < 0.2 { -1.4 } else { 0. }), Shape::Cyl(0.25, 0.02, 0.), v(0., 0., 0.40));
            });
            m.limb(BRASS.up(0.5), v(0., 0.40, 0.30), v(0., 0.52, 0.29), 0.038, 0.032).join_limb(0., BRASS.up(0.5), v(0., 0.49, 0.29), v(0., 0.49, 0.40), 0.018, 0.026);
            let run = mt(GOLD, -1.7).spec(3.5).of(Stuff::Oil);
            m.limb(run, v(0., 0.51, 0.25), v(0.01, 0.50, 0.03), 0.018, 0.034).put(run, Shape::Cyl(0.14, 0.018, 0.01), v(0., 0.50, 0.02));
            // A flame, painted on, for whoever cannot read.
            for (x, z) in [(0., 0.62), (0., 0.57), (-0.05, 0.57), (0.05, 0.53), (0., 0.52), (-0.05, 0.52), (0., 0.47), (0.05, 0.48)] { m.dot(v(x, 0.43, z), v(0., 1., 0.), 0xe07148, 0.25); }
        }
        // Black iron on three legs over its own coals.
        Cauldron => {
            for i in 0..8u32 { let a = i as f32 * 2.4; m.put(if m.lit && i % 3 != 1 { mat(FIRE).up(-0.5).glow(1.) } else { mt(BLACK, 1.6) }, Shape::Rock(v(0.10, 0.09, 0.065), i + 3), polar(a, 0.035 * i as f32, 0.05)); }
            for i in 0..3 { let a = i as f32 * TAU / 3. + 0.5; m.limb(PLATE.up(-0.2), polar(a, 0.30, 0.30), polar(a, 0.40, 0.02), 0.04, 0.03); }
            // The rim goes down and forward, over the front legs.
            m.within(v(0., 0.24 * open, 0.32 + 0.04 * open), roll(1.5 * open), |m| {
                let pot = mt(DARK_IRON, -0.5).spec(1.6);
                m.put(pot, ball(0.40, 0.40, 0.34), v(0., 0., 0.22)).cut(SHADE, ball(0.34, 0.34, 0.29), v(0., 0., 0.25)).cut(pot, block(0.6, 0.6, 0.2, 0.), v(0., 0., 0.62)).join(0., pot.up(1.1), Shape::Ring(0.365, 0.040), v(0., 0., 0.40));
                for k in [-1., 1.] { m.turn(PLATE.up(0.9), Shape::Ring(0.075, 0.02), v(0.42 * k, 0., 0.32), roll(FRAC_PI_2)); }
                let fat = |up: f32| mt(BONE, up).spec(1.5).glow(0.12).of(Stuff::Tallow);
                let low = 0.24 * open;
                m.put(fat(-0.3), Shape::Cyl(0.335 - 0.10 * open, 0.02, 0.), v(0., 0., 0.35 - low));
                for (i, (x, y)) in [(0.10, 0.08), (-0.14, 0.02), (0.02, -0.16), (-0.06, 0.18)].into_iter().enumerate() { m.put(fat(0.9), ball(0.05, 0.05, 0.03), v(x, y, 0.37 - low)); if i == 1 { m.put(mt(BONE, 0.4), Shape::Rock(v(0.05, 0.12, 0.04), 2), v(x + 0.08, y + 0.02, 0.38 - low)); } }
            });
        }
        // Three bags of it, grown together, lit from inside.
        Sac => {
            let skin = |up: f32, glow: f32| mt(MOSS, up).spec(1.).glow(glow).pat(|p| if ((p.0 * 9.).sine() + (p.1 * 11. + p.2 * 5.).sine() + (p.2 * 8.).cosine()).abs() < 0.22 { -1.5 } else { 0. });
            m.put(skin(0.4, 0.5), ball(0.30, 0.28, 0.36), v(-0.05, 0., 0.36)).join(0.06, skin(0.7, 0.6), ball(0.21, 0.20, 0.24), v(0.24, 0.10, 0.24)).join(0.06, skin(0.1, 0.45), ball(0.19, 0.18, 0.20), v(-0.20, 0.22, 0.20)).join(0.04, skin(-0.4, 0.3), Shape::Cyl(0.36, 0.03, 0.02), v(0., 0.04, 0.03));
            for i in 0..7 { let a = i as f32 * TAU / 7. + 0.3; m.limb(mt(MOSS, -1.), polar(a, 0.24, 0.08), polar(a + 0.15, 0.47, 0.015), 0.04, 0.012); }
            for (x, y, z) in [(-0.05, 0.27, 0.46), (0.06, 0.26, 0.38), (-0.15, 0.22, 0.52), (0.29, 0.29, 0.28), (0.20, 0.29, 0.20), (-0.22, 0.39, 0.23)] { m.dot(v(x, y, z), v(0., 1., 0.3), 0xc2ee50, 1.).wide(2); }
        }
        other => unreachable!("no model for {other:?}"),
    }
}

/// A pale bag on a short stalk, veined, and stretched thin when it is about to go.
pub fn sporecap(m: &mut Model, act: Act, t: f32) {
    let k = if act == Act::Open { t } else { 0. };
    let skin = mt(RED, 0.9).spec(0.6).glow(0.25 + 0.5 * k).pat(|p| if (p.0 * 13.).sine() * (p.1 * 13. + p.2 * 7.).sine() > 0.55 { 1.6 } else { 0. }).of(Stuff::Fungus);
    let fat = 1. + 0.28 * k;
    m.limb(mt(BONE, -0.7), V::default(), v(0.02, 0., 0.20), 0.10, 0.075);
    m.join(0.03, skin, ball(0.25 * fat, 0.25 * fat, 0.21 * fat), v(0.02, 0., 0.24 + 0.16 * fat));
    m.join(0.02, mt(BONE, 0.2), ball(0.06, 0.06, 0.05), v(0.02, 0., 0.24 + 0.36 * fat));
    for i in 0..5 { let a = i as f32 * TAU / 5. + 0.4; m.put(mt(BONE, -0.9), ball(0.05, 0.05, 0.035), polar(a, 0.20, 0.025)); m.limb(mt(BONE, -1.), polar(a, 0.07, 0.03), polar(a, 0.20, 0.02), 0.03, 0.02); }
}

/// Fired clay with a window of horn in it, stopped with wax: what it holds is no secret.
pub fn jar(m: &mut Model, f: Figure) {
    let (ramp, stuff) = match f { Figure::JarVenom => (VIOLET, Stuff::Venom), Figure::JarBalm => (RED, Stuff::Balm), Figure::JarQuicksilver => (IRON, Stuff::Quicksilver), _ => (BLACK, Stuff::Void) };
    let clay = mt(STONE, 0.7).pat(|p| if (p.2 * 9.).fract() < 0.2 { -0.8 } else { 0. });
    m.put(clay, ball(0.20, 0.20, 0.19), v(0., 0., 0.20)).join(0.04, clay.up(0.3), Shape::Cone(0.13, 0.10, 0.06), v(0., 0., 0.40)).join(0., clay.up(0.8), Shape::Ring(0.11, 0.022), v(0., 0., 0.45));
    m.put(mt(GOLD, -0.6), Shape::Cyl(0.095, 0.03, 0.01), v(0., 0., 0.47));
    let seen = mt(ramp, 1.).spec(3.).glow(if matches!(stuff, Stuff::Void | Stuff::Quicksilver) { 0. } else { 0.3 }).of(stuff);
    for i in 0..3 { let a = i as f32 * TAU / 3. + FRAC_PI_2; m.put(seen, ball(0.075, 0.075, 0.10), polar(a, 0.145, 0.20)); }
}
/// What it has drawn to itself over the years is still on it.
pub fn lodestone(m: &mut Model) {
    let stone = mt(BLACK, 1.2).spec(0.5).of(Stuff::Lode);
    m.put(stone, Shape::Rock(v(0.30, 0.26, 0.30), 3), v(0., 0., 0.26)).join(0.08, stone.up(0.4), Shape::Rock(v(0.21, 0.19, 0.36), 7), v(0.03, 0., 0.66)).join(0.05, stone.up(0.8), Shape::Rock(v(0.13, 0.12, 0.18), 11), v(0.05, 0.02, 1.02));
    for i in 0..14u32 { let (a, z) = (i as f32 * 2.4, 0.2 + 0.055 * i as f32); let r = 0.27 - 0.012 * i as f32; m.limb(PLATE.up(0.6), polar(a, r, z), polar(a + 0.12, r + 0.10, z + 0.03), 0.016, 0.010); }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The mouth of a pot that has been pushed over is on the side it was pushed to, and that is where the fat goes.
    #[test]
    fn a_cauldron_tips_the_way_it_faces() {
        let mut m = Model::default();
        build(&mut m, Figure::Cauldron, Act::Open, 1.);
        let fat: Vec<f32> = m.prims.iter().filter(|p| p.mat.stuff == Some(Stuff::Tallow)).map(|p| p.t.1).collect();
        assert!(!fat.is_empty() && fat.iter().all(|y| *y > 0.25), "{fat:?}");
    }
}
