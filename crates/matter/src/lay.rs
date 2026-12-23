//! What a building is made of, grain by grain, where nobody has touched it: which stone a grain belongs to, what it is and how
//! light. One function of place. The picture on a wall, what flies off it and what a hole in it shows all ask here, so they
//! cannot differ. Nothing is stored but a page of it that has been asked for (`page`), and that is made from the same sums.
//!
//! A wall is laid in blocks of `BLOCK` grains each way, in the world's own height, and a joint lies on every border of a block:
//! smaller stones divide a block, and two that lie side by side may be one stone to look at, with a hairline where they meet.

use crate::palette::*;
use crate::{GRAIN, Stuff};
use std::sync::OnceLock;

mod flats;
mod looks;

/// Grains along the side of a block.
pub const BLOCK: i32 = 12;
/// After so many grains, along or up, it is laid the same way again.
pub const ROUND: i32 = 192;
/// How high in the world the lowest row of a page is, in units.
pub const LOWEST: f32 = -1.;
/// How many ways of building there are: the biomes, in their order.
pub const LOOKS: usize = 6;

/// Which way what is laid looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Side { Wall, Floor, Ceiling }

/// How far in from the face a grain is, as far as that changes what lies there.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Deep { /// What anybody sees.
    Face, /// The same stones, broken: their joints go through.
    Body, /// What was thrown in between the two faces of a wall.
    Core, /// What it was all built into.
    Earth }
impl Deep {
    pub const ALL: [Deep; 4] = [Deep::Face, Deep::Body, Deep::Core, Deep::Earth];
    /// From how many grains in each of them begins.
    pub const FROM: [i32; 4] = [0, 1, 6, 18];
    pub fn at(grains: i32) -> Deep { Deep::ALL[Deep::FROM.iter().rposition(|f| grains >= *f).unwrap_or(0)] }
}

/// What a grain is, in the builder's words. The bank's word for it is `stuff`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Of { Stone, Mortar, Earth, Pebble, Wood, /// Wood where it is split.
    Split, Iron, Rust, Brick, /// Red brick, never burnt black.
    Clay, /// What is left of a mortar that has been in the fire for years.
    Soot, Tile, Glaze, Bronze, Verdigris, Slime, /// Stone as pale as what it holds.
    Pale, Bone, /// A gap, and nothing in it but the dark.
    Dark, /// Coals.
    Glow }
impl Of {
    /// The bank's word for it. It has none for mortar, brick, tile and earth yet: they are stone to the rules, as all of a wall was before.
    pub fn stuff(self) -> Stuff {
        use Of::*;
        match self { Wood | Split => Stuff::Wood, Iron | Rust => Stuff::Iron, Bronze | Verdigris => Stuff::Gold, Of::Bone => Stuff::Bone, Glow => Stuff::Ember, _ => Stuff::Stone }
    }
    /// What it gives off of its own colour.
    pub fn glow(self) -> f32 { if self == Of::Glow { 0.3 } else { 0. } }
    fn mat(self, deep: Deep) -> Mat {
        use Of::*;
        let face = deep == Deep::Face;
        match self {
            // Where it has just broken it is pale.
            Stone => mat(STONE).up(if face { 1.5 } else { 2.3 }),
            Mortar => if face { mat(STONE).up(0.9) } else { mat(LINEN).up(-0.6) },
            Earth => mat(DRAB), Pebble => mat(STONE).up(1.2), Wood => mat(WOOD).up(1.3), Split => mat(WOOD).up(2.4),
            Iron => mat(DARK_IRON).up(1.6), Rust => mat(RUST).up(0.7), Brick => mat(DARK_IRON).up(1.6), Clay => mat(RUST).up(1.1), Soot => mat(BLACK).up(0.4),
            Tile => mat(TEAL).up(1.3), Glaze => mat(BLUE).up(0.7), Bronze => mat(GOLD).up(-0.1), Verdigris => mat(TEAL).up(1.4), Slime => mat(MOSS).up(1.),
            Pale => mat(LINEN).up(0.75), Of::Bone => mat(BONE).up(1.), Dark => mat(STONE).up(-0.7), Glow => mat(FIRE).up(-1.2),
        }
    }
}

