//! Where every place lies in the one world, and what stands in any cell of it. The country is as it is; the first floor hangs by its way
//! in under the gate, and each other by its way in under the way out of the one above, as high as it can with ground left over every
//! ceiling. Nothing is turned, and no floor comes out otherwise than it would by itself.
//!
//! Three are asked, one after another: a floor, for what somebody built there or dug out; the country, for how high it is; and
//! `layers`, for all the rest. That is a sum of the seed, so nothing is kept of the ground, and a floor keeps only what is not it.
//!
//! Cells are a quarter of a tile each way. Places are counted from the country's corner, east, south and up. Asking changes nothing.

use gem_matter::same::Alike;
use crate::bond::{Plot, TILE, plots};
use crate::land::{Soil, YARD};
use crate::layers::{self, Layers, Lies, Over};
use crate::map::{Floor, SOLID, Tile};
use crate::pieces::built_of;
use crate::places::PlaceId;
use crate::tuning::lie::*;
use std::borrow::Cow;

/// How a place lies: one of its tiles, the tile of the country over or under that, and how high its nought is, in cells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lie { by: (i32, i32), at: (i32, i32), pub nought: i32 }
crate::pack::pack!(Lie { by, at, nought });
impl Lie {
    /// A saved offset needs room for local tile coordinates in both directions.
    pub(crate) fn bounded(&self) -> bool {
        [self.by.0, self.by.1, self.at.0, self.at.1, self.nought].into_iter().all(|n| n.unsigned_abs() <= 1 << 20)
    }
    /// The country itself.
    pub const LAND: Lie = Lie { by: (0, 0), at: (0, 0), nought: 0 };
    /// The country's tile over one of its own, which may be out beyond its edge.
    pub fn over(&self, x: i32, y: i32) -> (i32, i32) { (x - self.by.0 + self.at.0, y - self.by.1 + self.at.1) }
    /// And back.
    pub fn under(&self, x: i32, y: i32) -> (i32, i32) { (x - self.at.0 + self.by.0, y - self.at.1 + self.by.1) }
    /// Where a point of the place is in the world, in tiles; and back.
    pub fn world_of(&self, p: [f32; 3]) -> [f32; 3] { [p[0] + (self.at.0 - self.by.0) as f32, p[1] + (self.at.1 - self.by.1) as f32, p[2] + self.nought as f32 / CELLS as f32] }
    pub fn local_of(&self, p: [f32; 3]) -> [f32; 3] { [p[0] - (self.at.0 - self.by.0) as f32, p[1] - (self.at.1 - self.by.1) as f32, p[2] - self.nought as f32 / CELLS as f32] }
}

/// What stands in a cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stands { /// Nothing: the sky, or the air of a place.
    Air(PlaceId), /// Somebody built it: a wall, a deck, or a roof under the sky.
    Built(PlaceId), /// Nobody did. Where that is hollow there is a cavern.
    Ground(Lies) }
impl Stands {
    pub fn open(&self) -> bool { match self { Stands::Air(_) => true, Stands::Built(_) => false, Stands::Ground(l) => l.hollow } }
}
/// As much of a column as is the same all through, from `low` up to but not with `high`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Run { pub low: i32, pub high: i32, pub is: Stands }

/// The country and as many of the floors under it as somebody has, from the top.
pub struct Whole<'a> { layers: Layers, places: Vec<(Lie, &'a Floor)>, /// The walls of each. A floor that nobody has gone into yet does not know its own.
    walls: Vec<Cow<'a, [Plot]>> }
fn walls(f: &Floor) -> Cow<'_, [Plot]> { if f.walls.plots.len() == f.tiles.len() { Cow::Borrowed(&f.walls.plots) } else { Cow::Owned(plots(f)) } }

