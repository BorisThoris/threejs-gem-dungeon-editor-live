//! The few who live above. One rig like everybody's; what tells them apart is what they wear and what they work with.
//! `Kneel` is whatever each of them does all day; `Down` is hurt, and sitting where it happened.

use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::rig::*;
use crate::sdf::*;
use crate::{Act, Figure, Zone};
use std::f32::consts::TAU;

const DARK: Mat = mat(BLACK).flat(0.2);

fn moves(f: Figure, act: Act, t: f32) -> Pose {
    let s = (t * TAU).sine();
    let i = Pose { root: v(0., 0., -0.02 + 0.012 * s), head: (0.02 + 0.02 * s, 0.10 * s, 0.), foot: [v(0., -0.02, 0.), v(-0.03, 0.03, 0.)], sway: (0., 0.02 * s), t, ..REST_POSE };
    match act {
        Act::Walk => Pose { hand: [v(0.10, -0.12, -0.30), v(0.14 + 0.08 * (t * TAU).cosine(), 0.10, -0.30)], aim: v(0.6, 0., -0.8), ..gait(t, 0.24, 0.12, 0.03, 0.06) },
        Act::Stagger => Pose { root: v(-0.10, 0., -0.08), lean: (-0.35, 0.15 * s), head: (-0.3, 0.2, 0.2 * s), hand: [v(0.24, -0.24, 0.10), v(0.24, 0.24, 0.10)], ..i },
        // Sat down against whatever is there, a hand to where it hurts.
        Act::Down | Act::Dead => Pose { root: v(-0.05, 0., -0.24), lean: (0.38 + 0.03 * s, 0.10), head: (0.35, 0., 0.12), foot: [v(0.26, -0.05, 0.), v(0.16, 0.05, 0.)], hand: [v(0.24, 0.12, -0.20), v(0.20, 0.10, -0.32)], ..i },
        Act::Sleep => Pose { root: v(-0.04, 0., -0.26), lean: (0.30 + 0.02 * s, 0.), head: (0.62, 0.15, 0.1), foot: [v(0.24, -0.04, 0.), v(0.20, 0.04, 0.)], hand: [v(0.22, 0.10, -0.26), v(0.22, -0.10, -0.26)], ..i },
        Act::Kneel => match f {
            // Up slowly, down at once, and it lies a moment.
            Figure::Smith => {
                let up = if t < 0.62 { smooth(0., 0.62, t) } else { 1. - ((t - 0.62) / 0.08).smaller(1.) };
                Pose { root: v(0.02, 0., -0.05 - 0.03 * (1. - up)), lean: (0.36 - 0.24 * up, 0.), twist: 0.25 * up - 0.1, head: (0.28, 0., 0.), hand: [v(0.30, 0.02, -0.24), v(0.26 - 0.14 * up, 0.02, -0.16 + 0.42 * up)], aim: v(1. - 0.9 * up, 0., 0.1 + 0.9 * up), edge: v(0., 0., -1.), ..i }
            }
            Figure::Lamplighter => Pose { root: v(0., 0., -0.20), lean: (0.62 + 0.05 * s, 0.), head: (0.30, 0.1 * s, 0.), foot: [v(0.14, -0.03, 0.), v(-0.12, 0.05, 0.)], hand: [v(0.24, -0.02, -0.30), v(0.28 + 0.05 * s, 0., -0.34 + 0.05 * s)], ..i },
            Figure::Outfitter => {
                let raises = smooth(0., 0.6, t) * (1. - smooth(0.7, 1., t));
                Pose { head: (0.12 + 0.17 * raises, 0., 0.), lean: (0.14 * raises, 0.),
                    hand: [v(0.26 + 0.12 * raises, -0.22, -0.25 + 0.47 * raises), v(0.29 + 0.17 * raises, 0.19, -0.25 + 0.57 * raises)], ..i }
            }
            // With the glass to an eye.
            _ => Pose { lean: (-0.10, 0.), head: (-0.22, 0.12 * s, 0.), hand: [v(0.28, 0.12, 0.16), v(0.20, -0.10, 0.20)], aim: v(1., 0., 0.25), ..i },
        },
        _ => i,
    }
}

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    let b = match f {
        Figure::Smith => Body { size: 1.04, shoulders: 0.29, hips: 0.13, ..DELVER },
        Figure::Lamplighter => Body { size: 1.06, hip: 0.46, shoulders: 0.22, stoop: 0.12, ..DELVER },
        _ => Body { size: 0.96, shoulders: 0.22, stoop: 0.08, ..DELVER },
    };
    let p = moves(f, act, t);
    let j = b.joints(&p);
    match f { Figure::Smith => smith(m, &b, &j, &p), Figure::Lamplighter => lamplighter(m, &b, &j, &p), Figure::Outfitter => outfitter(m, &b, &j, &p), _ => watcher(m, &b, &j, &p) }
}

