//! What fire, water and cold leave on the floor, in the cells the pools lie in. Char stays for as long as the floor does; damp
//! dries, and frost goes when what it came from has; and feet rub off what is loose of it (`tread.rs`). Walls and ceilings
//! have theirs (`faces.rs`), and a wall is as damp as the cells at its foot (`seeps.rs`).

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::nav::clear;
use crate::pack::Pack;
use crate::state::*;
use crate::tuning::{DT, senses::*, wet::CELLS};
use gem_matter::chills;

/// The kinds of trace, as `Traces::level` takes them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trace { Char, Damp, Rime }

#[derive(Clone, Default)]
pub struct Traces {
    pub w: i32, pub h: i32, /// Goes up when anything can be seen to be different.
    pub rev: u32, /// Cells with anything on them, in no order.
    pub cells: Vec<u32>,
    /// By cell: how much there is of each, 0 to 255, and one more than its place in `cells`.
    much: [Vec<u8>; 3], of: Vec<u32>, turn: usize,
    /// How much frost a cell had when this round first came to it, and which round that was: many edges reach one cell, and it
    /// grows no faster for that.
    had: Vec<(u8, u8)>, /// The same on walls and ceilings.
    pub faces: crate::faces::Faces,
}
/// What is written of them: the cells with anything on them and how much of each kind, and those that had frost lately. All
/// others are clean.
struct Marks { w: i32, h: i32, turn: usize, cells: Vec<u32>, levels: Vec<[u8; 3]>, frost: Vec<(u32, (u8, u8))>, faces: crate::faces::Faces }
crate::pack::pack!(Marks { w, h, turn, cells, levels, frost, faces });
impl Pack for Traces {
    fn put(&self, o: &mut crate::pack::Out) {
        // `of` says where each is in `cells`, and `rev` is for whoever draws them.
        let Traces { w, h, rev: _, cells, much, of: _, turn, had, faces } = self;
        Marks {
            w: *w, h: *h, turn: *turn, cells: cells.clone(), levels: cells.iter().map(|c| much.each_ref().map(|m| m[*c as usize])).collect(),
            faces: faces.clone(), frost: had.iter().enumerate().filter(|h| *h.1 != (0, 0)).map(|(i, h)| (i as u32, *h)).collect(),
        }.put(o);
    }
    fn get(i: &mut crate::pack::In) -> Option<Traces> {
        let Marks { w, h, turn, cells, levels, frost, faces } = Marks::get(i)?;
        if !(0..=512 * CELLS).contains(&w) || !(0..=512 * CELLS).contains(&h) || levels.len() != cells.len() { return None; }
        let n = (w * h) as usize;
        if !faces.sane(n / (CELLS * CELLS) as usize) { return None; }
        let mut t = Traces { w, h, rev: 0, much: std::array::from_fn(|_| vec![0; n]), of: vec![0; n], turn, had: vec![(0, 0); n], cells, faces };
        for (k, c) in t.cells.iter().enumerate() {
            let to = t.of.get_mut(*c as usize).filter(|o| **o == 0)?;
            *to = k as u32 + 1;
            for (m, l) in t.much.iter_mut().zip(levels[k]) { m[*c as usize] = l; }
        }
        for (c, h) in frost { *t.had.get_mut(c as usize)? = h; }
        Some(t)
    }
    fn shape(s: &mut crate::pack::Shape) { Marks::shape(s); }
}
/// Steps of a trace that can be told apart.
const SHADES: u8 = 32;
impl Traces {
    fn of(f: &Floor, rev: u32) -> Traces { let (w, h) = (f.w * CELLS, f.h * CELLS); let n = (w * h) as usize; Traces { w, h, rev: rev + 1, cells: vec![], much: std::array::from_fn(|_| vec![0; n]), of: vec![0; n], turn: 0, had: vec![(0, 0); n], faces: Default::default() } }
    fn cell(&self, x: f32, y: f32) -> Option<usize> { let c = |v: f32| (v * CELLS as f32).floor() as i32; let (x, y) = (c(x), c(y)); (x >= 0 && y >= 0 && x < self.w && y < self.h).then_some((y * self.w + x) as usize) }
    /// How much of a trace there is in a cell, 0 to 255.
    pub fn level(&self, k: Trace, cell: u32) -> u8 { self.much[k as usize].get(cell as usize).copied().unwrap_or(0) }
    pub fn at(&self, k: Trace, x: f32, y: f32) -> u8 { self.cell(x, y).map_or(0, |c| self.level(k, c as u32)) }
    /// All that a wall is told by it, as numbers for the tape: how much of each lies where, and what is still to be looked at.
    pub(crate) fn told(&self, mut to: impl FnMut(u64)) {
        for c in &self.cells { to(self.much.iter().fold(*c as u64, |n, m| n << 8 | m[*c as usize] as u64)); }
        self.faces.told(&mut to);
    }
    fn set(&mut self, k: Trace, c: usize, to: u8) {
        let m = &mut self.much[k as usize][c];
        if *m / SHADES != to / SHADES { self.rev += 1; }
        *m = to;
        if to > 0 && self.of[c] == 0 { self.cells.push(c as u32); self.of[c] = self.cells.len() as u32; }
    }
    /// Towards `to` by no more than `by`, and never less than there is.
    fn grow(&mut self, k: Trace, c: usize, to: f32, by: f32) { let was = self.much[k as usize][c]; let to = to.clamp(0., 255.).smaller(was as f32 + by.larger(0.)) as u8; if to > was { self.set(k, c, to); } }
    /// A foot comes down there: rime is crushed under it, and it takes soot along until only what is burnt in is left. Whether it took any.
    pub(crate) fn trod(&mut self, x: f32, y: f32) -> bool {
        let Some(c) = self.cell(x, y) else { return false };
        self.fade(Trace::Rime, c, CRUSHES);
        let was = self.much[Trace::Char as usize][c];
        if was > BURNT_IN { self.set(Trace::Char, c, BURNT_IN + ((was - BURNT_IN) as f32 * (1. - RUBS)) as u8); }
        was > BURNT_IN
    }
    fn fade(&mut self, k: Trace, c: usize, by: f32) { let was = self.much[k as usize][c]; if was > 0 { self.set(k, c, was.saturating_sub(by.larger(1.) as u8)); } }
}

