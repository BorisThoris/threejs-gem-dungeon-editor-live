//! Chassis, latched string and both hands share the same frame.
use crate::same::Same;
use crate::Stuff;
use super::*;

const OAK: Mat = mat(WOOD).up(-0.05).pat(grain);
const STEEL_LIMB: Mat = STEEL.up(-0.5).pat(nicked);
const CORD: Mat = mat(LINEN).of(Stuff::Cloth).up(-0.15);
const BOLT_LENGTH: f32 = 0.48;
const RAIL: V = v(-0.091, 0., -0.02);
const FOREGRIP: V = v(0.048, 0., 0.30);

pub fn shaft_length(figure: Figure) -> f32 {
    if figure == Figure::CrossbowBolt { BOLT_LENGTH } else { super::SHAFT }
}

pub(crate) fn bolt(m: &mut Model) {
    m.limb(OAK.thin(), v(0., 0., 0.01), v(0., 0., 0.426), 0.013, 0.014);
    for a in [0., TAU / 3., 2. * TAU / 3.] {
        m.turn(CORD.thin(), block(0.020, 0.005, 0.042, 0.004),
            v(0.022 * a.cosine(), 0.022 * a.sine(), 0.055), yaw(a).then(pitch(-0.18)));
    }
    m.put(STEEL, Shape::Crystal(0.026, 0.091, 0.030, 4.), v(0., 0., BOLT_LENGTH - 0.050));
}

fn center(pull: f32) -> V { RAIL + v(0., 0., 0.57 * (1. - pull)) }
fn wing(pull: f32, side: f32) -> [V; 4] {
    [v(0., 0.06 * side, 0.67), v(0., 0.25 * side, 0.65),
        v(-0.013, (0.42 - 0.027 * pull) * side, 0.60 - 0.07 * pull),
        v(-0.024, (0.49 - 0.053 * pull) * side, 0.59 - 0.104 * pull)]
}
pub(super) fn stock(m: &mut Model, pull: f32) {
    m.put(OAK, block(0.061, 0.045, 0.38, 0.019), v(0.008, 0., 0.34));
    m.put(OAK.up(-0.2), block(0.072, 0.052, 0.20, 0.030), v(0.050, 0., -0.19));
    m.put(GRIP, block(0.083, 0.056, 0.017, 0.011), v(0.048, 0., -0.38));
    m.limb(GRIP, v(0.020, 0., -0.046), v(0.158, 0., -0.162), 0.046, 0.035);
    m.put(GRIP.up(0.2), block(0.042, 0.055, 0.090, 0.016), FOREGRIP);
    m.put(PLATE, block(0.067, 0.084, 0.074, 0.011), v(0., 0., 0.65));
    for side in [-1., 1.] {
        m.put(PLATE, block(0.015, 0.009, 0.31, 0.006), v(-0.056, 0.030 * side, 0.30));
        for z in [0.09, 0.56, 0.68] {
            m.put(BRASS.up(-0.25), orb(0.016), v(0., 0.046 * side, z));
        }
        let [a, b, c, d] = wing(pull, side);
        m.limb(STEEL_LIMB, a, b, 0.030, 0.026);
        m.limb(STEEL_LIMB, b, c, 0.026, 0.020);
        m.limb(STEEL_LIMB, c, d, 0.020, 0.013);
        m.put(BRASS.up(0.3), orb(0.021), d);
        m.limb(CORD.thin(), d, center(pull), 0.012, 0.012);
    }
    m.put(BRASS, block(0.023, 0.020, 0.024, 0.006), v(-0.072, 0., 0.66));
}

fn hands_pull(act: Act, t: f32) -> f32 {
    match act {
        Act::Open => smooth(0.19, 0.54, t),
        Act::Carry => 1.,
        Act::Attack => 1. - smooth(0., 0.22, t),
        _ => 0.,
    }
}

pub(super) fn frame(act: Act, t: f32) -> (V, R) {
    let low = if act == Act::Open { smooth(0., 0.18, t) * (1. - smooth(0.80, 1., t)) } else { 0. };
    let kick = if act == Act::Attack { (1. - smooth(0., 0.76, t)) * (0.78 + 0.22 * smooth(0., 0.14, t)) } else { 0. };
    (v(0.98 - 0.04 * low - 0.11 * kick, 0.14 + 0.11 * low, -0.12 - 0.06 * low + 0.02 * kick),
        aim(v(1., -0.10 - 0.14 * low, 0.08 + 0.13 * low + 0.15 * kick), v(0., 0.13 * low, -1.)))
}

fn feed(t: f32) -> V {
    RAIL + v(-0.02, -0.33, -0.26) * (1. - smooth(0.68, 0.87, t))
}

/// The bolt rides the fingers into the rail, and after the latch closes it is part of the weapon.
pub fn bolt_in_rail(act: Act, t: f32) -> Option<(V, R)> {
    let at = match act {
        Act::Carry => RAIL,
        Act::Open if t >= 0.68 => feed(t),
        _ => return None,
    };
    let (body, axes) = frame(act, t);
    Some((place(Figure::ArmCrossbow) + body + axes.go(at), axes))
}

pub(super) fn held(m: &mut Model, act: Act, t: f32) {
    let (at, turn) = frame(act, t);
    let pull = hands_pull(act, t);
    m.on(Zone::Held).within(at, turn, |m| stock(m, pull));

    let firing = at + turn.go(v(0.085, 0., -0.10));
    let grip = aim(turn.go(v(-0.61, 0., 0.79)), turn.go(v(0.80, 0., 0.51)));
    m.within(firing, grip, |m| fist(m, 1., 0.043, true));
    forearm(m, firing + grip.go(v(-0.105, 0.05, -0.028)), v(0.35, 0.63, -0.81));

    let brace = if act == Act::Open {
        let pocket = RAIL + v(-0.02, -0.33, -0.26);
        if t < 0.54 {
            FOREGRIP.lerp(center(pull) + v(-0.014, -0.09, -0.009), smooth(0., 0.19, t))
        } else if t < 0.68 {
            (center(1.) + v(-0.014, -0.09, -0.009)).lerp(pocket + v(0.037, -0.08, 0.06), smooth(0.54, 0.68, t))
        } else {
            (feed(t) + v(0.037, -0.08, 0.06)).lerp(FOREGRIP, smooth(0.87, 1., t))
        }
    } else { FOREGRIP };
    support_grip(m, at + turn.go(brace), turn.then(yaw(-0.70)), 0.038, v(0.78, -0.60, -0.88));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Part, pose};

    #[test]
    fn bolt_seats_on_the_rail_without_a_pose_jump() {
        let f = Figure::ArmCrossbow;
        let mut a: Vec<Part> = vec![];
        let mut b: Vec<Part> = vec![];
        pose(f, Act::Open, 1., &mut a);
        pose(f, Act::Carry, 0., &mut b);
        assert!(super::super::limb_anchors(f).into_iter().all(|anchor| anchor.is_some()));
        assert_eq!(a.len(), b.len());
        assert!(a.into_iter().zip(b).all(|(a, b)| (a.at - b.at).len() < 0.0001));
        let (last, _) = bolt_in_rail(Act::Open, 1.).unwrap();
        let (ready, _) = bolt_in_rail(Act::Carry, 0.).unwrap();
        assert!((last - ready).len() < 0.0001);
        assert!(bolt_in_rail(Act::Attack, 0.).is_none());
    }
}
