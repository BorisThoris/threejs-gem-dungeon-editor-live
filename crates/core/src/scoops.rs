//! What a cut in open ground displaces. Soil and crumbs enter the same cells as a heap, where gravity can let them slide.

use crate::land::{BORE_GRID, Soil};
use crate::map::{SOLID, Tile};
use crate::state::World;
use crate::tuning::{heaps::{HEAPS_MAX, HIGH, UNITS}, lie, wet::CELLS};
use gem_matter::bank::{crumbles, rests};
use gem_matter::breaks::Breaks;
use gem_matter::same::Alike;
use gem_matter::same::Same;
use gem_matter::Stuff;

/// Exact binary elevations keep the final cut and its spoil on the same grid.
pub(crate) const BORE_STEPS: f32 = 1024.;
pub(crate) const BORE_AREA: f32 = (lie::CELLS * lie::CELLS) as f32 / (BORE_GRID * BORE_GRID) as f32;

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

    /// A blow on exposed courtyard backing can dig beside a heap in the same tile.
    pub(crate) fn yard_bed_hewn(&mut self, at: usize, by: f32, sill: Option<f32>, opens: bool) -> Option<&'static str> {
        let spare = self.spoil_cells(at);
        let reason = self.soil_cut_into(at, by, &spare, |_| (sill, opens));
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
        // The loose surface can be taken away even when the paving underneath still holds.
        match self.heap_bitten_into(at, by, Some(spare)) {
            Ok(true) => return None,
            Err(why) => return Some(why),
            Ok(false) => {}
        }
        self.soil_cut_into(at, by, spare, |w| (w.surface_sill(at, nearby), true))
    }

    fn soil_cut_into(&mut self, at: usize, by: f32, spare: &[u32],
        surface: impl FnOnce(&mut Self) -> (Option<f32>, bool)) -> Option<&'static str> {
        let Some(bed) = self.soil_exposed(at) else { return Some("This was laid to stay. The point skids off."); };
        let (x, y) = (at as i32 % self.floor.w, at as i32 / self.floor.w);
        // The height map describes the volume of a tile. Lower it by just what found room outside the cut.
        let before = self.floor.bed(at);
        let plot = self.plot_grade_limit(at);
        let (sill, opens) = surface(self);
        let cut = [sill, plot].into_iter().flatten().fold(by, |by, h| by.smaller((before - h).larger(0.)));
        if plot.is_some() && cut <= 0. { return Some("This is as deep as the meadow plot goes."); }
        if opens && plot.is_none() && cut < gem_matter::GRAIN / 4. && sill.is_some_and(|h| before - h < gem_matter::GRAIN / 4.) && self.surface_opens(at) {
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
        if opens && plot.is_none() && sill.is_some_and(|h| self.floor.bed(at) - h < gem_matter::GRAIN / 4.) { self.surface_opens(at); }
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
        let spread = f.yard_backing(at);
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
            let n = self.spoil(spare, c.stuff, by.smaller(c.deep), Some((c.at, c.deep)), spread);
            if n <= 0. { continue; }
            self.pools.draw(c.at, false, n);
            moved += n;
        }
        if moved <= 0. { return Err("There is nowhere for the loose ground to go."); }
        Ok(true)
    }

    fn spoil_cells(&self, at: usize) -> Vec<u32> {
        let f = &self.floor;
        let open = |&i: &usize| f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 && !f.courtyard_ward_tile(i);
        let yard = f.yard_backing(at);
        let mut sides = f.beside(at).filter(open).collect::<Vec<_>>();
        if yard {
            // From a deep yard cut, put loosened material beyond the lip where it has room to settle.
            let outside: Vec<_> = sides.iter().flat_map(|&side| f.beside(side)).filter(open)
                .filter(|&i| i != at && !sides.contains(&i)).collect();
            sides.extend(outside);
        }
        sides.sort_unstable();
        sides.dedup();
        let mut sides: Vec<_> = sides.into_iter().map(|i| {
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let high = if yard {
                self.pools.tile(x, y).filter_map(|at| self.pools.place(at))
                    .map(|k| crate::piles::high(&self.pools.cells[k])).fold(0., Alike::larger)
            } else { 0. };
            (yard && f.beside(at).any(|s| s == i), f.ground[i] + high, i)
        }).collect();
        sides.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.against(&b.1)).then(a.2.cmp(&b.2)));
        sides.into_iter().flat_map(|(_, _, i)| self.pools.tile(i as i32 % f.w, i as i32 / f.w)).collect()
    }

    /// What came out of this thickness, in tiles of cut. Full layers are quantized once,
    /// so the last fraction cannot strand the cut just above the next bed.
    fn cut_spoil(&mut self, bed: Stuff, cut: f32, spare: &[u32], spread: bool) -> Result<f32, &'static str> {
        let stuff = spoil_of(bed)?;
        let cells = (CELLS * CELLS) as f32;
        let want = crate::sands::whole(cut * cells / HIGH);
        if want == 0. { return Ok(cut); }
        let much = self.spoil(spare, stuff, want, None, spread);
        if much <= 0. { return Err("There is nowhere for the spoil to go."); }
        self.pools.run.came(stuff, much);
        Ok(if much == want { cut } else { much * HIGH / cells })
    }

    /// Reserve room for every material in a mixed slice before removing it. The cut is still
    /// level, so leaving one of its columns in place would invent air there.
    fn mixed_bore_spoil(&mut self, beds: [Option<Stuff>; BORE_COLUMNS], cut: f32, spare: &[u32]) -> Result<f32, &'static str> {
        let units = (cut * BORE_COLUMNS as f32 * UNITS / HIGH).floor() as usize;
        let mut wanted = [0; Stuff::ALL.len()];
        for (i, bed) in beds.into_iter().enumerate() {
            let Some(bed) = bed.filter(|&of| of != Stuff::Gem) else { continue };
            let spoil = spoil_of(bed)?;
            wanted[spoil as usize] += units / BORE_COLUMNS + (i < units % BORE_COLUMNS) as usize;
        }
        self.deposit_spoil(wanted, spare)?;
        Ok(cut)
    }

    /// Room for dry spoil in an empty cell or on more of the stuff already there.
    pub(crate) fn spoil_room(&self, at: u32) -> Option<(Option<Stuff>, f32)> {
        if self.floor.courtyard_ward_tile(self.pools.tile_of(at)) { return None; }
        let cell = self.pools.place(at).map(|i| self.pools.cells[i]);
        if cell.is_some_and(|c| c.under.is_some() || rests(c.stuff).is_none()) { return None; }
        let occupied = cell.map_or(0., |c| c.deep + c.on);
        let free = self.heap_room(at) - occupied;
        (free > 0.).then_some((cell.map(|c| c.stuff), free))
    }

    pub(crate) fn deposit_spoil(&mut self, wanted: [usize; Stuff::ALL.len()], spare: &[u32]) -> Result<(), &'static str> {
        const BLOCKED: &str = "There is nowhere for the mixed spoil to go.";
        let mut room: Vec<_> = spare.iter().filter_map(|&at| self.spoil_room(at).map(|(of, free)| (at, of, free))).collect();
        let mut empty = HEAPS_MAX - (self.pools.cells.len() - self.pools.runs);
        let mut deposits = Vec::new();
        for stuff in Stuff::ALL {
            let mut left = wanted[stuff as usize] as f32 / UNITS;
            for already_here in [true, false] {
                for (at, of, free) in &mut room {
                    if left <= 0. { break; }
                    if already_here && *of != Some(stuff) || !already_here && (of.is_some() || empty == 0) { continue; }
                    let much = left.smaller(*free);
                    if much <= 0. { continue; }
                    // Each cell holds only one of the dry spoil materials in this transaction.
                    if !already_here { empty -= 1; }
                    *of = Some(stuff);
                    *free -= much;
                    deposits.push((*at, stuff, much));
                    left -= much;
                }
            }
            if left > 0. { return Err(BLOCKED); }
        }
        for (at, stuff, much) in deposits {
            let put = self.flow_enter(at, stuff, much);
            debug_assert_eq!(put, much);
            self.pools.run.came(stuff, put);
        }
        Ok(())
    }

    /// A deep cut can cross beds. Loose matter from a lower bed can leave only after the bed above has come out.
    fn rock_spoil(&mut self, at: (i32, i32), before: f32, target: f32, spare: &[u32], spread: bool) -> Result<f32, &'static str> {
        let mut top = before;
        let (x, y) = (at.0 as f32 + 0.5, at.1 as f32 + 0.5);
        let tile = self.floor.idx(x, y);
        let yard = self.floor.yard_backing(tile);
        let pockets: Vec<_> = self.floor.walls.bore_columns(tile).map(|[u, v, z]| {
            let ratio = BORE_GRID / lie::CELLS;
            let survey = (v / ratio * lie::CELLS + u / ratio) as usize;
            (survey, u, v, z as f32 / BORE_STEPS)
        }).collect();
        while top > target {
            let step = rock_step(top);
            let bottom = pockets.iter().map(|&(_, _, _, z)| z).filter(|&z| z < top).fold(step.larger(target), Alike::larger);
            let z = step + 0.5 / lie::CELLS as f32;
            let depth = top - bottom;
            let beds = bore_beds(&self.floor, at, z, yard);
            let seam = beds.contains(&Stuff::Gem);
            let mut missing = [0; BORE_COLUMNS];
            let mut gem_area = beds.iter().filter(|&&bed| bed == Stuff::Gem).count() * GRAINS_IN_SURVEY_CELL;
            for &(survey, u, v, z) in &pockets {
                if z >= top { continue; }
                missing[survey] += 1;
                if beds[survey] == Stuff::Gem { gem_area -= bore_grain_area(u, v); }
            }
            let gems = gem_area * grain_height(bottom, top);
            let cut = self.bore_gem_rim(gems, spare).and_then(|rim| {
                let dug = if missing.iter().any(|&n| n != 0) {
                    self.pocket_spoil(beds, missing, depth, spare)
                } else if seam {
                    self.mixed_bore_spoil(beds.map(Some), depth, spare)
                } else if spread || beds.iter().all(|&bed| bed == beds[0]) {
                    let of = if spread { bore_bed(&self.floor, x, y, z, yard) } else { beds[0] };
                    self.cut_spoil(of, depth, spare, spread)
                } else {
                    self.mixed_bore_spoil(beds.map(Some), depth, spare)
                }?;
                if let Some(rim) = rim { self.bore_gem_chips(gems, rim); }
                Ok(dug)
            });
            match cut {
                Ok(dug) if dug == depth => top = bottom,
                Ok(dug) => return Ok(top - dug),
                Err(why) if top == before => return Err(why),
                Err(_) => break,
            }
        }
        Ok(top)
    }

    /// One survey cell can have several independent cuts. Charge only for its surviving area.
    fn pocket_spoil(&mut self, beds: [Stuff; BORE_COLUMNS], missing: [usize; BORE_COLUMNS], depth: f32, spare: &[u32]) -> Result<f32, &'static str> {
        let cells = (BORE_GRID / lie::CELLS).pow(2) as usize;
        let mut wanted = [0.; Stuff::ALL.len()];
        for (bed, removed) in beds.into_iter().zip(missing) {
            if removed == cells || bed == Stuff::Gem { continue; }
            wanted[spoil_of(bed)? as usize] += (cells - removed) as f32 * depth / cells as f32;
        }
        self.deposit_spoil(wanted.map(|amount| (amount * UNITS / HIGH).floor() as usize), spare)?;
        Ok(depth)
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
            if !self.floor.walls.bore_pockets(tile).is_empty() {
                let remaining = self.floor.walls.bore_pockets(tile).iter().copied().filter(|p| (p[2] as f32 / BORE_STEPS) < after).collect();
                self.floor.walls.bore_keeps(tile, remaining);
            }
            self.surface_lowered(at, before, self.floor.bed(tile));
            self.floor.tall = true;
            self.sim.dirty = true;
            self.mounds_lie();
        }
        Ok(())
    }

    /// Cut a footprint in the exposed rock. Reserve spoil space once before changing its geometry.
    pub(crate) fn bore_pockets_cut(&mut self, tile: usize, targets: &[[i32; 3]]) -> Result<bool, &'static str> {
        let (x, y) = ((tile % self.floor.w as usize) as f32, (tile / self.floor.w as usize) as f32);
        let bed = self.floor.bed(tile);
        let mut wanted = [0; Stuff::ALL.len()];
        let mut gems = 0;
        let mut blocked = None;
        let mut changed = Vec::new();
        let yard = self.floor.yard_backing(tile);
        for &[u, v, target] in targets {
            let (x, y) = (x + (u as f32 + 0.5) / BORE_GRID as f32, y + (v as f32 + 0.5) / BORE_GRID as f32);
            let before = self.floor.bore_bed_in(tile, x, y).unwrap_or(bed);
            let target = target as f32 / BORE_STEPS;
            let mut top = before;
            while top > target {
                let step = rock_step(top);
                let of = bore_bed(&self.floor, x, y, step + 0.5 / lie::CELLS as f32, yard);
                let bottom = step.larger(target);
                if of == Stuff::Gem {
                    gems += bore_grain_area(u, v) * grain_height(bottom, top);
                } else {
                    let spoil = match spoil_of(of) {
                        Ok(spoil) => spoil,
                        Err(why) => { blocked = Some(why); break; }
                    };
                    wanted[spoil as usize] += ((top - bottom) * BORE_AREA * UNITS / HIGH).floor() as usize;
                }
                top = bottom;
            }
            if top < before { changed.push([u + BORE_GRID, v, (top * BORE_STEPS).round() as i32]); }
        }
        if changed.is_empty() { return blocked.map_or(Ok(false), Err); }
        let spare = self.spoil_cells(tile);
        let rim = self.bore_gem_rim(gems, &spare)?;
        self.deposit_spoil(wanted, &spare)?;
        self.bore_pockets_remember(tile, changed);
        if let Some(rim) = rim { self.bore_gem_chips(gems, rim); }
        self.flow_wake_paving(x as i32, y as i32);
        Ok(true)
    }

    /// The cut must have a place to put every gem before the seam comes loose.
    fn bore_gem_rim(&self, n: usize, spare: &[u32]) -> Result<Option<(f32, f32)>, &'static str> {
        if n == 0 { return Ok(None); }
        if n > self.splinter_room() as usize { return Err("There is nowhere for the gemstone chips to go."); }
        spare.iter().map(|&at| self.pools.spot(at)).find(|&(x, y)| !self.shut(x, y, gem_matter::GRAIN))
            .map(Some).ok_or("There is nowhere for the gemstone chips to go.")
    }

    fn bore_gem_chips(&mut self, n: usize, (x, y): (f32, f32)) {
        let of = Stuff::Gem;
        self.wall_chips((of, crate::flakes::colour(of)), n as u32, (x, y, gem_matter::GRAIN), self.player.face, 0.5, true);
    }

    /// Keep a cleared footprint on the upper floor. These depths are already paid for.
    pub(crate) fn bore_pockets_remember(&mut self, tile: usize, changed: Vec<[i32; 3]>) {
        let raw = self.floor.walls.bore_pockets(tile);
        let mut cuts = if raw.first().is_none_or(|p| p[0] >= BORE_GRID) { raw.to_vec() } else {
            let mut fine: Vec<_> = self.floor.walls.bore_columns(tile).map(|[u, v, z]| [u + BORE_GRID, v, z]).collect();
            fine.sort_unstable();
            fine
        };
        for cut in changed {
            match cuts.binary_search_by_key(&(cut[0], cut[1]), |p| (p[0], p[1])) {
                Ok(i) => cuts[i] = cut,
                Err(i) => cuts.insert(i, cut),
            }
        }
        self.floor.walls.bore_keeps(tile, cuts);
        self.sim.dirty = true;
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

fn spoil_of(bed: Stuff) -> Result<Stuff, &'static str> {
    if bed.bears().breaks == Breaks::Rings { return Err("The point rings on the bed below."); }
    crumbles(bed).ok_or("The ground holds against the blow.")
}

