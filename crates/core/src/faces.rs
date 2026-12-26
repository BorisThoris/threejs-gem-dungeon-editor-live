//! What fire, water and cold leave on the faces of walls and on ceilings: soot, wet and rime, in cells as wide as those the pools lie
//! in and as high. The floor has its own (`traces.rs`). Soot goes where the smoke of a fire does, up; water climbs from a wet foot as
//! high as the stuff of the wall lets it, and dries as fast as that does; rime stands over what is rimed, higher where the wall is wet, and
//! keeps the wet in. A cell goes with the stone it is on. What a wall suffers it suffers by these: its joints (`seeps.rs`), how it burns
//! (`walls_burn`), and what can hold on to it (`roots.rs`). What grows up them is here too, and lives by `climbs.rs`.
//! Nothing is kept of a wall nobody has done anything to: how damp the ground under it makes it anybody can work out (`face_rest`).

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::age::from_ground;
use crate::building::SIDES;
use crate::map::Floor;
use crate::nav::sees;
use crate::state::*;
use crate::traces::Trace;
use crate::tuning::{DT, faces::*, seeps::{BLACK, RIMED}, senses::{RIME_LASTS, RIME_TAKES, SLICES}, wet::CELLS};
use gem_matter::{GRAIN, Stuff};
use gem_matter::damp::Damp;
use std::collections::{BTreeMap, BTreeSet};

/// Which side of a tile it is: one of `SIDES` for a wall, as it looks out, and this for what is over an open tile.
pub const OVER: usize = 4;
/// A cell of a face: whose tile, which side, how far along that (east or south), and how high in the world, or on a ceiling how far south.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Spot { pub tile: u32, pub side: u8, pub up: i16, pub along: u8 }
crate::pack::pack!(Spot { tile, side, up, along });

#[derive(Clone, Default, Debug)]
pub struct Faces { /// Goes up when anything can be seen to be different.
    pub rev: u32, /// What `rev` was when a face last did, by whose tile and which side; and before that nobody knows.
    touched: BTreeMap<(u32, u8), u32>, since: u32, /// How much there is in a cell of each kind of `Trace`, 0 to 255. Only cells with anything on them.
    of: BTreeMap<Spot, [u8; 3]>, /// Which of them are frozen through, until they have thawed; and what has frozen or gone black since a wall was last asked.
    iced: BTreeSet<Spot>, /// What grows on them, and how thick, 0 to 255.
    pub(crate) green: BTreeMap<Spot, (Stuff, u8)>, pub(crate) froze: Vec<Spot>, pub(crate) seared: Vec<Spot> }
impl crate::pack::Pack for Faces {
    fn put(&self, o: &mut crate::pack::Out) { (self.of.iter().map(|(s, l)| (*s, *l)).collect::<Vec<_>>(), self.iced.iter().copied().collect::<Vec<_>>(), (self.froze.clone(), self.seared.clone()), self.green.iter().map(|(s, g)| (*s, *g)).collect::<Vec<_>>()).put(o); }
    fn get(i: &mut crate::pack::In) -> Option<Faces> { let (of, iced, (froze, seared), green) = Kept::get(i)?; Some(Faces { rev: 0, touched: BTreeMap::new(), since: 0, of: of.into_iter().collect(), iced: iced.into_iter().collect(), green: green.into_iter().collect(), froze, seared }) }
    fn shape(s: &mut crate::pack::Shape) { Kept::shape(s); }
}
type Kept = (Vec<(Spot, [u8; 3])>, Vec<Spot>, (Vec<Spot>, Vec<Spot>), Vec<(Spot, (Stuff, u8))>);
fn ends(tile: u32, side: u8) -> std::ops::RangeInclusive<Spot> { Spot { tile, side, up: i16::MIN, along: 0 }..=Spot { tile, side, up: i16::MAX, along: u8::MAX } }
/// How thick growth is in steps that can be told apart, 0 to 4.
pub fn thick(much: u8) -> u8 { much.div_ceil(64) }
/// Steps that can be told apart: whoever draws them is told of no less.
pub const SHADES: u8 = 8;

