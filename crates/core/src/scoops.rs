//! What a cut in open ground displaces. Soil and crumbs enter the same cells as a heap, where gravity can let them slide.

use crate::land::Soil;
use crate::map::{SOLID, Tile};
use crate::state::World;
use crate::tuning::{heaps::{HIGH, UNITS}, lie, wet::CELLS};
use gem_matter::bank::{crumbles, rests};
use gem_matter::breaks::Breaks;
use gem_matter::same::Alike;
use gem_matter::same::Same;
use gem_matter::Stuff;

/// Exact binary elevations keep the final cut and its spoil on the same grid.
pub(crate) const BORE_STEPS: f32 = 1024.;

impl World {
    /// What lies under cover, according to the soil and, where rock shows, its bed.
    pub(crate) fn soil_bed(&self, at: usize) -> Option<Stuff> {
        let f = &self.floor;
        if f.walls.paving_gone(at) {
            let (x, y) = (at as i32 % f.w, at as i32 / f.w);
            return Some(f.rock_at(x as f32 + 0.5, y as f32 + 0.5, rock_step(f.bed(at)) + 0.5 / lie::CELLS as f32));
        }
        let soil = *f.soil.get(at)?;
        if f.yard_backing(at) {
            let (x, y) = (at as i32 % f.w, at as i32 / f.w);
            return Some(f.yard_material(x as f32 + 0.5, y as f32 + 0.5, rock_step(f.bed(at)) + 0.5 / lie::CELLS as f32));
        }
        if !f.slopes(at) || !f.is_land() && (self.depth != crate::tuning::FLOORS || soil != Soil::Rock) { return None; }
        Some(match soil {
            Soil::Rock => {
                let (x, y) = (at as i32 % f.w, at as i32 / f.w);
                f.rock_at(x as f32 + 0.5, y as f32 + 0.5, rock_step(f.bed(at)) + 0.5 / lie::CELLS as f32)
            }
            Soil::Shore => Stuff::Sand,
            _ => Stuff::Earth,
        })
    }

    /// Remove up to `by` tiles of ground, or the loose material already heaped on the tile.
    pub(crate) fn soil_bitten(&mut self, at: usize, by: f32, nearby: crate::links::NearbyFloors<'_>) -> Option<&'static str> {
        let spare = self.spoil_cells(at);
        let reason = self.soil_bitten_into(at, by, nearby, &spare);
        self.mounds_lie();
        reason
    }

    pub(crate) fn soil_exposed(&self, at: usize) -> Option<Stuff> {
        let f = &self.floor;
        let bed = self.soil_bed(at)?;
        (f.deck_over(at).is_none() && f.flags[at] & SOLID == 0
            && (f.is_land() || !self.built_to_stay(at))
            && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == at)).then_some(bed)
    }

    /// The caller sets where the displaced material can land and rebuilds the heaps after all cuts.
    pub(crate) fn soil_bitten_into(&mut self, at: usize, by: f32, nearby: crate::links::NearbyFloors<'_>, spare: &[u32]) -> Option<&'static str> {
        let Some(bed) = self.soil_exposed(at) else { return Some("This was laid to stay. The point skids off."); };
        match self.heap_bitten_into(at, by, Some(spare)) {
            Ok(true) => return None,
            Err(why) => return Some(why),
            Ok(false) => {}
        }
        let (x, y) = (at as i32 % self.floor.w, at as i32 / self.floor.w);
        // The height map describes the volume of a tile. Lower it by just what found room outside the cut.
        let before = self.floor.bed(at);
        let sill = self.surface_sill(at, nearby);
        let cut = sill.map_or(by, |h| by.smaller((before - h).larger(0.)));
        if cut < gem_matter::GRAIN / 4. && sill.is_some_and(|h| before - h < gem_matter::GRAIN / 4.) && self.surface_opens(at) {
            return None;
        }
        let dug = if self.floor.soil[at] == Soil::Rock || self.floor.yard_backing(at) {
            self.rock_spoil((x, y), before, before - cut, spare, true).map(|after| before - after)
        } else {
            self.cut_spoil(bed, cut, spare, true)
        };
        let dug = match dug { Ok(dug) if dug > 0. => dug, Ok(_) => return None, Err(why) => return Some(why) };
        self.floor.sink(at, dug);
        self.surface_lowered((x, y), before, self.floor.bed(at));
        self.floor.tall = true;
        if let Some(t) = self.green.tufts.get_mut(at) { t.sort = crate::green::Sort::Bare; t.high = 0.; self.green.rev += 1; }
        self.sim.dirty = true;
        if sill.is_some_and(|h| self.floor.bed(at) - h < gem_matter::GRAIN / 4.) { self.surface_opens(at); }
        None
    }

    /// Loose ground takes the cut before the floor underneath it. False means there was no heap.
    pub(crate) fn heap_bitten(&mut self, at: usize, by: f32) -> Result<bool, &'static str> {
        let moved = self.heap_bitten_into(at, by, None);
        if matches!(moved, Ok(true)) { self.mounds_lie(); }
        moved
    }

