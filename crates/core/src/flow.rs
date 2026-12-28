//! What runs, runs down. The heights are `Floor::ground`, the same the eye sees: what looks lower is lower. On level ground a
//! pool lies as it was poured; within a few tiles of a step down the floor falls towards it, and everything that can run does,
//! until it is at the bottom or has nowhere to go. Two that do not mix share a cell: the lighter lies on the other, and spreads
//! over it.
//!
//! Only cells with somewhere to go are looked at. The rest are asleep and cost nothing here: whoever puts something in a cell
//! wakes it, and so does the round that dries them (`wet_step`), for what was in its way may be gone.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Mind;
use crate::map::*;
use crate::reacts::A_HEAP;
use crate::state::*;
use crate::tuning::flow::*;
use crate::tuning::wet::{CELLS, REACHES, REST};
use crate::wet::{Cell, Pools, kin};
use gem_matter::{Meet, Stuff, bank::{carries, eats, rests, rides, runs}, meet};
use std::collections::VecDeque;

mod cuts;
mod paving;

/// Where what is gone went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why { Dried, /// Spent on a fire or by one, or gone up as steam.
    Used, /// Gone hard on meeting something.
    Set, /// Frozen or melted: it is something else now.
    Turned, /// Into standing water, which has no bottom.
    Sunk, /// Knocked out of the pool: it flies, and is poured again where it lands.
    Broken, /// There was no room for it anywhere near.
    Lost }

/// Which way the floor runs, and what is on its way. It is worked out from the floor and is never saved.
#[derive(Clone, Default)]
pub struct Run {
    /// What it was worked out from: walls that are down, doors that are shut, tiles where things lie still.
    key: Option<(usize, usize, usize)>,
    /// For every tile, which of `SIDES` is down; `LIES` where nothing runs.
    to: Vec<u8>, pub(crate) shut: Vec<bool>,
    /// Tiles where what lies there was laid to stay.
    pub(crate) still: Vec<usize>,
    awake: VecDeque<u32>, /// Those of them that heap, in a line of their own: a great slide keeps no water waiting.
    slides: VecDeque<u32>, up: Vec<bool>, pub(crate) beat: u32, turn: u32,
    /// Cells that gave something away this turn, and to which.
    swept: Vec<(u32, u32)>, seen: Vec<u32>, stamp: u32,
    /// How much of every stuff there has been, and what became of it.
    came: Vec<f64>, went: Vec<[f64; 7]>,
    cuts: cuts::Cuts,
}
// `seen` and `stamp` are of one pouring; `swept` of one turn; and who is `up` is who is `awake`, says `lie_again`.
crate::pack::pack!(Run { key, to, shut, still, awake, slides, beat, turn, came, went } anew { up: vec![], swept: vec![], seen: vec![], stamp: 0, cuts: cuts::Cuts::default() });
const LIES: u8 = 4;
use crate::building::SIDES;

impl Run {
    /// What a save leaves out. None when it says that something runs into a wall, or lies nowhere.
    pub(crate) fn again(&mut self, cells: usize, f: &Floor) -> Option<()> {
        let n = f.tiles.len();
        let all = |l: usize, n: usize| l == 0 || l == n;
        if !all(self.to.len(), n) || self.to.len() != self.shut.len() || self.key.is_some() && self.to.is_empty() || !all(self.came.len(), Stuff::ALL.len()) || !all(self.went.len(), Stuff::ALL.len()) { return None; }
        if self.to.iter().enumerate().any(|(i, d)| *d > LIES || *d < LIES && !f.tiles[i].open()) || self.still.iter().any(|i| *i >= n) { return None; }
        if !self.awake.is_empty() || !self.slides.is_empty() { self.up = vec![false; cells]; }
        for at in self.awake.iter().chain(&self.slides) { let up = self.up.get_mut(*at as usize).filter(|u| !**u)?; *up = true; }
        Some(())
    }
    pub(crate) fn came(&mut self, s: Stuff, much: f32) { if self.came.is_empty() { self.came = vec![0.; Stuff::ALL.len()]; } self.came[s as usize] += much as f64; }
    pub(crate) fn went(&mut self, s: Stuff, much: f32, why: Why) { if self.went.is_empty() { self.went = vec![[0.; 7]; Stuff::ALL.len()]; } self.went[s as usize][why as usize] += much as f64; }
}
/// Set hard it cannot run and nothing runs under it or over it.
fn hard(s: Stuff) -> bool { runs(s) == 0. }
fn film(s: Stuff) -> f32 { s.row().flow.map_or(0., |f| f.stands * FILM) }

