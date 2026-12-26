//! The place above: one floor like any other, with the sky for a ceiling. It is drawn by hand and roughened by its seed, so it is
//! the same country every time somebody comes up. Floors under it are numbered from 1; this is number 0.
//!
//! What is different about a floor with a sky, all of it in `Floor`: over an open tile `ceil` is `SKY`; a solid tile has a top,
//! which is its `ceil`; a roofed tile under a hill has the hill's top in `over`; and `soil` says what the ground is.
//! Heights are for the eye, as they are below: feet and sight go by the tiles.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::building::Weak;
use crate::country::{self, on_shelf};
use crate::map::*;
use crate::ravine;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{building::WALL_STANDS, lie::{CELLS, LEAST, SEABED, SHALLOW}};
use gem_matter::Stuff;
use std::f32::consts::FRAC_PI_2;

/// The ceiling where there is none.
pub const SKY: f32 = 99.;
/// How high the sea stands. Beyond the shore there is nothing but it.
pub const SEA: f32 = -1.5;
/// The most the ground rises from one tile to the next, where feet go.
pub const SLOPE: f32 = crate::heights::CLIMB;
/// And the most that is made so.
const EASY: f32 = 0.38;
/// The highest and lowest anything of the land can be: to that height the sun is followed.
pub const LOWEST: f32 = -1.75;
pub const HIGHEST: f32 = 24.;
/// About where the lanterns stand along the southern road: each comes to the nearest free place beside it.
const LANTERNS: [(f32, f32); 2] = [(74.5, 70.), (84.5, 69.)];
/// Which country it is. There is one.
pub const LAND: u32 = 61;

/// What the ground is made of, roughly: for what grows there, how it sounds, and what it looks like.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[repr(u8)]
pub enum Soil { /// Laid by somebody: paving, walls, everything underground.
    #[default] Built, Meadow, Wood, Shore, Rock, Marsh, Path, /// Turned by somebody, to grow something in.
    Bed }
crate::pack::pack_enum!(Soil { Built, Meadow, Wood, Shore, Rock, Marsh, Path, Bed });

/// Places with names, which are the land's rooms in this order. A room's number is its name for whoever writes something down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Spot { Yard, Gate, Meadow, Wood, Foothills, Lake, Village, Marsh, Cave, Store }
impl Spot { pub const ALL: [Spot; 10] = { use Spot::*; [Yard, Gate, Meadow, Wood, Foothills, Lake, Village, Marsh, Cave, Store] }; }

pub const W: i32 = 112;
pub const H: i32 = 96;
/// The yard inside its walls: x, y, width, depth; and how high it lies.
pub const YARD: (i32, i32, i32, i32) = (48, 44, 16, 13);
pub const YARD_H: f32 = 3.;
/// And how high the old tower stands: nobody gets higher.
pub const TOWER_H: f32 = 8.5;
/// What lies in heaps in the yard: the smith's sand, gravel for the paths, and what came down with the wall. How much is in full cells.
pub const HEAPS: [(Stuff, f32, f32, f32); 3] = [(Stuff::Sand, 62.8, 45.2, 14.), (Stuff::Gravel, 48.7, 49.6, 11.), (Stuff::Earth, 51.6, 55.6, 16.)];
/// A barrel of it stands beside the fire next to the anvil.
const SAND_BY: (f32, f32) = (60.5, 45.5);
/// Where somebody stands who begins here, looking at the way down.
pub const START: (f32, f32) = (56., 53.5);
/// In front of each way down, by `Thing::n` of its stair.
pub const WAYS: [(f32, f32); 3] = [(56., 41.), (94., 23.), (91.5, 69.5)];
/// The way into the cave, for tests and tools.
pub const CAVE_MOUTH: (f32, f32) = (93.5, 33.5);
/// The cracked stones in the yard's west wall; the crates in the gap in the south one; the statue in the east one.
pub const CRACKED: [(i32, i32); 2] = [(47, 49), (47, 50)];
pub const STACKED: [(f32, f32); 2] = [(60.5, 57.5), (61.5, 57.5)];
pub const STATUE: (f32, f32) = (64.5, 52.5);

/// How far the top of water lies under the ground it is in.
pub const SUNK: f32 = 0.12;

