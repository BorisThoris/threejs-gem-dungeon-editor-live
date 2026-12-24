//! Walls that come apart. A tile of wall that something has bitten is blocks from then on, half a tile each way, two deep, up
//! to the roof: each joined to the next, to the ground it stands on and to the wall about it that nobody has touched. Take
//! some out, and what they carried goes round the hole by whatever is stiffest. A joint that is asked for more than its stuff
//! bears cracks, the worst first, and what no joint holds any more comes down as pieces like anything else (see `shards`).
//!
//! What a joint bears is the bank's row for the stuff and nothing else: pressed from above, pulled at its sides and from below.
//! Untouched walls are not kept, and a touched one costs nothing once it lies still.

use crate::building::{Chip, Meets, SIDES, Weak};
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, masonry::*};
use crate::sum::{NONE, Piece, UNIT, grains, rounds as rounds_of, stiff, units};
use gem_matter::{GRAIN, Stuff, V};

/// How big a block is, where the lowest course there can be begins, and how many there may be.
pub const BLOCK: f32 = 0.5;
pub const LOWEST: f32 = -1.;
pub const COURSES: usize = 16;
const ALL: usize = COURSES * 4;
/// Grains in a block, and in one face of it.
const WHOLE: f32 = (BLOCK / GRAIN) * (BLOCK / GRAIN) * (BLOCK / GRAIN);
const FACE: f32 = (BLOCK / GRAIN) * (BLOCK / GRAIN);
/// A tile moves what is beside it if one of its blocks went so far in a round, and lies still if none went so far, in `sum`'s units.
const STIRS: i32 = WHOLE as i32 * UNIT / 50;
const RESTS: i32 = WHOLE as i32 * UNIT / 500;
/// The ways out of a block: the four `SIDES`, up and down.
const UP: usize = 4;
const DOWN: usize = 5;
pub(crate) fn back(d: usize) -> usize { match d { UP => DOWN, DOWN => UP, d => (d + 2) % 4 } }

/// A tile of wall in blocks. Block `k` is in course `k / 4`; the first bit of `k` is its east half, the second its south half.
#[derive(Clone, Debug)]
pub struct Wall {
    pub x: i32, pub y: i32, /// From how high to how high in the world anybody can see it.
    pub lo: f32, pub hi: f32, /// What it was built of, and what each block is of now.
    pub of: Stuff, stuffs: Vec<Stuff>, /// Which blocks are there.
    pub held: u64, /// Which joints are cracked through, for each way out.
    cut: [u64; 6], /// How much of each block is whole, 0 to 1; which way it was knocked; and how much more it carries than it was laid to, in `sum`'s units.
    sound: Vec<f32>, shove: Vec<(f32, f32)>, bends: Vec<i32>, /// The roof has been told that nothing is left at the top; what that put on it when somebody first asked, and what more it puts on each block now.
    bare: bool, roofed: Option<i32>, laden: i32, /// The weight in it is still finding its way.
    busy: bool, /// For how long each block has had nothing to hold it; and the most that is asked of any joint in it, 1 being all it bears.
    hang: Vec<f32>, asks: f32,
}
#[derive(Clone, Debug, Default)]
pub struct Walls {
    pub of: Vec<Wall>, /// Goes up whenever a block goes, for whoever draws them.
    pub rev: u32, /// Goes up whenever a block is seen to be more worn: see `Wall::worn`. Nothing about how they lie has changed then.
    pub wears: u32, /// How high the ground would be in each tile of wall that may be opened. It is asked once, of the floor as it was built.
    pub may: Vec<Option<f32>>, /// Which of `of` a tile is, and one more; how wide the floor is.
    nth: Vec<u16>, wide: i32, /// The blocks that went in this step, by tile and number, for whatever grew on them.
    pub went: Vec<(i32, i32, usize)>, /// Something is on its way out, or has just gone.
    loose: bool, /// For how long some joint has had too much.
    over: f32, /// Where one of them groaned last, and when.
    said: (f32, f32, f32),
}
crate::pack::pack!(Wall { x, y, lo, hi, of, stuffs, held, cut, sound, shove, bends, bare, roofed, laden, busy, hang, asks });
// `rev` and `wears` are for whoever draws them: see `past::takes_over`.
crate::pack::pack!(Walls { of, may, nth, wide, went, loose, over, said } anew { rev: 0, wears: 0 });
/// What is on the other side of a joint.
enum Next { Block(usize, usize), /// The ground, or wall that nobody has touched.
    Firm, Nothing }

