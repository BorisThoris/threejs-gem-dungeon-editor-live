//! The weight of an arm and of what it holds, and what its muscles make of that in one step.

use super::bend::{Bent, Placed};
use super::measure::*;
use crate::same::Alike;
use crate::sdf::*;

/// What is held, as the hand has it: its weight, its middle from that of the fist, the way it is long, and how hard it is to turn
/// across that and about it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Load { pub mass: f32, pub middle: V, pub along: V, pub across: f32, pub about: f32 }

type Row = [f32; 7];
/// The arm as it stands: where its joints are, and how it resists being turned about each of them.
pub struct Chain { axes: [V; 7], at: [V; 7], bodies: [Lump; 4], heavy: [Row; 7], halves: [Row; 7] }
#[derive(Clone, Copy)]
struct Lump { mass: f32, middle: V, along: V, across: f32, about: f32, /// How many joints lie before it.
    joints: usize }
impl Lump {
    fn resists(&self, w: V) -> V { w * self.across + self.along * (self.along.dot(w) * (self.about - self.across)) }
}

impl Chain {
    pub fn of(p: &Placed, load: &Load) -> Chain {
        let axes = p.axes;
        let at = [p.shoulder, p.shoulder, p.shoulder, p.elbow, p.elbow, p.wrist, p.wrist];
        let lump = |s: &Segment, from: V, along: V, joints| Lump { mass: s.mass, middle: from + along * s.middle, along, across: s.across, about: s.about, joints };
        let bodies = [lump(&UPPER_ARM, p.shoulder, axes[2], 3), lump(&FOREARM, p.elbow, -axes[4], 5), lump(&HAND, p.wrist, p.hand.0, 7),
            Lump { mass: load.mass, middle: p.fist + p.hand.go(load.middle), along: p.hand.go(load.along), across: load.across, about: load.about, joints: 7 }];
        let mut heavy = [[0.; 7]; 7];
        for b in &bodies {
            for i in 0..b.joints {
                let (push, turn) = (axes[i].cross(b.middle - at[i]) * b.mass, b.resists(axes[i]));
                for k in 0..=i { heavy[i][k] += push.dot(axes[k].cross(b.middle - at[k])) + turn.dot(axes[k]); }
            }
        }
        for i in 0..7 { heavy[i][i] += 1e-3; for k in 0..i { heavy[k][i] = heavy[i][k]; } }
        // Its root, for solving with.
        let mut halves = [[0f32; 7]; 7];
        for i in 0..7 { for k in 0..=i {
            let mut sum = heavy[i][k];
            for j in 0..k { sum -= halves[i][j] * halves[k][j]; }
            halves[i][k] = if i == k { sum.larger(1e-7).sqrt() } else { sum / halves[k][k] };
        } }
        Chain { axes, at, bodies, heavy, halves }
    }
    /// How fast each joint is driven by such a pull on it.
    fn gives(&self, mut pull: Row) -> Row {
        for i in 0..7 { for k in 0..i { pull[i] -= self.halves[i][k] * pull[k]; } pull[i] /= self.halves[i][i]; }
        for i in (0..7).rev() { for k in i + 1..7 { pull[i] -= self.halves[k][i] * pull[k]; } pull[i] /= self.halves[i][i]; }
        pull
    }
    /// What it takes to go on as it goes, with the shoulder carried along at `carried` and everything falling.
    fn bears(&self, speed: &Row, carried: V) -> Row {
        let (mut w, mut dw, mut at, mut goes) = (V::default(), V::default(), self.at[0], carried + V(0., 0., GRAVITY));
        let (mut out, mut body) = ([0.; 7], 0);
        for i in 0..7 {
            // From one joint to the next along the body that has just been turned.
            let off = self.at[i] - at;
            goes = goes + dw.cross(off) + w.cross(w.cross(off));
            at = self.at[i];
            // The three of the shoulder turn with the bone, and change nothing by that.
            if i > 2 { dw = dw + w.cross(self.axes[i] * speed[i]); }
            w = w + self.axes[i] * speed[i];
            while body < 4 && self.bodies[body].joints == i + 1 {
                let b = &self.bodies[body];
                let off = b.middle - at;
                let force = (goes + dw.cross(off) + w.cross(w.cross(off))) * b.mass;
                let turn = b.resists(dw) + w.cross(b.resists(w));
                for k in 0..b.joints { out[k] += self.axes[k].cross(b.middle - self.at[k]).dot(force) + self.axes[k].dot(turn); }
                body += 1;
            }
        }
        out
    }
    /// How fast a place on the hand and what it holds goes.
    pub fn runs(&self, p: V, speed: &Row) -> V { (0..7).fold(V::default(), |sum, i| sum + self.axes[i].cross(p - self.at[i]) * speed[i]) }
    /// How far each joint is driven by a push of one newton second at `p`, and how fast that place goes along it then.
    fn driven(&self, p: V, way: V) -> (Row, f32) {
        let hit: Row = std::array::from_fn(|i| self.axes[i].cross(p - self.at[i]).dot(way));
        let gives = self.gives(hit);
        (gives, (0..7).fold(0., |sum, i| sum + hit[i] * gives[i]))
    }
    /// How light the arm and what it holds is at `p` for something that pushes along `way`: one through the mass it would feel there.
    pub fn light(&self, p: V, way: V) -> f32 { self.driven(p, way).1 }
    /// Makes that place go faster by `more` along `way`, and says how many newton seconds that took.
    pub fn sends(&self, p: V, way: V, more: f32, speed: &mut Row) -> f32 {
        let (gives, light) = self.driven(p, way);
        let push = more / light.larger(0.02);
        for i in 0..7 { speed[i] += gives[i] * push; }
        push
    }
    /// The shoulder went faster by so much, and nobody saw it coming: all that hangs on it stays behind by its weight.
    pub fn left_behind(&self, faster: V, speed: &mut Row) {
        let mut pull = [0.; 7];
        for b in &self.bodies { for (k, p) in pull.iter_mut().enumerate().take(b.joints) { *p -= self.axes[k].cross(b.middle - self.at[k]).dot(faster) * b.mass; } }
        let gives = self.gives(pull);
        for i in 0..7 { speed[i] += gives[i]; }
    }
    /// Joints that have come to their ends stop there, and hand on what they had to the rest of the arm: it is one chain with one weight.
    pub fn stops(&self, held: [bool; 7], speed: &mut Row) {
        for _ in 0..SHARED_OUT { for i in (0..7).filter(|&i| held[i]) {
            let gives = self.gives(std::array::from_fn(|k| if k == i { 1. } else { 0. }));
            let push = speed[i] / gives[i].larger(1e-6);
            for k in 0..7 { speed[k] -= gives[k] * push; }
        } }
        for i in 0..7 { if held[i] { speed[i] = 0.; } }
    }
    /// So many newton seconds come against it there.
    pub fn pushed(&self, p: V, push: V, speed: &mut Row) {
        let (gives, _) = self.driven(p, push);
        for i in 0..7 { speed[i] += gives[i]; }
    }
}