impl Cell {
    /// The layer that `is` says yes to and that nothing keeps the air from: what it is, how deep, and whether it is the lower.
    pub(crate) fn bare(&self, is: &impl Fn(Stuff) -> bool) -> Option<(Stuff, f32, bool)> {
        if is(self.stuff) { return Some((self.stuff, self.deep, false)); }
        self.under.filter(|u| is(u.0) && matches!(meet(self.stuff, u.0), Some((Meet::Foul, _)))).map(|u| (u.0, u.1, true))
    }
    pub(crate) fn carries(&self) -> bool { carries(self.stuff) || self.under.is_some_and(|u| carries(u.0)) }
}

impl Pools {
    /// Everything of a stuff there is, whatever lies on it.
    pub fn all_of(&self, s: Stuff) -> f32 { self.all(s) as f32 }
    fn all(&self, s: Stuff) -> f64 { self.cells.iter().map(|c| if c.stuff == s { c.deep as f64 } else { 0. } + if s == Stuff::Water { c.wet as f64 } else { 0. } + c.under.map_or(0., |u| if u.0 == s { u.1 as f64 } else { 0. })).sum::<f64>() + self.buried(s) }
    /// How much more of it there is than the books say. Of what heaps this is nothing, to the last unit.
    pub fn over(&self, s: Stuff) -> f64 { self.all(s) - self.run.came.get(s as usize).unwrap_or(&0.) + self.run.went.get(s as usize).map_or(0., |w| w.iter().sum()) }
    /// What the books say there should be of it.
    pub fn owed(&self, s: Stuff) -> f32 { (self.run.came.get(s as usize).unwrap_or(&0.) - self.run.went.get(s as usize).map_or(0., |w| w.iter().sum())) as f32 }
    pub fn gone(&self, s: Stuff, why: Why) -> f32 { self.run.went.get(s as usize).map_or(0., |w| w[why as usize]) as f32 }
    /// How many cells are on their way somewhere.
    pub fn awake(&self) -> usize { self.run.awake.len() + self.run.slides.len() }
    /// It may have somewhere to go.
    pub(crate) fn wake(&mut self, at: u32) {
        let (n, r) = ((self.w * self.h) as usize, &mut self.run);
        if r.up.len() != n { r.up = vec![false; n]; }
        if r.up[at as usize] { return; }
        r.up[at as usize] = true;
        if self.of_heap(at) { self.run.slides.push_back(at); } else { self.run.awake.push_back(at); }
    }
    pub(crate) fn tile_of(&self, at: u32) -> usize { (at as i32 / self.w / CELLS * (self.w / CELLS) + at as i32 % self.w / CELLS) as usize }
    pub(crate) fn beside(&self, at: u32, d: usize) -> Option<u32> {
        let (x, y) = (at as i32 % self.w + SIDES[d].0, at as i32 / self.w + SIDES[d].1);
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as u32)
    }
    /// So much less of the upper or the lower layer.
    pub(crate) fn draw(&mut self, at: u32, below: bool, much: f32) {
        let i = self.place(at).expect("somebody has just seen it");
        let c = &mut self.cells[i];
        if below { let u = c.under.as_mut().expect("just seen"); u.1 -= much; if u.1 < 1e-4 { let rest = u.1; let s = u.0; c.under = None; self.rev += 1; self.run.went(s, rest, Why::Dried); } }
        else { c.deep -= much; if c.deep <= if rests(c.stuff).is_some() { 0. } else { 1e-4 } { let (s, rest) = (c.stuff, c.deep); self.take(i); self.run.went(s, rest, Why::Dried); } else { self.spills(i); } }
    }
}

