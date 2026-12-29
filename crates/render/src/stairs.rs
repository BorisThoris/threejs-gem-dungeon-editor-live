//! The stairs from one floor to the next: a flight of steps cut into the wall, that one sees into. It goes three tiles deep. Where the wall is
//! not as deep as that, it goes on under the floor of what is behind it, and there it is dark. The arch before it is a body, `Figure::StairArch`.

use crate::level::{CEILING, CEILINGS, FLOOR, Slab, WALL, chars, solid};
use crate::masonry::RAW;
use gem_core::map::{Biome, Floor, Thing, ThingKind};

/// One step, how deep and how high: no steeper than whoever comes looks down, or he sees no step.
const DEEP: f32 = 0.3;
const RISE: f32 = 0.12;
/// How high the way in is, and from which step on its roof goes with the steps.
pub const HIGH: f32 = 2.1;
const LEVEL: usize = 2;
/// How wide the stone is that a step ends in, and how far it stands up. One goes by it, as a tread alone runs into the next to the eye.
const LIP: f32 = 0.075;
const PROUD: f32 = 0.018;
const TILES: i32 = 3;
/// So thick is the floor it goes on under.
const LINTEL: f32 = 0.3;

/// A stair in a wall: the tile it is cut into, which way it looks, as walls count it, how many tiles deep the wall is, how many it goes on for
/// beneath what is behind, and whether up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stair { pub tile: (i32, i32), pub kind: usize, deep: i32, under: i32, up: bool }
impl Stair {
    fn of(f: &Floor, t: &Thing) -> Option<Stair> {
        let o = t.out();
        let out = (o.0.round() as i32, o.1.round() as i32);
        let kind = gem_core::building::SIDES.iter().position(|s| *s == out)?;
        let tile = ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32);
        let deep = (0..TILES).take_while(|k| { let (x, y) = (tile.0 - out.0 * k, tile.1 - out.1 * k); x > 0 && y > 0 && x < f.w - 1 && y < f.h - 1 && solid(f, x, y) }).count() as i32;
        let up = t.n >= gem_core::ways::UP;
        let g = f.ground_at(t.x, t.y);
        let under = if up { 0 } else { (deep..TILES).take_while(|k| { let (x, y) = (tile.0 - out.0 * k, tile.1 - out.1 * k); x > 0 && y > 0 && x < f.w - 1 && y < f.h - 1 && (solid(f, x, y) || f.ground[(y * f.w + x) as usize] >= g) }).count() as i32 };
        (deep > 0).then_some(Stair { tile, kind, deep, under, up })
    }
    /// All that are on a floor.
    pub fn all(f: &Floor) -> Vec<Stair> { f.things.iter().filter(|t| t.kind == ThingKind::Stairs && !t.gone).filter_map(|t| Stair::of(f, t)).collect() }

    /// The open tile this stair serves. Stairs on the surface, in rock and in rooms all use this sill.
    fn foot(&self, f: &Floor) -> usize {
        let o = gem_core::building::SIDES[self.kind];
        ((self.tile.1 + o.1) * f.w + self.tile.0 + o.0) as usize
    }
    fn sill(&self, f: &Floor) -> f32 {
        let i = self.foot(f);
        crate::level::snap(f.ground[i] - if f.tiles[i] == gem_core::map::Tile::Water { crate::level::SUNK } else { 0. })
    }
    pub fn lay(&self, f: &Floor, to: &mut Vec<Slab>) {
        let i = (self.tile.1 * f.w + self.tile.0) as usize;
        let look = f.lining_at(i).map_or_else(|| f.built_at(self.foot(f)) as usize, gem_matter::lay::look_for);
        self.build(self.sill(f), look as u8, to);
    }

    /// Its steps, its roof and both its sides, from the ground at `g`.
    pub fn build(&self, g: f32, biome: u8, to: &mut Vec<Slab>) {
        let ((x, y), out) = (self.tile, gem_core::building::SIDES[self.kind]);
        let (x, y) = (x as f32, y as f32);
        // A piece of it from so far in to so far in, over its whole width.
        let flat = |from: f32, upto: f32| match out { (1, _) => ([x + 1. - upto, y], [upto - from, 1.]), (-1, _) => ([x + from, y], [upto - from, 1.]), (_, 1) => ([x, y + 1. - upto], [1., upto - from]), _ => ([x, y + from], [1., upto - from]) };
        let across = |from: f32| match out { (1, _) => [x + 1. - from, y], (-1, _) => [x + from, y], (_, 1) => [x, y + 1. - from], _ => [x, y + from] };
        let wall = |kind: usize, at: [f32; 2], wide: f32, low: f32, high: f32, raw: bool| Slab { pos: [at[0], at[1], low, g.min(low)], size: [wide, high - low], meta: [WALL + kind as u8, biome, if raw { 15 } else { 0 }, if raw { RAW } else { 0 }], ..Default::default() };
        let n = ((self.deep + self.under) as f32 / DEEP) as usize;
        let way = if self.up { 1. } else { -1. };
        let roof = |k: usize| {
            let over = g + HIGH + way * RISE * k.saturating_sub(LEVEL) as f32;
            if k as f32 * DEEP < self.deep as f32 { over } else { over.min(g - LINTEL) }
        };
        // It is dark in the corner between a step and the one over it, and by the walls: from west round to south, as floors count it.
        let to_step = if self.up { (-out.0, -out.1) } else { out };
        let by = match to_step { (-1, _) => 1, (1, _) => 2, (_, -1) => 4, _ => 8 } | if out.0 != 0 { 12 } else { 3 };
        let of = Biome::ALL.get(biome as usize).copied();
        let edge = match of { Some(Biome::Stone) => Biome::Bone as u8, Some(_) => Biome::Stone as u8, None => biome };
        for k in 0..n {
            let (from, upto) = (k as f32 * DEEP, (k + 1) as f32 * DEEP);
            let (at, size) = flat(from, upto);
            let (top, over) = (g + way * RISE * (k + 1) as f32, roof(k));
            // The end of it that one treads off: the outer one of a flight that goes up, the inner one of a flight that goes down.
            let lip = if self.up { (from, from + LIP) } else { (upto - LIP, upto) };
            let tread = if self.up { (from + LIP, upto) } else { (from, upto - LIP) };
            for ((from, upto), top, of, by) in [(tread, top, biome, by), (lip, top + PROUD, edge, 0)] {
                let (at, size) = flat(from, upto);
                to.push(Slab { pos: [at[0], at[1], top, top], size, meta: [FLOOR | Biome::ALL.get(of as usize).map_or(0, |b| chars((*b, *b))), of, by, 0], ..Default::default() });
            }
            to.push(wall(self.kind, across(if self.up { from } else { upto - LIP }), 1., top, top + PROUD, false));
            to.push(Slab { pos: [at[0], at[1], over, over], size, meta: [CEILING, CEILINGS + biome, 0, 0], ..Default::default() });
            // The front of a step that goes up; and where the roof comes down, that is seen, and not where it goes up.
            if self.up { to.push(wall(self.kind, across(from), 1., top - RISE, top, false)); }
            else if k > 0 && roof(k - 1) > over { to.push(wall(self.kind, across(from), 1., over, roof(k - 1), false)); }
            // Both sides look at each other.
            let sides = if out.0 != 0 { [(1, at), (3, [at[0], at[1] + 1.])] } else { [(0, at), (2, [at[0] + 1., at[1]])] };
            for (kind, at) in sides { to.push(wall(kind, at, DEEP, top.min(top - way * RISE), over, false)); }
        }
        let (low, high) = (g + way * RISE * n as f32, roof(n - 1));
        if high > low { to.push(wall(self.kind, across(n as f32 * DEEP - 0.001), 1., low, high, true)); }
    }
    /// How low and how high it is open, for the light that falls in.
    pub fn open(&self, f: &Floor) -> impl Iterator<Item = ((i32, i32), f32, f32)> + '_ {
        let g = self.sill(f);
        let out = gem_core::building::SIDES[self.kind];
        let far = self.deep as f32 / DEEP * RISE;
        (0..self.deep).map(move |k| ((self.tile.0 - out.0 * k, self.tile.1 - out.1 * k), if self.up { g } else { g - far }, if self.up { g + HIGH + far } else { g + HIGH }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_way_rebuilds_an_awake_floor_once() {
        let mut f = Floor::land(5);
        let mut level = crate::level::Level::default();
        let k = f.things.iter().position(|t| t.kind == ThingKind::Stairs).unwrap();
        f.things[k].gone = true;
        assert!(level.build(&f).1);
        let before = level.slabs.len();
        assert!(!level.build(&f).1);
        f.things[k].gone = false;
        assert_eq!(level.build(&f), (false, true));
        assert!(level.slabs.len() > before);
        assert!(!level.build(&f).1);
    }

    #[test]
    fn yard_and_return_stairs_are_built_where_the_route_opens() {
        use gem_core::{Delver, World};
        let check = |f: &Floor| {
            let mut level = crate::level::Level::default();
            level.build(f);
            level.update(f);
            let all = Stair::all(f);
            assert_eq!(all.len(), f.things.iter().filter(|t| t.kind == ThingKind::Stairs && !t.gone).count(), "seed {} depth {}", f.seed, f.depth);
            for s in &all {
                let o = gem_core::building::SIDES[s.kind];
                let front = [s.tile.0 as f32 + (o.0 > 0) as u8 as f32, s.tile.1 as f32 + (o.1 > 0) as u8 as f32];
                let eye = s.sill(f) + 1.;
                assert!(!level.slabs.iter().any(|a| a.meta[0] & 15 == WALL + s.kind as u8 && a.pos[..2] == front &&
                    a.size[0] >= 0.99 && a.pos[2] < eye && a.pos[2] + a.size[1] > eye), "a wall across {s:?}, seed {} depth {}", f.seed, f.depth);
                let mut flight = vec![];
                s.build(0., 0, &mut flight);
                for step in flight.iter().filter(|a| a.meta[0] & 15 == FLOOR) {
                    assert!(level.slabs.iter().any(|a| a.meta[0] & 15 == FLOOR && a.pos[..2] == step.pos[..2] && a.size == step.size),
                        "missing tread at {:?} on {s:?}, seed {} depth {}", step.pos, f.seed, f.depth);
                }
            }
            all
        };
        for by in 0..3 {
            let mut w = World::above(5, Delver::ALL[0]);
            w.set_breaks(true);
            let above = check(&w.floor);
            assert_eq!(above.len(), 3);
            w.lab_under_by(by);
            assert!(check(&w.floor).iter().any(|s| s.up), "return from {by}");
            w.lab_up();
            assert_eq!(check(&w.floor), above);
        }
    }

    /// Whoever stands before it sees into it on every floor, whatever is behind the wall.
    #[test]
    fn every_stair_goes_into_its_wall() {
        for seed in gem_asked::among(1..12) { for depth in 1..=6 {
            let f = Floor::generate(seed, depth, Default::default());
            let all = Stair::all(&f);
            // The Crown's floor has none until it falls.
            assert_eq!(all.len(), f.things.iter().filter(|t| t.kind == ThingKind::Stairs && !t.gone).count(), "{seed} {depth}");
            assert!(!all.is_empty() || depth == gem_core::tuning::FLOORS + 1, "{seed} {depth}");
            for s in all {
                let mut to = vec![];
                s.build(0., 0, &mut to);
                let (x, y) = s.tile;
                assert!(to.iter().filter(|s| s.meta[0] & 15 == FLOOR).count() >= 6 && !f.tiles[(y * f.w + x) as usize].open(), "{seed} {depth}: {s:?}");
                assert!(to.iter().all(|s| s.size[0] > 0. && s.size[1] > 0.), "{seed} {depth}");
            }
        } }
    }
}
