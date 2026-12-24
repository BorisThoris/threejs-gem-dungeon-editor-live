//! Roots and what hangs from them, for the grain renderer: every run in a room that can be seen, laid along its path.

use crate::grains::Grains;
use crate::scene::Shot;
use gem_core::World;
use gem_matter::V;

/// Marks a run's skin among those of creatures and furniture.
const ROOTS: u32 = 1 << 26;

/// `unseen`: for how long nobody could have looked into each room.
pub fn draw(s: &Shot, w: &World, unseen: &[f32], out: &mut Grains) {
    for (i, r) in w.roots.runs.iter().enumerate() {
        if r.gone || r.room >= 0 && unseen.get(r.room as usize).is_some_and(|u| *u >= 0.6) { continue; }
        let m = r.mid();
        let far = (r.way[0].at - m).len().max((r.way[r.way.len() - 1].at - m).len()) + 0.2;
        if !s.cam.sees([m.0, m.1, m.2 + r.ground], far) { continue; }
        out.body(ROOTS | i as u32, r.f, &r.body, r.ground, 0., 0., |parts, _| r.pose(parts));
        out.spans(V(m.0, m.1, m.2 + r.ground), far);
    }
}
