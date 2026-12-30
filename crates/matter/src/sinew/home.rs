//! The way home from a blow. Nobody asks along which line it goes, and so the joints go: from where they are when the edge is through, on and
//! down for as long as the weight in the hand runs on, and then back up into the guard. Between two ways of standing that an arm can have
//! it goes evenly from joint to joint, and so there is none on the way that it cannot have.

use super::bend::{Bent, Habit, shoulder};
use super::guards::{BROUGHT_UP, DRAWN_IN, Haft, Stance};
use super::measure::*;
use super::plan::hold;
use super::{Tool, mirror, mirrored, into};
use crate::same::Alike;
use crate::sdf::*;

/// How everything stands at one moment: the leading arm with what it holds in its hand, the trunk, where both hands are on the haft, and how
/// the other arm goes along. A left arm is behind the mirror here too.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Pose { pub bent: Bent, pub grasp: R, pub fist: V, pub trunk: f32, pub slide: f32, pub other: f32, pub held: Habit }
impl Pose {
    /// Standing like that, with the leading arm as near to `like` as its joints let it.
    fn of(tool: &Tool, left: bool, s: &Stance, like: Option<&Habit>, held: Habit) -> Pose {
        let ask = hold(left, tool, &s.haft, s.slide, s.trunk);
        let root = shoulder(ask.trunk, ask.fist);
        let mut bent = like.map_or_else(|| Habit::afresh(root, &ask).2, |h| h.mended(root, &ask));
        bent.hold_back(ask.trunk);
        Pose { bent, grasp: into(bent.put(root).hand, mirrored(left, s.haft.turn)), fist: ask.fist, trunk: s.trunk, slide: s.slide, other: s.other, held }
    }
    pub fn toward(&self, o: &Pose, k: f32) -> Pose {
        Pose { bent: self.bent.turned(self.bent.toward(&o.bent).map(|d| d * k)), grasp: self.grasp.blend(o.grasp, k), fist: self.fist.lerp(o.fist, k), trunk: lerp(self.trunk, o.trunk, k),
            slide: lerp(self.slide, o.slide, k), other: lerp(self.other, o.other, k), held: self.held.toward(&o.held, k) }
    }
}

/// A way home that has been begun.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Home { from: Pose, low: Pose, by: [Pose; 2], over: f32, /// In what share of its time it still goes down.
    sinks: f32, /// How much of the time was behind when it began.
    pub begins: f32 }
impl Home {
    /// `from`: how the arms stand, with their weapon at `haft` and its end having gone at `goes`. `like` is how the leading arm holds it. What was
    /// thrown back does not run on.
    pub fn new(tool: &Tool, stance: &Stance, left: bool, from: Pose, haft: &Haft, goes: V, like: &Habit, thrown: bool, begins: f32) -> Home {
        let heavy = if thrown { 0. } else { (tool.mass * tool.middle / HEFT).smaller(1.) };
        let by = goes * (RUNS_ON * heavy) - V(0., 0., SAGS * heavy);
        let (fist, end) = (haft.at + haft.turn.2 * from.slide, haft.at + haft.turn.go(tool.end));
        let slide = lerp(from.slide, stance.slide, GATHERS * heavy);
        let fist_low = fist + by * FOLLOWS;
        let way = (end + by - fist_low).norm();
        let turn = haft.turn;
        let long = aim(way, turn.0);
        // The head goes to one side, and the trunk after it.
        let trunk = from.trunk + (goes.1 / FLUNG).larger(-1.).smaller(1.) * GOES_ALONG * heavy;
        let low = Stance { haft: Haft { at: fist_low - long.2 * from.slide, turn: long }, trunk, slide, other: lerp(from.other, stance.other, GATHERS * heavy) };
        let low = if heavy > 0. { Pose::of(tool, left, &low, Some(like), from.held) } else { from };
        // A long haft whose head has to come over to the other side goes by way of two postures. Straight across, the
        // haft would come round behind the back.
        let over = if tool.other.is_some() { (-way.dot(stance.haft.turn.2.norm()) * OVER).larger(0.).smaller(1.) } else { 0. };
        let by = [DRAWN_IN, BROUGHT_UP].map(|g| {
            let mut s = g.stance();
            if left { (s.haft, s.trunk) = (Haft { at: mirror(true, s.haft.at), turn: mirrored(true, s.haft.turn) }, -s.trunk); }
            Pose::of(tool, left, &s, None, from.held)
        });
        Home { from, low, by, over, sinks: if heavy > 0. { SINKING } else { 0. }, begins }
    }
    /// How it stands when such a share of its time is behind it, with the guard it goes to as `rest`.
    pub fn at(&self, k: f32, rest: &Pose) -> Pose {
        let k = ((k - self.begins) / (1. - self.begins).larger(0.01)).larger(0.);
        let down = if self.sinks > 0. { (k / self.sinks).smaller(1.) } else { 1. };
        let start = self.from.toward(&self.low, smooth(0., 1., down));
        let up = eased((k - self.sinks) / (HOME_BY - self.sinks));
        if up <= 0. { return start; }
        let [a, b] = [(0, 0.33), (1, 0.67)].map(|(i, k)| start.toward(rest, k).toward(&self.by[i], self.over));
        let (a, b, c) = (start.toward(&a, up), a.toward(&b, up), b.toward(rest, up));
        a.toward(&b, up).toward(&b.toward(&c, up), up)
    }
}
/// Slowly off, then evenly, and gently in.
fn eased(k: f32) -> f32 {
    let k = k.larger(0.).smaller(1.);
    let bent = |k: f32| k * k / (2. * EASES);
    (if k < EASES { bent(k) } else if k > 1. - EASES { 1. - EASES - bent(1. - k) } else { k - EASES / 2. }) / (1. - EASES)
}