    fn heap_bitten_into(&mut self, at: usize, by: f32, spare: Option<&[u32]>) -> Result<bool, &'static str> {
        let f = &self.floor;
        if f.tiles[at] != Tile::Floor || f.flags[at] & SOLID != 0 { return Ok(false); }
        let (x, y) = (at as i32 % f.w, at as i32 / f.w);
        let heaps = self.pools.tile(x, y).filter_map(|c| self.pools.place(c)).map(|k| self.pools.cells[k])
            .filter(|c| rests(c.stuff).is_some()).collect::<Vec<_>>();
        if heaps.is_empty() { return Ok(false); }
        let sides;
        let spare = match spare {
            Some(spare) => spare,
            None => { sides = self.spoil_cells(at); &sides }
        };
        let mut moved = 0.;
        for c in heaps {
            let n = self.spoil(spare, c.stuff, by.smaller(c.deep), Some((c.at, c.deep)), false);
            if n <= 0. { continue; }
            self.pools.draw(c.at, false, n);
            moved += n;
        }
        if moved <= 0. { return Err("There is nowhere for the loose ground to go."); }
        Ok(true)
    }

    fn spoil_cells(&self, at: usize) -> Vec<u32> {
        let f = &self.floor;
        let mut sides = f.beside(at).filter(|i| f.tiles[*i] == Tile::Floor && f.flags[*i] & SOLID == 0 && f.door_at[*i] < 0).collect::<Vec<_>>();
        sides.sort_by(|a, b| f.ground[*a].against(&f.ground[*b]).then(a.cmp(b)));
        sides.into_iter().flat_map(|i| self.pools.tile(i as i32 % f.w, i as i32 / f.w)).collect()
    }

    /// What came out of this thickness, in tiles of cut. Full layers are quantized once,
    /// so the last fraction cannot strand the cut just above the next bed.
    fn cut_spoil(&mut self, bed: Stuff, cut: f32, spare: &[u32], spread: bool) -> Result<f32, &'static str> {
        if bed.bears().breaks == Breaks::Rings { return Err("The point rings on the bed below."); }
        let Some(stuff) = crumbles(bed) else { return Err("The ground holds against the blow."); };
        let cells = (CELLS * CELLS) as f32;
        let want = crate::sands::whole(cut * cells / HIGH);
        if want == 0. { return Ok(cut); }
        let much = self.spoil(spare, stuff, want, None, spread);
        if much <= 0. { return Err("There is nowhere for the spoil to go."); }
        self.pools.run.came(stuff, much);
        Ok(if much == want { cut } else { much * HIGH / cells })
    }

    /// A deep cut can cross beds. Loose matter from a lower bed can leave only after the bed above has come out.
    fn rock_spoil(&mut self, (x, y): (i32, i32), before: f32, target: f32, spare: &[u32], spread: bool) -> Result<f32, &'static str> {
        let mut top = before;
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let yard = self.floor.yard_backing(self.floor.idx(x, y));
        while top > target {
            let step = rock_step(top);
            let bottom = step.larger(target);
            let z = step + 0.5 / lie::CELLS as f32;
            let bed = if yard { self.floor.yard_material(x, y, z) } else { self.floor.rock_at(x, y, z) };
            let depth = top - bottom;
            match self.cut_spoil(bed, depth, spare, spread) {
                Ok(dug) if dug == depth => top = bottom,
                Ok(dug) => return Ok(top - dug),
                Err(why) if top == before => return Err(why),
                Err(_) => break,
            }
        }
        Ok(top)
    }

    /// Lower an exposed rock floor only by the volume that found space as spoil.
    pub(crate) fn bore_rock(&mut self, tile: usize, target: f32) -> Result<(), &'static str> {
        let before = self.floor.bed(tile);
        if target >= before { return Ok(()); }
        let at = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let spare = self.spoil_cells(tile);
        // A bore reaches several beds. Fill the nearest cells before using more
        // of the apron, so one thin bed cannot use every cell at once.
        let after = self.rock_spoil(at, before, target, &spare, false)?;
        if after < before {
            self.floor.sink(tile, before - after);
            self.floor.tall = true;
            self.sim.dirty = true;
            self.mounds_lie();
        }
        Ok(())
    }

    /// Puts material in adjoining dry cells, preserving the water it held when it moves from another heap.
    fn spoil(&mut self, cells: &[u32], stuff: Stuff, mut left: f32, from: Option<(u32, f32)>, spread: bool) -> f32 {
        let mut total = 0.;
        let most = (left * UNITS / (CELLS * CELLS) as f32).ceil() / UNITS;
        for &at in cells {
            if left <= 0. { break; }
            if self.pools.place(at).is_some_and(|i| self.pools.cells[i].stuff != stuff) { continue; }
            let ask = if spread { left.smaller(most) } else { left };
            let n = self.flow_enter(at, stuff, crate::sands::whole(ask));
            if n <= 0. { continue; }
            if let Some((cell, deep)) = from { self.sand_moves(cell, at, n / (deep - total)); }
            total += n;
            left -= n;
        }
        total
    }
}

