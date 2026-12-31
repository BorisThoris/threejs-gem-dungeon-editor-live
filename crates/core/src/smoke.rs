//! What hangs in the air, tile by tile: smoke under the ceiling, steam, spores, fumes, and the foul air of low places. All of
//! it is one field. Each kind goes to where there is less of it, through any way that is open, and out through the cracks by
//! and by; what each is and does is `Row::airs` in the bank. It dims what light there is, hides who stands behind it, gets
//! into throats, and some of it goes off at a flame.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::blame::Spark;
use crate::map::*;
use crate::pack::{In, Out, Pack, Shape};
use crate::state::*;
use crate::tuning::{DT, gas::*, senses::*, wet::CELLS};
use gem_matter::{Act, Can, Figure, Meet, Stuff, anatomy, bank::{Airs, SEARING, fumes, meet, sears}, plan, pose};
use std::sync::OnceLock;

/// Every stuff that has a way of hanging in the air. Smoke is first.
pub const HANGS: [Stuff; 6] = [Stuff::Ash, Stuff::Water, Stuff::Fungus, Stuff::Venom, Stuff::Damp, Stuff::Stone];
pub const KINDS: usize = HANGS.len();
/// How a kind behaves, by its place in `HANGS`.
pub fn airs(k: usize) -> &'static Airs { HANGS[k].row().airs.as_ref().expect("all of these do") }
/// Whether a stuff is nothing but air: it has no other name than the one it has there. Ash is a powder too, and water runs.
pub fn only_air(s: Stuff) -> bool { s.row().airs.as_ref().is_some_and(|a| a.name == s.row().name) }
pub fn kind_of(s: Stuff) -> Option<usize> { HANGS.iter().position(|h| *h == s) }
/// What comes down of a kind once it has hung there for long: what breaks small is dust, and lies as its own crumbs. The others are gone.
pub fn settles(k: usize) -> Option<Stuff> { crate::crumbs::settles_as(HANGS[k]) }
/// How many whole grains there are in so many tilefuls of dust.
fn grains(much: f64) -> u64 { (much * DUST_GRAINS as f64) as u64 }

/// So many kinds a save has that was written before there was dust: the first of them.
pub(crate) const DUSTLESS: usize = 5;
/// A number for each kind.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Each(pub [f64; KINDS]);
impl std::ops::Deref for Each { type Target = [f64; KINDS]; fn deref(&self) -> &[f64; KINDS] { &self.0 } }
impl std::ops::DerefMut for Each { fn deref_mut(&mut self) -> &mut [f64; KINDS] { &mut self.0 } }
impl Pack for Each {
    fn put(&self, o: &mut Out) { self.0.put(o); }
    fn get(i: &mut In) -> Option<Each> {
        if !i.before_dust { return Pack::get(i).map(Each); }
        let had: [f64; DUSTLESS] = Pack::get(i)?;
        Some(Each(std::array::from_fn(|k| had.get(k).copied().unwrap_or(0.))))
    }
    fn shape(s: &mut Shape) { if s.has_dust() { <[f64; KINDS]>::shape(s); } else { <[f64; DUSTLESS]>::shape(s); } }
}

/// What bad air has done to somebody so far.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lungs { /// Seconds of the worst air since the last cough, and world times: before which there is no other, and until which it slows.
    air: f32, next: f32, pub slow_until: f32, /// 0 to 1: how near steam is to having scalded them.
    scald: f32 }
crate::pack::pack!(Lungs { air, next, slow_until, scald });
#[cfg(test)]
impl Smoke {
    pub(crate) fn coughs_until(&mut self, t: f32) { (self.me.next, self.me.slow_until) = (t, t); }
    pub(crate) fn coughing(&self) -> f32 { self.me.slow_until }
}
impl Lungs {
    /// Whether anything has ever been the matter with them.
    pub(crate) fn has(&self) -> bool { self.air > 0. || self.next > 0. || self.slow_until > 0. || self.scald > 0. }
    pub(crate) fn decides(&self, n: &mut impl FnMut(u64)) { for v in [self.air, self.next, self.slow_until, self.scald] { n(v.to_bits() as u64); } }
}
/// A tile that is about to go up.
#[derive(Clone, Copy, Debug)]
struct Front { at: usize, due: f32, fuel: f32, by: Spark, from: (f32, f32) }
crate::pack::pack!(Front { at, due, fuel, by, from });

#[derive(Clone, Default)]
struct Vents {
    rev: u32,
    tiles: std::collections::BTreeMap<usize, (crate::masonry::Ports, crate::masonry::Vents)>,
}

