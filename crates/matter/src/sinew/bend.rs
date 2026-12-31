//! An arm of bones: what its joints are at, where that puts the hand, and which of the many ways to hold a thing it takes.
//!
//! Everything here is a right arm. The left one is the same behind a mirror, which whoever asks puts up.

use super::measure::*;
use crate::same::{Alike, Same};
use crate::sdf::*;

/// The state of the joints. `upper` stands along the bone with its z and turns the elbow shut about its x. The others are angles:
/// `twist` with the palm up, `bend` to the back of the hand, `lean` to the thumb.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bent { pub upper: R, pub elbow: f32, pub twist: f32, pub bend: f32, pub lean: f32 }
/// Hanging down with the thumb ahead.
pub const HANGING: Bent = Bent { upper: R(V(0., -1., 0.), V(-1., 0., 0.), V(0., 0., -1.)), elbow: 0.3, twist: 0., bend: 0., lean: 0. };

/// Where that puts everything. The hand has its knuckles along x, its back along y and the thumb along z.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed { pub shoulder: V, pub elbow: V, pub wrist: V, pub fist: V, pub hand: R, /// About what each joint turns.
    pub axes: [V; 7] }

fn level(a: V, n: V) -> V { a - n * a.dot(n) }

impl Bent {
    pub fn put(&self, shoulder: V) -> Placed {
        let R(shut, back, bone) = self.upper;
        let ((s, c), (ts, tc)) = (self.elbow.sine_cosine(), self.twist.sine_cosine());
        let (fore, rise) = (bone * c - back * s, back * -c - bone * s);
        let thumb = rise * tc - shut * ts;
        let ((s, c), (ls, lc)) = (self.bend.sine_cosine(), self.lean.sine_cosine());
        let (off, side) = (thumb.cross(fore), fore);
        let (ahead, y) = (side * c + off * s, off * c - side * s);
        let hand = R(ahead * lc + thumb * ls, y, thumb * lc - ahead * ls);
        let elbow = shoulder + bone * UPPER;
        let wrist = elbow + fore * FORE;
        Placed { shoulder, elbow, wrist, fist: wrist + hand.0 * FIST, hand, axes: [shut, back, bone, shut, -fore, thumb, -y] }
    }

    /// The same from where the bones and the hand are.
    fn from(shoulder: V, elbow: V, wrist: V, pole: V, hand: R) -> Bent {
        let bone = (elbow - shoulder).norm();
        let fore = (wrist - elbow).norm();
        // The elbow points to the pole, so that it bends away from there.
        let rise = -level(pole, bone).norm();
        let shut = bone.cross(rise);
        let elbow = fore.dot(rise).arctangent2(fore.dot(bone));
        let (s, c) = elbow.sine_cosine();
        let up = rise * c - bone * s;
        let thumb = fore.cross(hand.1).norm();
        let ahead = hand.1.cross(thumb);
        Bent { upper: R(shut, -rise, bone), elbow, twist: (-thumb.dot(shut)).arctangent2(thumb.dot(up)),
            bend: ahead.dot(thumb.cross(fore)).arctangent2(ahead.dot(fore)), lean: hand.0.dot(thumb).arctangent2(hand.2.dot(thumb)) }
    }

    /// The upper arm turned about itself, outward, against one that was lifted there the shortest way. `trunk`: how far the side of this
    /// arm is turned back, since a shoulder knows only the trunk.
    pub fn roll(&self, trunk: f32) -> f32 {
        let from = yaw(trunk);
        let (back, bone) = (from.back(self.upper.1), from.back(self.upper.2));
        let (w, c) = (V(0., 0., -1.).cross(bone), -bone.2);
        let x = V(1., 0., 0.);
        let ahead = x + w.cross(x) + w.cross(w.cross(x)) * (1. / (1. + c).larger(0.05));
        let ahead = level(ahead, bone).norm();
        -(-back).dot(bone.cross(ahead)).arctangent2((-back).dot(ahead))
    }
    /// How far across or behind the body the upper arm goes, for as much as it is lifted.
    fn across(&self, trunk: f32) -> f32 {
        let b = yaw(trunk).back(self.upper.2);
        let lifted = if b.2 > 0. { 1. } else { b.0.hypotenuse(b.1) };
        (b.1).arctangent2(b.0) * smooth(0.42, 0.5, lifted)
    }

