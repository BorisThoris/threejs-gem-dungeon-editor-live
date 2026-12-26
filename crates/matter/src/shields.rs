//! What is held in front: boards with iron round them and over the hand. It is one thing whoever has it, so what is chopped out
//! of it in one hand is missing in the next.

use crate::same::Same;
use crate::foes::{DULL, RIM};
use crate::palette::*;
use crate::sdf::*;
use crate::{Act, V, smooth};
use std::f32::consts::FRAC_PI_2;

/// How wide it is from the middle to the rim, and how high its middle is when it stands on its edge.
pub const RADIUS: f32 = 0.44;
pub const MIDDLE: f32 = 0.5;

/// Planks side by side, the joints between them open, each a little lighter or darker than the next.
fn planks(p: V) -> f32 { let y = p.1 / RADIUS * 2.5; if (y - y.floor()) < 0.13 { -1.5 } else { hash2(y.floor() as i32, 3, 14) * 1.2 - 0.6 + 0.35 * (p.0 / RADIUS * 9. + (y * 5.).sine()).sine() } }
fn planks_near(p: V) -> f32 { planks(p * (1. / NEAR)) }
/// How much bigger it is drawn when it is the player's own.
pub const NEAR: f32 = 1.3;
/// Depth of the close grip behind the boards. The world grip is scaled back with the shield.
pub const GRIP_DEPTH: f32 = 0.115;
pub const GRIP_HALF: f32 = 0.15;

/// In its own frame: the way it faces is z, up is x. `k`: how big.
pub(crate) fn boards(m: &mut Model, k: f32) {
    let r = RADIUS * k;
    m.put(mat(WOOD).up(0.5).pat(if k == 1. { planks } else { planks_near }), Shape::Cyl(r, 0.024 * k, 0.004), v(0., 0., 0.));
    m.put(RIM.up(-0.5), Shape::Ring(r, if k == 1. { 0.048 } else { 0.032 * k }), v(0., 0., 0.));
    // The boss, and the bar behind it that the hand closes on.
    m.put(DULL.up(0.5), ball(0.115 * k, 0.115 * k, 0.085 * k), v(0., 0., 0.022 * k)).join(0., RIM, Shape::Ring(0.118 * k, 0.018 * k), v(0., 0., 0.026 * k));
    // Two bands across the boards, riveted.
    for s in [-1., 1.] {
        m.put(DULL, block(0.028 * k, 0.36 * k, 0.008 * k, 0.), v(0.21 * s * k, 0., 0.026 * k));
        for y in [-0.27, 0., 0.27] { m.put(RIM.up(0.6), orb(0.022 * k), v(0.21 * s * k, y * k, 0.034 * k)); }
    }
}

/// Standing on its edge; or, `Dead`, let go of at the height of a hand and down on its back.
pub fn build(m: &mut Model, act: Act, t: f32) {
    let u = if act == Act::Dead { smooth(0., 1., t) } else { 0. };
    let from = if act == Act::Dead { 1.0 } else { MIDDLE };
    let lie = u * FRAC_PI_2 * 0.985;
    m.within(v(-0.18 * u, 0., from + (0.055 - from) * u * u), aim(v(lie.cosine(), 0., lie.sine()), v(-lie.sine(), 0., lie.cosine())), |m| boards(m, 1.));
}

/// Where the player's own is held, up: its middle in the eye's space before `hands::place`, and which ways it faces and is up.
const HELD: (V, V, V) = (v(1.42, -0.42, -0.30), v(0.98, 0.16, 0.06), v(-0.05, 0.08, 1.));
/// The same, on its way up or thrust out.
pub(crate) fn raised(up: f32, out: f32) -> (V, crate::R) {
    let (at, n, top) = HELD;
    (at + v(-0.20, -0.35, -0.95) * (1. - up) + v(0.34, 0.22, 0.10) * out, aim(n + v(0., -0.5, 0.) * (1. - up) + v(0., 0.1, 0.) * out, top))
}
/// Where a point of the player's own, held up and at rest, is on the shield that stands on its edge.
pub fn on_the_floor(p: V) -> V {
    let (at, g) = raised(1., 0.);
    let own = g.back(p - at - crate::hands::place(crate::Figure::ArmShield)) * (1. / NEAR);
    aim(v(1., 0., 0.), v(0., 0., 1.)).go(own) + v(0., 0., MIDDLE)
}
