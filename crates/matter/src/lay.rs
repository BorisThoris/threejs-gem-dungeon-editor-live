//! What a building is made of, grain by grain, where nobody has touched it: which stone a grain belongs to, what it is and how
//! light. One function of place. The picture on a wall, what flies off it and what a hole in it shows all ask here, so they
//! cannot differ. Nothing is stored but a page of it that has been asked for (`page`), and that is made from the same sums.
//!
//! A wall is laid in blocks of `BLOCK` grains each way, in the world's own height, and a joint lies on every border of a block:
//! smaller stones divide a block, and two that lie side by side may be one stone to look at, with a hairline where they meet.
//! Dressed stone (`stone.rs`) has a joint on every border of a course, but none that shows where a block ends along it.

use crate::same::Same;
use crate::same::Alike;
use crate::palette::*;
use crate::{GRAIN, Stuff};
use std::sync::OnceLock;

mod flats;
mod looks;
mod stone;

/// Grains along the side of a block.
pub const BLOCK: i32 = 12;
/// After so many grains, along or up, it is laid the same way again.
pub const ROUND: i32 = 192;
/// How high in the world the lowest row of a page is, in units.
pub const LOWEST: f32 = -1.;
/// How many ways of building there are: the biomes in their order, then iron lining.
pub const LOOKS: usize = 7;
pub const IRON: usize = 6;

/// The finish of a lining material.
pub fn look_for(of: Stuff) -> usize {
    match of { Stuff::Iron => IRON, _ => 1 }
}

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
pub enum Of { Stone, Mortar, Earth, Pebble, Wood, /// Wood that has hung in the smoke of lamps for as long as the house stands.
    Oak, /// Wood where it is split.
    Split, Iron, Rust, Brick, /// Red brick, never burnt black.
    Clay, /// What is left of a mortar that has been in the fire for years.
    Soot, Tile, Glaze, Bronze, Verdigris, Slime, /// Stone as pale as what it holds.
    Pale, Bone, /// A gap, and nothing in it but the dark.
    Dark, /// Coals.
    Glow }