/// One grain of a building.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Laid {
    pub of: Of, /// Which stone it is part of; what lies between stones is 0.
    pub stone: u16, pub rgb: [u8; 3], /// How it leans: to the right, up, out.
    pub normal: [f32; 3], /// How far it stands out of the wall, in units.
    pub out: f32, /// How much of its colour it gives off.
    pub glow: f32,
}
impl Laid { pub fn stuff(&self) -> Stuff { self.of.stuff() } }

/// One page: `ROUND` grains along and up, from the bottom row.
pub struct Page(Vec<Laid>);
impl Page {
    pub fn at(&self, along: i32, up: i32) -> &Laid { &self.0[(up.rem_euclid(ROUND) * ROUND + along.rem_euclid(ROUND)) as usize] }
    pub fn all(&self) -> &[Laid] { &self.0 }
}

/// Whether a way of building is shown as it is laid here, or is still a picture: the roots on that of Moss have to grow first.
pub fn laid(look: usize) -> bool { look != 2 }

/// The wall of a look, so far in. The first who asks has it made.
pub fn page(look: usize, deep: Deep) -> &'static Page { leaf(Side::Wall, look, deep) }
/// The same of any side.
pub fn leaf(side: Side, look: usize, deep: Deep) -> &'static Page {
    static PAGES: [[[OnceLock<Page>; 4]; LOOKS]; 3] = [const { [const { [const { OnceLock::new() }; 4] }; LOOKS] }; 3];
    let (s, l) = first_of(side, look, deep);
    PAGES[s as usize][l][deep as usize].get_or_init(|| make(s, l, deep))
}
/// Behind the face many are alike, and one page does for them: the ground is the same wherever it is dug into.
fn first_of(side: Side, look: usize, deep: Deep) -> (Side, usize) {
    match (side, deep) { (_, Deep::Earth) => (Side::Wall, 1), (Side::Wall, Deep::Core) if look != 5 => (side, 1), (Side::Floor | Side::Ceiling, Deep::Core) => (Side::Wall, 1), _ => (side, look) }
}
/// How far it is from a place on a side to the middle of the nearest joint, in units, and the way there: along it and up, or
/// for paving and ceilings east and north. None, if there is no joint within a block's half.
pub fn joint(side: Side, look: usize, along: f32, up: f32) -> Option<(f32, [f32; 2])> {
    let p = leaf(side, look, Deep::Face);
    let (u, v) = (along / GRAIN, if side == Side::Wall { (up - LOWEST) / GRAIN } else { up / GRAIN });
    let (cu, cv) = (u.floor() as i32, v.floor() as i32);
    const FAR: i32 = BLOCK / 2;
    (-FAR..=FAR).flat_map(|b| (-FAR..=FAR).map(move |a| (cu + a, cv + b))).filter(|(a, b)| p.at(*a, *b).stone == 0)
        .map(|(a, b)| { let (x, y) = (a as f32 + 0.5 - u, b as f32 + 0.5 - v); (x.hypot(y), [x, y]) })
        .min_by(|a, b| a.0.total_cmp(&b.0)).map(|(d, [x, y])| (d * GRAIN, if d > 0. { [x / d, y / d] } else { [0., 0.] }))
}
/// The grain of paving or of a ceiling at a place in the world, so many `grains` in.
pub fn flat(side: Side, look: usize, x: f32, y: f32, grains: i32) -> &'static Laid {
    leaf(side, look, Deep::at(grains)).at((x / GRAIN).floor() as i32, -1 - (y / GRAIN).floor() as i32)
}

/// The grain of a wall that is `along` it and `high` in the world, `grains` in from its face. `along` is to the right of whoever
/// faces it, in units: see `along`.
pub fn wall(look: usize, along: f32, high: f32, grains: i32) -> &'static Laid {
    page(look, Deep::at(grains)).at((along / GRAIN).floor() as i32, ((high - LOWEST) / GRAIN).floor() as i32)
}
/// How far along a wall that looks out to `out` a place is, as its faces are drawn.
pub fn along(out: (i32, i32), x: f32, y: f32) -> f32 { x * out.1 as f32 - y * out.0 as f32 }

