//! Earth against the yard. Three hundred years of rain have brought the hill down on it: behind the gatehouse the hill
//! goes on nearly to its roof, along the south and the west lies a bank, and over the lake a low wall holds what is left of one.
//! A length of the yard's wall has slumped, and lies in the grass below. It is ground like any other: it is laid before `settle`
//! and before anything grows, and feet, sight and grass know no difference.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::land::{H, Soil, W, YARD, YARD_H, dice, lumps, smooth};
use crate::map::*;
use crate::state::World;
use crate::tuning::earth::*;
use gem_matter::Stuff;

/// The walls earth lies against, their outsides: left, top, right, bottom. The yard, and the gatehouse behind it.
const AGAINST: [(f32, f32, f32, f32); 2] = [(46., 42., 66., 58.), (51., 37., 61., 44.)];
/// Where somebody comes out, or would: level with the yard. Before the cracked stones, the statue and the lean-to's open side.
pub const CLEAR: [(f32, f32, f32, f32); 3] = [(43., 48.5, 47., 51.5), (65., 51., 71., 54.), (55.5, 59., 59., 61.5)];
/// The middle of the length of wall that came down.
pub const SLUMP: (f32, f32) = (51.5, 57.);

pub(crate) fn off(at: (f32, f32), b: (f32, f32, f32, f32)) -> f32 { (b.0 - at.0).larger(at.0 - b.2).larger(0.).hypotenuse((b.1 - at.1).larger(at.1 - b.3).larger(0.)) }

/// How much earth lies on the ground there.
pub fn lies(seed: u32, x: i32, y: i32) -> f32 {
    let at = (x as f32 + 0.5, y as f32 + 0.5);
    let (a, b) = south_bay(seed);
    let south = (YARD.1 + YARD.3) as f32;
    let bay = (a as f32 - 1., south - 1., b as f32 + 2., south + 2.);
    let wall = AGAINST.iter().map(|b| off(at, *b)).fold(off(at, bay), Alike::smaller) - 0.5;
    if wall > 12. { return 0.; }
    let north = smooth((50. - at.1) / 9.);
    let fan = smooth(1. - (at.0 - SLUMP.0).hypotenuse(at.1 - SLUMP.1) / 4.5);
    let most = BANK + HILL * north + 0.4 * fan + 0.7 * (lumps(seed ^ 21, x, y, 6.) - 0.5);
    let wide = most * FLARE / STEEP;
    let h = most * (1. - wall.larger(0.) / wide).larger(0.).power_of(FLARE);
    // Nobody is shut in or out by it: it comes down to where they go.
    let way = CLEAR.iter().map(|b| off(at, *b)).fold(f32::MAX, Alike::smaller) - 0.5;
    let (free, soft) = (0.3 * way.larger(0.), 0.25);
    let k = (0.5 + 0.5 * (free - h) / soft).clamp(0., 1.);
    (free + (h - free) * k - soft * k * (1. - k)).larger(0.)
}

/// How far south of there somebody walks who will not go over the bank. The roads were there before it, and have moved.
pub fn round(seed: u32, x: i32, y: i32) -> i32 { if y < YARD.1 + YARD.3 { return 0; } (0..6).find(|k| lies(seed, x, y + k) < 0.65).unwrap_or(0) }

/// Whether a road there has gone back to turf: hardly anybody has walked it since the earth came down. `beside` is its second half.
pub fn regrown(seed: u32, x: i32, y: i32, beside: bool) -> bool { lies(seed, x, y) > NARROW && (beside || lumps(seed ^ 34, x, y, 2.) > TRODDEN) }

/// Lengths of the yard's wall that are down by so much, over so many tiles: undermined, struck, and let go by the frost.
const WORN: [((f32, f32), f32, f32); 4] = [(SLUMP, 2.6, 0.95), ((65., 45.), 2.6, 0.6), ((46.5, 55.), 2.2, 0.5), ((48.5, 43.), 1.8, 0.4)];
/// How much of the yard's wall is gone at a point, from its top down. What leans, leans more there.
pub fn gone(at: (f32, f32)) -> f32 { WORN.iter().map(|w| w.2 * smooth(1.25 - (at.0 - w.0.0).hypotenuse(at.1 - w.0.1) / w.1)).fold(0., Alike::larger) }