    /// What share of its way each joint has gone: the elbow, the forearm, the wrist in both directions as one, the upper arm about
    /// itself and that across the body. One is as far as it goes.
    pub fn strained(&self, trunk: f32) -> [f32; 5] {
        [part(self.elbow, (-ELBOW.1, ELBOW.1)), part(self.twist, TWIST), part(self.bend, BENDS).hypotenuse(part(self.lean, LEANS)),
            part(self.roll(trunk), ROLLS), part(self.across(trunk), CROSSES)]
    }

    /// No further than flesh lets it. Gives back which of the seven were held.
    pub fn hold_back(&mut self, trunk: f32) -> [bool; 7] {
        let mut held = [false; 7];
        let within = |x: &mut f32, (lo, hi): (f32, f32)| { let was = *x; *x = x.larger(lo).smaller(hi); *x != was };
        held[3] = within(&mut self.elbow, ELBOW);
        held[4] = within(&mut self.twist, TWIST);
        let far = part(self.bend, BENDS).hypotenuse(part(self.lean, LEANS));
        if far > 1. { self.bend *= 1. / far; self.lean *= 1. / far; held[5] = true; held[6] = true; }
        // A wrist bent both ways at once turns the hand a little about the forearm as well, and that is part of the twist.
        let more = self.bend * self.lean * 0.5;
        held[4] |= within(&mut self.twist, (TWIST.0 + more.larger(0.), TWIST.1 + more.smaller(0.)));
        let across = self.across(trunk);
        let over = across - across.larger(CROSSES.0).smaller(CROSSES.1);
        if over != 0. {
            let back = yaw(-over);
            self.upper = R(back.go(self.upper.0), back.go(self.upper.1), back.go(self.upper.2));
            (held[0], held[1]) = (true, true);
        }
        let roll = self.roll(trunk);
        let over = roll - roll.larger(ROLLS.0).smaller(ROLLS.1);
        if over != 0. {
            let R(shut, back, bone) = self.upper;
            let (s, c) = over.sine_cosine();
            self.upper = R(shut * c + back * s, back * c - shut * s, bone);
            held[2] = true;
        }
        held
    }

    /// What has to be turned about each joint to come from here to there.
    pub fn toward(&self, to: &Bent) -> [f32; 7] {
        let (a, b) = (self.upper, to.upper);
        let turn = (a.0.cross(b.0) + a.1.cross(b.1) + a.2.cross(b.2)) * 0.5;
        let sine = turn.len();
        let angle = sine.arctangent2((a.0.dot(b.0) + a.1.dot(b.1) + a.2.dot(b.2) - 1.) * 0.5);
        let turn = turn * if sine > 1e-4 { angle / sine } else { 1. };
        [turn.dot(a.0), turn.dot(a.1), turn.dot(a.2), to.elbow - self.elbow, to.twist - self.twist, to.bend - self.bend, to.lean - self.lean]
    }
    /// Turned so far about each joint.
    pub fn turned(&self, by: [f32; 7]) -> Bent {
        let R(x, y, z) = self.upper;
        let w = x * by[0] + y * by[1] + z * by[2];
        let angle = w.len();
        let (s, c) = angle.sine_cosine();
        let k = w * (1. / angle.larger(1e-9));
        let go = |a: V| a * c + k.cross(a) * s + k * (k.dot(a) * (1. - c));
        let z = go(z).norm();
        let x = level(go(x), z).norm();
        Bent { upper: R(x, z.cross(x), z), elbow: self.elbow + by[3], twist: self.twist + by[4], bend: self.bend + by[5], lean: self.lean + by[6] }
    }
}
fn part(x: f32, (lo, hi): (f32, f32)) -> f32 { if x < 0. { x / lo } else { x / hi } }

/// What is asked of a hand: where the middle of the fist is, along what it closes and where the knuckles look if it sits square on it,
/// and how far round it may sit from there.
#[derive(Clone, Copy, Debug)]
pub struct Hold { pub fist: V, pub haft: V, pub edge: V, pub round: f32, /// How far the trunk has this side turned back.
    pub trunk: f32 }

/// How an arm held something a moment ago: toward where its elbow was, and how far round the haft the hand sat.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Habit { pub pole: V, pub round: f32 }
impl Default for Habit { fn default() -> Self { Habit { pole: V(-0.3, 0.3, -1.), round: 0. } } }