/// How far the edge of a hole strays at a grain, -0.45 to 0.45 of how wide it is: the one ragged line for whoever cuts and whoever draws.
pub fn rough(u: i32, v: i32) -> f32 {
    let k = (noise(u, v, 86, 86, 81) - 0.5) * 0.7 + (dice(u.rem_euclid(ROUND), v.rem_euclid(ROUND), 82) - 0.5) * 0.2;
    // As finely as the card can hold it, so that both cut along one line.
    ((k + 0.5) * 255.).round() / 255. - 0.5
}
/// How many grains deep a round hole is at a grain of the wall; none, if it is outside. `r` in units.
pub fn sunk(u: i32, v: i32, along: f32, high: f32, r: f32) -> i32 {
    let (x, y) = (((u as f32 + 0.5) * GRAIN - along) / r, ((v as f32 + 0.5) * GRAIN + LOWEST - high) / r);
    let deep = 1. - (x * x + y * y).sqrt() + rough(u, v) * 0.6;
    if deep > 0. { (deep * r / GRAIN).ceil() as i32 } else { 0 }
}
/// All that comes out of a wall when a hole is made in it: each grain, and where it was: along, high, and how many grains in.
pub fn out_of(look: usize, along: f32, high: f32, r: f32) -> Vec<(i32, i32, i32, &'static Laid)> {
    let cell = |k: f32| (k / GRAIN).floor() as i32;
    let far = r * 1.3 + GRAIN;
    let mut all = vec![];
    for v in cell(high - LOWEST - far)..=cell(high - LOWEST + far) { for u in cell(along - far)..=cell(along + far) {
        for k in 0..sunk(u, v, along, high, r) { all.push((u, v, k, page(look, Deep::at(k)).at(u, v))); }
    } }
    all
}

// ---------------------------------------------------------------------------------------------------------------- sums
/// Whole numbers only, so that it is the same on every machine.
fn dice(a: i32, b: i32, seed: u32) -> f32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1 << 24) as f32
}
/// Smooth, with `nx` by `ny` cells to a page.
fn noise(u: i32, v: i32, nx: i32, ny: i32, seed: u32) -> f32 {
    let (x, y) = ((u as f32 + 0.5) / ROUND as f32 * nx as f32, (v as f32 + 0.5) / ROUND as f32 * ny as f32);
    let (i, j) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (s, t) = (ease(x - i), ease(y - j));
    let at = |a: i32, b: i32| dice((i as i32 + a).rem_euclid(nx), (j as i32 + b).rem_euclid(ny), seed);
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    mix(mix(at(0, 0), at(1, 0), s), mix(at(0, 1), at(1, 1), s), t)
}

/// A grain before the light and dark of its neighbours is known. `high` is in grains, `tone` in steps of a ramp.
#[derive(Clone, Copy)]
struct Bit { of: Of, stone: u16, high: f32, tone: f32 }

/// The stone at a place of a wall of dressed blocks: which it is, and how far in from its edges, 0 being the joint.
struct Cut { stone: u16, edge: i32, /// Between two blocks that look like one stone.
    hair: bool, out: f32, up: f32 }

/// Every fourth tile a pier of blocks stands a little proud.
fn pier(block: i32) -> bool { (block.rem_euclid(ROUND / BLOCK) & 7) >> 1 == 1 }
/// The course at the head of a wall that sticks out, and the one at its foot.
const BAND: i32 = 7;
const PLINTH: i32 = 2;