#[derive(Clone, Default)]
pub struct Smoke {
    /// All of one kind by tile, as the floor has them, and then the next kind, in the order of `HANGS`: 0 clear, 1 as thick as it
    /// gets. Empty of anything when `any` is not set.
    pub thick: Vec<f32>, pub any: bool, /// There is something besides smoke.
    pub others: bool, /// Goes up whenever it moves.
    pub rev: u32, /// Of each kind, in tilefuls: all that ever came, and all that is gone again.
    pub came: Each, pub lost: Each,
    on: Vec<u32>, listed: Vec<bool>, moves: Vec<f32>, turn: u32, burns: bool,
    front: Vec<Front>, struck: Vec<u32>, pub(crate) me: Lungs, pub(crate) warned: f32, bubbles: u32, /// 0 to 1: how much of what burns has come to the lantern's flame, and whether that has been said here.
    pub(crate) tells: f32, pub(crate) told: bool, /// What has just come out, and hangs together yet.
    pub billows: Vec<crate::billows::Billow>,
    vents: Vents,
}
// `rev` is for whoever draws it; `listed` is `on` the other way round, and `moves` is nothing between two moves: `lie_again` makes both.
crate::pack::pack!(Smoke { thick, any, others, came, lost, on, turn, burns, front, struck, me, warned, bubbles, tells, told, billows } anew { rev: 0, listed: vec![], moves: vec![], vents: Vents::default() });
impl Smoke {
    /// What a save leaves out. None if what it says is not of a floor with `n` tiles, `w` wide.
    pub(crate) fn lie_again(&mut self, n: usize, w: usize) -> Option<()> {
        // The kinds lie one behind another, so one that such a save does not know has its place at the end.
        if self.thick.len() == n * DUSTLESS { self.thick.resize(n * KINDS, 0.); }
        (self.listed, self.moves) = (vec![false; n], vec![0.; n * KINDS]);
        let within = |i: usize| (w..n - w).contains(&i);
        let fits = self.thick.len() == n * KINDS && self.billows.iter().all(|b| b.sane(w as f32, (n / w) as f32)) && self.front.iter().all(|f| within(f.at));
        // No tile twice: it would move twice as fast.
        (fits && self.on.iter().all(|i| within(*i as usize) && !std::mem::replace(&mut self.listed[*i as usize], true))).then_some(())
    }
    pub(crate) fn of(f: &Floor, rev: u32) -> Smoke { let n = f.tiles.len(); Smoke { thick: vec![0.; n * KINDS], moves: vec![0.; n * KINDS], listed: vec![false; n], rev: rev + 1, warned: f32::MAX, ..Default::default() } }
    fn n(&self) -> usize { self.listed.len() }
    /// How much of a kind hangs over a tile.
    pub fn of_kind(&self, k: usize, i: usize) -> f32 { self.thick.get(k * self.n() + i).copied().unwrap_or(0.) }
    /// The tiles that have any.
    pub fn tiles(&self) -> &[u32] { &self.on }
    /// The one way in. Says how much of it there was room for.
    fn hangs_more(&mut self, k: usize, i: usize, much: f32) -> f32 {
        let at = k * self.n() + i;
        let got = much.smaller(1. - self.thick[at]).larger(0.);
        if got <= 0. || !self.listed[i] && !self.finds_place(i, got) { return 0.; }
        self.thick[at] += got;
        self.came[k] += got as f64;
        (self.any, self.others, self.burns) = (true, self.others || k > 0, self.burns || airs(k).fuel > 0.);
        got
    }
    /// A tile that had none is one more to look after. However much is poured before the thinnest are cleared away, there are never more
    /// than so many: then the thinnest of all makes way at once, or what comes stays out if it is thinner still.
    fn finds_place(&mut self, i: usize, much: f32) -> bool {
        if self.on.len() < TILES_MAX + POURS_OVER { self.on.push(i as u32); }
        else {
            let all = |t: u32| (0..KINDS).map(|k| self.of_kind(k, t as usize)).sum::<f32>();
            let Some((l, least)) = self.on.iter().map(|t| all(*t)).enumerate().min_by(|a, b| a.1.against(&b.1).then(self.on[a.0].cmp(&self.on[b.0]))) else { return false };
            if least >= much { return false; }
            // In its very place in the list, which somebody may be going through.
            let was = std::mem::replace(&mut self.on[l], i as u32) as usize;
            for k in 0..KINDS { self.lose(k, was, 2.); }
            self.listed[was] = false;
        }
        self.listed[i] = true;
        true
    }
    /// The one way out.
    fn lose(&mut self, k: usize, i: usize, much: f32) {
        let at = k * self.n() + i;
        let gone = much.smaller(self.thick[at]);
        self.thick[at] -= gone;
        self.lost[k] += gone as f64;
    }
    /// Between a tile and the one right under it in another place. What came to the one has now come to the other, and none is lost.
    pub(crate) fn goes_down(&mut self, i: usize, under: &mut Smoke, j: usize, area: f32) {
        if !self.any && !under.any || i >= self.n() || j >= under.n() { return; }
        let secs = SMOKE_EVERY as f32 * DT * area;
        for k in 0..KINDS {
            let (a, b) = (self.of_kind(k, i), under.of_kind(k, j));
            // What is light goes up by the same that what is heavy goes down.
            let pull = 1. - airs(k).rises * 2.;
            let (down, up) = (goes_by(k, a, b, pull, secs), goes_by(k, b, a, -pull, secs));
            let (from, fi, to, ti, much) = if down >= up { (&mut *self, i, &mut *under, j, down) } else { (&mut *under, j, &mut *self, i, up) };
            if much <= 0. { continue; }
            let got = to.hangs_more(k, ti, much);
            from.lose(k, fi, got);
            (from.lost[k], from.came[k]) = (from.lost[k] - got as f64, from.came[k] - got as f64);
            (from.rev, to.rev) = (from.rev + 1, to.rev + 1);
        }
    }
    /// All of it that decides how the world goes on, for the tape: nothing if there is none. What tells of it (`tells`, `told`,
    /// `bubbles`) is words, light and sound, and nothing follows from those.
    pub(crate) fn decides(&self, mut n: impl FnMut(u64)) {
        let bits = |v: f32| v.to_bits() as u64;
        let mut on = self.on.clone();
        on.sort_unstable();
        for i in &on { for k in 0..KINDS { let v = self.of_kind(k, *i as usize); if v > 0. { n((*i as u64) << 8 | k as u64); n(bits(v)); } } }
        for f in &self.front { n(f.at as u64); n(f.by as u64); for v in [f.due, f.fuel, f.from.0, f.from.1] { n(bits(v)); } }
        for i in &self.struck { n(*i as u64); }
        for b in &self.billows { b.decides(&mut n); }
        // The next whole grain of dust falls by how much has gone before it.
        for k in (0..KINDS).filter(|k| self.lost[*k] > 0. && settles(*k).is_some()) { n(self.lost[k].to_bits()); }
        if self.me.has() { self.me.decides(&mut n); }
        if self.any || !self.front.is_empty() { n(self.turn as u64); n(bits(self.warned)); }
    }
    /// Whether the books agree.
    pub(crate) fn audit(&self, f: &Floor) -> Result<(), String> {
        if self.on.len() > TILES_MAX + POURS_OVER { return Err(format!("{} tiles of gas", self.on.len())); }
        for k in 0..KINDS {
            let mut there = 0.;
            for i in 0..self.n() {
                let v = self.of_kind(k, i);
                if v == 0. { continue; }
                if !(0. ..=1.001).contains(&v) || !(f.tiles[i].open() || f.flags[i] & OPAQUE == 0) || !self.listed[i] { return Err(format!("{v} of {} on tile {i}, {:?}", airs(k).name, f.tiles[i])); }
                there += v as f64;
            }
            if (self.came[k] - self.lost[k] - there).abs() > 1e-3 * (1. + self.came[k]) { return Err(format!("{}: {} came, {} went, and there is {there}", airs(k).name, self.came[k], self.lost[k])); }
        }
        Ok(())
    }
}
/// How much of what there is of a kind over a tile is at a height, 0 the floor and 1 the ceiling: a little keeps to its own.
fn at(k: usize, much: f32, high: f32) -> f32 { if much <= 0. { 0. } else { much * ((DEEP.0 + DEEP.1 * much - (high - airs(k).rises).abs()) / EDGE).clamp(0., 1.) } }
/// How much of it goes from a tile with `a` to the next with `b`, which lies `down` lower, in so many seconds.
fn goes(k: usize, a: f32, b: f32, down: f32, secs: f32) -> f32 { goes_by(k, a, b, down * RUNS_DOWN * (1. - airs(k).rises * 2.).larger(0.), secs) }
/// The same, with so much more that drives it than there is more of it.
fn goes_by(k: usize, a: f32, b: f32, pull: f32, secs: f32) -> f32 {
    let more = a - b + pull;
    if more <= 0. { return 0.; }
    let goes = (more * (airs(k).spreads * secs).smaller(SHARE_MOST)).smaller(a * SHARE_MOST).smaller((1. - b).larger(0.) * SHARE_MOST);
    // Too thin a breath of it to stay there does not set out: else the edge would eat all of it.
    if b == 0. && goes < LEAST * 1.5 { 0. } else { goes }
}
/// The most of a stuff that is ever over `to`, if so much of it is let out at `from` and left alone in its room: for whoever
/// builds one and wants to know, before the `ground` is shaped. Nothing of it gets lost here, so it is never less than what comes to be.
pub(crate) fn comes_to(f: &Floor, stuff: Stuff, from: (i32, i32), much: f32, each: f32, to: (i32, i32), ground: impl Fn(i32, i32) -> f32) -> f32 {
    let Some(k) = kind_of(stuff) else { return 0. };
    let at = |t: (i32, i32)| (t.1 * f.w + t.0) as usize;
    let r = f.room_at[at(from)];
    comes_over(f, k, (0..f.tiles.len()).filter(|&i| f.room_at[i] == r && f.tiles[i].open() && f.flags[i] & OPAQUE == 0).collect(), from, much, each, &[at(to)], ground)[0]
}
/// The same over all of `there`, in order, for each of the tiles `to`.
#[allow(clippy::too_many_arguments)]
fn comes_over(f: &Floor, k: usize, there: Vec<usize>, from: (i32, i32), much: f32, each: f32, to: &[usize], ground: impl Fn(i32, i32) -> f32) -> Vec<f32> {
    let w = f.w as usize;
    let at = |t: (i32, i32)| (t.1 * f.w + t.0) as usize;
    let beside: Vec<[Option<usize>; 4]> = there.iter().map(|i| [i - 1, i + 1, i - w, i + w].map(|j| there.binary_search(&j).ok())).collect();
    let lies: Vec<f32> = there.iter().map(|i| ground((i % w) as i32, (i / w) as i32)).collect();
    let mut has = vec![0f32; there.len()];
    let far = |i: usize| ((i % w) as i32 - from.0).pow(2) + ((i / w) as i32 - from.1).pow(2);
    let (mut left, mut edge, mut been) = (much, vec![], vec![false; there.len()]);
    if let Ok(i) = there.binary_search(&at(from)) { edge.push(i); been[i] = true; }
    while left > 0. && let Some(n) = (0..edge.len()).min_by_key(|n| (far(there[edge[*n]]), there[edge[*n]])) {
        let i = edge.swap_remove(n);
        has[i] = left.smaller(each);
        left -= has[i];
        for j in beside[i].into_iter().flatten() { if !std::mem::replace(&mut been[j], true) { edge.push(j); } }
    }
    let to: Vec<Option<usize>> = to.iter().map(|t| there.binary_search(t).ok()).collect();
    let over = |has: &[f32]| to.iter().map(|t| t.map_or(0., |t| has[t])).collect::<Vec<f32>>();
    let mut most = over(&has);
    for _ in 0..(TRIED_FOR / TRIED_STEP) as usize {
        let was = has.clone();
        for (i, near) in beside.iter().enumerate().filter(|(i, _)| was[*i] > 0.) {
            for &j in near.iter().flatten() { let n = goes(k, was[i], was[j], lies[i] - lies[j], TRIED_STEP); has[i] -= n; has[j] += n; }
        }
        for (m, now) in most.iter_mut().zip(over(&has)) { *m = m.larger(now); }
    }
    most
}
/// Whether a floor that is done has no open fire where bad air gathers. Whoever filled the room could only guess how the ground would
/// lie, and what others light or let in later they do without asking. This follows the air over the ground there is, through every
/// way that stands open, and looks at all the flames.
pub(crate) fn keeps_to_itself(f: &Floor) -> bool {
    let w = f.w as usize;
    f.made.iter().filter(|m| m.what.hollows()).flat_map(|m| &m.lies).all(|l| {
        let (Some(k), from) = (kind_of(l.stuff), f.idx(l.x, l.y)) else { return true };
        let (mut there, mut been, mut n) = (vec![from], vec![false; f.tiles.len()], 0);
        been[from] = true;
        while n < there.len() {
            let i = there[n];
            n += 1;
            for j in f.beside(i) {
                let far = ((j % w) as f32 + 0.5 - l.x).hypotenuse((j / w) as f32 + 0.5 - l.y);
                if far < GATHERS && f.tiles[j].open() && f.flags[j] & OPAQUE == 0 && !std::mem::replace(&mut been[j], true) { there.push(j); }
            }
        }
        let flames: Vec<usize> = f.things.iter().filter(|t| !t.gone && is_alight(t) && !is_hung(t.kind)).map(|t| f.idx(t.x, t.y)).filter(|i| been[*i]).collect();
        there.sort_unstable();
        comes_over(f, k, there, (l.x as i32, l.y as i32), l.much, SUMP_EACH, &flames, |x, y| f.ground[(y * f.w + x) as usize]).into_iter().all(|much| !flame_lights(l.stuff, much * SUMP_SAFE))
    })
}
/// Whether a flame that stands on the floor would set off so much of a stuff.
pub(crate) fn flame_lights(stuff: Stuff, much: f32) -> bool { kind_of(stuff).is_some_and(|k| airs(k).fuel > 0. && at(k, much, FLAME) > LIGHTS) }