/// How high a sloping tile is at a point of it, 0 to 1 each way, from its corners: north-west, north-east, south-west, south-east.
/// Two flat halves, split as the renderer splits them, so that feet are where the eye sees them.
pub fn rise(c: [f32; 4], u: f32, v: f32) -> f32 {
    if u + v <= 1. { c[0] + (c[1] - c[0]) * u + (c[2] - c[0]) * v } else { c[3] + (c[2] - c[3]) * (1. - u) + (c[1] - c[3]) * (1. - v) }
}
impl Floor {
    /// Whether it is the country with its lake and its sea, and not a glade cut out for the lab.
    pub fn is_country(&self) -> bool { self.is_land() && (self.w, self.h) == (W, H) }
    /// How high the water stands in a tile where it lies still: a pool, the lake, the sea. What runs says that itself (`Reach::z`).
    pub fn water_at(&self, i: usize) -> Option<f32> {
        match self.tiles[i] { Tile::Water => Some(self.ground[i] - SUNK), Tile::Void if self.is_country() => Some(SEA), _ => None }
    }
    /// How high the firm ground is in a tile, under whatever water stands there. `ground` is how high feet go, and those wade.
    pub fn bed(&self, i: usize) -> f32 {
        let Some(top) = self.water_at(i) else { return self.ground[i] };
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        let lie = Lie { seed: self.seed };
        if self.tiles[i] == Tile::Void { return lie.ground(x, y).clamp(SEABED as f32 / CELLS as f32, top - LEAST); }
        let lake = if self.is_country() { lie.lake(x, y) } else { 1. };
        top - if lake < 1. { country::depth(lake) } else { SHALLOW - SUNK }
    }
    /// Open ground that nobody has levelled: it runs from corner to corner. All else is as flat as its tile. Whoever wants a slope
    /// below ground says what the ground there is, as up here: a floor without `soil` has none.
    pub fn slopes(&self, i: usize) -> bool { self.tiles[i] == Tile::Floor && self.soil.get(i).is_some_and(|s| *s != Soil::Built) }
    /// How high the ground of tile `i` is at its corner `x`, `y`: with those of the four round it that can be walked to
    /// from it, and what is level has the say. Across an edge there is another height.
    fn meets(&self, i: usize, x: i32, y: i32) -> f32 {
        // Round the corner, each beside the next.
        let at = [(x - 1, y - 1), (x, y - 1), (x, y), (x - 1, y)].map(|(a, b)| if a < 0 || b < 0 || a >= self.w || b >= self.h { usize::MAX } else { (b * self.w + a) as usize });
        let open = |k: usize| at[k] != usize::MAX && self.tiles[at[k]].open();
        let foot = |k: usize| self.ground[at[k]] - if self.tiles[at[k]] == Tile::Water { SUNK } else { 0. };
        let mut with = [0, 1, 2, 3].map(|k| at[k] == i);
        for _ in 0..3 { for k in 0..4 { let n = (k + 1) % 4; if with[k] != with[n] && open(k) && open(n) && (self.ground[at[k]] - self.ground[at[n]]).abs() <= SLOPE + 0.01 { (with[k], with[n]) = (true, true); } } }
        let mean = |level: bool| { let (sum, n) = (0..4).filter(|&k| with[k] && self.slopes(at[k]) != level).fold((0., 0.), |(s, n), k| (s + foot(k), n + 1.)); (n > 0.).then_some(sum / n) };
        mean(true).or(mean(false)).unwrap_or(self.ground[i])
    }
    /// How high the ground is at the north-west corner of a tile.
    pub fn corner(&self, x: i32, y: i32) -> f32 {
        // Anything open there will do to begin from, for whoever stands on no tile in particular.
        [(x, y), (x - 1, y), (x, y - 1), (x - 1, y - 1)].into_iter().filter(|p| p.0 >= 0 && p.1 >= 0 && p.0 < self.w && p.1 < self.h).map(|p| (p.1 * self.w + p.0) as usize)
            .find(|&i| self.tiles[i].open()).map_or(SEA, |i| self.meets(i, x, y))
    }
    /// The four corners of a tile that `slopes`, in the order `rise` wants them.
    pub fn corners(&self, x: i32, y: i32) -> [f32; 4] { let i = (y * self.w + x) as usize; [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(a, b)| self.meets(i, a, b)) }
}