fn tile(p: (f32, f32)) -> (i32, i32) { (p.0.floor() as i32, p.1.floor() as i32) }
fn down(h: f32) -> i32 { (h * CELLS as f32).floor() as i32 }
fn up(h: f32) -> i32 { (h * CELLS as f32).ceil() as i32 }
/// The first cell whose middle is not under that.
pub(crate) fn cell(h: f32) -> i32 { (h * CELLS as f32 - 0.5).ceil() as i32 }
fn at(f: &Floor, x: i32, y: i32) -> Option<usize> { f.inside(x, y).then(|| (y * f.w + x) as usize) }
/// Sample the ground where the centre of this geological column meets it.
pub(crate) fn column_ground(f: &Floor, i: usize, (a, b): (i32, i32)) -> f32 {
    let middle = |u: i32| (u as f32 + 0.5) / CELLS as f32;
    if f.slopes(i) || f.steps_in(i).is_some() {
        f.bare_in(i, middle(a), middle(b))
    } else if f.bore_has_pockets(i) || f.shaft_port(i, false).is_some() {
        let x = (i as i32 % f.w) as f32 + middle(a);
        let y = (i as i32 / f.w) as f32 + middle(b);
        f.shaft_port(i, false).filter(|p| p.contains(x, y)).map(|p| p.surface)
            .or_else(|| f.bore_bed_in(i, x, y)).unwrap_or_else(|| f.bed(i))
    } else { f.bed(i) }
}
/// Decks occupy space inside the air of a floor, at their current height.
fn deck(f: &Floor, i: usize) -> Option<(i32, i32)> {
    let (lo, hi) = f.deck_faces(f.deck_over(i)?);
    let (lo, hi) = (cell(lo), cell(hi));
    (lo < hi).then_some((lo, hi))
}
/// The top of what may be dug. Past the edge of the map the country goes on as it is seen from here (`afar`), and round a glade there is nothing.
fn top(land: &Floor, x: i32, y: i32, cells: fn(f32) -> i32) -> i32 {
    match at(land, x, y) { Some(i) => cells(land.bed(i)), None if land.is_country() => cells(crate::afar::height(land.seed, x, y)).larger(SEABED), None => SEABED }
}
/// From where to where somebody's work stands in a tile, in the floor's own cells: all of the wall that was laid, or, where it has been
/// struck, what is left of that over the middle of the cell.
fn work(f: &Floor, plot: &Plot, (x, y): (i32, i32), (a, b): (i32, i32)) -> Vec<(i32, i32)> {
    let Some(all) = built_of(plot).map(|(lo, hi)| (cell(lo), cell(hi))) else { return vec![] };
    let Some(w) = f.walls.at(x, y) else { return vec![all] };
    const EACH: i32 = TILE / CELLS;
    let mid = |c: i32| c * EACH + EACH / 2;
    let g = [x * TILE + mid(a), y * TILE + mid(b)];
    let first = |v: i32| (v - EACH / 2 + EACH - 1).div_euclid(EACH);
    f.walls.left(w).filter(|s| (0..2).all(|k| (s.from[k] as i32..s.to[k] as i32).contains(&g[k]))).flat_map(|s| {
        let (lo, hi) = ([g[0], g[1], s.from[2] as i32], [g[0] + 1, g[1] + 1, s.to[2] as i32]);
        f.walls.grain_sections((lo, hi)).into_iter().map(|(lo, hi)| (first(lo[2]), first(hi[2])))
    }).filter(|r| r.0 < r.1).collect()
}

/// Which samples meet holes in the laid roof. A chip between samples cannot clear a cell.
fn roof_air(f: &Floor, i: usize, (x, y): (i32, i32), (a, b): (i32, i32)) -> Vec<i32> {
    use gem_matter::GRAIN;
    let cuts = f.walls.roof_grain_cut(i);
    if cuts.is_empty() { return vec![]; }
    let middle = |tile: i32, sub: i32| tile as f32 + (sub as f32 + 0.5) / CELLS as f32;
    let (x, y) = (middle(x, a), middle(y, b));
    let grain = [x, y].map(|p| (p / GRAIN).floor() as i32);
    let first = cuts.partition_point(|g| g[..2] < grain[..]);
    let roof = f.roof_was(i);
    cuts[first..].iter().take_while(|g| g[..2] == grain).filter_map(|&[_, _, h]| {
        let low = cell(roof + h as f32 * GRAIN);
        let high = cell(roof + (h + 1) as f32 * GRAIN);
        (low < high && f.stands_at([x, y, (low as f32 + 0.5) / CELLS as f32]).is_none()).then_some(low)
    }).collect()
}

