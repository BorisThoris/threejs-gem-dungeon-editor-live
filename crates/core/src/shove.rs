//! What a blast does to the air about it: one push, which goes on through whatever is open and gets weaker by the way it has gone.
//! Straight on it is as strong as it was ever said to be, round a corner it comes from the corner and has lost some there, and behind a
//! wall there is nothing. What it moves or breaks asks this; what comes of it follows from the weight and the strength of each.

use gem_matter::same::Same;
use crate::state::*;
use crate::tuning::shove::{CORNER, NEAR};

/// One tile it gets to: the last corner on the way there, how far that is and what is left of it from there on.
#[derive(Clone, Copy, Debug)]
struct Felt { tile: i32, from: (f32, f32), before: f32, left: f32, far: f32, /// It stops here: a wall, a shut door.
    ends: bool }
#[derive(Clone, Debug)]
pub struct Shove { /// Where it went off.
    pub at: (f32, f32), w: i32, reach: f32, felt: Vec<Felt> }
/// How hard at a point, from 1 where it went off to 0 at the end of its reach, and which way.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Push { pub hard: f32, pub way: (f32, f32) }

impl World {
    /// What goes off at a point pushes `reach` far where nothing is in its way.
    pub fn shove(&self, x: f32, y: f32, reach: f32) -> Shove {
        let f = &self.floor;
        if f.courtyard_ward(x, y) { return Shove { at: (x, y), w: f.w, reach, felt: vec![] }; }
        let mid = |i: i32| ((i % f.w) as f32 + 0.5, (i / f.w) as f32 + 0.5);
        let mut felt = vec![Felt { tile: f.idx(x, y) as i32, from: (x, y), before: 0., left: 1., far: 0., ends: false }];
        // The nearest first. There are never more than a few dozen, so they are simply looked through.
        let mut k = 0;
        while k < felt.len() {
            let near = (k..felt.len()).min_by(|a, b| felt[*a].far.against(&felt[*b].far)).unwrap_or(k);
            felt.swap(k, near);
            let me = felt[k];
            k += 1;
            if me.ends { continue; }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let to = me.tile + dx + dy * f.w;
                if to < 0 || to as usize >= f.flags.len() { continue; }
                if f.courtyard_ward_tile(to as usize) { continue; }
                let (p, here) = (mid(to), mid(me.tile));
                let ends = !self.airy(to as usize);
                let straight = ends || crate::nav::clear(f, me.from.0, me.from.1, p.0, p.1, false);
                let (from, before, left) = if straight { (me.from, me.before, me.left) } else {
                    // It turns at the corner itself: that of this tile by which the way on is the shortest.
                    let sees = |c: (f32, f32)| crate::nav::clear(f, me.from.0, me.from.1, c.0, c.1, false) && crate::nav::clear(f, c.0, c.1, p.0, p.1, false);
                    let long = |c: (f32, f32)| (c.0 - me.from.0).hypotenuse(c.1 - me.from.1) + (p.0 - c.0).hypotenuse(p.1 - c.1);
                    let turn = [(-NEAR, -NEAR), (NEAR, -NEAR), (-NEAR, NEAR), (NEAR, NEAR)].map(|o| (here.0 + o.0, here.1 + o.1)).into_iter().filter(|c| sees(*c)).min_by(|a, b| long(*a).against(&long(*b))).unwrap_or(here);
                    (turn, me.before + (turn.0 - me.from.0).hypotenuse(turn.1 - me.from.1), me.left * CORNER)
                };
                let far = before + (p.0 - from.0).hypotenuse(p.1 - from.1);
                // A tile is felt as soon as the nearest of it is.
                if far > reach + 0.75 { continue; }
                let new = Felt { tile: to, from, before, left, far, ends };
                match felt.iter().position(|q| q.tile == to) {
                    Some(q) if q >= k && felt[q].far > far => felt[q] = new,
                    Some(_) => {}
                    None => felt.push(new),
                }
            }
        }
        Shove { at: (x, y), w: f.w, reach, felt }
    }
}
impl Shove {
    pub fn reach(&self) -> f32 { self.reach }
    pub fn on(&self, x: f32, y: f32) -> Option<Push> {
        let tile = x.floor() as i32 + y.floor() as i32 * self.w;
        let q = self.felt.iter().find(|q| q.tile == tile)?;
        let (dx, dy) = (x - q.from.0, y - q.from.1);
        let d = dx.hypotenuse(dy);
        let hard = (1. - (q.before + d) / self.reach) * q.left;
        (hard > 0.).then(|| Push { hard, way: if d < 0.01 { (1., 0.) } else { (dx / d, dy / d) } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{OPAQUE, SOLID, ThingKind, Tile};
    use crate::tuning::BOMB_RADIUS;

    /// The lab's hall with a wall across it at y = 6 from the west up to where it says.
    fn walled(to: i32) -> World {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.floor.things.iter_mut().for_each(|t| t.gone = true);
        for x in 0..to { let i = w.floor.idx(x as f32 + 0.5, 6.5); w.floor.tiles[i] = Tile::Wall; w.floor.flags[i] |= SOLID | OPAQUE; }
        w
    }
    #[test]
    fn in_the_open_it_goes_by_the_way_alone() {
        let w = walled(0);
        let s = w.shove(9.5, 7.5, BOMB_RADIUS);
        for (x, y) in [(9.5, 7.5), (10.9, 7.7), (8.2, 6.1), (9.4, 5.2)] {
            let p = s.on(x, y).expect("it gets there");
            assert!((p.hard - (1. - (x - 9.5f32).hypotenuse(y - 7.5) / BOMB_RADIUS)).abs() < 1e-4, "{p:?} at {x} {y}");
        }
        assert!(s.on(9.5, 7.5 - BOMB_RADIUS - 0.1).is_none());
    }
    /// Behind a wall there is nothing, and past the end of one it comes round the corner, from there and weaker.
    #[test]
    fn it_goes_round_a_corner_and_not_through_a_wall() {
        let w = walled(20);
        assert!(w.shove(9.5, 7.5, BOMB_RADIUS).on(9.5, 5.5).is_none());
        let w = walled(10);
        let s = w.shove(9.5, 7.5, BOMB_RADIUS);
        let p = s.on(9.5, 5.5).expect("round the corner");
        let straight = 1. - 2. / BOMB_RADIUS;
        assert!(p.hard < straight * 0.6 && p.way.0 < -0.5, "{p:?}, straight on it would be {straight}");
    }
    #[test]
    fn a_crate_behind_a_wall_stands_and_one_before_it_does_not() {
        for (to, stands) in [(20, true), (0, false)] {
            let mut w = walled(to);
            let i = w.floor.things.len();
            w.floor.add_thing(ThingKind::Crate, 9.5, 5.5, 0);
            w.boom(9.5, 7.6);
            assert_eq!(!w.floor.things[i].gone, stands);
        }
    }
}
