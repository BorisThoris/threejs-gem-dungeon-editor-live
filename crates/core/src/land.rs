//! The country over the dungeon. The sky keeps its birth seed across dives. The yard and the places people return to
//! anchor the terrain, and roads find their way across it. Floors below it are numbered from 1.
//!
//! What is different about a floor with a sky, all of it in `Floor`: over an open tile `ceil` is `SKY`; a solid tile has a top,
//! which is its `ceil`; a roofed tile under a hill has the hill's top in `over`; and `soil` says what the ground is.
//! Heights are for the eye, as they are below: feet and sight go by the tiles.

mod cave_exit;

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
/// Horizontal excavation resolution. The geological survey remains coarser.
pub const BORE_GRID: i32 = 16;
/// A cap face is laid in parts a survey cell across, with heights in material grains.
pub(crate) const CAP_SIDE: i32 = crate::paving::TILE / CELLS;
const _: () = assert!(crate::paving::TILE % CELLS == 0);
/// The highest and lowest anything of the land can be: to that height the sun is followed.
pub const LOWEST: f32 = -1.75;
pub const HIGHEST: f32 = 24.;
/// About where the lanterns stand along the southern road: each comes to the nearest free place beside it.
const LANTERNS: [(f32, f32); 2] = [(74.5, 70.), (84.5, 69.)];
pub(crate) const WEST_BRAZIER: (f32, f32) = (52.5, 45.5);
/// A reference country for tools and tests.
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
pub enum Spot { Yard, Gate, Meadow, Wood, Foothills, Lake, Village, Marsh, Cave, Store, GardenGate }
impl Spot { pub const ALL: [Spot; 11] = { use Spot::*; [Yard, Gate, Meadow, Wood, Foothills, Lake, Village, Marsh, Cave, Store, GardenGate] }; }