/// One way to hold it, with the elbow toward `pole`. The haft goes as far aslant through the palm as spares the wrist.
fn held(shoulder: V, ask: &Hold, pole: V, round: f32) -> Bent {
    let haft = ask.haft.norm();
    let square = level(ask.edge, haft).norm();
    let (s, c) = round.sine_cosine();
    let square = square * c + haft.cross(square) * s;
    let mut hand = R(square, haft.cross(square), haft);
    let mut arm = (shoulder, shoulder);
    for last in [false, true] {
        let wrist = ask.fist - hand.0 * FIST;
        arm = joint(shoulder, wrist, (UPPER, FORE), pole);
        if last { break; }
        let fore = (arm.1 - arm.0).norm();
        let slant = fore.dot(haft).arctangent2(fore.dot(square)).larger(0.).smaller(SLANT);
        let (s, c) = slant.sine_cosine();
        // Nearly in line with the haft there is no telling which side is square to it, and the full slant is as good as any.
        hand = R(square * c + haft * s, hand.1, haft * c - square * s);
    }
    Bent::from(shoulder, arm.0, arm.1, pole, hand)
}

/// How uncomfortable that is. A joint at its very end counts as one.
fn strain(b: &Bent, trunk: f32) -> f32 {
    let mut all = b.strained(trunk);
    // The twist with what a bent wrist adds to it, as in `hold_back`.
    all[1] = all[1].larger(part(b.twist - b.bend * b.lean * 0.5, TWIST));
    all.iter().skip(1).fold(0., |sum, &x| {
        let (over, past) = ((x - EASY).larger(0.) / (1. - EASY), (x - 1.).larger(0.));
        sum + x * x * AWAY + over * over + past * WALL
    })
}

/// Where an elbow is of its own accord: between hanging and the plane in which the hand would go to the face.
fn at_ease(shoulder: V, fist: V) -> V {
    let n = (fist - shoulder).norm();
    let face = level(shoulder - V(0., 0., MOUTH), n).norm();
    let down = level(V(-0.2, 0., -1.), n).norm();
    level(face * TO_FACE + down * (1. - TO_FACE), n).norm()
}

