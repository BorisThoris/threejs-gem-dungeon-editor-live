//! Rooms made of something (`crate::made`): which of the plain rooms with sleepers in them get to be one, and what is put
//! there. The sleepers are the ones the floor had, so nobody is added. A room that will not take it is left as it was.

mod plan;
mod still;
mod sump;
mod caldera;
mod icehouse;
mod cellar;
mod machine;
mod gullet;
mod adrift;
mod reliquary;

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::made::{Lie, Made, Making};
use crate::tuning::made as own;
use gem_matter::Stuff;

type At = (i32, i32);
/// What lies there, and which of the floor's spawns wears its armour.
type Filled = Option<(Vec<Lie>, Option<usize>)>;
/// Everything a try may change.
struct Was { flags: Vec<u8>, tiles: Vec<Tile>, taken: Vec<bool>, trap: Vec<bool>, things: usize, lit: Vec<usize> }

impl Dresser<'_> {
    pub(super) fn stock(&mut self) {
        // What comes after this rolls as if it had never been.
        let after = self.rng.clone();
        let lair = self.p.f.spawns.iter().find(|m| m.kind == MobKind::Warden).map(|m| m.room);
        let mut rooms: Vec<usize> = (0..self.p.f.rooms.len()).filter(|&r| self.kind(r) == Normal && self.p.nodes[r].dist >= own::FROM && Some(r) != lair && self.floor(r).len() >= own::ROOMY && self.beds(r).len() > 1).collect();
        self.rng.shuffle(&mut rooms);
        // Where the ground is most like something, somebody will have made something of it; what goes in fewest places has first pick.
        let like = |r: usize| Made::ALL.iter().map(|m| self.p.f.nature_suits(r, crate::nature::made_wants(*m)) * (1. + 2. * m.rare())).fold(0., Alike::larger);
        let mut likes: Vec<(f32, usize)> = rooms.iter().map(|&r| (like(r), r)).collect();
        for l in &mut likes { l.0 += self.rng.unit() * crate::tuning::nature::PLAIN; }
        likes.sort_by(|a, b| b.0.against(&a.0));
        rooms = likes.into_iter().map(|l| l.1).collect();
        // Water that is there already is as much in the way of dry feet as anything put down now.
        let trap = self.trap.clone();
        for i in 0..self.trap.len() { self.trap[i] |= self.p.f.tiles[i] == Tile::Water; }
        for r in rooms {
            if self.p.f.made.len() >= own::MOST[self.depth.clamp(1, 3) as usize - 1] { break; }
            let biome = self.p.f.rooms[r].biome;
            let mut order: Vec<(f32, Made)> = vec![];
            for m in crate::plans::may() { if self.p.f.made.iter().all(|o| o.what != m) { let die = if matches!(m, Made::Caldera | Made::Icehouse | Made::Gullet | Made::Adrift | Made::Cellar | Made::Machine) || crate::plans::of(m).is_some() { self.own_die(r, m) } else { self.rng.unit() }; order.push((die + if m.suits(biome) { 0.45 } else { 0. } + m.rare(), m)); } }
            for o in &mut order { o.0 += self.p.f.nature_suits(r, crate::nature::made_wants(o.1)) * crate::tuning::nature::FILLS; }
            order.sort_by(|a, b| b.0.against(&a.0));
            for (_, what) in order {
                let dice = self.rng.clone();
                if let Some((lies, smith)) = self.attempt(|s| s.fill(r, what).filter(|_| s.served(r))) { self.p.f.made.push(Making { what, room: r, lies, smith }); break; }
                if matches!(what, Made::Caldera | Made::Icehouse | Made::Gullet | Made::Adrift | Made::Cellar | Made::Machine) || crate::plans::of(what).is_some() { self.rng = dice; }
            }
        }
        // Slag stays one; water that was none is none again.
        for i in 0..trap.len() { if self.p.f.tiles[i] == Tile::Water { self.trap[i] = trap[i]; } }
        self.odd_jars();
        self.rng = after;
    }
    /// A room out of a sheet brings its own die, so that one more of them is no other floor for any seed that does not get it.
    fn own_die(&self, r: usize, m: Made) -> f32 { crate::rng::Rng::named(self.p.f.seed ^ (r as u32) << 16 ^ self.depth, m.name()).unit() }
    /// Does it, or leaves everything as it was.
    fn attempt<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let fires = |s: &Self| s.p.f.things.iter().filter(|t| t.kind == Brazier && t.on).map(|t| t.id).collect();
        let was = Was { flags: self.p.f.flags.clone(), tiles: self.p.f.tiles.clone(), taken: self.taken.clone(), trap: self.trap.clone(), things: self.p.f.things.len(), lit: fires(self) };
        let done = f(self);
        if done.is_none() {
            self.p.f.things.truncate(was.things);
            for t in self.p.f.things.iter_mut().filter(|t| t.kind == Brazier) { t.on = was.lit.contains(&t.id); }
            (self.p.f.flags, self.p.f.tiles, self.taken, self.trap) = (was.flags, was.tiles, was.taken, was.trap);
        }
        done
    }

    /// Sleepers: which spawn each is, and where it lies.
    fn beds(&self, r: usize) -> Vec<(usize, At)> { self.p.f.spawns.iter().enumerate().filter(|(_, m)| m.room == r && m.kind == MobKind::Bonehand).map(|(i, m)| (i, (m.x as i32, m.y as i32))).collect() }
    /// How far a tile is from the nearest sleeper.
    fn abed(&self, r: usize, x: i32, y: i32) -> f32 { self.beds(r).iter().map(|b| apart(b.1, (x, y))).fold(99., Alike::smaller) }
    fn nearest_bed(&self, r: usize, at: At) -> Option<usize> { self.beds(r).into_iter().min_by(|a, b| apart(a.1, at).against(&apart(b.1, at))).map(|b| b.0) }
    /// Free floor at least `door` tiles from any door, best first.
    fn spots(&mut self, r: usize, door: i32, score: impl Fn(&Self, i32, i32) -> f32) -> Vec<At> {
        let mut all: Vec<(f32, At)> = vec![];
        for (x, y) in self.floor(r) { if self.free(r, x, y) && self.door2(r, x, y) >= door * door { let s = score(self, x, y) + self.rng.unit(); all.push((s, (x, y))); } }
        all.sort_by(|a, b| b.0.against(&a.0));
        all.into_iter().map(|a| a.1).take(40).collect()
    }
    /// Puts a thing down and says which it is. All of it leaves room to run past.
    fn stand(&mut self, r: usize, kind: ThingKind, (x, y): At) -> Option<usize> { (self.roomy(x, y) && self.try_put(r, kind, x, y)).then(|| self.p.f.things.len() - 1) }
    /// The first of `at` where it can stand.
    fn stand_at(&mut self, r: usize, kind: ThingKind, at: Vec<At>) -> Option<(usize, At)> { at.into_iter().find_map(|a| self.stand(r, kind, a).map(|i| (i, a))) }

    /// Lets something lie here, if that is far enough from the doors. What sears touches nothing that anybody needs, lies
    /// under nobody, lights nothing by itself, and can be walked round.
    fn lie(&mut self, r: usize, stuff: Stuff, much: f32, (x, y): At, from: Option<usize>) -> Option<Lie> {
        let flow = stuff.row().flow?;
        // In tiles: a round of so many cells, and the raggedness of its edge.
        let wide = ((much / flow.stands / PI).sqrt() + 1.6) / crate::tuning::wet::CELLS as f32;
        if (self.door2(r, x, y) as f32).sqrt() < wide + own::DOORSTEP + 0.5 || from.is_none() && !self.free(r, x, y) { return None; }
        if gem_matter::bank::sears(stuff) {
            let n = (wide + 0.5) as i32;
            for ty in y - n..=y + n { for tx in x - n..=x + n {
                if apart((x, y), (tx, ty)) > wide + 0.4 || !self.inside(r, tx, ty) { continue; }
                let i = self.at(tx, ty);
                let bars = |t: &Thing| (t.x as i32, t.y as i32) == (tx, ty) && Some(t.id) != from && !matches!(t.kind, Rubble | Bones | Mushroom);
                if self.p.f.things.iter().any(bars) || self.p.f.spawns.iter().any(|m| (m.x as i32, m.y as i32) == (tx, ty)) || self.p.f.tiles[i] == Tile::Water { return None; }
                (self.trap[i], self.taken[i]) = (true, true);
            } }
            if !self.whole(r, true) { return None; }
        }
        let i = self.at(x, y);
        self.taken[i] = true;
        Some(Lie { stuff, x: x as f32 + 0.5, y: y as f32 + 0.5, much, from })
    }

    /// Can everything worth having be got at with dry feet?
    fn served(&self, r: usize) -> bool {
        self.p.f.things.iter().filter(|t| t.room == r && matches!(t.kind, Gem | Key | Chest)).all(|t| {
            let clear = |x: i32, y: i32| { let i = self.at(x, y); self.p.f.room_at[i] == r as i16 && !self.solid(i) && !self.trap[i] && self.p.f.tiles[i] != Tile::Water };
            let (x, y) = (t.x as i32, t.y as i32);
            clear(x, y) || DIRS.iter().any(|d| clear(x + d.0, y + d.1))
        })
    }

    /// Puts into a room what makes it one of these. The ground is still flat here: `relief` shapes it afterwards, so nobody who
    /// fills a room may ask how high a tile lies. A room that needs to know has its shape made to order there (`Made::sinks`,
    /// `Made::hollow`), and asks that.
    fn fill(&mut self, r: usize, what: Made) -> Filled {
        match what { Made::Cistern => self.cistern(r), Made::Oilstore => self.oilstore(r), Made::Smithy => self.smithy(r), Made::Nest => self.nest(r), Made::Kitchen => self.kitchen(r), Made::Overgrown => self.overgrown(r), Made::Rot => self.rot(r),
            Made::Sluice => self.gated(r, Stuff::Water, Cask), Made::Slagvault => self.gated(r, Stuff::Slag, Tub),
            Made::Still => self.still(r),
            Made::Sump => self.sump(r), Made::Caldera => self.caldera(r),
            Made::Adrift => self.adrift(r),
            Made::Gullet => self.gullet(r),
            Made::Cellar => self.cellar(r),
            Made::Machine => self.machine(r),
            Made::Icehouse => self.icehouse(r),
            Made::Reliquary => self.reliquary(r),
            m => crate::plans::of(m).and_then(|p| self.planned(r, p)),
        }
    }

    /// Water under the sleepers and about them, as much as leaves a dry way to everything else.
    fn cistern(&mut self, r: usize) -> Filled {
        let (beds, all) = (self.beds(r), self.floor(r));
        for wide in [3.6f32, 3., 2.4, 1.8] {
            let mut wet = vec![];
            for &(x, y) in &all {
                // What somebody will want is kept dry. Water it had is part of it.
                if self.p.f.tiles[self.at(x, y)] == Tile::Water { wet.push(self.at(x, y)); continue; }
                if !beds.iter().any(|b| b.1 == (x, y)) && !self.free(r, x, y) || self.trap[self.at(x, y)] || self.bay(r, x, y) || self.door2(r, x, y) < 5 || self.abed(r, x, y) > wide { continue; }
                wet.push(self.at(x, y));
            }
            // All in one water, or a charge would not find them.
            let Some(&first) = beds.iter().map(|b| self.at(b.1.0, b.1.1)).find(|i| wet.contains(i)).as_ref() else { continue };
            let (mut pool, mut k) = (vec![first], 0);
            while k < pool.len() { for d in [1, -1, self.p.f.w, -self.p.f.w] { let n = (pool[k] as i32 + d) as usize; if wet.contains(&n) && !pool.contains(&n) { pool.push(n); } } k += 1; }
            let new: Vec<usize> = pool.iter().copied().filter(|&i| !self.trap[i]).collect();
            for &i in &new { self.trap[i] = true; }
            let dry = self.whole(r, true);
            for &i in &new { self.trap[i] = false; }
            if !dry || pool.len() < 12 || pool.len() * 5 > all.len() * 3 || beds.iter().filter(|b| pool.contains(&self.at(b.1.0, b.1.1))).count() < 2 { continue; }
            for i in pool { self.p.f.tiles[i] = Tile::Water; self.taken[i] = true; }
            return Some((vec![], None));
        }
        None
    }

    /// Casks together by a wall near the sleepers, one of them weeping towards an open fire, and a tub for second thoughts.
    fn oilstore(&mut self, r: usize) -> Filled {
        let walls = self.spots(r, 4, |s, x, y| if s.walls_by(x, y) == 1 { 4. } else { -20. } - s.off_wall(x, y).map_or(9., |d| (s.abed(r, x + d.0, y + d.1) - 2.).abs()) * 3.);
        walls.into_iter().find_map(|(x, y)| self.attempt(|s| {
            let (dx, dy) = s.off_wall(x, y)?;
            let first = s.stand(r, Cask, (x, y))?;
            s.turn(first, (dx, dy));
            let mut n = 1;
            for k in [1, -1, 2, -2] { if n < 4 && let Some(i) = s.stand(r, Cask, (x + dy * k, y + dx * k)) { s.turn(i, (dx, dy)); n += 1; } }
            if n < 2 { return None; }
            let from = (x + dx, y + dy);
            let leak = s.lie(r, Stuff::Oil, own::LEAK, from, None)?;
            // The floor falls towards whoever lies nearest.
            let bed = s.beds(r).into_iter().map(|b| b.1).min_by(|a, b| apart(*a, from).against(&apart(*b, from)))?;
            // As far that way as it will lie.
            let run = [3., 2.4, 1.8, 1.2].into_iter().find_map(|far| { let k = far / apart(bed, from).larger(far); s.lie(r, Stuff::Oil, own::RUN, (from.0 + ((bed.0 - from.0) as f32 * k).round() as i32, from.1 + ((bed.1 - from.1) as f32 * k).round() as i32), None) });
            let to = run.map_or(from, |l| (l.x as i32, l.y as i32));
            // A fire a push away from that, and not so near as to need no push.
            let near = |t: At| (2. ..4.5).contains(&apart(t, to)) && apart(t, from) > 2.;
            let old = s.p.f.things.iter().filter(|t| t.room == r && t.kind == Brazier).map(|t| (t.id, (t.x as i32, t.y as i32))).find(|t| near(t.1));
            let (fire, at) = match old {
                Some(f) => f,
                None => { let mut at = s.spots(r, 3, |_, x, y| -(apart((x, y), to) - 2.6).abs() * 3.); at.retain(|a| near(*a)); s.stand_at(r, Brazier, at)? }
            };
            s.p.f.things[fire].on = true;
            let trail = s.lie(r, Stuff::Oil, own::TRAIL, ((to.0 + at.0).div_euclid(2), (to.1 + at.1).div_euclid(2)), None);
            let at = s.spots(r, 3, |s, x, y| s.walls_by(x, y) as f32 * 2. + apart((x, y), from).smaller(6.) - s.door2(r, x, y) as f32 * 0.03);
            s.stand_at(r, Tub, at)?;
            Some((std::iter::once(leak).chain(run).chain(trail).collect(), None))
        }))
    }

    /// The forge has a wall behind it and its slag before it; the tub is near enough to drown it.
    fn smithy(&mut self, r: usize) -> Filled {
        let walls = self.spots(r, 4, |s, x, y| if s.walls_by(x, y) == 1 { 6. } else { -20. } - (s.abed(r, x, y) - 3.5).abs());
        walls.into_iter().find_map(|(x, y)| self.attempt(|s| {
            let (dx, dy) = s.off_wall(x, y)?;
            let forge = s.stand(r, Forge, (x, y))?;
            s.p.f.things[forge].on = true;
            s.turn(forge, (dx, dy));
            let slag = s.lie(r, Stuff::Slag, own::SLAG, (x + dx, y + dy), Some(forge))?;
            // Beside it, not in what runs out of it, and no further than its water runs. Against the same wall the water goes along that and not
            // to the fire.
            let side = |(k, d): At| (x + dy * k + dx * d, y + dx * k + dy * d);
            s.stand_at(r, Tub, [(2, 1), (-2, 1)].map(side).to_vec())?;
            s.stand_at(r, Anvil, [(-2, 1), (2, 1), (-2, 2), (2, 2), (-3, 1), (3, 1), (0, 3), (1, 3), (-1, 3)].map(side).to_vec())?;
            // One of oil as well, well away from what runs out of the forge. Not every room has the place for it. It takes no
            // throw of the dice from what is placed after it, so the rest of the floor stands where it would without it.
            let dice = s.rng.clone();
            let far = s.spots(r, 3, |s, a, b| s.walls_by(a, b) as f32 * 2. - (apart((a, b), (x, y)) - 4.5).abs() * 2.).into_iter().filter(|a| apart(*a, (x, y)) > own::OIL_OFF).collect();
            if let Some((i, _)) = s.stand_at(r, Tub, far) { s.p.f.things[i].n = crate::props::OILED; }
            s.rng = dice;
            Some((vec![slag], s.nearest_bed(r, (x, y))))
        }))
    }

    /// Sacs about the sleepers, but not on top of them.
    fn nest(&mut self, r: usize) -> Filled {
        let mut lies: Vec<Lie> = vec![];
        for at in self.spots(r, 4, |s, x, y| s.walls_by(x, y) as f32 - (s.abed(r, x, y) - 2.4).abs() * 2.) {
            // Far enough apart that one going off is not all of them.
            if lies.len() == 3 || self.abed(r, at.0, at.1) < 1.9 || lies.iter().any(|l| apart(at, (l.x as i32, l.y as i32)) < 2.5) { continue; }
            lies.extend(self.attempt(|s| { let sac = s.stand(r, Sac, at)?; s.lie(r, Stuff::Bile, own::BILE, at, Some(sac)) }));
        }
        if lies.len() < 2 { return None; }
        let smith = self.nearest_bed(r, (lies[0].x as i32, lies[0].y as i32));
        Some((lies, smith))
    }

    /// The pot as near a sleeper as what is in it will run, blood where the work was done, and tables by the walls.
    fn kitchen(&mut self, r: usize) -> Filled {
        let spots = self.spots(r, 4, |s, x, y| -(s.abed(r, x, y) - 1.7).abs() * 5. - s.walls_by(x, y) as f32);
        spots.into_iter().find_map(|pot| self.attempt(|s| {
            let i = s.stand(r, Cauldron, pot)?;
            s.p.f.things[i].on = true;
            let blood = s.spots(r, 4, |s, x, y| -s.abed(r, x, y) * 1.5).into_iter().filter(|t| apart(*t, pot) > 1.8).find_map(|t| s.lie(r, Stuff::Blood, own::BLOOD, t, None))?;
            let mut n = 0;
            for t in s.spots(r, 3, |s, x, y| s.walls_by(x, y) as f32 * 3. - apart((x, y), pot) * 0.3) { if n < 2 && apart(t, pot) > 1.8 && s.stand(r, Table, t).is_some() { n += 1; } }
            if n == 0 { return None; }
            let from = (blood.x as i32, blood.y as i32);
            for t in s.spots(r, 2, |_, x, y| -(apart((x, y), from) - 1.5).abs()).into_iter().take(2) { s.put(r, Bones, t.0, t.1); }
            Some((vec![blood], None))
        }))
    }

    /// By tile: how many steps it is, and one more, to where the ground of this room will sink if anything in it wants a hollow. See `relief`.
    fn to_low(&self, r: usize) -> Vec<i32> {
        let all = self.floor(r);
        let clear = |&(x, y): &At, k: i32| (-k..=k).all(|b| (-k..=k).all(|a| self.inside(r, x + a, y + b)));
        let low = |k: i32| all.iter().filter(|t| clear(t, k)).map(|t| self.at(t.0, t.1)).collect::<Vec<_>>();
        let seeds = Some(low(2)).filter(|l| !l.is_empty()).unwrap_or_else(|| low(1));
        crate::delve::relief::spread(self.p.f.w as usize, self.p.f.tiles.len(), seeds, 1, |i| self.p.f.room_at[i] == r as i16)
    }
    /// A gate in a wall near the sleepers, with `stuff` behind it and a little of what has come of that before under it, and by
    /// another wall something else to go with it.
    fn gated(&mut self, r: usize, stuff: Stuff, with: ThingKind) -> Filled {
        // In a room with aisles or stacks the ground sinks only where there is breadth for it, and what comes out has to find its way there.
        let far = self.to_low(r);
        let walls = self.spots(r, 5, |s, x, y| if s.walls_by(x, y) == 1 { 6. } else { -20. } - (s.abed(r, x, y) - 3.).abs() - (far[s.at(x, y)] as f32 - 4.).larger(0.) * 2.);
        walls.into_iter().find_map(|(x, y)| self.attempt(|s| {
            let (dx, dy) = s.off_wall(x, y)?;
            let side = DIRS.iter().position(|d| *d == (dx, dy))?;
            if !s.bare(x - dx, y - dy, side) { return None; }
            let i = { let t = s.hang(r, Sluice, x - dx, y - dy, side); t.n = stuff as i32; t.id };
            let under = s.lie(r, if gem_matter::bank::sears(stuff) { Stuff::Clinker } else { stuff }, own::WEPT, (x, y), None)?;
            debug_assert_eq!(s.p.f.things[i].kind, Sluice);
            let at = s.spots(r, 3, |s, a, b| s.walls_by(a, b) as f32 * 2. - (apart((a, b), (x, y)) - 3.5).abs());
            let (i, (a, b)) = s.stand_at(r, with, at)?;
            if let Some(d) = s.off_wall(a, b) { s.turn(i, d); }
            Some((vec![under], None))
        }))
    }

    /// Lets something grow here, over so many cells. It is in nobody's way, so it need only keep off the doorstep.
    fn grow(&self, r: usize, stuff: Stuff, much: f32, (x, y): At) -> Option<Lie> {
        let wide = (much / PI).sqrt() * 1.25 / crate::tuning::wet::CELLS as f32;
        ((self.door2(r, x, y) as f32).sqrt() > wide + 0.5).then_some(Lie { stuff, x: x as f32 + 0.5, y: y as f32 + 0.5, much, from: None })
    }
    /// Creeper over the sleepers and what lies about, and a fire a push away from it.
    fn overgrown(&mut self, r: usize) -> Filled {
        let mut lies: Vec<Lie> = vec![];
        for (x, y) in self.spots(r, 3, |s, x, y| -s.abed(r, x, y) * 1.5) {
            if lies.len() == 3 || lies.iter().any(|l| apart((x, y), (l.x as i32, l.y as i32)) < 2.6) { continue; }
            lies.extend(self.grow(r, Stuff::Creeper, own::CREEPER, (x, y)));
        }
        if lies.len() < 2 { return None; }
        let from = (lies[0].x as i32, lies[0].y as i32);
        let near = |t: At| (2.2..5.).contains(&apart(t, from));
        let old = self.p.f.things.iter().find(|t| t.room == r && t.kind == Brazier && near((t.x as i32, t.y as i32))).map(|t| t.id);
        let fire = match old { Some(f) => f, None => { let mut at = self.spots(r, 3, |_, x, y| -(apart((x, y), from) - 2.8).abs() * 3.); at.retain(|a| near(*a)); self.stand_at(r, Brazier, at)?.0 } };
        self.p.f.things[fire].on = true;
        // Somebody lost these in it.
        let under = self.spots(r, 3, |_, x, y| -apart((x, y), from));
        if let Some((i, _)) = self.stand_at(r, Charges, under) { self.p.f.things[i].n = 2; }
        Some((lies, None))
    }

    /// Blood and what bled it, fungus on that, and caps about it. Who comes to it is `World::appetite_people`.
    fn rot(&mut self, r: usize) -> Filled {
        let spots = self.spots(r, 4, |s, x, y| s.abed(r, x, y).smaller(4.) - s.walls_by(x, y) as f32);
        spots.into_iter().find_map(|at| self.attempt(|s| {
            let bed = s.grow(r, Stuff::Fungus, own::FUNGUS, at)?;
            let blood = s.lie(r, Stuff::Blood, own::BLOOD * 0.6, at, None)?;
            s.put(r, Bones, at.0, at.1);
            let mut caps: Vec<At> = vec![];
            for t in s.spots(r, 2, |_, x, y| -(apart((x, y), at) - 2.8).abs() * 2.) { if caps.len() < 3 && apart(t, at) > 1.9 && caps.iter().all(|c| apart(*c, t) > 2.2) && s.stand(r, Sporecap, t).is_some() { caps.push(t); } }
            if caps.len() < 2 { return None; }
            let more = caps.first().and_then(|c| s.grow(r, Stuff::Fungus, own::FUNGUS * 0.4, *c));
            Some(([bed, blood].into_iter().chain(more).collect(), None))
        }))
    }

    /// Away from the one wall that is beside it.
    fn off_wall(&self, x: i32, y: i32) -> Option<At> { DIRS.into_iter().find(|d| self.wall(x - d.0, y - d.1) && !self.wall(x + d.0, y + d.1)) }
    fn turn(&mut self, i: usize, d: At) { self.p.f.things[i].face = (d.1 as f32).arctangent2(d.0 as f32); }
}
fn apart(a: At, b: At) -> f32 { ((a.0 - b.0) as f32).hypotenuse((a.1 - b.1) as f32) }
