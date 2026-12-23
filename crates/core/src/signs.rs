//! What the mouth of a way down tells of what is under it. It is not told but there: a little of whatever lies nearest the foot of
//! the stair has come up it. Which dungeon that is is settled before anybody goes down, so a sign is never wrong.

use crate::ether::{Grain, Mind};
use crate::land::WAYS;
use crate::map::*;
use crate::state::*;
use crate::tread::laid;
use crate::ways::DEEP;
use gem_matter::Stuff;
use gem_matter::bank::sears;

/// Steps from the foot of a stair within which what lies about is carried up it.
const NEAR: u16 = 14;
/// Tiles round a sign where nothing dries: there is always more where it came from.
const SEEPS: f32 = 1.3;
/// Full cells of what runs or grows, and crumbs of what does neither.
const MUCH: f32 = 9.;
const CRUMBS: usize = 26;

/// Beside the stair, and not in the way of it.
pub fn sign_at(by: usize) -> (f32, f32) { (WAYS[by].0 + 1.05, WAYS[by].1 + 0.1) }

/// What of this floor would be on the boots of somebody who had walked about where this way comes in.
pub fn told_by(f: &Floor, by: usize) -> Stuff {
    let at = f.arrives(by);
    let steps = f.steps(at);
    let off = |x: f32, y: f32| steps[f.idx(x, y)];
    let lies = f.made.iter().flat_map(|m| &m.lies).map(|l| (off(l.x, l.y), l.stuff));
    let water = (0..f.tiles.len()).filter(|&i| f.tiles[i] == Tile::Water).map(|i| (steps[i], Stuff::Water));
    let own = laid(f.built_at(f.idx(at.0, at.1))).0;
    // What is too hot to carry has only left its ash.
    lies.chain(water).filter(|l| l.0 <= NEAR).min_by_key(|l| l.0).map_or(own, |l| if sears(l.1) { Stuff::Ash } else { l.1 })
}

impl World {
    pub(crate) fn lay_signs(&mut self) {
        let seed = self.next_seed();
        let fresh = (self.ways.dives > 0).then(|| World::arriving(seed, self.delver, blank(0, 0, 1, 1, vec![])));
        let mut drawn: Vec<(u32, Floor)> = vec![];
        for (by, depth) in DEEP.into_iter().enumerate() {
            if !drawn.iter().any(|d| d.0 == depth) { drawn.push((depth, Floor::generate(seed, depth, fresh.as_ref().unwrap_or(self).options(depth)))); }
            let stuff = told_by(&drawn.iter().find(|d| d.0 == depth).unwrap().1, by);
            let (x, y) = sign_at(by);
            if stuff.row().grows.is_some() { self.growth_sow(stuff, x, y, MUCH); }
            else if stuff.row().flow.is_some() { self.pour(stuff, x, y, MUCH); }
            else { for k in 0..CRUMBS {
                let (a, r) = (k as f32 * 2.4, 0.5 * (k as f32 / CRUMBS as f32).sqrt());
                self.free(Grain::new(x + a.cos() * r, y + a.sin() * r, 0.05, (0., 0., 0.), crate::tries::tint(stuff, k), stuff, Mind::Fly).worthy(0.));
            } }
        }
    }
    /// Where something comes up from below for as long as anybody looks.
    pub(crate) fn seeps(&self, x: f32, y: f32) -> bool { self.is_above() && (0..WAYS.len()).any(|k| { let s = sign_at(k); (s.0 - x).hypot(s.1 - y) < SEEPS }) }
}
