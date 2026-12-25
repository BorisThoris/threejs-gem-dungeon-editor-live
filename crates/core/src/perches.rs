//! What a standing fire stands on: a torch in its iron on the wall, a basket of coals on three legs. Both are things of pieces
//! like a barrel. Struck below the flame they come apart there; knocked off or over they go as a whole, coals and all, and what
//! was alight in them burns out where they lie. How they hang, break and fall is `shards`; what burns in them is `burning`.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::blame::Spark;
use crate::ether::Body;
use crate::map::*;
use crate::state::*;
use crate::tuning::{ether::SPILL_BURNS, perches::*};
use gem_matter::{R, Stuff, V, light, yaw};

/// Bears a flame and is a body of its own.
pub fn is_perch(k: ThingKind) -> bool { matches!(k, ThingKind::Torch | ThingKind::Brazier) }
/// How much of the bed its flame stands on is still in a body, 0 to 1.
pub fn bed_left(f: gem_matter::Figure, b: &Body) -> f32 {
    let bed = light::bed(f);
    bed.iter().filter(|q| b.skin.get(q.0).is_some_and(|s| s.held)).count() as f32 / bed.len().max(1) as f32
}
/// Its embers are fire to whatever they touch, or no longer: as long as it stands, what burns in it is the flame.
pub(crate) fn embers(f: gem_matter::Figure, b: &mut Body, on: bool) {
    for (k, _) in light::bed(f) { if b.skin[*k].held { if on { b.light(*k); } else { b.chars(*k, false); } } }
}

impl World {
    /// Whether whoever strikes at one from so far strikes below its flame, and so what bears that and not the fire. They have to look down
    /// at it: a torch hangs where blows go by, and one that is dealt at somebody else must not put the lights out.
    pub(crate) fn below_flame(&self, i: usize, far: f32) -> bool {
        let t = &self.floor.things[i];
        let Some((f, _)) = crate::props::stance(t).filter(|_| is_perch(t.kind)) else { return false };
        let mut parts = vec![];
        gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
        let low = gem_matter::plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at).2).fold(f32::MAX, Alike::smaller);
        let bed = light::bed(f).iter().map(|b| b.1.2).fold(f32::MAX, Alike::smaller);
        let up = self.floor.foot_of(t) - self.floor.ground_at(self.player.x, self.player.y);
        self.sim.pitch < -MEANT && (up + low - 0.2..up + bed - BELOW).contains(&(crate::tuning::EYE_H - 0.1 + self.sim.pitch.tangent() * far))
    }
    /// It goes as a whole the way it was pushed, off the wall or over its feet, with what is alight in it.
    pub(crate) fn perch_goes(&mut self, i: usize, angle: f32) {
        let t = &self.floor.things[i];
        let Some((_, face)) = crate::props::stance(t) else { return };
        let (x, y, burns, up) = (t.x, t.y, is_alight(t), self.floor.foot_of(t) - self.floor.ground_at(t.x, t.y));
        let mut p = self.unprop(i);
        let mut parts = vec![];
        let Some(f) = crate::props::stand(&self.floor.things[i], p.sunk, &mut parts) else { return };
        for q in &mut parts { q.at.2 += up; }
        let t = &mut self.floor.things[i];
        (t.gone, t.on) = (true, false);
        if t.solid { self.solidify(x, y, false); }
        // Its embers go with it and are fire to whatever they touch; those of a dead one are cold.
        if burns { embers(f, &mut p.body, true); }
        let to = V(angle.cosine(), angle.sine(), 0.);
        let all: Vec<usize> = (0..p.body.skin.len()).filter(|k| p.body.skin[*k].held).collect();
        let frame: R = yaw(face);
        // Over the side it was pushed to, and not so fast that it flies.
        if let Some(k) = self.cast(f, &mut p.body, &parts, frame, &all, V::default(), V::default(), 0) { let l = &mut self.lost[k]; (l.v, l.spin) = (to * GOES + V(0., 0., 0.4), V(-to.1, to.0, 0.) * TURNS); }
    }
    /// After a cut: with hardly any embers left to stand on, a flame is out.
    pub(crate) fn perch_cut(&mut self, i: usize, angle: f32) {
        let Some(p) = self.prop(i) else { return };
        let Some((f, _)) = crate::props::stance(&self.floor.things[i]) else { return };
        if bed_left(f, &p.body) >= GOES_OUT { return; }
        // The coals lie where the bowl went, and what still stands is cold. Nothing holds up a stick whose head is off.
        let t = &mut self.floor.things[i];
        if t.kind == ThingKind::Brazier { if std::mem::take(&mut t.on) { let (x, y) = (t.x + angle.cosine(), t.y + angle.sine()); self.coals_fall(i, x, y); } } else { let o = t.out(); self.spill(i, o.1.arctangent2(o.0)); }
    }
    /// What burnt in it burns there, or under it if nothing can there.
    pub(crate) fn coals_fall(&mut self, i: usize, x: f32, y: f32) {
        if !self.ignite_by(x, y, SPILL_BURNS, Spark::You) { let (x, y) = (self.floor.things[i].x, self.floor.things[i].y); self.ignite_by(x, y, SPILL_BURNS, Spark::You); }
    }
    /// The coals of a basket that is out are black, in one that somebody has struck too.
    pub(crate) fn perches_dim(&mut self) {
        for p in &mut self.props {
            let t = &self.floor.things[p.thing];
            if t.kind != ThingKind::Brazier || t.on { continue; }
            let Some((f, _)) = crate::props::stance(t) else { continue };
            if !p.body.skin.iter().any(|s| s.held && s.stuff == Stuff::Ember && s.glow > 0) { continue; }
            for (k, s) in gem_matter::plan(f).slots.iter().enumerate() { if s.stuff == Stuff::Ember && p.body.skin[k].glow > 0 { p.body.skin[k].glow = 0; p.body.chars(k, true); } }
        }
    }
}