pub const W: i32 = 112;
pub const H: i32 = 96;
/// The yard inside its walls: x, y, width, depth; and how high it lies.
pub const YARD: (i32, i32, i32, i32) = (48, 44, 16, 13);
pub const YARD_H: f32 = 3.;
/// The original depth datum of the yard in the geology's sixty-fourths of a tile.
pub(crate) const YARD_BACKING_TOP: i32 = (YARD_H * 64.) as i32;
/// A cave that reaches the foot of the crag keeps this much rock over it.
const CAVE_COVER: f32 = 1.4;
/// And how high the old tower stands: nobody gets higher.
pub const TOWER_H: f32 = 8.5;
/// A barrel of it stands beside the fire next to the anvil.
const SAND_BY: (f32, f32) = (60.5, 45.5);
/// Where somebody stands who begins here, looking at the way down.
pub const START: (f32, f32) = (56., 53.5);
/// The outfitter and his display counter in courtyards saved before the arcade was generated.
pub const FITTER: (f32, f32) = (52.5, 52.5);
pub const FITTING: (f32, f32) = (51.5, 53.5);
const FITTING_COUNTER: i32 = 1;
/// The gate and the districts of the back stairs. Use `ways` for their actual positions.
pub const WAYS: [(f32, f32); 3] = [(56., 41.), (94., 23.), (91.5, 69.5)];
/// In front of the stairs, by their number. The same survey is used when a sleeping
/// floor wakes, a checkpoint is read, and a new dungeon opens under the old sky.
pub fn ways(seed: u32) -> [(f32, f32); 3] {
    let mut at = WAYS;
    at[1].0 += (dice(seed, -83, 1) * 7.).floor() - 4.;
    at[1].1 += (dice(seed, -83, 2) * 5.).floor() - 2.;
    at[2].0 += (dice(seed, -83, 3) * 4.).floor();
    at
}
/// The cave comes out where its crag gives way to a walkable approach to the lake.
pub fn cave_mouth(seed: u32) -> (f32, f32) {
    Lie { seed }.cave_mouth(&ravine::Cut::new(seed))
}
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
    /// Laid outdoor caps with occupied bounds within each tile.
    pub fn cap_shaped(&self, i: usize) -> bool {
        self.is_country() && [Spot::Gate, Spot::Store, Spot::GardenGate].iter().any(|&spot| self.room_at[i] == spot as i16)
            && self.tiles[i].open()
            && self.soil[i] == Soil::Built && self.over[i] > self.roof_was(i)
    }

    /// The top course at this address, in grains counted from the soffit.
    pub(crate) fn cap_height(&self, i: usize, u: i32, v: i32) -> i32 {
        let grain = gem_matter::GRAIN;
        let top = ((self.over[i] - self.roof_was(i)) / grain).round() as i32;
        use crate::tuning::paving::{GATE_CAP_WEAR, GATE_WEAR_SPAN, BOARD_CAP_WEAR, ARCH_CAP_SHOULDER, ARCH_CAP_WEAR};
        let (u, v) = (u.div_euclid(CAP_SIDE), v.div_euclid(CAP_SIDE));
        let wear = match self.room_at[i] as usize {
            room if room == Spot::Store as usize => {
                let (along, across) = if self.rooms[room].h > self.rooms[room].w { (v, u) } else { (u, v) };
                BOARD_CAP_WEAR * lumps(self.seed ^ 0x2d98, along, across * 3, 5.)
            }
            room if room == Spot::GardenGate as usize => {
                let shoulder = u.rem_euclid(CELLS);
                let slope = if shoulder == 0 || shoulder == CELLS - 1 { ARCH_CAP_SHOULDER } else { 0. };
                slope + ARCH_CAP_WEAR * lumps(self.seed ^ 0xe9a1, u, v, GATE_WEAR_SPAN)
            }
            _ => GATE_CAP_WEAR * lumps(self.seed ^ 0x7087, u, v, GATE_WEAR_SPAN),
        };
        (top - wear.round() as i32).larger(1)
    }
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
        // Below the surf the shelf descends more slowly than the bluff on land.
        if self.tiles[i] == Tile::Void { return (top - LEAST + 0.25 * lie.inland(x, y)).clamp(SEABED as f32 / CELLS as f32, top - LEAST); }
        let lake = if self.is_country() { lie.lake(x, y) } else { 1. };
        top - if lake < 1. { country::depth(lake) } else { SHALLOW - SUNK }
    }
    /// Whether excavation has removed the laid surface and exposed the rock beneath it.
    pub fn excavated(&self, tile: usize) -> bool { self.walls.paving_gone(tile) }

    /// The saved height of a pocket in the rock, within one excavation column.
    pub fn bore_bed(&self, x: f32, y: f32) -> Option<f32> {
        self.bore_bed_in(self.idx(x, y), x, y)
    }

    pub(crate) fn bore_bed_in(&self, tile: usize, x: f32, y: f32) -> Option<f32> {
        let cuts = self.walls.bore_pockets(tile);
        let fine = cuts.first()?[0] >= BORE_GRID;
        let grid = if fine { BORE_GRID } else { crate::tuning::lie::CELLS };
        let cell = |p: f32| ((p - p.floor()) * grid as f32).floor() as i32;
        let k = cuts.binary_search_by_key(&(cell(x) + if fine { BORE_GRID } else { 0 }, cell(y)), |p| (p[0], p[1])).ok()?;
        Some(cuts[k][2] as f32 / crate::scoops::BORE_STEPS)
    }

    pub fn bore_has_pockets(&self, tile: usize) -> bool { !self.walls.bore_pockets(tile).is_empty() }

    /// Saved pocket heights on the fine excavation grid. Old survey pockets cover their original area.
    pub fn bore_beds(&self) -> impl Iterator<Item = (usize, [i32; 2], f32)> + '_ {
        self.walls.bore_tiles().flat_map(|tile| self.walls.bore_columns(tile)
            .map(move |[u, v, z]| (tile, [u, v], z as f32 / crate::scoops::BORE_STEPS)))
    }

    /// Open ground that nobody has levelled: it runs from corner to corner. All else is as flat as its tile. Whoever wants a slope
    /// below ground says what the ground there is, as up here: a floor without `soil` has none.
    pub fn slopes(&self, i: usize) -> bool {
        self.tiles[i] == Tile::Floor && self.soil.get(i).is_some_and(|s| *s != Soil::Built)
            && !self.yard_backing(i) && !self.walls.paving_gone(i) && !self.floor_hole(i)
    }

    /// The open courtyard as laid by the masons, including places since dug.
    pub(crate) fn yard_surface(&self, i: usize) -> bool {
        self.is_country() && self.room_at[i] == Spot::Yard as i16 && self.tiles[i] == Tile::Floor && self.ceil[i] >= SKY
    }

    /// A patch of the courtyard where the paving has come off.
    pub(crate) fn yard_backing(&self, i: usize) -> bool {
        self.yard_surface(i) && self.soil[i] == Soil::Path && self.ground[i] < YARD_H
    }

    /// Depth through the courtyard's original ground, even after the surface moves.
    pub(crate) fn yard_material(&self, x: f32, y: f32, z: f32) -> Stuff {
        let [a, b, c] = [x, y, z].map(|p| (p * CELLS as f32).floor() as i32);
        let layers = self.layers.get_or_init(|| crate::layers::Layers::new(self.seed));
        layers.under(a, b, c, YARD_BACKING_TOP, Soil::Built).map_or(Stuff::Earth, |l| l.stuff())
    }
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
pub fn lumps(seed: u32, x: i32, y: i32, size: f32) -> f32 {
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
        let bay = (lumps(self.seed ^ 1, x, y, 15.) - 0.5) * 12.;
        let cove = (lumps(self.seed ^ 19, x, y, 6.) - 0.5) * 4.;
        // The fishing village needs dry land below its last terrace.
        let south = H as f32 - 11. + bay + cove;
        let east = W as f32 - 8. + (lumps(self.seed ^ 21, x, y, 11.) - 0.5) * 7. + cove;
        (south.larger(83. - ((x - 87).abs() - 12).max(0) as f32) - y as f32).smaller(east - x as f32)
    }
    /// How far out from the middle of the lake: 1 is its edge.
    fn lake(&self, x: i32, y: i32) -> f32 {
        let isle = country::ISLE;
        if (x as f32 + 0.5 - isle.0).hypotenuse(y as f32 + 0.5 - isle.1) < isle.2 { return 1.05; }
        let vary = |k| dice(self.seed, -91, k) - 0.5;
        let u = (x as f32 - 86. - 2. * vary(0)) / (11.5 + 2. * vary(1));
        let v = (y as f32 - 45. - vary(2)) / (9. + 2. * vary(3));
        // The outflow ends in the lake even on a narrow northern shore.
        let mouth = country::stream(self.seed)[5];
        // The inflow fans out in the shallows. Its three-tile inlet must not dig another
        // full-depth basin in that distance, which would leave a step under level water.
        let pool = 0.5 + (x as f32 - mouth.0).hypotenuse(y as f32 - mouth.1) / 6.;
        (u.hypotenuse(v) + (lumps(self.seed ^ 2, x, y, 6.) - 0.5) * 0.3).smaller(pool)
    }
    /// Rock too steep to walk on, and how high it stands.
    fn crag(&self, x: i32, y: i32, cut: &ravine::Cut) -> Option<f32> {
        // Falling water keeps its shelf and its basin open, and the ravine its floor.
        if (70..=86).contains(&x) && (15..=38).contains(&y) && country::along((x as f32 + 0.5, y as f32 + 0.5), &country::stream(self.seed)[2..]).0 < 3.5 { return None; }
        if on_shelf(x, y) || country::pool(x as f32 + 0.5, y as f32 + 0.5) < 1.25 && y >= 15 || cut.floor(x, y).is_some() { return None; }
        let rough = lumps(self.seed ^ 3, x, y, 5.);
        let (fx, fy) = (x as f32, y as f32);
        let mut top: Option<f32> = None;
        // The mountain's foot to the north and the west; the sea has the other two sides.
        let rim = (9. + rough * 5. - fy).larger(5. + rough * 4. - fx);
        // In the north-east it runs down to the cave's crag, with no way between them that ends nowhere.
        let rim = if x > 84 { rim.larger(17. + rough * 2. - fy) } else { rim };
        if rim > 0. { top = Some(1.2 + rim * 0.8 + 3.4 * lumps(self.seed ^ 11, x, y, 7.)); }
        // A fractured belt in the west. Stretch the noise along the strike of the rock,
        // keeping clear of the meadow, the trade route through the wood and the yard.
        if x < 53 {
            let open = |cx: f32, cy: f32, rx: f32, ry: f32| ((fx - cx) / rx).hypotenuse((fy - cy) / ry);
            let room = open(36., 49., 13., 11.).smaller(open(20., 52., 8., 7.)).smaller(open(56., 50., 18., 18.));
            let strike = (lumps(self.seed ^ 22, x, y, 20.) - 0.5) * 10.;
            let seam = lumps(self.seed ^ 23, x, y * 2 + strike as i32, 12.);
            let lift = (seam + 0.32 * rough - 0.85) * 10. * smooth((room - 0.91) * 4.);
            if lift > 0.2 { top = Some(top.unwrap_or(0.).larger(1. + lift)); }
        }
        // The roof of the deep stair reaches into the mountain. Its outer face and
        // the spur beside the warm spring follow the same fractures as the rim.
        let (cx, cy) = ways(self.seed)[1];
        let crag = ((fx - cx) / (10. + 4. * dice(self.seed, -1, 0))).hypotenuse((fy - cy) / 9.);
        let spur = ((fx - country::CRACK.0 - 6.) / 7.).hypotenuse((fy - country::CRACK.1) / 6.);
        let d = crag.smaller(spur) + (rough - 0.5) * 0.45;
        if d < 1. { top = Some(top.unwrap_or(0.).larger(1.8 + 3. * smooth((1. - d) * 1.6))); }
        // The cliff the river comes over: a wall of the mountain with a notch in it, highest right beside that.
        let off = (fx - 76.5).abs();
        if (14.9 - fy) > 0. && off < 15. {
            let foot = 15. - 0.9 * (off - 6.).larger(0.) + rough * 2.;
            if fy < foot { top = Some(top.unwrap_or(0.).larger(15.5 + 4.5 * lumps(self.seed ^ 17, x, y, 4.) - 0.075 * (off - 4.).larger(0.).raised(2) - 0.12 * (fy - 6.).larger(0.))); }
        }
        top.map(|t| ((t + rough * 0.8 + dice(self.seed ^ 4, x, y) * 0.4) * 4.).round() / 4.)
    }
    fn cave_mouth(&self, cut: &ravine::Cut) -> (f32, f32) {
        let x = ways(self.seed)[1].0 + (dice(self.seed, -83, 4) * 5.).floor() - 1.5;
        let a = x as i32;
        let dry = |x, y| self.lake(x, y) >= 1. && self.inland(x, y) >= 0. && self.crag(x, y, cut).is_none();
        let row = (30..=35).find(|&y| {
            (y - 2..y).any(|b| self.crag(a, b, cut).is_some())
                && (a - 1..=a + 1).all(|x| dry(x, y))
                && dry(a, y + 1)
        }).unwrap_or(33);
        (x, row as f32 + 0.5)
    }
    fn ground(&self, x: i32, y: i32, cut: &ravine::Cut) -> f32 { country::height_in(self.seed, x, y, self.lake(x, y), self.inland(x, y), cut) }
    fn spot(&self, x: i32, y: i32) -> Spot {
        let edge = |salt: u32| ((lumps(self.seed ^ salt, x, y, 16.) - 0.5) * 13. + (lumps(self.seed ^ (salt + 20), x, y, 5.) - 0.5) * 4.) as i32;
        let (x, y) = (x + edge(6), y + edge(7));
        if y < 33 { Spot::Foothills } else if x < 42 { Spot::Wood } else if x > 70 && y < 59 { Spot::Lake } else if x > 73 && y < 82 { Spot::Village } else if y > 68 && x > 50 { Spot::Marsh } else { Spot::Meadow }
    }
}