/// The same for a cell every time.
fn whim(c: usize) -> f32 { ((c as u32).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. }
/// Every cell whose middle is within `r` of a point, and how far that is.
fn round(t: &Traces, x: f32, y: f32, r: f32) -> Vec<(usize, f32, (f32, f32))> {
    let (k, n) = (CELLS as f32, (r * CELLS as f32).ceil() as i32);
    let (cx, cy) = ((x * k).floor(), (y * k).floor());
    (-n..=n).flat_map(|j| (-n..=n).map(move |i| ((cx + i as f32 + 0.5) / k, (cy + j as f32 + 0.5) / k))).filter_map(|p| { let d = (p.0 - x).hypotenuse(p.1 - y); if d > r { None } else { t.cell(p.0, p.1).map(|c| (c, d, p)) } }).collect()
}

impl World {
    /// Fresh ground, with nothing on it and nothing over it.
    pub(crate) fn senses_open(&mut self) {
        self.traces = Traces::of(&self.floor, self.traces.rev);
        self.tread = Default::default();
        self.smoke = crate::smoke::Smoke::of(&self.floor, self.smoke.rev);
    }
    pub(crate) fn senses_step(&mut self) { self.tread_step(); self.traces_step(); self.smoke_step(); self.groan_step(); self.cracks_step(); self.drips_step(); self.song_step(); }

    /// Something as hot as fire has been at the floor about a point.
    pub(crate) fn chars(&mut self, x: f32, y: f32, r: f32, by: f32) {
        self.faces_char(x, y, r, by);
        for (c, d, p) in round(&self.traces, x, y, r) {
            let to = 300. * (1. - d / r) + 90. * (whim(c) - 0.5);
            if to > self.traces.much[Trace::Char as usize][c] as f32 && self.floor.tile(p.0, p.1).open() && !self.floor.courtyard_ward(p.0, p.1) && clear(&self.floor, x, y, p.0, p.1, false) {
                self.traces.grow(Trace::Char, c, to, by);
                self.traces.much[Trace::Damp as usize][c] = 0; }
        }
    }

    /// Water comes down on the floor about a point, or stands in the air there.
    pub(crate) fn damps(&mut self, x: f32, y: f32, r: f32) {
        self.faces_spray(x, y, r);
        for (c, d, p) in round(&self.traces, x, y, r) { if self.floor.tile(p.0, p.1).open() { let to = 330. * (1. - d / r) + 60. * (whim(c) - 0.5); self.traces.grow(Trace::Damp, c, to, 60.); } }
    }

    fn traces_step(&mut self) {
        let turn = self.traces.turn;
        self.traces.turn = turn.wrapping_add(1);
        let k = turn % SLICES;
        let secs = SLICES as f32 * DT;
        for i in (k..self.fires.len()).step_by(SLICES) { let f = self.fires[i]; if f.heat > 0.35 { self.chars(f.x as f32 + 0.5, f.y as f32 + 0.5, CHARS, CHARRING); } }
        // What lies there is damp when it has gone, and round what is frozen the frost grows out.
        for i in (k..self.pools.cells.len()).step_by(SLICES) {
            let c = self.pools.cells[i];
            if c.stuff.row().warmth.melts.is_some() { let (x, y) = self.pools.spot(c.at); self.rimes(x, y, RIME_REACH, secs); }
            else if !gem_matter::bank::sears(c.stuff) { self.traces.set(Trace::Damp, c.at as usize, 255); }
        }
        for i in (k..self.mobs.len()).step_by(SLICES) {
            let m = &self.mobs[i];
            let r = if m.gone || m.mode == Mode::Dead { 0. } else { chills(crate::ether::figure(m.kind)) };
            if r > 0. { let (x, y) = (m.x, m.y); self.rimes(x, y, r, secs); }
        }
        self.faces_step(k);
        // It is cold behind a wall that hides a way, and that comes out at the joint: frost lies along its foot, where no lamp warms it.
        if self.anybody(|p| self.band_of(p) >= 4) { for i in (k..self.floor.doors.len()).step_by(SLICES) {
            let d = &self.floor.doors[i];
            if d.kind != DoorKind::Crack || d.open > 0. || self.door_overgrown(d) { continue; }
            let (c, across) = (d.center(), d.across);
            if !self.anybody(|p| self.band_of(p) >= 4 && (c.0 - p.x).hypotenuse(c.1 - p.y) <= SEAM_FAR) { continue; }
            for side in [-0.56, 0.56] { for along in [-0.4, 0., 0.4] { let (x, y) = if across { (c.0 + side, c.1 + along) } else { (c.0 + along, c.1 + side) }; self.rimes(x, y, SEAM_REACH, secs * SEAM_COLD); } }
        } }
        let t = &mut self.traces;
        let mut i = k;
        while i < t.cells.len() {
            let c = t.cells[i] as usize;
            t.fade(Trace::Damp, c, 255. * secs / DAMP_LASTS);
            t.fade(Trace::Rime, c, 255. * secs / RIME_LASTS);
            if t.much.iter().all(|m| m[c] == 0) {
                t.of[c] = 0;
                t.cells.swap_remove(i);
                if let Some(m) = t.cells.get(i) { t.of[*m as usize] = i as u32 + 1; }
            }
            i += SLICES;
        }
    }
    /// Frost about something cold, ragged, and further out only once it is there nearer by.
    pub(crate) fn rimes(&mut self, x: f32, y: f32, r: f32, secs: f32) {
        for (c, d, p) in round(&self.traces, x, y, r) {
            let to = 255. * (1.15 - d / r) * (0.55 + 0.6 * whim(c));
            if to <= self.traces.much[Trace::Rime as usize][c] as f32 || !self.floor.tile(p.0, p.1).open() || self.hot(p.0, p.1) || !clear(&self.floor, x, y, p.0, p.1, false) { continue; }
            // It has to outgrow what goes in the same time.
            let round = (self.traces.turn / SLICES % 255) as u8 + 1;
            let t = &mut self.traces;
            let was = t.much[Trace::Rime as usize][c];
            if t.had[c].1 != round { t.had[c] = (was, round); }
            let most = t.had[c].0 as f32 + 255. * secs * (1. / RIME_TAKES + 1. / RIME_LASTS);
            t.grow(Trace::Rime, c, to, most - was as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::Stuff;
    fn after(w: &mut World, s: f32) { for _ in 0..(s * 60.) as usize { w.step(&Input::default()); w.player.lives = 9; } }

    #[test]
    fn what_has_burnt_stays_black() {
        let mut w = World::lab(5);
        w.lab_light(9.5, 6.5);
        after(&mut w, 8.);
        assert!(w.fires.is_empty());
        let black = w.traces.at(Trace::Char, 9.4, 6.4);
        assert!(black > 150 && w.traces.at(Trace::Char, 9.4, 8.4) == 0, "{black}");
        after(&mut w, 60.);
        assert_eq!(w.traces.at(Trace::Char, 9.4, 6.4), black);
        // On the next floor there is only what that floor began with.
        w.enter(2);
        // None of it comes along. Somebody may have had a fire on the next floor long ago (see `secrets::tales`): that is there for whoever comes.
        let mut fresh = World::lab(5);
        fresh.enter(2);
        assert!(w.traces.cells == fresh.traces.cells && w.traces.much == fresh.traces.much);
    }

    #[test]
    fn a_pool_leaves_damp_that_dries_and_books_that_agree() {
        let mut w = World::lab(5);
        w.lab_pour(Stuff::Water, 9.5, 6.5);
        after(&mut w, 1.);
        assert!(w.traces.at(Trace::Damp, 9.5, 6.5) > 240);
        after(&mut w, 150.);
        assert!(w.pools.cells.is_empty() && w.traces.cells.is_empty() && w.traces.of.iter().all(|o| *o == 0), "{:?}", w.traces.cells);
    }

    #[test]
    fn frost_creeps_past_the_ice_and_goes_with_it() {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_pour(Stuff::Ice, 9.5, 6.5);
        let edge = w.pools.cells.iter().map(|c| w.pools.spot(c.at).0).fold(0., Alike::larger) + 0.3;
        after(&mut w, 0.6);
        let soon = w.traces.at(Trace::Rime, edge, 6.5);
        after(&mut w, 5.);
        assert!(w.traces.at(Trace::Rime, edge, 6.5) > soon, "{soon}");
        w.pools.cells.clear();
        w.pools = crate::wet::Pools::dry(&w.floor, w.pools.rev);
        after(&mut w, RIME_LASTS + 4.);
        assert_eq!(w.traces.at(Trace::Rime, edge, 6.5), 0);
    }
}