impl Wall {
    fn sane(&self) -> bool {
        self.stuffs.len() == ALL && [&self.sound, &self.hang].iter().all(|l| l.len() == ALL && l.iter().all(|v| v.is_finite())) && self.bends.len() == ALL
            && self.shove.len() == ALL && self.shove.iter().all(|v| v.0.is_finite() && v.1.is_finite())
            && [self.lo, self.hi, self.asks].iter().all(|v| v.is_finite())
    }
    fn first(&self) -> usize { (((self.lo - LOWEST) / BLOCK) as usize).min(COURSES - 1) }
    fn last(&self) -> usize { ((((self.hi - LOWEST) / BLOCK).ceil() as usize).max(1) - 1).min(COURSES - 1) }
    /// From where to where a course reaches, as far as it can be seen.
    pub fn span(&self, course: usize) -> (f32, f32) { let z = LOWEST + course as f32 * BLOCK; (z.max(self.lo), (z + BLOCK).min(self.hi)) }
    /// Whether the joint of a block on one of its six sides is cracked through.
    pub(crate) fn cracked(&self, k: usize, d: usize) -> bool { self.cut[d] >> k & 1 == 1 }
    /// How much of a block is whole, 0 to 1.
    pub(crate) fn whole(&self, k: usize) -> f32 { self.sound[k] }
    pub fn has(&self, k: usize) -> bool { self.held >> k & 1 == 1 }
    pub fn stuff(&self, k: usize) -> Stuff { self.stuffs[k] }
    /// How far gone a block is, for whoever draws it: 0 whole, 8 all but out.
    pub fn worn(&self, k: usize) -> u8 { ((1. - self.sound[k]) * 8.).ceil().clamp(0., 8.) as u8 }
    /// All that will make a difference to it, for whoever compares two runs.
    pub(crate) fn told(&self, mut to: impl FnMut(u64)) {
        to(self.held);
        for c in self.cut { to(c); }
        to((self.laden as u32 as u64) << 32 | (self.bare as u64) << 1 | self.busy as u64);
        for k in (0..ALL).filter(|k| self.has(*k)) { to((self.shove[k].0.to_bits() as u64) << 32 | self.shove[k].1.to_bits() as u64); to((self.sound[k].to_bits() as u64) << 32 | self.bends[k] as u32 as u64); to((self.hang[k].to_bits() as u64) << 32 | self.stuffs[k] as u64); }
    }
    /// The most that is asked of any joint in it, and for how long something has hung there with nothing to hold it.
    pub fn hangs(&self) -> (f32, f32) { (self.asks, self.hang.iter().copied().fold(0., f32::max)) }
    /// The most that any block in it carries more, or less, than it was laid to, in `sum`'s units.
    pub fn leans(&self) -> i32 { (0..ALL).filter(|k| self.has(*k)).map(|k| self.bends[k].abs()).max().unwrap_or(0) }
    /// Whether some of it is coming down, and not only complaining.
    fn comes(&self) -> bool { self.asks > 1. || self.hang.iter().zip(0..).any(|(h, k)| *h > 0. && self.has(k)) }
    /// How near it is to coming down, 0 to 1, for whoever has to hear of it. 1 only when it does come.
    pub fn strain(&self) -> f32 { if self.comes() { 1. } else { ((self.asks - GROANS) / (1. - GROANS)).clamp(0., 1.) * MURMURS } }
    pub fn courses(&self) -> std::ops::RangeInclusive<usize> { self.first()..=self.last() }
    /// The course that is so high in the world.
    fn course(&self, h: f32) -> usize { (((h - LOWEST) / BLOCK).max(0.) as usize).clamp(self.first(), self.last()) }
    /// What a joint under course `c` bore when it was laid: all that was over it, and its share of the roof.
    fn bore(&self, c: usize) -> i32 { (self.last() + 1).saturating_sub(c) as i32 * units(WHOLE * self.of.weighs()) + units(ROOF) }
    /// Whether two blocks one behind the other are both gone, somewhere between two heights: so one can see through.
    fn pierced(&self, from: f32, to: f32) -> bool {
        self.courses().filter(|c| { let s = self.span(*c); s.0 >= from - 0.01 && s.1 <= to + 0.01 }).any(|c| { let b = self.held >> (c * 4) & 15; [3, 12, 5, 10].iter().any(|m| b & m == 0) })
    }
    /// From how high to how high a hole goes right through, the tallest there is.
    pub fn hole(&self) -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32)> = None;
        for m in [3, 12, 5, 10] {
            let mut from = None;
            for c in self.courses() {
                if self.held >> (c * 4) & m != 0 { from = None; continue; }
                let s = self.span(c);
                let f = *from.get_or_insert(s.0);
                if best.is_none_or(|b| s.1 - f > b.1 - b.0) { best = Some((f, s.1)); }
            }
        }
        best
    }
}
impl Walls {
    /// Nothing in them is on its way down, or finding out that it is.
    pub fn quiet(&self) -> bool { !self.loose && self.over == 0. && self.of.iter().all(|w| !w.busy) }
    /// How many bytes all this is, and of how many tiles.
    pub fn weighs(&self) -> (usize, usize) {
        let one = std::mem::size_of::<Wall>() + ALL * (std::mem::size_of::<f32>() * 2 + std::mem::size_of::<(f32, f32)>() + std::mem::size_of::<Stuff>());
        (self.of.len() * one + self.nth.len() * 2 + self.may.len() * 8, self.of.len())
    }
    /// Whether they can be those of a floor so wide and so high, for whoever reads them from a file: every list is as long as it has
    /// to be, every number finite, and each tile is found where it says it is.
    pub fn sane(&self, w: i32, h: i32) -> bool {
        let n = (w * h) as usize;
        let on = |x: i32, y: i32| x > 0 && y > 0 && x < w - 1 && y < h - 1;
        self.may.len() == n && self.may.iter().flatten().all(|g| g.is_finite())
            && (self.of.is_empty() && self.nth.is_empty() || self.nth.len() == n && self.wide == w)
            && self.nth.iter().filter(|k| **k > 0).count() == self.of.len()
            && self.of.iter().enumerate().all(|(k, o)| on(o.x, o.y) && self.nth[(o.y * w + o.x) as usize] as usize == k + 1 && o.sane())
            && self.went.iter().all(|(x, y, k)| on(*x, *y) && *k < ALL)
            && [self.over, self.said.0, self.said.1, self.said.2].iter().all(|v| v.is_finite())
    }
    fn nth(&self, x: i32, y: i32) -> Option<usize> { if self.of.is_empty() || x < 0 || y < 0 || x >= self.wide { return None; } self.nth.get((y * self.wide + x) as usize).and_then(|n| (*n as usize).checked_sub(1)) }
    pub fn at(&self, x: i32, y: i32) -> Option<&Wall> { self.nth(x, y).map(|n| &self.of[n]) }
    /// That tile and those beside it have something to work out again.
    fn stir(&mut self, x: i32, y: i32) { for (a, b) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)] { if let Some(n) = self.nth(x + a, y + b) { self.of[n].busy = true; } } }
}

/// Which tiles of wall may be opened, and how high the ground will be there: every one that has open floor about it which anyone
/// can already walk to, and nothing else: no doorway, nothing at the rim of the map, and nothing beside a room that locks, hides
/// or shuts somebody in. All of them at once let nobody past anything.
pub fn may_open(f: &Floor) -> Vec<Option<f32>> {
    let mut out = vec![None; f.tiles.len()];
    let all: Vec<(i32, i32)> = (2..f.h - 2).flat_map(|y| (2..f.w - 2).map(move |x| (x, y))).collect();
    may_too(f, &mut out, &all);
    out
}
/// The same for some tiles, and for a floor somebody has dug in: what has opened since is ground like any other, so the rock
/// behind it may open next, and a way goes on as far as the rock does.
fn may_too(f: &Floor, out: &mut [Option<f32>], some: &[(i32, i32)]) {
    let (w, reach) = (f.w, f.reachable(false));
    // Houses in the open are not built of blocks yet: see `gem_render`, which draws them another way.
    if f.is_land() { return; }
    let shut = |r: i16| r >= 0 && matches!(f.rooms[r as usize].kind, RoomKind::Vault | RoomKind::Secret | RoomKind::Arena | RoomKind::Trap | RoomKind::Boss);
    // What cannot fall off a wall holds it up, and nothing comes down near the stair.
    let mut keep = vec![false; f.tiles.len()];
    for t in f.things.iter().filter(|t| is_hung(t.kind) && !falls_off(t.kind)) {
        let (o, r) = (t.out(), if t.kind == ThingKind::Stairs { 3 } else { 0 });
        let (x, y) = ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32);
        for y in y - r..=y + r { for x in x - r..=x + r { if x >= 0 && y >= 0 && x < w && y < f.h { keep[(y * w + x) as usize] = true; } } }
    }
    for &(x, y) in some {
        if x < 2 || y < 2 || x >= w - 2 || y >= f.h - 2 { continue; }
        let i = (y * w + x) as usize;
        if out[i].is_some() { continue; }
        let fine = |j: usize| f.door_at[j] < 0 && (!f.tiles[j].open() || reach[j] || f.flags[j] & SOLID != 0) && !shut(f.room_at[j]);
        if f.tiles[i] != Tile::Wall || keep[i] || !(-1..=1).all(|b| (-1..=1).all(|a| fine((i as i32 + b * w + a) as usize))) { continue; }
        // No higher than a step from anything beside it that is open, or may be.
        // From somewhere one can stand, and not only from behind what stands there.
        let (mut low, mut high, mut way) = (f32::MIN, f32::MAX, false);
        for d in [1, -1, w, -w] { let j = (i as i32 + d) as usize; let g = if f.tiles[j].open() { Some(f.ground[j]) } else { out[j] }; way |= f.tiles[j].open() && f.flags[j] & (SOLID | OPAQUE) != SOLID; if let Some(g) = g { (low, high) = (low.max(g - STEP), high.min(g + STEP)); } }
        if low > high || !way { continue; }
        out[i] = Some(0f32.clamp(low, high));
    }
}
/// Nothing opens onto the dark: the rock about a tile that is about to open is wall from now on.
pub fn walled_about(f: &mut Floor, x: i32, y: i32) {
    for b in -1..=1 { for a in -1..=1 { let i = ((y + b) * f.w + x + a) as usize; if f.tiles[i] == Tile::Void { (f.tiles[i], f.flags[i]) = (Tile::Wall, SOLID | OPAQUE); } } }
}
/// Hangs on a wall, and comes down with it.
pub fn falls_off(k: ThingKind) -> bool { matches!(k, ThingKind::Torch | ThingKind::Banner | ThingKind::Shelf) }