pub(crate) fn dice(seed: u32, x: i32, y: i32) -> f32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}
/// Smooth, 0 to 1, with lumps `size` tiles across.
pub(crate) fn lumps(seed: u32, x: i32, y: i32, size: f32) -> f32 {
    let (x, y) = (x as f32 / size, y as f32 / size);
    let (i, j) = (x.floor(), y.floor());
    let s = |v: f32| v * v * (3. - 2. * v);
    let (u, v) = (s(x - i), s(y - j));
    let at = |a: i32, b: i32| dice(seed, i as i32 + a, j as i32 + b);
    (at(0, 0) * (1. - u) + at(1, 0) * u) * (1. - v) + (at(0, 1) * (1. - u) + at(1, 1) * u) * v
}
pub(crate) fn smooth(k: f32) -> f32 { let k = k.clamp(0., 1.); k * k * (3. - 2. * k) }

/// The shape of the country before anybody built on it.
struct Lie { seed: u32 }
impl Lie {
    /// Tiles from the sea, about; below 0 it is sea.
    fn inland(&self, x: i32, y: i32) -> f32 {
        let wob = (lumps(self.seed ^ 1, x, y, 13.) - 0.5) * 9.;
        (H as f32 - 11. - y as f32 + wob).smaller(W as f32 - 8. - x as f32 + wob * 0.6)
    }
    /// How far out from the middle of the lake: 1 is its edge.
    fn lake(&self, x: i32, y: i32) -> f32 {
        let isle = country::ISLE;
        if (x as f32 + 0.5 - isle.0).hypotenuse(y as f32 + 0.5 - isle.1) < isle.2 { return 1.05; }
        ((x as f32 - 86.) / 11.5).hypotenuse((y as f32 - 45.) / 9.) + (lumps(self.seed ^ 2, x, y, 6.) - 0.5) * 0.3
    }
    /// Rock too steep to walk on, and how high it stands.
    fn crag(&self, x: i32, y: i32) -> Option<f32> {
        // Falling water keeps its shelf and its basin open, and the ravine its floor.
        if on_shelf(x, y) || (74..=79).contains(&x) && (15..=22).contains(&y) || ravine::floor(x, y).is_some() { return None; }
        let rough = lumps(self.seed ^ 3, x, y, 5.);
        let (fx, fy) = (x as f32, y as f32);
        let mut top: Option<f32> = None;
        // The mountain's foot to the north and the west; the sea has the other two sides.
        let rim = (9. + rough * 5. - fy).larger(5. + rough * 4. - fx);
        // In the north-east it runs down to the cave's crag, with no way between them that ends nowhere.
        let rim = if x > 84 { rim.larger(17. + rough * 2. - fy) } else { rim };
        if rim > 0. { top = Some(1.2 + rim * 0.8 + 3.4 * lumps(self.seed ^ 11, x, y, 7.)); }
        // Middle, half-widths, height: each hides one part of the country from another, and can be known again.
        for (cx, cy, rx, ry, h) in [(31., 31., 10., 3.5, 3.4), (94., 22., 12., 10., 4.6), (24., 68., 8., 3.5, 3.), (71.5, 27., 1.7, 4., 1.8), (71., 13., 4.2, 3.6, 4.4), (83., 13., 4.2, 3.4, 5.), (45., 14., 3., 3., 5.2), (47., 23., 8.4, 6.6, 3.2), (42., 61.5, 4., 5.2, 2.6)] {
            let d = ((fx - cx) / rx).hypotenuse((fy - cy) / ry) + (rough - 0.5) * 0.5;
            if d < 1. { top = Some(top.unwrap_or(0.).larger(h * (0.4 + 0.75 * smooth((1. - d) * 1.6)))); }
        }
        top.map(|t| ((t + rough * 0.8 + dice(self.seed ^ 4, x, y) * 0.4) * 4.).round() / 4.)
    }
    fn ground(&self, x: i32, y: i32) -> f32 { country::height(self.seed, x, y, self.lake(x, y), self.inland(x, y)) }
    fn spot(&self, x: i32, y: i32) -> Spot {
        let (x, y) = (x + ((lumps(self.seed ^ 6, x, y, 7.) - 0.5) * 7.) as i32, y + ((lumps(self.seed ^ 7, x, y, 7.) - 0.5) * 7.) as i32);
        if y < 33 { Spot::Foothills } else if x < 42 { Spot::Wood } else if x > 70 && y < 59 { Spot::Lake } else if x > 73 && y < 82 { Spot::Village } else if y > 68 && x > 50 { Spot::Marsh } else { Spot::Meadow }
    }
}

