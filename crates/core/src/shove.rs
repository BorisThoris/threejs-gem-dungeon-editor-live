//! What a blast does to the air about it: one push, which goes on through whatever is open and gets weaker by the way it has gone.
//! Straight on it is as strong as it was ever said to be, round a corner it comes from the corner and has lost some there, and behind a
//! wall there is nothing. What it moves or breaks asks this; what comes of it follows from the weight and the strength of each.

use gem_matter::same::{Alike, Same};
use crate::breach::{BORE_COLUMNS, BoreCut, BoreShock};
use crate::land::BORE_GRID;
use crate::map::{SOLID, ThingKind, Tile};
use crate::scoops::BORE_STEPS;
use crate::state::*;
use crate::tuning::shove::{CORNER, FLOOR_BITE, NEAR, ROOF_BITE, ROOF_REACH};
use gem_matter::Stuff;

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
    /// Break what is close enough to the pressure at the floor or roof, through the same cuts a pick makes.
    pub(crate) fn blast_terrain(&mut self, push: &Shove, height: f32, nearby: crate::links::NearbyFloors<'_>) {
        let middle = self.floor.idx(push.at.0, push.at.1);
        let width = self.floor.w as usize;
        let stone = crate::masonry::stands(Stuff::Stone);
        // Gather these before any work moves spoil or knocks a shield out of the way.
        let mut bores = Vec::new();
        for q in &push.felt {
            let i = q.tile as usize;
            if q.ends || self.floor.tiles[i] != Tile::Floor || self.floor.floor_hole(i) || self.floor.heaps.on(i) { continue; }
            let exposed = if self.floor.is_land() { self.yard_roof_for_blast(i, nearby) } else { self.floor.excavated(i) };
            if exposed { bores.push((i, self.bore_pressure(i, q, push, height, stone))); }
        }
        for q in &push.felt {
            let i = q.tile as usize;
            if q.ends { continue; }
            let (x, y) = if i == middle { push.at } else { ((i % width) as f32 + 0.5, (i / width) as f32 + 0.5) };
            let pressure = push.pressure(q, x, y);
            if pressure <= 0. { continue; }
            let floor = self.floor.ground_at(x, y);
            let roof = self.floor.ceil_at(x, y);
            if self.floor.tiles[i] == Tile::Floor && !self.floor.is_land() && (self.floor.walls.paving_gone(i) || self.soil_bed(i).is_none())
                && !bores.iter().any(|(tile, _)| *tile == i) && !self.floor.deck_shields(i, height, floor) {
                let slab = self.floor.things.iter().find(|t| t.kind == ThingKind::Slab && !t.gone && self.floor.idx(t.x, t.y) == i);
                // The old thin stones already felt the full blast.
                if slab.is_none_or(crate::ground::dug) {
                    let left = (pressure - (floor - height).abs() / push.reach()).larger(0.);
                    if left > 0. {
                        let of = self.floor_impact_stuff(x, y, self.underfoot(x, y).stuff);
                        let by = (FLOOR_BITE * left * left * stone / crate::masonry::blast_stands(of)).smaller(FLOOR_BITE);
                        let _ = self.floor_bitten(i, by, nearby);
                    }
                }
            }
            if self.floor.tiles[i].open() && (self.breaks() || !crate::picks::shuts(&self.floor, i)) {
                let left = (pressure - (roof - height).abs() / ROOF_REACH).larger(0.);
                if left <= 0. || self.floor.deck_shields(i, height, roof) { continue; }
                let beam = self.beam_over(x, y).map(|b| b.0);
                let laid = beam.or_else(|| self.floor.paving_stuff(x, y, true));
                let cave = if laid.is_none() { self.cave_roof_stuff(i, nearby) } else { None };
                let of = laid.or(cave).unwrap_or_else(|| self.floor.faced(i));
                let by = (ROOF_BITE * left * stone / crate::masonry::blast_stands(of)).smaller(ROOF_BITE);
                if beam.is_some() { self.beam_worn(x, y, by); }
                else if cave.is_some() { self.cave_roof_bitten(i, by); }
                else if laid.is_none() { self.bay_worn(i, by); }
            }
        }
        self.blast_paving(push, height, stone, nearby);
        self.blast_soil(push, height, stone, nearby, |tile| bores.iter().any(|&(i, _)| i == tile));
        for (tile, bites) in bores {
            if bites.iter().any(|s| s.bite > 0) { self.bore_works(tile, BoreCut::Shock(bites)); }
        }
    }

    fn bore_pressure(&self, tile: usize, q: &Felt, push: &Shove, height: f32, stone: f32) -> Box<[BoreShock; BORE_COLUMNS]> {
        let grid = BORE_GRID as f32;
        let (x, y) = (q.tile % self.floor.w, q.tile / self.floor.w);
        Box::new(std::array::from_fn(|i| {
            let at = |origin: i32, cell: i32| origin as f32 + (cell as f32 + 0.5) / grid;
            let (x, y) = (at(x, i as i32 % BORE_GRID), at(y, i as i32 / BORE_GRID));
            let surface = self.floor.bare_at(x, y);
            let work = push.pressure(q, x, y) - (surface - height).abs() / push.reach();
            if work <= 0. || self.floor.deck_shields(tile, height, surface) { return BoreShock::default(); }
            let of = self.floor_impact_stuff(x, y, Stuff::Stone);
            let force = FLOOR_BITE * work * work * stone;
            let bite = (force / crate::masonry::blast_stands(of)).smaller(FLOOR_BITE);
            BoreShock { bite: (bite * BORE_STEPS).floor() as u16, work: (force * BORE_STEPS).floor() as u16 }
        }))
    }

    /// Cut exposed ground along the pressure path and throw the spoil to its rim.
    fn blast_soil(&mut self, push: &Shove, height: f32, stone: f32, nearby: crate::links::NearbyFloors<'_>, bore: impl Fn(usize) -> bool) {
        if !self.floor.is_land() && self.depth != crate::tuning::FLOORS { return; }
        let width = self.floor.w;
        let middle = self.floor.idx(push.at.0, push.at.1);
        let mut cuts = Vec::new();
        let mut rim = Vec::new();
        for q in &push.felt {
            let at = q.tile as usize;
            if q.ends || self.floor.tiles[at] != Tile::Floor || self.floor.flags[at] & SOLID != 0 || bore(at) { continue; }
            let tile = (q.tile % width, q.tile / width);
            let (x, y) = if at == middle { push.at } else { (tile.0 as f32 + 0.5, tile.1 as f32 + 0.5) };
            if let Some(bed) = self.soil_exposed(at) {
                let pressure = (1. - q.far / push.reach) * q.left;
                let work = (pressure - (self.floor.ground_at(x, y) - height).abs() / push.reach).larger(0.);
                let of = self.floor_impact_stuff(x, y, bed);
                let cut = (FLOOR_BITE * work * work * stone / crate::masonry::blast_stands(of)).smaller(FLOOR_BITE * work);
                if cut >= gem_matter::GRAIN / 4. { cuts.push((at, cut)); continue; }
            }
            if self.floor.door_at[at] < 0 && self.floor.deck_over(at).is_none() {
                rim.extend(self.pools.tile(tile.0, tile.1));
            }
        }
        if cuts.is_empty() || rim.is_empty() { return; }
        for (at, cut) in cuts {
            if self.links().hole_at(self.floor.place, (at as i32 % width) as f32 + 0.5, (at as i32 / width) as f32 + 0.5) { continue; }
            let _ = self.soil_bitten_into(at, cut, nearby, &rim);
        }
        self.mounds_lie();
    }

    /// Sample the blast in the grains it can reach, including diagonal tiles and the far side of the nearest step.
    fn blast_paving(&mut self, push: &Shove, height: f32, stone: f32, nearby: crate::links::NearbyFloors<'_>) {
        let mut splinters = self.splinter_room();
        let mut spoils = Vec::new();
        let roof_reach = ROOF_REACH * (push.reach / crate::tuning::BOMB_RADIUS).clamp(0.75, 2.);
        let bite = |pressure: f32, of| {
            let work = pressure * pressure * stone / crate::masonry::blast_stands(of);
            if work >= 0.52 { 3 } else if work >= 0.25 { 2 } else if work >= 0.045 { 1 } else { 0 }
        };
        for q in &push.felt {
            let i = q.tile as usize;
            if q.ends || self.floor.tiles[i] != Tile::Floor { continue; }
            let (x, y) = (q.tile % self.floor.w, q.tile / self.floor.w);
            let px = q.from.0.clamp(x as f32 + 0.001, x as f32 + 0.999);
            let py = q.from.1.clamp(y as f32 + 0.001, y as f32 + 0.999);
            let strongest = push.pressure(q, px, py);
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let angle = (cy - q.from.1).arctangent2(cx - q.from.0);
            // Measure the shock at the soil that was exposed before the explosion shattered any more flags.
            if strongest >= 0.12 && self.floor.is_country() && !self.floor.walls.paving_cut(i, false).is_empty() {
                let removed = self.cut_yard_backing(i, nearby, |u, v, surface, of| {
                    let [a, b] = [u, v].map(|n| (n as f32 + 0.5) * gem_matter::GRAIN);
                    let pressure = push.pressure(q, a, b) - (surface - height).abs() / push.reach;
                    bite(pressure.larger(0.), of)
                });
                for (of, n) in Stuff::ALL.into_iter().zip(removed).filter(|(_, n)| *n > 0) { spoils.push((cx, cy, false, of, n, angle)); }
            }
            for roof in [false, true] {
                let surface = if roof { self.floor.ceil[i] } else { self.floor.ground[i] };
                let off = (surface - height).abs() / if roof { roof_reach } else { push.reach };
                if strongest - off < 0.12 || self.floor.deck_shields(i, height, surface) { continue; }
                let work = |u: i32, v: i32, of: Stuff| {
                    let [a, b] = [u, v].map(|n| (n as f32 + 0.5) * gem_matter::GRAIN);
                    let pressure = (push.pressure(q, a, b) - off).larger(0.);
                    bite(pressure, of)
                };
                let removed = self.cut_paving((x, y), roof, work, &mut splinters);
                for (of, n) in Stuff::ALL.into_iter().zip(removed).filter(|(_, n)| *n > 0) { spoils.push((cx, cy, roof, of, n, angle)); }
            }
        }
        // The same shock cannot be shielded by the spoil it produces in a neighbouring tile.
        for (x, y, roof, of, n, way) in spoils { self.paving_spoil(x, y, roof, of, n, way); }
    }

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
    fn pressure(&self, q: &Felt, x: f32, y: f32) -> f32 {
        (1. - (q.before + (x - q.from.0).hypotenuse(y - q.from.1)) / self.reach) * q.left
    }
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
    use crate::map::{Floor, OPAQUE, Options, ThingKind, Tile};
    use crate::tuning::BOMB_RADIUS;

    #[test]
    fn pressure_cuts_the_exposed_bore_deeper_near_the_blast() {
        let mut w = World::new(0, crate::Delver::ALL[0]).with_breaks();
        let tile = w.lab_bore_site().expect("a drill site over a generated room");
        assert!(!w.lab_open_ground(tile));
        let (x, y) = ((tile % w.floor.w as usize) as f32 + 0.34375, (tile / w.floor.w as usize) as f32 + 0.53125);
        let top = w.floor.bed(tile);
        let blast = |mut world: World, radius| {
            let push = world.shove(x, y, radius);
            world.blast_terrain(&push, top + 0.04, Default::default());
            world
        };
        let narrow = blast(w.clone(), 0.46);
        let wide = blast(w, 0.86);
        let near = narrow.floor.bare_at(x, y);
        let middle = narrow.floor.bare_at(x + 0.25, y);
        assert!(near < middle && middle < top, "bore surface {top}: near {near}, middle {middle}");
        assert_eq!(narrow.floor.bare_at(x + 0.5625, y), top);
        assert!(wide.floor.bare_at(x + 0.5625, y) < top);
        let point = [x, y, (near + middle) * 0.5];
        let saved = World::resume(&narrow.save_exact()).expect("the blast geometry survives an exact save");
        assert!(saved.floor.stands_at(point).is_none());
        assert!(saved.floor.stands_at([x + 0.25, y, point[2]]).is_some());
        assert_eq!(saved.floor.walls.bore_pockets(tile), narrow.floor.walls.bore_pockets(tile));
        assert!(saved.links().holes.is_empty());
    }

    #[test]
    fn a_wider_blast_reaches_diagonal_paving_and_more_grains() {
        let before = World::lab_on(Floor::generate(0, 1, Options::default()));
        let (x, y) = (21.5, 14.5);
        let blast = |reach| {
            let mut w = before.clone();
            let shove = w.shove(x, y, reach);
            let h = w.floor.ground_at(x, y) + 0.3;
            w.blast_terrain(&shove, h, Default::default());
            let footprint = w.floor.paving_cuts().filter(|(i, roof, _)| {
                !roof && (*i as i32 % w.floor.w != x as i32 && *i as i32 / w.floor.w != y as i32)
            }).count();
            (w.floor.paving_cuts().filter(|(_, roof, _)| !roof).map(|(_, _, g)| g.len()).sum::<usize>(), footprint)
        };
        let (small, small_diagonal) = blast(1.05);
        let (large, large_diagonal) = blast(BOMB_RADIUS);
        assert!(small > 0 && large > small * 2 && large_diagonal > small_diagonal, "small {small}/{small_diagonal}, large {large}/{large_diagonal}");
    }

    #[test]
    fn a_deck_shields_only_the_paving_on_its_far_side() {
        let mut before = World::lab_on(Floor::generate(0, 1, Options::default()));
        let f = &before.floor;
        let (i, x, y) = (0..f.tiles.len()).find_map(|i| {
            if f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || f.steps_in(i).is_some()
                || f.deck_over(i).is_some() || f.lining_at(i).is_some() || f.heaps.on(i)
                || crate::picks::shuts(f, i) || !(1.6..=2.8).contains(&(f.ceil[i] - f.ground[i]))
            { return None; }
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let gives = |b: &crate::paving::Bed| !b.beam && b.thick > 1 && b.cut == crate::paving::Cut::Flat
                && (crate::crumbs::settles_as(b.of).is_some() || gem_matter::bank::fibrous(b.of));
            (f.flags(x, y).iter().any(gives) && f.overhead(x, y).iter().any(gives))
                .then_some((i, x as f32 + 0.5, y as f32 + 0.5))
        }).expect("a generated bay with a laid floor and roof");
        let top = (f.ceil[i] + f.ground[i]) * 0.5;
        let deck = before.floor.lay_deck(i, top, Stuff::Wood, 1);
        let under = before.floor.deck_faces(deck).0;
        for (height, roof) in [(under - 0.05, false), (top + 0.05, true)] {
            let mut w = before.clone();
            let push = w.shove(x, y, BOMB_RADIUS);
            w.blast_terrain(&push, height, Default::default());
            assert!(w.floor.walls.paving_cut(i, !roof).is_empty(), "the deck shields the other surface");
            assert!(!w.floor.walls.paving_cut(i, roof).is_empty(), "the exposed surface sheds grains");
            let back = World::resume(&w.save_exact()).expect("the blast and the deck save");
            assert_eq!(back.floor.walls.paving_cut(i, roof), w.floor.walls.paving_cut(i, roof));
            assert!(back.floor.walls.paving_cut(i, !roof).is_empty());
        }
    }

    #[test]
    fn a_bomb_leaves_a_crater_across_diagonal_ground() {
        let mut w = World::above(crate::land::LAND, crate::Delver::ALL[0]);
        let f = &w.floor;
        let (x, y) = (4..f.h - 4).flat_map(|y| (4..f.w - 4).map(move |x| (x, y))).find(|&(x, y)| {
            (-1..=1).all(|dy| (-1..=1).all(|dx| {
                let (a, b) = (x + dx, y + dy);
                let i = (b * f.w + a) as usize;
                f.soil[i] == crate::land::Soil::Meadow && f.flags[i] & SOLID == 0 && f.deck_over(i).is_none()
                    && (f.ground[i] - f.ground[(y * f.w + x) as usize]).abs() < 0.1
                    && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)
                    && w.pools.tile(a, b).all(|c| w.pools.place(c).is_none())
            }))
        }).expect("open generated meadow");
        let tile = |a, b| ((y + b) * w.floor.w + x + a) as usize;
        let [middle, diagonal] = [tile(0, 0), tile(1, 1)];
        let before = [w.floor.bed(middle), w.floor.bed(diagonal)];
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let push = w.shove(x, y, BOMB_RADIUS);
        let height = w.floor.ground_at(x, y) + 0.2;
        w.blast_terrain(&push, height, Default::default());
        let after = [w.floor.bed(middle), w.floor.bed(diagonal)];
        let [deep, rim] = std::array::from_fn(|i| before[i] - after[i]);
        assert!(deep > rim && rim > 0., "the crater at {x},{y} is {deep} deep and {rim} on its diagonal");
        assert!(w.pools.tile(x as i32 + 1, y as i32 + 1).all(|c| w.pools.place(c).is_none()), "spoil should be thrown beyond the cut");
        assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Earth), "the crater leaves soil");
        let resumed = World::resume(&w.save_exact()).expect("the crater is saved");
        assert_eq!([resumed.floor.bed(middle), resumed.floor.bed(diagonal)], after);
        for world in [&w, &resumed] {
            let f = &world.floor;
            let mut varied = false;
            for (a, b) in [(0., 0.), (1., 1.)] {
                for (u, v) in [(-0.4, -0.4), (-0.4, 0.4), (0.4, -0.4), (0.4, 0.4)] {
                    let (u, v) = (x + a + u, y + b + v);
                    let top = f.bare_at(u, v);
                    varied |= (top - f.bed(f.idx(u, v))).abs() > 0.02;
                    let check = |z: f32, solid| {
                        let p = [u, v, z];
                        let point = f.stands_at(p).map(|p| p.0);
                        let scan = f.stands_in(p.map(|a| a - 0.001), p.map(|a| a + 0.001), true);
                        assert_eq!(point.is_some(), solid, "the crater surface at {p:?} is {top}");
                        assert_eq!(scan.at(p), point.as_ref(), "point and box at {p:?}");
                        assert_eq!(scan.pieces.is_empty(), !solid, "the narrow box at {p:?}");
                    };
                    check(top - 0.01, true);
                    check(top + 0.01, false);
                }
            }
            assert!(varied, "the crater test covers sloped ground");
        }
    }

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
    fn a_blast_opens_a_cut_in_real_ground() {
        let mut w = World::lab_glade(3, crate::sky::Weather { hour: 12., warm: 14., ..Default::default() });
        let (x, y) = (23.5, 32.5);
        let i = w.floor.idx(x, y);
        let old = w.floor.ground[i];
        let far = w.floor.idx(x + 4., y);
        let quiet = w.floor.ground[far];
        w.boom(x, y);
        assert!(w.floor.ground[i] < old - 0.1);
        assert_eq!(w.floor.ground[far], quiet);
        w.audit().unwrap();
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
