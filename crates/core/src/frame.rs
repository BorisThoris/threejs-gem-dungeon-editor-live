//! What a roof stands on, and how much of what it can bear is asked of it. A room's roof is bays, one over each tile, joined to
//! the next and to the walls, with beams from pillar to pillar and on to the wall. The weight of every bay goes down by
//! whatever is stiffest: take a pillar away, or cut half of it away, and the rest has more to bear. Each bay and each pillar was
//! made for what it bore when the place was built, and for some more; one that is asked for more than that cracks, and
//! comes down after a while, the furthest gone first. Then there is less to bear, and the rest may hold after all.
//!
//! Nothing is worked out until something is taken away or struck, and only in that room; then it is a few rounds a step, in
//! the same order always, until it lies still again.

use gem_matter::same::Alike;
use crate::building::Fall;
use crate::map::*;
use crate::state::*;
use crate::support::{Load, On, Rest};
use crate::sum::{JOINT, NONE, Piece, UNIT, grains, rounds, stiff, units};
use gem_matter::{GRAIN, Stuff};
use crate::tuning::{DT, building::{ROOF_WARNS, ROOF_HURTS, ROOF_HEARD}, frame::*};

/// What a bay weighs, and how little one has to move to lie still, in `sum`'s units.
const BAY: i32 = BAY_WEIGHS as i32 * UNIT;
const QUIET: i32 = BAY / 1000;
#[derive(Clone, Copy, Debug)]
pub struct Bay {
    pub tile: usize,
    /// The bays beside it, west, east, north, south; or the wall; and how stiffly it is joined to each.
    near: [u32; 4], joins: [i32; 4], /// Its own weight and what lies on it, in units: see `sum`.
    heft: i32, /// How much of that lies on it, by `Lies`.
    laid: [i32; Lies::KINDS],
    /// How far it hangs, and how far it may.
    pub bends: i32, bears: i32, /// What a blow or a blast has shaken into it and is on its way out.
    shaken: f32, /// For how long it has been asked too much.
    over: f32,
    pub gone: bool,
}
crate::pack::pack!(Bay { tile, near, joins, bends, bears, shaken, over, gone, heft, laid });
/// What can lie on a roof. Each is told by itself, and the bay bears all of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lies { Snow, Ground, Other }
impl Lies { pub const KINDS: usize = 3; }
impl Bay {
    /// How many times what it weighs itself is on it, with that.
    pub(crate) fn laden(&self) -> f32 { if self.gone { 0. } else { self.heft as f32 / BAY as f32 } }
    pub(crate) fn rots(&mut self, share: f32) { self.bears = (self.bears as f32 * share).larger(1.) as i32; }
    /// Something heavy came down on it.
    pub(crate) fn struck(&mut self, by: f32) { self.shaken = (self.shaken + by / grains(self.bears)).smaller(SHAKEN_MOST); }
    /// How much of what it bears is asked of it. Over 1 it is going.
    pub fn share(&self) -> f32 { if self.gone { 0. } else { self.bends as f32 / self.bears as f32 + self.shaken } }
}
/// One tile of what is laid over the open.
#[derive(Clone, Copy, Debug)]
pub struct Board { pub tile: usize, pub stuff: Stuff, pub thick: f32, /// How much of it is left, 0 to 1, how hot it is and how brittle, as a body keeps it for a grain.
    pub left: f32, pub heat: u8, pub frail: u8, /// Whether it bears on something west, east, north and south of it; and whether it lies on what is under it.
    pub rests: [bool; 4], pub lies: bool, /// What is on it, in grains of stone.
    pub load: f32 }
impl Board {
    fn deep(&self) -> f32 { self.thick / GRAIN }
    fn weighs(&self) -> f32 { self.stuff.weighs() * self.deep() * self.left / (GRAIN * GRAIN) + self.load }
    /// How far it may be bent. Under planks run joists, and stone is laid in a bow, where it is pressed and not pulled.
    fn bears(&self) -> f32 {
        let (pressed, pulled) = self.stuff.holds(self.heat, self.frail);
        JOISTS * pulled.larger(pressed * BOWED) * self.deep() * self.deep() / 6. * self.left
    }
}
/// One of the things a roof stands on.
#[derive(Clone, Copy, Debug)]
pub struct Post { pub thing: usize, bay: usize, /// How much of its narrowest place is left, 0 to 1; and how much of what that bears was asked of it when it was made.
    left: f32, asked: f32, /// What it bore then.
    built_for: f32, /// How far gone it is from being asked too much.
    pub worn: f32 }
crate::pack::pack!(Post { thing, bay, left, asked, built_for, worn });
#[derive(Clone, Debug, Default)]
pub struct Frame { pub room: i16, pub bays: Vec<Bay>, pub posts: Vec<Post>, /// Nothing in it moves any more.
    pub still: bool }
crate::pack::pack!(Frame { room, bays, posts, still });

