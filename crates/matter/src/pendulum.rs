//! A blade on a beam, that swings under a roof. As in `props`: x is right, y towards the viewer, z up. It is built from the floor up, though
//! nothing of it comes down to that, for no figure has a grain below its own ground.

use crate::palette::*;
use crate::sdf::*;
use crate::{Act, Figure, Zone};

/// From the pin to the edge, how high over the floor the pin is, and how far to one side it can be drawn up, in radians.
pub const LONG: f32 = 2.25;
pub const PIVOT: f32 = 2.65;
pub const MOST: f32 = 1.2;

/// `Open` is where it is on its way from one side to the other: in the middle it hangs still.
pub fn build(m: &mut Model, _: Figure, act: Act, t: f32) {
    let a = if act == Act::Open { (t.clamp(0., 1.) * 2. - 1.) * MOST } else { 0. };
    // What it hangs by goes up into the roof.
    for x in [-0.075, 0.075] { m.put(PLATE.up(-0.2), block(0.014, 0.05, 0.52, 0.01), v(x, 0., PIVOT + 0.44)); }
    m.limb(BRASS.up(-0.4), v(-0.11, 0., PIVOT), v(0.11, 0., PIVOT), 0.03, 0.03);
    m.within(v(0., 0., PIVOT), roll(-a), |m| {
        m.limb(mt(WOOD, -0.3), v(0., 0., 0.08), v(0., 0., -LONG + 0.32), 0.038, 0.045);
        m.on(Zone::Heart).put(PLATE.up(-0.6), block(0.07, 0.06, 0.09, 0.02), v(0., 0., -LONG + 0.36));
        // Broad, and ground along its lower edge.
        m.on(Zone::Held).turn(STEEL, Shape::Cyl(0.30, 0.022, 0.005), v(0., 0., -LONG + 0.30), pitch(std::f32::consts::FRAC_PI_2));
    });
}
