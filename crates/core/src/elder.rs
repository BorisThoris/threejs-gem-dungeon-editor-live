//! The elder trees, as things that stand on the land. One covers many tiles, and which of them stop a foot follows from where
//! its grains are: a root as high as a knee does, one that goes overhead does not.

use crate::map::*;
use crate::sky::Weather;
use crate::state::*;
use gem_matter::{Act, Figure, V, plan, pose, yaw};

pub fn is_elder(k: ThingKind) -> bool { k == ThingKind::Elder }
pub fn figure(_t: &Thing) -> Figure { Figure::ElderBroad }

/// Between these heights something is in the way of whoever walks, and so many grains of it in the middle of a tile are enough.
const SHIN: f32 = 0.3;
const HEAD: f32 = 1.5;
const ENOUGH: u32 = 14;

impl Floor {
    /// The tiles nobody walks on because an elder stands there.
    pub fn elder_covers(&self, t: &Thing) -> Vec<usize> {
        let (f, turn) = (figure(t), yaw(t.face));
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let mut n = std::collections::BTreeMap::new();
        for s in &plan(f).slots {
            let q = turn.go(parts[s.part as usize].put(s.at)) + V(t.x, t.y, 0.);
            if !(SHIN..HEAD).contains(&q.2) || (q.0 - q.0.floor() - 0.5).hypot(q.1 - q.1.floor() - 0.5) > 0.42 { continue; }
            *n.entry(self.idx(q.0, q.1)).or_insert(0u32) += 1;
        }
        // Inside the trunk there are no grains, and no room either.
        let mid = self.idx(t.x, t.y);
        n.into_iter().filter(|(i, k)| *k >= ENOUGH || *i == mid).map(|(i, _)| i).chain([mid]).collect::<std::collections::BTreeSet<_>>().into_iter().collect()
    }
    /// Sets one down, on ground that is as good as level.
    pub fn add_elder(&mut self, x: f32, y: f32, face: f32, room: usize) -> usize {
        let t = self.add_thing(ThingKind::Elder, x, y, room);
        t.face = face;
        let id = t.id;
        for i in self.elder_covers(&self.things[id]) { if self.tiles[i] == Tile::Floor { self.flags[i] |= SOLID | ROUND; } }
        id
    }

    /// One of them on a meadow, with a pool beside it and a wood behind, to look at.
    pub fn elder_dell(seed: u32) -> Floor {
        let mut f = Floor::glade(seed);
        let (n, w) = (crate::glade::SIDE, f.w);
        for y in 2..n - 2 { for x in 2..n - 2 {
            let i = (y * w + x) as usize;
            let to = |p: (f32, f32)| (x as f32 + 0.5 - p.0).hypot(y as f32 + 0.5 - p.1);
            let pool = to(POOL) + (x as f32 * 1.7).sin() * 0.5 + (y as f32 * 1.1).cos() * 0.5 < 3.6;
            (f.tiles[i], f.flags[i], f.room_at[i], f.ceil[i], f.over[i], f.soil[i]) = (if pool { Tile::Water } else { Tile::Floor }, 0, 0, crate::land::SKY, 0., crate::land::Soil::Meadow);
            // It lies in a bowl whose edges are the wood's.
            let h = 0.9 * ((to(TREE) - 9.) / 12.).clamp(0., 1.).powi(2);
            f.ground[i] = if pool { -0.25 } else { (h * 8.).round() / 8. };
        } }
        (f.start, f.exit) = (STAND, (STAND.0, STAND.1 + 1.));
        f.add_elder(TREE.0, TREE.1, 0.6, 0);
        f.plant(seed, 0.45, |x, y| { let d = (x - TREE.0).hypot(y - TREE.1); if d < 13. || (x - POOL.0).hypot(y - POOL.1) < 6. { 0. } else { 1. } });
        f
    }
}
/// In the dell: the tree, the middle of the pool, and where one comes to it from.
pub const TREE: (f32, f32) = (17.5, 20.5);
pub const POOL: (f32, f32) = (24.5, 25.);
pub const STAND: (f32, f32) = (31.5, 26.5);
/// When the sun has just gone.
pub const DUSK: Weather = Weather { hour: 18.55, cloud: 0.12, rain: 0., snow: 0., mist: 0.1, wind: 0.7, warm: 16. };

impl World {
    /// The dell at dusk, with nobody in it.
    pub fn lab_elder(seed: u32) -> World {
        let mut w = World::lab_glade(seed, DUSK);
        w.open(Floor::elder_dell(seed));
        w.mobs.clear();
        w.player.lamp_up = false;
        w.player.face = (TREE.1 - w.player.y).atan2(TREE.0 - w.player.x);
        w.flies_settle();
        w.sim.checkpoint.clear();
        w
    }
}