/// How high the chin is, or the beard under it, of one who stands and listens.
pub fn chin(f: Figure) -> f32 {
    let mut parts = vec![];
    crate::pose(f, Act::Idle, 0., &mut parts);
    crate::plan(f).slots.iter().filter(|s| s.zone == Zone::Head).map(|s| parts[s.part as usize].put(s.at).2).fold(f32::MAX, Alike::smaller)
}

/// A face as it is painted, from the brows down, as somebody in front of it sees it: a letter for every mark, 32 to the unit.
/// No two halves are the same.
fn face(m: &mut Model, skin: [u32; 3], brow: u32, iris: u32, rows: &[&str]) {
    // On the front of the head: its middle, and how far out it is each way.
    let (c, r) = (v(0.02, 0., -0.02), v(0.18, 0.175, 0.20));
    for (z, row) in rows.iter().enumerate() { for (y, mark) in row.chars().enumerate() {
        let (y, z) = ((y as f32 - 4.5) / 32., 0.075 - z as f32 / 32.);
        let rgb = match mark {
            'b' => brow, 'w' => 0xe6dcc8, 'g' => 0xb3a493, 's' => 0xfffbe0, 'i' => INK, 'c' => iris, 'm' => 0x7a2f30, 'n' => 0xa9524a,
            'h' => skin[0], 'd' => skin[1], 'l' => skin[2], _ => continue,
        };
        let q = v(0., y / r.1, (z - c.2) / r.2);
        let x = (1. - q.1 * q.1 - q.2 * q.2).larger(0.05).sqrt();
        m.dot(v(c.0 + x * r.0, y, z), v(x / r.0, q.1 / r.1, q.2 / r.2).norm(), rgb, 0.).wide(1);
    } }
}
/// It stands out from the face, so it has a side in the light and one in the shade by itself.
fn nose(m: &mut Model, skin: Mat, long: f32, wide: f32, aside: f32) { m.join_limb(0.015, skin, v(0.185, 0., 0.02), v(0.205 + long, aside, -0.065), 0.016, wide); }

fn smith(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    legs(m, b, j, mt(DRAB, -1.), HIDE.up(-1.), 0.082);
    m.turn(mt(LINEN, -0.8), Shape::Cloth(Cloth { h: 0.46, top: 0.23, hem: 0.25, flat: 0.8, folds: 3., deep: 0.015, rag: 0., sway: (0., 0.), phase: 0. }), j.chest + v(0., 0., 0.12), j.spine);
    // The apron, chest to knee.
    m.turn(HIDE.up(0.3), Shape::Cloth(Cloth { h: 0.60, top: 0.21, hem: 0.31, flat: 1., folds: 3., deep: 0.015, rag: 0.02, sway: p.sway, phase: 0.4 }), j.chest + j.spine.go(v(0.05, 0., 0.02)), j.spine);
    m.turn(HIDE.up(-0.8), Shape::Ring(0.27, 0.035), j.hips + v(0.02, 0., 0.10), j.spine);
    for i in 0..2 { arm(m, b, j, i, [mt(LINEN, -0.6), FLESH.up(-0.4)], FLESH.up(-0.5), 0.096); }
    let zone = std::mem::replace(&mut m.zone, Zone::Held);
    m.within(j.hand[1], j.grip, |m| {
        m.limb(mt(WOOD, 0.6), v(0., 0., -0.08), v(0., 0., 0.30), 0.032, 0.032);
        m.put(STEEL.up(-0.3), block(0.13, 0.062, 0.066, 0.015), v(0.02, 0., 0.33));
    });
    m.zone = zone;
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(FLESH.up(-0.4), ball(0.18, 0.18, 0.20), v(0.02, 0., -0.02));
        nose(m, FLESH.up(-0.2), 0.012, 0.034, 0.008);
        // A red cloth over the hair, knotted behind.
        m.put(mt(RED, 0.), ball(0.205, 0.205, 0.13), v(-0.02, 0., 0.135)).join_limb(0.03, mt(RED, -0.4), v(-0.17, 0., 0.06), v(-0.30, 0.05, -0.06), 0.06, 0.03);
        m.join(0.02, mt(DRAB, -1.4), ball(0.08, 0.17, 0.13), v(-0.11, 0., -0.08));
        // The nose was broken once, and the cheek burnt.
        face(m, [0xe0a878, 0x8a4f3a, 0x5f3530], 0x3b2a30, 0x5c443d, &[
            "      bbb ",
            " bbb  lll ",
            " lis  wis ",
            " gcw  gcw ",
            "  d    ddl",
            " h      dl",
            "  d    d  ",
            "   mmmm   ",
            "    nn  d ",
        ]);
    });
}