fn ashlar(u: i32, v: i32) -> Cut { cut(u, v, 0) }
/// `how`: 0 with piers, a string and a plinth; 1 without; 2 of rounded stones that were never cut.
fn cut(u: i32, v: i32, how: i32) -> Cut {
    let (b, c) = (u.div_euclid(BLOCK), v.div_euclid(BLOCK));
    let (x, y) = (u.rem_euclid(BLOCK), v.rem_euclid(BLOCK));
    let all = ROUND / BLOCK;
    let proud = how == 0 && pier(b);
    // Two by two, every other course half a stone along; piers go straight up.
    let shift = if proud { 0 } else { c & 1 };
    let first = (b + shift).div_euclid(2) * 2 - shift;
    let pair = how > 0 || pier(first) == pier(first + 1);
    let (from, wide) = if pair { (first, 2 * BLOCK) } else { (b, BLOCK) };
    let id = (c * all + from.rem_euclid(all)) as u16 * 4 + 1;
    let own = dice(from.rem_euclid(all), c, 3);
    let (mut x, mut wide, mut y, mut tall, mut part) = (x + (b - from) * BLOCK, wide, y, BLOCK, 0);
    let plain = !proud && c != BAND && c != PLINTH;
    let (thin, half) = if how == 2 { (0.7, 0.45) } else { (0.86, 0.16) };
    if plain && own > thin {
        // Two thin courses in the place of one.
        part = (y >= BLOCK / 2) as u16;
        (y, tall) = (y % (BLOCK / 2), BLOCK / 2);
    } else if plain && own < half && pair {
        // Its two blocks were never one, and one of them is of two halves.
        part = (x >= BLOCK) as u16;
        (x, wide) = (x % BLOCK, BLOCK);
    }
    // The joint is the first grain of every stone, below it and to its left.
    let (l, d) = (x, y);
    let (r, t) = (wide - x, tall - y);
    let mut edge = l.min(d).min(r).min(t);
    // Corners are knocked off, some more than others.
    let corner = (l.min(r) + d.min(t)) as f32;
    let near = (l > r) as i32 + 2 * (d > t) as i32;
    if edge > 0 && corner < if how == 2 { 4.2 } else { 2.4 } + 1.8 * dice(id as i32 + part as i32, near, 5) { edge -= 1; }
    let (out, up) = if proud { (3., 0.45) } else if how == 0 && c == PLINTH { (2., 0.1) } else { (0., 0.) };
    Cut { stone: id + part, edge, hair: wide > BLOCK && x == BLOCK, out, up }
}

/// What a mason did to the face beyond dressing it: a string course on teeth, and slots down the piers. It is as deep as the
/// face, and the stones it is cut in are those behind it.
fn carved(u: i32, v: i32) -> Option<Bit> {
    let (c, y, x) = (v.div_euclid(BLOCK), v.rem_euclid(BLOCK), u.rem_euclid(BLOCK));
    let stone = ashlar(u, v).stone;
    let own = |k: i32| dice(u.rem_euclid(ROUND) / 6, k, 71) - 0.5;
    let wear = noise(u, v, 30, 60, 72) - 0.5;
    if y == 0 { return None; }
    let cut = |high: f32, tone: f32| Some(Bit { of: Of::Stone, stone, high, tone });
    if c == BAND {
        if x == 0 { return None; }
        let out = if pier(u.div_euclid(BLOCK)) { 3. } else { 0. };
        // Teeth two to a block, a grain shorter than the gap under the string is high.
        let t = x % 6;
        return match y { 11 => cut(out + 7.4, 1.3 + wear * 0.6), 9..=10 => cut(out + 7., 0.5 + wear * 0.6), 8 => cut(out + 3., -1.),
            2..=7 if (1..=4).contains(&t) && dice(u.rem_euclid(ROUND) / 6, 0, 73) > 0.05 => cut(out + if t == 1 || t == 4 { 4.4 } else { 5. }, own(1) * 0.8 + 0.2), 2..=7 => cut(out + 0.6, -1.5), _ => cut(out + 0.4, -0.7 + wear) };
    }
    // From over the foot to under the teeth.
    if pier(u.div_euclid(BLOCK)) && (PLINTH + 1..BAND).contains(&c) {
        let across = u.rem_euclid(2 * BLOCK);
        let (from, to) = ((PLINTH + 1) * BLOCK + 4, BAND * BLOCK - 5);
        if (7..=17).contains(&across) && (from..to).contains(&v) { return cut(0.6, -0.9 + wear * 1.2 - if across == BLOCK { 0.5 } else { 0. }); }
    }
    None
}