/// Takes away from the speeds what an elbow comes round the line from the shoulder to the hand faster than elbows do. The hand goes on as it
/// went: what the shoulder no longer turns, forearm and wrist no longer turn back.
fn brake(chain: &Chain, p: &Placed, speed: &mut Row) {
    let line = p.fist - p.shoulder;
    let n = line.norm();
    let to = p.elbow - p.shoulder;
    let off = to - n * to.dot(n);
    if off.len() < 0.05 { return; }
    let turns = (0..3).fold(V::default(), |sum, i| sum + chain.axes[i] * speed[i]);
    let goes = turns.cross(to) - chain.runs(p.fist, speed) * (to.dot(n) / line.len());
    let round = goes.dot(n.cross(off)) / off.dot(off);
    let over = round - round.larger(-ELBOW_SWINGS).smaller(ELBOW_SWINGS);
    if over == 0. { return; }
    let [a, b, c] = [chain.axes[4], chain.axes[5], chain.axes[6]];
    let whole = a.dot(b.cross(c));
    if whole.abs() < 0.3 { return; }
    for i in 0..3 { speed[i] -= chain.axes[i].dot(n) * over; }
    for (i, d) in [(4, b.cross(c)), (5, c.cross(a)), (6, a.cross(b))] { speed[i] += n.dot(d) / whole * over; }
}

