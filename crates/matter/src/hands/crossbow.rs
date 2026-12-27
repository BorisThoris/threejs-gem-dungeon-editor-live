//! Chassis, latched string and both hands share the same frame.
use crate::same::Same;
use crate::{Stuff, moves::Grip};
use super::*;

const OAK: Mat = mat(WOOD).up(-0.05).pat(grain);
const STEEL_LIMB: Mat = STEEL.up(-0.5).pat(nicked);
const CORD: Mat = mat(LINEN).of(Stuff::Cloth).up(-0.15);
const BOLT_LENGTH: f32 = 0.48;
const RAIL: V = v(-0.091, 0., -0.02);
const FOREGRIP: V = v(0.048, 0., 0.30);
const CATCH: f32 = 0.19;
const LATCH: f32 = 0.54;
const POCKETED: f32 = 0.68;
const SEATED: f32 = 0.87;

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

pub(super) fn hands_pull(act: Act, t: f32) -> f32 {
    match act {
        Act::Open => smooth(CATCH, LATCH, t),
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

const POUCH: V = v(0.25, -0.40, -0.40);
/// The fingers close on the round shaft just forward of the vanes.
const FINGERS: V = v(0., 0., 0.145);

fn left(V(x, y, z): V) -> V { v(x, -y, z) }

/// How much the support hand is hooked on the cord or holding the bolt.
pub fn crossbow_fingers(act: Act, t: f32) -> (f32, f32) {
    if act != Act::Open { return (0., 0.); }
    let trade = smooth(LATCH, POCKETED, t);
    (smooth(0., CATCH, t) * (1. - trade), trade * (1. - smooth(SEATED, 1., t)))
}

fn feed(t: f32) -> Grip {
    let up = smooth(POCKETED, SEATED, t);
    let at = POUCH.lerp(RAIL, up) + v(-0.27, 0., -0.08) * (4. * up * (1. - up));
    Grip { at, turn: yaw(0.32 * (1. - up)).then(pitch(-0.38 * (1. - up))) }
}

/// Contact frames in stock space, shared by the close hands and companions.
pub fn crossbow_grips(act: Act, t: f32) -> (Grip, Grip, Option<Grip>) {
    let trigger = Grip { at: v(0.085, 0., -0.10), turn: aim(v(-0.61, 0., 0.79), v(0.80, 0., 0.51)) };
    let brace = Grip { at: FOREGRIP, turn: yaw(1.86) };
    // The wrist stays below and outside the rail so the fingers can reach over it.
    let hook = yaw(2.00);
    let string = |pull| Grip { at: center(pull) - hook.go(left(STRING_HOOK)), turn: hook };
    let pocket = |bolt: Grip| {
        let turn = bolt.turn.then(yaw(1.90));
        Grip { at: bolt.at + bolt.turn.go(FINGERS) - turn.go(left(BOLT_PINCH)), turn }
    };
    let toward = |from: Grip, to: Grip, u| Grip { at: from.at.lerp(to.at, u), turn: from.turn.blend(to.turn, u) };
    let (support, bolt) = match act {
        Act::Carry => (brace, Some(Grip { at: RAIL, turn: R::ID })),
        Act::Open if t < LATCH => (toward(brace, string(hands_pull(act, t)), smooth(0., CATCH, t)), None),
        Act::Open if t < POCKETED => (toward(string(1.), pocket(feed(POCKETED)), smooth(LATCH, POCKETED, t)), None),
        Act::Open => {
            let bolt = feed(t);
            (toward(pocket(bolt), brace, smooth(SEATED, 1., t)), Some(bolt))
        }
        _ => (brace, None),
    };
    (trigger, support, bolt)
}

pub fn crossbow_frame(act: Act, t: f32) -> Grip {
    let (at, turn) = frame(act, t);
    Grip { at, turn }
}

/// The bolt rides the fingers into the rail and then holds still as the hand returns.
pub fn bolt_in_rail(act: Act, t: f32) -> Option<(V, R)> {
    let bolt = crossbow_grips(act, t).2?;
    let (body, axes) = frame(act, t);
    Some((place(Figure::ArmCrossbow) + body + axes.go(bolt.at), axes.then(bolt.turn)))
}

pub(super) fn held(m: &mut Model, act: Act, t: f32) {
    let (at, turn) = frame(act, t);
    let pull = hands_pull(act, t);
    m.on(Zone::Held).within(at, turn, |m| stock(m, pull));

    let (trigger, support, _) = crossbow_grips(act, t);
    let firing = at + turn.go(trigger.at);
    let grip = turn.then(trigger.turn);
    m.within(firing, grip, |m| fist(m, 1., 0.043, true));
    forearm(m, firing + grip.go(v(-0.105, 0.05, -0.028)), v(0.35, 0.63, -0.81));
    support_grip(m, at + turn.go(support.at), turn.then(support.turn), 0.038, v(0.78, -0.60, -0.88));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Part, pose};

    #[test]
    fn support_guides_the_bolt_until_it_slots_on_the_rail() {
        assert!(crossbow_grips(Act::Open, 0.679).2.is_none());
        for t in [0.68, 0.74, 0.82, 0.87] {
            let (_, hand, bolt) = crossbow_grips(Act::Open, t);
            let bolt = bolt.unwrap();
            assert!((hand.at + hand.turn.go(left(BOLT_PINCH)) - (bolt.at + bolt.turn.go(FINGERS))).len() < 0.0001);
        }
        let (_, hand, bolt) = crossbow_grips(Act::Open, 1.);
        assert!((bolt.unwrap().at - RAIL).len() < 0.0001);
        assert!((hand.at - FOREGRIP).len() < 0.0001);
        assert!((crossbow_grips(Act::Open, 0.679).1.at
            - crossbow_grips(Act::Open, 0.68).1.at).len() < 0.001);
    }

    #[test]
    fn the_crossbow_support_wrist_stays_below_the_rail_and_outside_the_fingers() {
        let f = Figure::ArmCrossbow;
        let [Some((_, cuff)), _] = super::super::limb_anchors(f) else { panic!("the crossbow has a support hand"); };
        let mut parts = vec![];
        for (act, t, pad) in [(Act::Idle, 0., V::default()), (Act::Open, 0.21, left(STRING_HOOK)),
            (Act::Open, 0.38, left(STRING_HOOK)), (Act::Open, 0.79, left(BOLT_PINCH)),
            (Act::Open, SEATED, left(BOLT_PINCH)), (Act::Carry, 0., V::default())]
        {
            pose(f, act, t, &mut parts);
            let stock = crossbow_frame(act, t);
            let (_, hand, _) = crossbow_grips(act, t);
            let wrist = parts[cuff].at - parts[cuff].turn.2 * 0.085;
            let grip = place(f) + stock.at + stock.turn.go(hand.at + hand.turn.go(pad));
            let V(below, inside, _) = stock.turn.back(wrist - grip);
            assert!(below > 0.015 && inside < -0.07, "{act:?} {t}: crossbow wrist is {below:.3} below and {inside:.3} inside");
        }
    }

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