impl Frame {
    pub(crate) fn sane(&self, tiles: usize, things: usize) -> bool {
        let n = self.bays.len();
        self.bays.iter().all(|b| b.tile < tiles && b.near.iter().all(|k| *k == NONE || (*k as usize) < n)) && self.posts.iter().all(|p| p.thing < things && p.bay < n)
    }
    /// The roof of a room as it was made: with everything there that is there now.
    pub(crate) fn of(f: &Floor, rests: &[Rest], fallen: &[usize], room: i16) -> Frame {
        let w = f.w as usize;
        let country = f.is_country();
        let mut at = vec![NONE; f.tiles.len()];
        let mut bays: Vec<Bay> = vec![];
        for i in 0..f.tiles.len() {
            if f.room_at[i] != room || !f.tiles[i].open() || f.door_at[i] >= 0 || f.ceil[i] >= crate::land::SKY || f.courtyard_ward_tile(i) { continue; }
            if country && f.walls.at((i % w) as i32, (i / w) as i32).is_some() { continue; }
            at[i] = bays.len() as u32;
            bays.push(Bay { tile: i, near: [NONE; 4], joins: [JOINT; 4], heft: BAY, laid: [0; Lies::KINDS], bends: 0, bears: BAY, shaken: 0., over: 0., gone: fallen.contains(&i) });
        }
        for b in &mut bays {
            let around = [b.tile - 1, b.tile + 1, b.tile - w, b.tile + w];
            b.near = around.map(|i| at[i]);
            if country && f.soil.get(b.tile) == Some(&crate::land::Soil::Built) {
                // In the open, only another bay at this height or a wall can hold it.
                let roof = f.roof_was(b.tile);
                for (d, i) in around.into_iter().enumerate() {
                    if (f.roof_was(i) - roof).abs() > GRAIN { b.near[d] = NONE; }
                    if b.near[d] != NONE { continue; }
                    let (x, y) = ((i % w) as i32, (i / w) as i32);
                    let wall = f.tiles[i] == Tile::Wall && f.ceil[i] + GRAIN >= roof && !f.walls.bare(x, y);
                    if !wall { b.joins[d] = 0; }
                }
            }
        }
        let mut posts = vec![];
        for r in rests {
            // One that is gone and still in the list has gone just now: the roof was made with it.
            let (Load::Roof, On::Thing(i)) = (r.load, r.on) else { continue };
            let Some(t) = f.things.get(i) else { continue };
            let bay = at[f.idx(t.x, t.y)];
            if bay == NONE { continue; }
            posts.push(Post { thing: i, bay: bay as usize, left: 1., asked: SAFE, built_for: 0., worn: 0. });
            // A beam each way, until it is in the wall.
            for (d, back) in [(0, 1), (1, 0), (2, 3), (3, 2)] {
                let mut k = bay;
                while k != NONE {
                    let on = bays[k as usize].near[d];
                    if bays[k as usize].joins[d] > 0 { bays[k as usize].joins[d] = stiff(BEAM); }
                    if on != NONE { bays[on as usize].joins[back] = stiff(BEAM); }
                    k = on;
                }
            }
        }
        let mut f_ = Frame { room, bays, posts, still: false };
        f_.rounds(SETTLES, QUIET);
        let n = f_.bays.iter().filter(|b| !b.gone).count().max(1) as f32;
        let mean = f_.bays.iter().map(|b| b.bends as f32).sum::<f32>() / n;
        for b in &mut f_.bays { b.bears = (MARGIN * (b.bends as f32 * (1. - EVEN) + mean * EVEN)).larger(1.) as i32; }
        // What wants shoring up was never good for much, but for no more than once.
        let mut shored = vec![false; f_.bays.len()];
        for k in 0..f_.posts.len() {
            let (thing, bay) = (f_.posts[k].thing, f_.posts[k].bay);
            f_.posts[k].built_for = f_.bays[bay].bends.max(1) as f32 * PILLAR;
            // The country's posts are part of the building, not repairs to a weak roof.
            if country || f.things[thing].kind != ThingKind::Post { continue; }
            let (x, y) = ((f_.bays[bay].tile % w) as i32, (f_.bays[bay].tile / w) as i32);
            for (b, was) in f_.bays.iter_mut().zip(&mut shored) { if ((b.tile % w) as i32 - x).abs().larger(((b.tile / w) as i32 - y).abs()) <= 1 && !std::mem::replace(was, true) { b.bears = (b.bears as f32 * SHORED).larger(1.) as i32; } }
        }
        f_.still = true;
        f_
    }
    /// What is laid over the open instead of over a room: each piece with its own weight and strength, borne only where it says so.
    /// How far a bay hangs is then how much it is bent, in what a tile weighs times tiles: as in a beam, for that is the same sum.
    pub(crate) fn over(w: usize, boards: &[Board]) -> Frame {
        let mut bays: Vec<Bay> = boards.iter().map(|b| {
            let near = [b.tile - 1, b.tile + 1, b.tile - w, b.tile + w].map(|i| boards.iter().position(|o| o.tile == i).map_or(NONE, |k| k as u32));
            Bay { tile: b.tile, near, joins: std::array::from_fn(|d| if near[d] != NONE || b.rests[d] { JOINT } else { 0 }), heft: units(b.weighs()), laid: [0; Lies::KINDS], bends: 0, bears: units(b.bears()).max(1), shaken: 0., over: 0., gone: false }
        }).collect();
        // One that lies on the ground is not bent by what is beside it.
        for (b, on) in bays.iter_mut().zip(boards) { if on.lies { (b.near, b.joins) = ([NONE; 4], [stiff(PILLAR); 4]); } }
        let mut f = Frame { room: -1, bays, posts: vec![], still: false };
        f.rounds(SETTLES, QUIET);
        f
    }
    /// What lies there and how good it is has changed; how it hangs has not yet.
    pub(crate) fn laden(&mut self, boards: &[Board]) {
        for (b, on) in self.bays.iter_mut().zip(boards) {
            let (heft, bears) = (units(on.weighs()), units(on.bears()).max(1));
            if (heft - b.heft).abs() > b.heft / 100 || (bears - b.bears).abs() > b.bears / 100 { (b.heft, b.bears, self.still) = (heft, bears, false); }
        }
    }
    /// Whether these are its pieces, held up as they were.
    pub(crate) fn lies_on(&self, boards: &[Board]) -> bool {
        self.bays.len() == boards.len() && self.bays.iter().zip(boards).all(|(b, on)| b.tile == on.tile && if on.lies { b.joins[0] == stiff(PILLAR) } else { (0..4).all(|d| b.near[d] != NONE || (b.joins[d] > 0) == on.rests[d]) && b.joins[0] < stiff(PILLAR) })
    }
    /// One piece less or a hold less: what was overburdened already still is.
    pub(crate) fn goes_on_from(&mut self, was: &Frame) { for b in &mut self.bays { if let Some(o) = was.bays.iter().find(|o| o.tile == b.tile) { (b.shaken, b.over) = (o.shaken, o.over); } } }
    /// So many seconds of it. Says which piece is asked the most over what it bears, and whether it has only just begun to be.
    pub(crate) fn bends(&mut self, secs: f32) -> Option<(usize, bool)> {
        if !self.still { let least = self.bays.iter().map(|b| b.bears).min().unwrap_or(0); self.still = self.rounds(ROUNDS * 2, 1) <= least / 1000; }
        let mut worst: Option<(f32, usize, bool)> = None;
        for b in &mut self.bays {
            let over = b.share() - 1.;
            b.shaken = (b.shaken - SHAKES_OUT * secs).larger(0.);
            if over <= 0. { b.over = 0.; continue; }
            let first = b.over == 0.;
            b.over += secs;
            if (first || b.over > FINDS + (SLOW / over).smaller(SLOWEST)) && worst.is_none_or(|w| over > w.0) { worst = Some((over, b.tile, first)); }
        }
        worst.map(|w| (w.1, w.2))
    }
    /// Lets the weight find its way for so many rounds, or until it is so quiet: see `sum`. Says how far the bay still went that went furthest.
    fn rounds(&mut self, n: usize, quiet: i32) -> i32 {
        let mut all: Vec<Piece> = self.bays.iter().map(|b| {
            let mut p = Piece::new(b.heft, b.bends);
            if b.gone { return p; }
            // What is joined to nothing any more hangs by nothing.
            p.adrift = b.bears.saturating_mul(9);
            for (d, (n, j)) in b.near.into_iter().zip(b.joins).enumerate() { if n == NONE { p.firm += j; } else if !self.bays[n as usize].gone { p.near[d] = (n, j); } }
            p
        }).collect();
        for p in &self.posts { if !self.bays[p.bay].gone { all[p.bay].firm += stiff(PILLAR * p.left); } }
        let most = rounds(&mut all, n, quiet);
        for (b, p) in self.bays.iter_mut().zip(&all) { b.bends = p.bends; }
        most
    }
    /// How much of what this one bears is asked of it.
    pub fn asked(&self, p: &Post) -> f32 { p.asked * self.bears(p) + p.worn * 0.2 }
    /// How many times what it was made to bear it is bearing.
    pub fn bears(&self, p: &Post) -> f32 { self.bays[p.bay].bends as f32 * PILLAR * p.left / p.built_for }
}

