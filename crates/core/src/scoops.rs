//! What a cut in open ground displaces. Soil and crumbs enter the same cells as a heap, where gravity can let them slide.

use crate::land::Soil;
use crate::map::{SOLID, Tile};
use crate::state::World;
use crate::tuning::{heaps::HIGH, wet::CELLS};
use gem_matter::bank::{crumbles, rests};
use gem_matter::breaks::Breaks;
use gem_matter::same::Alike;
use gem_matter::same::Same;
use gem_matter::Stuff;

impl World {
    /// What lies under cover, according to the soil and, where rock shows, its bed.
    pub(crate) fn soil_bed(&self, at: usize) -> Option<Stuff> {
        let f = &self.floor;
        if !f.is_land() || !f.slopes(at) { return None; }
        Some(match f.soil[at] {
            Soil::Rock => {
                let (x, y) = (at as i32 % f.w, at as i32 / f.w);
                f.rock_at(x as f32 + 0.5, y as f32 + 0.5, f.ground[at] - 0.05)
            }
            Soil::Shore => Stuff::Sand,
            _ => Stuff::Earth,
        })
    }

    /// Remove up to `by` tiles of ground, or the loose material already heaped on the tile.
    pub(crate) fn soil_bitten(&mut self, at: usize, by: f32, nearby: crate::links::NearbyFloors<'_>) -> Option<&'static str> {
        let f = &self.floor;
        let Some(bed) = self.soil_bed(at) else { return Some("This was laid to stay. The point skids off."); };
        if bed.bears().breaks == Breaks::Rings || f.deck_over(at).is_some() || f.flags[at] & SOLID != 0
            || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == at) {
            return Some("This was laid to stay. The point skids off.");
        }
        let Some(stuff) = crumbles(bed) else { return Some("The ground holds against the blow."); };
        let (x, y) = (at as i32 % f.w, at as i32 / f.w);
        let mut sides = f.beside(at).filter(|i| f.tiles[*i] == Tile::Floor && f.flags[*i] & SOLID == 0 && f.door_at[*i] < 0).collect::<Vec<_>>();
        sides.sort_by(|a, b| f.ground[*a].against(&f.ground[*b]).then(a.cmp(b)));
        let spare = sides.into_iter().flat_map(|i| self.pools.tile(i as i32 % f.w, i as i32 / f.w)).collect::<Vec<_>>();
        let heaps = self.pools.tile(x, y).filter_map(|c| self.pools.place(c)).map(|k| self.pools.cells[k])
            .filter(|c| rests(c.stuff).is_some()).collect::<Vec<_>>();
        if !heaps.is_empty() {
            let mut moved = 0.;
            for c in heaps {
                let n = self.spoil(&spare, c.stuff, by.smaller(c.deep), Some((c.at, c.deep)));
                if n <= 0. { continue; }
                self.pools.draw(c.at, false, n);
                moved += n;
            }
            if moved <= 0. { return Some("There is nowhere for the loose ground to go."); }
        } else {
            // The height map describes the volume of a tile. Lower it by just what found room outside the cut.
            let before = self.floor.bed(at);
            let sill = self.surface_sill(at, nearby);
            let cut = sill.map_or(by, |h| by.smaller((before - h).larger(0.)));
            if cut < gem_matter::GRAIN / 4. && sill.is_some_and(|h| before - h < gem_matter::GRAIN / 4.) && self.surface_opens(at) {
                return None;
            }
            let cells = (CELLS * CELLS) as f32;
            let much = self.spoil(&spare, stuff, cut * cells / HIGH, None);
            if much <= 0. { return Some("There is nowhere for the spoil to go."); }
            self.pools.run.came(stuff, much);
            self.floor.sink(at, much * HIGH / cells);
            self.surface_lowered((x, y), before, self.floor.bed(at));
            self.floor.tall = true;
            if let Some(t) = self.green.tufts.get_mut(at) { t.sort = crate::green::Sort::Bare; t.high = 0.; self.green.rev += 1; }
            self.sim.dirty = true;
            if sill.is_some_and(|h| self.floor.bed(at) - h < gem_matter::GRAIN / 4.) { self.surface_opens(at); }
        }
        self.mounds_lie();
        None
    }

    /// Puts material in adjoining dry cells, preserving the water it held when it moves from another heap.
    fn spoil(&mut self, cells: &[u32], stuff: Stuff, mut left: f32, from: Option<(u32, f32)>) -> f32 {
        let mut total = 0.;
        let most = left / (CELLS * CELLS) as f32;
        for &at in cells {
            if left <= 0. { break; }
            if self.pools.place(at).is_some_and(|i| self.pools.cells[i].stuff != stuff) { continue; }
            let ask = if from.is_none() { left.smaller(most) } else { left };
            let n = self.flow_enter(at, stuff, crate::sands::whole(ask));
            if n <= 0. { continue; }
            if let Some((cell, deep)) = from { self.sand_moves(cell, at, n / (deep - total)); }
            total += n;
            left -= n;
        }
        total
    }
}
