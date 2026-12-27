//! A pool cell keeps its volume. In chipped paving the water reaches a height that fills the grain columns below it.

use gem_matter::same::Alike;
use super::*;
use crate::paving::{YARD_CUT_DEPTH, TILE};
use gem_matter::GRAIN;

const WIDTH: i32 = TILE / CELLS;
const COLUMNS: usize = (WIDTH * WIDTH) as usize;
const SHARE: f32 = CELLS as f32 / COLUMNS as f32;

struct Bed { base: f32, columns: [i32; COLUMNS], counts: [u8; YARD_CUT_DEPTH as usize + 1] }

impl Bed {
    fn at(f: &Floor, p: &Pools, at: u32) -> Self {
        let (cx, cy) = (at as i32 % p.w, at as i32 / p.w);
        let (x, y) = p.spot(at);
        let i = p.tile_of(at);
        let mut bed = Self { base: f.ground_in(i, x.fract(), y.fract()), columns: [0; COLUMNS], counts: [0; YARD_CUT_DEPTH as usize + 1] };
        let (u, v) = (cx * WIDTH, cy * WIDTH);
        let cuts = f.walls.paving_cut(i, false);
        let start = cuts.partition_point(|g| g[0] < u);
        for &[a, b, d] in cuts[start..].iter().take_while(|g| g[0] < u + WIDTH) {
            if (v..v + WIDTH).contains(&b) { bed.columns[((b - v) * WIDTH + a - u) as usize] = d; }
        }
        for &d in &bed.columns { bed.counts[d as usize] += 1; }
        bed
    }

    fn chipped(&self) -> bool { self.counts[0] as usize != COLUMNS }

    fn below(&self, top: f32) -> f32 {
        self.counts.iter().enumerate().map(|(d, &n)| (top - self.base + d as f32 * GRAIN).larger(0.) * n as f32 * SHARE).sum()
    }

    fn surface(&self, mut amount: f32) -> f32 {
        let mut wet = 0.;
        for (d, &n) in self.counts.iter().enumerate().rev() {
            wet += n as f32 * SHARE;
            if wet == 0. { continue; }
            let bottom = self.base - d as f32 * GRAIN;
            if d == 0 || amount <= wet * GRAIN { return bottom + amount / wet; }
            amount -= wet * GRAIN;
        }
        self.base
    }

    /// The lowest gap between corresponding grain columns on the shared edge.
    fn sill(&self, other: &Self, side: usize) -> f32 {
        let edge = |d, k| match d { 0 => k * WIDTH + WIDTH - 1, 1 => (WIDTH - 1) * WIDTH + k, 2 => k * WIDTH, _ => k } as usize;
        (0..WIDTH).map(|k| {
            let a = self.base - self.columns[edge(side, k)] as f32 * GRAIN;
            let b = other.base - other.columns[edge((side + 2) % 4, k)] as f32 * GRAIN;
            a.larger(b)
        }).fold(f32::INFINITY, Alike::smaller)
    }
}

impl World {
    /// Which grains of an edited pool cell are wet, row by row from its northwest corner.
    pub fn pool_paving_mask(&self, c: &Cell) -> Option<u64> {
        if hard(c.stuff) || !self.floor.walls.has_paving_cuts() { return None; }
        let i = self.pools.tile_of(c.at);
        if self.floor.walls.paving_cut(i, false).is_empty() { return None; }
        let bed = Bed::at(&self.floor, &self.pools, c.at);
        if !bed.chipped() { return None; }
        let top = bed.surface(c.deep + c.under.map_or(0., |l| l.1));
        let (u, v) = ((c.at as i32 % self.pools.w) * WIDTH, (c.at as i32 / self.pools.w) * WIDTH);
        let level = self.floor.lies_level(i);
        let mut mask = 0;
        for (k, &d) in bed.columns.iter().enumerate() {
            let z = if level { bed.base - d as f32 * GRAIN } else {
                let x = (u as f32 + (k as i32 % WIDTH) as f32 + 0.5) * GRAIN;
                let y = (v as f32 + (k as i32 / WIDTH) as f32 + 0.5) * GRAIN;
                self.floor.ground_at(x, y)
            };
            if (top - z) * CELLS as f32 > REST { mask |= 1 << k; }
        }
        (mask != (1 << COLUMNS) - 1).then_some(mask)
    }

    /// A cut can open space beneath a still pool or at its edge.
    pub(crate) fn flow_wake_paving(&mut self, x: i32, y: i32) {
        if self.pools.runs == 0 { return; }
        for (dx, dy) in std::iter::once((0, 0)).chain(SIDES) {
            for at in self.pools.tile(x + dx, y + dy) {
                if self.pools.place(at).is_some_and(|i| i < self.pools.runs) { self.pools.wake(at); }
            }
        }
    }

    /// What a foot or a tool touches at this point, accounting for dry grains above a shallow pool.
    pub(crate) fn pool_touch(&self, x: f32, y: f32) -> Option<(Stuff, f32)> {
        let (s, deep) = self.pools.at(x, y)?;
        if hard(s) || !self.floor.walls.has_paving_cuts() { return Some((s, deep)); }
        let at = self.pools.cell(x, y);
        if self.floor.walls.paving_cut(self.pools.tile_of(at), false).is_empty() { return Some((s, deep)); }
        let bed = Bed::at(&self.floor, &self.pools, at);
        if !bed.chipped() { return Some((s, deep)); }
        let under = self.pools.place(at).and_then(|i| self.pools.cells[i].under).map_or(0., |l| l.1);
        let wet = (bed.surface(deep + under) - self.floor.ground_at(x, y)) * CELLS as f32;
        (wet > REST).then_some((s, wet))
    }