impl Floor {
    /// The country over the dungeon.
    pub fn land(seed: u32) -> Floor {
        let lie = Lie { seed };
        let cut = ravine::Cut::new(seed);
        let mouth = lie.cave_mouth(&cut);
        let room = |s: Spot| {
            let (kind, biome, name) = match s {
                Spot::Yard => (RoomKind::Start, Biome::Stone, "The Yard"), Spot::Gate => (RoomKind::Exit, Biome::Stone, "The Gate"), Spot::Meadow => (RoomKind::Normal, Biome::Moss, "The Meadow"),
                Spot::Wood => (RoomKind::Normal, Biome::Moss, "The Wood"), Spot::Foothills => (RoomKind::Normal, Biome::Stone, "The Foothills"), Spot::Lake => (RoomKind::Normal, Biome::Cistern, "The Lake"),
                Spot::Village => (RoomKind::Normal, Biome::Timber, "The Old Village"), Spot::Marsh => (RoomKind::Normal, Biome::Moss, "The Shore"), Spot::Cave => (RoomKind::Normal, Biome::Cistern, "The Cave"), Spot::Store => (RoomKind::Normal, Biome::Timber, "The Lean-to"),
                Spot::GardenGate => (RoomKind::Normal, Biome::Stone, "The Garden Gate"),
            };
            Room { id: s as usize, kind, cx: 0, cy: 0, x: 0, y: 0, w: 0, h: 0, dist: s as i32, biome, links: vec![], name, visited: false, charted: false, marked: false, felt: false }
        };
        let mut f = blank(seed, 0, W, H, Spot::ALL.map(room).to_vec());
        f.rock_lie = Some(crate::lie::Lie::LAND);
        let n = (W * H) as usize;
        (f.over, f.soil, f.toll) = (vec![0.; n], vec![Soil::Built; n], 0);
        f.ceil.fill(SKY);
        f.walls.plots.resize(n, Default::default());
        for y in 0..H { for x in 0..W {
            let i = (y * W + x) as usize;
            f.ground[i] = lie.ground(x, y, &cut).larger(LOWEST);
            if x == 0 || y == 0 || x == W - 1 || y == H - 1 || lie.inland(x, y) < 0. && lie.crag(x, y, &cut).is_none() {
                // Out to sea, where nothing is drawn but the sea itself. It can be looked across.
                (f.tiles[i], f.flags[i], f.ground[i], f.ceil[i]) = (Tile::Void, SOLID, SEA, SEA);
                continue;
            }
            if on_shelf(x, y) {
                // Rock with water over it, and behind where that falls a hollow.
                let top = f.ground[i];
                if country::behind(x, y) { let (low, roof) = (country::hollow(f.seed, x, y), 1.95 + 1.1 * lumps(f.seed ^ 19, x, y, 1.7)); f.plot(x, y, Spot::Foothills, low, country::BEHIND_H + roof); (f.over[i], f.soil[i]) = (top, Soil::Rock); } else { f.wall(x, y, country::BEHIND_H, top, Biome::Stone); f.soil[i] = Soil::Rock; }
                continue;
            }
            if let Some(top) = lie.crag(x, y, &cut) {
                (f.tiles[i], f.flags[i], f.soil[i]) = (Tile::Wall, SOLID | OPAQUE, Soil::Rock);
                f.ceil[i] = (f.ground[i].larger(0.) + top).smaller(HIGHEST);
                continue;
            }
            let spot = lie.spot(x, y);
            (f.tiles[i], f.room_at[i]) = (Tile::Floor, spot as i16);
            let lake = lie.lake(x, y);
            if lake < 1. { f.tiles[i] = Tile::Water; f.ground[i] = -0.45; if lake < 0.72 { f.flags[i] = SOLID; } }
            f.soil[i] = if country::scoured(x, y) || lake < 1.12 || lie.inland(x, y) < 5. { Soil::Shore } else if lumps(seed ^ 8, x, y, 4.) > 0.78 && spot == Spot::Foothills { Soil::Rock } else { match spot { Spot::Wood => Soil::Wood, Spot::Marsh if lumps(seed ^ 9, x, y, 6.) > 0.45 => Soil::Marsh, Spot::Foothills if y < 22 => Soil::Rock, _ => Soil::Meadow } };
        } }
        f.bare_ravine(&cut);
        f.build_yard();
        f.build_cave(mouth);
        f.cover();
        f.build_village();
        f.build_tower();
        f.heap_earth();
        f.lay_gardens();
        f.roads(&cut, mouth);
        f.wash_and_wear();
        f.settle(&cut);
        // The gate's open chamber is a descending approach to the stair cut into its rear wall.
        for i in 0..f.room_at.len() {
            if f.room_at[i] != Spot::Gate as i16 || f.ceil[i] >= SKY { continue; }
            let row = YARD.1 - i as i32 / f.w;
            f.lay_steps(i, crate::heights::Steps { up: 2, n: 1 }, YARD_H - row as f32 * crate::heights::RISER);
        }
        let (x, y) = country::stream(seed)[0];
        f.springs.push(crate::stream::Spring { x: x as i32, y: y as i32, wide: country::SHELF.2, high: None, deep: country::RIVER.1 });
        f.furnish();
        f.strew();
        f.plant_gardens();
        cut.scree(&mut f);
        cut.bridge(&mut f);
        f.plant_land(seed, &cut);
        f.light_roads();
        f.fitting_bay();
        f.add_thing(ThingKind::Barrel, SAND_BY.0, SAND_BY.1, Spot::Yard as usize).n = crate::props::barrel_of(Stuff::Sand);
        // One can fall into the ravine, and nowhere else is it steeper than feet climb.
        f.tall = true;
        f.start = START;
        (f.exit, f.exit_room) = (WAYS[0], Spot::Gate as usize);
        f.measure();
        f.walls.plots = crate::bond::plots(&f);
        // Weathered blocks keep the material that was laid, including the stair lining.
        f.lay_stair_lining();
        f.weather_masonry();
        f
    }