/// What a joint can pull just now, one way and the other: less the faster it already goes that way, and more against what drives it back.
fn can((more, less): (f32, f32), speed: f32, fastest: f32) -> (f32, f32) {
    let of = |most: f32, v: f32| most * if v < 0. { 1. + (HOLDS - 1.) * (-v * 4.).smaller(1.) } else { ((1. - v) / (1. + v / HOLLOW)).larger(0.) };
    let v = speed / fastest;
    (of(more, v), of(less, -v))
}

/// One step of an arm that wants to be at `want`, which itself goes at `along`. `power` is the share of its strength it has and uses, and
/// `couple` what a second hand adds about the wrist. `placed` is where the arm is.
pub fn pull(arm: &mut Bent, speed: &mut Row, chain: &Chain, placed: Placed, want: &Bent, along: &Row, carried: V, power: f32, couple: f32, dt: f32) {
    let most: [(f32, f32); 7] = [SHOULDER[0], SHOULDER[1], SHOULDER[2], BICEPS, TURNS, WRIST[0], WRIST[1]];
    let off = arm.toward(want);
    let bears = chain.bears(speed, carried);
    let caps: [(f32, f32); 7] = std::array::from_fn(|i| {
        let (a, b) = most[i];
        // The other hand helps to turn the haft over, but not about its own length.
        let both = couple * chain.axes[i].cross(chain.bodies[3].along).len();
        can(((a * STRENGTH + both) * power, (b * STRENGTH + both) * power), speed[i], FASTEST[i])
    });
    // It goes for its place no faster than it can still stop there, so that a heavy head is never flung past it.
    let wish: Row = std::array::from_fn(|i| {
        let most = SPARES * caps[i].0.smaller(caps[i].1) / chain.heavy[i][i];
        let run = (off[i].abs() / SETTLES).smaller((2. * most * off[i].abs()).sqrt());
        let run = if off[i] < 0. { -run } else { run };
        ((run + along[i] - speed[i]) / QUICK).larger(-most / SPARES).smaller(most / SPARES)
    });
    // Where one joint has not the strength for its part, all of them do less, and the arm still goes where it wants to: only later. One that
    // cannot even bear what is there gives way alone.
    let heavy: Row = std::array::from_fn(|i| (0..7).fold(0., |sum, k| sum + chain.heavy[i][k] * wish[k]));
    let share = (0..7).fold(1f32, |least, i| {
        let left = if heavy[i] > 0. { caps[i].0 - bears[i] } else { -caps[i].1 - bears[i] };
        if heavy[i].abs() < 1e-4 { least } else { least.smaller((left / heavy[i]).larger(LEAST_OF_ALL)) }
    });
    let drive: Row = std::array::from_fn(|i| (bears[i] + heavy[i] * share).larger(-caps[i].1).smaller(caps[i].0) - bears[i]);
    let gains = chain.gives(drive);
    for i in 0..7 { speed[i] = ((speed[i] + gains[i] * dt) * (1. / (1. + FLESH * dt))).larger(-2. * FASTEST[i]).smaller(2. * FASTEST[i]); }
    brake(chain, &placed, speed);
    *arm = arm.turned(speed.map(|v| v * dt));
}