/// Which way every tile runs: down the step beside it, or to the nearest such within `RUNS` tiles on the level. What drinks at
/// the foot of a wall is as low as a step: `drinks` are the tiles before it.
fn falls(f: &Floor, shut: &[bool], still: &[usize], drinks: &[usize]) -> Vec<u8> {
    let n = f.tiles.len();
    let mut to = vec![LIES; n];
    let next = |i: usize, d: usize| (i as i32 + SIDES[d].0 + SIDES[d].1 * f.w) as usize;
    let open = |i: usize| f.tiles[i].open() && !shut[i];
    let mut q: Vec<(usize, u8)> = vec![];
    for i in (0..n).filter(|&i| open(i) && f.tiles[i] != Tile::Water) {
        let down = (0..4).filter(|&d| open(next(i, d)) && f.ground[next(i, d)] < f.ground[i] - 0.01).min_by(|a, b| f.ground[next(i, *a)].against(&f.ground[next(i, *b)]));
        if let Some(d) = down { to[i] = d as u8; q.push((i, 1)); } else if drinks.contains(&i) { q.push((i, 1)); }
    }
    let mut k = 0;
    while k < q.len() {
        let (i, far) = q[k];
        k += 1;
        if far >= RUNS { continue; }
        for d in 0..4 {
            let j = next(i, d);
            if to[j] == LIES && !drinks.contains(&j) && open(j) && f.tiles[j] != Tile::Water && (f.ground[j] - f.ground[i]).abs() < 0.01 { to[j] = (d as u8 + 2) % 4; q.push((j, far + 1)); }
        }
    }
    for &i in still { to[i] = LIES; }
    to
}

/// Doorways that keep in what runs: a wall nobody has broken and a vault nobody has opened are walls.
pub(crate) fn shuts(d: &Door) -> bool { d.kind != DoorKind::Door && d.open == 0. }
fn closed(f: &Floor) -> Vec<bool> {
    let mut on = vec![false; f.tiles.len()];
    for (x, y) in f.doors.iter().filter(|d| shuts(d)).flat_map(|d| d.tiles()) { on[(y * f.w + x) as usize] = true; }
    on
}
/// For every tile, whether what is spilt there stays there, with nothing lower near by for it to run to.
pub(crate) fn lies(f: &Floor) -> Vec<bool> { falls(f, &closed(f), &[], &[]).into_iter().map(|to| to == LIES).collect() }

impl World {
    /// Works out which way things run, if anything has changed that has to do with it.
    pub(crate) fn flow_look(&mut self) {
        let key = (self.floor.opened.len(), self.floor.doors.iter().filter(|d| shuts(d)).count(), self.pools.run.still.len());
        if self.pools.run.key == Some(key) { return; }
        let f = &self.floor;
        let mut closed = closed(f);
        if f.has_courtyard_ward() {
            let ((west, north), (east, south)) = crate::courtyard_ward::WARD_BOUNDS;
            for y in north..south { for x in west..east { closed[(y * f.w + x) as usize] = true; } }
        }
        let drinks: Vec<usize> = self.secrets.hollows.iter().filter(|h| h.drinks()).map(|h| f.idx((h.seam.0 + h.out.0) as f32, (h.seam.1 + h.out.1) as f32)).collect();
        let r = &mut self.pools.run;
        (r.to, r.shut, r.key) = (falls(f, &closed, &r.still, &drinks), closed, Some(key));
        // Whatever lay against what is gone.
        for k in 0..self.pools.cells.len() { let at = self.pools.cells[k].at; self.pools.wake(at); }
    }
    /// Something has begun or ceased to drink, so the floor runs another way.
    pub(crate) fn flow_turns(&mut self) { self.pools.run.key = None; }
    /// What lies there now stays there, whichever way the floor runs.
    pub(crate) fn flow_stills(&mut self) {
        let mut on: Vec<usize> = self.pools.cells.iter().map(|c| self.pools.tile_of(c.at)).collect();
        on.sort_unstable();
        on.dedup();
        self.pools.run.still = on;
    }
    /// The floor of a room is let run again.
    pub(crate) fn flow_frees(&mut self, room: usize) { let f = &self.floor; self.pools.run.still.retain(|i| f.room_at[*i] != room as i16); }

