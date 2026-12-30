//! How grains come off a laid roof piece and find room on the ground.

use super::{held, spot};
use crate::crumbs::{BIT, settles_as};
use crate::ether::{Body, Grain};
use crate::lost::Lost;
use crate::map::{OPAQUE, SOLID, Tile};
use crate::state::World;
use crate::tuning::heaps::UNITS;
use crate::tuning::ether::GRAINS_MAX;
use crate::tuning::shards::{MOST, MOVING, SETTLES_EVERY};
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, GRAIN, Part, Plan, Stuff, V, plan};

struct TrimPick {
    original: usize,
    anchored: bool,
    moving: bool,
    mass: f32,
    id: u32,
}

impl TrimPick {
    fn priority(&self, other: &Self) -> std::cmp::Ordering {
        (self.anchored, self.moving).cmp(&(other.anchored, other.moving))
            .then(self.mass.against(&other.mass)).then(self.id.cmp(&other.id))
    }
}

impl World {
    /// Whether there would be more pieces than there may be with so many `more`: `lost` and those the world has. Laid roofing does not
    /// crumble to make room, so until some has settled it does not break, and more of it comes down slowly.
    pub(crate) fn pieces_crowd(&self, lost: &[Lost], more: usize) -> bool {
        lost.iter().chain(&self.lost).filter(|l| l.shard.as_ref().is_some_and(|s| !s.keeps())).count() + more > MOST
    }
    /// Small pieces give way to the budget first. Laid grains keep their body until they have somewhere to settle.
    pub(crate) fn shards_trim(&mut self) {
        let (mut moving, mut total) = (0, 0);
        for l in &self.lost {
            if let Some(s) = &l.shard {
                moving += usize::from(!l.rests);
                total += usize::from(!s.keeps());
            }
        }
        if moving <= MOVING && total <= MOST { return; }

        let settling = total > MOST && self.sim.beat.is_multiple_of(SETTLES_EVERY);
        let (mut roofs, mut moving_pieces, mut resting_pieces) = (Vec::new(), Vec::new(), Vec::new());
        for (original, l) in self.lost.iter().enumerate() {
            let Some(s) = l.shard.as_ref().filter(|s| !s.keeps()) else { continue };
            let queue = if l.figure == Figure::RoofTile {
                if !settling || !l.rests { continue; }
                &mut roofs
            } else if l.rests {
                &mut resting_pieces
            } else {
                &mut moving_pieces
            };
            queue.push(TrimPick { original, anchored: s.rooted || s.moored > 0 || s.tie.is_some(),
                moving: !l.rests, mass: s.mass, id: l.id });
        }
        // Resting roof pieces need a crowded floor. Other resting pieces wait until movement fits the budget.
        let mut queues = [roofs, moving_pieces, resting_pieces];
        if queues.iter().all(Vec::is_empty) { return; }
        for q in &mut queues { q.sort_by(|a, b| b.priority(a)); }

        // Keep the swap-remove order of the survivors while candidates keep their original indices.
        let mut pieces = std::mem::take(&mut self.lost);
        let mut positions: Vec<_> = (0..pieces.len()).collect();
        let mut originals = positions.clone();
        while moving > MOVING || total > MOST {
            let eligible = [total > MOST, true, moving <= MOVING];
            let Some(queue) = queues.iter().enumerate().filter(|(i, _)| eligible[*i])
                .filter_map(|(i, q)| q.last().map(|p| (i, p)))
                .min_by(|(_, a), (_, b)| a.priority(b)).map(|(i, _)| i) else { break };
            let pick = queues[queue].pop().expect("an eligible piece");
            let index = positions[pick.original];
            let roof = pieces[index].figure == Figure::RoofTile;
            // A refused transfer only loses its place in this pass.
            // On a full floor a whole piece goes for a few splinters, and they may have all the room that is left for loose grains.
            if roof && !self.settle_roof(&pieces[index], GRAINS_MAX.saturating_sub(self.grains.len())) { continue; }
            let piece = pieces.swap_remove(index);
            let last = originals.pop().expect("a piece to remove");
            if index < originals.len() {
                originals[index] = last;
                positions[last] = index;
            }
            total -= 1;
            moving -= usize::from(pick.moving);
            if !roof { self.shard_crumbles(piece); }
        }
        self.lost = pieces;
    }

