//! What a fire leaves of a thing: whatever it had not eaten when the thing gave way, hoops and nails and black ends of wood, lying
//! where it stood as a body like any other piece. What was alight in it goes on as coals, and those go dark because they
//! cool: each by itself, and slower the more of them lie against it. Water puts them out.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::state::*;
use crate::tuning::{DT, heat::EVERY, remains::*};
use gem_matter::bank::{ALIGHT, SEARING, SHINES};
use gem_matter::{Plan, plan};

/// Coals after so many seconds, `wet` or not. Says whether anything of it near the floor is still as good as fire.
fn cool(p: &Plan, b: &mut Body, secs: f32, wet: bool, low: impl Fn(usize) -> bool) -> bool {
    let (mut warm, mut sears) = (0, false);
    for i in 0..b.skin.len() {
        let s = b.skin[i];
        // What holds warmth hands it on, and `soak` sees to that.
        if !s.held || s.heat == 0 || s.stuff.row().warmth.takes > 0. { continue; }
        let by = p.near[i].iter().filter(|j| b.skin.get(**j as usize).is_some_and(|o| o.held && o.heat >= SHINES)).count() as f32 / p.near[i].len() as f32;
        let heat = if wet { 0. } else { s.heat as f32 - (COALS_COOL * secs * (1. - KEEP_WARM * by)).larger(1.) }.larger(0.) as u8;
        if s.heat > ALIGHT && heat <= ALIGHT { b.goes_out(i); }
        b.warms(i, heat, s.frail);
        warm += (heat > 0) as u32;
        sears |= heat >= SEARING && low(i);
    }
    b.warm = b.warm.larger(warm);
    sears
}

impl World {
    /// What fire has left of a thing stays where that stood.
    pub(crate) fn leaves_remains(&mut self, i: usize) { self.leaves_stump(i); }
    /// The coals in what lies about, a step of `EVERY`. True where they lie on the floor and are as good as fire to whatever comes to them.
    pub(crate) fn coals(&self, l: &mut crate::lost::Lost, fire: bool) -> bool {
        // In a fire they stay as they are.
        if fire { return false; }
        let (p, parts, rests) = (plan(l.figure), &l.parts, l.rests);
        cool(p, &mut l.body, EVERY as f32 * DT, rests && self.doused_at(l.at.0, l.at.1), |i| rests && parts[p.slots[i].part as usize].put(p.slots[i].at).2 < 0.15)
    }
    /// A thing that burnt down long before anybody came: black, cold, and most of it gone, more in one place than in another.
    pub(crate) fn burnt_long_ago(&mut self, i: usize) {
        let mut q = self.unprop(i);
        let mut parts = vec![];
        if let Some(f) = crate::props::stand(&self.floor.things[i], 0., &mut parts) {
            let (p, t) = (plan(f), &self.floor.things[i]);
            for k in 0..p.slots.len() {
                if !q.body.skin[k].held { continue; }
                let at = parts[p.slots[k].part as usize].put(p.slots[k].at);
                let round = ((at.1 - t.y).arctangent2(at.0 - t.x) * 2.5).floor() as i32;
                let high = STANDS.0 + STANDS.1 * gem_matter::sdf::hash2(round, i as i32, 5).raised(2);
                if at.2 > high { q.body.drop(&p.slots[k], k); } else { q.body.singe(k, 1.); }
            }
        }
        self.props.push(q);
        let first = self.lost.len();
        self.leaves_remains(i);
        for l in &mut self.lost[first..] { l.rests = true; }
        self.props.retain(|p| p.thing != i);
    }
}

/// Whether most of a piece is burnt black: that is no litter to be cleared away, it lies where the fire was.
pub(crate) fn charred(b: &Body) -> bool { (0..b.skin.len()).filter(|i| b.skin[*i].held && b.stain(*i).char > 100).count() * 2 > b.left as usize }