/// A shaft can land in the starting chamber when its four ledges and an exit share dry, level ground.
pub(crate) fn gate_landing(f: &Floor, x: i32, y: i32, reserved: Option<(i32, i32)>) -> bool {
    let Some(first) = at(f, x, y) else { return false };
    let room = f.room_at[f.idx(f.start.0, f.start.1)];
    room >= 0 && [(0, 0), (1, 0), (0, 1), (1, 1), crate::links::GATE_EGRESS].into_iter().all(|(a, b)| {
        let q = (x + a, y + b);
        Some(q) != reserved && at(f, q.0, q.1).is_some_and(|i| f.tiles[i] == Tile::Floor && f.room_at[i] == room
            && f.ground[i] == f.ground[first] && f.flags[i] & SOLID == 0 && f.door_at[i] < 0
            && !f.things.iter().any(|t| !t.gone && tile((t.x, t.y)) == q))
    })
}

impl<'a> Whole<'a> {
    /// Only the country, and the ground under it.
    pub fn new(seed: u32, land: &'a Floor) -> Whole<'a> { Whole { layers: Layers::new(seed), places: vec![(Lie::LAND, land)], walls: vec![walls(land)] } }
    /// One floor more, under all that are there.
    pub fn hang(&mut self, f: &'a Floor) -> Lie {
        let (over, last) = *self.places.last().expect("there is the country");
        let e = tile(last.exit);
        let gate = over.over(e.0, e.1);
        let at = if self.places.len() > 1 { gate } else { self.under_the_yard(f, gate) };
        let mut lie = Lie { by: tile(f.start), at, nought: 0 };
        lie.nought = self.hangs(f, &lie);
        self.puts(lie, f);
        lie
    }
    /// One whose lie is known.
    pub fn puts(&mut self, lie: Lie, f: &'a Floor) {
        self.places.push((lie, f));
        self.walls.push(walls(f));
    }
    pub fn places(&self) -> impl Iterator<Item = (PlaceId, Lie)> + '_ { self.places.iter().map(|p| (p.1.place, p.0)) }
    /// The first floor goes a step or two to the side if else there would be no room under the yard to fall into. The nearest that does.
    fn under_the_yard(&self, f: &Floor, gate: (i32, i32)) -> (i32, i32) {
        let mut all: Vec<(i32, i32)> = (-MOVES..=MOVES).flat_map(|b| (-MOVES..=MOVES).map(move |a| (a, b))).filter(|m| m.0 * m.0 + m.1 * m.1 <= MOVES * MOVES).collect();
        all.sort_by_key(|m| (m.0 * m.0 + m.1 * m.1, m.1, m.0));
        let dry = |m: &(i32, i32)| {
            let lie = Lie { by: tile(f.start), at: (gate.0 + m.0, gate.1 + m.1), nought: 0 };
            (YARD.1 + 1..YARD.1 + YARD.3 - 1).flat_map(|y| (YARD.0 + 1..YARD.0 + YARD.2 - 1).map(move |x| (x, y))).filter_map(|(x, y)| { let q = lie.under(x, y); at(f, q.0, q.1) })
                .filter(|i| f.tiles[*i] == Tile::Floor && f.flags[*i] & SOLID == 0 && f.room_at[*i] >= 0).count()
        };
        let mouth = self.places[0].1.gate_mouth();
        let stair = mouth.and_then(|_| f.front_stair_tile());
        let landing = |m: &(i32, i32)| {
            mouth.is_some_and(|(x, y)| {
                let lie = Lie { by: tile(f.start), at: (gate.0 + m.0, gate.1 + m.1), nought: 0 };
                let (x, y) = lie.under(x, y);
                gate_landing(f, x, y, stair)
            })
        };
        let m = all.iter().find(|m| landing(m) && dry(m) >= LANDS)
            .or_else(|| all.iter().find(|m| landing(m)))
            .or_else(|| all.iter().find(|m| dry(m) >= LANDS))
            .copied().unwrap_or((0, 0));
        (gate.0 + m.0, gate.1 + m.1)
    }
    /// The highest it may lie, with `COVER` between it and whatever is over it.
    fn hangs(&self, f: &Floor, lie: &Lie) -> i32 {
        let mut high = i32::MAX;
        for y in 0..f.h { for x in 0..f.w {
            let i = (y * f.w + x) as usize;
            if !f.tiles[i].open() { continue; }
            let (a, b) = lie.over(x, y);
            let mut low = top(self.places[0].1, a, b, down);
            for (l, o) in &self.places[1..] { let q = l.under(a, b); if let Some(i) = at(o, q.0, q.1).filter(|i| o.tiles[*i].open()) { low = low.smaller(l.nought + down(o.bed(i))); } }
            high = high.smaller(low - COVER - up(f.ceil[i]));
        } }
        high
    }

    /// What stands in a cell of the world.
    pub fn stands(&self, x: i32, y: i32, z: i32) -> Stands { self.pole(x, y).at(z) }
    /// What the ground is made of where a point of a place is, whatever the place itself has there: what comes out where somebody digs. None:
    /// that is up in the sky, or nobody has hung that place.
    pub fn ground_of(&self, place: PlaceId, p: [f32; 3]) -> Option<Lies> {
        let lie = self.places.iter().find(|q| q.1.place == place)?.0;
        let c = lie.world_of(p).map(down);
        match self.pole(c[0], c[1]).country(c[2]) { Stands::Ground(l) => Some(l), _ => None }
    }
    /// The first height at or under this on which somebody could stand: that cell is open and the one below it is not.
    pub fn footing(&self, x: i32, y: i32, z: i32) -> Option<i32> {
        let pole = self.pole(x, y);
        let mut open = pole.at(z).open();
        for z in (z - DEEP..=z).rev() {
            let under = pole.at(z - 1).open();
            if open && !under { return Some(z); }
            open = under;
        }
        None
    }
    /// Whether there is nothing but sky from there up.
    pub fn sky_over(&self, x: i32, y: i32, z: i32) -> bool {
        let (pole, sky) = (self.pole(x, y), Stands::Air(self.places[0].1.place));
        (z..pole.top.larger(z + 1)).all(|z| pole.at(z) == sky)
    }
    /// From the bottom up and without gaps. Whoever wants more than one cell of a column asks for this.
    pub fn column(&self, x: i32, y: i32, low: i32, high: i32) -> Vec<Run> {
        let pole = self.pole(x, y);
        let mut runs: Vec<Run> = vec![];
        for z in low..high {
            let is = pole.at(z);
            match runs.last_mut() { Some(r) if r.is == is => r.high = z + 1, _ => runs.push(Run { low: z, high: z + 1, is }) }
        }
        runs
    }
    /// What truly lies over a tile of a floor that hangs here, whose roof is so thick: from the upper side of that up to the first cavern,
    /// floor that somebody built, or the sky. Where the wall over a doorway is higher than the roof, from the top of that.
    pub fn lies_over(&self, place: PlaceId, tile: usize, roof: f32) -> Vec<layers::Run> {
        let k = self.places.iter().position(|p| p.1.place == place).expect("it hangs here");
        let (lie, f) = &self.places[k];
        let (a, b) = lie.over(tile as i32 % f.w, tile as i32 / f.w);
        let own = work(f, &self.walls[k][tile], (tile as i32 % f.w, tile as i32 / f.w), (CELLS / 2, CELLS / 2)).iter().map(|r| r.1).max().unwrap_or(i32::MIN);
        let pole = self.pole(a * CELLS + CELLS / 2, b * CELLS + CELLS / 2);
        let mut runs: Vec<layers::Run> = vec![];
        for z in lie.nought + up(f.ceil[tile] + roof).larger(own).. {
            let Stands::Ground(is) = pole.at(z) else { break };
            if is.hollow { break; }
            match runs.last_mut() { Some(r) if r.is == is => r.high = z + 1, _ => runs.push(layers::Run { low: z, high: z + 1, is }) }
        }
        runs
    }
    fn pole(&self, x: i32, y: i32) -> Pole<'_> {
        let (a, b) = (x.div_euclid(CELLS), y.div_euclid(CELLS));
        let sub = (x.rem_euclid(CELLS), y.rem_euclid(CELLS));
        let up = |l: &Lie, (lo, hi): (i32, i32)| (lo + l.nought, hi + l.nought);
        let mut cuts: Vec<_> = self.places.iter().zip(&self.walls).skip(1).filter_map(|((l, f), walls)| {
            let q = l.under(a, b);
            let i = at(f, q.0, q.1)?;
            let struck = f.walls.at(q.0, q.1).and(built_of(&walls[i])).map(|(lo, hi)| up(l, (cell(lo), cell(hi))));
            let built = work(f, &walls[i], q, (x.rem_euclid(CELLS), y.rem_euclid(CELLS))).into_iter()
                .chain(deck(f, i)).map(|r| up(l, r)).collect();
            let air = f.tiles[i].open().then(|| {
                let (x, y) = (q.0 as f32 + (sub.0 as f32 + 0.5) / CELLS as f32, q.1 as f32 + (sub.1 as f32 + 0.5) / CELLS as f32);
                let ceil = f.shaft_port(i, true).filter(|p| p.contains(x, y)).map_or(f.ceil[i], |p| p.surface);
                up(l, (cell(column_ground(f, i, sub)), cell(ceil)))
            });
            let roof = roof_air(f, i, q, sub).into_iter().map(|z| z + l.nought).collect();
            Some(Cut { place: f.place, built, air: [air, struck], roof })
        }).collect();
        let land = self.places[0].1;
        let surface = at(land, a, b);
        let (tall, soil, roof, built) = match surface {
            None => (top(land, a, b, cell), Soil::Rock, None, None),
            Some(i) => {
                let (ground, soil) = (cell(column_ground(land, i, sub)), land.soil[i]);
                let built = (soil == Soil::Built).then_some(ground);
                match land.tiles[i] {
                    t if !t.open() && t != Tile::Void => (cell(land.ceil[i]), soil, None, built),
                    // Under a roof there is air, and over it again the hill, or whatever somebody laid there.
                    t if t.open() && land.ceil[i] < land.over[i] => {
                        let high = if land.cap_shaped(i) {
                            let side = crate::land::CAP_SIDE;
                            let (u, v) = (a * TILE + sub.0 * side + side / 2, b * TILE + sub.1 * side + side / 2);
                            let z = land.cap_height(i, u, v).smaller(Floor::roof_top_limit(land.walls.roof_top_cut(i), u, v));
                            land.roof_was(i) + z.larger(0) as f32 * gem_matter::GRAIN
                        } else { land.over[i] };
                        (cell(high), soil, Some((ground, cell(land.ceil[i]), ground)), built)
                    }
                    _ => (ground, soil, None, built),
                }
            }
        };
        let mut top = tall;
        if let Some(plot) = surface.map(|i| &self.walls[0][i])
            && let Some((lo, hi)) = built_of(plot) {
            let mut laid = work(land, plot, (a, b), (x.rem_euclid(CELLS), y.rem_euclid(CELLS)));
            // Kept walls already include every surviving coping block in their saved courses.
            if land.walls.at(a, b).is_none() {
                let mid = |c: i32| (c as f32 + 0.5) / CELLS as f32;
                if let Some((lo, hi)) = land.cap_at(mid(x), mid(y)) { laid.push((cell(lo), cell(hi))); }
            }
            for &(_, high) in &laid { top = top.larger(high); }
            // The original plot stays carved out. Where a stone came out there is air.
            cuts.push(Cut { place: land.place, built: laid, air: [None, Some((cell(lo), cell(hi)))], roof: vec![] });
        }
        if let Some(slab) = surface.and_then(|i| deck(land, i)) {
            cuts.push(Cut { place: land.place, built: vec![slab], air: [None, None], roof: vec![] });
        }
        if let Some(i) = surface {
            let roof = roof_air(land, i, (a, b), sub);
            if !roof.is_empty() { cuts.push(Cut { place: land.place, built: vec![], air: [None, None], roof }); }
        }
        let backing = surface.is_some_and(|i| land.yard_backing(i));
        let layers = if backing { land.layers.get_or_init(|| Layers::new(land.seed)) } else { &self.layers };
        Pole { land: land.place, cuts, tall, soil, roof, built, top, backing, ground: layers.over(x, y) }
    }
}