impl World {
    /// The frame of the room a thing or a tile is in, made if this is the first anybody asks. None where there is no room.
    pub(crate) fn frame_at(&mut self, tile: usize) -> Option<usize> {
        let room = self.floor.room_at[tile];
        if room < 0 { return None; }
        Some(self.building.frames.iter().position(|f| f.room == room).unwrap_or_else(|| {
            let b = &self.building;
            let f = Frame::of(&self.floor, &b.rests, &b.fallen, room);
            self.building.frames.push(f);
            self.building.frames.len() - 1
        }))
    }
    /// What the roof puts on one of the things it stands on, against what that was made for.
    pub(crate) fn frame_on(&mut self, thing: usize) -> Option<f32> {
        if !self.building.rests.iter().any(|r| r.load == Load::Roof && r.on == On::Thing(thing)) { return None; }
        let t = &self.floor.things[thing];
        let k = self.frame_at(self.floor.idx(t.x, t.y))?;
        let f = &self.building.frames[k];
        f.posts.iter().find(|p| p.thing == thing).map(|p| f.bears(p))
    }
    /// There is less of one of them than there was: `left` of its narrowest place, and that has `asked` of what it bears to do.
    pub(crate) fn frame_cut(&mut self, thing: usize, left: f32, asked: f32) {
        for f in &mut self.building.frames {
            let Some(k) = f.posts.iter().position(|p| p.thing == thing) else { continue };
            let bears = f.bears(&f.posts[k]).larger(0.01);
            let p = &mut f.posts[k];
            (p.left, p.asked) = (left.clamp(0.05, 1.), asked / bears);
            f.still = false;
        }
    }
    /// How many times what it was made for a thing has of the roof on it: 1 where nobody has touched anything, 0 if it holds none.
    pub fn roof_on(&self, thing: usize) -> f32 {
        if !self.building.rests.iter().any(|r| r.load == Load::Roof && r.on == On::Thing(thing)) { return 0.; }
        self.building.frames.iter().find_map(|f| f.posts.iter().find(|p| p.thing == thing).map(|p| f.bears(p))).unwrap_or(1.)
    }
    /// How much of what it bears is asked of each bay over the room a place is in, by tile. For whoever looks: it changes nothing.
    pub fn roof_shares(&self, x: f32, y: f32) -> Vec<(usize, f32)> {
        let room = self.floor.room_at[self.floor.idx(x, y)];
        if room < 0 { return vec![]; }
        let of = |f: &Frame| f.bays.iter().filter(|b| !b.gone).map(|b| (b.tile, b.share())).collect();
        self.building.frames.iter().find(|f| f.room == room).map_or_else(|| of(&Frame::of(&self.floor, &self.building.rests, &self.building.fallen, room)), of)
    }
    /// It is as good as new.
    pub(crate) fn frame_mended(&mut self, thing: usize) {
        for f in &mut self.building.frames { if let Some(p) = f.posts.iter_mut().find(|p| p.thing == thing) { (p.left, p.asked, p.worn) = (1., SAFE, 0.); f.still = false; } }
    }
    /// One of them is no more.
    pub(crate) fn frame_loses(&mut self, thing: usize) {
        for f in &mut self.building.frames { let n = f.posts.len(); f.posts.retain(|p| p.thing != thing); if f.posts.len() != n { f.still = false; } }
    }
    /// A tile of wall is not one any more: the bays beside it have lost what they were let into there.
    #[allow(dead_code)]
    pub(crate) fn frame_unwalled(&mut self, tile: usize) {
        let w = self.floor.w as usize;
        for (d, beside) in [(1, tile.wrapping_sub(1)), (0, tile + 1), (3, tile.wrapping_sub(w)), (2, tile + w)] {
            if self.floor.room_at.get(beside).is_none_or(|r| *r < 0) || !self.floor.tiles[beside].open() { continue; }
            // With all it had when it was built.
            let Some(k) = self.frame_at(beside) else { continue };
            let f = &mut self.building.frames[k];
            if let Some(b) = f.bays.iter_mut().find(|b| b.tile == beside && b.near[d] == NONE) { b.joins[d] = 0; f.still = false; }
        }
    }
    /// What the bays beside each tile of wall that is kept put on it, in `sum`'s units. Of a roof nobody has touched only that it
    /// is as it was built.
    pub(crate) fn frames_on_walls(&self) -> Vec<Option<i32>> {
        let w = self.floor.w as usize;
        let mut on: Vec<Option<i64>> = vec![None; self.floor.walls.of.len()];
        for b in self.building.frames.iter().flat_map(|f| &f.bays) {
            for (d, tile) in [(1, b.tile + 1), (0, b.tile.wrapping_sub(1)), (3, b.tile + w), (2, b.tile.wrapping_sub(w))] {
                if b.near[d] != NONE { continue; }
                if let Some(n) = self.floor.walls.kept(tile) { *on[n].get_or_insert(0) += b.bends as i64 * b.joins[d] as i64 / JOINT as i64; }
            }
        }
        on.into_iter().map(|on| on.map(|on| on.smaller(i32::MAX as i64) as i32)).collect()
    }
    /// So much of a kind lies on the roof over a tile, all in all and in `sum`'s units: whatever stands under it bears that too.
    /// Less than a hundredth more or less of what a bay weighs is not worth a word.
    pub fn roof_laden(&mut self, tile: usize, what: Lies, on: i32) {
        let Some(k) = self.frame_at(tile) else { return };
        let f = &mut self.building.frames[k];
        let Some(b) = f.bays.iter_mut().find(|b| b.tile == tile && !b.gone) else { return };
        if (b.laid[what as usize] - on).abs() <= BAY / 100 { return; }
        b.laid[what as usize] = on;
        (b.heft, f.still) = (BAY + b.laid.iter().sum::<i32>(), false);
        // Under twice its own weight no sound joist is asked too much, and nobody has to look.
        if b.heft > BAY * 2 || self.building.beams.iter().any(|q| q.room == self.floor.room_at[tile] as usize) { self.beams_laden(tile); }
    }
    /// Something pushes at the roof over a tile for a moment, up or down, with so much in `sum`'s units. It feels that as it feels a blow.
    pub fn roof_pushed(&mut self, tile: usize, by: i32) {
        let Some(k) = self.frame_at(tile) else { return };
        let Some(bears) = self.building.frames[k].bays.iter().find(|b| b.tile == tile && !b.gone).map(|b| b.bears) else { return };
        self.bay_shaken(tile, by.abs() as f32 / bears.max(1) as f32);
    }
    /// What the slabs over a tile lay on is gone, a joist or a rib: they come down, and warn first as any roof does.
    pub fn bay_unheld(&mut self, tile: usize) {
        let Some(k) = self.frame_at(tile) else { return };
        let f = &mut self.building.frames[k];
        if let Some(b) = f.bays.iter_mut().find(|b| b.tile == tile && !b.gone) { (b.bears, f.still) = (1, false); }
    }
    /// Something has struck the building there: the roof about it feels that for a moment.
    pub(crate) fn frame_shaken(&mut self, x: f32, y: f32, r: f32, by: f32) {
        let i = self.floor.idx(x, y);
        // Where nobody ever stood a roof on anything there is nothing that could give.
        if !self.building.rests.iter().any(|q| q.load == Load::Roof) { return; }
        let Some(k) = self.frame_at(i) else { return };
        let w = self.floor.w as usize;
        let f = &mut self.building.frames[k];
        for b in &mut f.bays {
            let (dx, dy) = ((b.tile % w) as f32 + 0.5 - x, (b.tile / w) as f32 + 0.5 - y);
            let d = (dx * dx + dy * dy).sqrt();
            if d < r { b.shaken = (b.shaken + by * (1. - d / r)).smaller(SHAKEN_MOST); }
        }
        f.still = false;
    }