/// Stones to a tile, along and across.
pub const STONES: usize = 4;
/// The vertical interval occupied by each surviving coping block.
pub type Coping = [[Option<(f32, f32)>; STONES]; STONES];

/// Where the yard's wall has a second stone behind the first: outside in the north, the west and the east, inside along the south.
/// The cracked length never had one, and cracked. It leaves room at the statue and at the store.
fn second(x: i32, y: i32) -> bool {
    y == 42 && (46..=50).contains(&x) || y == 42 && (61..=65).contains(&x) || x == 46 && ((42..=47).contains(&y) || (53..=58).contains(&y)) || x == 65 && ((42..=49).contains(&y) || y == 56) || y == 56 && (48..=55).contains(&x)
}
fn inside(x: i32, y: i32) -> bool { let (x0, y0, w, h) = YARD; (x0..x0 + w).contains(&x) && (y0..y0 + h).contains(&y) }

/// Where the yard perimeter may stand, including its earlier layout in a saved courtyard.
fn yard_rim(x: i32, y: i32) -> bool {
    let (left, north, w, h) = YARD;
    let (right, south) = (left + w, north + h);
    let ring = (left - 1..=right).contains(&x) && (north - 1..=south).contains(&y) && !inside(x, y);
    let bay = x == right + 1 && y == north + 6 || y == south + 1 && (left + 1..=left + 9).contains(&x);
    (ring || second(x, y) || bay) && !((51..=60).contains(&x) && y < north) && !((59..=63).contains(&x) && y >= south)
}

fn south_bay(seed: u32) -> (i32, i32) {
    // The recess has sound stone to the east of the slumped wall and room before the lean-to.
    let x = SLUMP.0 as i32 + 3 + (dice(seed, -84, 0) * 2.) as i32;
    let last = YARD.0 + YARD.2 - 8;
    (x, (x + 1 + (dice(seed, -84, 1) * 2.) as i32).smaller(last))
}

/// The open bays along the yard walls. Their rims join the older straight walls at both ends.
pub(crate) struct YardPlan {
    west: std::ops::RangeInclusive<i32>,
    east: std::ops::RangeInclusive<i32>,
    south: std::ops::RangeInclusive<i32>,
}
impl YardPlan {
    pub(crate) fn new(seed: u32) -> YardPlan {
        let mut rng = crate::land::dice_for(seed, "yard-perimeter");
        let north = YARD.1;
        let west = north + rng.int(0, 1);
        let east = north + rng.int(1, 2);
        let (south, end) = south_bay(seed);
        YardPlan { west: west..=north + rng.int(west - north + 1, 2), east: east..=east + rng.int(1, 3), south: south..=end }
    }
    pub(crate) fn inside(&self, x: i32, y: i32) -> bool {
        let (left, north, w, h) = YARD;
        inside(x, y) || x == left - 1 && self.west.contains(&y) || x == left + w && self.east.contains(&y)
            || y == north + h && self.south.contains(&x)
    }
    pub(crate) fn wall(&self, x: i32, y: i32) -> bool {
        let inner = y == YARD.1 + YARD.3 - 1;
        if self.inside(x, y) { return inner && second(x, y) && !self.south.contains(&x); }
        second(x, y) || (-1..=1).any(|b| (-1..=1).any(|a| self.inside(x + a, y + b)))
    }
    pub(crate) fn wall_top(&self, seed: u32, x: i32, y: i32) -> f32 {
        if !yard_rim(x, y) { return 2.75; }
        low(&stones(seed, x, y, |a, b, out| !(yard_rim(a, b) && self.wall(a, b)) && self.inside(a, b) != out))
    }
}