    /// On the scale of a wet cell, drain into cuts even when the tile itself lies level.
    pub(super) fn flow_paving(&mut self, at: u32) -> bool {
        let tile = self.pools.tile_of(at);
        if self.pools.run.shut[tile] || self.pools.run.still.contains(&tile) { return false; }
        let chipped = !self.floor.walls.paving_cut(tile, false).is_empty();
        let mut moved = false;
        let mut bed = None;
        for d in 0..4 {
            let Some(to) = self.pools.beside(at, d) else { continue };
            let there = self.pools.tile_of(to);
            if !chipped && self.floor.walls.paving_cut(there, false).is_empty() { continue; }
            if self.floor.tiles[there] != Tile::Floor || self.pools.run.shut[there] || self.pools.run.still.contains(&there) { continue; }
            let (x, y) = self.pools.spot(to);
            if self.stream_deep(x, y) > 0. || (!self.floor.made.is_empty() || !self.secrets.scenes.is_empty()) && self.kept(x, y) { continue; }
            let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]).filter(|c| c.under.is_none()) else { return moved };
            let other = self.pools.place(to).map(|i| self.pools.cells[i]);
            if other.is_some_and(|o| o.stuff != c.stuff || o.under.is_some()) { continue; }
            let a = bed.get_or_insert_with(|| Bed::at(&self.floor, &self.pools, at));
            let b = Bed::at(&self.floor, &self.pools, to);
            if !a.chipped() && !b.chipped() { continue; }
            let down = other.map_or(0., |o| o.deep);
            let sill = a.sill(&b, d);
            let mut hi = c.deep - a.below(sill).larger(film(c.stuff));
            if hi < REST || a.surface(c.deep) <= b.surface(down) { continue; }
            let mut lo = 0.;
            // Both sides must end at the same pressure, or the source must reach the lip first.
            for _ in 0..8 {
                let give = (lo + hi) / 2.;
                if a.surface(c.deep - give) > b.surface(down + give) { lo = give; } else { hi = give; }
            }
            let pace = (runs(c.stuff) * EVERY as f32 * crate::tuning::DT).smaller(1.);
            let give = lo * pace;
            if give < 1e-4 { continue; }
            let got = self.flow_enter(to, c.stuff, give);
            if got < REST { continue; }
            self.pools.draw(at, false, got);
            self.pools.run.swept.push((at, to));
            for side in 0..4 {
                if let Some(n) = self.pools.beside(at, side) && self.pools.place(n).is_some_and(|i| i < self.pools.runs) { self.pools.wake(n); }
            }
            moved = true;
        }
        moved
    }
}

#[test]
fn a_shallow_pool_cannot_cross_between_misaligned_cuts() {
    let bed = |col| {
        let mut b = Bed { base: 0., columns: [0; COLUMNS], counts: [0; YARD_CUT_DEPTH as usize + 1] };
        b.columns[col] = 1;
        b.counts[0] = COLUMNS as u8 - 1;
        b.counts[1] = 1;
        b
    };
    let source = bed(WIDTH as usize - 1);
    let shallow = source.below(0.) * 0.5;
    assert!(source.surface(shallow) < source.sill(&bed(WIDTH as usize), 0));
    assert!(source.surface(shallow) > source.sill(&bed(0), 0));
}

#[test]
fn a_pick_pocket_wakes_still_water_and_holds_a_shallow_pool() {
    let mut w = World::lab_on(Floor::generate(0, 1, Options::default()));
    w.pools = Pools::dry(&w.floor, w.pools.rev);
    let (x, y) = (41.5, 13.125);
    let at = w.pools.cell(x - 0.125, y);
    let to = w.pools.cell(x + 0.125, y);
    w.pools.lay(at, Stuff::Water, 0.16, 0.);
    for _ in 0..80 { w.flow_step(); }
    assert_eq!(w.pools.awake(), 0, "water rests before the blow");
    assert!(w.pools.place(to).is_none());
    assert!(w.paving_hewn(x, y, false, Stuff::Wood, 0.08, 0.));
    assert!(w.pools.awake() > 0);
    for _ in 0..120 { w.flow_step(); }
    let got = w.pools.place(to).map_or(0., |i| w.pools.cells[i].deep);
    assert!(got > 0.01, "the cut received {got}");
    assert!((w.pools.all_of(Stuff::Water) - 0.16).abs() < 1e-5);

    w.pools = Pools::dry(&w.floor, w.pools.rev);
    let bed = Bed::at(&w.floor, &w.pools, to);
    let cap = bed.below(bed.base);
    assert!(cap > 0.);
    let (gx, gy) = (to as i32 % w.pools.w * WIDTH, to as i32 / w.pools.w * WIDTH);
    let point = |depth| {
        let k = bed.columns.iter().position(|&d| d == depth).unwrap() as i32;
        ((gx as f32 + (k % WIDTH) as f32 + 0.5) * GRAIN, (gy as f32 + (k / WIDTH) as f32 + 0.5) * GRAIN)
    };
    let wet = point(1);
    let dry = point(0);
    w.pour(Stuff::Water, wet.0, wet.1, cap * 0.5);
    let kept = World::save_unpack(&w.save_pack()).0.expect("the pool in its chipped bed saves");
    for w in [&w, &kept] {
        assert_eq!(w.underfoot(wet.0, wet.1).wet, Some(Stuff::Water));
        assert_eq!(w.underfoot(dry.0, dry.1).wet, None);
        assert!((w.pools.all_of(Stuff::Water) - cap * 0.5).abs() < 1e-5);
    }
}