    /// The one bay over a tile feels it, all of `by`.
    pub(crate) fn bay_shaken(&mut self, tile: usize, by: f32) {
        if !self.building.rests.iter().any(|q| q.load == Load::Roof) { return; }
        let Some(k) = self.frame_at(tile) else { return };
        let f = &mut self.building.frames[k];
        if let Some(b) = f.bays.iter_mut().find(|b| b.tile == tile && !b.gone) { b.shaken = (b.shaken + by).smaller(SHAKEN_MOST); f.still = false; }
    }

    /// The remaining laid cap determines how much the existing bay can carry.
    pub(crate) fn cap_weakened(&mut self, tile: usize, before: u32, after: u32) {
        if after >= before { return; }
        let Some(k) = self.frame_at(tile) else { return };
        let f = &mut self.building.frames[k];
        if let Some(b) = f.bays.iter_mut().find(|b| b.tile == tile && !b.gone) {
            b.bears = ((i64::from(b.bears) * i64::from(after)) / i64::from(before)).max(1) as i32;
            f.still = false;
        }
    }

    /// So much has been picked out of the bay over a tile: it bears less from now on. Says whether there is one that could give.
    pub(crate) fn bay_worn(&mut self, tile: usize, by: f32) -> bool {
        if !self.building.rests.iter().any(|q| q.load == Load::Roof) { return false; }
        let Some(k) = self.frame_at(tile) else { return false };
        let f = &mut self.building.frames[k];
        let Some(b) = f.bays.iter_mut().find(|b| b.tile == tile && !b.gone) else { return false };
        (b.bears, f.still) = ((b.bears as f32 / (1. + by)).larger(1.) as i32, false);
        true
    }