    /// Launches every loose grain after the fracture has reserved its places.
    pub(super) fn roof_chips(&mut self, b: &mut Body, p: &Plan, parts: &[Part], of: &[usize], v: V) {
        let Some(&first) = of.first() else { return };
        let mid = spot(p, parts, first);
        let open = self.within(mid.0, mid.1);
        for &i in of {
            let skin = b.drop(&p.slots[i], i);
            let at = spot(p, parts, i);
            let (x, y) = self.home(at.0, at.1, at.2, open);
            let h = (at.2 + self.floor.ground_at(open.0, open.1) - self.floor.ground_at(x, y)).larger(GRAIN * 0.5);
            let n = |salt| crate::ether::whim(i * 7 + salt);
            let kick = (v.0 + n(2) * 1.6 - 0.8, v.1 + n(3) * 1.6 - 0.8, v.2 + n(4) * 1.4);
            self.free(skin.loose(x, y, h, kick, false).rubble());
        }
    }

    /// The chip remains visible and available if the heap cannot take the whole grain.
    pub(crate) fn roof_chip_settles(&mut self, g: &Grain) -> bool {
        let Some(stuff) = settles_as(g.stuff) else { return false };
        let tile = self.floor.idx(g.x, g.y);
        if self.floor.tiles[tile] != Tile::Floor || self.floor.flags[tile] & (SOLID | OPAQUE) != 0
            || self.floor.door_at[tile] >= 0 || self.floor.deck_over(tile).is_some() { return false; }
        let at = self.pools.cell(g.x, g.y);
        let much = crate::sands::whole(BIT);
        let Some((of, room)) = self.spoil_room(at) else { return false };
        if room < much || of.is_some_and(|of| of != stuff) { return false; }
        self.heap_comes(at, stuff, much, 0.) == much
    }