    /// Fills what is nearest and goes on from there, over no ground higher than `top`. Says what it found no room for.
    pub(crate) fn flow_lay(&mut self, stuff: Stuff, x: f32, y: f32, much: f32, top: f32) -> f32 { self.flow_lays(stuff, x, y, much, top, crate::tuning::heaps::TALL) }
    /// The same, and what heaps is nowhere higher than `most` by it.
    pub(crate) fn flow_lays(&mut self, stuff: Stuff, x: f32, y: f32, much: f32, top: f32, most: f32) -> f32 {
        let (w, h) = (self.pools.w, self.pools.h);
        let Some(flow) = stuff.row().flow else { return much };
        if w == 0 || !self.floor.tile(x, y).open() || self.floor.tile(x, y) == Tile::Water { return much; }
        if !hard(stuff) && self.stream_deep(x, y) > 0. { return self.stream_drinks(stuff, x, y, much); }
        self.flow_look();
        let from = self.pools.cell(x, y);
        if self.pools.run.shut[self.pools.tile_of(from)] { return much; }
        let far = |c: u32| { let (dx, dy) = ((c as i32 % w - from as i32 % w) as f32, (c as i32 / w - from as i32 / w) as f32); dx.hypotenuse(dy) + 1.6 * crate::wet::whim(c) };
        let mut seen = std::mem::take(&mut self.pools.run.seen);
        if seen.len() != (w * h) as usize { seen = vec![0; (w * h) as usize]; }
        self.pools.run.stamp += 1;
        let stamp = self.pools.run.stamp;
        seen[from as usize] = stamp;
        let (mut left, mut edge, mut been) = (much, vec![(0f32, from)], 1);
        // What heaps is counted to the last unit.
        let least = if rests(stuff).is_some() { 0. } else { REST };
        // Nearest first, so it spreads round; walls turn it, doors do not.
        while left > least && been < REACHES {
            let Some(k) = (0..edge.len()).min_by(|a, b| edge[*a].0.against(&edge[*b].0)) else { break };
            let (_, at) = edge.swap_remove(k);
            // What heaps comes a full cell deep to each, and slides from there.
            left -= self.flow_enter(at, stuff, if rests(stuff).is_some() { left.smaller(flow.stands).smaller(most - self.pools.heaped_in(at)).larger(0.) } else { left });
            for d in 0..4 {
                let Some(n) = self.pools.beside(at, d) else { continue };
                let t = self.pools.tile_of(n);
                if seen[n as usize] != stamp && self.floor.tiles[t].open() && self.floor.tiles[t] != Tile::Water && !self.pools.run.shut[t] && self.floor.ground[t] <= top { seen[n as usize] = stamp; been += 1; edge.push((far(n), n)); }
            }
        }
        self.pools.run.seen = seen;
        // So little is what the sums leave over: all of it has found room.
        if left > least { left } else { 0. }
    }