impl Floor {
    /// The country over the dungeon.
    pub fn land(seed: u32) -> Floor {
        let lie = Lie { seed };
        let room = |s: Spot| {
            let (kind, biome, name) = match s {
                Spot::Yard => (RoomKind::Start, Biome::Stone, "The Yard"), Spot::Gate => (RoomKind::Exit, Biome::Stone, "The Gate"), Spot::Meadow => (RoomKind::Normal, Biome::Moss, "The Meadow"),
                Spot::Wood => (RoomKind::Normal, Biome::Moss, "The Wood"), Spot::Foothills => (RoomKind::Normal, Biome::Stone, "The Foothills"), Spot::Lake => (RoomKind::Normal, Biome::Cistern, "The Lake"),
                Spot::Village => (RoomKind::Normal, Biome::Timber, "The Old Village"), Spot::Marsh => (RoomKind::Normal, Biome::Moss, "The Shore"), Spot::Cave => (RoomKind::Normal, Biome::Cistern, "The Cave"), Spot::Store => (RoomKind::Normal, Biome::Timber, "The Lean-to"),
            };
            Room { id: s as usize, kind, cx: 0, cy: 0, x: 0, y: 0, w: 0, h: 0, dist: s as i32, biome, links: vec![], name, visited: false, charted: false, marked: false, felt: false }
        };
        let mut f = blank(seed, 0, W, H, Spot::ALL.map(room).to_vec());
        let n = (W * H) as usize;
        (f.over, f.soil, f.toll) = (vec![0.; n], vec![Soil::Built; n], 0);
        f.ceil.fill(SKY);
        for y in 0..H { for x in 0..W {
            let i = (y * W + x) as usize;
            f.ground[i] = lie.ground(x, y).larger(LOWEST);
            if x == 0 || y == 0 || x == W - 1 || y == H - 1 || lie.inland(x, y) < 0. && lie.crag(x, y).is_none() {
                // Out to sea, where nothing is drawn but the sea itself. It can be looked across.
                (f.tiles[i], f.flags[i], f.ground[i], f.ceil[i]) = (Tile::Void, SOLID, SEA, SEA);
                continue;
            }
            if on_shelf(x, y) {
                // Rock with water over it, and behind where that falls a hollow.
                let top = f.ground[i];
                if country::behind(x, y) { f.plot(x, y, Spot::Foothills, country::BEHIND_H, country::BEHIND_H + 2.4); (f.over[i], f.soil[i]) = (top, Soil::Rock); } else { f.wall(x, y, country::BEHIND_H, top); f.soil[i] = Soil::Rock; }
                continue;
            }
            if let Some(top) = lie.crag(x, y) {
                (f.tiles[i], f.flags[i], f.soil[i]) = (Tile::Wall, SOLID | OPAQUE, Soil::Rock);
                f.ceil[i] = (f.ground[i].larger(0.) + top).smaller(HIGHEST);
                continue;
            }
            let spot = lie.spot(x, y);
            (f.tiles[i], f.room_at[i]) = (Tile::Floor, spot as i16);
            let lake = lie.lake(x, y);
            if lake < 1. { f.tiles[i] = Tile::Water; f.ground[i] = -0.45; if lake < 0.72 { f.flags[i] = SOLID; } }
            f.soil[i] = if lake < 1.12 || lie.inland(x, y) < 5. { Soil::Shore } else if lumps(seed ^ 8, x, y, 4.) > 0.78 && spot == Spot::Foothills { Soil::Rock } else { match spot { Spot::Wood => Soil::Wood, Spot::Marsh if lumps(seed ^ 9, x, y, 6.) > 0.45 => Soil::Marsh, Spot::Foothills if y < 22 => Soil::Rock, _ => Soil::Meadow } };
        } }
        f.bare_ravine();
        f.build_yard();
        f.build_cave();
        f.cover();
        f.build_village();
        f.build_tower();
        f.roads();
        f.heap_earth();
        f.lay_gardens();
        f.wash_and_wear();
        f.settle();
        let (x, y) = country::STREAM[0];
        f.springs.push(crate::stream::Spring { x: x as i32 - 1, y: y as i32, wide: 2, high: None });
        f.furnish();
        f.strew();
        f.plant_gardens();
        f.plant_land(seed);
        f.light_roads();
        f.add_thing(ThingKind::Barrel, SAND_BY.0, SAND_BY.1, Spot::Yard as usize).n = crate::props::barrel_of(Stuff::Sand);
        // One can fall into the ravine, and nowhere else is it steeper than feet climb.
        f.tall = true;
        f.start = START;
        (f.exit, f.exit_room) = (WAYS[0], Spot::Gate as usize);
        f.measure();
        f
    }

