//! The blades of what grows on open ground (`gem_core::green`), so many to a tile and fewer the further off, made anew when
//! the eye has moved on, and a tile by itself when it has grown or been eaten, trodden, mown or burnt. The bending is the shader's.

use crate::level::Level;
use bytemuck::{Pod, Zeroable};
use gem_core::World;
use gem_core::blades::{BLADES, Touched, DRIFTS, HEADS, dice, most, petal};
use gem_core::green::{Sort, Tuft};
use gem_core::land::Soil;
use gem_core::map::Tile;
use gem_core::tuning::green::STUBBLE;
use gem_core::inspect::Lens;
use gem_core::places::Which;
use std::ops::Range;

#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
#[repr(C)]
pub struct Blade { pub at: [f32; 4], pub look: [u8; 4], pub how: [u8; 4] }

/// How far off there are any blades.
const FAR: f32 = 30.;
/// The eye may go this far before they are laid anew, and so long at least passes between two times.
const MOVED: f32 = 1.5;
const EVERY: f32 = 0.2;
/// So many blades between two that are new go up with them.
const NEAR: usize = 256;

/// How many of them are drawn so far off, of all there are. `grass.wgsl` says the same.
fn thick(away: f32) -> f32 { let k = ((away - 24.) / 6.).clamp(0., 1.); (1.12 - away * 0.075).clamp(0.1, 1.) * (1. - k * k * (3. - 2. * k)) }


/// The share of the grass that is gone from afar when the last flowers of a drift go.
const LASTS: f32 = 0.4;
/// How high one still is that has been trodden on.
const LIES: f32 = 0.22;
/// How much is left of the height of one that stands where most about it are trodden out or burnt, and of the damp its ground had.
const BESIDE: (f32, f32) = (0.6, 0.4);
/// How much lower or higher one may be than the rest of its tile, by what grows on the next.
const RUNS: (f32, f32) = (0.45, 1.3);

/// What a tile was laid from, as finely as it can be seen: it is laid anew when that is another.
#[derive(Clone, Copy, PartialEq)]
struct From { sort: Sort, high: i32, blooms: bool, is: Touched }
impl From {
    fn of(w: &World, i: usize, blooms: bool) -> From { let t = &w.green.tufts[i]; From { sort: t.sort, high: (t.high * 64.).ceil() as i32, blooms, is: w.touched(i) } }
}
struct Laid { tile: (i32, i32), from: From, /// Its blades among all of them. Some may be blank, and stand for nothing.
    at: Range<usize> }

#[derive(Default)]
pub struct Grass { pub blades: Vec<Blade>, /// Which of them are others than before.
    pub anew: Vec<Range<usize>>, laid: Vec<Laid>, all: bool, rev: u32, eye: [f32; 2], since: f32, of: Which }