impl Of {
    /// The bank's word for it. Tile and glaze are brick with a skin; what grows on them is no more than a colour yet.
    pub fn stuff(self) -> Stuff {
        use Of::*;
        match self { Wood | Oak | Split => Stuff::Wood, Iron | Rust => Stuff::Iron, Bronze | Verdigris => Stuff::Gold, Of::Bone => Stuff::Bone, Glow => Stuff::Ember,
            Brick | Of::Clay | Tile | Glaze => Stuff::Brick, Mortar | Soot => Stuff::Lime, Of::Earth => Stuff::Earth, Stone | Pebble | Slime | Pale | Dark => Stuff::Stone }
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
            Earth => mat(DRAB), Pebble => mat(STONE).up(1.2), Wood => mat(WOOD).up(1.3), Split => mat(WOOD).up(2.4), Oak => mat(DARK_IRON).up(0.7),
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

/// The wall of a look, so far in. The first who asks has it made.
pub fn page(look: usize, deep: Deep) -> &'static Page { leaf(Side::Wall, look, deep) }
/// The same of any side.
pub fn leaf(side: Side, look: usize, deep: Deep) -> &'static Page {
    static PAGES: [[[OnceLock<Page>; 4]; LOOKS]; 3] = [const { [const { [const { OnceLock::new() }; 4] }; LOOKS] }; 3];
    // The iron finish uses the same grains on every side and through its thickness.
    let (side, deep) = if look == IRON { (Side::Wall, Deep::Face) } else { (side, deep) };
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
        .map(|(a, b)| { let (x, y) = (a as f32 + 0.5 - u, b as f32 + 0.5 - v); (long(x, y), [x, y]) })
        .min_by(|a, b| a.0.against(&b.0)).map(|(d, [x, y])| (d * GRAIN, if d > 0. { [x / d, y / d] } else { [0., 0.] }))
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
/// How many grains deep a round hole is at a grain of the wall; none, if it is outside. `r` in units. Its sides are steep, for
/// stone breaks away and is not worn away, and its middle is as deep as the hole is wide: a good one gets at the rubble.
pub fn sunk(u: i32, v: i32, along: f32, high: f32, r: f32) -> i32 {
    let (x, y) = (((u as f32 + 0.5) * GRAIN - along) / r, ((v as f32 + 0.5) * GRAIN + LOWEST - high) / r);
    let deep = 1. - (x * x + y * y).sqrt() + rough(u, v) * 0.9;
    // No deeper than a block: what is behind that may be gone already.
    if deep > 0. { ((deep.smaller(1.).sqrt() * 2. * r / GRAIN).ceil() as i32).smaller(BLOCK) } else { 0 }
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
/// How long it is. Not `hypot`, nor any power or angle here: the rules may ask where a stone lies, and only + - * / and roots are the same on every machine.
fn long(x: f32, y: f32) -> f32 { (x * x + y * y).sqrt() }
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
    hair: bool }

/// Every fourth tile a pier of blocks stands a little proud.
fn pier(block: i32) -> bool { (block.rem_euclid(ROUND / BLOCK) & 7) >> 1 == 1 }
/// The course at the head of a wall that sticks out, and the one at its foot.
const BAND: i32 = 7;
const PLINTH: i32 = 2;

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
    let mut edge = l.smaller(d).smaller(r).smaller(t);
    // Corners are knocked off, some more than others.
    let corner = (l.smaller(r) + d.smaller(t)) as f32;
    let near = (l > r) as i32 + 2 * (d > t) as i32;
    if edge > 0 && corner < if how == 2 { 4.2 } else { 2.4 } + 1.8 * dice(id as i32 + part as i32, near, 5) { edge -= 1; }
    Cut { stone: id + part, edge, hair: wide > BLOCK && x == BLOCK }
}

fn bit(side: Side, look: usize, u: i32, v: i32, deep: Deep) -> Bit {
    if look == IRON {
        // Hammered plates with shallow seams and rivets. Both are iron in the material bank.
        const PLATE: i32 = 24;
        let (x, y) = (u.rem_euclid(PLATE), v.rem_euclid(PLATE));
        let high = if (x == 2 || x == PLATE - 3) && (y == 2 || y == PLATE - 3) { 2. } else if x == 0 || y == 0 { 0. } else { 1. };
        let plate = (v.rem_euclid(ROUND) / PLATE * (ROUND / PLATE) + u.rem_euclid(ROUND) / PLATE + 1) as u16;
        return Bit { of: Of::Iron, stone: plate, high, tone: 0. };
    }
    match side {
        Side::Wall => {}
        _ if deep != Deep::Face => return flats::beyond(look, u, v, deep),
        Side::Floor => return flats::paving(look, u, v),
        Side::Ceiling => return flats::ceiling(look, u, v),
    }
    if look != 1 { return if deep == Deep::Face { looks::face(look, u, v) } else { looks::behind(look, u, v, deep) }; }
    match deep {
        Deep::Face => stone::face(u, v),
        Deep::Body => stone::body(u, v),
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
            Bit { of: Of::Stone, stone: id, high: (edge * 0.9).smaller(2.4) + noise(u, v, 50, 50, 54), tone: (own - 0.6) * 2.2 - 0.6 }
        }
        _ => {
            let (id, edge) = heap(u, v, 24, 24, 61);
            if dice(id as i32, 2, 62) > 0.86 && edge > 1.4 { return Bit { of: Of::Pebble, stone: id, high: edge.smaller(2.2), tone: (dice(id as i32, 3, 63) - 0.5) * 1.4 }; }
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
    let cast = (side, look, deep) == (Side::Wall, 1, Deep::Face);
    let bits: Vec<Bit> = (0..n * n).map(|i| bit(side, look, (i % n) as i32, (i / n) as i32, deep)).collect();
    let at = |u: i32, v: i32| &bits[(v.rem_euclid(ROUND) * ROUND + u.rem_euclid(ROUND)) as usize];
    let mut steps: Vec<i32> = Vec::with_capacity(n * n);
    let mut leans: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    for i in 0..n * n {
        let (u, v) = ((i % n) as i32, (i / n) as i32);
        let (step, lean) = lit(at(u, v), deep, |a, c| at(u + a, v + c).high, if cast { Sky::Cast } else { Sky::Picture });
        steps.push(step);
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
        Laid { of: b.of, stone: b.stone, rgb: hue(b.of, deep, s), normal, out: b.high * GRAIN * 0.25, glow: b.of.glow() }
    }).collect())
}
/// Half a step is half-way between two colours of the ramp.
fn hue(of: Of, deep: Deep, step: i32) -> [u8; 3] {
    let r = of.mat(deep).ramp;
    let (p, q) = (r[step as usize / 2], r[(step as usize).div_ceil(2)]);
    [16, 8, 0].map(|k| (((p >> k & 255) + (q >> k & 255)).div_ceil(2)) as u8)
}
/// What light is in the colour already. Pictures have some that comes from above and the left, and what is cast has its shade too;
/// real stones have none but what the open sky of the room leaves in their joints, for lamps do the rest.
#[derive(Clone, Copy, PartialEq)]
enum Sky { Picture, Cast, Real }
/// Which half step of its ramp a grain has, and how it leans. `near`: how high the grains about it are, to the right and up.
fn lit(b: &Bit, deep: Deep, near: impl Fn(i32, i32) -> f32, sky: Sky) -> (i32, [f32; 3]) {
    let mat = b.of.mat(deep);
    let high = |a: i32, c: i32| near(a, c).clamp(b.high - 3., b.high + 3.);
    let (x, y) = ((high(-1, 0) - high(1, 0)) * 0.42, (high(0, -1) - high(0, 1)) * 0.42);
    let long = (x * x + y * y + 1.).sqrt();
    let lean = [x / long, y / long, 1. / long];
    // What lies deeper than all about it is dark. More counts from above, where the light is.
    let sunk: f32 = [(-1, 0), (1, 0), (0, -1), (0, 1), (-3, -3), (3, -3), (-3, 3), (3, 3), (0, 5)].iter().map(|&(a, c)| (near(a, c) - b.high).clamp(-1., 6.)).sum::<f32>() / 9.;
    // Light comes from above and the left, so what stands out throws its shade below and to the right.
    let shade = if sky == Sky::Cast { (near(-1, 0).larger(near(0, 1)).larger(near(-1, 1)) - b.high - 0.9).clamp(0., 2.) } else { 0. };
    let lip = if sky == Sky::Real { 0. } else { lean[0] * -0.45 + lean[1] * 0.75 };
    let light = b.tone + mat.bias + 1.5 + lip * 1.35 - sunk * 0.45 - shade * 0.5 + b.high.smaller(10.) * 0.02;
    (((light * 2.).round() as i32).clamp(0, mat.ramp.len() as i32 * 2 - 2), lean)
}