    pub(crate) fn plot(&mut self, x: i32, y: i32, spot: Spot, ground: f32, ceil: f32) {
        let i = (y * self.w + x) as usize;
        // What was over it stays over it.
        if ceil < SKY { self.over[i] = if self.tiles[i].open() { ceil + 0.75 } else { self.ceil[i].larger(ceil + 0.5) }; }
        (self.tiles[i], self.flags[i], self.room_at[i], self.ground[i], self.ceil[i], self.soil[i]) = (Tile::Floor, 0, spot as i16, ground, ceil, Soil::Built);
    }
    pub(crate) fn wall(&mut self, x: i32, y: i32, ground: f32, top: f32) {
        let i = (y * self.w + x) as usize;
        (self.tiles[i], self.flags[i], self.room_at[i], self.ground[i], self.ceil[i], self.over[i], self.soil[i]) = (Tile::Wall, SOLID | OPAQUE, -1, ground, top, 0., Soil::Built);
    }

    /// Walls higher than a head, the gatehouse over the way down, and a lean-to against the outside.
    fn build_yard(&mut self) {
        let (x0, y0, w, h) = YARD;
        let g = YARD_H;
        for y in y0 - 1..=y0 + h { for x in x0 - 1..=x0 + w {
            if x < x0 || y < y0 || x == x0 + w || y == y0 + h { self.wall(x, y, g - 1., g + 2.75); } else { self.plot(x, y, Spot::Yard, g, SKY); }
        } }
        for y in y0 - 2..=y0 + h + 1 { for x in x0 - 2..=x0 + w + 1 { if crate::earth::walled(x, y) { self.wall(x, y, g - 1., g + crate::earth::top(self.seed, x, y)); } } }
        for y in y0 - 7..y0 { for x in 51..=60 {
            let tower = !(53..=58).contains(&x);
            if (54..=57).contains(&x) && y > y0 - 5 { self.plot(x, y, Spot::Gate, g, g + 3.); self.over[(y * self.w + x) as usize] = g + 4.; } else { self.wall(x, y, g - 1., g + if tower { 4.75 } else { 4. }); }
        } }
        // Where stores were handed through. It was roofed over, and the way round behind it was never shut.
        for x in 59..=62 { for y in 57..=60 {
            if y == 57 && !(60..=61).contains(&x) { continue; }
            self.plot(x, y, Spot::Store, g, g + 2.6);
        } }
        for (x, y) in [(63, 58), (63, 59), (63, 60), (63, 61), (62, 61), (61, 61), (60, 61), (59, 61), (58, 58), (58, 59), (58, 61)] { self.wall(x, y, g - 1., g + 3.); }
        // A niche right through the wall, for somebody of stone.
        self.plot(STATUE.0 as i32, STATUE.1 as i32, Spot::Yard, g, g + 2.5);
        self.over[STATUE.1 as usize * W as usize + STATUE.0 as usize] = g + 3.25;
    }