impl Grass {
    /// The blades stay till the next frame: it has to see that there were any, or the card keeps them.
    pub fn forget(&mut self) { self.rev = u32::MAX; self.since = EVERY; self.all = true; }
    /// The ground they stand on may be another.
    pub fn ground(&mut self) { self.all = true; }
    /// Whether they are other blades than before.
    pub fn frame(&mut self, w: Option<&World>, level: &Level, eye: [f32; 3], dt: f32) -> bool {
        self.anew.clear();
        let Some(w) = w.filter(|w| !w.green.tufts.is_empty()) else { let had = !self.blades.is_empty(); self.blades.clear(); self.laid.clear(); return had };
        self.since += dt;
        let whole = self.of != w.floor.which() || self.blades.is_empty() || (eye[0] - self.eye[0]).hypot(eye[1] - self.eye[1]) > MOVED;
        if !whole && (w.green.rev == self.rev && !self.all || self.since < EVERY) { return false; }
        (self.rev, self.since) = (w.green.rev, 0.);
        if whole || self.all || !self.mend(w, level) { self.lay(w, level, [eye[0], eye[1]]); }
        !self.anew.is_empty()
    }
    fn lay(&mut self, w: &World, level: &Level, eye: [f32; 2]) {
        (self.eye, self.of, self.all) = (eye, w.floor.which(), false);
        self.blades.clear();
        self.laid.clear();
        let f = &w.floor;
        let r = FAR as i32 + 1;
        for ty in (eye[1] as i32 - r).max(0)..(eye[1] as i32 + r).min(f.h) { for tx in (eye[0] as i32 - r).max(0)..(eye[0] as i32 + r).min(f.w) {
            let t = &w.green.tufts[(ty * f.w + tx) as usize];
            // Nothing ever comes up where nothing does now, nor is any drawn that far off.
            if t.sort == Sort::Bare || thick(away(eye, tx, ty)) <= 0. { continue; }
            let (blooms, at) = (blooms(w, t, tx, ty), self.blades.len());
            tile(w, level, eye, (tx, ty), blooms, &mut self.blades);
            self.laid.push(Laid { tile: (tx, ty), from: From::of(w, (ty * f.w + tx) as usize, blooms), at: at..self.blades.len() });
        } }
        self.anew.clear();
        self.anew.push(0..self.blades.len());
    }
    /// Lays the tiles anew that are not what they were. False if one of them has more blades now than there is room for.
    fn mend(&mut self, w: &World, level: &Level) -> bool {
        let mut some = vec![];
        for l in &mut self.laid {
            let (tx, ty) = l.tile;
            let t = &w.green.tufts[(ty * w.floor.w + tx) as usize];
            let from = From::of(w, (ty * w.floor.w + tx) as usize, blooms(w, t, tx, ty));
            if from == l.from { continue; }
            some.clear();
            tile(w, level, self.eye, l.tile, from.blooms, &mut some);
            if some.len() > l.at.len() { return false; }
            some.resize(l.at.len(), Blade::zeroed());
            l.from = from;
            if some.is_empty() { continue; }
            self.blades[l.at.clone()].copy_from_slice(&some);
            // What lies close together goes up as one: it is the asking that is dear, not the bytes.
            match self.anew.last_mut() { Some(a) if l.at.start - a.end < NEAR => a.end = l.at.end, _ => self.anew.push(l.at.clone()) }
        }
        true
    }
}
/// As near as the eye may come to a tile before the next time.
fn away(eye: [f32; 2], tx: i32, ty: i32) -> f32 { ((tx as f32 + 0.5 - eye[0]).hypot(ty as f32 + 0.5 - eye[1]) - 0.7 - MOVED).max(0.) }
fn blooms(w: &World, t: &Tuft, tx: i32, ty: i32) -> bool { t.sort == Sort::Flowers && w.green_fresh(tx as f32 + 0.5, ty as f32 + 0.5) > 0.5 }
/// How high it would all stand at the corners of a tile, by the tiles about each: nothing on a path, in a bed or on bare rock. What is
/// built, solid or under water has no say. None of it changes while it is eaten, mown or trodden.
fn full_round(w: &World, tx: i32, ty: i32) -> [f32; 4] {
    let f = &w.floor;
    [(tx, ty), (tx + 1, ty), (tx, ty + 1), (tx + 1, ty + 1)].map(|(x, y)| {
        let (mut sum, mut n) = (0., 0.);
        for (a, b) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            if a < 0 || b < 0 || a >= f.w || b >= f.h { continue; }
            let i = (b * f.w + a) as usize;
            if f.tiles[i] != Tile::Floor || matches!(f.soil.get(i), Some(Soil::Built)) { continue; }
            (sum, n) = (sum + w.green.tufts[i].full, n + 1.);
        }
        if n > 0. { sum / n } else { 0. }
    })
}
/// What is true at a point of a tile, by what is at its corners.
fn between(c: [f32; 4], a: f32, b: f32) -> f32 { c[0] * (1. - a) * (1. - b) + c[1] * a * (1. - b) + c[2] * (1. - a) * b + c[3] * a * b }
/// The blades of one tile.
fn tile(w: &World, level: &Level, eye: [f32; 2], (tx, ty): (i32, i32), blooms: bool, blades: &mut Vec<Blade>) {
    let f = &w.floor;
    let i = (ty * f.w + tx) as usize;
    let t = w.green.tufts[i];
    let is = w.touched(i);
    if t.sort == Sort::Bare || t.high < 0.03 && is.cut | is.black == 0 { return; }
    // A low fixed deck covers its own footprint, without changing what grows underneath.
    if f.deck_over(i).is_some_and(|k| {
        let d = &f.decks[k];
        d.raft == 0 && d.under - f.ground[i] < gem_core::heights::HEAD
    }) { return; }
    let away = away(eye, tx, ty);
    let damp = f.damp_round(&w.green.tufts, tx, ty);
    let full = full_round(w, tx, ty);
    // One tile runs over into the next: lower towards a path, higher towards what stands high.
    let runs = |a: f32, b: f32| if t.full > 0. { (between(full, a, b) / t.full).clamp(RUNS.0, RUNS.1) } else { 1. };
    // Whether the sixteenth of the tile that a point is in has lost its blades to feet or to fire: `Tuft`.
    let spoilt = |a: f32, b: f32| (t.bare | t.black) >> (((b * 4.) as u32).min(3) * 4 + ((a * 4.) as u32).min(3)) & 1 == 1;
    let most = most(t.sort) as usize;
    let n = (most as f32 * thick(away)).ceil() as usize;
    // What is mown has no flowers, of either sort.
    let blooms = blooms && t.sort == Sort::Flowers && t.high > 0.15;
    let drift = f.drift(tx, ty).filter(|_| blooms);
    for k in 0..n {
        let h = dice(tx, ty, k as u32);
        let part = |s: u32| (h >> s & 255) as f32 / 255.;
        let (x, y) = (tx as f32 + part(0), ty as f32 + part(8));
        // The roots stay in the ground when loose soil piles up above them.
        let g = level.floor_at(x, y);
        // Trodden ground shows between what is left.
        if is.gone >> k & 1 == 1 { continue; }
        let black = is.black >> k & 1 == 1;
        if black && k % 3 > 0 { continue; }
        let high = if black { 0.07 + 0.06 * part(16) } else { t.high * match t.sort { Sort::Reed => 1.35, Sort::Fern => 0.75, _ => 0.72 } * runs(part(0), part(8)) * (0.6 + 0.5 * part(16)) + 0.03 };
        // What is left standing at the edge of a track or of a burnt spot is short, and yellow, for its ground is dry.
        let beside = !black && spoilt(part(0), part(8));
        let high = if beside { high * BESIDE.0 } else { high };
        // One that is cut is as short as the rest of a mown tile, and one that was trodden on lies.
        let cut = is.cut >> k & 1 == 1;
        let high = if black { high } else if cut { STUBBLE * (0.6 + 0.5 * part(16)) } else if is.flat >> k & 1 == 1 { high * LIES } else { high };
        let (sort, wide) = match t.sort { _ if black => (5, 30), Sort::Fern => (1, 84), Sort::Reed => (2, 48), _ => (0, 34) };
        let rank = (k as f32 / most as f32 * 255.) as u8;
        let how = [(h >> 4) as u8, (h >> 13) as u8, rank, wide];
        let damp = between(damp, part(0), part(8)) * if beside { BESIDE.1 } else { 1. };
        blades.push(Blade { at: [x, y, g, high], look: [(h >> 21) as u8, (h >> 11) as u8, (damp * 255.) as u8, sort], how });
        if black || cut { continue; }
        // Flowers of a kind stand together.
        if blooms && drift.is_none() && let Some(c) = petal(tx, ty, k as u32) { blades.push(Blade { at: [x, y, g, high * 1.04], look: [c[0], c[1], c[2], 3], how: [how[0], how[1], rank, 74] }); }
        if t.sort == Sort::Reed && k % 3 == 1 { blades.push(Blade { at: [x, y, g, high * 0.97], look: [104, 70, 40, 4], how: [how[0], how[1], rank, 60] }); }
    }
    // A drift is flowers first and grass after, and its colour carries as far as grass is drawn at all.
    let Some((kind, much)) = drift else { return };
    let (c, wide) = DRIFTS[kind as usize % DRIFTS.len()];
    for k in 0..((HEADS as f32 * much).ceil() as u32).min(HEADS) {
        if (is.cut | is.gone | is.black) >> (BLADES + k) & 1 == 1 { continue; }
        let rank = k as f32 / HEADS as f32 * LASTS;
        if rank > thick(away) + 0.02 { break; }
        let h = dice(tx, ty, BLADES + k);
        let part = |s: u32| (h >> s & 255) as f32 / 255.;
        let (x, y) = (tx as f32 + part(0), ty as f32 + part(8));
        let (g, high) = (level.floor_at(x, y), (t.high * 0.72 * runs(part(0), part(8)) * (0.75 + 0.4 * part(20)) + 0.05) * if is.flat >> (BLADES + k) & 1 == 1 { LIES } else { 1. });
        let how = [(h >> 4) as u8, (h >> 13) as u8, (rank * 255.) as u8, wide];
        if away < 9. { blades.push(Blade { at: [x, y, g, high], look: [110, 40, (between(damp, part(0), part(8)) * 255.) as u8, 0], how: [how[0], how[1], how[2], 24] }); }
        // No two of a kind are quite the same colour.
        let c = c.map(|v: u8| (v as f32 * (0.66 + 0.34 * part(12))) as u8);
        blades.push(Blade { at: [x, y, g, high * 1.03], look: [c[0], c[1], c[2], 3], how });
    }
}

