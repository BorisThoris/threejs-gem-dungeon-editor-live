//! Borders have a life of their own. Where two kinds of place run into one another (`delve::mingle`), what the one sheds meets
//! what the other does, and what comes of that is in the bank with everything else: fungus feeds on bones and on old boards,
//! creeper drinks, slag goes hard in the wet, a film of oil lies on black water, and next to embers whatever burns has burnt.
//! Nobody has written down which borders there are. Where the bank says nothing of two of them, nothing comes of it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::{Biome, RoomKind, Tile};
use crate::rng::hash;
use crate::state::*;
use crate::tuning::hems::*;
use gem_matter::{Meet, Stuff, bank::sears, meet};

#[derive(Clone, Default, Debug)]
pub struct Hems { /// Where something comes up out of the ground: the tile, what, and how much of it stands there.
    pub seeps: Vec<(u32, Stuff, f32)>, /// Where what has gone hard is still hot underneath.
    pub steams: Vec<(f32, f32)> }
crate::pack::pack!(Hems { seeps, steams });
impl Hems { /// Its tiles are among so many, and what steams is on the floor.
    pub(crate) fn sane(&self, tiles: usize, on: impl Fn(f32, f32) -> bool) -> bool { self.seeps.iter().all(|s| (s.0 as usize) < tiles) && self.steams.iter().all(|s| on(s.0, s.1)) } }

/// What there is loose in a place that is built like this, what there is most of first.
pub fn sheds(b: Biome) -> &'static [Stuff] {
    match b { Biome::Timber => &[Stuff::Wood, Stuff::Oil], Biome::Stone => &[Stuff::Stone], Biome::Moss => &[Stuff::Fungus, Stuff::Creeper], Biome::Cistern => &[Stuff::Water], Biome::Ember => &[Stuff::Slag, Stuff::Ember], Biome::Bone => &[Stuff::Bone, Stuff::Blood] }
}
/// How well cloth and paper keep on a wall there, 0 to 1: not at all where anything lies that sears, and badly in the wet and among what grows.
pub fn hangs(b: Biome) -> f32 {
    let any = |is: &dyn Fn(Stuff) -> bool| sheds(b).iter().any(|s| is(*s));
    if any(&sears) { 0. } else if any(&|s| s.row().grows.is_some() || crate::wet::douses(s)) { 0.4 } else { 1. }
}
/// What comes of two places meeting: how, and what does it to what.
pub fn comes_of(a: Biome, b: Biome) -> Option<(Meet, Stuff, Stuff)> {
    sheds(a).iter().flat_map(|p| sheds(b).iter().map(move |q| (*p, *q)))
        .filter_map(|(p, q)| meet(p, q).map(|(m, first)| if first { (m, p, q) } else { (m, q, p) }))
        .find(|m| matches!(m.0, Meet::Feed | Meet::Set(_) | Meet::Light | Meet::Float | Meet::Foul))
}