impl Faces {
    pub fn all(&self) -> impl Iterator<Item = (&Spot, &[u8; 3])> { self.of.iter() }
    fn touch(&mut self, s: Spot) { self.rev = self.rev.wrapping_add(1); self.touched.insert((s.tile, s.side), self.rev); }
    /// Everything may be other than it was.
    pub(crate) fn anew(&mut self) { self.touched.clear(); self.since = self.rev; }
    /// The faces that have changed since `rev` was so much; None if that cannot be told.
    pub fn changed(&self, rev: u32) -> Option<impl Iterator<Item = (u32, u8)> + '_> { (rev >= self.since && rev <= self.rev).then(|| self.touched.iter().filter(move |t| *t.1 > rev).map(|t| *t.0)) }
    /// What lies on one face, and what grows on it.
    pub fn on(&self, tile: u32, side: u8) -> impl Iterator<Item = (&Spot, &[u8; 3])> { self.of.range(ends(tile, side)) }
    pub fn green_on(&self, tile: u32, side: u8) -> impl Iterator<Item = (&Spot, &(Stuff, u8))> { self.green.range(ends(tile, side)) }
    pub fn green(&self) -> impl Iterator<Item = (&Spot, &(Stuff, u8))> { self.green.iter() }
    /// So thick it grows there from now on; and so much less of it does.
    pub(crate) fn greens(&mut self, at: Spot, s: Stuff, much: u8) { let was = self.green.insert(at, (s, much)); if was.is_none_or(|g| (g.0, thick(g.1)) != (s, thick(much))) { self.touch(at); } }
    pub(crate) fn thins(&mut self, at: Spot, by: u8) {
        let Some((s, was)) = self.green.get(&at).copied() else { return };
        if was > by { self.greens(at, s, was - by); } else { self.green.remove(&at); self.touch(at); }
    }
    pub fn level(&self, k: Trace, at: Spot) -> u8 { self.of.get(&at).map_or(0, |l| l[k as usize]) }
    pub(crate) fn sane(&self, tiles: usize) -> bool { self.of.keys().chain(&self.iced).chain(&self.froze).chain(&self.seared).chain(self.green.keys()).all(|s| (s.tile as usize) < tiles && s.side as usize <= OVER && (s.along as i32) < CELLS) }
    /// All of it as numbers for the tape.
    pub(crate) fn told(&self, mut to: impl FnMut(u64)) {
        let is = |s: &Spot| (s.tile as u64) << 32 | (s.side as u64) << 24 | (s.up as u16 as u64) << 8 | s.along as u64;
        for (s, l) in &self.of { to(is(s)); to(l.iter().fold(0, |n, l| n << 8 | *l as u64)); }
        to(self.iced.len() as u64);
        for (s, g) in &self.green { to(is(s)); to((g.0 as u64) << 8 | g.1 as u64); }
        for of in [&self.froze, &self.seared] { to(of.len() as u64); for s in of { to(is(s)); } }
    }
    /// Towards `to` by no more than `by`, and never less than there is.
    fn grow(&mut self, k: Trace, at: Spot, to: f32, by: f32) {
        let was = self.level(k, at);
        let to = to.clamp(0., 255.).smaller(was as f32 + by.larger(1.)) as u8;
        if to <= was { return; }
        self.of.entry(at).or_default()[k as usize] = to;
        if k == Trace::Char && was < BLACK && to >= BLACK { self.seared.push(at); }
        if k == Trace::Rime && to >= RIMED && !self.iced.contains(&at) {
            self.iced.insert(at);
            if self.level(Trace::Damp, at) >= WET { self.froze.push(at); }
        }
        if to / SHADES != was / SHADES { self.touch(at); }
    }
}

