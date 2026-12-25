//! What an alcove is shut with, the pan that lifts it, and the chain between them. As in `props`: x is right, y towards the
//! viewer, z up. The opening is one unit wide and `doors::DOOR_H` high. All of them are open enough, and most so near the floor,
//! that a chest behind them can be told from across a room.

use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Stuff};
use std::f32::consts::FRAC_PI_2;

/// Half the way across, and how high they go.
const WIDE: f32 = 0.48;
const HIGH: f32 = 2.54;
/// Splits and rings along the grain of a stake.
fn split(p: V) -> f32 { let h = hash2((p.0 * 24.).floor() as i32, (p.2 * 2.5).floor() as i32, 13); if h > 0.8 { -1. } else { h * 0.8 - 0.3 } }
fn frost(p: V) -> f32 { let h = hash2((p.0 * 11.).floor() as i32, (p.2 * 6.).floor() as i32, 17); if h > 0.84 { 1.3 } else if h < 0.14 { -0.9 } else { 0. } }

pub fn build(m: &mut Model, f: Figure, act: Act, t: f32) {
    match f {
        // Round bars through three flat ones, riveted, and pointed at the foot.
        Figure::CageIron => {
            for z in [0.92, 1.60, 2.28] { m.put(PLATE.up(0.3), block(WIDE, 0.035, 0.05, 0.01), v(0., 0., z)); }
            for i in 0..4 {
                let x = -0.39 + 0.26 * i as f32;
                m.limb(STEEL.up(-1.), v(x, 0., 0.14), v(x, 0., HIGH), 0.036, 0.036).join_limb(0., STEEL.up(-0.3), v(x, 0., 0.16), v(x, 0., 0.02), 0.05, 0.012);
                for z in [0.92, 1.60, 2.28] { m.put(PLATE.up(1.), ball(0.035, 0.03, 0.035), v(x, 0.045, z)); }
            }
        }
        // Split stakes, and two rails to keep them up.
        Figure::CageWood => {
            for z in [0.95, 2.0] { m.put(mt(WOOD, -0.5).pat(split), block(WIDE, 0.04, 0.075, 0.015), v(0., 0.05, z)); }
            for i in 0..3 {
                let (x, k) = (-0.36 + 0.36 * i as f32, hash(i as u32 + 5));
                m.put(mt(WOOD, 0.2 + 0.5 * k).pat(split), block(0.07, 0.055, HIGH / 2. - 0.02, 0.02), v(x, 0., HIGH / 2.));
            }
        }
        // What dripped from the lintel until it met what stood on the sill.
        Figure::CageIce => {
            let ice = mt(BLUE, 1.).spec(3.).pat(frost).of(Stuff::Ice);
            m.put(ice.up(0.5), block(WIDE, 0.10, 0.09, 0.05), v(0., 0., HIGH - 0.09)).put(ice, block(WIDE, 0.12, 0.05, 0.03), v(0., 0., 0.05));
            for i in 0..4 {
                let (x, k) = (-0.39 + 0.26 * i as f32, hash(i as u32 + 31));
                let waist = 0.9 + 0.7 * k;
                m.limb(ice.up(0.4 * k), v(x, 0., HIGH - 0.1), v(x, 0., waist), 0.085, 0.045).join_limb(0.03, ice.up(0.4 * k), v(x, 0., waist), v(x, 0., 0.06), 0.045, 0.06);
            }
            for (x, z) in [(-0.26, 1.5), (0., 1.25), (0.26, 1.6)] { m.put(ice.up(0.8), block(0.13, 0.03, 0.05, 0.02), v(x, 0., z)); }
        }
        // A plate in a frame, notched. `Open` is how far down it is.
        Figure::Pan => {
            let down = if act == Act::Open { smooth(0., 1., t) } else { 0. };
            for k in [-1., 1.] { m.put(PLATE.up(-0.6), block(0.47, 0.03, 0.016, 0.), v(0., 0.44 * k, 0.016)).put(PLATE.up(-0.6), block(0.03, 0.41, 0.016, 0.), v(0.44 * k, 0., 0.016)); }
            m.put(PLATE.up(0.6), block(0.39, 0.39, 0.03, 0.01), v(0., 0., 0.10 - 0.09 * down));
            // Scales, for whoever wonders what it is.
            m.put(BRASS.up(-0.5), Shape::Ring(0.22, 0.02), v(0., 0., 0.13 - 0.09 * down)).put(BRASS.up(-0.5), block(0.26, 0.022, 0.012, 0.), v(0., 0., 0.135 - 0.09 * down));
        }
        // The chain that comes over the floor goes to the side of the opening, up there, and over a wheel under the lintel to the bars.
        _ => {
            let side = 0.43;
            m.put(PLATE.up(-1.6), block(side / 2. + 0.055, 0.055, 0.008, 0.), v(side / 2., 0.44, 0.008));
            for i in 0..3 { m.put(STEEL.up(0.2), if i % 2 == 0 { block(0.07, 0.035, 0.012, 0.01) } else { block(0.07, 0.014, 0.024, 0.01) }, v(0.06 + 0.15 * i as f32, 0.44, 0.024)); }
            for i in 0..15 { let z = 0.09 + 0.1667 * i as f32; m.put(STEEL.up(0.2), if i % 2 == 0 { block(0.035, 0.012, 0.075, 0.01) } else { block(0.014, 0.024, 0.075, 0.01) }, v(side - 0.02, 0.42, z)); }
            m.turn(PLATE.up(0.6), Shape::Ring(0.09, 0.028), v(side - 0.02, 0.33, 2.46), pitch(FRAC_PI_2)).limb(BRASS.up(-0.4), v(side - 0.08, 0.33, 2.46), v(side + 0.05, 0.33, 2.46), 0.022, 0.022);
            m.limb(STEEL.up(0.2), v(side - 0.02, 0.33, 2.55), v(side - 0.02, 0.06, 2.55), 0.018, 0.018);
        }
    }
}