fn bit(side: Side, look: usize, u: i32, v: i32, deep: Deep) -> Bit {
    match side {
        Side::Wall => {}
        _ if deep != Deep::Face => return flats::beyond(look, u, v, deep),
        Side::Floor => return flats::paving(look, u, v),
        Side::Ceiling => return flats::ceiling(look, u, v),
    }
    if look != 1 { return if deep == Deep::Face { looks::face(look, u, v) } else { looks::behind(look, u, v, deep) }; }
    match deep {
        Deep::Face => {
            if let Some(b) = carved(u, v) { return b; }
            let s = ashlar(u, v);
            let rnd = |k: u32| dice(s.stone as i32, 0, 40 + k);
            let wear = noise(u, v, 14, 14, 9) - 0.5;
            if s.edge <= 0 { return Bit { of: Of::Mortar, stone: 0, high: s.out - 0.4 * dice(u.rem_euclid(ROUND), v.rem_euclid(ROUND), 8), tone: wear * 0.6 - 0.5 }; }
            // Thin cracks, on some of the wall; and pits.
            let crack = (noise(u, v, 13, 17, 21) + 0.35 * noise(u, v, 40, 46, 22) - 0.67).abs() < 0.016 && noise(u, v, 7, 9, 23) < 0.34;
            let pit = noise(u, v, 64, 64, 24) > 0.87;
            let lean = ((u.rem_euclid(BLOCK) - 6) as f32 * (rnd(1) - 0.5) + (v.rem_euclid(BLOCK) - 6) as f32 * (rnd(2) - 0.5)) * 0.07;
            let speck = match dice(u.rem_euclid(ROUND), v.rem_euclid(ROUND), 25) { k if k > 0.985 => -0.9, k if k < 0.012 => 0.8, _ => 0. };
            // Dirt climbs the foot, and its upper edge is worn light.
            let under = if v.div_euclid(BLOCK) == PLINTH { v.rem_euclid(BLOCK) as f32 * 0.12 - 1. } else { 0. };
            let down = if crack { 1.3 } else if pit { 0.8 } else { 0. };
            Bit { of: Of::Stone, stone: s.stone, high: s.out + if s.edge == 1 { 1.3 } else { 2.2 } + lean - down, tone: s.up + (rnd(3) - 0.5) * 1.2 + wear * 1.1 + speck + under - down * 0.7 - if s.hair { 0.8 } else { 0. } }
        }
        Deep::Body => {
            let s = ashlar(u, v);
            if s.edge <= 0 { return Bit { of: Of::Mortar, stone: 0, high: -0.6, tone: noise(u, v, 60, 60, 31) - 0.7 }; }
            // Broken along facets.
            let facet = (noise(u, v, 38, 44, 32) * 5.).floor() / 5.;
            Bit { of: Of::Stone, stone: s.stone, high: facet * 2.6, tone: (dice(s.stone as i32, 0, 43) - 0.5) * 0.7 + (facet - 0.4) * 1.4 }
        }
        _ => fill(u, v, deep),
    }
}
/// What no mason laid: the rubble inside a wall, and the ground it was built into.
fn fill(u: i32, v: i32, deep: Deep) -> Bit {
    match deep {
        Deep::Core => {
            // Whatever was at hand, thrown in and drowned in mortar.
            let (id, edge) = heap(u, v, 19, 26, 51);
            if edge < 0.7 { return Bit { of: Of::Mortar, stone: 0, high: -0.8, tone: (noise(u, v, 70, 70, 52) - 0.8) * 1.2 }; }
            let own = dice(id as i32, 1, 53);
            Bit { of: Of::Stone, stone: id, high: (edge * 0.9).min(2.4) + noise(u, v, 50, 50, 54), tone: (own - 0.6) * 2.2 - 0.6 }
        }
        _ => {
            let (id, edge) = heap(u, v, 24, 24, 61);
            if dice(id as i32, 2, 62) > 0.86 && edge > 1.4 { return Bit { of: Of::Pebble, stone: id, high: edge.min(2.2), tone: (dice(id as i32, 3, 63) - 0.5) * 1.4 }; }
            // In beds, a little out of level.
            let bed = noise(u, v, 9, 40, 64);
            Bit { of: Of::Earth, stone: 0, high: noise(u, v, 48, 60, 65) * 1.6, tone: (bed - 0.5) * 1.8 + (noise(u, v, 80, 90, 66) - 0.5) * 0.9 }
        }
    }
}
/// Rounded lumps, `nx` by `ny` to a page and pushed about: which one, and how far in from its edge.
fn heap(u: i32, v: i32, nx: i32, ny: i32, seed: u32) -> (u16, f32) {
    let (w, h) = (ROUND as f32 / nx as f32, ROUND as f32 / ny as f32);
    let (x, y) = (u as f32 + 0.5, v as f32 + 0.5);
    let (i, j) = ((x / w).floor() as i32, (y / h).floor() as i32);
    let mut near = [(f32::MAX, 0u16); 2];
    for b in [0, -1, 1, -2, 2] {
        // No stone of this row can be nearer than the two there are.
        if ((y / h - (j + b) as f32 - 0.5).abs() - 0.351) * w > near[1].0 { continue; }
        for a in [0, -1, 1, -2, 2] {
        let (p, q) = ((i + a).rem_euclid(nx), (j + b).rem_euclid(ny));
        let row = if (j + b).rem_euclid(2) == 1 { 0.5 } else { 0. };
        let (dx, dy) = (x - ((i + a) as f32 + 0.5 + row + 0.7 * (dice(p, q, seed) - 0.5)) * w, (y - ((j + b) as f32 + 0.5 + 0.7 * (dice(p, q, seed + 1) - 0.5)) * h) * w / h);
        let d = ((dx * dx + dy * dy).sqrt(), (q * nx + p) as u16 + 1);
        if d.0 < near[0].0 { near = [d, near[0]]; } else if d.0 < near[1].0 { near[1] = d; }
    } }
    (near[0].1, (near[1].0 - near[0].0) * 0.5)
}