/// Recover the kind of stonework when a surface save has no original plots.
pub(crate) fn yard_masonry(f: &Floor, i: usize) -> bool {
    let (x, y) = (i as i32 % f.w, i as i32 / f.w);
    let front = YARD.1;
    let axis = crate::land::WAYS[0].0 as i32;
    (front - 7..front).contains(&y) && (axis - 5..=axis + 4).contains(&x)
        || (YARD.0 - 2..=YARD.0 + YARD.2 + 1).contains(&x) && (front - 2..=front + YARD.3 + 1).contains(&y)
        && YardPlan::new(f.seed).wall(x, y) && f.near_at(i) != crate::map::Biome::Timber
}

/// How high the wall stands over the yard, stone by stone, rows from the north. Along its outside there was a parapet, of which
/// something is left; along its inside a kerb; and where a length is down, no stone lies like the next.
fn stones(seed: u32, x: i32, y: i32, bare: impl Fn(i32, i32, bool) -> bool) -> [[f32; STONES]; STONES] {
    let n = STONES as i32;
    // The low wall in the east lost its coping long ago: hardly two stones are of a height.
    if holds(x, y) { return std::array::from_fn(|j| std::array::from_fn(|i| { let (a, b) = (x * n + i as i32, y * n + j as i32); ((TERRACE + 0.05 + 0.3 * lumps(seed ^ 29, a.div_euclid(2), b.div_euclid(2), 1.) + 0.08 * lumps(seed ^ 30, a, b, 1.)) * 16.).round() / 16. })); }
    std::array::from_fn(|j| std::array::from_fn(|i| {
        let (i, j) = (i as i32, j as i32);
        let at = (x as f32 + (i as f32 + 0.5) / n as f32, y as f32 + (j as f32 + 0.5) / n as f32);
        let rim = |deep: i32, out: bool| i < deep && bare(x - 1, y, out) || i >= n - deep && bare(x + 1, y, out) || j < deep && bare(x, y - 1, out) || j >= n - deep && bare(x, y + 1, out);
        let (along, gone) = (x * n + i + y * n + j, gone(at));
        // By single stones, and by such as are two long.
        let (one, two) = (|salt: u32| lumps(seed ^ salt, x * n + i, y * n + j, 1.), |salt: u32| lumps(seed ^ salt, (x * n + i).div_euclid(2), (y * n + j).div_euclid(2), 1.));
        let mut h = WALK - gone;
        if rim(2, true) {
            let (tooth, part) = (along.div_euclid(9), along.rem_euclid(9));
            let left = lumps(seed ^ 22, tooth, 7, 1.);
            h += if part < 5 && left > 0.3 && gone < 0.2 { 0.2 + 0.55 * left - if part == 0 || part == 4 { 0.35 * one(23) } else { 0.12 * one(23) } } else { 0.1 * two(24) + 0.06 * one(24) };
        } else if rim(1, false) && two(25) > 0.45 { h += 0.12 * two(26); }
        h += (two(27) * 0.7 + one(28) * 0.3 - 0.5) * (gone * 2.).smaller(0.7);
        (h.larger(LEAST) * 16.).round() / 16.
    }))
}
fn low(stones: &[[f32; STONES]; STONES]) -> f32 { stones.iter().flatten().fold(f32::MAX, |a, b| a.smaller(*b)) }

/// The bank in the east, and the low wall that holds it: from x, y to x, y, the last ones in.
const HELD: (i32, i32, i32, i32) = (66, 41, 67, 49);
fn holds(x: i32, y: i32) -> bool { x == HELD.2 + 1 && (HELD.1..=HELD.3).contains(&y) || y == HELD.3 && x == HELD.2 }