impl Floor {
    /// How damp a wall is at a height over the ground before it that nobody has wetted, 0 to 1.
    pub fn face_rest(&self, x: i32, y: i32, high: f32) -> f32 {
        let of = self.faced((y * self.w + x) as usize);
        from_ground(self.wet_ground(x, y), of, high).over(of)
    }
    /// The middle of a cell of a wall, in the world.
    pub(crate) fn spot_at(&self, s: Spot) -> (f32, f32, f32) {
        let (d, u) = (SIDES[s.side as usize], (s.along as f32 + 0.5) / CELLS as f32);
        let k = |c: u32, d: i32| c as f32 + if d == 0 { u } else { 0.5 + d as f32 * 0.5 };
        (k(s.tile % self.w as u32, d.0), k(s.tile / self.w as u32, d.1), (s.up as f32 + 0.5) / CELLS as f32)
    }
    /// Every cell of a wall or a ceiling that is seen from a point and less than 1 from it, and how far that is. `r`: how far 1 is along the ground and down; it is `up` times that upwards.
    /// `broad`: so far to each side of the point it is still 0.
    pub(crate) fn faces_about(&self, at: (f32, f32, f32), r: f32, up: f32, broad: f32) -> Vec<(Spot, f32)> {
        let (n, k) = ((r + broad).ceil() as i32, CELLS as f32);
        let (cx, cy) = (at.0.floor() as i32, at.1.floor() as i32);
        let far = |x: f32, y: f32, z: f32| { let (h, past) = (z - at.2, |v: f32| (v.abs() - broad).larger(0.)); (past(x - at.0).hypotenuse(past(y - at.1)) / r).hypotenuse(h / if h > 0. { r * up } else { r }) };
        let mut out = vec![];
        for (x, y) in (-n..=n).flat_map(|b| (-n..=n).map(move |a| (cx + a, cy + b))) {
            if x < 1 || y < 1 || x >= self.w - 1 || y >= self.h - 1 { continue; }
            let i = (y * self.w + x) as usize;
            if !self.tiles[i].open() { continue; }
            let (low, top) = (self.ground[i], self.ceil[i]);
            // Under the sky there is nothing over it, and a wall ends somewhere.
            let sky = self.is_land() && top >= crate::land::SKY;
            let high = top.smaller(at.2 + r * up);
            let mid = (x as f32 + 0.5, y as f32 + 0.5);
            for (s, d) in SIDES.iter().enumerate() {
                let j = ((y + d.1) * self.w + x + d.0) as usize;
                if self.tiles[j].open() || self.door_at[j] >= 0 { continue; }
                let face = (mid.0 + d.0 as f32 * 0.45, mid.1 + d.1 as f32 * 0.45);
                // It looks back at whoever is before it.
                if far(face.0, face.1, at.2) >= 1.2 || !sees(self, at, (face.0, face.1, at.2.clamp(low + 0.1, (high - 0.1).larger(low + 0.1))), false) { continue; }
                for along in 0..CELLS {
                    let u = (along as f32 + 0.5) / k - 0.5;
                    let (px, py) = if d.0 != 0 { (mid.0 + d.0 as f32 * 0.5, mid.1 + u) } else { (mid.0 + u, mid.1 + d.1 as f32 * 0.5) };
                    for v in (low * k).floor() as i32..(high * k).ceil() as i32 {
                        let f = far(px, py, (v as f32 + 0.5) / k);
                        if f < 1. { out.push((Spot { tile: j as u32, side: ((s + 2) % 4) as u8, up: v as i16, along: along as u8 }, f)); }
                    }
                }
            }
            if sky || !sees(self, at, (mid.0, mid.1, at.2), false) { continue; }
            for c in 0..CELLS * CELLS {
                let (a, b) = (c % CELLS, c / CELLS);
                let f = far(x as f32 + (a as f32 + 0.5) / k, y as f32 + (b as f32 + 0.5) / k, top);
                if f < 1. { out.push((Spot { tile: i as u32, side: OVER as u8, up: b as i16, along: a as u8 }, f)); }
            }
        }
        out
    }
}

/// What is so wet over what it is at rest, 0 to 1.
fn as_wet(s: Stuff, over: f32) -> Damp { let r = s.soaks().rest; Damp { wet: r + (1. - r) * over, ..Damp::rest(s) } }