const BORE_COLUMNS: usize = (lie::CELLS * lie::CELLS) as usize;
const GRAIN_SIDE: i32 = crate::paving::TILE;
const GRAINS_IN_SURVEY_CELL: usize = (GRAIN_SIDE / lie::CELLS).pow(2) as usize;
const _: () = assert!(GRAIN_SIDE % lie::CELLS == 0 && BORE_GRID % lie::CELLS == 0);

/// A center on a shared edge belongs to the column above or beyond the edge.
fn bore_grain_area(u: i32, v: i32) -> usize {
    let edge = |n: i32| (2 * n * GRAIN_SIDE + BORE_GRID - 1).div_euclid(2 * BORE_GRID);
    ((edge(u + 1) - edge(u)) * (edge(v + 1) - edge(v))) as usize
}

fn grain_height(low: f32, high: f32) -> usize {
    let edge = |z: f32| (f64::from(z) * f64::from(GRAIN_SIDE) - 0.5).ceil() as i32;
    (edge(high) - edge(low)) as usize
}

fn bore_bed(f: &crate::map::Floor, x: f32, y: f32, z: f32, yard: bool) -> Stuff {
    if yard { f.yard_material(x, y, z) } else { f.rock_at(x, y, z) }
}

fn bore_beds(f: &crate::map::Floor, (x, y): (i32, i32), z: f32, yard: bool) -> [Stuff; BORE_COLUMNS] {
    let n = lie::CELLS as usize;
    std::array::from_fn(|i| {
        let at = |tile: i32, cell: usize| tile as f32 + (cell as f32 + 0.5) / n as f32;
        bore_bed(f, at(x, i % n), at(y, i / n), z, yard)
    })
}