    /// Stone lies open on the floor of the ravine, and here and there along its edges.
    fn bare_ravine(&mut self) {
        for y in 1..H - 1 { for x in 1..W - 1 {
            let i = (y * W + x) as usize;
            if !self.tiles[i].open() { continue; }
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| ravine::breaks((x, y), (x + d.0, y + d.1)));
            let k = lumps(self.seed ^ 16, x, y, 3.);
            let bare = if ravine::floor(x, y).is_some() { edge || k > 0.4 } else { edge && k > 0.5 };
            if bare { self.soil[i] = Soil::Rock; }
        } }
    }

    /// Under the eastern crag, from the lake's shore to the other way down.
    fn build_cave(&mut self) {
        for (x, y, r) in [(93, 34, 1), (93, 32, 1), (93, 30, 1), (94, 28, 2), (95, 26, 3), (94, 24, 3), (90, 26, 2), (98, 24, 2)] {
            for b in -r..=r { for a in -r..=r {
                if a * a + b * b > r * r + 1 { continue; }
                let i = ((y + b) * W + x + a) as usize;
                if self.tiles[i].open() && self.ceil[i] < SKY || self.tiles[i].open() && y + b > 30 { continue; }
                self.plot(x + a, y + b, Spot::Cave, 0., 2.6 + if r > 2 { 0.75 } else { 0. });
                self.soil[i] = Soil::Rock;
            } }
        }
    }

    /// No hollow in rock is seen into from above: what stands round it is higher than its roof, and so is what lies on that.
    fn cover(&mut self) {
        const OVER: f32 = 1.4;
        for y in 1..self.h - 1 { for x in 1..self.w - 1 {
            let i = (y * self.w + x) as usize;
            if !self.tiles[i].open() || self.ceil[i] >= SKY || self.soil[i] != Soil::Rock { continue; }
            let least = self.ceil[i] + OVER;
            self.over[i] = self.over[i].larger(least);
            for b in -1..=1 { for a in -1..=1 { let j = ((y + b) * self.w + x + a) as usize; if self.tiles[j] == Tile::Wall && self.soil[j] == Soil::Rock { self.ceil[j] = self.ceil[j].larger(least); } } }
        } }
    }

    /// Stones of a house that was: its wall, higher in the corners, with what fell out of it.
    fn ruin(&mut self, x: i32, y: i32, top: f32) {
        let i = (y * self.w + x) as usize;
        if !self.tiles[i].open() || self.ceil[i] < SKY { return; }
        let g = self.ground[i];
        self.wall(x, y, (g - 0.5).larger(LOWEST), (g + top).smaller(HIGHEST));
    }
    /// Where people lived before there was a yard. One house still has its cellar, and the cellar had a floor.
    fn build_village(&mut self) {
        let mut rng = dice_for("village");
        // Left, top, width, depth, and where its door was, counted along the south side.
        for (k, (x0, y0, w, h, door)) in [(88, 67, 7, 6, 2), (79, 70, 6, 6, 3), (81, 79, 6, 5, 2), (90, 76, 6, 5, 3)].into_iter().enumerate() {
            let low = (y0..y0 + h).flat_map(|y| (x0..x0 + w).map(move |x| (y * W + x) as usize)).filter(|&i| self.tiles[i].open()).fold(f32::MAX, |g, i| g.smaller(self.ground[i]));
            for y in y0..y0 + h { for x in x0..x0 + w {
                let i = (y * self.w + x) as usize;
                if !self.tiles[i].open() { continue; }
                self.ground[i] = low;
                let (side, end) = (x == x0 || x == x0 + w - 1, y == y0 || y == y0 + h - 1);
                if !side && !end { self.soil[i] = Soil::Built; self.room_at[i] = Spot::Village as i16; continue; }
                if y == y0 + h - 1 && x - x0 == door { self.soil[i] = Soil::Path; continue; }
                // The cellar's wall stands; of the others there is more or less.
                let whole = k == 0 && y == y0;
                if !whole && !(side && end) && rng.chance(0.22) { self.soil[i] = Soil::Built; continue; }
                let top = if side && end || whole { 2.8 } else { 0.9 + 0.5 * rng.int(0, 3) as f32 };
                self.ruin(x, y, top);
            } }
        }
        // Earth held up by stones, with a way down between them.
        for (from, to, y) in country::TERRACE { for x in from..=to {
            let i = (y * self.w + x) as usize;
            if country::STEPS.contains(&x) || !self.tiles[i].open() || self.soil[i] == Soil::Built { continue; }
            let up = self.ground[i - W as usize];
            self.wall(x, y, self.ground[i], up + 0.15 + 0.2 * dice(self.seed ^ 15, x, y));
            self.soil[i] = Soil::Rock;
        } }
    }
    /// A round tower on the high ground, that can be seen from nearly everywhere and is always north.
    fn build_tower(&mut self) {
        for y in 12..=22 { for x in 51..=61 {
            let d = (x as f32 - 56.).hypotenuse(y as f32 - 17.);
            let i = (y * self.w + x) as usize;
            if d >= 4.6 { continue; }
            if !self.tiles[i].open() { self.plot(x, y, Spot::Foothills, TOWER_H, SKY); }
            self.ground[i] = TOWER_H;
            self.soil[i] = Soil::Built;
            // Its door looks at the yard.
            if d >= 3.6 && !(x == 56 && y > 17) { self.ruin(x, y, if x < 55 && y < 16 { 2. } else { 9. }); }
        } }
    }
    /// Trodden ways from one place to the next. Nobody walks them now, and they still go where they went.
    fn roads(&mut self) {
        let roads: [&[(f32, f32)]; 4] = [&[(56., 22.), (55., 29.), (47., 36.), (44., 43.), (43.5, 50.), (46., 59.), (55., 61.), (58., 63.), (66., 62.), (71., 69.), (79., 68.5), (86., 71.), (86.5, 73.5), (91., 73.5)], &[(86.5, 73.5), (87., 78.), (91., 82.)], &[(66., 62.), (69., 55.), (71., 46.), (72., 38.), (80., 34.), (93.5, 35.5)], &[(43.5, 50.), (34., 51.), (24., 47.), (14., 50.)]];
        for (a, b) in roads.iter().flat_map(|r| r.windows(2)).map(|p| (p[0], p[1])) {
            let n = ((b.0 - a.0).hypotenuse(b.1 - a.1) * 3.) as i32;
            for k in 0..=n {
                let t = k as f32 / n as f32;
                let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                let off = (lumps(self.seed ^ 10, x as i32, y as i32, 5.) - 0.5) * 2.4;
                for (dx, dy) in [(0., 0.), (0.6, 0.6)] {
                    let (x, y) = (x + off + dx, y + off * 0.6 + dy);
                    let y = y + crate::earth::round(self.seed, x.floor() as i32, y.floor() as i32) as f32;
                    // On the side of a bank there is room for one behind the other, and turf has taken some of that.
                    if crate::earth::regrown(self.seed, x.floor() as i32, y.floor() as i32, dx > 0.) { continue; }
                    let i = self.idx(x, y);
                    if self.tiles[i] == Tile::Floor && self.ceil[i] >= SKY && self.soil[i] != Soil::Built { self.soil[i] = Soil::Path; }
                }
            }
        }
    }

    /// Nowhere feet go is steeper than `SLOPE`, but where the ground is meant to break off: high ground comes down to meet low. Then what stands in it reaches down to it.
    fn settle(&mut self) {
        let w = self.w as usize;
        let at = |i: usize| ((i % w) as i32, (i / w) as i32);
        loop {
            let mut moved = false;
            let mut meet = |a: usize, b: usize, g: &mut Vec<f32>| if self.tiles[a].open() && self.tiles[b].open() && g[a] > g[b] + EASY + 0.001 && !ravine::breaks(at(a), at(b)) { g[a] = g[b] + EASY; moved = true; };
            let mut g = std::mem::take(&mut self.ground);
            for i in 0..g.len() - w { meet(i, i + 1, &mut g); meet(i + 1, i, &mut g); meet(i, i + w, &mut g); meet(i + w, i, &mut g); }
            for i in (0..g.len() - w).rev() { meet(i, i + 1, &mut g); meet(i + 1, i, &mut g); meet(i, i + w, &mut g); meet(i + w, i, &mut g); }
            self.ground = g;
            if !moved { break; }
        }
        for i in 0..self.tiles.len() {
            if self.tiles[i] != Tile::Wall { continue; }
            let (x, y) = (i as i32 % self.w, i as i32 / self.w);
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] { let (x, y) = (x + a, y + b); if x >= 0 && y >= 0 && x < self.w && y < self.h { let j = (y * self.w + x) as usize; if self.tiles[j].open() { self.ground[i] = self.ground[i].smaller(self.ground[j]); } } }
        }
    }

    fn furnish(&mut self) {
        use ThingKind::*;
        let (yard, gate) = (Spot::Yard as usize, Spot::Gate as usize);
        for (k, (x, y)) in WAYS.into_iter().enumerate() {
            // On the wall straight north of there.
            let mut y = y.floor();
            while self.tile(x, y - 0.5).open() { y -= 1.; }
            self.add_thing(Stairs, x, y + 0.02, [gate, Spot::Cave as usize, Spot::Village as usize][k]).n = k as i32;
        }
        for x in [52.5, 59.5] { self.add_thing(Brazier, x, 45.5, yard).on = true; }
        for x in [54.02, 57.98] { let t = self.add_thing(Torch, x, 41.5, gate); t.face = if x < 56. { 0. } else { 2. * FRAC_PI_2 }; }
        for (x, y) in STACKED { self.add_thing(Crate, x, y, yard); }
        for (x, y) in [(62.5, 55.5), (62.5, 56.5), (59.5, 56.5)] { self.add_thing(Crate, x, y, yard); }
        for (x, y) in [(63.5, 55.5), (49.5, 45.5)] { self.add_thing(Barrel, x, y, yard).n = 1; }
        for (x, y) in [STATUE, (49.5, 53.5)] { self.add_thing(Statue, x, y, yard); }
        self.add_thing(Table, 49.5, 47.5, yard);
        self.add_thing(Anvil, 61.5, 47.5, yard);
    }

    /// A lantern here and there beside the southern road, never on it. Last of all, so that nothing older gets another number.
    fn light_roads(&mut self) {
        for (x, y) in LANTERNS {
            let free = |f: &Floor, x: f32, y: f32| { let i = f.idx(x, y); f.tiles[i] == Tile::Floor && f.flags[i] == 0 && f.under_sky(x, y) && !f.things.iter().any(|t| (t.x - x).hypotenuse(t.y - y) < 0.8) };
            let path = |f: &Floor, x: f32, y: f32| f.soil_at(x, y) == Soil::Path;
            let mut best: Option<(f32, f32, f32, f32)> = None;
            for b in -8..=8 { for a in -8..=8 {
                let (px, py) = (x.floor() + a as f32 + 0.5, y.floor() + b as f32 + 0.5);
                if path(self, px, py) || !free(self, px, py) { continue; }
                let Some((dx, dy)) = [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)].into_iter().find(|d| path(self, px + d.0, py + d.1)) else { continue };
                let far = (px - x).hypotenuse(py - y);
                if best.is_none_or(|b| far < b.0) { best = Some((far, px, py, Same::arctangent2(dy, dx))); }
            } }
            if let Some((_, px, py, face)) = best { let room = self.room_of(px, py).max(0) as usize; self.add_thing(ThingKind::Lamppost, px, py, room).face = face; }
        }
    }

    /// Every room's box, round the tiles that are its own.
    fn measure(&mut self) {
        for r in &mut self.rooms {
            let mut b = (i32::MAX, i32::MAX, 0, 0);
            for i in (0..self.tiles.len()).filter(|&i| self.room_at[i] == r.id as i16) { let (x, y) = (i as i32 % self.w, i as i32 / self.w); b = (b.0.smaller(x), b.1.smaller(y), b.2.larger(x), b.3.larger(y)); }
            (r.x, r.y, r.w, r.h) = (b.0, b.1, b.2 - b.0 + 1, b.3 - b.1 + 1);
        }
    }

    /// It has a sky, somewhere.
    pub fn is_land(&self) -> bool { self.depth == 0 }
    /// Nothing is over it but the weather.
    pub fn under_sky(&self, x: f32, y: f32) -> bool { self.is_land() && { let i = self.idx(x, y); self.tiles[i].open() && self.ceil[i] >= SKY } }
    /// What the ground is there.
    pub fn soil_at(&self, x: f32, y: f32) -> Soil { self.soil.get(self.idx(x, y)).copied().unwrap_or_default() }
    /// The stones up here that are cracked through.
    /// The lab's glade is land as well, and has no yard.
    pub(crate) fn cracked(&self) -> Vec<Weak> { CRACKED.iter().filter(|_| (self.w, self.h) == (W, H)).map(|&(x, y)| Weak { x, y, room: Spot::Yard as i16, ground: YARD_H, left: WALL_STANDS }).chain(self.garden_cracked()).collect() }
}