    pub(crate) fn plot(&mut self, x: i32, y: i32, spot: Spot, ground: f32, ceil: f32) {
        let i = (y * self.w + x) as usize;
        self.walls.plots[i] = Default::default();
        // What was over it stays over it.
        if ceil < SKY { self.over[i] = if self.tiles[i].open() { ceil + 0.75 } else { self.ceil[i].larger(ceil + 0.5) }; }
        (self.tiles[i], self.flags[i], self.room_at[i], self.ground[i], self.ceil[i], self.soil[i]) = (Tile::Floor, 0, spot as i16, ground, ceil, Soil::Built);
    }
    pub(crate) fn wall(&mut self, x: i32, y: i32, ground: f32, top: f32, material: Biome) {
        let i = (y * self.w + x) as usize;
        self.walls.plots[i] = crate::bond::Plot::land_wall(ground, top, material);
        (self.tiles[i], self.flags[i], self.room_at[i], self.ground[i], self.ceil[i], self.over[i], self.soil[i]) = (Tile::Wall, SOLID | OPAQUE, -1, ground, top, 0., Soil::Built);
    }

    fn yard_masonry(&mut self, x: i32, y: i32, ground: f32, top: f32) {
        self.wall(x, y, ground, top, Biome::Stone);
        self.walls.plots[(y * self.w + x) as usize].way = crate::tuning::bond::MEGALITHIC;
    }

    /// Walls higher than a head, the gatehouse over the way down, and a lean-to against the outside.
    fn build_yard(&mut self) {
        let (x0, y0, w, h) = YARD;
        let g = YARD_H;
        let plan = crate::earth::YardPlan::new(self.seed);
        for y in y0 - 2..=y0 + h + 1 { for x in x0 - 2..=x0 + w + 1 {
            if plan.wall(x, y) { self.yard_masonry(x, y, g - 1., g + plan.wall_top(self.seed, x, y)); }
            else if plan.inside(x, y) { self.plot(x, y, Spot::Yard, g, SKY); }
        } }
        self.build_gatehouse();
        self.build_lean_to();
        // A niche right through the wall, for somebody of stone.
        self.plot(STATUE.0 as i32, STATUE.1 as i32, Spot::Yard, g, g + 2.5);
        self.over[STATUE.1 as usize * W as usize + STATUE.0 as usize] = g + 3.25;
    }