fn outfitter(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    let coat = mt(TEAL, 0.3).of(crate::Stuff::Cloth);
    let trim = mt(GOLD, -0.5).of(crate::Stuff::Cloth);
    legs(m, b, j, mt(DRAB, -0.5), HIDE, 0.074);
    m.turn(coat, Shape::Cloth(Cloth { h: 0.64, top: 0.23, hem: 0.29, flat: 0.95, folds: 5., deep: 0.02, rag: 0., sway: p.sway, phase: 0. }), j.chest + v(0., 0., 0.07), j.spine);
    m.within(j.chest, j.spine, |m| {
        m.limb(trim, v(0.17, -0.20, 0.28), v(0.21, 0.15, -0.24), 0.045, 0.035);
        m.put(BRASS, block(0.025, 0.05, 0.07, 0.01), v(0.24, -0.04, 0.02));
    });
    for i in 0..2 { arm(m, b, j, i, [coat, coat.up(-0.4)], FLESH.up(-0.7), 0.076); }
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        let skin = FLESH.up(-0.7);
        m.put(skin, ball(0.18, 0.175, 0.20), v(0.02, 0., -0.02));
        nose(m, skin, 0.02, 0.035, -0.006);
        m.put(coat, ball(0.20, 0.20, 0.12), v(-0.018, 0.0, 0.15));
        m.put(trim, ball(0.205, 0.204, 0.03), v(-0.016, 0., 0.09));
        m.put(mt(DRAB, -0.6), ball(0.095, 0.15, 0.074), v(0.10, 0., -0.17));
        face(m, [0xcb9975, 0x8e634d, 0xefbf96], 0x42342c, 0x4b7263, &[
            " bbb  bb  ", "  ww  ww  ", "  is  si  ", "          ", "    h     ", "    d     ", "          ",
        ]);
    });
}

fn lamplighter(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    legs(m, b, j, mt(BLUE, -1.4), HIDE.up(-0.6), 0.066);
    m.turn(mt(BLUE, -0.4), Shape::Cloth(Cloth { h: 0.74, top: 0.19, hem: 0.33, flat: 0.98, folds: 5., deep: 0.025, rag: 0.03, sway: p.sway, phase: 0.7 }), j.chest + v(0., 0., 0.12), j.spine);
    m.turn(mt(GOLD, -0.6), Shape::Ring(0.16, 0.055), j.chest + j.spine.go(v(0.02, 0., 0.11)), j.spine);
    // A basket on the back, and what was found in it.
    m.within(j.chest + j.spine.go(v(-0.27, 0., -0.10)), j.spine, |m| {
        m.put(mt(WOOD, 1.), Shape::Cone(0.13, 0.19, 0.18), V::default()).join(0., mt(WOOD, 0.2), Shape::Ring(0.19, 0.03), v(0., 0., 0.17));
        for (y, x, up) in [(-0.08, 0.02, 0.36), (0.05, -0.04, 0.42), (0.10, 0.05, 0.31)] { m.join_limb(0., mt(WOOD, -0.6), v(x * 0.5, y * 0.5, 0.05), v(x, y, up), 0.032, 0.026); }
    });
    for i in 0..2 { arm(m, b, j, i, [mt(BLUE, 0.), mt(BLUE, 0.2)], FLESH, 0.074); }
    lantern(m, j.hand[0], (p.sway.0 * 1.4, p.sway.1 * 2.));
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(FLESH, ball(0.18, 0.175, 0.20), v(0.02, 0., -0.02)).join(0.02, mt(LINEN, 0.6), ball(0.11, 0.14, 0.12), v(0.085, 0., -0.17));
        nose(m, FLESH.up(-0.5), 0.022, 0.040, -0.004);
        // Straw, and wide enough for rain.
        m.within(v(-0.02, 0., 0.145), pitch(0.08), |m| { m.put(mt(DRAB, 1.6), Shape::Ball(v(0.36, 0.36, 0.045)), V::default()).join(0.03, mt(DRAB, 1.4), Shape::Cone(0.18, 0.10, 0.09), v(0., 0., 0.09)).join(0., mt(BLUE, -0.6), Shape::Cyl(0.185, 0.025, 0.01), v(0., 0., 0.04)); });
        // Up at dusk and up at dawn.
        face(m, [0xf0bd8a, 0xa8644a, 0x7a4138], 0xe0d8c0, 0x4775a8, &[
            " bbbb  bb ",
            "blll  lllb",
            " wis  lis ",
            " gcg  gcg ",
            " ddl  ldd ",
            "d        d",
        ]);
    });
}

