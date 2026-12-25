//! What shoots. Barrel along z, underside towards x; the grip leans back from the origin.

use crate::same::Same;
use crate::foes::SHADE;
use crate::palette::*;
use crate::sdf::*;
use std::f32::consts::FRAC_PI_2;

const STOCK: Mat = mat(WOOD).up(0.1).spec(0.7).pat(grain);
/// Fine straight grain, for things seen close.
pub fn grain(p: V) -> f32 { let g = hash2(((p.0 + 0.012 * (p.2 * 14.).sine()) * 90.).floor() as i32, (p.2 * 7. + p.1 * 9.).floor() as i32, 8); if g > 0.78 { -0.7 } else if g < 0.10 { 0.4 } else { 0. } }
/// `k` scales the lot.
pub fn pistol(m: &mut Model, k: f32) {
    let q = |x: f32, y: f32, z: f32| v(x, y, z) * k;
    m.limb(STOCK, q(0.17, 0., -0.12), q(0.02, 0., 0.02), 0.046 * k, 0.050 * k).join_limb(0.03 * k, STOCK, q(0.02, 0., 0.02), q(0.012, 0., 0.42), 0.050 * k, 0.038 * k);
    m.put(BRASS.up(-0.3), ball(0.060 * k, 0.056 * k, 0.046 * k), q(0.205, 0., -0.145));
    let barrel = STEEL.up(-0.7);
    m.limb(barrel, q(-0.045, 0., 0.03), q(-0.045, 0., 0.66), 0.044 * k, 0.034 * k).join(0., barrel.up(0.6), Shape::Ring(0.036 * k, 0.012 * k), q(-0.045, 0., 0.65)).join(0., barrel.up(0.5), Shape::Ring(0.043 * k, 0.010 * k), q(-0.045, 0., 0.14)).cut(SHADE, Shape::Cyl(0.024 * k, 0.05 * k, 0.), q(-0.045, 0., 0.69));
    m.put(BRASS, orb(0.014 * k), q(-0.088, 0., 0.60));
    for z in [0.24, 0.46] { m.put(BRASS.up(-0.4), Shape::Cyl(0.052 * k, 0.018 * k, 0.006 * k), q(-0.018, 0., z)); }
    m.limb(mat(WOOD).up(0.9), q(0.045, 0., 0.10), q(0.036, 0., 0.60), 0.012 * k, 0.014 * k);
    // The lock, on the side the player sees: plate, pan, frizzen, cock with its flint.
    for y in [-1., 1.] { m.put(STEEL.up(-0.2), block(0.028 * k, 0.010 * k, 0.095 * k, 0.008 * k), q(-0.002, 0.050 * y, 0.075)); }
    m.limb(BRASS, q(-0.030, -0.062, 0.12), q(-0.030, -0.030, 0.12), 0.022 * k, 0.022 * k).limb(STEEL.up(-0.4), q(-0.040, -0.058, 0.155), q(-0.105, -0.052, 0.135), 0.015 * k, 0.012 * k);
    m.limb(PLATE.up(0.9), q(0., -0.062, 0.035), q(-0.080, -0.060, 0.005), 0.018 * k, 0.018 * k).join_limb(0.01 * k, PLATE.up(0.9), q(-0.080, -0.060, 0.005), q(-0.105, -0.058, 0.055), 0.018 * k, 0.014 * k).join_limb(0., mat(BONE).up(-0.3), q(-0.105, -0.058, 0.055), q(-0.098, -0.058, 0.085), 0.013 * k, 0.010 * k);
    m.turn(BRASS.up(-0.2), Shape::Ring(0.050 * k, 0.009 * k), q(0.090, 0., 0.075), roll(FRAC_PI_2)).limb(STEEL, q(0.06, 0., 0.06), q(0.105, 0., 0.075), 0.010 * k, 0.008 * k);
}
pub fn blunderbuss(m: &mut Model, k: f32) {
    let q = |x: f32, y: f32, z: f32| v(x, y, z) * k;
    m.limb(STOCK, q(0.10, 0., -0.17), q(0.01, 0., 0.02), 0.050 * k, 0.060 * k).join_limb(0.03 * k, STOCK, q(0.01, 0., 0.02), q(0.02, 0., 0.44), 0.062 * k, 0.050 * k).join_limb(0.05 * k, STOCK, q(0.10, 0., -0.17), q(0.17, 0., -0.50), 0.052 * k, 0.090 * k);
    m.put(BRASS.up(-0.6), block(0.10 * k, 0.050 * k, 0.020 * k, 0.012 * k), q(0.18, 0., -0.57));
    let brass = BRASS.up(-1.3);
    m.limb(STEEL.up(-1.2), q(-0.055, 0., 0.02), q(-0.055, 0., 0.46), 0.060 * k, 0.054 * k)
        .join(0.03 * k, brass, Shape::Cone(0.056 * k, 0.130 * k, 0.095 * k), q(-0.055, 0., 0.55)).join(0.01 * k, brass.up(0.6), Shape::Ring(0.128 * k, 0.018 * k), q(-0.055, 0., 0.645)).cut(SHADE, Shape::Cone(0.03 * k, 0.115 * k, 0.09 * k), q(-0.055, 0., 0.60));
    for z in [0.12, 0.30, 0.43] { m.put(PLATE.up(0.5), Shape::Cyl(0.068 * k, 0.017 * k, 0.006 * k), q(-0.045, 0., z)); }
    for y in [-1., 1.] { m.put(STEEL.up(-0.2), block(0.034 * k, 0.010 * k, 0.110 * k, 0.008 * k), q(-0.002, 0.064 * y, 0.07)); }
    m.limb(BRASS, q(-0.040, -0.080, 0.12), q(-0.040, -0.040, 0.12), 0.026 * k, 0.026 * k).limb(STEEL.up(-0.4), q(-0.050, -0.074, 0.160), q(-0.130, -0.068, 0.135), 0.018 * k, 0.014 * k);
    m.limb(PLATE.up(0.9), q(0., -0.078, 0.030), q(-0.095, -0.076, -0.005), 0.022 * k, 0.022 * k).join_limb(0.01 * k, PLATE.up(0.9), q(-0.095, -0.076, -0.005), q(-0.125, -0.074, 0.050), 0.022 * k, 0.016 * k).join_limb(0., mat(BONE).up(-0.3), q(-0.125, -0.074, 0.050), q(-0.118, -0.074, 0.088), 0.016 * k, 0.012 * k);
    m.turn(BRASS.up(-0.2), Shape::Ring(0.055 * k, 0.010 * k), q(0.105, 0., 0.070), roll(FRAC_PI_2)).limb(STEEL, q(0.07, 0., 0.055), q(0.12, 0., 0.07), 0.011 * k, 0.009 * k);
}