/// Whether what somebody is made of has to breathe: blood runs in it, or a good part of it is flesh.
pub fn breathes(f: Figure) -> bool {
    static ALL: [OnceLock<bool>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| anatomy(f).bleeds == Some(Stuff::Blood) || { let own = plan(f).slots.iter().filter(|s| !s.worn); let (all, flesh) = own.fold((0, 0), |n, s| (n.0 + 1, n.1 + matches!(s.stuff, Stuff::Flesh | Stuff::Blood) as usize)); flesh * 5 > all })
}
/// How tall a figure stands, in tiles.
pub(crate) fn tall(f: Figure) -> f32 {
    static ALL: [OnceLock<f32>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| { let mut parts = vec![]; pose(f, Act::Idle, 0., &mut parts); plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at).2).fold(0., Alike::larger) })
}
/// How high a head is carried, in rooms.
fn head(m: &Mob) -> f32 {
    if m.mode == Mode::Sleep { return 0.12; }
    ((m.h + tall(m.figure()) * 0.9) / ROOM).clamp(0., 1.)
}
/// How much harm a breath of each kind is, or how much fire is in it.
fn sickens(k: usize) -> bool { matches!(meet(HANGS[k], Stuff::Flesh), Some((Meet::Sicken, _))) }
fn damps(k: usize) -> bool { crate::wet::douses(HANGS[k]) }

impl World {
    /// Whether air goes through a tile now: through a hole in a wall too.
    pub(crate) fn airy(&self, i: usize) -> bool { let (n, w) = (self.floor.flags.len(), self.floor.w as usize); i >= w && i < n - w && self.floor.flags[i] & OPAQUE == 0 && !self.floor.courtyard_ward_tile(i) }
    /// Full volumes of air are in rooms, with narrow ways through cuts in the walls.
    fn gas_room(&self, i: usize) -> bool {
        self.airy(i) && (self.floor.tiles[i] != Tile::Wall || self.floor.walls.kept(i).is_none())
    }

    fn gas_vents(&self, cache: &mut Vents, i: usize) -> Option<([Option<usize>; 4], crate::masonry::Vents)> {
        let f = &self.floor;
        if f.tiles[i] != Tile::Wall || f.door_at[i] >= 0 { return None; }
        let w = &f.walls.of[f.walls.kept(i)?];
        if !f.walls.bitten(w) { return None; }
        let (x, y) = (w.x, w.y);
        let near = crate::building::SIDES.map(|(dx, dy)| {
            let (x, y) = (x + dx, y + dy);
            if !(0..f.w).contains(&x) || !(0..f.h).contains(&y) { return None; }
            let j = (y * f.w + x) as usize;
            (f.tiles[j].open() && self.gas_room(j)).then_some(j)
        });
        let ports = near.map(|j| j.map_or((0, 0), |j| {
            let lo = w.lo.larger(f.ground[j]);
            let hi = w.hi.smaller(f.ceil[j]).smaller(f.ground[j] + ROOM);
            ((lo / gem_matter::GRAIN).ceil() as i32, (hi / gem_matter::GRAIN).floor() as i32)
        }));
        let got = cache.tiles.entry(i).or_insert_with(|| (ports, f.walls.vents(w, ports)));
        if got.0 != ports { *got = (ports, f.walls.vents(w, ports)); }
        Some((near, got.1))
    }

    /// Where nobody has been it hangs as it was left.
    fn gas_kept(&self, i: usize) -> bool { !self.floor.made.is_empty() && { let r = self.floor.room_at[i]; r >= 0 && !self.floor.rooms[r as usize].visited && self.floor.made_of(r as usize).is_some() } }