    /// As much of `s` as there is room for goes into a cell, on or under what lies there or against it, as the bank says. Says
    /// how much that was.
    pub(crate) fn flow_enter(&mut self, at: u32, s: Stuff, much: f32) -> f32 {
        let Some(flow) = s.row().flow else { return 0. };
        let stands = if rests(s).is_some() { self.heap_room(at) } else { flow.stands };
        let whole = stands.smaller(much);
        let Some(i) = self.pools.place(at) else {
            // Dry spoil is quantized and can start a cell with a single unit.
            if whole <= 0. || (rests(s).is_none() && whole < 1e-4) || !self.pools.put(at, s, whole) { return 0. }
            // What lies beside it may want to spread over it.
            for d in 0..4 { if let Some(n) = self.pools.beside(at, d) && let Some(j) = self.pools.place(n) && rides(self.pools.cells[j].stuff, s) { self.pools.wake(n); } }
            return whole;
        };
        let c = self.pools.cells[i];
        let sets = |o: Stuff| match meet(s, o) { Some((Meet::Set(into), _)) => Some(into), _ => None };
        if let Some(into) = sets(c.stuff) { return self.flow_sets(at, s, (c.stuff, c.deep), false, into, much); }
        if let Some(u) = c.under && let Some(into) = sets(u.0).filter(|_| !hard(c.stuff)) { return self.flow_sets(at, s, u, true, into, much); }
        // Each is spent on the other: what undoes the other, and what eats it. Of a heap only whole units go.
        let spends = |o: Stuff| matches!(meet(s, o), Some((Meet::Cure | Meet::Eat, _)));
        if let Some((o, deep, below)) = c.bare(&spends) {
            let whole = crate::sands::whole;
            // Each pays for the other like for like, but whatever eats a heap pays what it pays for the grains of one anywhere.
            let (n, gone) = if eats(s, o) && rests(o).is_some() { let gone = whole((much / A_HEAP).smaller(deep)); ((gone * A_HEAP).smaller(much), gone) }
                else if eats(o, s) && rests(s).is_some() { let n = whole((deep / A_HEAP).smaller(much)); (n, (n * A_HEAP).smaller(deep)) }
                else { let n = deep.smaller(much); let n = if rests(s).is_some() || rests(o).is_some() { whole(n) } else { n }; (n, n) };
            if n <= 0. { return 0.; }
            let (x, y) = self.pools.spot(at);
            let leaves = |of: Stuff, much: f32| of.kin().eaten.map(|(into, share)| (into, whole(much * share)));
            // What is left of a heap lies under the rest of it.
            if !below && eats(s, o) && rests(o).is_some() && let Some((into, much)) = leaves(o, gone) { self.pools.sifts(at, into, much); }
            self.pools.draw(at, below, gone);
            self.came(s, o, x, y);
            self.pools.run.went(s, n, Why::Used);
            self.pools.run.went(o, gone, Why::Used);
            // And what is left of one that fell in lies where it fell, as far as there is room.
            if eats(o, s) && rests(s).is_some() && let Some((into, much)) = leaves(s, n) { let got = self.flow_enter(at, into, much); self.pools.run.came(into, got); }
            return n;
        }
        if c.stuff == s { let n = (stands - c.on - c.deep).smaller(much).larger(0.); if n > 0. { self.pools.cells[i].deep += n; self.pools.wake(at); } return n; }
        // What heaps lies on whatever else is heaped there.
        if rests(s).is_some() && rests(c.stuff).is_some() { let n = (stands - c.on - c.deep).smaller(much).larger(0.); if n > 0. { self.pools.covers(i, s, n); } return n; }
        if hard(c.stuff) || hard(s) { return 0.; }
        match c.under {
            Some((u, deep)) if u == s => { let n = (flow.stands - deep).smaller(much).larger(0.); if n > 0. { self.pools.cells[i].under = Some((u, deep + n)); self.pools.wake(at); } return n; }
            Some(_) => return 0.,
            None => {}
        }
        if whole < 1e-4 { return 0.; }
        // The lighter on top; and what is hardly there is in nobody's way.
        let (over, under) = if rides(s, c.stuff) { ((s, whole), (c.stuff, c.deep)) } else if rides(c.stuff, s) { ((c.stuff, c.deep), (s, whole)) } else if c.deep < 0.1 && !kin(s, c.stuff) { ((s, whole), (c.stuff, c.deep)) } else { let (x, y) = self.pools.spot(at); self.lies_beside(s, c.stuff, x, y); return 0. };
        if meet(over.0, under.0).is_some() { let (x, y) = self.pools.spot(at); self.came(over.0, under.0, x, y); }
        self.pools.put(at, over.0, over.1);
        self.pools.cells[i].under = Some(under);
        whole
    }
    /// Something hot and something wet: as much of the one is spent as of the other, and the hot one is a crust where it was. It
    /// lies over what is left of either, and will bear a foot. Where no crust can lie, neither is spent: it would take a second layer
    /// away from the other to make room for it, or there is too little of them to make one.
    fn flow_sets(&mut self, at: u32, s: Stuff, o: (Stuff, f32), below: bool, into: Stuff, much: f32) -> f32 {
        let n = much.smaller(o.1);
        // As `draw` leaves it: less than this of a layer is none.
        let stays = o.1 - n >= 1e-4;
        let two = self.pools.place(at).is_some_and(|i| self.pools.cells[i].under.is_some());
        if n < CRUSTS || two && stays { return 0.; }
        let (x, y) = self.pools.spot(at);
        self.pools.draw(at, below, n);
        self.set_hard(at, into);
        self.gas_steam(x, y, n);
        self.came(s, o.0, x, y);
        self.pools.run.went(s, n, Why::Set);
        self.pools.run.went(o.0, n, Why::Set);
        // Whichever of them it was that was hot. If nothing is left here, the crust has the place of what was.
        let left = self.pools.place(at).map(|i| self.pools.cells[i]);
        if self.pools.put(at, CRUST, n) { self.pools.run.came(CRUST, n); }
        if let Some(c) = left && let Some(i) = self.pools.place(at) { self.pools.cells[i].under = Some((c.stuff, c.deep)); }
        n
    }

