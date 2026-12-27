//! What lies there after a fall, for whoever looks at it: where a piece is between one step and the next, and the ground it
//! keeps the light from. The same footprint bounds snow cover. How a piece moves is `shards`.

use gem_matter::same::{Alike, Same};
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
    /// The occupied bounds of a piece between the same steps as its drawing.
    pub fn lost_patch(&self, l: &Lost, ahead: f32) -> Option<Patch> {
        if ahead == 1. { return l.patch(&l.parts); }
        l.shard.as_ref()?;
        let mut parts = Vec::new();
        self.lost_parts(l, ahead, &mut parts);
        l.patch(&parts)
    }
}

impl Lost {
    /// Projects the grains still held by the piece onto the ground.
    pub fn patch(&self, parts: &[Part]) -> Option<Patch> {
        let s = self.shard.as_ref()?;
        let (first, rest) = (parts.first()?, s.base.first()?);
        let plan = plan(self.figure);
        // Keep the patch turned with the body even when most of its box is empty.
        let size = s.hi - s.lo;
        let arm = |v| first.turn.go(rest.turn.back(v));
        let long = [V(size.0, 0., 0.), V(0., size.1, 0.), V(0., 0., size.2)].map(arm)
            .into_iter().max_by(|a, b| (a.0 * a.0 + a.1 * a.1).against(&(b.0 * b.0 + b.1 * b.1)))?;
        let face = long.1.arctangent2(long.0);
        let (sin, cos) = face.sine_cosine();
        let axes = R(V(cos, sin, 0.), V(-sin, cos, 0.), V(0., 0., 1.));
        let origin = V(self.at.0, self.at.1, 0.);
        let abs = |v: V| V(v.0.abs(), v.1.abs(), v.2.abs());
        let far = V(f32::MAX, f32::MAX, f32::MAX);
        let (mut low, mut high) = (far, -far);
        let (mut last, mut place, mut rim) = (None, Part::default(), V::default());
        for (_, slot) in self.body.skin.iter().zip(&plan.slots).filter(|(s, _)| s.held) {
            if last != Some(slot.part) {
                let p = parts[slot.part as usize];
                let r = R(axes.back(p.turn.0), axes.back(p.turn.1), axes.back(p.turn.2));
                (last, place, rim) = (Some(slot.part), Part { at: axes.back(p.at - origin), turn: r },
                    (abs(r.0) + abs(r.1) + abs(r.2)) * (plan.grain * 0.5));
            }
            let at = place.put(slot.at);
            low = super::each(low, at - rim * slot.big, Alike::smaller);
            high = super::each(high, at + rim * slot.big, Alike::larger);
        }
        last?;
        let half = (high - low) * 0.5;
        let mid = origin + axes.go((low + high) * 0.5);
        Some(Patch { x: mid.0, y: mid.1, face, long: half.0, wide: half.1, low: low.2, top: high.2 })
    }
}