    /// By room, how many doors of it stand open and walls of it are down: fresh air comes in that way.
    fn gas_aired(&self) -> Vec<f32> {
        let f = &self.floor;
        let mut ways = vec![0.; f.rooms.len()];
        let mut way = |tiles: &[usize]| {
            let mut to: Vec<i16> = tiles.iter().flat_map(|&i| std::iter::once(i).chain(f.beside(i))).filter(|j| f.tiles[*j].open()).map(|j| f.room_at[j]).collect();
            to.sort_unstable();
            to.dedup();
            // Floor that has only sunk has the same room all round it.
            if to.len() > 1 { for r in to.into_iter().filter(|r| *r >= 0) { ways[r as usize] += 1.; } }
        };
        for d in f.doors.iter().filter(|d| d.kind != DoorKind::Arch && d.open > 0.5) { way(&d.tiles().map(|t| (t.1 * f.w + t.0) as usize).collect::<Vec<_>>()); }
        for (n, i) in f.opened.iter().enumerate() { if f.door_at[*i] < 0 && self.airy(*i) && !f.opened[..n].contains(i) { way(&[*i]); } }
        ways
    }

    /// Lets so many tilefuls of a stuff out into the air, `each` to a tile at the most; what is over goes on into the nearest
    /// others. What finds no room never came.
    pub(crate) fn gas_pour(&mut self, stuff: Stuff, x: f32, y: f32, much: f32, each: f32) {
        let Some(k) = kind_of(stuff) else { return };
        let (first, w) = (self.floor.idx(x, y), self.floor.w as usize);
        if much <= 0. || first >= self.smoke.n() || !self.gas_room(first) { return; }
        let far = |i: usize| ((i % w) as f32 + 0.5 - x).raised(2) + ((i / w) as f32 + 0.5 - y).raised(2);
        let (mut left, mut edge, mut been) = (much, vec![first], vec![first]);
        while left > 1e-4 && been.len() < POURS_OVER && !edge.is_empty() {
            let next = (0..edge.len()).min_by(|a, b| far(edge[*a]).against(&far(edge[*b])).then(edge[*a].cmp(&edge[*b]))).expect("not empty");
            let i = edge.swap_remove(next);
            let room = (each - self.smoke.of_kind(k, i)).larger(0.);
            left -= self.smoke.hangs_more(k, i, left.smaller(room));
            for j in self.floor.beside(i) { if !been.contains(&j) && self.gas_room(j) { been.push(j); edge.push(j); } }
        }
        self.smoke.rev += 1;
    }
    /// Puts so much of it over one tile, if there is air there: for whoever brings back a scene.
    pub(crate) fn gas_lay(&mut self, stuff: Stuff, i: usize, much: f32) { if let Some(k) = kind_of(stuff).filter(|_| self.gas_room(i)) { self.smoke.hangs_more(k, i, much); self.smoke.rev += 1; } }
    /// Lets fresh air in over so much of a place.
    pub(crate) fn gas_wipe(&mut self, near: impl Fn(f32, f32) -> bool) {
        let w = self.floor.w;
        for l in 0..self.smoke.on.len() { let i = self.smoke.on[l] as usize; if near((i as i32 % w) as f32 + 0.5, (i as i32 / w) as f32 + 0.5) { for k in 0..KINDS { self.smoke.lose(k, i, 2.); } } }
        self.smoke.rev += 1;
    }
    // What others go by. This is the one place where it is kept what is in the air; 1 is a tile as full of it as it gets.

    /// Lets so much of a stuff out over a point. Says how much there was room for near by; the rest was never there.
    pub fn air_add(&mut self, stuff: Stuff, x: f32, y: f32, much: f32) -> f32 {
        let Some(k) = kind_of(stuff) else { return 0. };
        let had = self.smoke.came[k];
        self.gas_pour(stuff, x, y, much, 1.);
        (self.smoke.came[k] - had) as f32
    }
    /// Takes up to so much of a stuff out of the air of one tile. Says how much it was.
    pub fn air_take(&mut self, stuff: Stuff, x: f32, y: f32, much: f32) -> f32 {
        let (Some(k), i) = (kind_of(stuff), self.floor.idx(x, y)) else { return 0. };
        let got = self.smoke.of_kind(k, i).smaller(much).larger(0.);
        if got > 0. { self.smoke.lose(k, i, got); self.smoke.rev += 1; }
        got
    }
    /// How much of a stuff is in the air of a tile, and how much of that at a height, 0 the floor and 1 the ceiling.
    pub fn air_of(&self, stuff: Stuff, x: f32, y: f32) -> f32 { kind_of(stuff).map_or(0., |k| self.smoke.of_kind(k, self.floor.idx(x, y))) }
    pub fn air_of_at(&self, stuff: Stuff, x: f32, y: f32, high: f32) -> f32 { kind_of(stuff).map_or(0., |k| at(k, self.air_of(stuff, x, y), high)) }

    /// How much of the air over a tile does not feed a flame, 0 to 1: what hangs there and does not burn itself. Dust is in the air and
    /// not in place of it.
    pub fn air_spent(&self, x: f32, y: f32) -> f32 { let i = self.floor.idx(x, y); (0..KINDS).filter(|k| airs(*k).fuel <= 0. && settles(*k).is_none()).map(|k| self.smoke.of_kind(k, i)).sum::<f32>().smaller(1.) }

    /// So much water, in cells, went up in steam.
    pub(crate) fn gas_steam(&mut self, x: f32, y: f32, water: f32) { self.billow(Stuff::Water, gem_matter::V(x, y, 0.2), water * STEAM, 1., gem_matter::V(0., 0., 1.2)); }

    pub(crate) fn smoke_step(&mut self) {
        self.billows_step();
        self.smoke.turn += 1;
        if self.smoke.turn >= SMOKE_EVERY { self.smoke.turn = 0; self.gas_comes(); if self.smoke.any { self.gas_moves(); } }
        if !self.smoke.front.is_empty() { self.gas_burns(); }
        if !self.smoke.burns { self.each(|w| w.smoke.tells = 0.); }
        if !self.smoke.any { return; }
        if self.smoke.burns { self.each(|w| w.gas_tells()); self.gas_meets_flames(); }
        self.gas_breathed();
    }

    /// Whatever burns gives smoke; and if it is something that hangs in the air itself, that too.
    fn gas_comes(&mut self) {
        let mut soots = false;
        self.each(|w| soots |= w.lamp_soots() > 0.);
        if self.fires.is_empty() && self.mobs.iter().all(|m| !m.burning()) && self.props.iter().all(|p| p.body.hot == 0) && !soots && self.gathered_smokes().next().is_none() { return; }
        let secs = SMOKE_EVERY as f32 * DT;
        let mut s = std::mem::take(&mut self.smoke);
        // The lantern: its smoke, and what is in it if that hangs in the air. As much as goes up is gone from it.
        self.each(|w| {
            if w.lamp_soots() > 0. {
                let i = w.floor.idx(w.player.x, w.player.y);
                s.hangs_more(0, i, w.lamp_soots() * SMOKES * secs);
                for k in (1..KINDS).filter(|k| HANGS[*k] == w.player.gear.fuel) { let up = s.hangs_more(k, i, LAMP_FUMES * w.player.raise * secs); w.player.oil = (w.player.oil - up * HOLDS / crate::tuning::gear::OIL_POURS).larger(0.); }
            }
        });
        for (x, y, k) in self.gathered_smokes() { let i = self.floor.idx(x, y); s.hangs_more(0, i, k * 0.5 * SMOKES * secs); }
        for f in self.fires.iter().filter(|f| f.heat > 0.) {
            let i = (f.y * self.floor.w + f.x) as usize;
            s.hangs_more(0, i, f.heat * SMOKES * secs);
            for (o, k) in Stuff::ALL.into_iter().filter_map(|o| Some((o, kind_of(fumes(o)?)?))).filter(|o| o.1 > 0) {
                // As much as goes up is gone from the floor, and no more goes up than there is room for.
                let room = (f.heat * FUMES * secs).smaller(1. - s.of_kind(k, i));
                if room > 0. { let up = if o == HANGS[k] { self.pools.drain(f.x, f.y, room * HOLDS, |s| s == o) } else { self.pools.drain_under(f.x, f.y, room * HOLDS, o) }.smaller(room * HOLDS); s.hangs_more(k, i, up / HOLDS); }
            }
        }
        for m in self.mobs.iter().filter(|m| !m.gone && m.burning()) { s.hangs_more(0, self.floor.idx(m.x, m.y), (m.body.hot as f32 / 300.).smaller(1.) * SMOKES * secs); }
        for p in self.props.iter().filter(|p| p.body.hot > 0) { let t = &self.floor.things[p.thing]; s.hangs_more(0, self.floor.idx(t.x, t.y), (p.body.hot as f32 / 400.).smaller(0.7) * SMOKES * secs); }
        self.smoke = s;
    }