    /// Keeps the entire piece if any of its grains would have nowhere to lie, or if more than `spare` of them would be splinters.
    pub(super) fn settle_roof(&mut self, l: &Lost, spare: usize) -> bool {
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

    fn cistern() -> (World, usize) {
        let (floor, tile) = (0..8).find_map(|seed| {
            let f = Floor::generate(seed, 2, Default::default());
            let i = (0..f.tiles.len()).find(|&i| f.tiles[i] == Tile::Floor && f.room_at[i] >= 0
                && f.rooms[f.room_at[i] as usize].biome == Biome::Cistern && f.deck_over(i).is_none()
                && f.door_at[i] < 0 && f.flags[i] & (SOLID | OPAQUE) == 0
                && f.roof_grains(i as i32 % f.w, i as i32 / f.w).is_some_and(|g| g.contains(&Some(Stuff::Brick))))?;
            Some((f, i))
        }).expect("a generated cistern with a brick roof");
        (World::lab_on(floor), tile)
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
        let (w, tile) = cistern();
        let mut w = rests(w, tile);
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
        let last = crowded.lost.last().unwrap().id;
        crowded.shards_trim();
        assert_eq!(crowded.lost.len(), MOST);
        assert_eq!(crowded.lost[0].id, last, "the oldest tied piece settles first and the last body fills its slot");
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
    #[test]
    fn the_impact_of_a_generated_roof_keeps_every_grain() {
        use crate::ether::Mind;
        use crate::tuning::ether::GRAINS_MAX;
        use crate::Ev;

        let (mut w, tile) = cistern();
        w.mobs.clear();
        w.bay_looses(tile, Default::default());
        let index = w.lost.iter().position(|l| l.figure == Figure::RoofTile).unwrap();
        let mut slab = w.lost.swap_remove(index);
        // Release the slab with downward momentum so even the thickest part strikes hard.
        slab.v.2 = -5.;
        let id = slab.id;
        let skin = slab.body.skin.clone();
        w.lost = vec![slab];
        let before = w.grains.len();
        let mut blocked = w.clone();
        let dummy = Grain::new(w.player.x, w.player.y, 0.1, (0., 0., 0.), [160; 3], Stuff::Wood, Mind::Fly);
        blocked.grains.resize(GRAINS_MAX / 2, dummy);
        let mut hit = false;
        for _ in 0..120 {
            blocked.events.clear();
            blocked.sim.beat += 1;
            blocked.lost_step();
            if blocked.events.iter().any(|e| e.kind == Ev::PieceDown) {
                hit = true;
                break;
            }
        }
        assert!(hit, "the blocked slab should still hit the floor");
        let retained = blocked.lost.iter().find(|l| l.id == id).expect("the slab has no room for all its chips");
        assert_eq!(retained.body.skin, skin);
        let shard = retained.shard.as_ref().unwrap();
        assert!(shard.hard > 0. && shard.due.is_none(), "a refused impact is consumed for this step");
        assert_eq!(blocked.grains.len(), GRAINS_MAX / 2);

        for _ in 0..120 {
            w.sim.beat += 1;
            w.lost_step();
            if w.lost.iter().all(|l| l.id != id) { break; }
        }
        assert!(w.lost.iter().all(|l| l.id != id), "the slab should break on landing");
        assert!(w.lost.len() > 1 && w.events.iter().any(|e| e.kind == Ev::ComesApart));
        let accounting = |w: &World| {
            let mut used = vec![false; skin.len()];
            let mut remaining = [0; Stuff::ALL.len()];
            for original in skin.iter().filter(|s| s.held) { remaining[original.stuff as usize] += 1; }
            for shard in &w.lost { for i in held(&shard.body) {
                let s = &shard.body.skin[i];
                assert!(skin[i].held && skin[i].stuff == s.stuff && !used[i]);
                used[i] = true;
                remaining[s.stuff as usize] -= 1;
            } }
            let chips = &w.grains[before..];
            assert!(!chips.is_empty());
            for g in chips {
                assert!(g.stays());
                remaining[g.stuff as usize] -= 1;
            }
            assert_eq!(remaining, [0; Stuff::ALL.len()]);
            chips.len()
        };
        let count = accounting(&w);
        let back = World::resume(&w.save_exact()).expect("the impact and its loose grains are saved");
        assert_eq!(accounting(&back), count);
        assert_eq!(back.lost.iter().map(|l| l.id).collect::<Vec<_>>(), w.lost.iter().map(|l| l.id).collect::<Vec<_>>());

        // A resting chip can only leave once the heap accepts its whole unit of spoil.
        let chip = w.grains[before];
        if let Some(stuff) = settles_as(chip.stuff) {
            let mut floor = World::lab(5);
            let chip = Grain { x: 9.5, y: 7.5, ..chip };
            let at = floor.pools.cell(chip.x, chip.y);
            let other = if stuff == Stuff::Clay { Stuff::Sand } else { Stuff::Clay };
            let filled = floor.heap_comes(at, other, 0.125, 0.);
            let stock = floor.pools.all_of(stuff);
            assert!(filled > 0. && !floor.roof_chip_settles(&chip));
            assert_eq!(floor.pools.all_of(stuff), stock);
            floor.pools.draw(at, false, filled);
            floor.pools.run.went(other, filled, Why::Used);
            assert!(floor.roof_chip_settles(&chip));
            assert_eq!(floor.pools.all_of(stuff) - stock, crate::sands::whole(BIT));
            assert_eq!(floor.pools.over(stuff), 0.);
        }
    }

    #[test]
    fn a_generated_roof_hurts_where_its_grains_fall() {
        use crate::map::ThingKind;
        let (mut w, tile) = cistern();
        let (x, y) = w.floor.mid(tile);
        let (u, v) = [(2., 0.), (-2., 0.), (0., 2.), (0., -2.)].into_iter()
            .map(|(dx, dy)| (x + dx, y + dy))
            .find(|&(u, v)| {
                let i = w.floor.idx(u, v);
                w.floor.room_at[i] == w.floor.room_at[tile] && w.floor.tiles[i] == Tile::Floor
                    && w.floor.flags[i] & (SOLID | OPAQUE) == 0 && w.floor.deck_over(i).is_none()
                    && w.floor.ceil_at(u, v) - w.floor.ground_at(u, v) > 2.5
            }).expect("room for the slab to fall away from its bay");
        w.mobs.clear();
        w.lost.clear();
        w.lab_unroof(x as i32, y as i32, x as i32 + 1, y as i32 + 1);
        assert!(w.floor.roof_bare(tile));
        assert!(w.building.falls.is_empty(), "a released laid roof needs no timed impact");
        let mut slab = w.lost.swap_remove(w.lost.iter().position(|l| l.figure == Figure::RoofTile).unwrap());
        let shift = V(u - x, v - y, 1.8 - slab.parts[0].at.2);
        slab.at = slab.at + shift;
        for part in &mut slab.parts { part.at = part.at + shift; }
        slab.v = V(0., 0., -8.);
        slab.spin = V::default();
        w.lost = vec![slab];
        let save = w.save_exact();
        assert!(!save.is_empty());
        for (u, v, hit) in [(x, y, false), (u, v, true)] {
            let mut w = World::resume(&save).expect("a slab in flight has an exact save");
            w.sets_down(u, v);
            w.player.safe_until = w.time;
            let lives = w.player.lives;
            let mut landed = false;
            for _ in 0..60 {
                w.events.clear();
                w.step(&crate::Input::default());
                landed |= w.events.iter().any(|e| e.kind == crate::Ev::PieceDown);
            }
            assert!(landed, "the moved slab reaches a surface");
            assert_eq!(lives - w.player.lives, i32::from(hit), "where the roof went relative to the player at ({u}, {v})");
            w.audit().unwrap();
        }
        for kind in [ThingKind::Crate, ThingKind::Spikes] {
            let mut w = World::resume(&save).expect("a slab in flight has an exact save");
            let room = w.floor.room_at[tile] as usize;
            let original = w.floor.add_thing(kind, x, y, room).id;
            let struck = w.floor.add_thing(kind, u, v, room).id;
            if kind == ThingKind::Crate {
                w.floor.things[original].solid = true;
                w.floor.things[struck].solid = true;
            }
            for _ in 0..60 {
                w.events.clear();
                w.step(&crate::Input::default());
            }
            let damaged = |i: usize| w.floor.things[i].gone || w.prop(i).is_some_and(|p| (p.body.left as usize) < p.body.skin.len());
            assert!(!damaged(original), "the shed roof is gone from the original {kind:?}");
            assert!(damaged(struck), "the falling grains hit the {kind:?} at their destination");
            w.audit().unwrap();
        }
    }

    #[test]
    fn projectiles_pass_through_a_bore_in_a_fallen_roof() {
        use crate::arsenal::Shaft;
        use crate::tuning::traps::DART_H;
        use gem_matter::{R, ROOF_TILE_LAYERS, ROOF_TILE_SIDE};

        let (w, tile) = cistern();
        let mut w = rests(w, tile);
        w.mobs.clear();
        let (x, y) = (0..w.floor.tiles.len()).map(|i| w.floor.mid(i)).find(|&(x, y)| {
            [x - 1., x, x + 1.].into_iter().all(|u| {
                let i = w.floor.idx(u, y);
                w.floor.room_at[i] == w.floor.room_at[tile] && w.floor.tiles[i] == Tile::Floor
                    && w.floor.flags[i] & (OPAQUE | SOLID) == 0 && w.floor.deck_over(i).is_none()
                    && (w.floor.ground_at(u, y) - w.floor.ground_at(x, y)).abs() < 1e-4
            })
        }).expect("a clear firing line in the generated cistern");
        let side = ROOF_TILE_SIDE;
        let stride = side * side;
        let p = plan(Figure::RoofTile);
        let slab = &mut w.lost[0];
        let first = |column: usize| (0..ROOF_TILE_LAYERS).map(move |z| z * stride + column)
            .find(|&i| slab.body.skin[i].held);
        let (bore, flank) = (side * 8..side * 16).find_map(|i| {
            if !(8..16).contains(&(i % side)) { return None; }
            Some((first(i)?, first(i + 1)?))
        }).expect("two neighboring columns of held grains near the middle");
        let across = p.slots[bore].at.0 + GRAIN * 0.5;
        let pose = Part { at: V(x, y, DART_H - p.slots[bore].at.1), turn: R(V(0., 1., 0.), V(0., 0., 1.), V(1., 0., 0.)) };
        slab.parts[0] = pose;
        for i in (bore % stride..p.slots.len()).step_by(stride) {
            if slab.body.skin[i].held { slab.body.drop(&p.slots[i], i); }
        }
        let remaining: Vec<_> = held(&slab.body).collect();
        let (shard, at) = super::super::Shard::of(slab.figure, &slab.body, &remaining, &slab.parts, pose.turn).unwrap();
        slab.shard = Some(Box::new(shard));
        slab.at = at;
        slab.t = 0.;
        let base = w.floor.ground_at(x, y);
        let save = w.save_exact();
        for dart in [false, true] {
            for through in [true, false] {
                let mut w = World::resume(&save).expect("a perforated slab has an exact save");
                let y = y + across + if through { -GRAIN * 0.25 } else { GRAIN * 0.25 };
                let from = (x - 0.7, y);
                if dart { w.dart_goes(from, 0., false); }
                else {
                    w.player.arms.shot.push(Shaft { at: V(from.0, from.1, base + DART_H), v: V(28., 0., 0.),
                        head: crate::arsenal::shafts::BOLT, left: 3., damage: 2, rune: None });
                }
                let tip = |w: &World| {
                    if dart { w.darts().first().map(|d| d.stands(0.).0) }
                    else { w.shafts().first().map(|b| b.at.0) }
                };
                for _ in 0..20 {
                    if dart { w.darts_step(); } else { w.shafts_step(); }
                    if tip(&w).is_none_or(|u| u > x + 0.52) { break; }
                }
                let held_at_flank = w.lost.iter().any(|l| l.figure == Figure::RoofTile && l.body.skin[flank].held);
                assert_eq!(tip(&w).is_some_and(|u| u > x + 0.52), through, "dart {dart}, open column {through}");
                assert_eq!(held_at_flank, through, "a stopped projectile chips the first grain it struck");
                w.audit().unwrap();
            }
        }

        for through in [true, false] {
            let mut w = World::resume(&save).expect("a perforated slab has an exact save");
            let y = y + across + if through { -GRAIN * 0.25 } else { GRAIN * 0.25 };
            let from = (x - 0.7, y);
            w.lab_stand(from.0, from.1);
            w.player.weapon = crate::data::Weapon::Pistol;
            w.floor.tall = true;
            w.player.z += 0.6;
            w.sim.pitch = 0.;
            let lift = w.player.z + w.player.eyes() - 0.1 - base - DART_H;
            w.lost[0].at.2 += lift;
            w.lost[0].parts[0].at.2 += lift;
            let ground_eye = w.floor.ground_at(from.0, from.1) + crate::tuning::EYE_H - 0.1;
            assert!(w.shard_along(from.0, from.1, 0., 2., ground_eye).is_none(), "a ground-level ray would miss the raised slab");
            let impact = w.comes_down(from.0, from.1, 0.);
            assert_eq!(impact.0 > x + 0.52, through, "the raised shot traces the bore at the player's actual height");
        }
    }

    #[test]
    fn a_pick_strikes_the_grains_of_a_fallen_roof() {
        use crate::ether::{Grain, Mind};
        use crate::state::{Input, Phase};
        use crate::tuning::ether::GRAINS_MAX;
        use gem_matter::{ROOF_TILE_LAYERS, ROOF_TILE_SIDE};

        let (w, tile) = cistern();
        let mut w = rests(w, tile);
        w.mobs.clear();
        w.phase = Phase::Play;
        w.lost[0].t = 0.;
        let piece = &w.lost[0];
        let id = piece.id;
        let shape = plan(piece.figure);
        let skin = piece.body.skin.clone();
        let origin = piece.parts[0];
        let ground = w.floor.ground_at(piece.at.0, piece.at.1);
        let (x, y) = (piece.at.0, piece.at.1);
        let slot = held(&piece.body).min_by(|&a, &b| shape.slots[a].at.len().against(&shape.slots[b].at.len())).unwrap();
        let target = origin.put(shape.slots[slot].at) + V(0., 0., ground);

        let side = ROOF_TILE_SIDE;
        let column = slot % (side * side);
        let mut cut_out = w.clone();
        let ray = |part: &Lost| {
            let at = origin.put(V(shape.slots[column].at.0, shape.slots[column].at.1, 1.));
            (at, part.roof_ray(at, origin.turn.go(V(0., 0., -1.)), 2.))
        };
        let (at, full) = ray(&cut_out.lost[0]);
        assert!(full.is_some());
        for layer in 0..ROOF_TILE_LAYERS {
            let i = column + layer * side * side;
            if cut_out.lost[0].body.skin[i].held { cut_out.lost[0].body.drop(&shape.slots[i], i); }
        }
        let world_at = at + V(0., 0., ground);
        let end = world_at + origin.turn.go(V(0., 0., -2.));
        assert!(w.piece_between(world_at, end, 0.).is_some());
        assert!(ray(&cut_out.lost[0]).1.is_none());
        assert!(cut_out.piece_between(world_at, end, 0.).is_none());

        let mut aim = None;
        for (u, v) in [(1., 0.), (0., 1.), (-1., 0.), (0., -1.)] {
            let (px, py) = (x + u, y + v);
            let tile = w.floor.idx(px, py);
            if w.floor.tiles[tile] != Tile::Floor || w.floor.flags[tile] & (SOLID | OPAQUE) != 0 { continue; }
            w.lab_stand(px, py);
            let dx = target.0 - px;
            let dy = target.1 - py;
            let face = dy.arctangent2(dx);
            let pitch = (target.2 - w.player.z - w.player.eyes() + 0.1).arctangent2(dx.hypotenuse(dy));
            w.sim.pitch = pitch;
            if w.shard_ahead(face, 2.).is_some_and(|hit| w.lost[hit.piece].id == id) { aim = Some((face, pitch)); break; }
        }
        let (face, pitch) = aim.expect("a clear approach to the generated roof fragment");
        w.lab_pick();
        assert!(!w.grains.iter().any(Grain::is_rubble));
        let mut blocked = w.clone();
        blocked.grains.resize(GRAINS_MAX / 2, Grain::new(x, y, 0.1, (0., 0., 0.), [160; 3], Stuff::Wood, Mind::Fly));
        let cut = blocked.aimed(face, false);
        blocked.shard_cut(0, 100, face, cut, None);
        assert_eq!(blocked.lost[0].id, id);
        assert_eq!(blocked.lost[0].body.skin, skin);
        assert_eq!(blocked.grains.len(), GRAINS_MAX / 2);

        for step in 0..60 {
            w.step(&Input { aim: Some(face), pitch, attack: step == 0, ..Default::default() });
            if w.events.iter().any(|e| e.kind == crate::Ev::Chip && e.n == Figure::RoofTile as usize as f32) { break; }
        }
        assert!(w.events.iter().any(|e| e.kind == crate::Ev::Chip && e.n == Figure::RoofTile as usize as f32), "a live pick stroke should reach the slab");
        let account = |w: &World| {
            let mut original = [0; Stuff::ALL.len()];
            let mut held = [0; Stuff::ALL.len()];
            let mut loose = [0; Stuff::ALL.len()];
            for s in skin.iter().filter(|s| s.held) { original[s.stuff as usize] += 1; }
            let mut used = vec![false; skin.len()];
            for l in w.lost.iter().filter(|l| l.figure == Figure::RoofTile) {
                for (i, s) in l.body.skin.iter().enumerate().filter(|(_, s)| s.held) {
                    assert!(skin[i].held && skin[i].stuff == s.stuff && !used[i]);
                    used[i] = true;
                    held[s.stuff as usize] += 1;
                }
            }
            for g in w.grains.iter().filter(|g| g.is_rubble()) { loose[g.stuff as usize] += 1; }
            assert!(held.iter().sum::<usize>() > 0 && loose.iter().sum::<usize>() > 0);
            assert_eq!(std::array::from_fn(|i| held[i] + loose[i]), original);
            (held, loose)
        };
        let counts = account(&w);
        let back = World::resume(&w.save_exact()).expect("the pick cut and its loose grains are saved");
        assert_eq!(account(&back), counts);
    }

    #[test]
    fn sustained_roof_falls_keep_their_grains_when_heaps_are_blocked() {
        use crate::tuning::{ether::GRAINS_MAX, shards::{LEAST, MOVING}};
        const RELEASES: usize = 52;
        let slots = plan(Figure::RoofTile).slots.len();
        let (floor, tiles) = (0..8).flat_map(|seed| [(seed, 2), (seed, 3)]).find_map(|(seed, depth)| {
            let f = Floor::generate(seed, depth, Default::default());
            let tiles: Vec<_> = (0..f.tiles.len()).filter(|&i| f.tiles[i] == Tile::Floor && f.flags[i] & (SOLID | OPAQUE) == 0
                && f.room_at[i] >= 0 && f.door_at[i] < 0 && f.deck_over(i).is_none()
                && f.roof_grains(i as i32 % f.w, i as i32 / f.w).is_some_and(|g| {
                    let n = g.iter().flatten().count();
                    n >= LEAST && g.chunks(slots).all(|c| c.iter().flatten().count() >= LEAST)
                        && g.iter().flatten().all(|&s| settles_as(s).is_some_and(|of| of != Stuff::Clay))
                })).take(RELEASES).collect();
            (tiles.len() == RELEASES).then_some((f, tiles))
        }).expect("a generated depth with enough brittle laid roof bays");
        let mut w = World::lab_on(floor);
        w.mobs.clear();
        w.lost.clear();
        w.grains.clear();
        w.sim.heaps.fill(0);

        let width = w.floor.w;
        let mut apron = std::collections::BTreeSet::from_iter(tiles.iter().copied());
        for _ in 0..4 {
            let outer: Vec<_> = apron.iter().flat_map(|&i| w.floor.beside(i)).filter(|&i| {
                w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & (SOLID | OPAQUE) == 0
            }).collect();
            apron.extend(outer);
        }
        for i in apron {
            for at in w.pools.tile(i as i32 % width, i as i32 / width) {
                w.heap_comes(at, Stuff::Clay, 0.125, 0.);
            }
        }
        let stock = Stuff::ALL.map(|s| w.pools.all_of(s));
        let mut expected = [0; Stuff::ALL.len()];
        let (mut peak, mut moving, mut impacts, mut chips) = (0, 0, 0usize, 0);
        let check = |w: &World, expected: &[usize; Stuff::ALL.len()]| {
            let mut found = [0; Stuff::ALL.len()];
            for l in &w.lost { for s in l.body.skin.iter().filter(|s| s.held) { found[s.stuff as usize] += 1; } }
            for g in w.grains.iter().filter(|g| g.stays()) { found[g.stuff as usize] += 1; }
            assert_eq!(found, *expected, "all released grains are still rigid or loose");
            assert_eq!(Stuff::ALL.map(|s| w.pools.all_of(s)), stock, "the covered heaps could not receive the released material");
        };

        for beat in 0..300 {
            if beat % 3 == 0 && let Some(&tile) = tiles.get(beat / 3) {
                let (before, stood) = (w.lost.len(), w.grains.iter().filter(|g| g.stays()).map(|g| g.stuff).collect::<Vec<_>>());
                w.bay_looses(tile, Default::default());
                assert!(w.lost.len() > before);
                // On a full floor the beams under it come down as loose grains at once.
                for g in w.grains.iter().filter(|g| g.stays()) { expected[g.stuff as usize] += 1; }
                for of in stood { expected[of as usize] -= 1; }
                for l in &w.lost[before..] { for s in l.body.skin.iter().filter(|s| s.held) { expected[s.stuff as usize] += 1; } }
            }
            w.events.clear();
            w.sim.beat += 1;
            w.lost_step();
            impacts += w.events.iter().filter(|e| e.kind == crate::Ev::PieceDown).count();
            peak = peak.larger(w.lost.len());
            moving = moving.larger(w.lost.iter().filter(|l| !l.rests).count());
            chips = chips.larger(w.grains.len());
            if beat == RELEASES * 3 || beat == 299 {
                check(&w, &expected);
                w.audit().unwrap();
                let save = w.save_exact();
                let back = World::resume(&save).expect("a floor under demolition load can be saved");
                check(&back, &expected);
                assert_eq!(back.lost.len(), w.lost.len());
                println!("seed {} at step {beat}: {} pieces, {} chips, {} bytes in the save", w.seed, w.lost.len(), w.grains.len(), save.len());
            }
        }
        println!("{RELEASES} releases, {impacts} impacts, peak {peak} retained, {moving} moving, {chips} loose");
        assert!(impacts >= RELEASES && peak > MOST && moving >= MOVING && chips > 0 && chips <= GRAINS_MAX);
    }

}