    pub(crate) fn flow_step(&mut self) {
        let r = &mut self.pools.run;
        r.beat = r.beat.wrapping_add(1);
        self.mounds_step();
        let r = &mut self.pools.run;
        if !r.beat.is_multiple_of(EVERY) || r.awake.is_empty() && r.slides.is_empty() { return; }
        r.turn = r.turn.wrapping_add(1);
        r.swept.clear();
        self.flow_look();
        let mut full = false;
        // Those over the cap wait their turn, and keep it.
        for _ in 0..self.pools.run.awake.len().smaller(AWAKE) {
            let Some(at) = self.pools.run.awake.pop_front() else { break };
            self.pools.run.up[at as usize] = false;
            if self.flow_one(at, &mut full) { self.pools.wake(at); }
        }
        for _ in 0..self.pools.run.slides.len().smaller(crate::tuning::heaps::AWAKE) {
            let Some(at) = self.pools.run.slides.pop_front() else { break };
            self.pools.run.up[at as usize] = false;
            if self.flow_one(at, &mut full) { self.pools.wake(at); }
        }
        if !self.pools.run.swept.is_empty() { self.flow_carries(); }
    }
    /// One cell gives what it can. Says whether it has more to give.
    fn flow_one(&mut self, at: u32, full: &mut bool) -> bool {
        let Some(i) = self.pools.place(at) else { return false };
        let c = self.pools.cells[i];
        let repose = rests(c.stuff);
        if hard(c.stuff) && repose.is_none() { return false; }
        let (x, y) = self.pools.spot(at);
        let kept = (!self.floor.made.is_empty() || !self.secrets.scenes.is_empty()) && self.kept(x, y);
        if let Some(steep) = repose {
            // What fell in can slide as far as the collapse reaches, even where nobody has been.
            if kept && !self.floor.collapse_reaches(self.pools.tile_of(at)) { return false; }
            let slid = self.heap_slides(at, steep);
            return (!kept && self.sand_seeps(at)) || slid;
        }
        if kept { return false; }
        let mut more = self.flow_cuts(at, c);
        if self.floor.walls.has_paving_cuts() { more |= self.flow_paving(at); }
        // It spreads over what it lies on, and over that of its neighbours, until it is thin.
        for d in 0..4 {
            let Some(j) = self.pools.beside(at, d).and_then(|n| self.pools.place(n)) else { continue };
            let Some(deep) = self.pools.place(at).map(|i| self.pools.cells[i]).filter(|o| o.stuff == c.stuff).map(|o| o.deep) else { return false };
            let o = self.pools.cells[j];
            let gives = if o.stuff == c.stuff && o.under.is_some() && deep - o.deep > SLICK { (deep - o.deep) / 3. } else if o.under.is_none() && rides(c.stuff, o.stuff) && deep > SLICK * 2. { deep / 3. } else { continue };
            let got = self.flow_enter(o.at, c.stuff, gives);
            if got > 0. { self.pools.draw(at, false, got); more = true; }
        }
        let t = self.pools.tile_of(at);
        let to = self.pools.run.to[t];
        if to == LIES { return more; }
        // Thick stuff takes its time over it.
        let every = (60. / EVERY as f32 / runs(c.under.map_or(c.stuff, |u| u.0))).larger(1.) as u32;
        let c = match self.pools.place(at) { Some(i) => self.pools.cells[i], None => return false };
        let has = |l: (Stuff, f32)| l.1 - film(l.0) > 0.004;
        if !has((c.stuff, c.deep)) && !c.under.is_some_and(has) { return more; }
        if !(self.pools.run.turn + at).is_multiple_of(every) { return true; }
        // What is under goes first, and carries the other.
        let mut moved = false;
        for (below, l) in [(true, c.under), (false, Some((c.stuff, c.deep)))] {
            let Some((s, deep)) = l.filter(|l| has(*l) && !hard(l.0)) else { continue };
            let below = below && self.pools.place(at).is_some_and(|i| self.pools.cells[i].under.is_some_and(|u| u.0 == s));
            let gives = deep - film(s);
            let mut gave = 0.;
            for (k, d) in [to as usize, (to as usize + 1) % 4, (to as usize + 3) % 4].into_iter().enumerate() {
                // To the side only when the way down is full, and then only to make it level.
                if gives - gave < 0.004 || k > 0 && gave > gives * 0.5 { break; }
                let Some(n) = self.pools.beside(at, d) else { continue };
                let u = self.pools.tile_of(n);
                if !self.floor.tiles[u].open() || self.pools.run.shut[u] || self.floor.ground[u] > self.floor.ground[t] + 0.01 { continue; }
                let mut give = gives - gave;
                let (nx, ny) = self.pools.spot(n);
                if self.stream_deep(nx, ny) > 0. && self.pools.place(n).is_none_or(|j| !hard(self.pools.cells[j].stuff)) {
                    let got = give - self.stream_drinks(s, nx, ny, give);
                    if got > 0. { self.pools.draw(at, below, got); gave += got; }
                    if self.pools.place(at).is_none() { return false; }
                    continue;
                }
                if self.floor.tiles[u] == Tile::Water {
                    let got = self.flow_sinks(at, s, give);
                    if got > 0. { self.pools.draw(at, below, got); gave += got; }
                    if self.pools.place(at).is_none_or(|i| hard(self.pools.cells[i].stuff)) { return false; }
                    continue;
                }
                if k > 0 { let there = self.pools.place(n).map(|j| self.pools.cells[j]).map_or(0., |o| if o.stuff == s { o.deep } else { o.under.filter(|u| u.0 == s).map_or(0., |u| u.1) }); give = give.smaller((deep - gave - there) / 2.); if give < SLICK { continue; } }
                let mut got = self.flow_enter(n, s, give);
                // At the bottom it finds its level.
                if k == 0 && got < give && self.pools.run.to[u] == LIES && !*full { let (nx, ny) = self.pools.spot(n); let left = self.flow_lay(s, nx, ny, give - got, self.floor.ground[u] + 0.01); *full |= left > 0.; got = give - left; }
                if got <= 0. { continue; }
                // Laying may have come round to where it started from.
                if self.pools.place(at).is_none() { return false; }
                self.pools.draw(at, below, got);
                gave += got;
                self.pools.run.swept.push((at, n));
                // Whoever is behind has room now.
                for d in 0..4 { if let Some(b) = self.pools.beside(at, d) && self.pools.place(b).is_some() && self.pools.run.to[self.pools.tile_of(b)] != LIES { self.pools.wake(b); } }
            }
            moved |= gave > 0.;
        }
        more || moved
    }
    /// It comes to standing water. What is water, or mixes with it, is gone in it; what is hot goes hard on the bank; the rest
    /// stays out of it.
    fn flow_sinks(&mut self, at: u32, s: Stuff, much: f32) -> f32 {
        if s == Stuff::Water || gem_matter::laws::mixes_with_water(s) { self.pools.run.went(s, much, Why::Sunk); return much; }
        let Some((Meet::Set(into), true)) = meet(s, Stuff::Water) else { return 0. };
        let i = self.pools.place(at).expect("it is on its way");
        let c = self.pools.cells[i];
        if c.stuff != s || c.under.is_some() { return 0.; }
        self.pools.run.went(s, c.deep, Why::Set);
        self.pools.run.came(CRUST, c.deep);
        self.pools.put(at, CRUST, c.deep);
        self.set_hard(at, into);
        let (x, y) = self.pools.spot(at);
        self.gas_steam(x, y, c.deep);
        self.came(s, Stuff::Water, x, y);
        0.
    }
    /// What lies loose in it and is light goes along.
    fn flow_carries(&mut self) {
        let mut swept = std::mem::take(&mut self.pools.run.swept);
        swept.sort_unstable();
        let light = |s: Stuff| s.row().ball < 2. && s.row().flow.is_none();
        for k in 0..self.grains.len() {
            let g = &self.grains[k];
            if g.mind != Mind::Lie || g.iron || !light(g.stuff) { continue; }
            let (x, y) = (g.x, g.y);
            let at = self.pools.cell(x, y);
            let j = swept.partition_point(|s| s.0 < at);
            let Some((_, to)) = swept.get(j).filter(|s| s.0 == at).copied() else { continue };
            let (a, b) = (self.pools.spot(at), self.pools.spot(to));
            let (nx, ny) = (x + b.0 - a.0, y + b.1 - a.1);
            if self.shut(nx, ny, 0.) { continue; }
            self.lift(k);
            (self.grains[k].x, self.grains[k].y) = (nx, ny);
            self.settle(k);
        }
        swept.clear();
        self.pools.run.swept = swept;
    }
}