/// From how high to how high it is free at a point of a wall that something has bitten, the lowest gap there is; None where
/// there is none, and in walls that may not be opened.
pub fn room_in(f: &Floor, x: f32, y: f32) -> Option<(f32, f32)> {
    let (tx, ty) = (x.floor() as i32, y.floor() as i32);
    let w = f.walls.at(tx, ty)?;
    f.walls.may.get((ty * f.w + tx) as usize).copied().flatten()?;
    let j = (y - ty as f32 >= 0.5) as usize * 2 + (x - tx as f32 >= 0.5) as usize;
    let from = w.courses().find(|c| !w.has(c * 4 + j))?;
    let to = w.courses().filter(|c| *c >= from).take_while(|c| !w.has(c * 4 + j)).last()?;
    Some((w.span(from).0, w.span(to).1))
}

/// Where something that goes from (x, y) at height `h` in the world, `rise` a tile, meets a block standing in a hole it could
/// otherwise go through, before `far`. Untouched wall has stopped it already.
pub fn stops(f: &Floor, x: f32, y: f32, h: f32, rise: f32, angle: f32, far: f32) -> Option<(f32, usize, usize)> {
    if f.walls.of.is_empty() { return None; }
    let (dx, dy) = (angle.cos(), angle.sin());
    f.walls.of.iter().enumerate().filter_map(|(n, w)| {
        let (cx, cy) = (w.x as f32 + 0.5 - x, w.y as f32 + 0.5 - y);
        let along = cx * dx + cy * dy;
        if (cx * dy - cy * dx).abs() > 0.71 || along < -0.71 || along - 0.71 > far { return None; }
        let from = (along - 0.71).max(0.);
        (0..48).map(|s| from + s as f32 * 0.03).take_while(|d| *d < far).find_map(|d| {
            let (px, py, pz) = (x + dx * d - w.x as f32, y + dy * d - w.y as f32, h + rise * d);
            if !(0. ..1.).contains(&px) || !(0. ..1.).contains(&py) || pz < w.lo || pz >= w.hi { return None; }
            let k = w.course(pz) * 4 + (py >= 0.5) as usize * 2 + (px >= 0.5) as usize;
            w.has(k).then_some((d, n, k))
        })
    }).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The wall with a hole in it that a blade meets within `reach`. One reaches for what is left about the hole, not through it.
pub(crate) fn ahead(f: &Floor, x: f32, y: f32, angle: f32, reach: f32) -> Option<Meets> {
    if f.walls.of.is_empty() { return None; }
    let (dx, dy) = (angle.cos(), angle.sin());
    let mut was = (x.floor() as i32, y.floor() as i32);
    for s in 1..=(reach.max(0.) / 0.03) as usize {
        let far = s as f32 * 0.03;
        let (px, py) = (x + dx * far, y + dy * far);
        let at = (px.floor() as i32, py.floor() as i32);
        if at == was { continue; }
        let d = (was.0 - at.0, was.1 - at.1);
        was = at;
        if at.0 < 0 || at.1 < 0 || at.0 >= f.w || at.1 >= f.h { return None; }
        let i = (at.1 * f.w + at.0) as usize;
        if f.flags[i] & OPAQUE != 0 { return None; }
        if f.tiles[i].open() || f.walls.at(at.0, at.1).is_none() { continue; }
        // Over a corner it goes in by the side it is nearer to.
        let d = if d.0 != 0 && (d.1 == 0 || dx.abs() > dy.abs()) { (d.0, 0) } else { (0, d.1) };
        let side = SIDES.iter().position(|s| *s == d)?;
        return Some(Meets { x: at.0, y: at.1, side: side as u8, along: if d.0 != 0 { py - at.1 as f32 } else { px - at.0 as f32 }, far });
    }
    None
}

/// A tile of wall as it stands before anything has bitten it: the one place that says how it is laid, for whoever asks what
/// stands there (`pieces`) and for the blocks it is made into by the first blow. It goes by the floor alone.
pub(crate) fn fresh(f: &Floor, x: i32, y: i32) -> Wall {
    // From the rooms about it as they were built. What has come about since says nothing of how it was laid, or a blow at one
    // wall would make the next one another; only what no room was beside goes by the walls it has been bared between.
    let reach = |built: bool| {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for b in -1..=1 { for a in -1..=1 {
            let (p, q) = (x + a, y + b);
            if (a, b) == (0, 0) || p < 0 || q < 0 || p >= f.w || q >= f.h { continue; }
            let i = (q * f.w + p) as usize;
            if !built { if let Some(w) = f.walls.at(p, q) { (lo, hi) = (lo.min(w.lo), hi.max(w.hi)); } }
            else if f.tiles[i].open() && f.walls.at(p, q).is_none() { (lo, hi) = (lo.min(f.ground[i]), hi.max(f.ceil[i])); }
        } }
        (lo, hi)
    };
    let (mut lo, mut hi) = reach(true);
    if lo > hi { (lo, hi) = reach(false); }
    if lo > hi { (lo, hi) = (0., DOOR_H); }
    let hi = hi.min(LOWEST + COURSES as f32 * BLOCK);
    let of = f.faced((y * f.w + x) as usize);
    let mut w = Wall { x, y, lo: lo.max(LOWEST), hi, of, stuffs: vec![of; ALL], held: 0, cut: [0; 6], sound: vec![1.; ALL], shove: vec![(0., 0.); ALL], bends: vec![0; ALL], bare: false, roofed: None, laden: 0, hang: vec![0.; ALL], asks: 0., busy: true };
    for c in w.courses() { w.held |= 15 << (c * 4); }
    w
}

fn tough(b: &gem_matter::breaks::Bears) -> f32 { (b.pressed * b.pulled).sqrt() * TOUGH }
/// What a block of that takes before it comes out, held on every side.
pub(crate) fn stands(of: Stuff) -> f32 { tough(of.bears()).min(of.row().edge * CUTS).max(0.1) }

impl World {
    /// The blocks of a tile of wall, laid if this is the first that anything has bitten out of it.
    pub(crate) fn wall_laid(&mut self, x: i32, y: i32) -> usize {
        if let Some(k) = self.floor.walls.nth(x, y) { return k; }
        let w = fresh(&self.floor, x, y);
        let (wide, tiles) = (self.floor.w, self.floor.tiles.len());
        let walls = &mut self.floor.walls;
        walls.of.push(w);
        walls.rev += 1;
        walls.wide = wide;
        walls.nth.resize(tiles, 0);
        walls.nth[(y * wide + x) as usize] = walls.of.len() as u16;
        walls.of.len() - 1
    }
    /// A tile of wall is whole again, or something else altogether.
    pub(crate) fn wall_forget(&mut self, x: i32, y: i32) {
        let walls = &mut self.floor.walls;
        walls.of.retain(|w| (w.x, w.y) != (x, y));
        walls.nth.fill(0);
        for (n, w) in walls.of.iter().enumerate() { walls.nth[(w.y * walls.wide + w.x) as usize] = n as u16 + 1; }
        walls.rev += 1;
        walls.stir(x, y);
    }
    /// Whether anything can be got out of it. What hides something behind it does not, and sounds hollow.
    pub fn wall_gives(&self, x: i32, y: i32) -> bool {
        let i = (y * self.floor.w + x) as usize;
        self.floor.walls.may.get(i).is_some_and(|g| g.is_some()) && !self.floor.tiles[i].open()
            && !self.secrets.hollows.iter().any(|h| !h.open && h.beside(x, y))
    }

    /// Something strikes the face of a tile that looks out to `side`, `along` it and `h` high in the world. The first block it
    /// comes to there feels it; where there is none left, the nearest there is.
    pub(crate) fn wall_struck(&mut self, x: i32, y: i32, side: usize, along: f32, h: f32, force: f32) {
        let n = self.wall_laid(x, y);
        let w = &self.floor.walls.of[n];
        let (s, far) = (SIDES[side], (along >= 0.5) as usize);
        let c = w.course(h);
        // The one in front, and the one behind it.
        let lane = |far: usize| if s.0 != 0 { let u = (s.0 > 0) as usize; [far * 2 + u, far * 2 + 1 - u] } else { let v = (s.1 > 0) as usize; [v * 2 + far, (1 - v) * 2 + far] };
        let mut near: Vec<(usize, usize)> = w.courses().flat_map(|q| [far, 1 - far].into_iter().flat_map(lane).enumerate().map(move |(o, j)| (q.abs_diff(c) * 3 + o, q * 4 + j))).filter(|k| w.has(k.1) && w.sound[k.1] > 0.).collect();
        near.sort();
        // What one does not take up goes on into the next.
        let mut left = force;
        for (out, (_, k)) in (1..).zip(near) {
            let edge = self.floor.walls.of[n].stuffs[k].row().edge * CUTS;
            left -= self.wall_harm(n, k, left, edge, (s.0 as f32, s.1 as f32));
            if left <= 0. || out == OUT_OF { break; }
        }
    }
    /// A block takes harm, and is on its way `to` when it has had enough: it breaks, or is cut through if that takes less, which is
    /// `edge`. The fewer hold it, the less that is. Says what it
    /// had left to give.
    pub(crate) fn wall_harm(&mut self, n: usize, k: usize, force: f32, edge: f32, to: (f32, f32)) -> f32 {
        let joined = (0..6).filter(|d| !matches!(self.wall_next(n, k, *d), Next::Nothing)).count() as f32;
        let w = &mut self.floor.walls.of[n];
        let b = w.stuffs[k].bears();
        let stands = tough(b).min(edge) * (ALONE + (1. - ALONE) * joined / 6.);
        let (had, was) = (w.sound[k] * stands, w.worn(k));
        w.sound[k] = (w.sound[k] - force / stands).max(0.);
        self.floor.walls.wears += (w.worn(k) != was) as u32;
        if w.sound[k] <= 0. { w.shove[k] = to; }
        w.busy = true;
        self.floor.walls.loose |= self.floor.walls.of[n].sound[k] <= 0.;
        had
    }
    /// A blast at (x, y) goes into the blocks of a tile, the nearest first, and through them as far as it lasts.
    pub(crate) fn wall_blown(&mut self, bx: i32, by: i32, x: f32, y: f32, radius: f32) {
        let n = self.wall_laid(bx, by);
        let w = &self.floor.walls.of[n];
        let low = self.floor.ground_at(x, y) + 0.3;
        let mut near: Vec<(f32, usize)> = w.courses().flat_map(|c| (0..4).map(move |j| c * 4 + j)).filter(|k| w.has(*k)).map(|k| {
            let s = w.span(k / 4);
            ((bx as f32 + 0.25 + 0.5 * (k & 1) as f32 - x).hypot(by as f32 + 0.25 + 0.5 * (k >> 1 & 1) as f32 - y).hypot((s.0 + s.1) / 2. - low), k)
        }).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let d = (bx as f32 + 0.5 - x, by as f32 + 0.5 - y);
        let long = d.0.hypot(d.1).max(0.1);
        for (far, k) in near {
            let left = BLAST * (1. - far / radius).max(0.).powi(2);
            if left > 0. { self.wall_harm(n, k, left, f32::MAX, (d.0 / long * 3., d.1 / long * 3.)); }
        }
    }
    /// A wall that was cracked through, or thin, has had enough: as high as somebody is, all of it goes at once, `on` and away.
    /// Its tile is open by now.
    pub(crate) fn wall_bursts(&mut self, x: i32, y: i32, on: (i32, i32)) {
        let n = self.wall_laid(x, y);
        let i = (y * self.floor.w + x) as usize;
        let ground = self.floor.ground[i];
        let w = &mut self.floor.walls.of[n];
        for k in 0..ALL { if w.has(k) && in_the_way(w.span(k / 4), ground) { (w.sound[k], w.shove[k]) = (0., (on.0 as f32 * 2.5, on.1 as f32 * 2.5)); } }
        // It was cracked all through: every other course of it is dust already.
        let dust: Vec<usize> = (0..ALL).filter(|k| k / 4 % 2 == 0 && w.has(*k) && in_the_way(w.span(k / 4), ground)).collect();
        for k in &dust { w.held &= !(1 << k); }
        w.busy = true;
        self.floor.walls.loose = true;
        self.floor.walls.rev += 1;
        self.floor.walls.stir(x, y);
        self.floor.walls.went.extend(dust.into_iter().map(|k| (x, y, k)));
        self.wall_roofs(n);
    }

    fn wall_next(&self, n: usize, k: usize, d: usize) -> Next {
        let (f, w) = (&self.floor, &self.floor.walls.of[n]);
        if w.cut[d] >> k & 1 == 1 { return Next::Nothing; }
        let j = match d {
            UP => if k / 4 >= w.last() { return Next::Nothing } else { k + 4 },
            DOWN => if k / 4 <= w.first() { return Next::Firm } else { k - 4 },
            _ => {
                let j = k ^ if SIDES[d].0 != 0 { 1 } else { 2 };
                // Out of the tile?
                let out = if SIDES[d].0 != 0 { (k & 1 == 1) == (SIDES[d].0 > 0) } else { (k & 2 == 2) == (SIDES[d].1 > 0) };
                if out {
                    let (p, q) = (w.x + SIDES[d].0, w.y + SIDES[d].1);
                    if p < 0 || q < 0 || p >= f.w || q >= f.h { return Next::Firm; }
                    return match f.walls.nth(p, q) { Some(o) => if f.walls.of[o].has(j) { Next::Block(o, j) } else { Next::Nothing }, None if f.tiles[(q * f.w + p) as usize].open() => Next::Nothing, None => Next::Firm };
                }
                j
            }
        };
        if w.has(j) { Next::Block(n, j) } else { Next::Nothing }
    }
    /// What goes down through the joint of a block to the one under it, or out through one at its side, over what it bears.
    fn wall_asked(&self, n: usize, k: usize, d: usize) -> f32 {
        let next = self.wall_next(n, k, d);
        let other = match next { Next::Block(m, j) => self.floor.walls.of[m].bends[j], Next::Firm => 0, Next::Nothing => return 0. };
        // No more of it is good than of the weaker of its two sides.
        let one = |n: usize, k: usize, presses: f32, slides: f32| { let w = &self.floor.walls.of[n]; w.stuffs[k].asked(0, 0, w.sound[k].max(0.05) * FACE * MORTAR, BLOCK / GRAIN, presses, 0., slides) };
        let w = &self.floor.walls.of[n];
        let goes = grains(w.bends[k] - other) * if d == DOWN { STIFF } else { 1. };
        let (presses, slides) = if d == DOWN { (goes + grains(w.bore(k / 4)), 0.) } else { (0., goes.abs()) };
        let a = one(n, k, presses, slides);
        if let Next::Block(m, j) = next { a.max(one(m, j, presses, slides)) } else { a }
    }
    /// Lets the weight find its way for so many rounds: every block gives a little towards where its own weight, what lies on it
    /// and its neighbours would have it. Counted from how it was laid, so that what nobody touched is at rest. `rests`: what
    /// does not move any more is left alone from now on; nothing may be before somebody has asked whether it can bear that.
    fn wall_rounds(&mut self, rounds: usize, rests: bool) {
        let blocks: Vec<(usize, usize)> = (0..self.floor.walls.of.len()).flat_map(|n| (0..ALL).map(move |k| (n, k))).filter(|(n, k)| { let w = &self.floor.walls.of[*n]; w.busy && w.has(*k) }).collect();
        // Which piece of the sum a block is. Those beside them that lie still come after them: nothing pulls at one, so it stays as it is.
        let mut at = vec![NONE; self.floor.walls.of.len() * ALL];
        for (i, (n, k)) in blocks.iter().enumerate() { at[n * ALL + k] = i as u32; }
        let mut all: Vec<Piece> = blocks.iter().map(|&(n, k)| Piece::new(0, self.floor.walls.of[n].bends[k])).collect();
        for (i, &(n, k)) in blocks.iter().enumerate() {
            let w = &self.floor.walls.of[n];
            all[i].weighs = units(WHOLE * w.stuffs[k].weighs());
            for d in 0..6 {
                let next = self.wall_next(n, k, d);
                let s = stiff(if d >= UP { STIFF } else { 1. });
                match (d, &next) { (UP, Next::Block(..)) => all[i].weighs += w.bore(k / 4 + 1), (UP, _) if k / 4 >= w.last() => all[i].weighs += units(ROOF) + w.laden, (DOWN, Next::Block(..) | Next::Firm) => all[i].weighs -= w.bore(k / 4), _ => {} }
                match next {
                    Next::Block(m, j) => {
                        let o = &mut at[m * ALL + j];
                        if *o == NONE { *o = all.len() as u32; all.push(Piece::new(0, self.floor.walls.of[m].bends[j])); }
                        all[i].near[d] = (*o, s);
                    }
                    Next::Firm => all[i].firm += s,
                    Next::Nothing => {}
                }
            }
        }
        rounds_of(&mut all, rounds, 0);
        let mut most = vec![0; self.floor.walls.of.len()];
        for (&(n, k), p) in blocks.iter().zip(&all) { self.floor.walls.of[n].bends[k] = p.bends; most[n] = most[n].max(p.went.saturating_abs()); }
        // What still moves moves what is beside it, and what does not is left alone until something else does.
        for (n, m) in most.into_iter().enumerate() {
            let w = &mut self.floor.walls.of[n];
            if m > STIRS { let (x, y) = (w.x, w.y); self.floor.walls.stir(x, y); } else if m < RESTS && rests { w.busy = false; }
        }
    }
    /// The blocks that nothing holds: no way through joints that are whole to the ground, or to wall that nobody has touched.
    fn wall_adrift(&self) -> Vec<(usize, usize)> {
        let walls = &self.floor.walls.of;
        let mut firm = vec![0u64; walls.len()];
        let mut q: Vec<(usize, usize)> = vec![];
        for n in 0..walls.len() { for k in 0..ALL { if walls[n].has(k) && (0..6).any(|d| matches!(self.wall_next(n, k, d), Next::Firm)) { firm[n] |= 1 << k; q.push((n, k)); } } }
        while let Some((n, k)) = q.pop() { for d in 0..6 { if let Next::Block(m, j) = self.wall_next(n, k, d) && firm[m] >> j & 1 == 0 { firm[m] |= 1 << j; q.push((m, j)); } } }
        (0..walls.len()).flat_map(|n| (0..ALL).map(move |k| (n, k))).filter(|(n, k)| walls[*n].has(*k) && firm[*n] >> k & 1 == 0).collect()
    }

    /// Where anything has changed: the weight goes on its way, what has too much to bear cracks, and what is loose comes down.
    pub(crate) fn walls_step(&mut self) {
        self.floor.walls.went.clear();
        // A roof that shifts shifts what it lies on.
        if self.floor.walls.of.is_empty() || self.floor.walls.quiet() && self.building.frames.iter().all(|f| f.still) { return; }
        for n in 0..self.floor.walls.of.len() {
            let w = &self.floor.walls.of[n];
            if w.bare { continue; }
            let Some(on) = self.frame_on_wall((w.y * self.floor.w + w.x) as usize) else { continue };
            let w = &mut self.floor.walls.of[n];
            let laden = (on - *w.roofed.get_or_insert(on)) / 4;
            if (laden - w.laden).abs() > 20 * UNIT { (w.laden, w.busy) = (laden, true); }
        }
        if self.floor.walls.loose {
            let mut hangs = false;
            // The lowest first, or what is over them would lie on them in the air.
            let mut out: Vec<(usize, usize)> = (0..self.floor.walls.of.len()).flat_map(|n| (0..ALL).map(move |k| (n, k))).filter(|(n, k)| { let w = &self.floor.walls.of[*n]; w.has(*k) && w.sound[*k] <= 0. }).collect();
            if out.is_empty() {
                let adrift = self.wall_adrift();
                let mut told = vec![];
                for (n, k) in &adrift {
                    let w = &mut self.floor.walls.of[*n];
                    if w.hang[*k] == 0. && !told.contains(n) { told.push(*n); }
                    w.hang[*k] += DT;
                    if w.hang[*k] >= HANGS { out.push((*n, *k)); }
                }
                for n in told {
                    let w = &self.floor.walls.of[n];
                    let low = adrift.iter().filter(|a| a.0 == n).map(|a| a.1).min().map_or(1., |k| w.span(k / 4).0);
                    self.wall_tells(n, low, 12, SAYS_AGAIN);
                }
                // It hangs there a while yet, for whoever is under it. What stands elsewhere does not wait for that.
                hangs = !adrift.is_empty();
            }
            if !out.is_empty() {
                out.sort_by_key(|(n, k)| (k / 4, *n, *k));
                let mut gone = 0;
                while gone < OUTS && !out.is_empty() {
                    let (n, k) = out.remove(0);
                    // Two that lie side by side go as one.
                    let with = [1, 2].into_iter().map(|b| k ^ b).find(|j| out.contains(&(n, *j)));
                    if let Some(j) = with { out.retain(|o| *o != (n, j)); }
                    self.wall_sheds(n, k, with);
                    gone += 1;
                }
                self.wall_rounds(SETTLES, false);
                return;
            }
            self.floor.walls.loose = hangs;
        }
        let busy: Vec<bool> = self.floor.walls.of.iter().map(|w| w.busy).collect();
        self.wall_rounds(ROUNDS, true);
        let mut worst = (1., 0, 0, 0);
        for n in 0..self.floor.walls.of.len() { if !busy[n] && self.floor.walls.over == 0. { continue; } self.floor.walls.of[n].asks = 0.; for k in 0..ALL { if self.floor.walls.of[n].has(k) && self.floor.walls.of[n].hang[k] == 0. { for d in [0, 1, 2, 3, DOWN] {
            let a = self.wall_asked(n, k, d);
            self.floor.walls.of[n].asks = a.max(self.floor.walls.of[n].asks);
            if a > worst.0 { worst = (a, n, k, d); }
        } } } }
        if worst.0 <= 1. {
            self.floor.walls.over = 0.;
            return;
        }
        let was = self.floor.walls.over;
        self.floor.walls.over += DT;
        let (_, n, k, d) = worst;
        let (x, y, h) = { let w = &self.floor.walls.of[n]; (w.x as f32 + 0.5, w.y as f32 + 0.5, w.span(k / 4).0) };
        // It says so before it comes down, as a roof does, and goes on saying it: the crack grows, and more runs out of it.
        if was == 0. { self.wall_tells(n, h, 4, SAYS); }
        else if (was / TELLS) as u32 != (self.floor.walls.over / TELLS) as u32 {
            self.rain(x, y, 0.5, h.max(0.1), 3 + (was / TELLS) as usize);
            for (side, s) in SIDES.iter().enumerate() { if self.floor.tile(x + s.0 as f32, y + s.1 as f32).open() {
                let g = self.floor.ground_at(x + s.0 as f32, y + s.1 as f32);
                let along = if s.0 != 0 { 0.25 + 0.5 * (k >> 1 & 1) as f32 } else { 0.25 + 0.5 * (k & 1) as f32 };
                self.building.mark(x as i32, y as i32, Chip { side: side as u8, along, h: h.max(g + 0.1), r: GROWS });
            } }
        }
        if self.floor.walls.over < HOLDS_ON { return; }
        self.floor.walls.over -= CRACKS_EVERY;
        if let Next::Block(m, j) = self.wall_next(n, k, d) { self.floor.walls.of[m].cut[back(d)] |= 1 << j; }
        self.floor.walls.of[n].cut[d] |= 1 << k;
        self.floor.walls.loose = true;
        { let (x, y) = (self.floor.walls.of[n].x, self.floor.walls.of[n].y); self.floor.walls.stir(x, y); }
        self.events.push(Event { kind: Ev::Chip, x, y, h, n: gem_matter::Figure::Block as usize as f32, cells: 40, mob: None });
        self.rain(x, y, 0.45, h.max(0.1), 3);
    }

    /// Dust from the joint and a groan, over the very spot: whoever is under it has until it goes. Not `again` so soon.
    fn wall_tells(&mut self, n: usize, h: f32, dust: usize, again: f32) {
        let (x, y, of) = { let w = &self.floor.walls.of[n]; (w.x as f32 + 0.5, w.y as f32 + 0.5, w.of) };
        self.rain(x, y, 0.5, h.max(0.1), dust);
        // One groan for all of it that goes together.
        let last = self.floor.walls.said;
        if last.2 > 0. && self.time - last.2 < again && (last.0 - x).hypot(last.1 - y) < TOGETHER { return; }
        self.floor.walls.said = (x, y, self.time);
        self.events.push(Event { kind: Ev::Groan, x, y, h, n: of as usize as f32 + 0.95, ..Default::default() });
    }
    /// What of the walls there is to hear: of those that lie together only the one that is worst off.
    pub(crate) fn walls_strained(&self) -> Vec<(usize, f32)> {
        let all: Vec<(usize, f32)> = self.floor.walls.of.iter().enumerate().map(|(n, w)| (n, w.strain())).filter(|s| s.1 > 0.).collect();
        let far = |a: usize, b: usize| { let (a, b) = (&self.floor.walls.of[a], &self.floor.walls.of[b]); ((a.x - b.x) as f32).hypot((a.y - b.y) as f32) };
        all.iter().copied().filter(|&(n, s)| !all.iter().any(|&(m, t)| m != n && (t > s || t == s && m < n) && far(n, m) < TOGETHER)).collect()
    }
    /// Flames eat what burns of a wall beside them, the near side first, as high as they reach; what is eaten is ash.
    pub(crate) fn walls_burn(&mut self) {
        if !self.sim.beat.is_multiple_of(BURNS_EVERY) { return; }
        for (x, y) in self.fires.iter().map(|f| (f.x, f.y)).collect::<Vec<_>>() { for s in SIDES {
            let (bx, by) = (x + s.0, y + s.1);
            if !self.wall_gives(bx, by) || self.building.weak_at(bx, by).is_some() { continue; }
            let of = self.floor.faced((by * self.floor.w + bx) as usize);
            if of.row().tinder <= 0. { continue; }
            let n = self.wall_laid(bx, by);
            let top = self.floor.ground_at(x as f32 + 0.5, y as f32 + 0.5) + FLAME;
            let w = &mut self.floor.walls.of[n];
            let mut ash = vec![];
            for q in w.courses() { if w.span(q).0 >= top { break; } for u in 0..2 {
                // Of the two behind each other here, the one the flame is at.
                let (near, far) = match s { (1, _) => (u * 2, u * 2 + 1), (-1, _) => (u * 2 + 1, u * 2), (_, 1) => (u, u + 2), _ => (u + 2, u) };
                let Some(k) = [near, far].into_iter().map(|j| q * 4 + j).find(|k| w.held >> k & 1 == 1) else { continue };
                let was = w.worn(k);
                w.sound[k] -= w.stuffs[k].row().tinder * BURNS * BURNS_EVERY as f32 * DT;
                self.floor.walls.wears += (w.worn(k) != was) as u32;
                if w.sound[k] <= 0. { ash.push(k); }
            } }
            w.busy = true;
            if ash.is_empty() { continue; }
            for k in &ash { w.held &= !(1 << k); }
            let h = w.span(ash[0] / 4).0;
            self.floor.walls.loose = true;
            self.floor.walls.rev += 1;
            self.building.rev += 1;
            self.floor.walls.stir(bx, by);
            self.floor.walls.went.extend(ash.iter().map(|k| (bx, by, *k)));
            self.rain(bx as f32 + 0.5, by as f32 + 0.5, 0.5, h.max(0.1), 8);
            self.wall_opens(n, false);
            self.wall_bared(n);
        } }
    }

    /// A block, and the one it goes with, is out of the wall and a piece by itself.
    fn wall_sheds(&mut self, n: usize, k: usize, with: Option<usize>) {
        let (x, y, shove, span, of) = { let w = &mut self.floor.walls.of[n]; w.held &= !(1 << k | with.map_or(0, |j| 1 << j)); (w.x, w.y, w.shove[k], w.span(k / 4), w.stuffs[k]) };
        self.floor.walls.rev += 1;
        self.floor.walls.stir(x, y);
        self.floor.walls.went.extend([Some(k), with].into_iter().flatten().map(|k| (x, y, k)));
        self.building.rev += 1;
        // Where it was, and which way it lies.
        let at = |j: usize| (x as f32 + 0.25 + 0.5 * (j & 1) as f32, y as f32 + 0.25 + 0.5 * (j >> 1 & 1) as f32);
        let (a, b) = (at(k), at(with.unwrap_or(k)));
        let mut mid = ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
        self.wall_opens(n, false);
        let i = (y * self.floor.w + x) as usize;
        if !self.floor.tiles[i].open() {
            // There is no room for it in there: it comes out on the side it was knocked to, or the nearest there is.
            let to = (mid.0 - x as f32 - 0.5 + shove.0, mid.1 - y as f32 - 0.5 + shove.1);
            let Some(s) = SIDES.into_iter().filter(|s| self.floor.tile((x + s.0) as f32 + 0.5, (y + s.1) as f32 + 0.5).open()).max_by(|p, q| (p.0 as f32 * to.0 + p.1 as f32 * to.1).total_cmp(&(q.0 as f32 * to.0 + q.1 as f32 * to.1))) else { return };
            if s.0 != 0 { mid.0 = x as f32 + 0.5 + s.0 as f32 * 0.78; } else { mid.1 = y as f32 + 0.5 + s.1 as f32 * 0.78; }
            // What was behind comes out after what was before it, not into it: two in one place would hold each other up in the air.
            let there = |w: &World, m: (f32, f32)| { let z = span.0 + BLOCK / 2.; w.lost.iter().any(|l| l.figure == gem_matter::Figure::Block && (l.at.0 - m.0).hypot(l.at.1 - m.1) < BLOCK * 0.8 && (l.at.2 + w.floor.ground_at(l.at.0, l.at.1) - z).abs() < BLOCK * 0.8) };
            if there(self, mid) {
                mid = (mid.0 + s.0 as f32 * BLOCK, mid.1 + s.1 as f32 * BLOCK);
                if !self.floor.tile(mid.0, mid.1).open() || there(self, mid) { self.rain(mid.0 - s.0 as f32 * BLOCK, mid.1 - s.1 as f32 * BLOCK, 0.3, span.0.max(0.1), 24); return self.wall_bared(n); }
            }
        }
        // Along y if its two halves lie that way.
        let turn = with.is_some_and(|j| j ^ k == 2);
        // On a heap that is high enough already it goes to bits: nobody is to be walled in by what they broke.
        if self.lost.iter().filter(|l| l.figure == gem_matter::Figure::Block && (l.at.0 - mid.0).hypot(l.at.1 - mid.1) < HEAP_R).count() >= HEAP { self.rain(mid.0, mid.1, 0.3, span.0.max(0.1), 24); return self.wall_bared(n); }
        // The figure is two stones along y as it is posed; one alone is the half of it on that side.
        let (face, foot) = (if turn || with.is_none() { 0. } else { std::f32::consts::FRAC_PI_2 }, span.0 - self.floor.ground_at(mid.0, mid.1));
        let (r, v) = { let id = self.sim.next_id; let mut d = crate::rng::Rng::named(self.seed ^ id.wrapping_mul(0x9e37_79b1), "stone"); (V(d.between(-0.8, 0.8), d.between(-0.8, 0.8), d.between(-0.5, 0.5)), V(shove.0 * 1.3 + d.between(-0.2, 0.2), shove.1 * 1.3 + d.between(-0.2, 0.2), 0.)) };
        let (pair, beaten) = (with.is_some(), self.floor.walls.of[n].sound[k] <= 0.);
        let fell = self.block_falls(gem_matter::Figure::Block, V(mid.0, mid.1 - if pair { 0. } else { BLOCK / 2. }, foot.max(0.02)), face, of, |q| pair || q.1 > 0., v, V(-v.1, v.0, 0.) * 0.8 + r);
        // What was beaten out of it is cracked all through.
        if let Some(l) = fell.filter(|_| beaten) { self.shard_spent(l); }
        self.wall_bared(n);
    }
    /// The roof has nothing to lie on there any more, if that was the last at the top.
    fn wall_bared(&mut self, n: usize) {
        let w = &self.floor.walls.of[n];
        let i = (w.y * self.floor.w + w.x) as usize;
        if w.held >> (w.last() * 4) & 15 == 0 && !std::mem::replace(&mut self.floor.walls.of[n].bare, true) { self.frame_unwalled(i); }
    }

    /// Whether one can see through a tile of wall now, or walk. `was`: a line says so, and what hung there or came down is in that already.
    fn wall_opens(&mut self, n: usize, was: bool) {
        let (x, y) = { let w = &self.floor.walls.of[n]; (w.x, w.y) };
        let i = (y * self.floor.w + x) as usize;
        if self.floor.tiles[i].open() { return self.wall_roofs(n); }
        let w = &self.floor.walls.of[n];
        let Some(ground) = self.floor.walls.may.get(i).copied().flatten() else { return };
        if (0..ALL).any(|k| w.has(k) && in_the_way(w.span(k / 4), ground)) {
            if self.floor.flags[i] & OPAQUE != 0 && w.pierced(ground + SEEN.0, ground + SEEN.1) { self.floor.flags[i] = SOLID; self.sim.dirty = true; }
            return;
        }
        let room = SIDES.into_iter().map(|s| self.floor.room_at[((y + s.1) * self.floor.w + x + s.0) as usize]).find(|r| *r >= 0).unwrap_or(-1);
        if !was { self.wall_let_go(x, y); }
        self.wall_under(x, y);
        walled_about(&mut self.floor, x, y);
        self.floor.open_up(x, y, room, ground);
        let mut may = std::mem::take(&mut self.floor.walls.may);
        may_too(&self.floor, &mut may, &[(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        self.floor.walls.may = may;
        self.wall_roofs(n);
        self.sim.gaps.push(Weak { x, y, room, ground, left: 0. });
        self.sim.dirty = true;
        if was { return; }
        let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
        self.emit(Ev::WallFall, cx, cy, 0.);
        self.noise(cx, cy, crate::tuning::building::FALL_HEARD, true);
        self.rain(cx, cy, 0.45, ground + DOOR_H, 60);
    }
    /// The roof about a tile was made while that was wall: it is reckoned out before that opens.
    pub(crate) fn wall_under(&mut self, x: i32, y: i32) {
        for s in SIDES { let j = ((y + s.1) * self.floor.w + x + s.0) as usize; if self.floor.tiles[j].open() { self.frame_at(j); } }
    }
    /// How high it is under what is left of the wall over an opening.
    fn wall_roofs(&mut self, n: usize) {
        let w = &self.floor.walls.of[n];
        let i = (w.y * self.floor.w + w.x) as usize;
        let g = self.floor.ground[i];
        let over = |j: usize| w.courses().filter(|c| w.has(c * 4 + j) && !in_the_way(w.span(*c), g) && w.span(*c).0 > g + 1.).map(|c| w.span(c).0).fold(w.hi, f32::min);
        let top = (0..4).map(over).fold(f32::MIN, f32::max);
        if self.floor.ceil[i] != top { self.floor.ceil[i] = top; self.floor.walls.rev += 1; }
    }
    /// For `scene`: a tile that somebody had opened is open. Says whether it is one that may be.
    pub(crate) fn wall_was_open(&mut self, x: i32, y: i32) -> bool {
        let i = (y * self.floor.w + x) as usize;
        let Some(ground) = self.floor.walls.may.get(i).copied().flatten().filter(|_| !self.floor.tiles[i].open()) else { return false };
        let n = self.wall_laid(x, y);
        let w = &mut self.floor.walls.of[n];
        for k in 0..ALL { if in_the_way(w.span(k / 4), ground) { w.held &= !(1 << k); } }
        self.wall_opens(n, true);
        self.floor.tiles[i].open()
    }
    /// What hung on a wall that is going comes off it.
    pub(crate) fn wall_let_go(&mut self, x: i32, y: i32) {
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            let o = t.out();
            if t.gone || !falls_off(t.kind) || ((t.x - o.0 * 0.5).floor() as i32, (t.y - o.1 * 0.5).floor() as i32) != (x, y) { continue; }
            match t.kind { ThingKind::Torch => self.spill(i, o.1.atan2(o.0)), ThingKind::Shelf => self.smash(i), _ => self.floor.things[i].gone = true }
        }
    }

    /// For `scene`: which blocks of which tiles are there.
    pub(crate) fn walls_text(&self) -> String {
        // By where they are, and not by which was bitten into first: a line read back lays those that are open before the others.
        // From where to where one reaches goes with it, for that was reckoned from what stood about it then.
        let mut all: Vec<_> = self.floor.walls.of.iter().collect();
        all.sort_by_key(|w| (w.y, w.x));
        all.iter().map(|w| format!(" blocks={},{},{:x},{},{}", w.x, w.y, w.held, w.lo, w.hi)).collect()
    }
    pub(crate) fn walls_from(&mut self, v: &str) -> Option<()> {
        let v: Vec<&str> = v.split(',').collect();
        let (x, y, held, ends) = match v[..] { [x, y, held] => (x, y, held, None), [x, y, held, lo, hi] => (x, y, held, Some((lo.parse::<f32>().ok()?, hi.parse::<f32>().ok()?))), _ => return None };
        let (x, y, held): (i32, i32, u64) = (x.parse().ok()?, y.parse().ok()?, u64::from_str_radix(held, 16).ok()?);
        if x < 1 || y < 1 || x >= self.floor.w - 1 || y >= self.floor.h - 1 { return None; }
        let n = self.wall_laid(x, y);
        let w = &mut self.floor.walls.of[n];
        if let Some((lo, hi)) = ends {
            if !(LOWEST..=hi).contains(&lo) || hi > LOWEST + COURSES as f32 * BLOCK { return None; }
            (w.lo, w.hi, w.held) = (lo, hi, 0);
            for c in w.courses() { w.held |= 15 << (c * 4); }
        }
        w.held &= held;
        self.floor.walls.loose = true;
        self.floor.walls.stir(x, y);
        self.wall_opens(n, true);
        Some(())
    }
    /// The blocks of a tile between two heights in the world, out of it.
    pub fn lab_blocks_out(&mut self, x: i32, y: i32, from: f32, to: f32) {
        let n = self.wall_laid(x, y);
        let w = &mut self.floor.walls.of[n];
        for k in 0..ALL { let s = w.span(k / 4); if w.has(k) && s.1 > from + 0.01 && s.0 < to - 0.01 { w.sound[k] = 0.; } }
        self.floor.walls.loose = true;
    }
    /// One block of a tile, out of it.
    pub fn lab_block_out(&mut self, x: i32, y: i32, k: usize) {
        let n = self.wall_laid(x, y);
        self.floor.walls.of[n].sound[k] = 0.;
        self.floor.walls.loose = true;
    }
    /// The lab's room with a wall across it, of what a biome builds with, that may be opened.
    pub fn lab_walls(seed: u32, biome: Biome, thick: i32) -> World {
        let mut f = Floor::lab(seed);
        f.rooms[0].biome = biome;
        for x in 7..7 + thick { for y in 2..12 { let i = (y * f.w + x) as usize; if !(5..=6).contains(&y) { (f.tiles[i], f.flags[i], f.room_at[i]) = (Tile::Wall, SOLID | OPAQUE, -1); } } }
        f.things.retain(|t| !(6.5..=8. + thick as f32).contains(&t.x));
        for (k, t) in f.things.iter_mut().enumerate() { t.id = k; }
        let mut w = World::lab_on(f);
        w.mobs.clear();
        (w.player.x, w.player.y, w.player.face) = (5.5, 8.5, 0.);
        (w.player.lives, w.player.max_lives, w.player.charges) = (9, 9, 12);
        w.player.weapons = crate::data::Weapon::MADE.to_vec();
        w.sim.checkpoint.clear();
        w.building.weak.clear();
        w
    }
}
/// Whether a course that reaches from here to there is in somebody's way who stands on that ground.
fn in_the_way(s: (f32, f32), ground: f32) -> bool { s.1 > ground + STEP + 0.05 && s.0 < ground + HEAD }