/// A grain of something that lies there in truth, and in no picture: of what it is, how high it lies in grains, and how light its stuff is there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lies { pub of: Of, pub high: f32, pub tone: f32 }
/// What is seen of it. `near`: how high the grains about it are, so many to the right and up.
pub fn seen(g: Lies, near: impl Fn(i32, i32) -> f32) -> Laid {
    let b = Bit { of: g.of, stone: 0, high: g.high, tone: g.tone };
    let (step, normal) = lit(&b, Deep::Face, near, Sky::Real);
    Laid { of: g.of, stone: 0, rgb: hue(g.of, Deep::Face, step), normal, out: g.high * GRAIN, glow: g.of.glow() }
}
/// The same as `seen` for whoever has whole pages of grains, all heights and tones in quarters: what each kind of them comes to is worked out once.
pub struct Shades { base: Vec<f32>, rgb: Vec<[u8; 3]>, last: Vec<i32>, sunk: [f32; 256], lift: [f32; 256] }
/// Half steps in the longest ramp there may be.
const HALVES: usize = 64;
impl Shades {
    /// `kinds`: of what a grain is, and by how much it is lighter than its tone says.
    pub fn new(kinds: &[(Of, f32)]) -> Shades {
        let last: Vec<i32> = kinds.iter().map(|k| k.0.mat(Deep::Face).ramp.len() as i32 * 2 - 2).collect();
        Shades {
            base: kinds.iter().flat_map(|(of, more)| (0..256).map(move |t| (t - 128) as f32 / 4. + more + of.mat(Deep::Face).bias + 1.5)).collect(),
            rgb: kinds.iter().zip(&last).flat_map(|((of, _), last)| (0..HALVES as i32).map(move |s| hue(*of, Deep::Face, s.smaller(*last)))).collect(),
            last, sunk: std::array::from_fn(|k| (k as i32 - 36) as f32 / 4. / 9. * 0.45), lift: std::array::from_fn(|k| ((k as i32 - 128) as f32 / 4.).smaller(10.) * 0.02),
        }
    }
    /// `sunk`: how much higher the nine about it are, each by no less than -4 and no more than 24, all together.
    pub fn rgb(&self, kind: usize, tone: i8, high: i8, sunk: i32) -> [u8; 3] {
        let light = (self.base[kind * 256 + (tone as i32 + 128) as usize] - self.sunk[(sunk + 36) as usize] + self.lift[(high as i32 + 128) as usize]) * 2.;
        // To the nearest. Below nothing it is the darkest anyway.
        let down = light as i32;
        self.rgb[kind * HALVES + (down + (light - down as f32 >= 0.5) as i32).clamp(0, self.last[kind]) as usize]
    }
}
/// A squared beam `half` as wide as that is twice: the grain `along` it and `d` across from its middle. `id`: out of which tree.
pub fn beam(along: i32, d: f32, half: f32, id: i32) -> Lies { let b = looks::beam(along, d, half, 0., id); Lies { of: Of::Oak, high: b.high, tone: b.tone } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_shaded_as_its_grains_are_one_by_one() {
        let kinds = [(Of::Stone, 0.), (Of::Earth, 0.), (Of::Iron, 0.), (Of::Slime, 0.), (Of::Dark, -0.6), (Of::Mortar, -0.6), (Of::Wood, -0.6)];
        let all = Shades::new(&kinds);
        for (k, (of, more)) in kinds.iter().enumerate() { for tone in -60..60 { for high in [-128, -20, -1, 0, 3, 39, 41, 127] { for off in -6..30 {
            let g = Lies { of: *of, tone: tone as f32 / 4. + more, high: high as f32 / 4. };
            // Only the five that are not next to it, so that it does not lean.
            let one = seen(g, |i, j| g.high + if i.abs() + j.abs() > 1 { off as f32 / 4. } else { 0. });
            assert_eq!(one.rgb, all.rgb(k, tone as i8, high as i8, 5 * off.clamp(-4, 24)), "{of:?} {tone} {high} {off}");
        } } } }
    }
    #[test]
    fn a_joint_lies_on_every_border_of_a_course() {
        for deep in [Deep::Face, Deep::Body] { for v in 0..ROUND { for u in 0..ROUND {
            let g = page(1, deep).at(u, v);
            // The stones of a pier are two courses high.
            if v % BLOCK == 0 && !stone::block(u, v).pier { assert_eq!(g.of, Of::Mortar, "{deep:?} {u} {v}"); }
        } } }
    }
    #[test]
    fn no_stone_but_a_piers_is_in_two_courses() {
        let mut seen = std::collections::HashMap::new();
        for v in 0..ROUND { for u in 0..ROUND { let g = page(1, Deep::Face).at(u, v); if g.stone > 0 && !stone::block(u, v).pier { assert_eq!(*seen.entry(g.stone).or_insert(v / BLOCK), v / BLOCK); } } }
        // More than if every one were as long as they come: sixteen courses of two stretches of 62 to 72 grains, at 36 a stone.
        assert!(seen.len() > 64, "{} stones", seen.len());
    }
    #[test]
    fn behind_the_face_are_its_stones_then_rubble_then_earth() {
        let share = |deep, of| page(1, deep).all().iter().filter(|g| g.of == of).count() as f32 / (ROUND * ROUND) as f32;
        assert!(share(Deep::Face, Of::Stone) > 0.7 && share(Deep::Body, Of::Stone) > 0.7);
        assert!(share(Deep::Core, Of::Mortar) > 0.12 && share(Deep::Core, Of::Stone) > 0.4, "{}", share(Deep::Core, Of::Mortar));
        assert!(share(Deep::Earth, Of::Earth) > 0.7);
        // The same stones at the face and behind it, but where a tooth or a string was cut over a joint's corner.
        let (mut both, mut over, mut filled) = (0, 0, 0);
        for (f, b) in page(1, Deep::Face).all().iter().zip(page(1, Deep::Body).all()) {
            if f.stone > 0 && b.stone > 0 { assert_eq!(f.stone, b.stone); both += 1; } else if f.stone != b.stone { if f.stone > 0 { over += 1; } else { filled += 1; } }
        }
        assert!(over * 50 < both, "{over} of {both}");
        // The one thing with joints of its own is what a slot has been walled up with, and there is one in each storey.
        assert!((1..2 * 100).contains(&filled), "{filled}");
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
        for v in 0..ROUND { for u in 0..ROUND { let k = sunk(u, v, along, high, r); n += k; most = most.larger(k); } }
        assert_eq!(all.len() as i32, n);
        for (u, v, _, g) in &seen { assert_eq!(**g, *page(1, Deep::Face).at(*u, *v)); }
        // It is deep enough to get at the rubble.
        assert!(most > Deep::FROM[2] && all.iter().any(|g| Deep::at(g.2) == Deep::Core), "{most}");
        let round = std::f32::consts::PI * (r / GRAIN).raised(2);
        assert!((seen.len() as f32 / round - 1.).abs() < 0.3, "{} of {round}", seen.len());
    }
    #[test]
    fn every_way_of_building_is_whole_and_of_its_own_stuffs() {
        for (side, look) in [Side::Wall, Side::Floor, Side::Ceiling].into_iter().flat_map(|s| (0..LOOKS).map(move |l| (s, l))) { for deep in Deep::ALL {
            let p = leaf(side, look, deep);
            let of: std::collections::HashSet<Stuff> = p.all().iter().map(|g| g.stuff()).collect();
            if deep == Deep::Face && side == Side::Wall { for s in [&[Stuff::Wood, Stuff::Iron, Stuff::Stone][..], &[Stuff::Stone], &[Stuff::Stone], &[Stuff::Stone, Stuff::Gold, Stuff::Brick], &[Stuff::Iron, Stuff::Ember, Stuff::Brick, Stuff::Lime], &[Stuff::Bone, Stuff::Stone], &[Stuff::Iron]][look] { assert!(of.contains(s), "{look} has no {s:?}"); } }
            for g in p.all() { let long: f32 = g.normal.iter().map(|k| k * k).sum(); assert!((long - 1.).abs() < 0.01 && g.out.is_finite()); }
            let colours: std::collections::HashSet<[u8; 3]> = p.all().iter().map(|g| g.rgb).collect();
            assert!(colours.len() <= 72, "{side:?} {look} {deep:?}: {} colours", colours.len());
        } }
    }
    /// The rules may ask where a stone lies, so it has to be alike on every machine. These sums are of a native build and of one
    /// for the web, which were the same. If Stone is laid otherwise on purpose, run both again and write the new ones here.
    #[test]
    fn stone_lies_where_it_lay() {
        let sum = |all: &mut dyn Iterator<Item = u32>| all.flat_map(u32::to_le_bytes).fold(0x811c_9dc5u32, |h, k| (h ^ k as u32).wrapping_mul(0x0100_0193));
        for (side, want) in [(Side::Wall, [3692187691, 670542813, 3337721117, 2856234217, 1585403522]), (Side::Floor, [2390369012, 3337721117, 3337721117, 2856234217, 1106644677]), (Side::Ceiling, [1849628582, 3337721117, 3337721117, 2856234217, 3404246296])] {
            let mut own: Vec<u32> = Deep::ALL.iter().map(|d| sum(&mut leaf(side, 1, *d).all().iter().flat_map(|g| {
                let ([r, gr, b], [x, y, z]) = (g.rgb.map(u32::from), g.normal.map(f32::to_bits));
                [g.of as u32, g.stone as u32, r, gr, b, x, y, z, g.out.to_bits()]
            }))).collect();
            own.push(sum(&mut (0..3000).filter_map(|k| joint(side, 1, k as f32 * 0.219 - 20., (k * 13 % 71) as f32 * 0.04)).flat_map(|(d, t)| [d, t[0], t[1]].map(f32::to_bits))));
            assert_eq!(own, want, "{side:?}");
        }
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