    /// Once every so many steps: to where there is less, down if it does not rise, and out through the cracks. Dust comes down instead.
    fn gas_moves(&mut self) {
        let secs = SMOKE_EVERY as f32 * DT;
        let mut s = std::mem::take(&mut self.smoke);
        if s.vents.rev != self.floor.walls.rev {
            s.vents.tiles.clear();
            s.vents.rev = self.floor.walls.rev;
        }
        let mut seeped = Vec::new();
        let n = s.n();
        let had = s.on.len();
        let mut fell = vec![];
        let there: [bool; KINDS] = std::array::from_fn(|k| s.on.iter().any(|i| s.thick[k * n + *i as usize] > 0.));
        for l in 0..had {
            let i = s.on[l] as usize;
            if !self.gas_room(i) { self.gas_pushed(&mut s, i, &mut fell); }
        }
        for l in 0..s.on.len() {
            let i = s.on[l] as usize;
            if !self.gas_room(i) || self.gas_kept(i) { continue; }
            let mut draw = |s: &mut Smoke, j, share: f32| {
                if self.gas_kept(j) { return; }
                let down = self.floor.ground[i] - self.floor.ground[j];
                for k in (0..KINDS).filter(|k| there[*k]) {
                    let (a, b) = (s.thick[k * n + i], s.thick[k * n + j]);
                    if a <= 0. { continue; }
                    let much = goes(k, a, b, down, secs) * share;
                    if much <= 0. { continue; }
                    s.moves[k * n + i] -= much;
                    s.moves[k * n + j] += much;
                    if !std::mem::replace(&mut s.listed[j], true) { s.on.push(j as u32); }
                    if share < 1. { seeped.push(j); }
                }
            };
            for j in self.floor.beside(i) {
                if self.gas_room(j) { draw(&mut s, j, 1.); continue; }
                let Some((near, vents)) = self.gas_vents(&mut s.vents, j) else { continue };
                let Some(side) = near.iter().position(|k| *k == Some(i)) else { continue };
                let ways = vents[side];
                let face = ROOM / (gem_matter::GRAIN * gem_matter::GRAIN);
                let whole = ways.iter().map(|&v| v as f32).sum::<f32>().larger(face);
                for (to, area) in near.into_iter().zip(ways) {
                    if let Some(to) = to.filter(|_| area > 0) { draw(&mut s, to, area as f32 / whole); }
                }
            }
        }
        seeped.sort_unstable();
        seeped.dedup();
        let keeps: [f32; KINDS] = std::array::from_fn(|k| 0.5f32.power_of(secs / airs(k).lasts));
        let aired = self.gas_aired();
        let falls: [Option<Stuff>; KINDS] = std::array::from_fn(settles);
        for l in 0..s.on.len() {
            let i = s.on[l] as usize;
            let (kept, ways) = (self.gas_kept(i), aired.get(self.floor.room_at[i] as usize).copied().unwrap_or(0f32).smaller(AIRED_MOST));
            for k in (0..KINDS).filter(|k| there[*k]) {
                let at = k * n + i;
                s.thick[at] += std::mem::take(&mut s.moves[at]);
                let now = s.thick[at];
                if now != 0. && !kept {
                    let (left, had) = (now * keeps[k].power_of(1. + AIRS_OUT * ways), s.lost[k]);
                    s.lose(k, i, if left > LEAST || seeped.binary_search(&i).is_ok() { now - left } else { now });
                    // Less than a grain waits for the rest, which goes from the next tiles.
                    let (was, is) = (grains(had), grains(s.lost[k]));
                    if let Some(of) = falls[k].filter(|_| is > was) { fell.push((i, of, (is - was) as f32, is as usize)); }
                }
            }
        }
        let all = |s: &Smoke, i: u32| (0..KINDS).map(|k| s.thick[k * n + i as usize]).sum::<f32>();
        let mut on = std::mem::take(&mut s.on);
        on.retain(|i| { let is = all(&s, *i) > 0.; s.listed[*i as usize] = is; is });
        if on.len() > TILES_MAX {
            on.sort_by(|a, b| all(&s, *b).against(&all(&s, *a)).then(a.cmp(b)));
            for i in on.split_off(TILES_MAX) { for k in 0..KINDS { s.lose(k, i as usize, 2.); } s.listed[i as usize] = false; }
        }
        s.on = on;
        let is = |k: usize| s.on.iter().any(|i| s.thick[k * n + *i as usize] > 0.);
        (s.any, s.others, s.burns) = (!s.on.is_empty(), (1..KINDS).any(is), (0..KINDS).any(|k| airs(k).fuel > 0. && is(k)));
        s.rev += 1;
        self.smoke = s;
        self.dust_lands(fell);
    }
    /// A door came down on a tile, or a wall stands in it again: what hung there is pushed out to the sides, and what finds no room is gone.
    /// Of dust that comes down beside it.
    fn gas_pushed(&self, s: &mut Smoke, i: usize, fell: &mut Vec<(usize, Stuff, f32, usize)>) {
        for k in 0..KINDS {
            let (all, had) = (s.of_kind(k, i), s.lost[k]);
            if all <= 0. { continue; }
            s.lose(k, i, all);
            let to: Vec<usize> = self.floor.beside(i).filter(|j| self.gas_room(*j) && !self.gas_kept(*j)).collect();
            for j in &to { let got = s.hangs_more(k, *j, all / to.len() as f32) as f64; s.came[k] -= got; s.lost[k] -= got; }
            let (was, is) = (grains(had), grains(s.lost[k]));
            if is > was && let (Some(of), Some(j)) = (settles(k), to.first()) { fell.push((*j, of, (is - was) as f32, is as usize)); }
        }
    }
    /// The same at once, for whoever has just shut one.
    pub(crate) fn gas_shut(&mut self, i: usize) {
        if !self.smoke.any { return; }
        let (mut s, mut fell) = (std::mem::take(&mut self.smoke), vec![]);
        self.gas_pushed(&mut s, i, &mut fell);
        s.rev += 1;
        self.smoke = s;
        self.dust_lands(fell);
    }
    /// So many grains of a stuff come down on each of these tiles, and which of all of them the last is.
    fn dust_lands(&mut self, fell: Vec<(usize, Stuff, f32, usize)>) {
        // One after another into other cells of the tile, so that it lies even.
        let (wide, across) = (self.floor.w as usize, CELLS as usize);
        for (i, of, much, nth) in fell {
            let c = nth * 7 % (across * across);
            let mid = |tile: usize, cell: usize| tile as f32 + (cell as f32 + 0.5) / CELLS as f32;
            self.pour(of, mid(i % wide, c % across), mid(i / wide, c / across), much * crate::crumbs::BIT);
        }
    }

