//! Several stuffs heaped in one cell. What fell last lies on top, and that is the one a `Cell` is about: what it is, how much, how
//! wet. What lies beneath is kept here, lowest first, and does nothing until it comes to light again: it slides nowhere, dries
//! not, and keeps the water that was in it. `Cell::on` is how much that is in all, so whoever wants to know only how high a
//! cell is need not ask here.
//!
//! Nothing is mixed and nothing rounded, so of each stuff there is as much as came, to the last unit.

use crate::flow::Why;
use crate::map::Tile;
use crate::state::*;
use crate::sands::whole;
use crate::tuning::heaps::{HIGH, LAYERS};
use crate::wet::{Cell, Pools};
use gem_matter::Stuff;
use gem_matter::bank::{rests, stands_up};

/// What lies beneath something else: as much of it, and as much water in it, as there was when it was covered.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Layer { pub stuff: Stuff, pub deep: f32, pub wet: f32 }
crate::pack::pack!(Layer { stuff, deep, wet });

/// How high what is heaped in a cell stands over its ground, in tiles.
pub fn high(c: &Cell) -> f32 { if stands_up(c.stuff) { (c.on + c.deep) * HIGH } else { 0. } }

impl Pools {
    /// What lies beneath the top of a cell, lowest first.
    pub fn beneath(&self, at: u32) -> &[Layer] { self.piles.get(&at).map_or(&[], |p| p) }
    /// So much of a stuff comes to lie on what is heaped there already, which is another. Whoever calls has seen that there is room.
    pub(crate) fn covers(&mut self, i: usize, stuff: Stuff, deep: f32) {
        let c = self.cells[i];
        let pile = self.piles.entry(c.at).or_default();
        self.cells[i].on += deep;
        // Where many have fallen by turns, it goes to the last of its own that is there: the sums are kept, and the order nearly.
        if pile.len() >= LAYERS && let Some(l) = pile.iter_mut().rev().find(|l| l.stuff == stuff) { l.deep += deep; return; }
        pile.push(Layer { stuff: c.stuff, deep: c.deep, wet: c.wet });
        self.cells[i] = Cell { stuff, deep, warm: stuff.row().warmth.comes, wet: 0., on: c.on + c.deep, ..c };
        self.rev += 1;
        self.wake(c.at);
    }
    /// So much of a stuff trickles down through what is heaped there and comes to lie beneath that, on what is there already.
    pub(crate) fn sifts(&mut self, at: u32, stuff: Stuff, deep: f32) {
        let Some(i) = self.place(at).filter(|_| deep > 0.) else { return };
        let pile = self.piles.entry(at).or_default();
        match pile.last_mut().filter(|l| l.stuff == stuff) { Some(l) => l.deep += deep, None => pile.push(Layer { stuff, deep, wet: 0. }) }
        self.cells[i].on += deep;
        self.run.came(stuff, deep);
        self.rev += 1;
        self.wake(at);
    }
    /// What was on top is gone, and the next comes to light. None: that was all.
    pub(crate) fn uncovers(&mut self, i: usize) -> bool {
        let c = self.cells[i];
        let Some(pile) = self.piles.get_mut(&c.at) else { return false };
        let l = pile.pop().expect("no pile is empty");
        if pile.is_empty() { self.piles.remove(&c.at); }
        self.cells[i] = Cell { stuff: l.stuff, deep: l.deep, warm: l.stuff.row().warmth.comes, wet: l.wet, on: c.on - l.deep, ..c };
        true
    }
    /// All of a stuff that lies beneath something, and all the water in that.
    pub(crate) fn buried(&self, s: Stuff) -> f64 { self.piles.values().flatten().map(|l| if l.stuff == s { l.deep as f64 } else { 0. } + if s == Stuff::Water { l.wet as f64 } else { 0. }).sum() }
    /// Whether what lies beneath belongs to something, and is as much as the cell over it says.
    pub(crate) fn piles_audit(&self) -> Result<(), String> {
        for (at, p) in &self.piles {
            let Some(c) = self.place(*at).map(|i| &self.cells[i]) else { return Err(format!("something lies beneath nothing at {at}")) };
            if p.is_empty() || !stands_up(c.stuff) || c.on != p.iter().map(|l| l.deep).sum::<f32>() { return Err(format!("beneath {c:?} lies {p:?}")); }
            if let Some(l) = p.iter().find(|l| rests(l.stuff).is_none() && !stands_up(l.stuff) || !(l.deep > 0.) || !(l.wet >= 0.)) { return Err(format!("beneath {c:?} lies {l:?}")); }
        }
        match self.cells.iter().find(|c| c.on != 0. && !self.piles.contains_key(&c.at)) { Some(c) => Err(format!("{c:?} lies on nothing")), None => Ok(()) }
    }
}

impl World {
    /// So much of what heaps comes down on a cell, with so much water in it, and lies there as high as there is room for. Says how
    /// much found any; the rest is still in the hands of whoever asks. It is in the books from here on.
    pub(crate) fn heap_comes(&mut self, at: u32, stuff: Stuff, much: f32, wet: f32) -> f32 {
        let offered = whole(much);
        // Falling soil enters standing water by the same sink accounting as soil that slides in.
        if self.floor.tiles[self.pools.tile_of(at)] == Tile::Water {
            let wet = if offered > 0. { wet * offered / much } else { 0. };
            for (s, n) in [(stuff, offered), (Stuff::Water, wet)] {
                if n > 0. { self.pools.run.came(s, n); self.pools.run.went(s, n, Why::Sunk); }
            }
            return offered;
        }
        let got = self.flow_enter(at, stuff, offered);
        if got <= 0. { return 0.; }
        self.pools.run.came(stuff, got);
        let water = if wet > 0. { self.sand_drinks(at, wet * got / much) } else { 0. };
        self.pools.run.came(Stuff::Water, water);
        got
    }
}