impl World {
    /// Before anybody comes. A few patches to a border, and never at a door or where one arrives.
    pub(crate) fn hems_lay(&mut self) {
        self.hems = Hems::default();
        if self.floor.plan.tiles.is_empty() { return; }
        let (f, seed) = (&self.floor, self.seed ^ hash("hems").wrapping_add(self.depth));
        let dice = |i: usize| { let h = (seed ^ i as u32).wrapping_mul(0x9e37_79b1); (h ^ h >> 15).wrapping_mul(0x2545_f491) };
        let ways: Vec<(f32, f32)> = f.doors.iter().map(|d| d.center()).chain([f.start, f.start, f.exit]).collect();
        let mut all: Vec<(u32, usize, (f32, f32), (Meet, Stuff, Stuff))> = (0..f.tiles.len()).filter_map(|i| {
            if f.tiles[i] != Tile::Floor || f.door_at[i] >= 0 { return None; }
            let mix = f.mix_at(i);
            let (a, b) = mix.pair();
            if mix.share(a).smaller(mix.share(b)) < BOTH { return None; }
            let what = comes_of(a, b)?;
            let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            let quiet = usize::try_from(f.room_at[i]).is_ok_and(|r| !matches!(f.rooms[r].kind, RoomKind::Normal | RoomKind::Treasure | RoomKind::Exit | RoomKind::Start) || f.made_of(r).is_some());
            let patch = crate::place::noise(x * PATCHES + (seed & 255) as f32, y * PATCHES) < 0.5;
            if quiet || patch || ways.iter().any(|w| (w.0 - x).hypotenuse(w.1 - y) < CLEAR) || (f.start.0 - x).hypotenuse(f.start.1 - y) < CLEAR * 2. || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i) { return None; }
            Some((dice(i), i, (x, y), what))
        }).collect();
        all.sort_by_key(|a| (a.0, a.1));
        let (mut wet, mut grown) = (0, 0);
        for (_, i, (x, y), (how, a, b)) in all {
            // What is not worth walking round is worth seeing.
            let lets = |w: &mut World, s: Stuff, much: f32| if !sears(s) && s.row().flow.is_some() { w.pour(s, x, y, much); w.hems.seeps.push((i as u32, s, much)); };
            match how {
                Meet::Feed if grown < GROWS && self.growth.cells.len() < crate::tuning::growth::SOWN + OVER => { grown += 1; if wet < WET && b.row().flow.is_some() { wet += 1; lets(self, b, POOL); } self.growth_sow(a, x, y, PATCH); }
                Meet::Set(_) if wet < WET => { wet += 1; self.pour(Stuff::Clinker, x, y, CRUST); lets(self, b, POOL); if self.hems.steams.len() < STEAMS { self.hems.steams.push((x, y)); } }
                Meet::Float | Meet::Foul if wet < WET => { wet += 1; lets(self, b, POOL); lets(self, a, FILM); }
                Meet::Light => self.chars(x, y, 0.8, 255.),
                _ => {}
            }
        }
    }
    /// How much of a stuff stands on a tile, whatever lies on it: 1 is one cell, full.
    pub fn hems_on(&self, tile: u32, s: Stuff) -> f32 {
        const K: i32 = crate::tuning::wet::CELLS;
        let (tx, ty) = ((tile as i32 % self.floor.w) as f32, (tile as i32 / self.floor.w) as f32);
        (0..K * K).filter_map(|k| self.pools.place(self.pools.cell(tx + ((k % K) as f32 + 0.5) / K as f32, ty + ((k / K) as f32 + 0.5) / K as f32)))
            .map(|i| { let c = &self.pools.cells[i]; if c.stuff == s { c.deep } else { c.under.filter(|u| u.0 == s).map_or(0., |u| u.1) } }).sum()
    }
    /// Each of them comes up again as it dries or is drunk, slowly, and no higher than it stood; nothing else that lies there does.
    fn hems_seep(&mut self) {
        let turn = (self.sim.beat % SEEPS_EVERY) as usize;
        if !turn.is_multiple_of(SEEPS_APART) { return; }
        let Some(&(i, s, much)) = self.hems.seeps.get(turn / SEEPS_APART) else { return };
        let (tx, ty) = (i as i32 % self.floor.w, i as i32 / self.floor.w);
        let lack = much - self.hems_on(i, s);
        // Not up through ice.
        let shut = self.pools.on(tx, ty, |o| o.row().warmth.melts.is_some()) > 0.;
        if lack > 0.05 && !shut { self.pour(s, tx as f32 + 0.5, ty as f32 + 0.5, lack.smaller(SEEPS)); }
    }
    /// It hisses now and then, near enough to be heard, and nobody comes for that.
    pub(crate) fn hems_step(&mut self) {
        self.hems_seep();
        if self.hems.steams.is_empty() || !self.sim.beat.is_multiple_of(STEAMS_EVERY) { return; }
        let (px, py) = (self.player.x, self.player.y);
        let near: Vec<(f32, f32)> = self.hems.steams.iter().copied().filter(|s| (s.0 - px).hypotenuse(s.1 - py) < HEARD).collect();
        if near.is_empty() { return; }
        let (x, y) = near[(self.sim.beat / STEAMS_EVERY) as usize % near.len()];
        // Under a crust that has been carried off there is nothing any more.
        if self.pools.at(x, y).is_some_and(|p| p.0 == Stuff::Clinker) { self.emit(Ev::Quench, x, y, 0.4); self.gas_steam(x, y, crate::tuning::flakes::DROP_STEAM); } else { self.hems.steams.retain(|s| *s != (x, y)); }
    }
}

impl World {
    /// For the lab: a real floor with nobody on it, a few steps off the broadest border of `a` and `b` there is, on the side that is `a`.
    /// Seeds without one are passed over.
    pub fn lab_hem(seed: u32, depth: u32, a: Biome, b: Biome) -> World {
        (seed..seed + 200).find_map(|seed| {
            let mut w = World::new(seed, crate::data::Delver::ALL[0]);
            if depth > 1 { w.enter(depth); }
            let f = &w.floor;
            let light = crate::delve::lit(f);
            let mixed = |x: i32, y: i32| { let i = (y * f.w + x) as usize; f.tiles[i].open() && { let m = f.mix_at(i); m.share(a).smaller(m.share(b)) > 0.25 } };
            let mut best: Option<(f32, (f32, f32), (f32, f32))> = None;
            for y in 6..f.h - 6 { for x in 6..f.w - 6 {
                if !mixed(x, y) { continue; }
                let to = (x as f32 + 0.5, y as f32 + 0.5);
                let much = (-3..=3).flat_map(|v| (-3..=3).map(move |u| (u, v))).filter(|(u, v)| mixed(x + u, y + v)).map(|(u, v)| 1. + light[((y + v) * f.w + x + u) as usize] as u8 as f32).sum::<f32>();
                if best.is_some_and(|b| b.0 >= much) { continue; }
                for k in 0..16 {
                    let (s, c) = (k as f32 * std::f32::consts::TAU / 16.).sine_cosine();
                    let at = (to.0 + c * 4.5, to.1 + s * 4.5);
                    let i = f.idx(at.0, at.1);
                    if f.tiles[i] == Tile::Floor && f.flags[i] == 0 && f.mix_at(i).share(a) > 0.5 && crate::nav::clear(f, at.0, at.1, to.0, to.1, false) { best = Some((much, at, to)); break; }
                }
            } }
            let (_, at, to) = best.filter(|b| b.0 > 26.)?;
            w.mobs.clear();
            (w.player.x, w.player.y, w.player.px, w.player.py) = (at.0, at.1, at.0, at.1);
            w.player.face = (to.1 - at.1).arctangent2(to.0 - at.0);
            Some(w)
        }).expect("a border of the two in two hundred floors")
    }
}