    /// How much there is of what `of` counts, at a height over a place.
    fn gas_at(&self, x: f32, y: f32, high: f32, of: impl Fn(usize) -> f32) -> f32 {
        if !self.smoke.any { return 0.; }
        let i = self.floor.idx(x, y);
        (0..KINDS).map(|k| { let v = of(k); if v == 0. { 0. } else { v * at(k, self.smoke.of_kind(k, i), high) } }).sum()
    }
    /// How much of each kind, in the order of `HANGS`, hangs before the eyes of somebody who stands there: for whoever draws what it does to them.
    /// A cloud that still hangs together counts where it is, as well as what has gone into the air of the tile.
    pub fn before_eyes(&self, x: f32, y: f32, z: f32) -> [f32; KINDS] {
        let mut all = std::array::from_fn(|k| self.gas_at(x, y, EYES, |j| (j == k) as u8 as f32));
        for b in self.billows() { let much = b.about(x, y, z); if let Some(k) = kind_of(b.stuff()) { all[k] = (all[k] + much).smaller(1.); } }
        all
    }
    /// What all but the smoke takes of the light in a tile, `z` high in the world: see `air_takes`.
    pub(crate) fn gas_takes(&self, i: usize, z: f32) -> f32 {
        if !self.smoke.others { return 0.; }
        let high = (z - self.floor.ground[i]) / ROOM;
        (1..KINDS).map(|k| airs(k).hides * at(k, self.smoke.of_kind(k, i), high)).sum::<f32>() * crate::lightway::TAKES
    }
    /// Whether somebody who has to breathe, and has skin, would rather not stand there.
    pub(crate) fn gas_dreads(&self, m: &Mob, x: f32, y: f32) -> bool {
        if !self.smoke.any || !breathes(m.figure()) { return false; }
        let high = head(m);
        self.gas_at(x, y, high, |k| airs(k).chokes + sickens(k) as u8 as f32) > BAD || self.gas_at(x, y, high, |k| airs(k).scalds) > SCALDS_FROM
    }
    /// The next step out of it for somebody who stands in it: the way to the nearest tile they would not shun, round whatever
    /// stands there. It goes through more of it if it has to, and through nothing else that they dread.
    pub(crate) fn gas_out(&self, m: &Mob, r: f32) -> Option<(f32, f32)> {
        let (first, w) = (self.floor.idx(m.x, m.y), self.floor.w as usize);
        let mid = |i: usize| ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
        let (mut been, mut k) = (vec![(first, 0usize)], 0);
        while k < been.len() && been.len() < OUT_OVER {
            for j in self.floor.beside(been[k].0) {
                let (x, y) = mid(j);
                if !self.airy(j) || been.iter().any(|b| b.0 == j) || crate::nav::bumps(&self.floor, x, y, r, &self.sim.walk) { continue; }
                let (bad, shuns) = (self.gas_dreads(m, x, y), self.dreads(m, x, y));
                if shuns && !bad { continue; }
                been.push((j, k));
                if bad { continue; }
                let mut at = been.len() - 1;
                while been[at].1 != 0 { at = been[at].1; }
                return Some(mid(been[at].0));
            }
            k += 1;
        }
        None
    }
    /// How fast somebody goes who has just coughed.
    pub(crate) fn gas_slows(&self, m: &Mob) -> f32 { if self.time < m.lungs.slow_until { SLOWED } else { 1. } }

