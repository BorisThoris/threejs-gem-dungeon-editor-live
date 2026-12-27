//! The Courier’s four-bladed star, shown in the hand, in flight and on the belt.

use crate::palette::{BRASS, STEEL};
use crate::sdf::{Model, Shape, block, v, yaw};
use std::f32::consts::FRAC_PI_2;

pub(crate) fn build(m: &mut Model) {
    m.put(STEEL.up(-0.2), Shape::Ring(0.039, 0.018), v(0., 0., 0.));
    for n in 0..4 {
        let turn = yaw(n as f32 * FRAC_PI_2);
        m.within(v(0., 0., 0.), turn, |m| {
            m.turn(STEEL.up(0.04), block(0.062, 0.035, 0.015, 0.006), v(0.076, 0.011, 0.), yaw(0.48));
            m.turn(STEEL.up(0.18), block(0.041, 0.030, 0.011, 0.004), v(0.115, 0.019, 0.), yaw(0.68));
            m.put(BRASS, Shape::Cyl(0.009, 0.009, 0.003), v(0.046, 0.011, 0.013));
        });
    }
}
