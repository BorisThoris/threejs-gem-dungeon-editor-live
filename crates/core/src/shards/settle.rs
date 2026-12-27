//! How a laid roof piece gives up its grains after coming to rest.

use super::{held, spot};
use crate::crumbs::{BIT, settles_as};
use crate::lost::Lost;
use crate::map::{OPAQUE, SOLID, Tile};
use crate::state::World;
use crate::tuning::heaps::UNITS;
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, GRAIN, Stuff, plan};

impl World {
    /// Keeps the entire piece if any of its grains would have nowhere to lie.
    pub(super) fn settle_roof(&mut self, l: &Lost) -> bool {
        let Some(shard) = &l.shard else { return false };
        if !l.rests || !shard.goes_free() || shard.due.is_some() { return false; }
        let (x, y, z) = (l.at.0, l.at.1, l.at.2);
        let tile = self.floor.idx(x, y);
        let open = |i| self.floor.tiles[i] == Tile::Floor && self.floor.flags[i] & (SOLID | OPAQUE) == 0
            && self.floor.door_at[i] < 0 && self.floor.deck_over(i).is_none();
        if !open(tile) { return false; }
        let ground = self.floor.ground_at(x, y);
        let foot = ground + z - shard.foot();

        let p = plan(Figure::RoofTile);
        let mut counted = [0; Stuff::ALL.len()];
        let mut splinters = Vec::new();
        let spare = self.splinter_room() as usize;
        for i in held(&l.body) {
            let skin = &l.body.skin[i];
            if skin.worth != 0. || skin.heat > 0 { return false; }
            if let Some(of) = settles_as(skin.stuff) {
                counted[of as usize] += 1;
            } else {
                if splinters.len() >= spare { return false; }
                let at = spot(p, &l.parts, i);
                let (u, v) = self.home(at.0, at.1, at.2, (x, y));
                if !open(self.floor.idx(u, v)) { return false; }
                let h = (at.2 + ground - self.floor.ground_at(u, v)).larger(GRAIN * 0.5);
                splinters.push(skin.loose(u, v, h, (0., 0., 0.), false).splinter());
            }
        }
        let wanted = counted.map(|n| (n as f32 * BIT * UNITS).floor() as usize);
        let w = self.floor.w;
        let mut cells: Vec<_> = std::iter::once(tile).chain(self.floor.beside(tile)).filter(|&i| open(i))
            .flat_map(|i| self.pools.tile(i as i32 % w, i as i32 / w)).filter_map(|at| {
                let (u, v) = self.pools.spot(at);
                let high = self.floor.ground_at(u, v);
                (high <= foot + GRAIN).then_some((at, (x - u) * (x - u) + (y - v) * (y - v)))
            }).collect();
        cells.sort_by(|a, b| a.1.against(&b.1).then(a.0.cmp(&b.0)));
        let cells: Vec<_> = cells.into_iter().map(|(at, _)| at).collect();
        if self.deposit_spoil(wanted, &cells).is_err() { return false; }
        // The reservation holds in this step. No other grain is displaced by the splinters.
        for grain in splinters { self.free(grain); }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::Why;
    use crate::map::{Biome, Floor};
    use crate::tuning::shards::{LASTS, MOST};

    fn cistern() -> World {
        let (floor, tile) = (0..8).find_map(|seed| {
            let f = Floor::generate(seed, 2, Default::default());
            let i = (0..f.tiles.len()).find(|&i| f.tiles[i] == Tile::Floor && f.room_at[i] >= 0
                && f.rooms[f.room_at[i] as usize].biome == Biome::Cistern && f.deck_over(i).is_none()
                && f.door_at[i] < 0 && f.flags[i] & (SOLID | OPAQUE) == 0
                && f.roof_grains(i as i32 % f.w, i as i32 / f.w).is_some_and(|g| g.contains(&Some(Stuff::Brick))))?;
            Some((f, i))
        }).expect("a generated cistern with a brick roof");
        rests(World::lab_on(floor), tile)
    }

    fn rests(mut w: World, tile: usize) -> World {
        w.bay_looses(tile, Default::default());
        let index = w.lost.iter().position(|l| l.figure == Figure::RoofTile).expect("a fallen roof piece");
        let mut piece = w.lost.swap_remove(index);
        let low = piece.patch(&piece.parts).unwrap().low;
        piece.at.2 -= low;
        for p in &mut piece.parts { p.at.2 -= low; }
        piece.lies();
        piece.t = LASTS.1;
        w.lost = vec![piece];
        w
    }

    fn expire(w: &mut World) {
        w.sim.beat = 30;
        let mut pieces = std::mem::take(&mut w.lost);
        w.shards_step(&mut pieces);
        w.lost = pieces;
    }

    #[test]
    fn a_generated_roof_piece_waits_until_its_grains_can_settle() {
        let mut w = cistern();
        let piece = w.lost[0].clone();
        let id = piece.id;
        let into = settles_as(Stuff::Brick).unwrap();
        let mut count = 0;
        for i in held(&piece.body) {
            assert_eq!(settles_as(piece.body.skin[i].stuff), Some(into));
            count += 1;
        }
        let expected = crate::sands::whole(count as f32 * BIT);
        let stock = w.pools.all_of(into);
        let tile = w.floor.idx(piece.at.0, piece.at.1);
        let width = w.floor.w;
        let nearby: Vec<_> = std::iter::once(tile).chain(w.floor.beside(tile)).filter(|&i| w.floor.tiles[i] == Tile::Floor)
            .flat_map(|i| w.pools.tile(i as i32 % width, i as i32 / width)).collect();
        let filler = if into == Stuff::Clay { Stuff::Sand } else { Stuff::Clay };
        let filled: Vec<_> = nearby.into_iter().filter_map(|at| {
            if w.pools.place(at).is_some() { return None; }
            let n = w.heap_comes(at, filler, 0.125, 0.);
            (n > 0.).then_some((at, n))
        }).collect();
        assert!(!filled.is_empty());
        expire(&mut w);
        assert_eq!(w.lost[0].id, id);
        assert_eq!(w.lost[0].body.skin, piece.body.skin);
        assert_eq!(w.pools.all_of(into), stock);
        let saved = w.save_exact();
        w = World::resume(&saved).expect("the blocked piece and heaps can be loaded");
        assert_eq!(w.lost[0].body.skin, piece.body.skin);
        assert_eq!(w.pools.all_of(into), stock);

        let mut crowded = w.clone();
        for _ in 0..MOST {
            let mut l = piece.clone();
            l.id = crowded.sim.next_id;
            crowded.sim.next_id += 1;
            crowded.lost.push(l);
        }
        crowded.shards_trim();
        assert_eq!(crowded.lost.len(), MOST + 1);
        assert_eq!(crowded.pools.all_of(into), stock);
        assert_eq!(crowded.lost[0].id, id, "a refused transfer leaves the bodies in place");
        for (at, n) in filled {
            for world in [&mut w, &mut crowded] {
                world.pools.draw(at, false, n);
                world.pools.run.went(filler, n, Why::Used);
            }
        }
        crowded.shards_trim();
        assert_eq!(crowded.lost.len(), MOST);
        assert_eq!(crowded.pools.all_of(into) - stock, expected);

        expire(&mut w);
        assert!(w.lost.iter().all(|l| l.id != id), "the expired piece should settle once its heap fits");
        assert_eq!(w.pools.all_of(into) - stock, expected);
        assert_eq!(w.pools.over(into), 0.);
        w.pools.audit().unwrap();
        let back = World::resume(&w.save_exact()).expect("the settled material can be loaded");
        assert_eq!(back.pools.all_of(into), w.pools.all_of(into));
        assert!(back.lost.iter().all(|l| l.id != id));
    }

    #[test]
    fn fallen_timber_keeps_its_grains_when_the_splinter_pool_is_busy() {
        use crate::ether::{Grain, Mind};
        use crate::land::{LAND, Spot};
        use crate::tuning::ether::GRAINS_MAX;
        let w = World::above(LAND, crate::Delver::ALL[0]);
        let f = &w.floor;
        let tile = (0..f.tiles.len()).find(|&i| f.room_at[i] == Spot::Store as i16 && f.flags[i] & (SOLID | OPAQUE) == 0
            && f.door_at[i] < 0 && f.deck_over(i).is_none() && f.roof_grains(i as i32 % f.w, i as i32 / f.w)
                .is_some_and(|g| g.contains(&Some(Stuff::Wood)))).expect("the generated lean-to roof");
        let mut w = rests(w, tile);
        let id = w.lost[0].id;
        assert!(settles_as(Stuff::Wood).is_none());
        let wood = w.lost[0].body.skin.iter().filter(|s| s.held && s.stuff == Stuff::Wood).count();
        assert!(wood > 0);
        let before = w.grains.len();
        let grain = Grain::new(w.player.x, w.player.y, 0.1, (0., 0., 0.), [160; 3], Stuff::Wood, Mind::Fly);
        w.grains.resize(GRAINS_MAX / 2, grain);
        expire(&mut w);
        assert_eq!(w.lost[0].id, id);
        assert_eq!(w.grains.len(), GRAINS_MAX / 2);

        w.grains.truncate(before);
        expire(&mut w);
        assert!(w.lost.iter().all(|l| l.id != id));
        assert_eq!(w.grains[before..].iter().filter(|g| g.stuff == Stuff::Wood && g.stays()).count(), wood);
        let back = World::resume(&w.save_exact()).expect("the splinters are saved as material");
        assert_eq!(back.grains[before..].iter().filter(|g| g.stuff == Stuff::Wood && g.stays()).count(), wood);
    }
}
