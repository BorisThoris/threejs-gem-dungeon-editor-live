//! Ground that is broken through is a hole into the place that truly lies under it. Whoever and whatever is over it falls to where it would fall, and
//! sees and is seen on the way: `links` takes them through. Nobody is set down anywhere.
//!
//! Where a place lies in the world is worked out once, when somebody first comes there or asks what is under them, and is kept from then on
//! (`Links::lies`): what is dug later moves no floor.
//!
//! Between two floors there are two to six tiles of ground. Thin ground is thin because a hollow comes up under it from a room below, whose
//! roof is as thin there: there both go at once. Everywhere else one digs, a tile at a time, and over rock one digs on.

use crate::lie::{Lie, Whole};
use crate::links::Hole;
use crate::map::*;
use crate::places::PlaceId;
use crate::state::*;
use gem_matter::V;
use gem_matter::same::Alike;
use crate::tuning::{FLOORS, building::ROOF_HEARD, ground::WHOLE, lie::CELLS, links::*};
use std::mem::take;

impl World {
    /// Whether ground that gives way in this run opens onto what is under it. Then every place stays as it is left, or there would be nothing there.
    pub fn breaks(&self) -> bool { self.links().breaks }
    /// To be said before the first step. Said again it changes nothing, as a tape does that says it where it began.
    pub fn set_breaks(&mut self, on: bool) {
        if !on || self.breaks() { return; }
        if self.depth == 0 {
            (self.sim.links.breaks, self.ways.stays) = (true, true);
            // Keep the yard and its seed even where there is no safe way down but the stair.
            if !self.links().on() { self.shaft(); }
        } else { *self = self.clone().with_breaks(); }
    }
    /// The same run with that switched on, begun again on the floor it is on.
    pub fn with_breaks(mut self) -> World {
        if self.depth == 0 { self.set_breaks(true); return self; }
        (self.sim.links.breaks, self.ways.stays) = (true, true);
        self.open(Floor::generate(self.seed, self.depth, Options::default()));
        self
    }

    /// Where a floor of this run lies, as it was drawn. Asked of the one that is here before anything is done to it.
    pub(crate) fn lie_found(&mut self, f: &Floor) -> Lie {
        let id = PlaceId::of(f.depth, self.cycle);
        if let Some(l) = self.links().lies.iter().find(|l| l.0 == id) { return l.1; }
        // A deep entrance may skip several floors. Draw each missing level only once, in order.
        let land = Floor::land(self.sky.seed);
        let over: Vec<_> = (1..f.depth).map(|d| Floor::generate(self.seed, d, Options::default())).collect();
        let mut whole = Whole::new(self.seed, &land);
        for g in over.iter().chain(std::iter::once(f)) {
            let at = PlaceId::of(g.depth, self.cycle);
            if let Some((_, l)) = self.links().lies.iter().find(|l| l.0 == at) { whole.puts(*l, g); }
            else { self.sim.links.lies.push((at, whole.hang(g))); }
        }
        self.sim.links.lies.sort_by_key(|l| l.0);
        self.sim.links.bind_floor(&mut self.floor);
        self.links().lie(id)
    }
    /// How far it is down to the roof of what lies under each tile of the place that is here, and to the ground there. Nothing: that is rock.
    pub(crate) fn hollows(&mut self, here: &Floor) -> Vec<Option<(f32, f32)>> {
        let next = Floor::generate(self.seed, here.depth + 1, Options::default());
        let (a, b) = (self.lie_found(here), self.lie_found(&next));
        let ways = next.reachable(false);
        (0..here.tiles.len() as i32).map(|i| {
            let (x, y) = (i % here.w, i / here.w);
            let q = { let o = a.over(x, y); b.under(o.0, o.1) };
            if !next.inside(q.0, q.1) { return None; }
            let j = (q.1 * next.w + q.0) as usize;
            let taken = || next.things.iter().any(|t| !t.gone && t.solid && (t.x as i32, t.y as i32) == q);
            let fits = next.tiles[j] == Tile::Floor && ways[j] && next.door_at[j] < 0 && next.flags[j] & SOLID == 0 && next.room_at[j] >= 0
                && matches!(next.rooms[next.room_at[j] as usize].kind, RoomKind::Normal | RoomKind::Start) && !taken();
            let top = here.ground[i as usize] + (a.nought - b.nought) as f32 / CELLS as f32;
            fits.then(|| (top - next.ceil[j], top - next.ground[j]))
        }).collect()
    }