impl Floor {
    /// Lays it on the ground that is there.
    pub(crate) fn heap_earth(&mut self) {
        for y in YARD.1 - 20..YARD.1 + YARD.3 + 14 { for x in YARD.0 - 14..YARD.0 + YARD.2 + 14 {
            let i = (y * self.w + x) as usize;
            if !self.slopes(i) { continue; }
            if (HELD.0..=HELD.2).contains(&x) && (HELD.1..=HELD.3).contains(&y) { self.ground[i] = self.ground[i].larger(YARD_H + TERRACE.smaller(0.3 * (HELD.3 + 1 - y) as f32)); } else { self.ground[i] += lies(self.seed, x, y); }
        } }
        for y in HELD.1..=HELD.3 { for x in HELD.0..=HELD.2 + 1 {
            let i = (y * self.w + x) as usize;
            if !holds(x, y) || !self.slopes(i) { continue; }
            self.wall(x, y, self.ground[i], YARD_H + low(&stones(self.seed, x, y, |_, _, _| false)), crate::map::Biome::Stone);
        } }
    }
    /// What fell out of the wall lies on the slope below it, and a stone here and there along its foot.
    pub(crate) fn strew(&mut self) {
        let fan = (0..FALLEN).map(|k| { let (a, r) = (0.35 + 2.45 * lumps(self.seed ^ 31, k, 0, 1.), 1.3 + 4.6 * lumps(self.seed ^ 32, k, 0, 1.)); (SLUMP.0 + 1.25 * r * a.cosine(), SLUMP.1 + 0.4 + r * a.sine()) });
        let alone = [(66.6, 45.4), (66.4, 46.7), (45.4, 54.6), (45.2, 56.3), (48.7, 41.3), (47.4, 59.1), (55.2, 58.6), (63.8, 41.4)];
        for (k, (x, y)) in fan.chain(alone).collect::<Vec<_>>().into_iter().enumerate() {
            let i = self.idx(x, y);
            if !self.slopes(i) || self.soil[i] == Soil::Path { continue; }
            let room = self.room_at[i].max(0) as usize;
            let t = self.add_thing(ThingKind::Rubble, x, y, room);
            (t.v, t.face) = (k as u8, k as f32 * 2.4);
        }
    }
    fn has_yard(&self) -> bool { self.is_land() && self.w == W && self.h == H }
    /// Whether it is the yard's wall that stands on a tile: its courses are level, whatever the ground does beside it.
    pub fn yard_wall(&self, x: i32, y: i32) -> bool {
        self.has_yard() && yard_rim(x, y) && self.yard_wall_was(x, y) && self.tiles[(y * self.w + x) as usize] == Tile::Wall
    }
    fn yard_wall_was(&self, x: i32, y: i32) -> bool {
        if !yard_rim(x, y) { return false; }
        let i = (y * self.w + x) as usize;
        self.walls.plots.get(i).map_or_else(|| self.tiles[i] == Tile::Wall && self.soil[i] == Soil::Built, |p| p.is == crate::bond::Is::Wall)
    }
    /// Where the lowest course of a wall begins that was laid level: the yard's, and the low one in the east.
    pub fn courses(&self, x: i32, y: i32) -> Option<f32> {
        if self.yard_wall(x, y) { Some(YARD_H) } else { (self.has_yard() && holds(x, y) && self.tiles[(y * self.w + x) as usize] == Tile::Wall).then_some(YARD_H - FOOTING) }
    }
    /// The original level at which the coping was laid, even after the wall opens beneath it.
    pub fn cap_base(&self, x: i32, y: i32) -> Option<f32> {
        if !self.has_yard() || !(yard_rim(x, y) || holds(x, y)) { return None; }
        let i = (y * self.w + x) as usize;
        match self.walls.plots.get(i) {
            Some(p) => (p.is == crate::bond::Is::Wall).then_some(p.hi as f32 * gem_matter::GRAIN),
            None => self.courses(x, y).map(|_| self.ceil[i]),
        }
    }