    /// Lay the chamber and its two flanking towers around the stair's approach.
    fn build_gatehouse(&mut self) {
        let mut rng = dice_for(self.seed, "gatehouse");
        let (axis, front) = (WAYS[0].0 as i32, YARD.1);
        let (west, east) = (axis - rng.int(2, 3), axis + rng.int(1, 2));
        let rear = front - rng.int(4, 6);
        let roof = YARD_H + 2.75 + 0.25 * rng.int(0, 2) as f32;
        let ridge = axis + rng.int(-1, 1);
        let snap = |z: f32| (z / gem_matter::GRAIN).round() * gem_matter::GRAIN;
        for y in front - 7..front { for x in axis - 5..=axis + 4 {
            let weathered = lumps(self.seed ^ 0x54f8, x, y, 2.2);
            if (west..=east).contains(&x) && y > rear {
                self.plot(x, y, Spot::Gate, YARD_H, roof);
                // The roof keeps a level underside while its weathered ridge rises over the passage.
                let ridge = (1. - (x - ridge).abs() as f32 * 0.38).larger(0.);
                self.over[(y * self.w + x) as usize] = snap(roof + 0.55 + 0.96 * ridge + 0.28 * weathered);
            } else {
                let tower = x < west - 1 || x > east + 1;
                // The outer stacks have slumped at different points along the tops.
                let broken = lumps(self.seed ^ 0x2cb7, x, y, 1.15);
                let top = if tower { roof + 1.15 + 0.95 * weathered + 0.54 * broken }
                    else { roof + 0.75 + 0.52 * weathered };
                self.yard_masonry(x, y, YARD_H - 1., snap(top));
            }
        } }
    }

    /// Build around the crate doorway, leaving a way out on the west side under the overhang.
    fn build_lean_to(&mut self) {
        let mut rng = dice_for(self.seed, "lean-to");
        let [a, b] = STACKED.map(|(x, _)| x as i32);
        let front = STACKED[0].1 as i32;
        let (west_pad, east_pad) = [(1, 0), (0, 1), (1, 1)][rng.int(0, 2) as usize];
        let (west, east) = (a - west_pad, b + east_pad);
        let back = front + rng.int(3, 4);
        let roof = YARD_H + 2.6;
        for y in front..=back { for x in west - 1..=east + 1 {
            let doorway = y == front && (a..=b).contains(&x);
            let room = y > front && y < back && (west..=east).contains(&x);
            if doorway || room {
                self.plot(x, y, Spot::Store, YARD_H, roof);
            } else if (y != front || (west..=east).contains(&x)) && (x != west - 1 || y != front + 2) {
                self.wall(x, y, YARD_H - 1., roof + 0.45, Biome::Timber);
            }
        } }
    }