/// What a floor has of a column: from where to where there is something somebody built, and from where to where it is open. The second
/// is the wall that was there before it was struck: what is out of it is air, and not the rock it was built into.
struct Cut { place: PlaceId, built: Vec<(i32, i32)>, air: [Option<(i32, i32)>; 2], roof: Vec<i32> }

/// All that is the same up and down a column of the world.
struct Pole<'a> { land: PlaceId, /// What each floor that is there has of it.
    cuts: Vec<Cut>, /// How high the country stands and of what soil; where there is a roof, the ground under it, the roof, and the top of what may be dug there.
    tall: i32, soil: Soil, roof: Option<(i32, i32, i32)>, /// Whatever stands over that and is not rock was put there.
    built: Option<i32>, /// From here up all is sky.
    top: i32, /// Old ground datum stays fixed beneath the courtyard after the paving is cleared.
    backing: bool, ground: Over<'a> }
impl Pole<'_> {
    fn at(&self, z: i32) -> Stands {
        let has = |r: &(i32, i32)| (r.0..r.1).contains(&z);
        for c in &self.cuts {
            if c.built.iter().any(has) { return Stands::Built(c.place); }
            if c.air.iter().flatten().any(has) || c.roof.contains(&z) { return Stands::Air(c.place); }
        }
        let ground = self.country(z);
        // Where a cavern meets the underside of a walkable floor, its paving still supports
        // the player. Keep the underlying geology intact for the material a pick will find.
        if matches!(ground, Stands::Ground(g) if g.hollow)
            && let Some(c) = self.cuts.iter().find(|c| c.air[0].is_some_and(|(lo, _)| lo - 1 == z)) {
            return Stands::Built(c.place);
        }
        ground
    }
    fn country(&self, z: i32) -> Stands {
        let sky = Stands::Air(self.land);
        let tall = match self.roof {
            Some((ground, ceil, _)) if (ground..ceil).contains(&z) => return sky,
            Some((ground, _, top)) if z < ground => top,
            _ => self.tall,
        };
        if z >= tall { return sky; }
        if self.built.is_some_and(|b| z >= b) { return Stands::Built(self.land); }
        let (datum, soil) = if self.backing { (crate::land::YARD_BACKING_TOP, Soil::Built) } else { (tall * (64 / CELLS), self.soil) };
        self.ground.under(z, datum, soil).map_or(sky, Stands::Ground)
    }
}

