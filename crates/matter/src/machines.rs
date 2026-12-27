//! Parts that machines are put together from: what is pulled, what pulls, and what holds until it is let go. As in `props`: x is
//! right, y towards the viewer, z up. What hangs on a wall stays off the floor, or it would be taken to stand on it.

use crate::same::Same;
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Zone};

/// Radius of a stone turned to roll down a row, in tiles.
pub const RADIUS: f32 = 0.46;
/// Of a cart's wheel.
pub const WHEEL: f32 = 0.16;

/// How long an arm of the bow is, and the string from its tip to the middle. Neither ever gets longer: the arms bend as far as the
/// string asks them to.
const ARM: f32 = 0.33;
const STRING: f32 = 0.325;
/// Where the arms are let into the stock, and how far behind that the string is, slack and drawn.
const AT: f32 = 0.30;
const SLACK: f32 = 0.057;
const DRAWN: f32 = 0.24;
/// How high the bolt lies, and how far out of the wall the middle of it is when the bow is drawn.
pub const BOLT_H: f32 = 1.;
pub const BOLT_OUT: f32 = 0.32;
/// How high the weight hangs when it is wound up, and how far it can go down.
const WOUND: f32 = 1.22;
const GOES: f32 = 0.92;
/// Links to one length of the chain in the floor, and to an arm of it.
pub const LINKS: usize = 6;
pub const ARM_LINKS: usize = 3;

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    let open = if act == Act::Open { t.clamp(0., 1.) } else { 0. };
    match f {
        // A stone in an iron cage. The crossed bands show how fast it turns.
        Figure::Roundstone => {
            static STONE_FACE: Seam = Seam {
                runs: |p| p.0.abs() > 0.09 && p.1.abs() > 0.09 && p.2.abs() > 0.09,
                rgb: [139, 118, 97], stuff: crate::Stuff::Stone, glow: 0,
            };
            m.put(PLATE.up(0.6).of(crate::Stuff::Iron).seam(&STONE_FACE), Shape::Ball(v(RADIUS, RADIUS, RADIUS)), v(0., 0., RADIUS));
        }
        // A bow of ash across an oak stock, shut into an iron plate in the wall, with a box over it for the bolts to come. `Open` is how
        // far it is drawn.
        Figure::Wallbow => {
            let (oak, z) = (mt(WOOD, -0.5), BOLT_H - 0.03);
            m.put(PLATE.up(-0.2), block(0.12, 0.025, 0.26, 0.01), v(0., 0.02, z + 0.08));
            m.put(oak, block(0.045, 0.17, 0.035, 0.01), v(0., 0.20, z - 0.055)).put(PLATE.up(0.4), block(0.06, 0.035, 0.05, 0.01), v(0., AT, z - 0.045));
            for x in [-0.06, 0.06] { m.put(oak.up(0.4), block(0.014, 0.10, 0.16, 0.), v(x, 0.17, z + 0.20)); }
            // The latch, and the rod the chain in the floor pulls it down by.
            m.put(STEEL, block(0.022, 0.03, 0.045, 0.005), v(0., 0.06, z - 0.11)).limb(PLATE.up(0.8), v(0., 0.05, z - 0.14), v(0., 0.05, 0.13), 0.022, 0.022).put(STEEL, Shape::Ring(0.035, 0.018), v(0., 0.06, 0.13));
            let back = SLACK + (DRAWN - SLACK) * open;
            let sin = (ARM * ARM + back * back - STRING * STRING) / (2. * back * ARM);
            let (dx, dy) = (ARM * (1. - sin * sin).sqrt(), -ARM * sin);
            for s in [-1., 1.] { m.limb(mt(WOOD, 1.), v(0., AT, z), v(s * dx, AT + dy, z), 0.036, 0.022); }
            m.on(Zone::Held);
            for s in [-1., 1.] { m.limb(mt(LINEN, 0.6).thin(), v(0., AT - back, z), v(s * dx, AT + dy, z), 0.018, 0.018); }
        }
        // A lump of iron on a chain that goes over a wheel; the wheel's axle ends over the bow beside it. `Open` is how far it is down.
        Figure::Sinker => {
            let top = WOUND + 0.26;
            m.put(PLATE.up(-0.2), block(0.075, 0.025, 0.12, 0.01), v(0., 0.02, top)).limb(PLATE.up(0.3), v(0., 0.03, top), v(0., 0.16, top), 0.028, 0.022);
            m.turn(BRASS.up(-0.4), Shape::Ring(0.062, 0.022), v(0., 0.11, top), roll(std::f32::consts::FRAC_PI_2));
            m.limb(PLATE.up(0.8), v(-0.02, 0.11, top), v(-0.34, 0.11, top), 0.02, 0.02).limb(PLATE.up(0.8), v(-0.34, 0.11, top), v(-0.40, 0.09, BOLT_H + 0.2), 0.02, 0.02);
            // The two sides of the loop. The weight hangs on the outer one.
            for y in [0.05, 0.17] { m.limb(PLATE.up(0.4).pat(|p| if (p.2 * 12.).fract().abs() < 0.5 { 0.6 } else { -0.8 }).thin(), v(0., y, top), v(0., y, 0.24), 0.018, 0.018); }
            let z = WOUND - GOES * open;
            m.on(Zone::Heart).put(PLATE.up(-0.7), block(0.095, 0.075, 0.12, 0.02), v(0., 0.17, z)).put(PLATE.up(0.9), block(0.10, 0.08, 0.018, 0.), v(0., 0.17, z + 0.06)).put(PLATE.up(0.9), block(0.10, 0.08, 0.018, 0.), v(0., 0.17, z - 0.06));
        }
        // One tile of the chain that goes from a plate to what it lets go, in its groove.
        Figure::Line => {
            m.put(PLATE.up(-1.6), block(0.055, 0.50, 0.008, 0.), v(0., 0., 0.008));
            for i in 0..LINKS { let y = -0.417 + 0.1667 * i as f32; m.put(STEEL.up(-0.8), if i % 2 == 0 { block(0.035, 0.07, 0.012, 0.01) } else { block(0.014, 0.07, 0.024, 0.01) }, v(0., y, 0.024)); }
        }
        // The same where it turns: in from behind, round a pin, and out to the right.
        Figure::LineBend => {
            m.put(PLATE.up(-1.6), block(0.055, 0.28, 0.008, 0.), v(0., -0.22, 0.008)).put(PLATE.up(-1.6), block(0.22, 0.055, 0.008, 0.), v(0.28, 0., 0.008));
            for i in 0..LINKS {
                let far = -0.417 + 0.1667 * i as f32;
                let (long, wide) = if i % 2 == 0 { (block(0.035, 0.07, 0.012, 0.01), block(0.07, 0.035, 0.012, 0.01)) } else { (block(0.014, 0.07, 0.024, 0.01), block(0.07, 0.014, 0.024, 0.01)) };
                if far < 0. { m.put(STEEL.up(-0.8), long, v(0., far, 0.024)); } else { m.put(STEEL.up(-0.8), wide, v(far, 0., 0.024)); }
            }
            m.put(BRASS.up(-0.4), Shape::Cyl(0.05, 0.03, 0.01), v(0.05, -0.05, 0.03));
        }
        // The same where another chain comes in from the right.
        Figure::LineTee => {
            m.put(PLATE.up(-1.6), block(0.055, 0.50, 0.008, 0.), v(0., 0., 0.008)).put(PLATE.up(-1.6), block(0.22, 0.055, 0.008, 0.), v(0.28, 0., 0.008));
            for i in 0..LINKS { let y = -0.417 + 0.1667 * i as f32; m.put(STEEL.up(-0.8), if i % 2 == 0 { block(0.035, 0.07, 0.012, 0.01) } else { block(0.014, 0.07, 0.024, 0.01) }, v(0., y, 0.024)); }
            for i in 0..ARM_LINKS { let x = 0.12 + 0.15 * i as f32; m.put(STEEL.up(-0.8), if i % 2 == 0 { block(0.07, 0.014, 0.024, 0.01) } else { block(0.07, 0.035, 0.012, 0.01) }, v(x, 0., 0.024)); }
            m.put(BRASS.up(-0.4), Shape::Ring(0.05, 0.016), v(0., 0., 0.045));
        }
        // An iron arm between two cheeks on an oak sleeper, with its back to the wall. `Open` is how far it is pulled down.
        Figure::Lever => {
            let oak = mt(WOOD, -0.5);
            m.put(oak, block(0.13, 0.24, 0.05, 0.012), v(0., 0., 0.05));
            for x in [-0.065, 0.065] { m.put(PLATE.up(0.2), block(0.016, 0.10, 0.13, 0.01), v(x, 0., 0.21)); }
            m.limb(BRASS.up(-0.4), v(-0.10, 0., 0.27), v(0.10, 0., 0.27), 0.028, 0.028);
            m.on(Zone::Held);
            m.within(v(0., 0., 0.27), roll(1.3 * open - 0.25), |m| {
                m.limb(PLATE.up(0.7), v(0., 0., -0.10), v(0., 0., 0.62), 0.030, 0.024).limb(mt(WOOD, 0.8), v(0., 0., 0.56), v(0., 0., 0.80), 0.036, 0.036).put(BRASS, ball(0.042, 0.042, 0.042), v(0., 0., 0.82));
            });
        }
        // A pipe of brass out of the wall, bent down, a wheel on its valve, and the rod that lifts its flap.
        // A tile of the lid: planks on two battens, iron round them, and a ring to pull at.
        Figure::Hatch => {
            for y in [-0.30, 0.30] { m.put(PLATE.up(-0.5), block(0.495, 0.045, 0.034, 0.), v(0., y, 0.035)); }
            for i in 0..4 { m.put(mat(WOOD).up([-0.5, 0.2, -0.2, 0.4][i]), block(0.117, 0.495, 0.024, 0.006), v(-0.372 + 0.248 * i as f32, 0., 0.030)); }
            m.put(STEEL, Shape::Ring(0.09, 0.02), v(0., 0.08, 0.07));
        }
        // It runs along y, with its load of rock in it.
        Figure::Cart | Figure::CartWorn | Figure::CartBraced => {
            let worn = f != Figure::Cart;
            // What is left of the old cart's fittings is a single iron clip.
            let (rim, spoke) = if worn { (mt(WOOD, -0.5), mt(WOOD, 0.2)) } else { (PLATE, STEEL) };
            let round = t * std::f32::consts::TAU;
            for (x, y) in [(-0.33, -0.24), (0.33, -0.24), (-0.33, 0.24), (0.33, 0.24)] {
                m.within(v(x, y, WHEEL), pitch(if act == Act::Open { -round } else { 0. }), |m| {
                    m.turn(rim.up(-0.2), Shape::Cyl(WHEEL - 0.005, 0.03, 0.005), v(0., 0., 0.), roll(std::f32::consts::FRAC_PI_2));
                    m.put(spoke.up(0.6), block(0.045, 0.02, WHEEL - 0.03, 0.), v(0., 0., 0.)).put(spoke.up(0.6), block(0.045, WHEEL - 0.03, 0.02, 0.), v(0., 0., 0.));
                });
            }
            m.put(mt(WOOD, -1.), block(0.27, 0.42, 0.035, 0.01), v(0., 0., 0.23));
            for x in [-0.27, 0.27] { m.put(mt(WOOD, -0.2), block(0.025, 0.42, 0.17, 0.01), v(x, 0., 0.42)); }
            for y in [-0.41, 0.41] { m.put(mt(WOOD, 0.1), block(0.29, 0.025, 0.17, 0.01), v(0., y, 0.42)); }
            for y in [-0.25, 0.25] { for x in [-0.30, 0.30] { m.put(rim.up(0.2), block(0.015, 0.035, 0.18, 0.), v(x, y, 0.42)); } }
            for (x, y, r) in [(-0.10, -0.20, 0.15), (0.11, -0.05, 0.16), (-0.08, 0.14, 0.17), (0.12, 0.25, 0.12)] { m.put(PLATE.of(crate::Stuff::Stone), ball(r, r, r * 0.8), v(x, y, 0.47)); }
            if worn {
                m.put(PLATE.up(0.4), block(0.034, 0.026, 0.057, 0.002), v(-0.316, 0.12, 0.42));
            }
            if f == Figure::CartBraced {
                m.put(mt(WOOD, 0.8), block(0.13, 0.11, 0.115, 0.004), v(0., -0.16, 0.12));
            }
        }
        Figure::Pipe => {
            const UP: f32 = 1.25;
            m.turn(PLATE.up(-0.2), Shape::Cyl(0.12, 0.025, 0.01), v(0., 0.02, UP), roll(0.)).put(PLATE.up(-0.2), block(0.12, 0.022, 0.12, 0.02), v(0., 0.02, UP));
            m.limb(BRASS.up(-0.5), v(0., 0.03, UP), v(0., 0.26, UP), 0.055, 0.055).limb(BRASS.up(-0.5), v(0., 0.26, UP), v(0., 0.30, UP - 0.20), 0.055, 0.06);
            m.put(BRASS, Shape::Ring(0.058, 0.02), v(0., 0.30, UP - 0.22));
            m.limb(PLATE.up(0.8), v(0.08, 0.05, UP - 0.08), v(0.08, 0.05, 0.13), 0.02, 0.02).put(STEEL, Shape::Ring(0.035, 0.018), v(0.08, 0.06, 0.13));
            m.limb(PLATE.up(0.5), v(0., 0.16, UP), v(0., 0.16, UP + 0.14), 0.02, 0.02);
            m.on(Zone::Held).put(STEEL, Shape::Ring(0.085, 0.02), v(0., 0.16, UP + 0.15)).limb(STEEL, v(-0.08, 0.16, UP + 0.15), v(0.08, 0.16, UP + 0.15), 0.016, 0.016);
        }
        // A bell of brass on an iron arm, and the rod that a chain in the floor pulls it by. `Open` is how far it swings.
        Figure::Chime => {
            const UP: f32 = 1.95;
            m.put(PLATE.up(-0.2), block(0.07, 0.025, 0.12, 0.01), v(0., 0.02, UP)).limb(PLATE.up(0.3), v(0., 0.03, UP + 0.05), v(0., 0.24, UP + 0.05), 0.024, 0.02);
            m.limb(PLATE.up(0.8), v(0.09, 0.05, UP + 0.02), v(0.09, 0.05, 0.13), 0.02, 0.02).limb(PLATE.up(0.8), v(0.09, 0.05, UP + 0.02), v(0., 0.20, UP + 0.06), 0.02, 0.02).put(STEEL, Shape::Ring(0.035, 0.018), v(0.09, 0.06, 0.13));
            m.within(v(0., 0.20, UP + 0.03), roll(0.7 * (open * 14.).sine() * open), |m| {
                m.on(Zone::Heart).put(BRASS, Shape::Cone(0.10, 0.05, 0.075), v(0., 0., -0.10)).put(BRASS.up(0.6), Shape::Ring(0.10, 0.018), v(0., 0., -0.17));
                m.on(Zone::Held).limb(PLATE.up(-0.5), v(0., 0., -0.16), v(0., 0., -0.25), 0.022, 0.022).put(PLATE.up(-0.5), ball(0.042, 0.042, 0.042), v(0., 0., -0.26));
            });
        }
        other => unreachable!("no model for {other:?}"),
    }
}

#[cfg(test)]
mod worksite_tests {
    use crate::{Figure, Stuff, plan};

    #[test]
    fn the_old_cart_has_a_small_iron_fitting_that_bracing_keeps() {
        let n = |f| plan(f).slots.iter().filter(|s| s.stuff == Stuff::Iron).count();
        let spare = n(Figure::CartWorn);
        assert!((16..=23).contains(&spare), "the iron clip contains {spare} grains");
        assert_eq!(n(Figure::CartBraced), spare);
        assert!(n(Figure::Cart) > spare);
    }
}
