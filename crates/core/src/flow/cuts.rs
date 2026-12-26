//! How a pool reaches a cut in a wall while there is still no way for feet.

use gem_matter::GRAIN;
use gem_matter::same::Alike;
use crate::masonry::Port;
use super::*;

const MOUTHS: usize = 4 * CELLS as usize;
const WIDTH: i32 = crate::paving::TILE / CELLS;

#[derive(Clone, Default)]
pub(super) struct Cuts {
    rev: u32,
    ways: std::collections::BTreeMap<(usize, i32), ([Port; MOUTHS], [[u16; MOUTHS]; MOUTHS])>,
}

impl World {
    /// Whatever slept against a changed face may have somewhere to go.
    pub(crate) fn flow_wake_wall(&mut self, x: i32, y: i32) {
        if self.pools.runs == 0 { return; }
        for (dx, dy) in SIDES {
            for at in self.pools.tile(x + dx, y + dy) {
                if self.pools.place(at).is_some() { self.pools.wake(at); }
            }
        }
    }

    /// What is submerged on both sides and has an open path through the wall.
    fn water_ways(&mut self, i: usize, high: i32, mouth: usize, bottom: i32) -> [(u32, u16); MOUTHS] {
        let mut to = [(0, 0); MOUTHS];
        let f = &self.floor;
        let Some(w) = f.walls.kept(i).map(|k| &f.walls.of[k]).filter(|w| f.walls.bitten(w)) else { return to };
        if f.tiles[i] != Tile::Wall || f.door_at[i] >= 0 { return to; }
        let (x, y) = (w.x, w.y);
        let low = (w.lo / GRAIN).ceil() as i32;
        let high = high.smaller((w.hi / GRAIN).floor() as i32);
        let mut ports = std::array::from_fn(|k| {
            let side = k / CELLS as usize;
            let along = (k as i32 % CELLS) * WIDTH;
            Port { side, span: (along, along + WIDTH), band: (0, 0) }
        });
        for (k, p) in ports.iter_mut().enumerate() {
            let (dx, dy) = SIDES[p.side];
            let (tx, ty) = (x + dx, y + dy);
            if !(0..f.w).contains(&tx) || !(0..f.h).contains(&ty) { continue; }
            let j = (ty * f.w + tx) as usize;
            if !f.tiles[j].open() || self.pools.run.shut[j] { continue; }
            let lane = k as i32 % CELLS;
            let (cx, cy) = match p.side { 0 => (0, lane), 1 => (lane, 0), 2 => (CELLS - 1, lane), _ => (lane, CELLS - 1) };
            let at = ((ty * CELLS + cy) * self.pools.w + tx * CELLS + cx) as u32;
            let (px, py) = self.pools.spot(at);
            let base = (f.ground_at(px, py) / GRAIN).ceil() as i32;
            let top = (f.ceil[j] / GRAIN).floor() as i32;
            let base = if k == mouth { base.larger(bottom) } else { base };
            p.band = (low.larger(base), high.smaller(top));
            to[k].0 = at;
        }
        let cuts = &mut self.pools.run.cuts;
        if cuts.rev != f.walls.rev || cuts.ways.len() >= AWAKE {
            cuts.ways.clear();
            cuts.rev = f.walls.rev;
        }
        let entry = cuts.ways.entry((i, high)).or_insert_with(|| (ports, f.walls.passages(w, ports)));
        if entry.0 != ports { *entry = (ports, f.walls.passages(w, ports)); }
        for (k, (out, area)) in to.iter_mut().zip(entry.1[mouth]).enumerate() {
            if k / CELLS as usize != mouth / CELLS as usize { out.1 = area; }
        }
        to
    }

    /// Give a little of each running layer to a lower surface on the other side of a cut.
    pub(super) fn flow_cuts(&mut self, at: u32, c: Cell) -> bool {
        if self.floor.walls.of.is_empty() { return false; }
        let walls: [Option<usize>; 4] = std::array::from_fn(|d| {
            let tile = self.pools.tile_of(self.pools.beside(at, d)?);
            (self.floor.tiles[tile] == Tile::Wall && self.floor.walls.kept(tile).is_some()).then_some(tile)
        });
        if walls.iter().all(Option::is_none) { return false; }
        let (x, y) = self.pools.spot(at);
        let ground = self.floor.ground_at(x, y);
        let mut moved = false;
        for (below, layer) in [(true, c.under), (false, Some((c.stuff, c.deep)))] {
            let Some((s, _)) = layer.filter(|(s, _)| !hard(*s)) else { continue };
            let pace = (runs(s) * EVERY as f32 * crate::tuning::DT).smaller(1.);
            for (d, tile) in walls.into_iter().enumerate() {
                let Some(tile) = tile else { continue };
                let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]) else { return moved };
                let (deep, base) = if below {
                    let Some((_, deep)) = c.under.filter(|(of, _)| *of == s) else { continue };
                    (deep, ground)
                } else {
                    if c.stuff != s { continue; }
                    (c.deep, ground + c.under.map_or(0., |u| u.1 / CELLS as f32))
                };
                if deep <= film(s) { continue; }
                let z = base + deep / CELLS as f32;
                let top = (z / GRAIN).floor() as i32;
                let lane = (if d % 2 == 0 { at as i32 / self.pools.w } else { at as i32 % self.pools.w }) % CELLS;
                let mouth = ((d + 2) % 4) * CELLS as usize + lane as usize;
                let ways = self.water_ways(tile, top, mouth, (base / GRAIN).ceil() as i32);
                // Recheck connectivity when the surface has fallen by a grain.
                let avail = (deep - film(s)).smaller((z - (top - 1) as f32 * GRAIN) * CELLS as f32);
                let mut gave = 0.;
                for (to, open) in ways.into_iter().filter(|&(_, open)| open > 0) {
                    let (nx, ny) = self.pools.spot(to);
                    if (!self.floor.made.is_empty() || !self.secrets.scenes.is_empty()) && self.kept(nx, ny) { continue; }
                    let there = self.pools.place(to).map_or(0., |i| { let c = self.pools.cells[i]; c.deep + c.under.map_or(0., |u| u.1) });
                    let head = (z - self.floor.ground_at(nx, ny)) * CELLS as f32 - there - gave;
                    let share = (open as f32 / (WIDTH * WIDTH) as f32).smaller(1.);
                    let give = ((head * 0.5).smaller((avail - gave).larger(0.)) * pace * share).larger(0.);
                    if give < REST { continue; }
                    let got = if self.floor.tile(nx, ny) == Tile::Water {
                        let got = self.flow_sinks(at, s, give);
                        if self.pools.place(at).is_none_or(|i| hard(self.pools.cells[i].stuff)) { return moved; }
                        got
                    }
                        else if self.stream_deep(nx, ny) > 0. { give - self.stream_drinks(s, nx, ny, give) }
                        else { self.flow_enter(to, s, give) };
                    if got <= 0. { continue; }
                    self.pools.draw(at, below, got);
                    gave += got;
                    moved = true;
                }
            }
        }
        moved
    }
}