#[test]
fn a_chipped_wall_leaves_air_in_the_world_column() {
    use crate::{World, building::Chip};
    let mut w = World::lab_land(crate::land::LAND);
    let (x, y) = (47, 48);
    let (a, b, z) = (x * CELLS + CELLS - 1, y * CELLS + 1, (crate::land::YARD_H as i32 + 1) * CELLS);
    let at = [a, b, z].map(|v| (v as f32 + 0.5) / CELLS as f32);
    let query = |f: &Floor| Whole::new(f.seed, f).stands(a, b, z);
    assert_eq!(query(&w.floor), Stands::Built(w.floor.place));
    assert!(w.floor.stands_at(at).is_some());
    let chip = Chip { side: 0, along: (1.5 / CELLS as f32), h: at[2], r: 0.18 };
    assert!(w.wall_grains(x, y, chip).iter().sum::<u32>() > 0);
    assert!(w.floor.stands_at(at).is_none());
    assert_eq!(query(&w.floor), Stands::Air(w.floor.place));
    assert_eq!(Whole::new(w.floor.seed, &w.floor).stands(a - 1, b, z), Stands::Built(w.floor.place));
}

#[test]
fn a_saved_roof_chip_leaves_air_at_the_world_sample() {
    use crate::{Delver, World, land::{LAND, Spot}};
    use gem_matter::GRAIN;
    let land = Floor::land(LAND);
    let yard = World::above(LAND, Delver::ALL[0]);
    let cave = World::lab_on(Floor::generate(0, 2, Default::default()));
    let middle = |n: i32| (n as f32 + 0.5) / CELLS as f32;
    for mut w in [yard, cave] {
        let f = &w.floor;
        let mut whole = Whole::new(w.seed, if f.is_land() { f } else { &land });
        let lie = if f.is_land() { Lie::LAND } else { whole.hang(f) };
        let regular = |[u, v, z]: [i32; 3]| {
            let (x, y) = lie.over(u.div_euclid(CELLS), v.div_euclid(CELLS));
            [x * CELLS + u.rem_euclid(CELLS), y * CELLS + v.rem_euclid(CELLS), z + lie.nought]
        };
        let survey = |whole: &Whole<'_>, point| {
            let [x, y, z] = regular(point);
            whole.stands(x, y, z)
        };
        let (i, sample, beside, grain) = (0..f.tiles.len()).find_map(|i| {
            if f.room_at[i] < 0 || f.is_land() && (f.room_at[i] != Spot::Gate as i16 || !f.cap_shaped(i)) { return None; }
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let roof = f.roof_was(i);
            for cap in f.roof_pieces(x, y) {
                for z in cell(cap.from[2].larger(roof))..cell(cap.to[2]) {
                    for v in y * CELLS..(y + 1) * CELLS { for u in x * CELLS..(x + 1) * CELLS - 1 {
                        let (sample, beside) = ([u, v, z], [u + 1, v, z]);
                        let p = sample.map(middle);
                        if !cap.holds(p) || f.stands_at(beside.map(middle)).is_none() || survey(&whole, sample).open() || survey(&whole, beside).open() { continue; }
                        let [a, b] = [p[0], p[1]].map(|m| (m / GRAIN).floor() as i32);
                        let h = ((p[2] - roof) / GRAIN).floor() as i32;
                        if !(cell(roof + h as f32 * GRAIN)..cell(roof + (h + 1) as f32 * GRAIN)).contains(&z) { continue; }
                        return Some((i, sample, beside, [a, b, h]));
                    } }
                }
            }
            None
        }).unwrap_or_else(|| panic!("seed {}, depth {}: a generated cap with an adjacent solid world sample", w.seed, f.depth));
        assert!(f.stands_at(sample.map(middle)).is_some());
        assert!(w.floor.walls.roof_grain_remove(i, grain));
        let w = World::resume(&w.save_exact()).expect("the exact roof chip survives a save");
        let f = &w.floor;
        assert!(f.stands_at(sample.map(middle)).is_none());
        assert!(f.stands_at(beside.map(middle)).is_some());
        let mut whole = Whole::new(w.seed, if f.is_land() { f } else { &land });
        if !f.is_land() { whole.puts(lie, f); }
        assert_eq!(survey(&whole, sample), Stands::Air(f.place));
        assert!(!survey(&whole, beside).open());
    }
}

#[test]
fn a_chip_takes_individual_grains_on_both_sides_of_a_tile_edge() {
    use crate::{World, building::Chip};
    use gem_matter::GRAIN;
    let mut w = World::above(crate::land::LAND, crate::Delver::ALL[0]);
    let (x, y) = (47, 48);
    let h = crate::land::YARD_H + 1.125;
    let near = [x as f32 + 0.875, y as f32 + GRAIN * 0.5, h];
    let across = [near[0], y as f32 - GRAIN * 0.5, h];
    let beside = [near[0], y as f32 - 0.5, h];
    for at in [near, across, beside] { assert!(w.floor.stands_at(at).is_some(), "{at:?} starts filled"); }
    let chip = Chip { side: 0, along: GRAIN * 0.5, h, r: 0.18 };
    w.wall_grains(x, y, chip);
    assert!(w.floor.stands_at(near).is_none());
    assert!(w.floor.stands_at(across).is_none(), "the tile boundary stops a cut at {across:?}");
    assert!(w.floor.stands_at(beside).is_some(), "uncut grains in the same stone stay in place");
    let back = World::resume(&w.save_exact()).unwrap();
    assert!(back.floor.stands_at(across).is_none());
    assert!(back.floor.stands_at(beside).is_some());
}