    /// What once fell out of the hollows under the thin ground of the floor above lies where it came down: so much of it, and where, on this one.
    pub(crate) fn fell_out(&mut self, here: &Floor) -> Vec<(f32, f32, f32)> {
        let up = PlaceId::of(here.depth - 1, self.cycle);
        let b = self.lie_found(here);
        let a = self.links().lie(up);
        let above = if self.floor.place == up { Some(&self.floor) } else { self.asleep.floor(up) };
        let Some(f) = above else { return vec![] };
        let mut all: Vec<(i32, f32, f32, f32, f32)> = vec![];
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Slab && !crate::ground::dug(t)) {
            let o = a.over(t.x as i32, t.y as i32);
            let q = b.under(o.0, o.1);
            if !here.inside(q.0, q.1) { continue; }
            let gap = f.ground[f.idx(t.x, t.y)] + (a.nought - b.nought) as f32 / CELLS as f32 - here.ceil[(q.1 * here.w + q.0) as usize];
            match all.iter_mut().find(|p| p.0 == t.n) { Some(p) => { p.1 += q.0 as f32 + 0.5; p.2 += q.1 as f32 + 0.5; p.3 += gap; p.4 += 1.; } None => all.push((t.n, q.0 as f32 + 0.5, q.1 as f32 + 0.5, gap, 1.)) }
        }
        all.into_iter().map(|(_, x, y, gap, n)| (x / n, y / n, gap.smaller(SPILT))).collect()
    }
    pub(crate) fn heaps_under(&mut self, all: &[(f32, f32, f32)]) {
        for &(x, y, much) in all { self.flow_lays(gem_matter::Stuff::Earth, x, y, much * (crate::tuning::wet::CELLS * crate::tuning::wet::CELLS) as f32, f32::MAX, HEAPED); }
        if !all.is_empty() { self.heaps_rest(); }
    }

    /// The floor below as whoever takes the stair would find it, awake from now on. Says whether there is one.
    pub(crate) fn below_wakes(&mut self) -> bool {
        if !self.breaks() || self.depth >= FLOORS { return false; }
        let to = PlaceId::of(self.depth + 1, self.cycle);
        if self.links().awake().any(|p| p == to) { return true; }
        if let Some(l) = self.asleep.wakes(to) { self.sim.links.awakens(l); return true; }
        // What is known of it already goes along to whoever makes it, and those who are awake stay here meanwhile.
        let (awake, below) = (take(&mut self.sim.links.awake), take(&mut self.sim.below));
        let mut b = self.clone();
        self.sim.links.awake = awake;
        b.sim.below = below;
        b.sim.links.holes.clear();
        b.player.owed = 0;
        if self.depth == 0 { b.ways.by = 0; }
        b.arrives(self.depth, self.depth + 1);
        self.sim.links.lies.clone_from(&b.sim.links.lies);
        let first = b.odds.clone();
        self.sim.links.awakens(b.place_lifts());
        if self.depth == 0 && self.ways.dives == 0 { self.sim.links.first = Some(first.into()); }
        else { self.sim.links.firsts.push((to, first)); }
        true
    }

    /// The top of a room's roof at the bottom of a surface excavation.
    pub(crate) fn surface_sill(&mut self, tile: usize, nearby: crate::links::NearbyFloors<'_>) -> Option<f32> {
        if !self.breaks() || !self.floor.is_country() || self.floor.ceil[tile] < crate::land::SKY { return None; }
        let to = PlaceId::of(1, self.cycle);
        if !self.links().lies.iter().any(|&(p, _)| p == to) {
            let seed = self.seed;
            let land = Floor::land(self.sky.seed);
            let f = if let Some(f) = nearby.floor(to) { f } else { self.below()? };
            let lie = Whole::new(seed, &land).hang(f);
            self.sim.links.lies.push((to, lie));
        }
        let (_, (x, y)) = self.ground_column(tile);
        let lie = self.links().lie(to);
        let next = self.next_down(false);
        let f = match nearby.floor(to).or_else(|| self.existing_floor(next)) {
            Some(f) => f,
            None => self.below()?,
        };
        if !f.inside(x, y) { return None; }
        let i = (y * f.w + x) as usize;
        if f.tiles[i] != Tile::Floor || f.flags[i] & SOLID != 0 || f.door_at[i] >= 0 || crate::picks::shuts(f, i) { return None; }
        Some(f.ceil[i] + lie.nought as f32 / CELLS as f32 + crate::tuning::beds::ROOF as f32 / crate::beds::TILE as f32)
    }

    /// Surface excavation has reached a built roof.
    pub(crate) fn surface_opens(&mut self, tile: usize) -> bool {
        if self.sim.nobody {
            self.sim.surface_openings.push(tile);
            return true;
        }
        self.open_surface_shaft(tile)
    }

    pub(crate) fn open_surface_shaft(&mut self, tile: usize) -> bool {
        let (x, y) = ((tile % self.floor.w as usize) as f32 + 0.5, (tile / self.floor.w as usize) as f32 + 0.5);
        if self.links().hole_at(self.floor.place, x, y) { return false; }
        let Some(sill) = self.surface_sill(tile, Default::default()) else { return false };
        if self.floor.bed(tile) - sill >= gem_matter::GRAIN / 4. { return false; }
        if !self.opens_up(tile, false) { return false; }
        self.emit(Ev::GroundGives, x, y, 0.);
        self.noise(x, y, ROOF_HEARD, true);
        true
    }
    /// For whoever opens a floor, with whatever: these tiles of the place that is here are open from now on, with all that stood and lay on them, onto
    /// what truly lies under them. `through`: the way down is dug already, as under a hatch, so it is open however deep; without it a tile
    /// that has more than a floor's worth of rock under it is a pit, and one digs on: asked again, it is that much deeper, or open. How many of them are holes now. None where this run's
    /// floors do not break, and then nothing has changed.
    pub(crate) fn floor_opens(&mut self, tiles: &[usize], through: bool) -> usize {
        if !self.breaks() || self.depth == 0 || self.over_the_gap() { return 0; }
        let mut open = 0;
        for &tile in tiles {
            let (x, y) = ((tile as i32 % self.floor.w) as f32 + 0.5, (tile as i32 / self.floor.w) as f32 + 0.5);
            if !self.floor.tiles[tile].open() || self.links().hole_at(self.floor.place, x, y) { continue; }
            if self.opens_up(tile, through) { open += 1; } else { self.floor.tall = true; self.floor.sink(tile, WHOLE); }
            self.sim.dirty = true;
            self.emit(Ev::GroundGives, x, y, 0.);
            self.noise(x, y, ROOF_HEARD, true);
        }
        open
    }
    /// Where the place that is here lies among all the others. Nothing until somebody has asked what is under it.
    pub fn lie_here(&self) -> Option<Lie> { self.links().lies.iter().find(|l| l.0 == self.floor.place).map(|l| l.1) }
    /// The world column and the tile it meets on the next floor. The two floor plans
    /// have different origins. Inspecting the rock and breaking through must agree.
    pub(crate) fn ground_column(&self, tile: usize) -> ((i32, i32), (i32, i32)) {
        let local = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        if !self.breaks() { return (local, local); }
        let world = self.links().lie(self.floor.place).over(local.0, local.1);
        let below = self.links().lie(PlaceId::of(self.depth + 1, self.cycle));
        (world, below.under(world.0, world.1))
    }
    /// The ground of a tile gives way. If something is open right under it, or so close that the rest goes along, there is a hole from now on; if not, it
    /// is a pit, and what is at the bottom of that is rock. Thin ground has a hollow under it, however deep.
    fn opens_up(&mut self, tile: usize, hollow: bool) -> bool {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        if !self.below_wakes() { return false; }
        let (from, to) = (self.floor.place, PlaceId::of(self.depth + 1, self.cycle));
        let (a, b) = (self.links().lie(from), self.links().lie(to));
        let (o, q) = self.ground_column(tile);
        let ground = self.floor.ground[tile] + a.nought as f32 / CELLS as f32;
        let roof = self.place_within(to, |w| w.floor.inside(q.0, q.1).then(|| (q.1 * w.floor.w + q.0) as usize).filter(|j| w.floor.tiles[*j].open() && !crate::picks::shuts(&w.floor, *j)).map(|j| w.floor.ceil[j])).flatten();
        let Some(roof) = roof.map(|r| r + b.nought as f32 / CELLS as f32).filter(|r| hollow || ground - r <= WHOLE + 0.15) else { return false };
        // One is through half way between the two.
        let at = ((ground + roof) * 0.5 * CELLS as f32).floor() as i32;
        let high = at as f32 / CELLS as f32;
        let top = self.floor.ground[tile];
        let laid = (!self.floor.is_country()).then(|| self.floor.paving_in_tile(x, y));
        self.floor.tall = true;
        self.floor.ground[tile] = high - a.nought as f32 / CELLS as f32 - WELL;
        self.floor.opened.push(tile);
        self.sim.dirty = true;
        if let Some(laid) = laid {
            self.paving_falls(tile, top, &laid);
        } else {
            // The soil above the bay already went into spoil. Keep the shaft's lip separate from the surrounding slopes.
            self.floor.soil[tile] = crate::land::Soil::Built;
        }
        self.sim.links.holes.push(Hole { over: from, under: to, x: o.0, y: o.1, w: 1, h: 1, at });
        self.sim.links.bind_floor(&mut self.floor);
        self.place_within(to, |w| {
            w.roof_breaks(q, high - b.nought as f32 / CELLS as f32 + OPEN);
            w.sim.links.bind_floor(&mut w.floor);
        });
        self.brink_goes(tile, top - self.floor.ground[tile]);
        true
    }
    /// What stood or lay there goes along: what stands breaks up, and what somebody may pick up falls from where it lay, `deep` over what is under it
    /// now, and through the hole as everything does.
    fn brink_goes(&mut self, tile: usize, deep: f32) {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let (mx, my) = (x as f32 + 0.5, y as f32 + 0.5);
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.gone || is_hung(t.kind) || self.floor.idx(t.x, t.y) != tile { continue; }
            let (kind, x, y, solid) = (t.kind, t.x, t.y, t.solid);
            if solid { if is_breakable(kind) { self.smash(i); } else { self.floor.things[i].gone = true; self.unblock(x, y); } continue; }
            // What is on its way already falls by itself.
            if self.goes(i) { continue; }
            if !crate::ground::portable(kind) { self.floor.things[i].gone = true; continue; }
            let lay = self.goods_lie(i).map_or(0., |(_, at, _)| at.2);
            // The collapsing surface tips loose goods into the opening.
            let v = V(mx - x, my - y, 0.) * 3.;
            self.goods_sent(i, deep + lay, v, V(1.3, 0.4, 0.9));
        }
        self.fires.retain(|f| (f.x, f.y) != (x, y));
    }
    /// And so it looks from below: stone comes down, and there is a shaft where it was.
    fn roof_breaks(&mut self, (x, y): (i32, i32), high: f32) {
        let tile = (y * self.floor.w + x) as usize;
        let (mx, my, top) = (x as f32 + 0.5, y as f32 + 0.5, self.floor.ceil[tile]);
        self.floor.tall = true;
        // A piece counts its height from the ground it is over.
        if !self.building.fallen.contains(&tile) { self.slab_falls(mx, my, top - self.floor.ground[tile], tile); }
        self.bay_out(tile);
        self.floor.ceil[tile] = high;
        self.floor.opened.push(tile);
        self.sim.dirty = true;
        self.emit(Ev::RoofFall, mx, my, 1.);
        self.noise(mx, my, ROOF_HEARD, false);
    }
    /// For looking and testing: a real first floor, of the next run whose first floor has thin ground, two steps in front of that.
    pub fn lab_breaks(seed: u32) -> World {
        (seed..seed + 64).find_map(|s| {
            let mut w = World::new(s, crate::data::Delver::ALL[0]).with_breaks();
            let of: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).collect();
            let bare = |w: &World, x: f32, y: f32| { let i = w.floor.idx(x, y); !w.sim.walk[i] && !w.floor.things.iter().any(|t| !t.gone && w.floor.idx(t.x, t.y) == i) };
            let (x, y, d) = of.iter().flat_map(|t| [-1., 1.].map(|d| (t.0, t.1, d))).find(|(x, y, d)| (1..3).all(|k| bare(&w, x + d * k as f32, *y)))?;
            w.sets_down(x + d * 2., y);
            w.player.face = if d < 0. { 0. } else { std::f32::consts::PI };
            Some(w)
        }).expect("some first floor has thin ground")
    }
    /// The door that was not paid is owed below, as after any other way past it: told where one comes through, for the first time.
    pub(crate) fn owes_below(&mut self, toll: i32) {
        if self.toll > self.floor.toll { return; }
        let p = &mut self.player;
        p.owed = if self.sim.falls_free { 0 } else { toll.smaller(self.floor.free_gems + p.gems - self.floor.toll).max(0) };
        self.slate_follows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_matter::Stuff;
    use gem_matter::same::Same;
    fn surface_with_room() -> (World, usize, (i32, i32), f32) {
        let mut w = World::above(crate::land::LAND, crate::Delver::ALL[0]);
        w.set_breaks(true);
        let to = PlaceId::of(1, w.cycle);
        let lie = w.links().lie(to);
        let lower = &w.links().awake.iter().find(|l| l.floor.place == to).expect("a generated floor below").floor;
        let (tile, below, roof) = (0..w.floor.tiles.len()).find_map(|i| {
            let f = &w.floor;
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let (a, b) = lie.under(x, y);
            if !lower.inside(a, b) || !f.slopes(i) || f.ceil[i] < crate::land::SKY
                || f.flags[i] & SOLID != 0 || f.deck_over(i).is_some()
                || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)
                || f.beside(i).filter(|&j| f.tiles[j] == Tile::Floor && f.flags[j] & SOLID == 0).count() < 3 { return None; }
            let j = (b * lower.w + a) as usize;
            let roof = lower.ceil[j] + lie.nought as f32 / CELLS as f32;
            (lower.tiles[j] == Tile::Floor && lower.room_at[j] >= 0 && !crate::picks::shuts(lower, j)
                && lower.door_at[j] < 0 && lower.flags[j] & SOLID == 0 && (1.2..=3.0).contains(&(f.ground[i] - roof)))
                .then_some((i, (a, b), roof))
        }).expect("a natural patch above a generated room");
        (w, tile, below, roof)
    }

    #[test]
    fn a_surface_cut_reaches_the_room_it_was_dug_over() {
        let (w, tile, (a, b), roof) = surface_with_room();
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let to = PlaceId::of(1, w.cycle);
        let lie = w.links().lie(to);
        let from = w.floor.place;
        let before = w.floor.ground[tile];
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let mut unvisited = w.clone();
        unvisited.sim.links = Default::default();
        unvisited.sim.links.breaks = true;
        for mut w in [w, unvisited] {
            let old_holes = w.links().holes.len();
            assert_eq!(w.soil_bitten(tile, 0.5, Default::default()), None);
            assert_eq!(w.links().holes.len(), old_holes, "a shallow cut stays a pit");
            for _ in 0..10 {
                if w.links().hole_at(from, px, py) { break; }
                assert_eq!(w.soil_bitten(tile, 0.5, Default::default()), None);
            }
            let hole = *w.links().holes.iter().find(|h| (h.over, h.x, h.y) == (from, x, y))
                .unwrap_or_else(|| panic!("no shaft after digging from {before} to {} over a roof at {roof}", w.floor.ground[tile]));
            assert_eq!((hole.under, hole.w, hole.h), (to, 1, 1));
            assert_eq!(w.links().lie(to), lie);
            assert!(w.floor.ground[tile] < roof);
            assert!(w.lost.iter().all(|l| l.figure != gem_matter::Figure::Slab), "the excavated soil became spoil");
            assert_eq!(w.place_within(to, |w| w.roof_holes().contains(&((b * w.floor.w + a) as usize))), Some(true));
            let mut w = World::resume(&w.save_exact()).expect("the new shaft is saved");
            assert!(w.links().holes.contains(&hole));
            (w.player.x, w.player.y, w.player.z) = (px, py, roof + 0.5);
            (w.player.px, w.player.py, w.player.pz) = (px, py, roof + 0.5);
            for _ in 0..180 {
                w.step(&Input::default());
                if w.depth == 1 { break; }
            }
            assert_eq!(w.floor.place, to, "the player actually descends through the cut");
        }
    }

    #[test]
    fn a_spring_drains_into_a_new_surface_shaft() {
        let (mut w, tile, (a, b), _) = surface_with_room();
        let from = w.floor.place;
        let to = PlaceId::of(1, w.cycle);
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        for _ in 0..10 {
            if w.links().hole_at(from, px, py) { break; }
            assert_eq!(w.soil_bitten(tile, 0.5, Default::default()), None);
        }
        assert!(w.links().hole_at(from, px, py));
        let source = w.floor.beside(tile).find(|&j| w.floor.tiles[j] == Tile::Floor && w.floor.flags[j] & SOLID == 0).unwrap();
        let (sx, sy) = (source as i32 % w.floor.w, source as i32 / w.floor.w);
        w.floor.springs = vec![crate::stream::Spring { x: sx, y: sy, wide: 1, high: None, deep: 0.20 }];
        w.stream_look();
        w.sets_down(sx as f32 + 0.5, sy as f32 + 0.5);
        let shaft_foot = |x: f32, y: f32| (x - a as f32 - 0.5).abs() < 1.5 && (y - b as f32 - 0.5).abs() < 1.5;
        let liquid = |w: &mut World, stuff| w.place_within(to, |w| {
            let pooled = if stuff == Stuff::Oil {
                // The rest of the generated floor can have its own oil and leaking lamps.
                w.pools.cells.iter().filter(|c| {
                    let (x, y) = w.pools.spot(c.at);
                    shaft_foot(x, y)
                }).map(|c| {
                    (if c.stuff == stuff { c.deep } else { 0. }) + c.under.filter(|(s, _)| *s == stuff).map_or(0., |(_, deep)| deep)
                }).sum()
            } else { w.pools.all_of(stuff) };
            let flying = w.grains.iter().filter(|g| g.stuff == stuff && (stuff != Stuff::Oil || shaft_foot(g.x, g.y))).count() as f32 * crate::tuning::wet::DROP;
            (pooled, flying)
        }).expect("the floor below the shaft is awake");
        let (water, drops) = liquid(&mut w, Stuff::Water);
        let before = water + drops;
        let (oil_below, oil_drops_below) = liquid(&mut w, Stuff::Oil);
        assert_eq!((oil_below, oil_drops_below), (0., 0.));
        let oil = 1.37;
        w.pour(Stuff::Oil, sx as f32 + 0.5, sy as f32 + 0.5, oil);
        assert!(w.streams.adrift.iter().any(|a| a.stuff == Stuff::Oil));
        w.place_within(to, |w| w.air_add(Stuff::Ash, a as f32 + 0.5, b as f32 + 0.5, 0.9)).unwrap();
        let mut back = World::resume(&w.save_exact()).expect("the spring and the shaft were saved");
        for world in [&mut w, &mut back] {
            assert!(world.streams.at(&world.floor, px, py).is_some_and(|r| r.to.is_none()), "the course ends at the shaft");
            assert!(!world.streams.falls.iter().any(|fall| {
                ((fall.x + fall.dir.0 * 0.5).floor() as i32, (fall.y + fall.dir.1 * 0.5).floor() as i32) == (x, y)
            }), "the spring is falling to a fake landing on the surface");
            let (mut most, mut oil_pool, mut smoke) = (before, 0f32, 0f32);
            for _ in 0..180 {
                world.step(&Input::default());
                let (water, drops) = liquid(world, Stuff::Water);
                most = most.larger(water + drops);
                let (pooled, flying) = liquid(world, Stuff::Oil);
                assert!(pooled + flying <= oil + 1e-4, "oil was duplicated: {pooled} + {flying}");
                oil_pool = oil_pool.larger(pooled);
                if world.floor.place == from { smoke = smoke.larger(world.air_of(Stuff::Ash, px, py)); }
            }
            assert!(most > before + 2., "the stream itself reaches the room below: {before} to {most}");
            assert!(smoke > 0.02, "air from the room rises out of the shaft: {smoke}");
            assert!(oil_pool > 0.8, "most of the oil settles as usable liquid below: {oil_pool}");
        }
    }

    #[test]
    fn a_bomb_leaves_the_hand_above_a_dug_shaft_and_bursts_below() {
        let (mut w, tile, (a, b), roof) = surface_with_room();
        let from = w.floor.place;
        let to = PlaceId::of(1, w.cycle);
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let spot = (x as f32 + 0.5, y as f32 + 0.5);
        for _ in 0..10 {
            if w.links().hole_at(from, spot.0, spot.1) { break; }
            assert_eq!(w.soil_bitten(tile, 0.5, Default::default()), None);
        }
        let sight = w.sights().into_iter().find(|s| s.to == to && s.down).expect("the generated room is visible from above");
        assert!(sight.open.contains(&([x as f32, y as f32, 1., 1.], roof)));
        let neighbor = w.floor.beside(tile).find(|&j| w.floor.tiles[j] == Tile::Floor && w.floor.flags[j] & SOLID == 0).unwrap();
        let (dx, dy) = (x - neighbor as i32 % w.floor.w, y - neighbor as i32 / w.floor.w);
        w.sets_down(spot.0 - dx as f32 * 0.68, spot.1 - dy as f32 * 0.68);
        w.player.face = (dy as f32).arctangent2(dx as f32);
        w.sim.pitch = -1.3;
        let item = crate::data::Item::Bomb;
        w.player.put_in(item);
        let slot = w.player.find(item).unwrap();
        let hand = w.player.z + crate::tuning::tossing::HIGH;
        assert!(w.throw_shown(slot, 1).iter().filter(|g| w.links().hole_at(from, g.x, g.y))
            .all(|g| g.h + w.floor.ground_at(g.x, g.y) >= roof),
            "the preview ends at the opening instead of marking an impact on the placeholder ground");
        assert!(w.throw_item(slot, 1).is_empty());
        let id = w.floor.things.iter().find(|t| crate::tossing::thrown_bomb(t) && t.on && !t.gone).unwrap().id;
        let release = w.lost.iter().find(|l| l.goods() == Some(id)).unwrap().at;
        assert_eq!((release.0.floor() as i32, release.1.floor() as i32), (x, y), "the hand extends over the opening");
        let absolute = w.floor.ground_at(release.0, release.1) + release.2;
        assert!((absolute - hand).abs() < 1e-4, "the release jumped from hand height {hand} to {absolute}");

        let mut w = World::resume(&w.save_exact()).expect("the flight and opening are saved");
        let before = w.place_within(to, |w| w.floor.ground.clone()).unwrap();
        let mut arrived = false;
        let mut burst = false;
        for _ in 0..240 {
            w.step(&Input::default());
            assert_eq!(w.floor.place, from, "the thrower remains above");
            arrived |= w.place_within(to, |w| w.floor.things.iter().any(|t| crate::tossing::thrown_bomb(t) && !t.gone && t.on)).unwrap();
            burst = w.links().beyond.iter().any(|(place, e)| *place == to && e.kind == crate::Ev::Boom &&
                (e.x - a as f32 - 0.5).abs() < 2. && (e.y - b as f32 - 0.5).abs() < 2.);
            if burst { break; }
        }
        assert!(arrived && burst, "the armed bomb must cross and detonate in the generated room");
        let changed = w.place_within(to, |w| {
            (b - 2..=b + 2).flat_map(|y| (a - 2..=a + 2).map(move |x| (x, y))).filter(|&(x, y)| w.floor.inside(x, y))
                .any(|(x, y)| { let i = (y * w.floor.w + x) as usize; w.floor.ground[i] < before[i] })
        }).unwrap();
        assert!(changed, "the detonation excavates the generated ground below");
    }

    #[test]
    fn an_offscreen_bomb_can_open_the_last_of_a_surface_cut() {
        let (mut w, tile, (a, b), roof) = surface_with_room();
        let sill = w.surface_sill(tile, Default::default()).unwrap();
        // Start with a nearly completed excavation and clear spoil space for the actual blast.
        let bed = sill + 0.08;
        w.floor.sink(tile, w.floor.bed(tile) - bed);
        let source = w.floor.place;
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let spot = (x as f32 + 0.5, y as f32 + 0.5);
        assert!(!w.links().hole_at(source, spot.0, spot.1));
        w.lab_under();
        let below = w.floor.place;
        let existing = w.links().holes[0];
        let (bx, by) = w.links().lie(below).under(existing.x, existing.y);
        w.sets_down(bx as f32 + 0.5, by as f32 + 0.5);
        w.phase = Phase::Play;
        w.place_within(source, |w| {
            for b in y - 3..=y + 3 { for a in x - 3..=x + 3 {
                w.pools.drain(a, b, f32::MAX, |s| gem_matter::bank::rests(s).is_some());
            } }
            w.lab_bomb(spot.0, spot.1);
            w.floor.things.last_mut().unwrap().t = crate::tuning::DT * 0.5;
        }).expect("the surface stays awake");
        let old_holes = w.links().holes.len();
        for _ in 0..60 {
            w.step(&Input::default());
            if w.links().holes.len() > old_holes { break; }
        }
        assert_eq!(w.floor.place, below, "the player stayed below");
        let (after, spent, soil) = w.place_within(source, |w| {
            let spent = w.floor.things.iter().any(|t| t.kind == ThingKind::Bomb && t.x == spot.0 && t.y == spot.1 && t.gone);
            (w.floor.bed(tile), spent, (w.floor.tile(spot.0, spot.1), w.soil_bed(tile), w.pools.at(spot.0, spot.1)))
        }).expect("the blasted surface is awake");
        assert!(spent, "the bomb detonated offscreen");
        let hole = *w.links().holes.iter().find(|h| (h.over, h.x, h.y) == (source, x, y))
            .unwrap_or_else(|| panic!("no shaft after the blast lowered {bed} to {after}, with roof at {roof}, soil {soil:?}"));
        assert_eq!(hole.under, below);
        assert_eq!(hole.at as f32 / CELLS as f32, roof);
        assert!(w.roof_holes().contains(&((b * w.floor.w + a) as usize)));
        let count = w.links().holes.len();
        w.place_within(source, |w| w.surface_opens(tile)).unwrap();
        assert_eq!(w.links().holes.len(), count, "a second request leaves one opening");
        let back = World::resume(&w.save_exact()).expect("both places are saved");
        assert!(back.links().holes.contains(&hole), "the new shaft survives reloading");
    }

    /// The ground has gone and somebody takes the stair all the same: it is the first time they are there, as if there were no hole, and not a second one
    /// when they fall there later.
    #[test]
    fn whoever_takes_the_stair_beside_a_hole_begins_that_floor_once() {
        let begun = World::lab_breaks(0);
        let (mut by, mut hole) = (begun.clone(), begun);
        let tile = hole.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| hole.floor.idx(t.x, t.y)).unwrap();
        assert_eq!(hole.floor_opens(&[tile], true), 1);
        assert_eq!(hole.links().firsts.len(), 1);
        for w in [&mut by, &mut hole] { w.lab_goes(2); assert_eq!(w.depth, 2); }
        assert!(hole.links().firsts.is_empty(), "it has been told");
        let told = |w: &World| { let mut o = crate::pack::Out::default(); crate::pack::Pack::put(&w.odds, &mut o); (o.0, w.player.keys, w.player.kits, w.player.ill.to_bits(), w.player.owed) };
        assert!(told(&by) == told(&hole), "the same beginning by the stair, hole or no hole");
    }
    #[test]
    fn falling_floor_keeps_its_generated_material() {
        let mut w = World::lab_breaks(0);
        let (x, y) = w.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).unwrap();
        let tile = w.floor.idx(x, y);
        let top = w.floor.ground[tile];
        let laid = w.floor.stands_in([x.floor(), y.floor(), top - 0.3], [x.floor() + 1., y.floor() + 1., top], true);
        let drops = w.lost.len();
        assert_eq!(w.floor_opens(&[tile], true), 1);
        let slab = w.lost[drops..].iter().find(|l| l.figure == gem_matter::Figure::Slab).expect("a floor slab fell");
        let plan = gem_matter::plan(slab.figure);
        let mut count = 0;
        for i in crate::shards::held(&slab.body) {
            let slot = &plan.slots[i];
            let V(x, y, z) = slab.parts[slot.part as usize].put(slot.at);
            let ground = w.floor.ground_at(slab.at.0, slab.at.1);
            let piece = laid.at([x, y, z + ground]).expect("the falling grain came from the floor's old volume");
            assert_eq!(slab.body.skin[i].stuff, piece.of, "the grain keeps its material");
            count += 1;
        }
        assert!(count > 0);
        let back = World::resume(&w.save_exact()).unwrap();
        let after = back.lost.iter().find(|l| l.id == slab.id).expect("the debris is saved");
        assert!(crate::shards::held(&after.body).eq(crate::shards::held(&slab.body)));
        assert!(crate::shards::held(&slab.body).all(|i| after.body.skin[i].stuff == slab.body.skin[i].stuff));
    }
    #[test]
    fn a_generated_shaft_has_no_floor_or_ceiling_across_it() {
        let mut w = World::lab_breaks(0);
        let (x, y) = w.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).unwrap();
        let i = w.floor.idx(x, y);
        let before = w.floor.bed(i) - 0.05;
        assert!(w.floor.stands_at([x, y, before]).is_some(), "there is a floor before it breaks");
        assert_eq!(w.floor_opens(&[i], true), 1);
        let hole = w.links().holes.iter().find(|h| h.over == w.floor.place).unwrap();
        let below = hole.under;
        let (a, b) = w.links().lie(below).under(hole.x, hole.y);
        let above_is_open = |w: &World| {
            let z = w.floor.bed(i) - 0.05;
            assert!(w.floor.stands_at([x, y, z]).is_none(), "the shaft must not have a second floor at its transfer depth");
            let all = w.floor.stands_in([x - 0.1, y - 0.1, z - 0.1], [x + 0.1, y + 0.1, before + 0.1], true);
            assert!(all.pieces.is_empty(), "a volume survey must see the same opening");
        };
        let below_is_open = |w: &mut World| {
            let (x, y) = (a as f32 + 0.5, b as f32 + 0.5);
            let z = w.floor.ceil_at(x, y);
            assert!(w.floor.stands_at([x, y, z + 0.05]).is_none(), "the shaft must not acquire a second ceiling");
            assert!(w.floor.stands_in([x - 0.1, y - 0.1, z - 0.1], [x + 0.1, y + 0.1, z + 0.15], true).pieces.is_empty());
        };
        above_is_open(&w);
        assert_eq!(w.place_within(below, below_is_open), Some(()));
        let mut back = World::resume(&w.save_exact()).unwrap();
        above_is_open(&back);
        assert_eq!(back.place_within(below, below_is_open), Some(()));
    }
    /// Whoever opens a floor asks one function. Where a room lies under it, it is open after so many times as there is rock between, or at once if the way
    /// was dug before; where none does it is a pit and stays one. What lay there is below, once.
    #[test]
    fn a_floor_opens_onto_what_is_under_it_and_nowhere_else() {
        for through in [true, false] {
            let mut w = World::lab_breaks(0);
            w.mobs.clear();
            let here = w.floor.clone();
            let me = here.idx(w.player.x, w.player.y);
            let bare = |t: &usize| { let (x, y) = ((*t as i32 % here.w) as f32 + 0.5, (*t as i32 / here.w) as f32 + 0.5); here.tiles[*t] == Tile::Floor && here.door_at[*t] < 0 && me != *t && !here.things.iter().any(|k| here.idx(k.x, k.y) == *t && !k.gone) && here.room_of(x, y) >= 0 };
            let to = PlaceId::of(w.depth + 1, w.cycle);
            assert!(w.below_wakes());
            let (a, b) = (w.lie_here().expect("it is asked for"), w.links().lie(to));
            let open: Vec<(usize, bool)> = (0..here.tiles.len()).filter(bare).map(|t| {
                let o = a.over(t as i32 % here.w, t as i32 / here.w);
                let q = b.under(o.0, o.1);
                (t, w.links().awake.iter().find(|l| l.floor.place == to).is_some_and(|l| l.floor.inside(q.0, q.1) && l.floor.tiles[(q.1 * l.floor.w + q.0) as usize].open()))
            }).collect();
            for under in [true, false] {
                // Somebody stands beside it: what goes on at a hole that nobody is near waits until somebody is.
                let beside = |t: usize| [t - 1, t + 1].into_iter().find(|k| open.iter().any(|o| o.0 == *k));
                let Some((tile, by)) = open.iter().filter(|o| o.1 == under).find_map(|o| Some((o.0, beside(o.0)?))) else { panic!("this floor has none where that is {under}") };
                w.sets_down((by as i32 % here.w) as f32 + 0.5, (by as i32 / here.w) as f32 + 0.5);
                let (x, y) = ((tile as i32 % here.w) as f32 + 0.5, (tile as i32 / here.w) as f32 + 0.5);
                let gem = w.floor.add_thing(ThingKind::Gem, x, y, here.room_of(x, y).max(0) as usize).id;
                let gems = |w: &mut World, id: PlaceId| w.place_within(id, |w| w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem && !t.gone).count()).unwrap();
                let from = w.floor.place;
                let (above, below) = (gems(&mut w, from), gems(&mut w, to));
                let mut last = w.floor.ground[tile];
                let times = (1..=if under { 12 } else { 6 }).find(|_| {
                    let open = w.floor_opens(&[tile], through) == 1;
                    assert!(w.floor.ground[tile] < last, "it is lower each time");
                    last = w.floor.ground[tile];
                    open
                });
                assert_eq!(times.is_some(), under, "{times:?} times, and a room under it: {under}");
                assert!(!through || !under || times == Some(1), "a way that is dug is open at once: {times:?}");
                // It falls there as everything does, and is in one of the two in every step.
                for _ in 0..60 { if !under || gems(&mut w, to) > below { break; } w.step(&Input::default()); assert_eq!(gems(&mut w, from) + gems(&mut w, to), above + below); }
                assert_eq!((gems(&mut w, from), gems(&mut w, to)), if under { (above - 1, below + 1) } else { (above, below) }, "gem {gem}");
                if under { assert_eq!(w.floor_opens(&[tile], through), 0, "what is open is not opened again"); }
                // The roof under it is out like any other: it bears nothing, and what is left beside it lies as it was built.
                if under {
                    let q = { let o = a.over(tile as i32 % here.w, tile as i32 / here.w); b.under(o.0, o.1) };
                    w.place_within(to, |w| { let i = (q.1 * w.floor.w + q.0) as usize; assert!(w.building.fallen.contains(&i) && w.floor.roof_was(i) < w.floor.ceil[i]); });
                }
                println!("through {through}, a room under it {under}: open after {times:?}");
                for _ in 0..30 { w.step(&Input::default()); }
                for id in [from, to] { assert_eq!(w.place_within(id, |w| w.audit()), Some(Ok(()))); }
            }
        }
        // Where floors do not break nothing happens at all.
        let mut w = World::new(3, crate::data::Delver::ALL[0]);
        let (tile, was) = (w.floor.idx(w.player.x, w.player.y), w.floor.ground.clone());
        assert_eq!(w.floor_opens(&[tile], true), 0);
        assert!(w.floor.ground == was && !w.links().on());
    }
}