    /// The thickness of each coping block as it was laid, in grains.
    pub(crate) fn cap_grains(&self, x: i32, y: i32) -> Option<[[i32; STONES]; STONES]> {
        self.cap_base(x, y)?;
        let all = stones(self.seed, x, y, |a, b, out| {
            let i = (b * self.w + a) as usize;
            let open = self.walls.plots.get(i).is_none_or(|p| p.is == crate::bond::Is::Room);
            !self.yard_wall_was(a, b) && (open && self.room_at[i] == crate::land::Spot::Yard as i16) != out
        });
        let low = low(&all);
        Some(all.map(|r| r.map(|h| ((h - low) / gem_matter::GRAIN).round() as i32)))
    }

    /// The coping that is still in place, in rows from the north.
    pub fn coping(&self, x: i32, y: i32) -> Option<Coping> {
        let base = self.cap_base(x, y)?;
        let grain = gem_matter::GRAIN;
        if let Some(w) = self.walls.at(x, y) {
            return Some(std::array::from_fn(|b| std::array::from_fn(|a| {
                let s = w.block(crate::bond::cap_key(a, b)).filter(|s| s.there)?;
                Some((s.from[2] as f32 * grain, s.to[2] as f32 * grain))
            })));
        }
        if self.walls.plots.is_empty() {
            return Some(self.cap_grains(x, y)?.map(|r| r.map(|h| (h > 0).then_some((base, base + h as f32 * grain)))));
        }
        let mut out = [[None; STONES]; STONES];
        let wide = crate::bond::TILE / STONES as i32;
        for s in crate::bond::stones(self, x, y).into_iter().filter(|s| crate::bond::is_cap(s.key)) {
            let (a, b) = ((s.from[0] / wide) as usize % STONES, (s.from[1] / wide) as usize % STONES);
            out[b][a] = Some((s.from[2] as f32 * grain, s.to[2] as f32 * grain));
        }
        Some(out)
    }

    /// The height of the surviving coping above its original course.
    pub fn rubble_top(&self, x: i32, y: i32) -> Option<[[f32; STONES]; STONES]> {
        let base = self.cap_base(x, y)?;
        Some(self.coping(x, y)?.map(|r| r.map(|s| s.map_or(0., |(_, top)| top - base))))
    }

    /// The intact coping interval above this point of a wall.
    pub(crate) fn cap_at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (a, b) = (x.floor(), y.floor());
        let (u, v) = (((x - a) * STONES as f32) as usize, ((y - b) * STONES as f32) as usize);
        self.coping(a as i32, b as i32)?[v][u]
    }
    /// Whether earth has come to lie on something built, and turf on that: on the wall's walk, and on the roof between the two towers.
    pub fn turfed(&self, x: i32, y: i32) -> bool { self.yard_wall(x, y) || self.has_yard() && (53..=58).contains(&x) && (38..=43).contains(&y) }
    /// How rich the ground is, 0 to 1: what has washed down here is deep, and stays green where all about it is dry.
    pub fn rich(&self, x: i32, y: i32) -> f32 { if self.has_yard() { (lies(self.seed, x, y) * 3.).smaller(1.).larger(self.turfed(x, y) as u8 as f32) } else { 0. } }
}

impl World {
    /// Moss at the foot of walls the sun never gets to: those that look north.
    pub(crate) fn moss_lay(&mut self) {
        if !self.floor.has_yard() { return; }
        let (w, seed) = (self.floor.w, self.floor.seed);
        for y in YARD.1 - 8..YARD.1 + YARD.3 + 1 { for x in YARD.0 - 2..YARD.0 + YARD.2 + 2 {
            let shut = |y: i32| self.floor.tiles[(y * w + x) as usize] == Tile::Wall;
            if shut(y) || !shut(y + 1) || self.floor.things.iter().any(|t| t.solid && (t.x as i32, t.y as i32) == (x, y)) { continue; }
            let much = lumps(seed ^ 33, x, y, 3.);
            if much > 0.3 { self.growth_sow(Stuff::Creeper, x as f32 + 0.5, y as f32 + 0.8, 3. + 9. * much); }
        } }
    }
}