impl World {
    /// The same for trying things in: nothing is kept, and nobody dies of it soon.
    pub fn lab_land(seed: u32) -> World {
        let mut w = World::above(seed, crate::data::Delver::ALL[0]);
        (w.player.lives, w.player.max_lives, w.player.charges) = (9, 9, 12);
        w.player.weapons = crate::data::Weapon::MADE.to_vec();
        w.sim.checkpoint.clear();
        w
    }
    /// What this place is called, and the only warning you get.
    pub fn place(&self) -> (&'static str, &'static str) {
        if !self.is_above() { return crate::data::FLOOR_LINES[(self.depth as usize).clamp(1, 4) - 1]; }
        (usize::try_from(self.player.room).ok().and_then(|r| self.floor.rooms.get(r)).map_or("Outside", |r| r.name), if self.sky.night() { "Night, and open sky." } else { "Daylight." })
    }
    /// The hour of the day up here.
    pub fn hour(&self) -> f32 { self.sky.hour }
    /// In the place above, where nothing hunts, counts or hurries.
    pub fn is_above(&self) -> bool { self.depth == 0 }
}

/// What a wall up here is built like: the yard of stone, the village and the lean-to of boards.
pub(crate) fn built(x: i32, y: i32) -> Biome { if crate::garden::walled(x, y) { Biome::Stone } else if x > 72 && y > 60 || (58..64).contains(&x) && y > 57 { Biome::Timber } else { Biome::Stone } }

/// Dice of the land's own, for whoever adds to it: the same every time.
pub fn dice_for(what: &str) -> Rng { Rng::named(LAND, &format!("land-{what}")) }