#[test]
fn native_sand_fallout_slides_while_the_room_stays_kept() {
    use crate::beds::Ground;
    use crate::made::{Made, Making};

    let mut w = World::lab_beneath(133, Ground::Sand);
    let (x, y) = (w.player.x, w.player.y - 3.);
    let tile = w.floor.idx(x, y);
    let room = w.floor.room_at[tile] as usize;
    w.floor.rooms[room].visited = false;
    w.floor.made.push(Making { what: Made::Cistern, room, lies: vec![], smith: None });
    w.sim.nobody = true;
    assert!(w.kept(x, y) && !w.floor.collapse_reaches(tile));

    w.cave_roof_bitten(tile, 0.75);
    assert!(w.floor.beds.open(x.floor() as i32, y.floor() as i32));
    assert!(w.floor.collapse_reaches(tile) && w.kept(x, y));
    let steep = rests(Stuff::Sand).unwrap();
    let at = (0..180).find_map(|_| {
        w.beds_step();
        if w.floor.beds.given(Ground::Sand) == 0 { return None; }
        w.flow_look();
        let mut bare = w.clone();
        w.pools.tile(x.floor() as i32, y.floor() as i32).find(|&at| {
            w.pools.stuff_in(at) == Some(Stuff::Sand) && bare.heap_slides(at, steep)
        })
    }).expect("a native sand bed has left a steep heap below it");
    let (sx, sy) = w.pools.spot(at);
    let old = w.pools.at(sx, sy).unwrap().1;
    let sand = w.pools.all_of(Stuff::Sand);
    assert!(w.building.fallen.is_empty() && w.kept(sx, sy), "no laid bay or visit released the room");
    assert!(w.flow_one(at, &mut false), "sand must slide after its own roof was cut");
    assert!(w.pools.at(sx, sy).map_or(0., |c| c.1) < old);
    assert_eq!(w.pools.all_of(Stuff::Sand), sand);

    let water = w.pools.tile(x.floor() as i32, y.floor() as i32)
        .find(|&at| w.pools.place(at).is_none())
        .or_else(|| w.floor.beside(tile).filter(|&i| w.floor.room_at[i] == room as i16 && w.floor.tiles[i] == Tile::Floor)
            .flat_map(|i| w.pools.tile(i as i32 % w.floor.w, i as i32 / w.floor.w))
            .find(|&at| w.pools.place(at).is_none()))
        .expect("a dry cell for the still-protected water");
    let (wx, wy) = w.pools.spot(water);
    assert!(w.floor.collapse_reaches(w.pools.tile_of(water)) && w.kept(wx, wy));
    w.pools.lay(water, Stuff::Water, 0.25, 14.);
    assert!(!w.flow_one(water, &mut false));
    assert_eq!(w.pools.at(wx, wy), Some((Stuff::Water, 0.25)));

    let untouched = (0..w.floor.tiles.len()).find(|&i| w.floor.room_at[i] == room as i16 && w.floor.tiles[i] == Tile::Floor
        && w.floor.flags[i] & SOLID == 0 && !w.floor.collapse_reaches(i)
        && w.pools.tile(i as i32 % w.floor.w, i as i32 / w.floor.w).any(|at| w.pools.place(at).is_none()))
        .expect("an untouched tile in the same room");
    let at = w.pools.tile(untouched as i32 % w.floor.w, untouched as i32 / w.floor.w)
        .find(|&at| w.pools.place(at).is_none()).unwrap();
    let (ux, uy) = w.pools.spot(at);
    w.pools.lay(at, Stuff::Sand, 0.75, 14.);
    assert!(w.kept(ux, uy) && !w.flow_one(at, &mut false));
    assert_eq!(w.pools.at(ux, uy), Some((Stuff::Sand, 0.75)));
    assert!(!w.floor.rooms[room].visited);
}