/// Lower edge of the geological cell directly under this height, including at a cell boundary.
fn rock_step(top: f32) -> f32 { ((top * lie::CELLS as f32).ceil() - 1.) / lie::CELLS as f32 }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_overlapping_bore_recovers_a_native_gem_seam_once() {
        let mut w = World::lab_on(crate::map::Floor::generate(23, 2, Default::default()));
        let height = 1. / lie::CELLS as f32;
        let mut candidates = (64..89).flat_map(|y| (84..109).map(move |x| (x, y)));
        let (tile, (x, y), top, (u, v)) = candidates.find_map(|(x, y)| {
            let f = &w.floor;
            if !f.inside(x, y) { return None; }
            let i = (y * f.w + x) as usize;
            if f.door_at[i] >= 0 || f.deck_over(i).is_some()
                || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)
                || w.spoil_cells(i).iter().filter(|&&c| w.pools.place(c).is_none() && w.heap_room(c) >= height).count() < 8 { return None; }
            let p = (x, y);
            (1..=16).rev().find_map(|n| {
                let top = n as f32 * height;
                let beds = bore_beds(f, p, top - height / 2., false);
                if beds.iter().all(|&of| of == Stuff::Gem)
                    || beds.iter().any(|&of| of != Stuff::Gem && spoil_of(of).is_err()) { return None; }
                let seam = beds.into_iter().position(|of| of == Stuff::Gem)? as i32;
                let ratio = BORE_GRID / lie::CELLS;
                Some((i, p, top, (seam % lie::CELLS * ratio + 1, seam / lie::CELLS * ratio + 1)))
            })
        }).expect("a generated exposed bed with a gemstone seam beside ordinary rock");
        let (x, y) = (x as f32, y as f32);
        // Start after exposing the native seam beside the generated cave.
        w.floor.tiles[tile] = Tile::Floor;
        w.floor.flags[tile] = 0;
        w.floor.walls.paving_keeps(tile, false, vec![]);
        w.floor.sink(tile, w.floor.bed(tile) - top);
        w.floor.ceil[tile] = top + 2.;
        w.floor.tall = true;
        w.rebuild();
        w.mobs.clear();
        let bottom = top - height;
        let mid = top - height / 2.;
        let target = [u, v, (mid * BORE_STEPS) as i32];
        let corner = (x + u as f32 / BORE_GRID as f32, y + v as f32 / BORE_GRID as f32);
        let width = 1. / BORE_GRID as f32;
        let mut full_slice = 0;
        let mut pocket = 0;
        for v in 0..GRAIN_SIDE { for u in 0..GRAIN_SIDE {
            let (a, b) = (x + (u as f32 + 0.5) / GRAIN_SIDE as f32, y + (v as f32 + 0.5) / GRAIN_SIDE as f32);
            if w.floor.rock_at(a, b, top - height / 2.) != Stuff::Gem { continue; }
            // Compare against the original grain lattice, independently of the bore's grid.
            for z in (bottom * GRAIN_SIDE as f32).floor() as i32..(top * GRAIN_SIDE as f32).ceil() as i32 {
                let z = (z as f32 + 0.5) / GRAIN_SIDE as f32;
                if !(bottom..top).contains(&z) { continue; }
                full_slice += 1;
                if z >= mid && (corner.0..corner.0 + width).contains(&a) && (corner.1..corner.1 + width).contains(&b) { pocket += 1; }
            }
        } }
        assert!(pocket > 0 && full_slice > pocket);
        let loose = |w: &World| w.grains.iter().filter(|g| g.stuff == Stuff::Gem && g.stays()).count();
        let initial = loose(&w);

        let mut blocked = w.clone();
        let dust = crate::ether::Grain::dust(x + 0.5, y + 0.5, 0.1, (0., 0., 0.), Stuff::Stone, [100; 3]);
        blocked.grains.resize(crate::tuning::ether::GRAINS_MAX / 2, dust);
        assert!(blocked.bore_pockets_cut(tile, &[target]).is_err());
        assert_eq!(blocked.floor.bore_bed(corner.0 + width / 2., corner.1 + width / 2.), None);
        assert!(blocked.bore_rock(tile, bottom).is_err());
        assert_eq!(blocked.floor.bed(tile), top);

        let point = [corner.0 + width / 2., corner.1 + width / 2., (mid + top) / 2.];
        assert_eq!(w.floor.stands_at(point).unwrap().0.of, Stuff::Gem);
        assert_eq!(w.bore_pockets_cut(tile, &[target]), Ok(true));
        assert!(w.floor.stands_at(point).is_none());
        assert_eq!(loose(&w), initial + pocket);
        let mut w = World::resume(&w.save_exact()).expect("the bore and gemstone chips survive an exact save");
        assert!(w.floor.stands_at(point).is_none());
        assert_eq!(loose(&w), initial + pocket);
        assert_eq!(w.bore_pockets_cut(tile, &[target]), Ok(false));

        let mut no_apron = w.clone();
        for at in no_apron.spoil_cells(tile) { no_apron.pools.put(at, Stuff::Water, 1.); }
        assert!(no_apron.bore_rock(tile, bottom).is_err());
        assert_eq!(loose(&no_apron), initial + pocket);
        assert_eq!(no_apron.floor.bed(tile), top);

        w.bore_rock(tile, bottom).expect("the wide cut removes the remaining seam and the host rock");
        assert_eq!(w.floor.bed(tile), bottom);
        assert_eq!(loose(&w), initial + full_slice);
        assert!(!w.floor.bore_has_pockets(tile));
        let mut saved = World::resume(&w.save_exact()).expect("the finished bore saves");
        let held = saved.player.craft.store.of(Stuff::Gem) as usize;
        assert_eq!(loose(&saved), initial + full_slice);
        let first = saved.grains.iter().find(|g| g.stuff == Stuff::Gem && g.stays()).unwrap();
        saved.sets_down(first.x, first.y);
        for step in 0..180 {
            saved.step(&crate::Input::default());
            let in_world = saved.grains.iter().filter(|g| g.stuff == Stuff::Gem).count();
            assert_eq!(in_world + saved.player.craft.store.of(Stuff::Gem) as usize, held + initial + full_slice, "step {step}");
        }
        assert!(saved.player.craft.store.of(Stuff::Gem) as usize > held, "the excavated chips can enter the player's pack");
    }

    #[test]
    fn a_bore_keeps_each_material_in_a_mixed_slice() {
        let mut w = World::above(crate::land::LAND, crate::Delver::ALL[0]);
        let height = 1. / lie::CELLS as f32;
        let (at, top, much) = (0..w.floor.tiles.len()).find_map(|i| {
            let f = &w.floor;
            if f.soil[i] != Soil::Rock || !f.slopes(i) || f.flags[i] & SOLID != 0 || f.deck_over(i).is_some()
                || w.spoil_cells(i).iter().filter(|&&c| w.pools.place(c).is_none() && w.heap_room(c) >= height * BORE_COLUMNS as f32).count() < 3 { return None; }
            let tile = (i as i32 % f.w, i as i32 / f.w);
            let top = rock_step(f.bed(i));
            (0..32).find_map(|n| {
                let top = top - n as f32 * height;
                let mut much = [0; Stuff::ALL.len()];
                for bed in bore_beds(f, tile, top - height / 2., false) { much[spoil_of(bed).ok()? as usize] += 1; }
                (much.iter().filter(|&&n| n > 0).count() == 2).then_some((i, top, much))
            })
        }).expect("a generated hard-rock tile spanning two different deposits");
        w.floor.sink(at, w.floor.bed(at) - top);
        let materials: Vec<_> = Stuff::ALL.into_iter().zip(much).filter(|(_, n)| *n > 0).collect();
        let count = |w: &World, stuff| w.pools.cells.iter().filter(|c| c.stuff == stuff).map(|c| c.deep).sum::<f32>();
        let before: Vec<_> = materials.iter().map(|(stuff, _)| count(&w, *stuff)).collect();
        let mut blocked = w.clone();
        for cell in blocked.spoil_cells(at) {
            let fill = blocked.heap_room(cell);
            blocked.pools.put(cell, materials[0].0, fill * 0.125);
        }
        let stock = count(&blocked, materials[0].0);
        assert!(blocked.bore_rock(at, top - height).is_err());
        assert_eq!(blocked.floor.bed(at), top);
        assert_eq!(count(&blocked, materials[0].0), stock, "a failed reservation releases neither half");

        w.bore_rock(at, top - height).expect("both materials have room");
        assert_eq!(w.floor.bed(at), top - height);
        let saved = World::resume(&w.save_exact()).expect("the excavated slice saves");
        for ((stuff, columns), before) in materials.into_iter().zip(before) {
            assert_eq!(count(&saved, stuff) - before, columns as f32 * height / HIGH);
        }
    }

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
                // This case isolates the vertical boundary. The mixed-slice test covers a lateral one.
                let uniform = |z, spoil| bore_beds(f, (x, y), z, false).into_iter().all(|bed| crumbles(bed) == Some(spoil));
                (a != b && uniform(start, a) && uniform(edge - half, b)).then_some((i, start, (a, half), (b, half)))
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