    /// One breath of it. True when it is a cough.
    fn gas_breath(&self, l: &mut Lungs, x: f32, y: f32, high: f32, plates: f32, secs: f32) -> (bool, bool) {
        let bad = self.gas_at(x, y, high, |k| airs(k).chokes);
        l.air = if bad > BAD { l.air + bad * secs } else { (l.air - secs * 0.3).larger(0.) };
        let coughs = l.air >= GASPS && self.time >= l.next;
        if coughs { (l.air, l.next, l.slow_until) = (0., self.time + COUGH_APART, self.time + COUGH_SLOWS); }
        let hot = self.gas_at(x, y, high, |k| airs(k).scalds);
        l.scald = if hot > SCALDS_FROM { l.scald + (hot - SCALDS_FROM) / (0.5 - SCALDS_FROM) * (1. - PLATES_KEEP * plates) * secs / SCALDS_IN } else { (l.scald - secs).larger(0.) };
        let scalds = l.scald >= 1.;
        if scalds { l.scald = 0.; }
        (coughs, scalds)
    }
    /// What stays in whoever has just breathed there, which is then not in the air any more: of what makes ill all that was in the
    /// breath, as long as they can take more of it, and of the rest by how much it chokes. Says how much poison that was, in cells.
    /// `rev` stays as it is: as long as there is any air to breathe in, the next move raises it, and nobody sees one breath.
    fn gas_drawn(&mut self, x: f32, y: f32, high: f32, ill: f32, secs: f32) -> f32 {
        if !self.smoke.any { return 0.; }
        let (i, mut poison) = (self.floor.idx(x, y), 0.);
        for k in 0..KINDS {
            let there = self.smoke.of_kind(k, i);
            let breath = (at(k, there, high) * BREATHES * secs).smaller(there);
            if breath <= 0. { continue; }
            if sickens(k) {
                let much = breath.smaller((crate::tuning::poison::MOST - ill - poison).larger(0.) / HOLDS);
                self.smoke.lose(k, i, much);
                poison += much * HOLDS;
            } else if !self.gas_kept(i) { self.smoke.lose(k, i, breath * airs(k).chokes); }
        }
        poison
    }
    fn gas_breathed(&mut self) {
        let (beat, secs) = (self.sim.beat, BREATH as f32 * DT);
        self.each(|w| {
            if w.lies_down() { return; }
            if beat.is_multiple_of(BREATH) && w.phase == Phase::Play {
                let (x, y, mut l) = (w.player.x, w.player.y, w.smoke.me);
                let was = l.scald;
                let (coughs, scalds) = w.gas_breath(&mut l, x, y, EYES, w.player.gear.armour(), secs);
                let ill = w.gas_drawn(x, y, EYES, w.player.ill, secs);
                w.smoke.me = l;
                if coughs {
                    // Slowed, and heard. What they are doing they go on doing.
                    w.player.mire_until = w.player.mire_until.larger(w.time + COUGH_SLOWS);
                    w.emit(Ev::Cough, x, y, 1.);
                    w.noise(x, y, COUGH_HEARD, true);
                    w.say("You cannot breathe this. Get out of it, or let some air in.");
                }
                if ill > 0. { w.poison_me(ill, "fumes"); }
                if was < 0.35 && l.scald >= 0.35 { w.say("The steam is scalding. Out of it."); }
                if scalds { w.sear("steam", x, y); }
            }
        });
        if !self.mobs.iter().any(|m| beat.wrapping_add(m.id * 3).is_multiple_of(BREATH) && !m.gone && breathes(m.figure())) { return; }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| beat.wrapping_add(m.id * 3).is_multiple_of(BREATH) && !m.gone && m.mode != Mode::Dead && breathes(m.figure())) {
            let mut l = m.lungs;
            let (coughs, scalds) = self.gas_breath(&mut l, m.x, m.y, head(m), m.armour(), secs);
            // Whoever cannot be made ill takes none of that in.
            let ill = self.gas_drawn(m.x, m.y, head(m), if m.quick() { m.body.ill } else { f32::MAX }, secs);
            m.lungs = l;
            if coughs {
                self.events.push(Event { kind: Ev::Cough, x: m.x, y: m.y, h: m.h + 0.8, n: 0., cells: 0, mob: Some(m.kind) });
                self.noise(m.x, m.y, COUGH_HEARD, false);
                // The next one is seconds off, so there is always time for a blow between two of them.
                if matches!(m.mode, Mode::Windup | Mode::Attack) && m.fightable() { m.reel(COUGH_REELS); }
            }
            if ill > 0. { self.poison_mob(m, ill); }
            if scalds && m.fightable() { let a = m.face; self.wound(m, 1, a, 0., crate::ether::Cut::None); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }

    // ------------------------------------------------------------ what goes off
    /// How much there is over a tile, at a height, that would take fire now.
    fn gas_fuel(&self, x: f32, y: f32, high: f32) -> f32 { self.gas_at(x, y, high, |k| (airs(k).fuel > 0.) as u8 as f32) - self.gas_at(x, y, high, |k| damps(k) as u8 as f32) }
    /// How far a lantern's flame has changed, 0 to 1, for air that would burn: long before there is enough of it to.
    pub fn air_tells(&self) -> f32 { self.smoke.tells }
    /// Air that burns tells of itself before anybody has to stand in it.
    fn gas_tells(&mut self) {
        let (x, y, w) = (self.player.x, self.player.y, self.floor.w as usize);
        // It bubbles where it lies low and thick, one tile after another.
        self.smoke.bubbles += self.party_leads() as u32;
        if self.smoke.bubbles.is_multiple_of((BUBBLES / DT) as u32) {
            let near = |i: u32| { let i = i as usize; (((i % w) as f32 + 0.5 - x).hypotenuse((i / w) as f32 + 0.5 - y) < BUBBLES_FAR).then_some(i) };
            let low = |i: usize| (0..KINDS).filter(|k| airs(*k).fuel > 0. && airs(*k).rises < 0.2).map(|k| self.smoke.of_kind(k, i)).fold(0., Alike::larger);
            let from: Vec<(usize, f32)> = self.smoke.on.iter().filter_map(|i| near(*i)).map(|i| (i, low(i))).filter(|t| t.1 >= BUBBLES_FROM).collect();
            if !from.is_empty() {
                let (i, much) = from[self.smoke.bubbles.wrapping_mul(0x9e37_79b1) as usize % from.len()];
                self.emit(Ev::Bubble, (i % w) as f32 + 0.5, (i / w) as f32 + 0.5, much);
            }
        }
        if self.smoke.turn != 0 { return; }
        // A draught brings a breath of it to the flame from a little way off.
        self.smoke.tells = 0.;
        if !self.player.lamp_up || self.player.oil <= 0. { return; }
        let burns = |i: usize| (0..KINDS).filter(|k| airs(*k).fuel > 0.).map(|k| self.smoke.of_kind(k, i)).sum::<f32>();
        // Nearly always there is none of it about, and the list of tiles that have any says so.
        if !self.smoke.on.iter().any(|i| { let i = *i as usize; ((i % w) as f32 + 0.5 - x).abs() + ((i / w) as f32 + 0.5 - y).abs() < TELLS_FAR + 1. && burns(i) > 0. }) { return; }
        // The way air goes: round a corner too, and under a door that is shut, but not through a wall, cracked or not.
        let under = |i: usize| self.floor.doors.get(self.floor.door_at[i] as usize).is_some_and(|d| d.kind != DoorKind::Crack);
        let first = self.floor.idx(x, y);
        let (mut most, mut been, mut k) = (0f32, vec![(first, 0f32)], 0);
        while k < been.len() {
            let (i, far) = been[k];
            k += 1;
            most = most.larger(burns(i) / TELLS_ALL * (1.2 - far / TELLS_FAR));
            if far + 1. > TELLS_FAR { continue; }
            for j in self.floor.beside(i) { if (self.airy(j) || under(j)) && !been.iter().any(|b| b.0 == j) { been.push((j, far + 1.)); } }
        }
        self.smoke.tells = most.smaller(1.);
        // Whatever is being read is read first.
        if most > TELLS_SAID && !self.smoke.told && self.phase == Phase::Play && self.time - self.notice_at > READS { self.smoke.told = true; self.say("The flame in your lantern stands up blue. The air ahead would burn."); }
    }
    /// Every flame there is asks the air about it.
    fn gas_meets_flames(&mut self) {
        let mut at: Vec<(f32, f32, f32, Spark)> = self.fires.iter().filter(|f| f.heat > 0.1).map(|f| (f.x as f32 + 0.5, f.y as f32 + 0.5, FLAME, self.lit_by(f.x, f.y))).collect();
        at.extend(self.floor.things.iter().filter(|t| !t.gone && is_alight(t)).map(|t| (t.x, t.y, if is_hung(t.kind) { TORCH } else { FLAME }, Spark::Stray)));
        at.extend(self.mobs.iter().filter(|m| !m.gone && m.burning()).map(|m| (m.x, m.y, FLAME, Spark::Stray)));
        // A loose grain that is hot enough is a flame too, as high as it flies or lies. There may be thousands: only those in air that burns count.
        at.extend(self.grains.iter().map(|g| (g, g.h / ROOM)).filter(|(g, high)| (g.heat * 255.) as u8 >= SEARING && self.gas_fuel(g.x, g.y, *high) >= LIGHTS).map(|(g, high)| (g.x, g.y, high, Spark::Stray)));
        self.each(|w| {
            let (x, y) = (w.player.x, w.player.y);
            if w.time < w.player.blade_lit_until { at.push((x, y, EYES - 0.1, Spark::You)); }
            if w.smoke.turn == 0 && w.party_leads() { at.extend(w.pools.cells.iter().filter(|c| sears(c.stuff)).step_by(3).map(|c| { let p = w.pools.spot(c.at); (p.0, p.1, 0.1, Spark::Slag) })); }
            // A blade that only glows does it as well, and is told of first, as a cracked lantern is.
            let (lamp, glows) = (w.player.gear.cracked && w.player.lamp_up && w.player.oil > 0., w.player.gear.glows(w.player.weapon));
            if lamp || glows {
                let near = [(0., 0.), (WARNS, 0.), (-WARNS, 0.), (0., WARNS), (0., -WARNS)].iter().any(|d| crate::nav::clear(&w.floor, x, y, x + d.0, y + d.1, false) && w.gas_fuel(x + d.0, y + d.1, EYES - 0.1).larger(w.gas_fuel(x + d.0, y + d.1, 0.2)) > LIGHTS);
                if !near { w.smoke.warned = f32::MAX; } else if w.smoke.warned == f32::MAX { w.smoke.warned = w.time; w.say(if lamp { "This air would burn, and your lantern's glass is cracked. Lower it, or keep out." } else { "This air would burn, and your blade glows. Cool it, or keep out." }); }
                if near && w.time - w.smoke.warned > WARNED { at.push((x, y, EYES - 0.1, Spark::You)); }
            } else { w.smoke.warned = f32::MAX; }
        });
        for (x, y, high, by) in at { if self.smoke.burns { self.gas_spark(x, y, high, by); } }
    }
    /// A flame at a height. If the air there burns, all of it goes that hangs together.
    pub(crate) fn gas_spark(&mut self, x: f32, y: f32, high: f32, by: Spark) -> bool {
        if !self.smoke.burns || self.gas_fuel(x, y, high) < LIGHTS { return false; }
        let first = self.floor.idx(x, y);
        let mut s = std::mem::take(&mut self.smoke);
        let mut been = vec![(first, 0u32)];
        let mut k = 0;
        let mut kinds = [false; KINDS];
        while k < been.len() {
            let (i, round) = been[k];
            // It is all spent now, and burns as the wave comes to it. What is past counting only goes.
            let mut fuel = 0.;
            for g in (0..KINDS).filter(|g| airs(*g).fuel > 0.) { let much = s.of_kind(g, i); if much > 0. { fuel += much * airs(g).fuel; kinds[g] = true; s.lose(g, i, much); } }
            if k < FLASH_MOST { s.front.push(Front { at: i, due: self.time + round.saturating_sub(FLASH_FIRST) as f32 / FLASH_RUNS, fuel, by, from: (x, y) }); }
            for j in self.floor.beside(i) {
                let much: f32 = (0..KINDS).filter(|g| airs(*g).fuel > 0.).map(|g| s.of_kind(g, j)).sum();
                if much > 0. && self.airy(j) && !been.iter().any(|b| b.0 == j) { been.push((j, round + 1)); }
            }
            k += 1;
        }
        (s.rev, s.burns) = (s.rev + 1, false);
        // There may be more of it elsewhere, that this did not hang together with.
        let n = s.n();
        s.burns = s.on.iter().any(|i| (0..KINDS).any(|k| airs(k).fuel > 0. && s.thick[k * n + *i as usize] > 0.));
        self.smoke = s;
        for g in (0..KINDS).filter(|g| kinds[*g]) { self.came(HANGS[g], if by == Spark::Slag { Stuff::Slag } else { Stuff::Ember }, x, y); }
        self.emit(Ev::Flash, x, y, been.len() as f32);
        self.noise(x, y, 8. + (been.len() as f32).sqrt(), true);
        self.gas_burns();
        true
    }
    /// The wave goes on by as much as it is time for.
    fn gas_burns(&mut self) {
        let (now, later): (Vec<Front>, Vec<Front>) = std::mem::take(&mut self.smoke.front).into_iter().partition(|f| f.due <= self.time);
        self.smoke.front = later;
        let w = self.floor.w as usize;
        for f in now {
            let (x, y) = ((f.at % w) as f32 + 0.5, (f.at / w) as f32 + 0.5);
            // Half of all the fires there may be are left to those who have something to burn.
            let own = if self.fires.len() * 2 < crate::tuning::ether::FIRES_MAX { f.fuel.larger(0.4) } else { 0. };
            self.ignite_by(x, y, own, f.by);
            let in_it = |a: f32, b: f32| (a.floor(), b.floor()) == (x - 0.5, y - 0.5);
            let away = |a: f32, b: f32| if (a, b) == f.from { 0. } else { (b - f.from.1).arctangent2(a - f.from.0) };
            self.each(|w| {
                if in_it(w.player.x, w.player.y) && w.phase == Phase::Play && w.time >= w.player.safe_until {
                    let (px, py) = (w.player.x, w.player.y);
                    let a = away(px, py);
                    w.sear(match f.by { Spark::You => "the air, that you set off", _ => "the air, going off" }, px - a.cosine(), py - a.sine());
                    w.slide_player(w.player.z, a.cosine() * FLASH_THROWS, a.sine() * FLASH_THROWS, false);
                }
            });
            if !self.mobs.iter().any(|m| in_it(m.x, m.y)) { continue; }
            let mut mobs = std::mem::take(&mut self.mobs);
            for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && in_it(m.x, m.y)) {
                if self.smoke.struck.contains(&m.id) { continue; }
                self.smoke.struck.push(m.id);
                self.kindle(m, 0.7);
                if m.fightable() { let a = away(m.x, m.y); self.wound(m, FLASH_HURTS, a, FLASH_THROWS, crate::ether::Cut::None); }
            }
            mobs.append(&mut self.mobs);
            self.mobs = mobs;
        }
        if self.smoke.front.is_empty() { self.smoke.struck.clear(); }
    }
    /// A shot leaves the muzzle, and what comes after the ball is still burning.
    pub(crate) fn gas_muzzle(&mut self) {
        if !self.smoke.burns { return; }
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let far = crate::nav::ray(&self.floor, x, y, a, MUZZLE);
        for k in 0..=(far * 2.) as i32 { let d = k as f32 * 0.5; if self.gas_spark(x + a.cosine() * d, y + a.sine() * d, EYES - 0.1 - 0.12 * d, Spark::You) { return; } }
    }