impl World {
    /// How much there is of a trace on the face of a wall at a height in the world. `side` as in `Spot`, `along` 0 to 1.
    pub fn face_level(&self, k: Trace, (x, y): (i32, i32), side: usize, along: f32, z: f32) -> u8 {
        self.traces.faces.level(k, self.face_spot((x, y), side, along, z))
    }
    pub(crate) fn face_spot(&self, (x, y): (i32, i32), side: usize, along: f32, z: f32) -> Spot {
        let c = CELLS as f32;
        Spot { tile: (y * self.floor.w + x) as u32, side: side as u8, up: (z * c).floor() as i16, along: ((along * c) as i32).clamp(0, CELLS - 1) as u8 }
    }
    /// The faces of walls that a cell of the floor lies against: the cell of each at its foot, how high the ground is there and how high the roof.
    pub(crate) fn faces_beside(&self, c: u32) -> impl Iterator<Item = (Spot, f32, f32)> + use<'_> {
        let (x, y) = (c as i32 % self.traces.w, c as i32 / self.traces.w);
        SIDES.iter().enumerate().filter_map(move |(s, d)| {
            let (tx, ty) = ((x + d.0).div_euclid(CELLS), (y + d.1).div_euclid(CELLS));
            if (tx, ty) == (x / CELLS, y / CELLS) || tx < 0 || ty < 0 || tx >= self.floor.w || ty >= self.floor.h { return None; }
            let (j, i) = ((ty * self.floor.w + tx) as usize, ((y / CELLS) * self.floor.w + x / CELLS) as usize);
            if self.floor.tiles[j].open() || self.floor.door_at[j] >= 0 { return None; }
            let ground = self.floor.ground[i];
            Some((Spot { tile: j as u32, side: ((s + 2) % 4) as u8, up: (ground * CELLS as f32).floor() as i16, along: if d.0 != 0 { y } else { x }.rem_euclid(CELLS) as u8 }, ground, self.floor.ceil[i]))
        })
    }
    /// How damp what a wall is of, or lies in it, is there: by what has come on it, the ground it stands in, and the rain outdoors.
    pub fn face_damp(&self, of: Stuff, at: (i32, i32), side: usize, along: f32, z: f32) -> Damp {
        let (x, y) = at;
        let d = SIDES[side];
        let before = (x as f32 + 0.5 + d.0 as f32, y as f32 + 0.5 + d.1 as f32);
        let high = (z - self.floor.ground_at(before.0, before.1)).larger(0.);
        // A cell holds how damp its lower edge is, so between two it is in between.
        let row = (z * CELLS as f32).floor() / CELLS as f32;
        let [low, up] = [row, row + 1. / CELLS as f32].map(|z| self.face_level(Trace::Damp, at, side, along, z + 0.01) as f32 / 255.);
        let on = low + (up - low) * (z - row) * CELLS as f32;
        let rain = if self.sky.on && self.sky.over(self.floor.idx(before.0, before.1)) { self.sky.soaked * (1. - high / RAINS).larger(0.) } else { 0. };
        let ground = from_ground(self.floor.wet_ground(x, y), of, high);
        let mut wet = as_wet(of, on.larger(rain));
        if ground.wet > wet.wet { wet = ground; }
        if self.face_level(Trace::Rime, at, side, along, z) >= RIMED { wet.cold = 1.; }
        wet
    }
    /// Whether what clings to a wall can hold on there: not to ice, and soot comes off under it.
    pub(crate) fn face_holds(&self, at: gem_matter::V, ground: f32, out: gem_matter::V) -> bool {
        // On a floor or under a roof it lies or hangs by other things.
        let Some(side) = SIDES.iter().position(|d| d.0 as f32 * out.0 + d.1 as f32 * out.1 > 0.7) else { return true };
        let (x, y) = (at.0 - out.0 * 0.3, at.1 - out.1 * 0.3);
        let to = (x.floor() as i32, y.floor() as i32);
        let along = if SIDES[side].0 != 0 { at.1 - to.1 as f32 } else { at.0 - to.0 as f32 };
        [Trace::Rime, Trace::Char].into_iter().all(|k| self.face_level(k, to, side, along, at.2 + ground) < SLIPS)
    }
    /// Something lands on a cell, if there is a stone for it to land on.
    fn face_takes(&mut self, k: Trace, at: Spot, to: f32, by: f32) {
        if self.traces.faces.of.contains_key(&at) || there(&self.floor, at) { self.traces.faces.grow(k, at, to, by); }
    }
    /// Something as hot as fire at a point: its smoke blackens what stands about it, and more of that over it than beside it.
    /// What is wet or rimed there dries, and the wetter it still is the less sticks to it.
    pub(crate) fn faces_char(&mut self, x: f32, y: f32, r: f32, by: f32) {
        let at = (x, y, self.floor.ground_at(x, y) + FLAME);
        for (s, f) in self.floor.faces_about(at, r * REACHES, RISES, BROAD) {
            let mut by = by;
            if f < DRIES && let Some(l) = self.traces.faces.of.get_mut(&s) {
                let was = *l;
                for k in [Trace::Rime, Trace::Damp] { l[k as usize] = l[k as usize].saturating_sub((by * STEAMS).smaller(255.) as u8); }
                by *= 1. - l[Trace::Damp as usize] as f32 / 255.;
                if was.iter().zip(&*l).any(|(a, b)| a / SHADES != b / SHADES) { self.traces.faces.touch(s); }
            }
            // What grew there goes up in it, and blackens the stone the more.
            if self.traces.faces.sears(s) { by *= 2.; }
            self.face_takes(Trace::Char, s, LAYS * (1. - f), by);
        }
    }
    /// Water comes down about a point, and some of it on the walls.
    pub(crate) fn faces_spray(&mut self, x: f32, y: f32, r: f32) {
        let at = (x, y, self.floor.ground_at(x, y) + 0.1);
        for (s, f) in self.floor.faces_about(at, r, 1., 0.) { if s.side as usize != OVER { self.face_takes(Trace::Damp, s, 330. * (1. - f), 60.); } }
    }
    /// What lies at the foot of the walls, a part of all cells at a time, goes up them; and what is on them goes again.
    pub(crate) fn faces_step(&mut self, k: usize) {
        let secs = SLICES as f32 * DT;
        let mut to: Vec<(Trace, Spot, f32, f32)> = vec![];
        for c in self.traces.cells.iter().skip(k).step_by(SLICES).copied() {
            let (damp, rime) = (self.traces.level(Trace::Damp, c) as f32, self.traces.level(Trace::Rime, c) as f32);
            if damp == 0. && rime == 0. { continue; }
            for (foot, ground, top) in self.faces_beside(c) {
                let of = self.floor.faced(foot.tile as usize);
                for v in foot.up as i32..(top * CELLS as f32).ceil() as i32 {
                    let (high, edge) = (((v as f32 + 0.5) / CELLS as f32 - ground).larger(0.), (v as f32 / CELLS as f32 - ground).larger(0.));
                    let at = Spot { up: v as i16, ..foot };
                    // The more water there is in it the higher the cold goes, and the faster.
                    let is = self.traces.faces.level(Trace::Damp, at) as f32 / 255.;
                    let (wet, cold) = (from_ground(damp / 255., of, edge).over(of) * 255., rime * (1. - high / (RIMES * (1. + is))));
                    if wet <= 0. && cold <= 0. { break; }
                    // Ice is not drunk.
                    if wet > 0. && rime < RIMED as f32 { to.push((Trace::Damp, at, wet, 255. * secs * of.soaks().drinks)); }
                    if cold > 0. { to.push((Trace::Rime, at, cold, 255. * secs * (0.5 + is) * 2. * (1. / RIME_TAKES + 1. / RIME_LASTS))); }
                }
            }
        }
        for (t, at, much, by) in to { self.face_takes(t, at, much, by); }
        self.climbs_step(k, SLICES, secs);
        if k == 0 { self.faces_fade(secs); }
    }
    fn faces_fade(&mut self, secs: f32) {
        let (floor, Faces { of, iced, green, .. }) = (&self.floor, &mut self.traces.faces);
        if of.is_empty() { return; }
        // A stone that has come out took with it what was on it. Asked every time, and not by a number of the walls: a run taken up
        // from a save knows none, and would lose what the other still has.
        let mut seen: Vec<Spot> = vec![];
        of.retain(|s, l| {
            let (i, was) = (s.tile as usize, *l);
            let gone = floor.tiles[i].open() != (s.side as usize == OVER) || !there(floor, *s);
            if gone { seen.push(*s); iced.remove(s); return false; }
            let dries = if l[Trace::Damp as usize] == 0 || s.side as usize == OVER { DRIPS } else { floor.faced(i).soaks().dries };
            // Under what grows on it it stays damp longer.
            let dries = dries * (1. - KEEPS_WET * green.get(s).map_or(0., |g| g.1 as f32 / 255.));
            // What is frozen neither dries nor drips.
            let held = l[Trace::Rime as usize] >= RIMED;
            for (k, by) in [(Trace::Damp, dries), (Trace::Rime, 1. / RIME_LASTS)] {
                if held && k == Trace::Damp { continue; }
                let m = &mut l[k as usize]; *m = m.saturating_sub((255. * secs * by).larger(1.) as u8); }
            if *l == [0; 3] || was.iter().zip(&*l).any(|(a, b)| a / SHADES != b / SHADES) { seen.push(*s); }
            if l[Trace::Rime as usize] < RIMED / 3 { iced.remove(s); }
            *l != [0; 3]
        });
        for s in seen { self.traces.faces.touch(s); }
    }
}
/// Whether a stone of a wall that somebody has touched still lies where a cell is. Of any other all are there.
pub(crate) fn there(f: &Floor, s: Spot) -> bool {
    if s.side as usize == OVER { return true; }
    let (x, y) = (s.tile as i32 % f.w, s.tile as i32 / f.w);
    let Some(w) = f.walls.at(x, y) else { return true };
    let d = SIDES[s.side as usize];
    let (u, k) = ((s.along as f32 + 0.5) / CELLS as f32, |v: i32, d: i32, u: f32| if d == 0 { v as f32 + u } else { v as f32 + 0.5 + d as f32 * (0.5 - 2. * GRAIN) });
    let p = [k(x, d.0, u), k(y, d.1, u), (s.up as f32 + 0.5) / CELLS as f32].map(|v| (v / GRAIN).floor() as i16);
    // Those that belong beside it and reach in are among them.
    !w.into.iter().any(|b| (0..3).all(|i| b.from[i] <= p[i] && p[i] < b.to[i]) && !f.walls.stands(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::Stuff;
    /// What all this takes of a step while thirty tiles burn. The times are only told; that it says what changed is held.
    #[test]
    fn a_burning_floor_tells_which_faces_changed() {
        let mut w = World::new(3, crate::data::Delver::ALL[0]);
        let fw = w.floor.w;
        let beside: Vec<usize> = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i].open() && [1, fw as usize].iter().any(|d| !w.floor.tiles[i - d].open())).collect();
        let (mut own, mut all, mut told) = (0., 0., 0);
        let seen = |w: &World| {
            let f = &w.traces.faces;
            let mut all: BTreeMap<Spot, ([u8; 3], Option<(Stuff, u8)>)> = f.all().map(|(s, l)| (*s, (l.map(|v| v / SHADES), None))).filter(|(_, l)| l.0 != [0; 3]).collect();
            for (s, g) in f.green() { all.entry(*s).or_default().1 = Some((g.0, thick(g.1))); }
            all
        };
        let mut had = seen(&w);
        for t in 0..900 {
            if t % 15 == 0 { for k in 0..30 { let i = beside[(k * 37) % beside.len()] as i32; let (x, y) = ((i % fw) as f32 + 0.5, (i / fw) as f32 + 0.5); if k % 3 == 0 && t % 120 == 0 { w.lab_pour(Stuff::Water, x, y); } else { w.lab_light_only(x, y); } } }
            w.player.lives = 9;
            let (was, rev) = (std::time::Instant::now(), w.traces.faces.rev);
            w.step(&Input::default());
            all += was.elapsed().as_secs_f64() * 1e3;
            let named: std::collections::BTreeSet<(u32, u8)> = w.traces.faces.changed(rev).expect("nothing was taken back").collect();
            told += named.len();
            // Whatever could be drawn otherwise than before the step is on a face that was named.
            let now = seen(&w);
            for s in had.keys().chain(now.keys()) { assert!(had.get(s) == now.get(s) || named.contains(&(s.tile, s.side)), "step {t}: {s:?} {:?} -> {:?}", had.get(s), now.get(s)); }
            // Again by themselves: as much work as in the step.
            let was = std::time::Instant::now();
            w.faces_step(t % SLICES);
            for i in (t % SLICES..w.fires.len()).step_by(SLICES) { let f = w.fires[i]; w.faces_char(f.x as f32 + 0.5, f.y as f32 + 0.5, crate::tuning::senses::CHARS, 1.); }
            own += was.elapsed().as_secs_f64() * 1e3;
            had = seen(&w);
        }
        let n = w.traces.faces.of.len();
        println!("{n} cells, {} fires: {:.3} ms of {:.3} a step; {:.1} faces changed in one", w.fires.len(), own / 900., all / 900., told as f32 / 900.);
        assert!(n > 500 && told > 100);
        assert!(w.traces.faces.changed(w.traces.faces.rev + 1).is_none());
    }
    /// A wall that is as black as it gets and wet: a fire only dries it, and whoever draws it has to hear of that too.
    #[test]
    fn a_fire_that_only_dries_a_wall_tells_of_it() {
        let mut w = World::lab_walls(5, crate::map::Biome::Stone, 1);
        w.faces_char(6.5, 9.5, crate::tuning::senses::CHARS, 255.);
        let was: Vec<Spot> = w.traces.faces.of.keys().copied().collect();
        for l in w.traces.faces.of.values_mut() { *l = [0; 3]; l[Trace::Char as usize] = 255; l[Trace::Damp as usize] = 200; }
        let rev = w.traces.faces.rev;
        w.faces_char(6.5, 9.5, crate::tuning::senses::CHARS, 20.);
        let named: BTreeSet<(u32, u8)> = w.traces.faces.changed(rev).unwrap().collect();
        let dried: Vec<&Spot> = was.iter().filter(|s| w.traces.faces.level(Trace::Damp, **s) < 200 - SHADES).collect();
        assert!(!dried.is_empty() && dried.iter().all(|s| named.contains(&(s.tile, s.side))), "{} dried, {} faces named", dried.len(), named.len());
    }
}