    /// A few rounds of it, where anything has changed.
    pub(crate) fn frame_step(&mut self) {
        if self.building.frames.iter().all(|f| f.still) { return; }
        let w = self.floor.w as usize;
        let mut frames = std::mem::take(&mut self.building.frames);
        let mut goes = vec![];
        for f in frames.iter_mut().filter(|f| !f.still) {
            let mut ends = None;
            let mut busy = f.rounds(ROUNDS, 0) > QUIET * 2;
            for k in 0..f.bays.len() {
                if f.bays[k].gone { continue; }
                let b = &mut f.bays[k];
                if b.shaken > 0. { b.shaken = (b.shaken - SHAKES_OUT * DT).larger(0.); busy = true; }
                let over = b.share() - 1.;
                if over <= 0. { b.over = 0.; continue; }
                busy = true;
                // While the weight is still finding its way there may be too much of it for a moment.
                b.over += DT;
                if b.over < FINDS || !self.sim.beat.is_multiple_of(LOOKS) { continue; }
                let b = *b;
                if self.building.falls.iter().any(|q| q.load == Load::Bay(b.tile)) { continue; }
                // It gives no warning unless it would come down: with the weight where that ends up, and what shook it gone by.
                let ends = ends.get_or_insert_with(|| { let mut g = f.clone(); g.rounds(SETTLES, QUIET); g });
                let over = |secs: f32| Bay { shaken: (b.shaken - SHAKES_OUT * secs).larger(0.), ..ends.bays[k] }.share() - 1.;
                let soon = over(ROOF_WARNS);
                if soon <= SURELY { continue; }
                // Far over it goes as soon as is fair; a little over it takes its time.
                let slow = (SLOW / soon).smaller(SLOWEST);
                let at = self.time + ROOF_WARNS + if over(ROOF_WARNS + slow) > SURELY { slow } else { 0. };
                let first = !self.building.falls.iter().any(|q| matches!(q.load, Load::Bay(_)));
                let (x, y) = ((b.tile % w) as f32 + 0.5, (b.tile / w) as f32 + 0.5);
                self.building.falls.push(Fall { thing: usize::MAX, x, y, at, load: Load::Bay(b.tile), loose: false });
                if first { let of = self.floor.faced(b.tile); self.events.push(Event { kind: Ev::Creak, x, y, n: ROOF_WARNS, cells: of as u64 + 1, ..Default::default() }); self.noise(x, y, crate::tuning::noise::HIT, true); if self.beside(x, y) { self.say("The roof shifts. Get out from under it."); } }
            }
            for k in 0..f.posts.len() {
                let over = f.asked(&f.posts[k]) - 1.;
                if over <= 0. { continue; }
                busy = true;
                f.posts[k].worn += over * WEARS * DT;
                if f.posts[k].worn >= 1. { goes.push(f.posts[k].thing); }
            }
            f.still = !busy;
        }
        frames.append(&mut self.building.frames);
        self.building.frames = frames;
        // It buckles, away from nobody in particular.
        for i in goes { if !self.floor.things[i].gone { self.undermined(i, None); self.give_way(i); } }
    }
    /// Whether that bay is still going to come down.
    pub(crate) fn bay_goes(&self, tile: usize) -> bool { self.building.frames.iter().any(|f| f.bays.iter().any(|b| b.tile == tile && b.share() > 1.)) }
    /// It has warned, and holds: the crack closes on itself with a sigh of dust, and can be seen from then on.
    pub(crate) fn bay_holds(&mut self, f: &Fall, tile: usize) {
        if !self.building.held.contains(&tile) { self.building.held.push(tile); }
        let top = self.floor.ceil[tile];
        self.rain(f.x, f.y, 0.5, top, HOLDS_CRUMBS);
        // Several that settle together are one sound.
        if self.time - self.building.eased < CRASH_EVERY { return; }
        self.building.eased = self.time;
        let of = self.floor.faced(tile);
        self.events.push(Event { kind: Ev::Holds, x: f.x, y: f.y, h: top, n: of as usize as f32, ..Default::default() });
    }
    /// The roof over a tile bears nothing any more and lies on nothing, whoever took it out: from below, or through the floor over it.
    pub(crate) fn bay_out(&mut self, tile: usize) {
        if self.building.fallen.contains(&tile) { return; }
        for b in self.building.frames.iter_mut().flat_map(|q| { q.still = false; &mut q.bays }).filter(|b| b.tile == tile) { b.gone = true; b.bends = 0; }
        self.beams_before(tile);
        self.building.fallen.push(tile);
        self.beams_bared(tile);
        self.floor.bares(tile);
    }
    /// It lets go: there is a hole where it was, and it is on its way.
    pub(crate) fn bay_looses(&mut self, tile: usize, nearby: crate::links::NearbyFloors<'_>) -> bool {
        let (slab, laid) = self.slab_falls(tile);
        self.bay_out(tile);
        self.ground_learnt(tile, nearby);
        self.floor.unroof(tile);
        self.sim.dirty = true;
        if let Some(k) = slab { self.roof_rides(tile, k); }
        // What hung from it comes too.
        for r in self.building.rests.clone() {
            if let Load::Hangs(i) = r.load && matches!(r.on, On::Thing(_)) && { let t = &self.floor.things[i]; !t.gone && self.floor.idx(t.x, t.y) == tile } && !self.building.falls.iter().any(|q| q.load == r.load) { self.support_gives(r); }
        }
        if laid { self.roof_opens(tile); }
        laid
    }
    pub(crate) fn bay_crash(&mut self, x: f32, y: f32, of: Option<Stuff>) {
        // One crash for all that come down together.
        if self.time - self.building.crashed > CRASH_EVERY {
            self.building.crashed = self.time;
            self.events.push(Event { kind: Ev::RoofFall, x, y, n: 1., cells: of.map_or(0, |s| s as u64 + 1), ..Default::default() });
            self.noise(x, y, ROOF_HEARD, true);
        }
    }
    /// The landing of a roof with no laid material, or of a bay released in an older save.
    pub(crate) fn bay_lands(&mut self, f: &Fall, tile: usize) {
        let (x, y) = (f.x, f.y);
        self.bay_crash(x, y, None);
        self.crushes(x, y, BAY_R, ROOF_HURTS, "a roof you brought down");
        // What lay on it comes after it.
        self.roof_opens(tile);
        // A deck takes the blow for what is under it, and is gone with it.
        if self.floor.deck_over(tile).is_some() { self.deck_breaks(tile); return; }
        for i in 0..self.floor.things.len() { let t = &self.floor.things[i]; if !t.gone && is_breakable(t.kind) && !is_hung(t.kind) && self.floor.idx(t.x, t.y) == tile { self.smash(i); } }
        self.traps_crushed(x, y, BAY_R);
        let push = self.shove(x, y, BAY_R);
        self.ground_blown(&push, false);
        self.rain(x, y, 0.6, self.floor.ground[tile] + 1.5, BAY_CRUMBS);
    }
}
/// How far up the hole goes over a tile.
fn hole(i: usize) -> f32 { HOLE.0 + (HOLE.1 - HOLE.0) * ((i as u32).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. }
impl Floor {
    /// A tile has lost its ceiling, and there is broken stone and the dark over it. Whoever has a picture of the floor is told.
    pub(crate) fn unroof(&mut self, i: usize) {
        self.tall = true;
        self.bares(i);
        self.walls.paving_forget(i, true);
        // Where it is known what lies over it, that is what one sees.
        if let Some(h) = self.beds_open(i) { self.ceil[i] = h; self.opened.push(i); return; }
        self.ceil[i] += hole(i);
        self.opened.push(i);
    }
    /// How high its roof was is kept: what is left beside it lies as it was built.
    fn bares(&mut self, i: usize) { if !self.bare.iter().any(|b| b.0 == i) { self.bare.push((i, self.ceil[i])); } }
    /// How high the roof was over a tile that has lost it.
    pub fn roof_was(&self, i: usize) -> f32 { self.bare.iter().find(|b| b.0 == i).map_or(self.ceil[i], |b| b.1) }
    /// The built cap has come away from this tile.
    pub(crate) fn roof_bare(&self, i: usize) -> bool { self.bare.iter().any(|b| b.0 == i) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grain_cuts_weaken_the_laid_dungeon_roof_above_them() {
        use crate::paving::TILE;

        let mut w = World::lab_on(Floor::generate(0, 1, Options::default()));
        let (x, y) = (66, 11);
        let tile = (y * w.floor.w + x) as usize;
        assert!(w.floor.room_at[tile] >= 0 && !w.floor.overhead(x, y).is_empty());
        let roof = w.floor.ceil[tile];
        let frame = w.frame_at(tile).expect("a room under its generated roof");
        let bears = |w: &World| w.building.frames[frame].bays.iter().find(|b| b.tile == tile).unwrap().bears;
        let intact = bears(&w);

        let mut splinters = w.splinter_room();
        let removed = w.cut_paving((x, y), true, |u, v, _| {
            if u == x * TILE + TILE / 2 || v == y * TILE + TILE / 2 { 3 } else { 0 }
        }, &mut splinters).into_iter().sum::<i32>();
        assert!(removed > TILE, "the cut removes a strip in both directions");
        assert!(bears(&w) < intact, "the frame reads the cross-section removed from its cap");
        assert_eq!(w.floor.ceil[tile], roof, "the damaged bay is still there until it settles");
        assert!(!w.building.frames[frame].still);
        let back = World::resume(&w.save_exact()).expect("the weakened roof saves");
        assert_eq!(bears(&back), bears(&w));
        assert_eq!(back.floor.roof_grains(x, y), w.floor.roof_grains(x, y));
    }

    #[test]
    fn a_thrown_bomb_weakens_a_generated_cap_and_the_roof_keeps_falling_after_reload() {
        use crate::Item;

        let mut w = World::lab_on(Floor::generate(0, 1, Options::default()));
        let tile = w.floor.idx(66.5, 11.5);
        let roof = w.floor.ceil[tile];
        let frame = w.frame_at(tile).expect("a laid dungeon roof");
        let bears = |w: &World| w.building.frames[frame].bays.iter().find(|b| b.tile == tile).unwrap().bears;
        let intact = bears(&w);

        w.mobs.clear();
        w.player.safe_until = f32::MAX;
        w.lab_stand(66.5, 12.);
        w.player.put_in(Item::Bomb);
        let slot = w.player.find(Item::Bomb).unwrap() as u8 + 1;
        w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -1.2, slot, toss: true, toss_force: 1, ..Input::default() });
        let bomb = w.floor.things.iter().find(|t| crate::tossing::thrown_bomb(t) && t.on && !t.gone).expect("a real armed bomb");
        assert!(w.goes(bomb.id) && w.player.find(Item::Bomb).is_none());
        w.lab_stand(66.5, 14.5);
        let mut burst = false;
        for _ in 0..200 {
            w.events.clear();
            w.step(&Input::default());
            if w.events.iter().any(|e| e.kind == Ev::Boom && w.floor.idx(e.x, e.y) == tile) { burst = true; break; }
        }
        assert!(burst, "the live fuse must go off under the chosen cap");
        assert!(!w.floor.walls.paving_cut(tile, true).is_empty());
        assert!(bears(&w) < intact);
        assert_eq!(w.floor.ceil[tile], roof);
        let mut back = World::resume(&w.save_exact()).expect("the blast-weakened frame saves");
        assert_eq!(bears(&back), bears(&w));

        let room = w.floor.room_at[tile];
        let outcome = |w: &mut World| {
            let mut heard = false;
            for _ in 0..480 {
                w.events.clear();
                w.step(&Input::default());
                heard |= w.events.iter().any(|e| e.kind == Ev::RoofFall);
            }
            assert!(heard, "the thrown bomb made part of the room collapse");
            w.audit().unwrap();
            w.building.fallen.iter().copied().filter(|&i| w.floor.room_at[i] == room).collect::<Vec<_>>()
        };
        let fallen = outcome(&mut w);
        assert!(!fallen.is_empty());
        assert_eq!(fallen, outcome(&mut back));
    }

    #[test]
    fn fallen_roofs_keep_their_own_grains_and_cuts() {
        use crate::paving::TILE;
        use gem_matter::{Figure, GRAIN, plan};

        let depth = 2;
        let tile_xy = |f: &Floor, i| (i as i32 % f.w, i as i32 / f.w);
        let dungeon = (0..8).find_map(|seed| {
            let f = Floor::generate(seed, depth, Options::default());
            let tile = (0..f.tiles.len()).find(|&i| {
                if f.tiles[i] != Tile::Floor || f.room_at[i] < 0 || f.lining_at(i).is_some() || f.ground[i].abs() < 0.1
                    || f.rooms[f.room_at[i] as usize].biome != Biome::Cistern { return false; }
                let (x, y) = tile_xy(&f, i);
                f.roof_grains(x, y).is_some_and(|g| g.iter().filter(|s| **s == Some(Stuff::Brick)).count() > 200)
            })?;
            Some((World::lab_on(f), tile))
        }).expect("generated brick roofing over a raised cistern floor");
        let land = World::above(crate::land::LAND, crate::Delver::ALL[0]);
        let ridge = (0..land.floor.tiles.len()).find(|&i| {
            let f = &land.floor;
            // The ward keeps the roof of the inn whole.
            f.tiles[i] == Tile::Floor && f.room_at[i] == crate::land::Spot::Yard as i16 && !f.courtyard_ward_tile(i)
                && f.over[i] - f.ceil[i] > gem_matter::ROOF_TILE_LAYERS as f32 * GRAIN
                && f.roof_grains(tile_xy(f, i).0, tile_xy(f, i).1).is_some_and(|g| !g.is_empty())
        }).expect("the thick generated courtyard ridge");
        let cap = |spot: crate::land::Spot| (0..land.floor.tiles.len())
            .find(|&i| land.floor.room_at[i] == spot as i16 && land.floor.cap_shaped(i))
            .expect("a generated roof with a physical profile");
        use crate::land::Spot;
        let (gate, store, arch) = (cap(Spot::Gate), cap(Spot::Store), cap(Spot::GardenGate));

        for (mut w, tile) in [dungeon, (land.clone(), ridge), (land.clone(), gate), (land.clone(), store), (land, arch)] {
            let (x, y) = tile_xy(&w.floor, tile);
            let top = w.floor.ceil[tile];
            let mut splinters = w.splinter_room();
            let cut = if w.floor.cap_shaped(tile) {
                w.cut_roof_top((x, y), |a, b, _, _| i32::from((0.25..0.75).contains(&(a - x as f32))
                    && (0.25..0.75).contains(&(b - y as f32))), 0.)
            } else {
                w.cut_paving((x, y), true, |u, v, _| {
                    let (a, b) = (u - x * TILE, v - y * TILE);
                    i32::from((6..18).contains(&a) && (6..18).contains(&b))
                }, &mut splinters).iter().any(|&n| n > 0)
            };
            assert!(cut, "the fixture has saved cuts in its roof");
            let laid = w.floor.roof_pieces(x, y);
            let high = laid.iter().map(|p| p.to[2]).fold(top, Alike::larger);
            let layers = ((high - top) / GRAIN).round() as usize;
            let slots = plan(Figure::RoofTile).slots.len();
            let depth = gem_matter::ROOF_TILE_LAYERS;
            let stacks = layers.div_ceil(depth);
            let expected: Vec<_> = (0..stacks).flat_map(|k| {
                let laid = &laid;
                plan(Figure::RoofTile).slots.iter().map(move |s| {
                    let at = s.at + gem_matter::V(x as f32 + 0.5, y as f32 + 0.5, top + (k * depth) as f32 * GRAIN);
                    laid.iter().find(|p| p.holds([at.0, at.1, at.2])).map(|p| p.of)
                })
            }).collect();
            let before = w.lost.len();
            w.bay_looses(tile, Default::default());
            let bodies: Vec<_> = w.lost[before..].iter().filter(|l| l.figure == Figure::RoofTile).collect();
            assert_eq!(bodies.len(), stacks);
            let back = World::resume(&w.save_exact()).expect("the falling roof grains can be saved");
            for (k, slab) in bodies.into_iter().enumerate() {
                let grew = slab.parts[0].at.2 + w.floor.ground_at(x as f32 + 0.5, y as f32 + 0.5);
                assert!((grew - top - (k * depth) as f32 * GRAIN).abs() < 1e-5);
                let actual = |b: &crate::lost::Lost| b.body.skin.iter().map(|s| s.held.then_some(s.stuff)).collect::<Vec<_>>();
                assert!(actual(slab) == expected[k * slots..(k + 1) * slots], "roof tile {tile}, stack {k} changed its material or cut");
                let kept = back.lost.iter().find(|l| l.id == slab.id).expect("the same body after reload");
                assert_eq!(actual(kept), actual(slab));
                assert_eq!(kept.parts, slab.parts);
            }
        }
    }
    const W: usize = 40;
    fn bridge(n: usize, stuff: Stuff, f: impl Fn(usize) -> f32) -> Vec<Board> { (0..n).map(|k| Board { tile: 5 * W + 5 + k, stuff, thick: 0.25, left: 1., heat: 0, frail: 0, rests: [k == 0, k == n - 1, false, false], lies: false, load: f(k) }).collect() }
    fn most(b: &[Board]) -> f32 { Frame::over(W, b).bays.iter().map(Bay::share).fold(0., Alike::larger) }
    /// What the Vagrant weighs as they come down, about: see `heft`.
    const BODY: f32 = 5700.;

    #[test]
    fn a_deck_bears_by_its_stuff_and_its_length() {
        for s in [Stuff::Wood, Stuff::Stone, Stuff::Iron, Stuff::Ice] {
            println!("{s:?}: {:?}", (1..=10).map(|n| (n, most(&bridge(n, s, |_| 0.)), most(&bridge(n, s, |k| if k == n / 2 { BODY } else { 0. })))).collect::<Vec<_>>());
        }
        // As a beam is bent by its own weight: by the square of its length.
        let (a, b) = (most(&bridge(9, Stuff::Wood, |_| 0.)), most(&bridge(4, Stuff::Wood, |_| 0.)));
        assert!((a / b - 4.).abs() < 0.4, "{a} {b}");
        for (s, n) in [(Stuff::Wood, 6), (Stuff::Stone, 3), (Stuff::Iron, 9)] { assert!(most(&bridge(n, s, |k| if k == n / 2 { BODY } else { 0. })) < 1., "{s:?} does not bear one body over {n}"); }
        assert!(most(&bridge(13, Stuff::Wood, |k| if k == 6 { BODY } else { 0. })) < 0.9, "one is not too many for a long one");
        assert!(most(&bridge(13, Stuff::Wood, |k| if (5..9).contains(&k) { BODY } else { 0. })) > 1., "four at once are");
        assert!(most(&bridge(6, Stuff::Ice, |k| if k == 3 { BODY } else { 0. })) > 1., "ice bears nobody that far");
    }
    #[test]
    fn a_deck_that_is_hot_or_cut_bears_less_and_one_end_is_not_two() {
        let whole = bridge(9, Stuff::Wood, |k| if k == 2 { BODY } else { 0. });
        let mut hot = whole.clone(); hot[2].heat = gem_matter::bank::ALIGHT;
        let mut cut = whole.clone(); cut[2].left = 0.3;
        let mut hangs = whole.clone(); hangs[8].rests = [false; 4];
        let (w, h, c, o) = (most(&whole), most(&hot), most(&cut), most(&hangs));
        println!("whole {w}, hot {h}, cut {c}, held at one end {o}");
        assert!(w < 0.9 && h > w * 2. && c > w * 2. && o > w * 2.);
    }
    #[test]
    fn who_steps_off_takes_the_weight_along() {
        let with = bridge(5, Stuff::Wood, |k| if k == 2 { BODY } else { 0. });
        let without = bridge(5, Stuff::Wood, |_| 0.);
        let mut f = Frame::over(W, &without);
        f.laden(&with);
        assert!(!f.still);
        f.rounds(60 * ROUNDS, 1);
        assert!((f.bays[2].share() - Frame::over(W, &with).bays[2].share()).abs() < 0.01);
        f.laden(&without);
        f.rounds(60 * ROUNDS, 1);
        assert!((f.bays[2].share() - Frame::over(W, &without).bays[2].share()).abs() < 0.01);
    }
}