    // ------------------------------------------------------------ caps
    /// A cap lets go: into the air, which carries it from there, and into the faces of those who stand in it already. True for
    /// the player.
    pub(crate) fn gas_cap(&mut self, x: f32, y: f32) -> u8 {
        self.gas_pour(Stuff::Fungus, x, y, CAP_HOLDS, CAP_EACH);
        let k = kind_of(Stuff::Fungus).expect("it does");
        let in_it = |w: &World, a: f32, b: f32| w.smoke.of_kind(k, w.floor.idx(a, b)) >= PUFF;
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            // Whoever has arms to swing loses its swing: that is the puff, and not the breath.
            let swings = crate::ether::burnable(m.kind) && anatomy(m.figure()).organs.iter().any(|o| o.can == Can::Claw);
            if swings && m.fightable() && !matches!(m.mode, Mode::Sleep | Mode::Rise) && m.h < 1. && in_it(self, m.x, m.y) { self.mobs[i].reel(crate::tuning::growth::CHOKES * 0.6); }
        }
        self.those(|p| in_it(self, p.x, p.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gas_flash_pushes_the_delver_up_to_an_open_leaf() {
        use crate::doors::placement;

        let mut setup = World::lab(5);
        setup.floor.rooms[0].biome = Biome::Timber;
        setup.lab_leaf(9., 7.);
        let door = &mut setup.floor.doors[0];
        (door.open, door.barred, door.locked) = (1., false, true);
        let (panel, _) = placement(&setup.floor, &setup.floor.doors[0], 1.);
        let (x, y) = (panel.0, panel.1 + 0.58);
        let mut w = World::lab_on(setup.floor);
        w.mobs.clear();
        w.sets_down(x, y);
        (w.player.lives, w.player.safe_until) = (9, 0.);
        let at = w.floor.idx(x, y);
        assert!(w.floor.door_at[at] < 0, "seed 5, step 0: the blast is outside the doorway grid");
        w.smoke.front.push(Front { at, due: w.time, fuel: 0.6, by: Spark::Stray, from: (x, y + 1.) });

        let mut clear = w.clone();
        clear.floor.doors[0].open = 0.;
        for world in [&mut w, &mut clear] {
            world.step(&Input::default());
            assert!(world.events.iter().any(|e| e.kind == Ev::Hurt), "seed 5, step 1: the flash reaches the delver");
            assert_eq!(world.drawn_delver_xy(0, 0.), (x, y), "seed 5, step 1: the blast records where it started");
            let mid = world.drawn_delver_xy(0, 0.5).1;
            assert!((world.player.y..y).contains(&mid) && mid > world.player.y, "seed 5, step 1: the blast records its travel through {mid}");
        }
        assert!(clear.player.y < panel.1 + 0.25, "seed 5, step 1: the full blast push travels along the clear lane");
        assert!(w.player.y > panel.1 + 0.28 && w.player.y < y - 0.08, "seed 5, step 1: the gas carries the delver up to the leaf at {}", w.player.y);
    }

    #[test]
    fn smoke_gathers_spreads_and_goes() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let after = |w: &mut World, s: f32| for _ in 0..(s * 60.) as usize { w.step(&Input::default()); w.player.lives = 9; };
        after(&mut w, 1.);
        assert!(!w.smoke.any);
        w.lab_light(9.5, 6.5);
        after(&mut w, 4.);
        let at = |w: &World, x: f32, y: f32| w.smoke.thick[w.floor.idx(x, y)];
        let (over, beside) = (at(&w, 9.5, 6.5), at(&w, 11.5, 6.5));
        assert!(over > beside && beside > 0.01 && over <= 1., "{over} {beside}");
        assert!((0..w.floor.tiles.len()).all(|i| w.floor.tiles[i].open() || w.smoke.thick[i] == 0.), "not in the walls");
        after(&mut w, 90.);
        assert!(!w.smoke.any && w.smoke.thick.iter().all(|t| *t == 0.));
    }
}