/// Works a page out: first what lies where, then the light and dark that come of what stands next to what.
fn make(side: Side, look: usize, deep: Deep) -> Page {
    let n = ROUND as usize;
    let bits: Vec<Bit> = (0..n * n).map(|i| bit(side, look, (i % n) as i32, (i / n) as i32, deep)).collect();
    let at = |u: i32, v: i32| &bits[(v.rem_euclid(ROUND) * ROUND + u.rem_euclid(ROUND)) as usize];
    let mut steps: Vec<i32> = Vec::with_capacity(n * n);
    let mut leans: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let top = |b: &Bit| b.of.mat(deep).ramp.len() as i32 * 2 - 2;
    for i in 0..n * n {
        let (u, v) = ((i % n) as i32, (i / n) as i32);
        let b = at(u, v);
        let high = |a: i32, c: i32| at(u + a, v + c).high.clamp(b.high - 3., b.high + 3.);
        let (x, y) = ((high(-1, 0) - high(1, 0)) * 0.42, (high(0, -1) - high(0, 1)) * 0.42);
        let long = (x * x + y * y + 1.).sqrt();
        let lean = [x / long, y / long, 1. / long];
        // What lies deeper than all about it is dark. More counts from above, where the light is.
        let sunk: f32 = [(-1, 0), (1, 0), (0, -1), (0, 1), (-3, -3), (3, -3), (-3, 3), (3, 3), (0, 5)].iter().map(|&(a, c)| (at(u + a, v + c).high - b.high).clamp(-1., 6.)).sum::<f32>() / 9.;
        let lip = lean[0] * -0.45 + lean[1] * 0.75;
        let light = b.tone + b.of.mat(deep).bias + 1.5 + lip * 1.35 - sunk * 0.45 + b.high.min(10.) * 0.02;
        steps.push(((light * 2.).round() as i32).clamp(0, top(b)));
        leans.push(lean);
    }
    // No grain stands alone: one whose shade nobody beside it has takes the one most of them do.
    for _ in 0..2 {
        let old = steps.clone();
        for i in 0..n * n {
            let (u, v) = ((i % n) as i32, (i / n) as i32);
            let own = at(u, v);
            let (mut near, mut n_near) = ([0i32; 4], 0);
            for (a, c) in [(0, 1), (-1, 0), (1, 0), (0, -1)] {
                let k = ((v + c).rem_euclid(ROUND) * ROUND + (u + a).rem_euclid(ROUND)) as usize;
                if (bits[k].of, bits[k].stone) == (own.of, own.stone) { near[n_near] = old[k]; n_near += 1; }
            }
            let near = &near[..n_near];
            if near.len() < 2 || near.contains(&old[i]) { continue; }
            steps[i] = near.iter().copied().max_by_key(|s| (near.iter().filter(|o| *o == s).count(), -(s - old[i]).abs())).unwrap_or(old[i]);
        }
    }
    Page(bits.iter().zip(steps).zip(leans).map(|((b, s), normal)| {
        let r = b.of.mat(deep).ramp;
        let (p, q) = (r[s as usize / 2], r[(s as usize).div_ceil(2)]);
        // Half a step is half-way between two colours of the ramp.
        let rgb = [16, 8, 0].map(|k| (((p >> k & 255) + (q >> k & 255)).div_ceil(2)) as u8);
        Laid { of: b.of, stone: b.stone, rgb, normal, out: b.high * GRAIN * 0.25, glow: b.of.glow() }
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_joint_lies_on_every_border_of_a_block() {
        // Whatever comes out of a wall as a block has to be one to look at, all round, as deep as its stones go.
        for deep in [Deep::Face, Deep::Body] { for v in 0..ROUND { for u in 0..ROUND {
            let g = page(1, deep).at(u, v);
            if v % BLOCK == 0 { assert_eq!(g.of, Of::Mortar, "{deep:?} {u} {v}"); }
            if u % BLOCK == 0 && g.of != Of::Mortar { assert!(ashlar(u, v).hair, "{deep:?} {u} {v}"); }
        } } }
    }
    #[test]
    fn no_stone_is_in_two_courses() {
        let mut seen = std::collections::HashMap::new();
        for v in 0..ROUND { for u in 0..ROUND { let g = page(1, Deep::Face).at(u, v); if g.stone > 0 { assert_eq!(*seen.entry(g.stone).or_insert(v / BLOCK), v / BLOCK); } } }
        assert!(seen.len() > 128, "{} stones", seen.len());
    }
    #[test]
    fn behind_the_face_are_its_stones_then_rubble_then_earth() {
        let share = |deep, of| page(1, deep).all().iter().filter(|g| g.of == of).count() as f32 / (ROUND * ROUND) as f32;
        assert!(share(Deep::Face, Of::Stone) > 0.7 && share(Deep::Body, Of::Stone) > 0.7);
        assert!(share(Deep::Core, Of::Mortar) > 0.12 && share(Deep::Core, Of::Stone) > 0.4, "{}", share(Deep::Core, Of::Mortar));
        assert!(share(Deep::Earth, Of::Earth) > 0.7);
        // The same stones at the face and behind it, but where a tooth or a string was cut over a joint's corner.
        let (mut both, mut over) = (0, 0);
        for (f, b) in page(1, Deep::Face).all().iter().zip(page(1, Deep::Body).all()) {
            if f.stone > 0 && b.stone > 0 { assert_eq!(f.stone, b.stone); both += 1; } else if f.stone != b.stone { assert!(f.stone > 0); over += 1; }
        }
        assert!(over * 50 < both, "{over} of {both}");
    }
    #[test]
    fn only_whole_colours() {
        for deep in Deep::ALL { let all: std::collections::HashSet<[u8; 3]> = page(1, deep).all().iter().map(|g| g.rgb).collect(); assert!(all.len() <= 22, "{deep:?} has {} colours", all.len()); }
    }
    #[test]
    fn it_goes_by_place_and_comes_round() {
        for (x, z, d) in [(0.3, 0.2, 0), (5.9, 1.7, 3), (7.99, 2.99, 9), (2.2, 0.7, 30)] {
            assert_eq!(wall(1, x, z, d), wall(1, x - 8., z, d));
            assert_eq!(wall(1, x, z, d), wall(1, x + 16., z, d));
        }
        // To the right of whoever stands before it: facing north, that is east.
        assert!(along((0, 1), 3., 0.) > along((0, 1), 2., 0.) && along((1, 0), 0., 3.) < along((1, 0), 0., 2.));
    }
    #[test]
    fn a_hole_lets_out_what_was_there_and_shows_what_is_behind() {
        let (along, high, r) = (3.3, 1.2, 0.4);
        let all = out_of(1, along, high, r);
        let seen: Vec<_> = all.iter().filter(|g| g.2 == 0).collect();
        // Its whole face, and nothing but the face, came off the front.
        let (mut n, mut most) = (0, 0);
        for v in 0..ROUND { for u in 0..ROUND { let k = sunk(u, v, along, high, r); n += k; most = most.max(k); } }
        assert_eq!(all.len() as i32, n);
        for (u, v, _, g) in &seen { assert_eq!(**g, *page(1, Deep::Face).at(*u, *v)); }
        // It is deep enough to get at the rubble.
        assert!(most > Deep::FROM[2] && all.iter().any(|g| Deep::at(g.2) == Deep::Core), "{most}");
        let round = std::f32::consts::PI * (r / GRAIN).powi(2);
        assert!((seen.len() as f32 / round - 1.).abs() < 0.3, "{} of {round}", seen.len());
    }
    #[test]
    fn every_way_of_building_is_whole_and_of_its_own_stuffs() {
        for (side, look) in [Side::Wall, Side::Floor, Side::Ceiling].into_iter().flat_map(|s| (0..LOOKS).map(move |l| (s, l))) { for deep in Deep::ALL {
            let p = leaf(side, look, deep);
            let of: std::collections::HashSet<Stuff> = p.all().iter().map(|g| g.stuff()).collect();
            if deep == Deep::Face && side == Side::Wall { for s in [&[Stuff::Wood, Stuff::Iron, Stuff::Stone][..], &[Stuff::Stone], &[Stuff::Stone], &[Stuff::Stone, Stuff::Gold], &[Stuff::Iron, Stuff::Ember, Stuff::Stone], &[Stuff::Bone, Stuff::Stone]][look] { assert!(of.contains(s), "{look} has no {s:?}"); } }
            for g in p.all() { let long: f32 = g.normal.iter().map(|k| k * k).sum(); assert!((long - 1.).abs() < 0.01 && g.out.is_finite()); }
            let colours: std::collections::HashSet<[u8; 3]> = p.all().iter().map(|g| g.rgb).collect();
            assert!(colours.len() <= 72, "{side:?} {look} {deep:?}: {} colours", colours.len());
        } }
    }
    #[test]
    fn a_joint_is_where_it_says() {
        for (side, look) in [(Side::Wall, 2), (Side::Floor, 2), (Side::Ceiling, 2), (Side::Wall, 1)] {
            let mut near = 0;
            for k in 0..300 {
                let (a, h) = (k as f32 * 0.219 - 20., (k * 13 % 71) as f32 * 0.04);
                let Some((d, to)) = joint(side, look, a, h) else { continue };
                near += 1;
                let (x, y) = (a + to[0] * d, h + to[1] * d);
                let there = if side == Side::Wall { wall(look, x, y, 0) } else { flat(side, look, x, -y, 0) };
                assert!(there.stone == 0 && d < 0.5, "{side:?} {look}: {a} {h}");
            }
            assert!(near > 250, "{side:?} {look}: {near}");
        }
    }
}