/// Wind, what falls and what is wet, as `common.wgsl` has them.
pub fn weather(w: Option<&World>, lens: Lens, calm: bool, flashes: bool) -> [[f32; 4]; 4] {
    let Some(s) = w.map(|w| &w.sky).filter(|s| s.on && lens == Lens::Off) else { return [[0.; 4], [0.; 4], [0.; 4], [0., 0., 0., 1.]] };
    let wind = if calm { s.wind.min(0.8) } else { s.wind };
    let me = w.map_or((0., 0.), |w| (w.player.x, w.player.y));
    let far = |h: &(f32, f32, f32)| (h.0 - me.0).hypot(h.1 - me.1) - h.2;
    let warm = s.hearths.iter().min_by(|a, b| far(a).total_cmp(&far(b))).map_or([0.; 4], |h| [h.0, h.1, h.2, 0.]);
    let warm = [warm[0], warm[1], warm[2], w.map_or(1., |w| w.green.fresh)];
    [[s.blows.0 * wind, s.blows.1 * wind, wind, if calm { 0. } else { s.drift }], [s.rain, s.snow, s.mist, s.lying], [s.soaked, if flashes { s.flash } else { 0. }, s.rime(), s.light()], warm]
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::sky::Weather;
    #[test]
    fn blades_are_laid_when_there_is_something_new_and_not_otherwise() {
        let fair = Weather { hour: 12., warm: 14., wind: 1., ..Default::default() };
        let mut w = World::lab_glade(3, fair);
        let mut l = Level::default();
        l.build(&w.floor);
        let mut g = Grass::default();
        let eye = [22.5, 32.5, 1.5];
        assert!(g.frame(Some(&w), &l, eye, 0.1));
        println!("{} blades", g.blades.len());
        assert!((4_000..60_000).contains(&g.blades.len()));
        assert!(!g.frame(Some(&w), &l, eye, 0.1) && !g.frame(Some(&w), &l, [23., 32.5, 1.5], 1.));
        w.green.rev += 1;
        let (k, t) = (32 * w.floor.w as usize + 20.., |t: &&mut Tuft| t.sort != Sort::Bare);
        w.green.tufts[k].iter_mut().find(t).expect("grass by the eye").high = 0.;
        assert!(g.frame(Some(&w), &l, eye, 0.3));
        let below = World::new(3, gem_core::data::Delver::ALL[0]);
        assert!(g.frame(Some(&below), &l, eye, 0.1) && g.blades.is_empty());
    }
    #[test]
    fn what_is_mown_has_no_flowers() {
        let fair = Weather { hour: 12., warm: 14., wind: 1., ..Default::default() };
        let mut w = World::lab_land(7);
        w.sky.fix(Some(fair));
        let mut l = Level::default();
        l.build(&w.floor);
        // One tile of a drift and one where they stand by ones and twos.
        for in_drift in [true, false] {
            let i = (0..w.green.tufts.len()).find(|i| { let (x, y) = (*i as i32 % w.floor.w, *i as i32 / w.floor.w); let t = &w.green.tufts[*i]; blooms(&w, t, x, y) && t.high > 0.4 && t.worn == 0. && w.floor.drift(x, y).is_some() == in_drift }).expect("flowers");
            let at = (i as i32 % w.floor.w, i as i32 / w.floor.w);
            let heads = |w: &World| { let mut b = vec![]; tile(w, &l, [at.0 as f32, at.1 as f32], at, true, &mut b); b.iter().filter(|b| b.look[3] == 3).count() };
            let was = heads(&w);
            w.green.tufts[i].high = STUBBLE;
            println!("{was} flowers, mown {}", heads(&w));
            assert!(was > 0 && heads(&w) == 0);
        }
    }
    #[test]
    fn loose_earth_does_not_lift_roots() {
        let fair = Weather { hour: 12., warm: 14., ..Default::default() };
        let mut w = World::lab_glade(3, fair);
        let mut level = Level::default();
        level.build(&w.floor);
        let eye = [22.5, 32.5, 1.5];
        let before = afresh(&w, &level, eye);
        for _ in 0..6 { w.lab_pour(gem_matter::Stuff::Earth, eye[0], eye[1]); }
        for _ in 0..240 { w.step(&Default::default()); }
        assert!(level.loose(Some(&w), &w.floor, 1.).is_some());
        let buried: Vec<_> = before.iter().filter(|b| {
            let [x, y, z, _] = b.at;
            level.ground_at(x, y) - z > gem_matter::GRAIN
        }).collect();
        assert!(!buried.is_empty(), "the spoil must lie over some roots");
        let after = afresh(&w, &level, eye);
        assert!(after.iter().all(|b| {
            let [x, y, z, _] = b.at;
            z == level.floor_at(x, y)
        }), "loose soil moved the roots");
    }
    #[test]
    fn lifting_low_boards_shows_the_same_grass_again() {
        let mut w = World::lab_land(7);
        let (x, y) = (38.5, 48.5);
        let i = w.floor.idx(x, y);
        let mut level = Level::default();
        let mut g = Grass::default();
        let eye = [x, y, 4.];
        let on = |b: &&Blade| b.at[0].floor() == x.floor() && b.at[1].floor() == y.floor();
        assert!(level.build(&w.floor).1);
        assert!(level.update(&w.floor));
        g.frame(Some(&w), &level, eye, 1.);
        let before: Vec<_> = g.blades.iter().filter(on).copied().collect();
        assert!(!before.is_empty());
        w.floor.lay_boards(x as i32, y as i32, w.floor.ground[i] + gem_core::decks::THICK, 3);
        assert!(level.build(&w.floor).1);
        assert!(level.update(&w.floor));
        g.ground();
        assert!(g.frame(Some(&w), &level, eye, 1.));
        assert!(!g.blades.iter().any(|b| on(&b)));
        w.lab_undeck(x, y);
        assert!(level.build(&w.floor).1);
        assert!(level.update(&w.floor));
        g.ground();
        assert!(g.frame(Some(&w), &level, eye, 1.));
        assert_eq!(g.blades.iter().filter(on).copied().collect::<Vec<_>>(), before);
    }
    /// All of them as they would be laid now, tile by tile, without the blank ones.
    fn afresh(w: &World, l: &Level, eye: [f32; 3]) -> Vec<Blade> { let mut g = Grass::default(); g.frame(Some(w), l, eye, 1.); g.blades }
    fn real(b: &[Blade]) -> Vec<Blade> { b.iter().filter(|b| **b != Blade::zeroed()).copied().collect() }
    #[test]
    fn a_tile_is_laid_anew_by_itself_and_one_out_of_reach_not_at_all() {
        let mut w = World::lab_land(7);
        (w.floor.things, w.floor.made) = Default::default();
        let mut l = Level::default();
        l.build(&w.floor);
        let mut eye = [w.player.x, w.player.y, 1.5];
        let mut g = Grass::default();
        assert!(g.frame(Some(&w), &l, eye, 1.));
        let far = |i: usize| ((i as i32 % w.floor.w) as f32 + 0.5 - eye[0]).hypot((i as i32 / w.floor.w) as f32 + 0.5 - eye[1]);
        let grows = |i: &usize| w.green.tufts[*i].sort == Sort::Grass && w.green.tufts[*i].high > 0.2;
        let near = (0..w.green.tufts.len()).filter(grows).find(|i| far(*i) < 12.).unwrap();
        let off = (0..w.green.tufts.len()).filter(grows).find(|i| (36. ..40.).contains(&far(*i))).unwrap();
        // Out of reach it grows, burns and is mown for nobody.
        for high in [0.9, 0., 0.5] { w.green.tufts[off].high = high; w.green.rev += 1; assert!(!g.frame(Some(&w), &l, eye, 1.)); }
        // Within it each of them is seen, for no more than its own blades.
        let was = w.green.tufts[near];
        for (what, t) in [("grown", Tuft { high: was.high + 0.07, ..was }), ("mown", Tuft { high: 0.05, ..was }), ("trodden", Tuft { worn: 0.5, high: was.high * 0.5, ..was }), ("burnt", Tuft { high: 0., burnt: 1., ..was })] {
            w.green.tufts[near] = t;
            w.green.rev += 1;
            assert!(g.frame(Some(&w), &l, eye, 1.), "{what}");
            assert!(g.anew.iter().map(|a| a.len()).sum::<usize>() < 100, "{what}: {:?}", g.anew);
            assert!(real(&g.blades) == afresh(&w, &l, eye), "{what}");
        }
        // Where there is no room for all of a tile's blades, all of it is laid anew.
        w.green.tufts[near] = was;
        w.green.rev += 1;
        assert!(g.frame(Some(&w), &l, eye, 1.) && real(&g.blades) == afresh(&w, &l, eye));
        // What has changed unseen is right when it comes within reach.
        let to = [(off as i32 % w.floor.w) as f32 + 0.5, (off as i32 / w.floor.w) as f32 + 0.5];
        let from = eye;
        for k in 1..=40 { let k = k as f32 / 40. * 0.7; eye = [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k, 1.5]; g.frame(Some(&w), &l, eye, 0.05); }
        let there = |b: &&Blade| b.at[0].floor() == to[0].floor() && b.at[1].floor() == to[1].floor();
        let (has, ought) = (real(&g.blades), afresh(&w, &l, eye));
        let has: Vec<_> = has.iter().filter(there).collect();
        assert!(!has.is_empty() && has.iter().zip(ought.iter().filter(there)).all(|(a, b)| *a == b));
    }
    /// The shader draws fewer the further off; there must always be as many here as it asks for.
    #[test]
    fn there_are_never_fewer_than_are_drawn() { for k in 0..300 { let d = k as f32 * 0.1; assert!(thick(d) >= thick(d + 0.1) - 1e-5); } assert!(thick(0.) == 1. && thick(30.) < 1e-5); }
    #[test]
    fn a_floor_without_grass_takes_the_old_blades_off_the_card() {
        let mut g = Grass { blades: vec![Blade::zeroed()], ..Grass::default() };
        g.forget();
        assert!(g.frame(None, &Level::default(), [0.; 3], 0.01), "the card is told");
        assert!(g.blades.is_empty());
    }
}