    /// Stone lies open on the floor of the ravine, and here and there along its edges.
    fn bare_ravine(&mut self, cut: &ravine::Cut) {
        for y in 1..H - 1 { for x in 1..W - 1 {
            let i = (y * W + x) as usize;
            if !self.tiles[i].open() { continue; }
            let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| cut.breaks((x, y), (x + d.0, y + d.1)));
            let k = lumps(self.seed ^ 16, x, y, 3.);
            let bare = if cut.floor(x, y).is_some() { edge || k > 0.4 } else { edge && k > 0.5 };
            if bare { self.soil[i] = Soil::Rock; }
        } }
    }

    /// The exposed side of a covered, dry cave wall with solid rock behind and beside it.
    pub(crate) fn foothill_face(&self, x: i32, y: i32) -> Option<((i32, i32), f32, f32)> {
        if !self.is_country() || !self.inside(x - 1, y - 1) || !self.inside(x + 1, y + 1) { return None; }
        let i = (y * self.w + x) as usize;
        let rock = |j| self.tiles[j] == Tile::Wall && self.soil[j] == Soil::Rock;
        if !rock(i) { return None; }
        let mut sides = crate::building::SIDES.into_iter().filter(|s| !rock(((y + s.1) * self.w + x + s.0) as usize));
        let out = sides.next()?;
        if sides.next().is_some() { return None; }
        let (a, b) = (x + out.0, y + out.1);
        let front = (b * self.w + a) as usize;
        let roof = self.ceil[front];
        if self.tiles[front] != Tile::Floor || self.room_at[front] != Spot::Cave as i16
            || self.soil[front] != Soil::Rock || roof >= SKY || self.ceil[i] + 0.001 < roof + CAVE_COVER
            || self.over[front] + 0.001 < roof + CAVE_COVER
            || self.beside(front).any(|j| self.tiles[j] == Tile::Water)
            || self.things.iter().any(|t| !t.gone && t.kind == ThingKind::Stairs
                && (t.x - x as f32 - 0.5).hypotenuse(t.y - y as f32 - 0.5) < 2.)
        { return None; }
        let low = self.corners(a, b).into_iter().fold(f32::INFINITY, Alike::smaller);
        Some((out, low, roof))
    }

    /// The physical rock band exposed by a chip, with the original cliff above and below it.
    pub fn foothill_cut(&self, x: i32, y: i32) -> bool {
        self.is_country() && self.inside(x, y) && self.soil[(y * self.w + x) as usize] == Soil::Rock
            && self.walls.plots.get((y * self.w + x) as usize)
                .is_some_and(|p| p.is == crate::bond::Is::Wall && (crate::bond::ROCK..=crate::bond::ROCK + 1).contains(&p.way))
    }

    /// Under the eastern crag, from the lake's shore to the other way down.
    fn build_cave(&mut self, mouth: (f32, f32)) {
        let mut rng = dice_for(self.seed, "cave");
        let (cx, cy) = ways(self.seed)[1];
        let (goal, end) = (cx as i32, cy as i32);
        let portal = mouth.1 as i32;
        let seal = portal - 3;
        let mut x = mouth.0 as i32;
        let mut cuts = Vec::new();
        for y in (end..=portal + 1).rev() {
            let reach = (y - end).min(3);
            if y < portal { x = (x + rng.int(-1, 1)).clamp(goal - reach, goal + reach); }
            cuts.push((x, y, if y < end + 4 { 2 } else { 1 }));
            if (end + 2..=end + 6).contains(&y) && rng.chance(0.55) {
                let side = *rng.pick(&[-1, 1]);
                for i in 1..=rng.int(2, 5) { cuts.push((x + side * i, y, rng.int(1, 2))); }
            }
        }
        let mut width = vec![0u8; self.tiles.len()];
        for (x, y, r) in cuts {
            for b in -r..=r { for a in -r..=r {
                if a * a + b * b > r * r + 1 || x + a < 86 { continue; }
                let i = ((y + b) * W + x + a) as usize;
                if self.tiles[i] != Tile::Void { width[i] = width[i].larger(r as u8); }
            } }
        }
        for (i, wide) in width.into_iter().enumerate() {
            if wide == 0 { continue; }
            let (x, y) = (i as i32 % W, i as i32 / W);
            if y >= portal {
                self.plot(x, y, Spot::Foothills, 0., SKY);
            } else {
                if self.tiles[i].open() && (self.ceil[i] < SKY || y > seal) { continue; }
                // Follow the foot and crown of the crag. Where a high chamber would cut through
                // the rock, lower its ceiling; reserve headroom along the route to the stair.
                let ground = (self.ground[i] * 0.125).clamp(-0.2, 0.25);
                let chamber = ground + 2.4 + (wide - 1) as f32 * 0.52 + 0.68 * lumps(self.seed ^ 47, x, y, 3.2);
                let crown = if self.tiles[i] == Tile::Wall { self.ceil[i] } else { self.ground[i] + 4. };
                let roof = ((chamber.smaller(crown - CAVE_COVER) * 8.).round() / 8.).larger(ground + 2.25);
                self.plot(x, y, Spot::Cave, ground, roof);
            }
            self.soil[i] = Soil::Rock;
        }
        // A side gallery can reach the thin side of the crag. Leave a skin of rock there so
        // the stream cannot drain into the back stair through a hole in the hillside.
        for y in end - 2..=seal { for x in 86..=107 {
            if self.room_at[(y * W + x) as usize] != Spot::Cave as i16 { continue; }
            for (a, b) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let j = (b * W + a) as usize;
                if b <= seal && self.tiles[j].open() && self.ceil[j] >= SKY {
                    self.wall(a, b, 0., self.ground[j].larger(4.), Biome::Stone);
                    self.soil[j] = Soil::Rock;
                }
            }
        } }
    }

    /// No hollow in rock is seen into from above: what stands round it is higher than its roof, and so is what lies on that.
    fn cover(&mut self) {
        for y in 1..self.h - 1 { for x in 1..self.w - 1 {
            let i = (y * self.w + x) as usize;
            if !self.tiles[i].open() || self.ceil[i] >= SKY || self.soil[i] != Soil::Rock { continue; }
            let least = self.ceil[i] + CAVE_COVER;
            self.over[i] = self.over[i].larger(least);
            for b in -1..=1 { for a in -1..=1 { let j = ((y + b) * self.w + x + a) as usize; if self.tiles[j] == Tile::Wall && self.soil[j] == Soil::Rock { self.ceil[j] = self.ceil[j].larger(least); } } }
        } }
    }

    /// Stones of a house that was: its wall, higher in the corners, with what fell out of it.
    fn ruin(&mut self, x: i32, y: i32, top: f32, material: Biome) {
        let i = (y * self.w + x) as usize;
        if !self.tiles[i].open() || self.ceil[i] < SKY { return; }
        let g = self.ground[i];
        self.wall(x, y, (g - 0.5).larger(LOWEST), (g + top).smaller(HIGHEST), material);
    }
    /// Where people lived before there was a yard. One house still has its cellar, and the cellar had a floor.
    fn build_village(&mut self) {
        let mut rng = dice_for(self.seed, "village");
        // Left, top, width, depth, and where its door was, counted along the south side.
        let cellar = ways(self.seed)[2].0 as i32 - 3;
        let (left, right, terrace) = country::TERRACE[0];
        let width = rng.int(5, 7);
        let (a, b, w, h) = crate::house::LODGE;
        let (x, y, wide, deep) = crate::house::HOUSE;
        let lots = [(cellar, 67, rng.int(6, 8), 6, rng.int(2, 4)), (a, b, w, h, 3),
            (rng.int(left, right - width), terrace + 2, width, rng.int(4, 5), rng.int(1, width - 2)),
            (x, y, wide, deep, crate::house::DOOR.0 - x)];
        for (k, (x0, y0, w, h, door)) in lots.into_iter().enumerate() {
            let low = (y0..y0 + h).flat_map(|y| (x0..x0 + w).map(move |x| (y * W + x) as usize)).filter(|&i| self.tiles[i].open()).fold(f32::MAX, |g, i| g.smaller(self.ground[i]));
            for y in y0..y0 + h { for x in x0..x0 + w {
                let i = (y * self.w + x) as usize;
                if !self.tiles[i].open() { continue; }
                self.ground[i] = low;
                let (side, end) = (x == x0 || x == x0 + w - 1, y == y0 || y == y0 + h - 1);
                if !side && !end { self.soil[i] = Soil::Built; self.room_at[i] = Spot::Village as i16; continue; }
                if (x, y) == crate::house::LODGE_DOOR || y == y0 + h - 1 && x - x0 == door { self.soil[i] = Soil::Path; continue; }
                // The cellar's wall stands; of the others there is more or less.
                let whole = k == 0 && y == y0;
                if !whole && !(side && end) && rng.chance(0.22) { self.soil[i] = Soil::Built; continue; }
                let top = if side && end || whole { 2.8 } else { 0.9 + 0.5 * rng.int(0, 3) as f32 };
                self.ruin(x, y, top, Biome::Timber);
            } }
        }
        // A paved apron at the window, level with the lodge, so that one can see the fire from the street.
        let (wx, wy) = crate::house::WINDOW;
        let level = self.ground[(wy * W + wx + 1) as usize];
        for y in wy - 2..=wy + 2 { for x in wx - 6..wx {
            let i = (y * W + x) as usize;
            self.ground[i] = level;
            if y == wy && x >= wx - 4 { self.soil[i] = Soil::Built; }
        } }
        // Earth held up by stones, with a way down between them.
        for (from, to, y) in country::TERRACE { for x in from..=to {
            let i = (y * self.w + x) as usize;
            if country::STEPS.contains(&x) || !self.tiles[i].open() || self.soil[i] == Soil::Built { continue; }
            let up = self.ground[i - W as usize];
            self.wall(x, y, self.ground[i], up + 0.15 + 0.2 * dice(self.seed ^ 15, x, y), Biome::Stone);
            self.soil[i] = Soil::Rock;
        } }
    }
    /// A round tower on the high ground, that can be seen from nearly everywhere and is always north.
    fn build_tower(&mut self) {
        let (cx, cy) = country::tower(self.seed);
        for y in cy - 5..=cy + 5 { for x in cx - 5..=cx + 5 {
            let d = ((x - cx) as f32).hypotenuse((y - cy) as f32);
            let i = (y * self.w + x) as usize;
            if d >= 4.6 { continue; }
            if !self.tiles[i].open() { self.plot(x, y, Spot::Foothills, TOWER_H, SKY); }
            self.ground[i] = TOWER_H;
            self.soil[i] = Soil::Built;
            // Its door looks at the yard.
            if d >= 3.6 && !(x == cx && y > cy) {
                let top = if x < cx && y < cy && lumps(self.seed ^ 33, x, y, 3.) < 0.62 { 2. } else { 9. };
                self.ruin(x, y, top, Biome::Stone);
            }
        } }
    }
    /// One survey from the yard. A road pays for the grade, avoids cliffs and marsh,
    /// and follows an existing track where it can. Tile order settles ties on every machine.
    fn roads(&mut self, cut: &ravine::Cut, mouth: (f32, f32)) {
        use std::{cmp::Reverse, collections::BinaryHeap};
        let start = self.idx(57.5, 61.5);
        let mut cost = vec![u32::MAX; self.tiles.len()];
        let mut via = vec![start; self.tiles.len()];
        let mut todo = BinaryHeap::from([Reverse((0, start))]);
        cost[start] = 0;
        while let Some(Reverse((paid, i))) = todo.pop() {
            if paid != cost[i] { continue; }
            let (x, y) = (i as i32 % W, i as i32 / W);
            for (a, b) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let j = (b * W + a) as usize;
                if (66..=67).contains(&a) && (41..=49).contains(&b) || cost[j] <= paid || self.tiles[j] != Tile::Floor || self.ceil[j] < SKY || cut.breaks((x, y), (a, b)) { continue; }
                let walk = match self.soil[j] { Soil::Bed | Soil::Built => continue, Soil::Path => 5, Soil::Marsh => 28, Soil::Rock => 15, _ => 10 };
                let grade = (self.ground[j] - self.ground[i]).abs();
                let next = paid + walk + (grade * 18. + dice(self.seed ^ 10, a, b) * 6.) as u32;
                if next < cost[j] { cost[j] = next; via[j] = i; todo.push(Reverse((next, j))); }
            }
        }
        let tower = country::tower(self.seed);
        let gate = crate::garden::GATE;
        let lodge = crate::house::LODGE_DOOR;
        let home = crate::house::DOOR;
        for (x, y) in [(tower.0 as f32, tower.1 as f32 + 5.), (45., 49.), (66., 52.), (29., 49.), (70., 48.), mouth, (gate.0, gate.1 + 1.), (ways(self.seed)[2].0, 73.), (lodge.0 as f32 + 1., lodge.1 as f32), (home.0 as f32, home.1 as f32 + 1.)] {
            let mut i = self.idx(x, y);
            if cost[i] == u32::MAX { continue; }
            loop {
                self.soil[i] = Soil::Path;
                if i == start { break; }
                i = via[i];
            }
        }
    }

    /// Nowhere feet go is steeper than `SLOPE`, but where the ground is meant to break off: high ground comes down to meet low. Then what stands in it reaches down to it.
    fn settle(&mut self, cut: &ravine::Cut) {
        let w = self.w as usize;
        let at = |i: usize| ((i % w) as i32, (i / w) as i32);
        loop {
            let mut moved = false;
            let mut meet = |a: usize, b: usize, g: &mut Vec<f32>| if self.tiles[a].open() && self.tiles[b].open() && g[a] > g[b] + EASY + 0.001 && !cut.breaks(at(a), at(b)) && !country::worn(at(a), at(b)) { g[a] = g[b] + EASY; moved = true; };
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
        for (k, (x, y)) in ways(self.seed).into_iter().enumerate() {
            // On the wall straight north of there.
            let mut y = y.floor();
            while self.tile(x, y - 0.5).open() { y -= 1.; }
            self.add_thing(Stairs, x, y + 0.02, [gate, Spot::Cave as usize, Spot::Village as usize][k]).n = k as i32;
        }
        for (x, y) in [WEST_BRAZIER, (59.5, 45.5)] { self.add_thing(Brazier, x, y, yard).on = true; }
        let y = self.things.iter().find(|t| t.kind == Stairs && t.n == 0).expect("the gate stair").y.floor() as i32 + 1;
        let mut span = (0..self.w).filter(|x| self.room_at[(y * self.w + x) as usize] == gate as i16);
        let west = span.next().expect("the gate room");
        let east = span.next_back().expect("the gate room spans more than one tile");
        for (x, face) in [(west as f32 + 0.02, 0.), (east as f32 + 0.98, 2. * FRAC_PI_2)] {
            self.add_thing(Torch, x, y as f32 + 0.5, gate).face = face;
        }
        for (x, y) in STACKED { self.add_thing(Crate, x, y, yard); }
        for (x, y) in [(62.5, 55.5), (62.5, 56.5), (59.5, 56.5)] { self.add_thing(Crate, x, y, yard); }
        for (x, y) in [(63.5, 55.5), (49.5, 45.5)] { self.add_thing(Barrel, x, y, yard).n = 1; }
        for (x, y) in [STATUE, (49.5, 53.5)] { self.add_thing(Statue, x, y, yard); }
        self.add_thing(Table, 49.5, 47.5, yard);
        self.add_thing(Anvil, 61.5, 47.5, yard);
    }

    fn fitting_table(&self) -> Option<&Thing> {
        self.things.iter().find(|t| t.kind == ThingKind::Table && t.room == Spot::Yard as usize && (t.n == FITTING_COUNTER || (t.x, t.y) == FITTING))
    }

    /// The position of the counter as built, including when somebody has taken it apart.
    pub fn fitting_counter(&self) -> (f32, f32) { self.fitting_table().map_or(FITTING, |t| (t.x, t.y)) }

    /// Where Marek stands beside the display, with a way up to him from the east.
    pub fn fitting_stand(&self) -> (f32, f32) {
        let (x, y) = self.fitting_counter();
        (x + 1., y - 1.)
    }

    /// Find a clear footprint along the west side of the courtyard, away from its ways out.
    pub(crate) fn fitting_bay(&mut self) -> bool {
        use ThingKind::*;
        if !self.is_country() { return false; }
        if self.fitting_table().is_some() { return true; }
        let (left, north, _, _) = YARD;
        let yard = Spot::Yard as usize;
        let occupied: Vec<_> = self.things.iter().filter(|t| !t.gone && t.room == yard).map(|t| self.idx(t.x, t.y)).collect();
        let tile = |x, y| (y * self.w + x) as usize;
        let clear = |x, y| {
            let i = tile(x, y);
            self.tiles[i] == Tile::Floor && self.room_at[i] == yard as i16 && self.flags[i] & SOLID == 0
                && self.ceil[i] >= SKY && !occupied.contains(&i)
        };
        let mut lots = Vec::new();
        for x in left + 1..=left + 3 { for y in north + 6..=north + 8 {
            for w in 3..=4 { for h in 3..=4 {
                // Keep the east approach and an aisle in front of the south recess.
                if y + h <= YARD.1 + YARD.3 - 2 && (y..y + h).all(|b| (x..=x + w).all(|a| clear(a, b))) { lots.push((x, y, w, h)); }
            } }
        } }
        if lots.is_empty() { return false; }
        let (x, y, w, h) = lots[dice_for(self.seed, "fitting-bay").int(0, lots.len() as i32 - 1) as usize];
        let roof = self.ground[tile(x + 1, y + 1)] + 2.45;
        let mut ridge = dice_for(self.seed, "fitting-ridge");
        let east = w > h || w == h && ridge.int(0, 1) == 0;
        let ends = if ridge.int(0, 1) == 0 { [4, 7] } else { [7, 4] };
        for b in y..y + h { for a in x..x + w {
            let at = tile(a, b);
            let (along, run, across, wide) = if east { (a - x, w, b - y, h) } else { (b - y, h, a - x, w) };
            // The laid cap rises along the long axis. Its two ends step down to the eaves.
            let up = if across == 0 || across + 1 == wide { 0 }
                else if along == 0 { ends[0] } else if along + 1 == run { ends[1] } else { 9 };
            self.ceil[at] = roof;
            self.over[at] = roof + (15 + up) as f32 * gem_matter::GRAIN;
        } }
        self.add_thing(Table, x as f32 + 1.5, y as f32 + 2.5, yard).n = FITTING_COUNTER;
        for (a, b) in [(x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)] {
            self.add_thing(Post, a as f32 + 0.5, b as f32 + 0.5, yard);
        }
        self.add_thing(Banner, x as f32 + 0.55, y as f32 + 1.5, yard).face = 0.;
        true
    }

    /// A lantern here and there beside the southern road, never on it. Last of all, so that nothing older gets another number.
    fn light_roads(&mut self) {
        for (x, y) in LANTERNS {
            let free = |f: &Floor, x: f32, y: f32| { let i = f.idx(x, y); f.tiles[i] == Tile::Floor && f.flags[i] == 0 && f.under_sky(x, y) && !f.things.iter().any(|t| (t.x - x).hypotenuse(t.y - y) < 0.8) };
            let path = |f: &Floor, x: f32, y: f32| f.soil_at(x, y) == Soil::Path;
            let mut best: Option<(f32, f32, f32, f32)> = None;
            for b in -8..=8 { for a in -8..=8 {
                let (px, py) = (x.floor() + a as f32 + 0.5, y.floor() + b as f32 + 0.5);
                if py < 68. || self.soil_at(px, py) == Soil::Built || path(self, px, py) || !free(self, px, py) { continue; }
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

    /// The two by two opening at the foot of the gatehouse stair.
    pub(crate) fn gate_mouth(&self) -> Option<(i32, i32)> {
        if !self.is_country() { return None; }
        let stair = self.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 0 && !t.gone)?;
        let (x, y) = (stair.x.floor() as i32 - 1, stair.y.floor() as i32);
        (y..y + 2).all(|b| (x..x + 2).all(|a| {
            let i = (b * self.w + a) as usize;
            self.room_at.get(i) == Some(&(Spot::Gate as i16)) && self.steps_in(i).is_some()
        })).then_some((x, y))
    }

    /// It has a sky, somewhere.
    pub fn is_land(&self) -> bool { self.depth == 0 }
    /// Nothing is over it but the weather.
    pub fn under_sky(&self, x: f32, y: f32) -> bool { self.is_land() && { let i = self.idx(x, y); self.tiles[i].open() && self.ceil[i] >= SKY } }
    /// What the ground is there.
    pub fn soil_at(&self, x: f32, y: f32) -> Soil { self.soil.get(self.idx(x, y)).copied().unwrap_or_default() }

    /// The height the seed gave open ground before wear or excavation.
    pub(crate) fn natural_grade(&self, i: usize) -> f32 {
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        Lie { seed: self.seed }.ground(x, y, &ravine::Cut::new(self.seed)).larger(LOWEST)
    }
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

/// Material of walls on old saves that have no masonry plots to read.
pub(crate) fn legacy_built(x: i32, y: i32) -> Biome { if crate::garden::walled(x, y) { Biome::Stone } else if x > 72 && y > 60 || (58..64).contains(&x) && y > 57 { Biome::Timber } else { Biome::Stone } }

/// Dice of the land's own, for whoever adds to it: the same every time.
pub fn dice_for(seed: u32, what: &str) -> Rng { Rng::named(seed, &format!("land-{what}")) }
