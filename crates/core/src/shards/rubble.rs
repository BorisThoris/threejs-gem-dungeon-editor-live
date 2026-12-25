//! What lies there after a fall, for whoever looks at it: where a piece is between one step and the next, and the ground it
//! keeps the light from. No rule goes by any of this. How a piece moves is `shards`.

use gem_matter::same::Same;
use crate::lost::Lost;
use crate::state::World;
use gem_matter::{Part, R, V, mix, plan};

/// Where everything in `lost` was before the last step. One that was not there yet has no line here, and is drawn where it is.
#[derive(Clone, Default)]
pub struct Trail { who: Vec<Was>, parts: Vec<Part> }
/// `g`: how high the ground was that all of it is measured from.
#[derive(Clone, Copy)]
struct Was { id: u32, g: f32, from: usize, to: usize }

/// The patch of ground under a piece: its middle, which way it is longest and half of that, half as wide; and how high over
/// that ground the lowest and the highest of the piece are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch { pub x: f32, pub y: f32, pub face: f32, pub long: f32, pub wide: f32, pub low: f32, pub top: f32 }

impl Trail {
    /// What broke in the middle of a step left pieces, `first` and up to `end`, that were all where it was.
    pub(crate) fn heirs(&mut self, of: u32, first: u32, end: u32) {
        let Some(w) = self.who.iter().find(|w| w.id == of).copied() else { return };
        self.who.extend((first..end).map(|id| Was { id, ..w }));
    }
}
/// Where `at` was when what is at `now` was at `before`.
fn back(before: &Part, now: &Part, at: &Part) -> Part {
    let was = |v: V| before.turn.go(now.turn.back(v));
    Part { at: before.at + was(at.at - now.at), turn: R(was(at.turn.0), was(at.turn.1), was(at.turn.2)) }
}

impl World {
    /// Remembers where they all are, before they move.
    pub(crate) fn lay_trail(&mut self) {
        let t = &mut self.sim.trail;
        t.who.clear();
        t.parts.clear();
        for l in &self.lost {
            let from = t.parts.len();
            t.parts.extend_from_slice(&l.parts);
            t.who.push(Was { id: l.id, g: self.floor.ground_at(l.at.0, l.at.1), from, to: t.parts.len() });
        }
    }
    /// Where it was, and how much higher its ground was than what it is over now. None if it has not moved.
    fn trailed(&self, l: &Lost) -> Option<(&Was, f32)> {
        let w = self.sim.trail.who.iter().find(|w| w.id == l.id && w.to - w.from == l.parts.len())?;
        (self.sim.trail.parts[w.from..w.to] != l.parts[..]).then(|| (w, w.g - self.floor.ground_at(l.at.0, l.at.1)))
    }
    /// The parts of a lost thing `ahead` of a step from its last place to this one, over the ground it is on now.
    pub fn lost_parts(&self, l: &Lost, ahead: f32, out: &mut Vec<Part>) {
        let Some((w, up)) = self.trailed(l) else { out.clone_from(&l.parts); return };
        mix(&self.sim.trail.parts[w.from..w.to], &l.parts, ahead, out);
        for p in out { p.at.2 += up * (1. - ahead); }
    }
    /// What a piece keeps the light from, `ahead` of a step likewise. None for what is not a piece: a sword is too thin.
    pub fn lost_patch(&self, l: &Lost, ahead: f32) -> Option<Patch> {
        let s = l.shard.as_ref()?;
        let mut at = Part { at: l.at, turn: s.turn };
        if let Some((w, up)) = self.trailed(l) {
            let was = back(&self.sim.trail.parts[w.from], &l.parts[0], &at);
            at = Part { at: was.at.lerp(at.at, ahead) + V(0., 0., up * (1. - ahead)), turn: was.turn.blend(at.turn, ahead) };
        }
        // The box round it, by its three arms.
        let g = plan(l.figure).grain;
        let half = (s.hi - s.lo) * 0.5 + V(g, g, g) * 0.5;
        let arms = [at.turn.0 * half.0, at.turn.1 * half.1, at.turn.2 * half.2];
        let mid = at.put((s.lo + s.hi) * 0.5);
        let most = arms.iter().max_by(|a, b| a.0.hypotenuse(a.1).against(&b.0.hypotenuse(b.1)))?;
        let face = most.1.arctangent2(most.0);
        let (sin, cos) = face.sine_cosine();
        let along = |x: f32, y: f32| arms.iter().map(|a| (a.0 * x + a.1 * y).abs()).sum::<f32>();
        let up: f32 = arms.iter().map(|a| a.2.abs()).sum();
        Some(Patch { x: mid.0, y: mid.1, face, long: along(cos, sin), wide: along(-sin, cos), low: mid.2 - up, top: mid.2 + up })
    }
}