impl Habit {
    fn swung(&self, n: V, by: f32) -> V {
        let p = level(self.pole, n).norm();
        let (s, c) = by.sine_cosine();
        p * c + n.cross(p) * s
    }
    fn costs(&self, shoulder: V, ask: &Hold, ease: V, n: V, swing: f32, round: f32) -> f32 { self.tried(shoulder, ask, ease, n, swing, round).0 }
    fn tried(&self, shoulder: V, ask: &Hold, ease: V, n: V, swing: f32, round: f32) -> (f32, Bent) {
        let pole = self.swung(n, swing);
        let round = self.round + round;
        let aside = round / ask.round.larger(0.01);
        let bent = held(shoulder, ask, pole, round);
        (strain(&bent, ask.trunk) + UNEASE * (1. - pole.dot(ease)) + aside * aside * AWAY + (aside.abs() - 1.).larger(0.) * WALL, bent)
    }
    /// The best way of all, for a hand that takes hold: what it costs, and the arm that does it. First the elbow finds its place, then the hand.
    pub fn afresh(shoulder: V, ask: &Hold) -> (f32, Habit, Bent) {
        let n = (ask.fist - shoulder).norm();
        let ease = at_ease(shoulder, ask.fist);
        let from = Habit { pole: ease, round: 0. };
        let mut best = (f32::MAX, from, (0., 0.), HANGING);
        const ROUND: [(f32, f32); 13] = [(0., 0.), (-20., 0.), (20., 0.), (-40., 0.), (40., 0.), (0., -0.5), (0., 0.5), (0., -1.), (0., 1.), (-15., 0.), (15., 0.), (0., -0.25), (0., 0.25)];
        for (i, (swing, round)) in ROUND.into_iter().enumerate() {
            let (swing, round) = (if i < 5 { 0. } else { best.2.0 } + degrees(swing), if i < 9 { 0. } else { best.2.1 } + round * ask.round);
            let (cost, bent) = from.tried(shoulder, ask, ease, n, swing, round);
            if cost < best.0 { best = (cost, Habit { pole: from.swung(n, swing), round }, (swing, round), bent); }
        }
        (best.0, best.1, best.3)
    }
    pub(super) fn toward(&self, o: &Habit, k: f32) -> Habit { Habit { pole: self.pole.norm().lerp(o.pole.norm(), k), round: lerp(self.round, o.round, k) } }
    /// On the way from here to there, as far as an elbow comes round the line along `n` in so many seconds.
    pub(super) fn within(&self, o: &Habit, n: V, dt: f32) -> Habit {
        let (a, b) = (level(self.pole, n).norm(), level(o.pole, n).norm());
        let far = a.cross(b).dot(n).arctangent2(a.dot(b));
        let by = far.larger(-ELBOW_SWINGS * dt).smaller(ELBOW_SWINGS * dt);
        Habit { pole: Habit { pole: a, round: 0. }.swung(n, by), round: self.round + (o.round - self.round).larger(-ROUNDS * dt).smaller(ROUNDS * dt) }
    }
    /// The arm that holds it so.
    pub fn hold(&self, shoulder: V, ask: &Hold) -> Bent { held(shoulder, ask, self.pole, self.round) }
    /// The same arm, unless a joint would be past its end in it: then as near as may be, where none is.
    pub(super) fn mended(&self, shoulder: V, ask: &Hold) -> Bent { self.mend(shoulder, ask).1 }
    pub(super) fn mend(&self, shoulder: V, ask: &Hold) -> (Habit, Bent) {
        let (mut habit, mut bent) = (*self, self.hold(shoulder, ask));
        for _ in 0..MENDED {
            if bent.strained(ask.trunk).iter().all(|&x| x <= 1.) { break; }
            bent = habit.settle(shoulder, ask, MENDS);
        }
        (habit, bent)
    }
    pub(super) fn cost(&self, shoulder: V, ask: &Hold) -> (f32, Bent) {
        let n = (ask.fist - shoulder).norm();
        self.tried(shoulder, ask, at_ease(shoulder, ask.fist), n, 0., 0.)
    }
    pub(super) fn nudged(&self, shoulder: V, ask: &Hold, swing: f32, round: f32) -> Habit { Habit { pole: self.swung((ask.fist - shoulder).norm(), swing), round: self.round + round } }
    /// A little better than a moment ago, and never by a leap: the elbow and the hand come round only so fast.
    pub fn settle(&mut self, shoulder: V, ask: &Hold, dt: f32) -> Bent {
        const TRY: f32 = degrees(3.);
        let n = (ask.fist - shoulder).norm();
        let ease = at_ease(shoulder, ask.fist);
        let next = |cost: &dyn Fn(f32) -> f32, most: f32| {
            let (less, here, more) = (cost(-TRY), cost(0.), cost(TRY));
            let hollow = less + more - 2. * here;
            let by = if hollow > 1e-5 { TRY * 0.5 * (less - more) / hollow } else if less < more { -most } else if more < less { most } else { 0. };
            by.larger(-most).smaller(most)
        };
        let swing = next(&|a| self.costs(shoulder, ask, ease, n, a, 0.), SWINGS * dt);
        let round = next(&|a| self.costs(shoulder, ask, ease, n, swing, a), ROUNDS * dt);
        *self = Habit { pole: self.swung(n, swing), round: self.round + round };
        self.hold(shoulder, ask)
    }
}

/// Which way the elbow points as seen along the line from the shoulder to the hand: how much of it down, and how much to the side. None
/// where that line is so steep that there is no down.
pub(super) fn off_line(shoulder: V, pole: V, fist: V) -> Option<(f32, f32)> {
    let n = (fist - shoulder).norm();
    let (off, down) = (level(pole, n), level(V(0., 0., -1.), n));
    if off.len() < 0.05 || down.len() < 0.1 { return None; }
    let (off, down) = (off.norm(), down.norm());
    Some((down.dot(off), down.cross(off).dot(n)))
}

/// Where the shoulder is. It goes round with the trunk, rises with a lifted arm and comes a little forward with an outstretched one, as
/// far as a clavicle turns about the breastbone and no further.
pub fn shoulder(trunk: f32, fist: V) -> V {
    let turn = yaw(trunk);
    let middle = V(SPINE.0, 0., SPINE.1);
    let to = fist - middle - turn.go(V(0., ASIDE, 0.));
    let far = to.len();
    let up = SHRUG * smooth(SHRUGS.0, SHRUGS.1, to.2 / far.larger(0.01));
    let fore = REACHES * smooth(FORWARD.0, FORWARD.1, far / (UPPER + FORE + FIST));
    let ((us, uc), (fs, fc)) = (up.sine_cosine(), fore.sine_cosine());
    middle + turn.go(V(fs * uc, fc * uc, us) * CLAVICLE + V(0., ASIDE - CLAVICLE, 0.))
}