fn watcher(m: &mut Model, b: &Body, j: &Joints, p: &Pose) {
    legs(m, b, j, mt(MOSS, -1.2), HIDE.up(-0.4), 0.062);
    m.turn(mt(MOSS, 0.2), Shape::Cloth(Cloth { h: 0.78, top: 0.17, hem: 0.38, flat: 0.98, folds: 7., deep: 0.03, rag: 0.02, sway: p.sway, phase: 0.2 }), j.chest + v(0., 0., 0.12), j.spine);
    m.turn(mt(LINEN, 0.5), Shape::Cloth(Cloth { h: 0.26, top: 0.19, hem: 0.34, flat: 0.98, folds: 5., deep: 0.02, rag: 0., sway: (0., 0.), phase: 1. }), j.chest + v(-0.01, 0., 0.17), j.spine);
    for i in 0..2 { arm(m, b, j, i, [mt(MOSS, 0.4), mt(MOSS, 0.6)], FLESH.up(-1.), 0.074); }
    let zone = std::mem::replace(&mut m.zone, Zone::Held);
    m.within(j.hand[1], j.grip, |m| { m.limb(BRASS, v(0., 0., -0.10), v(0., 0., 0.14), 0.040, 0.040).join(0., BRASS.up(0.8), Shape::Cyl(0.055, 0.03, 0.01), v(0., 0., 0.30)).join_limb(0., BRASS.up(-0.6), v(0., 0., 0.12), v(0., 0., 0.29), 0.048, 0.050); });
    m.zone = zone;
    m.on(Zone::Head);
    m.within(j.head, j.look, |m| {
        m.put(FLESH.up(-1.), ball(0.18, 0.175, 0.20), v(0.02, 0., -0.02));
        nose(m, FLESH.up(-0.9), 0.006, 0.026, 0.);
        // Grey, and pinned up out of the way.
        m.put(mt(LINEN, 0.8), ball(0.20, 0.20, 0.17), v(-0.05, 0., 0.075)).join(0.03, mt(LINEN, 1.), orb(0.095), v(-0.15, 0., 0.20)).join_limb(0., DARK, v(-0.15, -0.14, 0.23), v(-0.15, 0.14, 0.19), 0.018, 0.018);
        // Lines at the eyes, and the one that goes to the glass is the narrower.
        face(m, [0xb87650, 0x70382f, 0x4c2428], 0xb8b0a6, 0x546a37, &[
            "  bb   bb ",
            " b ll ll b",
            " wis  lll ",
            "lgcw  gisl",
            "  dd  dd  ",
            "l        l",
            "  l    l  ",
            "   nmmn   ",
            "    dd    ",
        ]);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_chin_is_under_the_face_and_over_the_chest() {
        for f in [Figure::Smith, Figure::Lamplighter, Figure::Watcher] {
            let (z, top) = (chin(f), crate::plan(f).size.1);
            println!("{f:?}: {z} of {top}");
            assert!(z < top - 0.3 && z > top * 0.5, "{f:?}: {z} of {top}");
        }
    }
}