/// Lower edge of the geological cell directly under this height, including at a cell boundary.
fn rock_step(top: f32) -> f32 { ((top * lie::CELLS as f32).ceil() - 1.) / lie::CELLS as f32 }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_through_two_beds_leaves_spoil_from_each() {
        let mut w = World::above(crate::land::LAND, crate::Delver::ALL[0]);
        w.set_breaks(false);
        let (at, start, upper, lower) = (0..w.floor.tiles.len()).find_map(|i| {
            let f = &w.floor;
            if !f.slopes(i) || f.soil[i] != Soil::Rock || f.flags[i] & SOLID != 0 || f.deck_over(i).is_some()
                || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i) { return None; }
            if f.beside(i).filter(|&j| f.tiles[j] == Tile::Floor && f.flags[j] & SOLID == 0 && f.door_at[j] < 0).count() < 3 { return None; }
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let top = f.bed(i);
            let of = |z| f.rock_at(x as f32 + 0.5, y as f32 + 0.5, z);
            let half = 0.5 / lie::CELLS as f32;
            let first = rock_step(top);
            (0..64).find_map(|k| {
                let edge = first - k as f32 / lie::CELLS as f32;
                let start = edge + half;
                if start > top { return None; }
                let (a, b) = (crumbles(of(start))?, crumbles(of(edge - half))?);
                (a != b).then_some((i, start, (a, half), (b, half)))
            })
        }).expect("generated rock with a bed boundary");
        // Start in an existing pit. The strata at its bottom still come from the original seed.
        w.floor.sink(at, w.floor.bed(at) - start);
        let cut = upper.1 + lower.1;
        let count = |w: &World, stuff| w.pools.cells.iter().map(|c| if c.stuff == stuff { c.deep } else { 0. }).sum::<f32>();
        let previous = [count(&w, upper.0), count(&w, lower.0)];
        let top = w.floor.bed(at);
        let mut bore = w.clone();
        bore.bore_rock(at, top - cut).expect("the bore can deposit both layers");
        assert_eq!(bore.floor.bed(at), top - cut);
        assert_eq!(w.soil_bitten(at, cut, Default::default()), None);
        let bottom = w.floor.bed(at);
        assert!((top - bottom - cut).abs() < 1e-5, "{top} down to {bottom}, asked {cut}");
        for ((stuff, depth), before) in [upper, lower].into_iter().zip(previous) {
            let made = count(&w, stuff) - before;
            let expected = depth * (CELLS * CELLS) as f32 / HIGH;
            assert!((made - expected).abs() < 1e-4, "{stuff:?}: {made} instead of {expected}");
            let bored = count(&bore, stuff) - before;
            assert!((bored - expected).abs() < 1e-4, "{stuff:?}: the bore deposited {bored} instead of {expected}");
        }
        let restored = World::resume(&w.save_exact()).expect("the cut and spoil are saved");
        assert_eq!(restored.floor.bed(at), bottom);
        for stuff in [upper.0, lower.0] { assert_eq!(count(&restored, stuff), count(&w, stuff)); }

        // A second pit has room for the first kind of spoil and nowhere for the second.
        let mut blocked = World::above(crate::land::LAND, crate::Delver::ALL[0]);
        blocked.set_breaks(false);
        blocked.floor.sink(at, blocked.floor.bed(at) - start);
        let sides: Vec<_> = blocked.floor.beside(at).filter(|&j| blocked.floor.tiles[j] == Tile::Floor && blocked.floor.flags[j] & SOLID == 0 && blocked.floor.door_at[j] < 0)
            .map(|j| (j as i32 % blocked.floor.w, j as i32 / blocked.floor.w)).collect();
        for &(x, y) in &sides {
            for cell in blocked.pools.tile(x, y).collect::<Vec<_>>() {
                assert!(blocked.flow_enter(cell, upper.0, 0.125) > 0.);
            }
        }
        let before = count(&blocked, lower.0);
        assert_eq!(blocked.soil_bitten(at, cut, Default::default()), None);
        assert_eq!(blocked.floor.bed(at), start - upper.1);
        assert_eq!(count(&blocked, lower.0), before);
        for (x, y) in sides { blocked.pools.drain(x, y, f32::MAX, |s| s == upper.0); }
        assert_eq!(blocked.soil_bitten(at, lower.1, Default::default()), None);
        assert_eq!(blocked.floor.bed(at), bottom);
    }
}
