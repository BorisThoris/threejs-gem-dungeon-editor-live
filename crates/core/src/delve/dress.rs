//! What stands where, and who waits there. The layout says what a place could hold; this decides what it does, with the
//! whole floor's economy, light and pressure in view.

pub mod goal;
mod stock;

use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::layout::Plot;
use super::relief::HALL;
use super::mission::{Lane, distances};
use super::shapes::{is_hung, is_wall};
use crate::data::WRITINGS;
use crate::land::Soil;
use crate::map::{is_hung as on_wall, Biome, DoorKind, Goods, MobKind, Options, Puzzle, RoomKind, Spawn, Thing, ThingKind, Tile, SOLID, is_solid};
use crate::nav::clear;
use crate::place::Purpose;
use crate::rng::Rng;
use crate::tuning::{FLOORS, SPARE_GEMS};
use crate::tuning::nature::RUNS;
use crate::tuning::shapes::CORNERS;
use RoomKind::*;
use ThingKind::*;
use std::f32::consts::{FRAC_PI_2, PI};

const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

pub struct Dresser<'a> {
    p: &'a mut Plot, rng: Rng, depth: u32, /// Something is here, or nothing may be.
    taken: Vec<bool>, /// Kept for a chance in the drawing.
    kept: Vec<bool>, trap: Vec<bool>, /// The drawings' chances: room, letter, place.
    marks: Vec<(usize, u8, i32, i32)>,
    doors: Vec<Vec<(i32, i32)>>, seen: Vec<u32>, pass: u32,
    /// Rooms with standing water in them, and with mushrooms.
    pools: Vec<bool>, caps: Vec<bool>,
}

pub fn furnish(p: &mut Plot, opts: Options, rng: Rng) -> Option<()> {
    let n = p.f.tiles.len();
    let mut doors = vec![vec![]; p.f.rooms.len()];
    for d in &p.f.doors { doors[d.room].extend((0..d.wide).map(|k| if d.across { (d.x, d.y + k) } else { (d.x + k, d.y) })); }
    let depth = p.f.depth;
    Dresser { p, rng, depth, taken: vec![false; n], kept: vec![false; n], trap: vec![false; n], marks: vec![], doors, seen: vec![0; n], pass: 0, pools: vec![], caps: vec![] }.run(opts)
}

impl Dresser<'_> {
    fn run(&mut self, opts: Options) -> Option<()> {
        let rooms = self.p.f.rooms.len();
        for r in 0..rooms { self.draw(r, opts)?; }
        super::mingle::mingle(self.p);
        self.kindle();
        self.damp();
        for r in 0..rooms { self.wear(r); }
        self.riches(opts)?;
        self.people()?;
        self.stock();
        for k in 0..self.p.ways.len() { self.passage(k); }
        self.p.f.nature_barrels();
        Some(())
    }

    // ------------------------------------------------------------ asking about the ground
    fn at(&self, x: i32, y: i32) -> usize { (y * self.p.f.w + x) as usize }
    fn kind(&self, r: usize) -> RoomKind { self.p.f.rooms[r].kind }
    fn inside(&self, r: usize, x: i32, y: i32) -> bool { self.p.f.room_at[self.at(x, y)] == r as i16 }
    fn wall(&self, x: i32, y: i32) -> bool { !self.p.f.tiles[self.at(x, y)].open() }
    fn free(&self, r: usize, x: i32, y: i32) -> bool { let i = self.at(x, y); self.p.f.room_at[i] == r as i16 && self.p.f.tiles[i] == Tile::Floor && !self.taken[i] }
    /// Tiles, squared, to the nearest doorway.
    fn door2(&self, r: usize, x: i32, y: i32) -> i32 { self.doors[r].iter().map(|d| (d.0 - x).pow(2) + (d.1 - y).pow(2)).min().unwrap_or(999) }
    fn floor(&self, r: usize) -> Vec<(i32, i32)> {
        let m = &self.p.f.rooms[r];
        // It may go on behind one of its walls, where that was broken through.
        let far = super::breach::DEEP.1;
        ((m.y - far).max(0)..(m.y + m.h + far).smaller(self.p.f.h)).flat_map(|y| ((m.x - far).max(0)..(m.x + m.w + far).smaller(self.p.f.w)).map(move |x| (x, y))).filter(|&(x, y)| self.inside(r, x, y)).collect()
    }
    /// Ground that nobody built.
    fn rock(&self, x: i32, y: i32) -> bool { self.p.f.soil.get(self.at(x, y)) == Some(&Soil::Rock) }
    /// Behind a wall that was broken through. No water stands there: it would have to lie at two heights at once.
    fn bay(&self, r: usize, x: i32, y: i32) -> bool { let m = &self.p.f.rooms[r]; self.rock(x, y) && !((m.x..m.x + m.w).contains(&x) && (m.y..m.y + m.h).contains(&y)) }
    fn walls_by(&self, x: i32, y: i32) -> usize { DIRS.iter().filter(|d| self.wall(x + d.0, y + d.1)).count() }
    fn solid(&self, i: usize) -> bool { self.p.f.flags[i] & SOLID != 0 }

    /// Is the room still one room? With `careful`, for somebody who will not step on a trap or get their feet wet.
    fn whole(&mut self, r: usize, careful: bool) -> bool {
        let all = self.floor(r);
        let ok = |s: &Self, i: usize| s.p.f.room_at[i] == r as i16 && !s.solid(i) && !(careful && s.trap[i]);
        let Some(&(x, y)) = all.iter().find(|&&(x, y)| ok(self, self.at(x, y))) else { return false };
        self.pass += 1;
        let first = self.at(x, y);
        self.seen[first] = self.pass;
        let mut q = vec![first];
        while let Some(i) = q.pop() { for d in [1, -1, self.p.f.w, -self.p.f.w] { let n = (i as i32 + d) as usize; if self.seen[n] != self.pass && ok(self, n) { self.seen[n] = self.pass; q.push(n); } } }
        all.iter().all(|&(x, y)| { let i = self.at(x, y); self.seen[i] == self.pass || !ok(self, i) })
    }

    /// Might standing something here part the ground on one side of it from the other? The eight tiles round it can tell.
    fn parts(&self, r: usize, x: i32, y: i32, careful: bool) -> bool {
        const RING: [(i32, i32); 8] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)];
        let open: Vec<bool> = RING.iter().map(|d| { let i = self.at(x + d.0, y + d.1); self.p.f.room_at[i] == r as i16 && !self.solid(i) && !(careful && self.trap[i]) }).collect();
        // Stretches of open ring that touch a side; a corner alone leads nowhere.
        let ends = (0..8).filter(|&k| open[k] && !open[(k + 1) % 8] && (k % 2 == 0 || open[k - 1])).count();
        let stubs = (0..4).filter(|k| open[k * 2]).count();
        ends > 1 || stubs == 0
    }

    /// Would a runner still get past on every open side? Nothing put down for its looks may leave a gap one tile wide.
    fn roomy(&self, x: i32, y: i32) -> bool {
        let shut = |k: i32, d: &(i32, i32)| { let i = self.at(x + d.0 * k, y + d.1 * k); !self.p.f.tiles[i].open() || self.solid(i) };
        DIRS.iter().all(|d| shut(1, d) || !shut(2, d))
    }

    // ------------------------------------------------------------ putting things down
    fn put(&mut self, r: usize, kind: ThingKind, x: i32, y: i32) -> &mut Thing {
        let i = self.at(x, y);
        self.taken[i] = true;
        if matches!(kind, Spikes | Dart | Flag) { self.trap[i] = true; }
        let v = self.rng.int(0, 3) as u8;
        let t = self.p.f.add_thing(kind, x as f32 + 0.5, y as f32 + 0.5, r);
        t.v = v;
        t
    }
    /// As `put`, for things nobody drew: only where it blocks no door and cuts nothing off.
    fn try_put(&mut self, r: usize, kind: ThingKind, x: i32, y: i32) -> bool {
        if !self.free(r, x, y) || kind != Chest && self.kept[self.at(x, y)] || self.door2(r, x, y) < if is_solid(kind) || matches!(kind, Spikes | Dart | Flag) { 6 } else { 2 } { return false; }
        let i = self.at(x, y);
        if is_solid(kind) || matches!(kind, Spikes | Dart | Flag) {
            let flags = self.p.f.flags[i];
            if is_solid(kind) { self.p.f.flags[i] |= SOLID } else { self.trap[i] = true }
            // Furniture must preserve the dry crossings between trap ranks too.
            let ok = !self.parts(r, x, y, true) || self.whole(r, true);
            self.p.f.flags[i] = flags;
            self.trap[i] = false;
            if !ok || matches!(kind, Barrel | Crate | Brazier) && !self.roomy(x, y) { return false; }
        }
        self.put(r, kind, x, y);
        true
    }
    /// On the wall at `x`,`y`, facing `DIRS[side]`.
    fn hang(&mut self, r: usize, kind: ThingKind, x: i32, y: i32, side: usize) -> &mut Thing {
        let (dx, dy) = DIRS[side];
        // Whatever is for reading or prising out needs somewhere to stand.
        if matches!(kind, Vein | Writing) { let i = self.at(x + dx, y + dy); self.taken[i] = true; }
        let v = self.rng.int(0, 3) as u8;
        let t = self.p.f.add_thing(kind, x as f32 + 0.5 + dx as f32 * 0.52, y as f32 + 0.5 + dy as f32 * 0.52, r);
        t.face = [0., FRAC_PI_2, PI, -FRAC_PI_2][side];
        t.v = v;
        t
    }
    /// Which way something drawn on this wall faces: whichever side of it the room is.
    fn side_of(&self, r: usize, x: i32, y: i32) -> Option<usize> { if !self.wall(x, y) { return None; } [1, 3, 0, 2].into_iter().find(|&s| self.inside(r, x + DIRS[s].0, y + DIRS[s].1)) }
    /// Nothing else hangs within arm's reach.
    fn bare(&self, x: i32, y: i32, side: usize) -> bool {
        let at = (x as f32 + 0.5 + DIRS[side].0 as f32 * 0.52, y as f32 + 0.5 + DIRS[side].1 as f32 * 0.52);
        !self.p.f.things.iter().any(|t| on_wall(t.kind) && (t.x - at.0).raised(2) + (t.y - at.1).raised(2) < if t.kind == Stairs { 4.4 } else { 1.3 })
    }
    /// Whether something hung on this wall would have floor in front of it, and elbow room.
    fn face(&self, r: usize, x: i32, y: i32, side: usize) -> bool {
        self.wall(x, y) && self.inside(r, x + DIRS[side].0, y + DIRS[side].1) && !self.doors[r].iter().any(|d| (d.0 - x).abs() < 2 && (d.1 - y).abs() < 2) && self.bare(x, y, side)
    }
    /// Hang it as near to `want` of the way along the wall that faces `side` as there is room for; along any wall, if it does not matter.
    fn hang_along(&mut self, r: usize, kind: ThingKind, side: Option<usize>, want: f32) -> Option<&mut Thing> {
        let (rx, ry, rw, rh) = { let m = &self.p.f.rooms[r]; (m.x, m.y, m.w, m.h) };
        let to = side.unwrap_or(self.rng.int(0, 3) as usize);
        let cost = |x: i32, y: i32, s: usize| {
            let (along, len, back) = match s { 0 => (y - ry, rh, x + 1 - rx), 1 => (x - rx, rw, y + 1 - ry), 2 => (y - ry, rh, rx + rw - x), _ => (x - rx, rw, ry + rh - y) };
            (along as f32 - want * (len - 1) as f32).abs() + back as f32 * 0.4 + if s == to { 0. } else { 40. }
        };
        let mut best: Option<(f32, (i32, i32, usize))> = None;
        for y in ry - 1..=ry + rh { for x in rx - 1..=rx + rw { if self.wall(x, y) { for s in 0..4 {
            let c = cost(x, y, s);
            if best.is_some_and(|b| b.0 <= c) || side.is_some() && s != to || !self.face(r, x, y, s) { continue; }
            // Nobody puts up cloth or a shelf where nobody put up the wall.
            if matches!(kind, Banner | Shelf) && self.rock(x + DIRS[s].0, y + DIRS[s].1) { continue; }
            // Whatever is for reading or prising out has to be got at.
            let floor = self.at(x + DIRS[s].0, y + DIRS[s].1);
            if !matches!(kind, Vein | Writing) || !self.solid(floor) && !self.trap[floor] { best = Some((c, (x, y, s))); }
        } } } }
        let (_, (x, y, s)) = best?;
        Some(self.hang(r, kind, x, y, s))
    }
    fn write(&mut self, r: usize, at: Option<(i32, i32)>) {
        let n = self.rng.int(0, WRITINGS.len() as i32 - 1);
        let want = self.rng.unit();
        let t = match at { Some((x, y)) => self.side_of(r, x, y).map(|s| self.hang(r, Writing, x, y, s)), None => self.hang_along(r, Writing, None, want) };
        if let Some(t) = t { t.n = n; }
    }
    /// Bare floor away from the doors, preferring whatever `score` likes.
    fn spot(&mut self, r: usize, near: i32, score: impl Fn(&Self, i32, i32) -> f32) -> Option<(i32, i32)> {
        let all: Vec<(i32, i32)> = self.floor(r).into_iter().filter(|&(x, y)| self.free(r, x, y) && !self.kept[self.at(x, y)] && self.door2(r, x, y) >= near).collect();
        let mut best = None;
        for (x, y) in all { let s = score(self, x, y) + self.rng.unit() * 2.; if best.is_none_or(|(b, _)| s > b) { best = Some((s, (x, y))); } }
        best.map(|b| b.1)
    }
    fn mob(&mut self, kind: MobKind, r: usize, x: i32, y: i32) {
        let i = self.at(x, y);
        self.taken[i] = true;
        self.p.f.spawns.push(Spawn { kind, x: x as f32 + 0.5, y: y as f32 + 0.5, room: r });
    }
    fn marks_in(&self, r: usize, c: u8) -> Vec<(i32, i32)> { self.marks.iter().filter(|m| m.0 == r && m.1 == c && !self.taken[self.at(m.2, m.3)]).map(|m| (m.2, m.3)).collect() }

    // ------------------------------------------------------------ one room, as drawn
    /// How much of a room's light is burning. The short way is lit and watched; the long way round is dark.
    fn glow(&self, r: usize) -> f32 {
        let base = match self.kind(r) {
            Start | Shop | Boss => return 1.,
            Exit | Shrine => return if self.depth == FLOORS { 0.75 } else { 0.9 },
            Vault | Memory | Ledger => 0.8, Secret => 0.4, Arena => 0.8,
            _ => match self.p.nodes[r].lane { Lane::Short => 0.95, Lane::Hub => 0.8, Lane::Long => 0.45, _ => 0.6 },
        };
        base * match self.depth { 1 => 1.1, 2 => 0.85, _ => 0.6 }
    }

    fn draw(&mut self, r: usize, opts: Options) -> Option<()> {
        let g = self.p.grids[r].clone();
        let (ox, oy) = (self.p.f.rooms[r].x - 1, self.p.f.rooms[r].y - 1);
        let glow = self.glow(r);
        // Symmetry, and then the one thing that fell over.
        let mut fell = None;
        if matches!(self.kind(r), Normal | Treasure | Exit | Shrine) && self.rng.chance(0.55) {
            let standing: Vec<usize> = (0..g.c.len()).filter(|&i| matches!(g.c[i], b'P' | b'S' | b'U')).collect();
            if standing.len() > 3 { let i = *self.rng.pick(&standing) as i32; fell = Some((i % g.w, i / g.w)); }
        }
        let (mut plates, mut goods, mut lit) = (0, 0, 0);
        let mut pips = [1, 2, 3, 4, 5, 6];
        self.rng.shuffle(&mut pips);
        let mut later = g.hang.clone();
        for gy in 0..g.h { for gx in 0..g.w {
            let (c, x, y) = (g.at(gx, gy), ox + gx, oy + gy);
            if is_hung(c) {
                let Some(s) = self.side_of(r, x, y) else { if c != b'!' { later.push(c); } continue };
                match c {
                    b'i' => if self.rng.chance(glow) { self.hang(r, Torch, x, y, s); lit += 1; },
                    b'b' | b's' if self.rock(x + DIRS[s].0, y + DIRS[s].1) => {}
                    b'b' => { self.hang(r, Banner, x, y, s); }
                    b's' => { self.hang(r, Shelf, x, y, s); }
                    b'?' => self.write(r, Some((x, y))),
                    b'@' => {
                        self.hang(r, Stairs, x, y, s);
                        let (dx, dy) = DIRS[s];
                        self.p.f.exit = (x as f32 + 0.5 + dx as f32 * 1.6, y as f32 + 0.5 + dy as f32 * 1.6);
                        for k in 1..4 { for j in -1..=1 { let i = self.at(x + dx * k + dy * j, y + dy * k + dx * j); self.taken[i] = true; } }
                    }
                    _ => self.marks.push((r, c, x, y)),
                }
                continue;
            }
            if is_wall(c) { continue; }
            if fell == Some((gx, gy)) {
                self.put(r, Rubble, x, y);
                for _ in 0..3 { let (dx, dy) = *self.rng.pick(&DIRS); if g.at(gx + dx, gy + dy) == b'.' && self.free(r, x + dx, y + dy) { self.put(r, Rubble, x + dx, y + dy); } }
                continue;
            }
            match c {
                b'P' | b'Y' => { self.put(r, Pillar, x, y); }
                b'B' => { self.put(r, Barrel, x, y); }
                b'C' => { self.put(r, Crate, x, y); }
                b'U' => { self.put(r, Urn, x, y); }
                b'S' => { self.put(r, Statue, x, y); }
                b'T' => { self.put(r, Table, x, y); }
                b'F' => {
                    // Cold ones are a chance to make light where you want it, and a warning about who lit the others.
                    let on = self.rng.chance(if matches!(self.kind(r), Exit | Shop | Arena) { 1. } else { glow });
                    self.put(r, Brazier, x, y).on = on;
                    lit += on as i32;
                }
                b',' => { self.put(r, Rubble, x, y); }
                b'w' => { self.put(r, Web, x, y); }
                b'x' => { self.put(r, Bones, x, y); }
                b'm' => { self.put(r, Mushroom, x, y); }
                b'^' => { self.put(r, Spikes, x, y); }
                b'd' => { self.put(r, Dart, x, y); }
                b'o' => { self.put(r, Flag, x, y); }
                b'H' => { self.put(r, Font, x, y); }
                b'&' => { self.put(r, Shopkeeper, x, y); }
                b'O' => self.put(r, Plinth, x, y).n = 2,
                b'G' => { self.put(r, Stand, x, y).goods = *[Goods::Relic(0), Goods::Relic(1), Goods::Relic(2), Goods::Bomb, Goods::Oil, Goods::Weapon].get(goods)?; goods += 1; }
                b'L' => {
                    let ledger = self.kind(r) == Ledger;
                    // Of the ten ways to take three from five, the one whose sum fewest others share.
                    let sums: Vec<i32> = (0..5).flat_map(|a| (a + 1..5).flat_map(move |b| (b + 1..5).map(move |c| (a, b, c)))).map(|(a, b, c)| pips[a] + pips[b] + pips[c]).collect();
                    let sum = *sums.iter().min_by_key(|s| sums.iter().filter(|o| o == s).count())?;
                    let t = self.put(r, Lectern, x, y);
                    (t.puzzle, t.n) = if ledger { (Puzzle::Ledger, sum) } else { (Puzzle::Memory, 0) };
                }
                b'p' => {
                    let ledger = self.kind(r) == Ledger;
                    let n = if ledger { *pips.get(plates)? } else { plates as i32 };
                    let t = self.put(r, Plate, x, y);
                    (t.puzzle, t.n) = (if ledger { Puzzle::Ledger } else { Puzzle::Memory }, n);
                    plates += 1;
                }
                b'1' => { self.p.f.start = (x as f32 + 0.5, y as f32 + 0.5); let i = self.at(x, y); self.taken[i] = true; }
                b'K' => if self.depth == FLOORS { self.mob(MobKind::Keeper, r, x, y); },
                b':' => { let i = self.at(x, y); self.taken[i] = true; }
                b'.' | b'~' => {}
                _ => { let i = self.at(x, y); self.kept[i] = true; self.marks.push((r, c, x, y)); }
            }
        } }
        // Two turned things may now want the same stretch of wall; spread them along it instead.
        let n = later.len() as f32;
        for (k, c) in later.into_iter().enumerate() {
            let want = (k as f32 + 0.5) / n;
            match c {
                b'i' => if self.rng.chance(glow) { lit += self.hang_along(r, Torch, None, want).is_some() as i32; },
                b'b' => { self.hang_along(r, Banner, None, want); }
                b's' => { self.hang_along(r, Shelf, None, want); }
                b'?' => self.write(r, None),
                _ => {}
            }
        }
        // The short way is never a dark way, and nobody starts, shops or leaves by feel.
        if lit == 0 && (glow > 0.7 || self.p.nodes[r].lane == Lane::Short) { let want = self.rng.between(0.2, 0.8); self.hang_along(r, Torch, None, want); }
        self.adorn(r);
        if self.kind(r) == Vault {
            for (x, y) in self.marks_in(r, b'c') { self.put(r, Chest, x, y); }
            let mut at = self.marks_in(r, b'$');
            self.rng.shuffle(&mut at);
            for (x, y) in at.into_iter().take(if opts.hoard { 5 } else { 2 }) { self.put(r, Gem, x, y); }
        }
        if self.kind(r) == Secret {
            for (x, y) in self.marks_in(r, b'c') { self.put(r, Chest, x, y); }
            let n = self.rng.int(1, 2) as usize;
            for (x, y) in self.marks_in(r, b'$').into_iter().take(n) { self.put(r, Gem, x, y); }
        }
        Some(())
    }

    /// The drawings furnish one wall. You can turn round in here, so the others get something too: on the axis of a small
    /// room, in pairs along a big one.
    fn adorn(&mut self, r: usize) {
        if self.kind(r) == Secret { return; }
        let (biome, w, h) = { let m = &self.p.f.rooms[r]; (m.biome, m.w, m.h) };
        for side in 0..4 {
            let hung = self.p.f.things.iter().any(|t| t.room == r && on_wall(t.kind) && t.face == [0., FRAC_PI_2, PI, -FRAC_PI_2][side]);
            if hung || !self.rng.chance(0.7 * crate::hems::hangs(biome)) { continue; }
            let kind = if self.rng.chance(match biome { Biome::Timber | Biome::Stone => 0.5, Biome::Bone => 0.3, _ => 0.1 }) { Shelf } else { Banner };
            let spots: &[f32] = if (if side % 2 == 0 { h } else { w }) > 12 { &[0.25, 0.75] } else { &[0.5] };
            for &at in spots { self.hang_along(r, kind, Some(side), at); }
        }
    }

    /// Where the drawings left a room darker than its part in the floor asks for, a fire goes in the darkest of it. Deeper
    /// down it is more often a cold one: light there is yours to make, and yours to regret.
    fn kindle(&mut self) {
        let light = lit(&self.p.f);
        for r in 0..self.p.f.rooms.len() {
            if !matches!(self.kind(r), Normal | Treasure | Exit | Trap) { continue; }
            let all = self.floor(r);
            let bright = all.iter().filter(|&&(x, y)| light[self.at(x, y)]).count() as f32 / all.len() as f32;
            let want = match self.p.nodes[r].lane { Lane::Short | Lane::Hub => 0.55, Lane::Ear => 0.4, _ => 0.3 } * match self.depth { 1 => 1.15, 2 => 0.9, _ => 0.65 };
            let cold = bright + 0.15 > want;
            if cold && !self.rng.chance([0., 0.2, 0.45][self.depth.min(3) as usize - 1]) { continue; }
            for _ in 0..if cold { 1 } else { 1 + all.len() / 110 } {
                if !cold && self.rng.chance(0.4) { let want = self.rng.unit(); if self.hang_along(r, Torch, None, want).is_some() { continue; } }
                let fires: Vec<(f32, f32)> = self.p.f.things.iter().filter(|t| t.room == r && matches!(t.kind, Torch | Brazier)).map(|t| (t.x, t.y)).collect();
                let Some((x, y)) = self.spot(r, 8, |s, x, y| fires.iter().map(|f| (f.0 - x as f32).abs() + (f.1 - y as f32).abs()).fold(12., Alike::smaller) - (s.walls_by(x, y) as f32 - 1.).abs() * 2.) else { break };
                if self.try_put(r, Brazier, x, y) && !cold { if let Some(t) = self.p.f.things.last_mut() { t.on = true; } }
            }
        }
    }

    // ------------------------------------------------------------ what time did to it
    /// Water stands and mushrooms come up in as many rooms as somebody had built for the damp, but in the wettest there are.
    fn damp(&mut self) {
        let mut rng = self.rng.clone();
        let worn: Vec<usize> = (0..self.p.f.rooms.len()).filter(|&r| !matches!(self.kind(r), Memory | Ledger | Arena)).collect();
        let still: Vec<usize> = worn.iter().copied().filter(|&r| matches!(self.kind(r), Normal | Treasure | Start)).collect();
        let is = |r: usize, b: Biome| self.p.f.rooms[r].biome == b;
        let pools = still.iter().filter(|&&r| is(r, Biome::Moss) || is(r, Biome::Cistern)).count();
        let caps = worn.iter().filter(|&&r| is(r, Biome::Moss) || is(r, Biome::Cistern) && rng.chance(0.35)).count();
        (self.pools, self.caps) = (self.p.f.nature_wettest(still, pools), self.p.f.nature_wettest(worn, caps));
    }
    fn wear(&mut self, r: usize) {
        let (biome, kind) = (self.p.f.rooms[r].biome, self.kind(r));
        if matches!(kind, Memory | Ledger | Arena) { return; }
        let plain = matches!(kind, Normal | Treasure | Start | Exit);
        if self.pools[r] && self.floor(r).iter().all(|&(x, y)| self.p.f.tiles[self.at(x, y)] != Tile::Water) { self.pool(r); }
        // Corners: webs where nobody goes, stacks where somebody works.
        let corners: Vec<(i32, i32)> = self.floor(r).into_iter().filter(|&(x, y)| self.free(r, x, y) && self.walls_by(x, y) == 2 && self.wall(x + 1, y) != self.wall(x - 1, y)).collect();
        // Who used a room had so much to put away, however many corners it was built with.
        let few = if self.p.f.site(r).purpose == Purpose::Any { 1. } else { (CORNERS / corners.len().max(1) as f32).smaller(1.) };
        for (x, y) in corners {
            let biome = self.p.f.built_at(self.at(x, y));
            let worked = matches!(biome, Biome::Timber | Biome::Stone | Biome::Cistern) && plain;
            if self.rng.chance(few * if worked { 0.3 } else { 0.08 }) {
                let kinds = if self.rng.chance(0.5 + 0.09 * self.depth as f32) { [Barrel, Barrel, Crate] } else { [Crate, Crate, Barrel] };
                let (dx, dy) = (if self.wall(x - 1, y) { 1 } else { -1 }, if self.wall(x, y - 1) { 1 } else { -1 });
                for ((x, y), k) in [(x, y), (x + dx, y), (x, y + dy)].into_iter().zip(kinds) { if !self.try_put(r, k, x, y) { break; } }
            } else if self.rng.chance(few * match biome { Biome::Stone | Biome::Bone => 0.4, Biome::Timber | Biome::Moss => 0.25, _ => 0.1 }) { self.try_put(r, Web, x, y); }
        }
        // Rubble lies against the wall it came out of.
        if self.rng.chance(match biome { Biome::Stone | Biome::Ember => 0.5, Biome::Bone | Biome::Moss => 0.35, _ => 0.15 }) { let n = self.rng.int(2, 4); self.heap(r, Rubble, n, |s, x, y| if s.walls_by(x, y) > 0 { 6. } else { 0. }); }
        if self.caps[r] {
            for _ in 0..self.rng.int(1, 2) { let n = self.rng.int(2, 4); self.heap(r, Mushroom, n, |s, x, y| s.walls_by(x, y) as f32 * 2. + if DIRS.iter().any(|d| s.p.f.tiles[s.at(x + d.0, y + d.1)] == Tile::Water) { 4. } else { 0. }); }
        }
        // A bite in the floor, between two things you would rather walk between. The Warden does not look down either.
        if kind == Normal && self.p.nodes[r].dist > 1 {
            if self.rng.chance(0.15 + self.depth as f32 * 0.1) {
                if let Some((x, y)) = self.spot(r, 9, |s, x, y| (-2i32..=2).filter(|d| s.solid(s.at(x + d, y))).count() as f32 * 2. - s.walls_by(x, y) as f32) {
                    for dx in 0..self.rng.int(2, 3) { self.try_put(r, Spikes, x + dx, y); }
                }
            } else if self.rng.chance(0.12 * self.depth as f32) { let n = self.rng.int(2, 4); self.heap(r, Flag, n, |s, x, y| -(s.walls_by(x, y) as f32)); }
        }
        if biome == Biome::Bone && plain { let n = self.rng.int(1, 3); self.heap(r, Bones, n, |s, x, y| s.walls_by(x, y) as f32); }
        // Those who found the traps first.
        let spikes: Vec<(i32, i32)> = self.floor(r).into_iter().filter(|&(x, y)| self.trap[self.at(x, y)]).collect();
        for (x, y) in spikes { if self.rng.chance(0.12) { let (dx, dy) = *self.rng.pick(&DIRS); self.try_put(r, Bones, x + dx, y + dy); } }
    }

    /// A few of one thing, together.
    fn heap(&mut self, r: usize, kind: ThingKind, n: i32, score: impl Fn(&Self, i32, i32) -> f32) {
        let Some((mut x, mut y)) = self.spot(r, 5, score) else { return };
        let mut left = n;
        for _ in 0..n * 4 {
            if left == 0 { break; }
            if self.try_put(r, kind, x, y) { left -= 1; }
            let (dx, dy) = *self.rng.pick(&DIRS);
            if self.inside(r, x + dx, y + dy) { (x, y) = (x + dx, y + dy); }
        }
    }

    /// A shallow, off-centre: loud to wade, so there is always a dry way round it.
    fn pool(&mut self, r: usize) {
        if self.rng.chance(0.3) { return; }
        let Some((cx, cy)) = self.spot(r, 9, |_, _, _| 0.) else { return };
        let (rx, ry) = (self.rng.int(2, 3), self.rng.int(1, 2));
        let wet: Vec<usize> = self.floor(r).into_iter().filter(|&(x, y)| self.free(r, x, y) && !self.bay(r, x, y) && self.door2(r, x, y) > 2 && ((x - cx) * ry).pow(2) + ((y - cy) * rx).pow(2) <= (rx * ry).pow(2) + 1).map(|(x, y)| self.at(x, y)).collect();
        if wet.len() < 5 { return; }
        for &i in &wet { self.trap[i] = true; }
        let dry = self.whole(r, true);
        for &i in &wet { self.trap[i] = false; if dry { self.p.f.tiles[i] = Tile::Water; } }
        if dry { self.marks.push((r, b't', cx, cy)); }
    }

    // ------------------------------------------------------------ what there is to want
    fn riches(&mut self, opts: Options) -> Option<()> {
        let f = &self.p.f;
        let rooms = f.rooms.len();
        let links: Vec<Vec<usize>> = f.rooms.iter().map(|r| r.links.clone()).collect();
        let from: Vec<Vec<i32>> = (0..rooms).map(|r| distances(&links, r)).collect();
        let want = f.toll + SPARE_GEMS + self.rng.int(0, 1) + opts.tally as i32;
        let toll = f.toll;
        // Gems go one at a time to whichever room is dearest and least served, so no single walk pays the door.
        let payers: Vec<usize> = (0..rooms).filter(|&r| matches!(self.kind(r), Normal | Treasure | Trap | Shrine)).collect();
        let (mut held, mut short) = (vec![0; rooms], 0);
        let (exit, straight) = (self.p.f.exit_room, from[0][self.p.f.exit_room]);
        let direct = |r: usize| from[0][r] + from[exit][r] == straight;
        for _ in 0..want {
            let mut order: Vec<(f32, usize)> = payers.iter().map(|&r| {
                let n = &self.p.nodes[r];
                let near: i32 = links[r].iter().map(|&o| held[o]).sum();
                let price = match n.kind { Treasure => 4., Trap => 4., Shrine => -1., _ => 0. } + match n.lane { Lane::Ear | Lane::Spur => 2.5, Lane::Long => 2., _ => 0.5 };
                let cap = if direct(r) && short + 1 >= toll { 30. } else { 0. };
                (price + n.heat + self.rng.unit() * 2. - held[r] as f32 * 4. - near as f32 * 1.1 - cap - if self.marks_in(r, b'$').is_empty() { 2.5 } else { 0. } - if n.dist < 2 { 1. } else { 0. }, r)
            }).collect();
            order.sort_by(|a, b| b.0.against(&a.0));
            let (r, (x, y)) = order.into_iter().find_map(|(_, r)| {
                let marks = self.marks_in(r, b'$');
                let at = if marks.is_empty() { self.spot(r, 12, |s, x, y| s.walls_by(x, y) as f32 + (s.door2(r, x, y) as f32).smaller(40.) * 0.1)? } else { *self.rng.pick(&marks) };
                Some((r, at))
            })?;
            self.put(r, Gem, x, y);
            held[r] += 1;
            short += direct(r) as i32;
            self.p.f.free_gems += 1;
        }

        // Chests: every hoard has one, and a few rooms besides.
        let mut spare = self.depth as i32 + 1;
        let mut order: Vec<usize> = (0..rooms).filter(|&r| matches!(self.kind(r), Normal | Treasure)).collect();
        self.rng.shuffle(&mut order);
        order.sort_by_key(|&r| (self.kind(r) != Treasure) as i32 * 2 + (held[r] > 0) as i32);
        for r in order {
            let hoard = self.kind(r) == Treasure;
            if spare == 0 && !hoard { break; }
            let Some(&(x, y)) = self.marks_in(r, b'c').first() else { continue };
            if self.try_put(r, Chest, x, y) && !hoard { spare -= 1; }
        }

        // The key hangs as far from its lock as the floor allows, on the other side of whatever is between.
        let vault = (0..rooms).find(|&r| self.kind(r) == Vault)?;
        let holders: Vec<usize> = (0..rooms).filter(|&r| matches!(self.kind(r), Normal | Treasure | Trap | Shrine | Memory | Ledger)).collect();
        let mut order: Vec<(f32, usize)> = holders.into_iter()
            .map(|r| (from[vault][r] as f32 * 1.5 + from[0][r].min(3) as f32 + self.p.nodes[r].heat * 1.5 - held[r] as f32 + self.rng.unit() * 2., r)).collect();
        order.sort_by(|a, b| b.0.against(&a.0));
        let (r, (x, y)) = order.into_iter().find_map(|(_, r)| {
            let marks: Vec<(i32, i32)> = self.marks_in(r, b'$').into_iter().chain(self.marks_in(r, b'c')).collect();
            let at = if marks.is_empty() { self.spot(r, 10, |s, x, y| s.walls_by(x, y) as f32 + (s.door2(r, x, y) as f32).smaller(40.) * 0.1)? } else { *self.rng.pick(&marks) };
            Some((r, at))
        })?;
        self.put(r, Key, x, y);

        // Veins run where the ore does, and show only in the dark. Whatever was written was written near them.
        let mut dark: Vec<usize> = (0..rooms).filter(|&r| matches!(self.kind(r), Normal | Treasure | Memory | Ledger)).collect();
        self.rng.shuffle(&mut dark);
        dark.sort_by_key(|&r| (self.glow(r) * 10. - self.p.f.nature_suits(r, [0., 0., RUNS, RUNS * 0.2])) as i32 - if self.marks_in(r, b'!').is_empty() { 0 } else { 6 });
        let mut veins = 1 + self.depth;
        for &r in &dark {
            if veins == 0 { break; }
            let mark = self.marks_in(r, b'!').first().copied();
            let want = self.rng.unit();
            let t = match mark { Some((x, y)) => self.side_of(r, x, y).map(|s| self.hang(r, Vein, x, y, s)), None => self.hang_along(r, Vein, None, want) };
            if let Some(t) = t { t.n = 1; veins -= 1; }
        }
        for &r in dark.iter().rev().take(2) { self.write(r, None); }
        Some(())
    }

    // ------------------------------------------------------------ who lives here
    fn people(&mut self) -> Option<()> {
        let (rooms, deep) = (self.p.f.rooms.len(), self.depth as usize);
        let has = |s: &Self, r: usize, k: ThingKind| s.p.f.things.iter().any(|t| t.room == r && t.kind == k);
        let mut wild: Vec<usize> = (0..rooms).filter(|&r| self.p.nodes[r].dist > 1 && matches!(self.kind(r), Normal | Trap | Treasure)).collect();
        if wild.is_empty() { return None; }
        self.rng.shuffle(&mut wild);
        // A trap room is dangerous enough, and its bare floor is spoken for; only what was drawn there lives there.
        let mut dens: Vec<usize> = wild.iter().copied().filter(|&r| self.kind(r) != Trap).collect();
        if dens.is_empty() { dens.clone_from(&wild); }

        // The Warden begins at the far end of the walk, and never at the stair itself.
        let walk = self.p.f.steps(self.p.f.start);
        let centre = |s: &Self, r: usize| { let m = &s.p.f.rooms[r]; (m.x + m.w / 2, m.y + m.h / 2) };
        let mut lairs: Vec<_> = (0..rooms).filter(|&r| self.p.nodes[r].dist > 1 && matches!(self.kind(r), Normal | Treasure | Memory | Ledger))
            .map(|r| (self.floor(r).iter().map(|&(x, y)| walk[self.at(x, y)]).filter(|&d| d < u16::MAX).max().unwrap_or(0) as i32 - if self.marks_in(r, b'E').is_empty() { 0 } else { 60 }, r)).collect();
        // Keep the farthest suitable room. If it is full, try the next before abandoning the floor.
        lairs.sort_unstable();
        let (lair, (x, y)) = lairs.into_iter().rev().find_map(|(_, r)| {
            let (cx, cy) = centre(self, r);
            let (x, y) = self.spot(r, 9, |_, x, y| -((x - cx).abs() + (y - cy).abs()) as f32)?;
            // A long route may fold back beside the entrance.
            let (dx, dy) = (x as f32 + 0.5 - self.p.f.start.0, y as f32 + 0.5 - self.p.f.start.1);
            let far = crate::tuning::WARDEN_FROM_START;
            (dx * dx + dy * dy >= far * far).then_some((r, (x, y)))
        })?;
        self.mob(MobKind::Warden, lair, x, y);

        // Watchers stand where they were drawn, and one more is posted on the short way if nobody drew enough.
        if deep > 1 {
            let mut posts = 0;
            for (r, _, x, y) in self.marks.clone().into_iter().filter(|m| m.1 == b'E') { if posts < deep { self.mob(MobKind::Sentry, r, x, y); posts += 1; } }
            let mut order: Vec<usize> = dens.iter().copied().filter(|&r| r != lair && self.kind(r) != Treasure && !self.p.f.spawns.iter().any(|m| m.room == r)).collect();
            order.sort_by_key(|&r| (self.p.nodes[r].lane != Lane::Short) as i32);
            for r in order {
                if posts + 1 >= deep.max(2) { break; }
                let (cx, cy) = centre(self, r);
                if let Some((x, y)) = self.spot(r, 12, |_, x, y| -((x - cx).abs() + (y - cy).abs()) as f32) { self.mob(MobKind::Sentry, r, x, y); posts += 1; }
            }
        }

        // Sleepers lie in twos, threes and fours, in the dark, beside what you came for: hottest rooms first, and a hall
        // may hold a second lot. Never where they can be seen from the way in.
        let mut order: Vec<(f32, usize)> = wild.iter().map(|&r| (self.p.nodes[r].heat + if has(self, r, Gem) { 0.5 } else { 0. } + if has(self, r, Key) { 0.4 } else { 0. } + self.rng.unit() * 0.6 - if r == lair { 0.5 } else { 0. }, r)).collect();
        order.sort_by(|a, b| b.0.against(&a.0));
        let light = lit(&self.p.f);
        let start = self.p.f.start;
        let hid = |s: &Self, x: i32, y: i32| !clear(&s.p.f, start.0, start.1, x as f32 + 0.5, y as f32 + 0.5, false);
        let mut left: i32 = [5, 8, 11][deep.min(3) - 1];
        // Where there are too few rooms far enough in, the nearer ones take them, behind something.
        let nigh: Vec<usize> = (0..rooms).filter(|&r| self.p.nodes[r].dist == 1 && self.kind(r) == Normal).collect();
        for round in 0..5 { for r in order.iter().map(|o| o.1).chain(nigh.iter().copied().filter(|_| round > 1)) {
            if left == 0 { break; }
            let big = self.floor(r).len() > HALL;
            if round > 0 && !big && round < 2 { continue; }
            let mut n = self.rng.int(2, if big { 4 } else { 3 }).smaller(left);
            if left - n == 1 { n += if n < 4 { 1 } else { -1 }; }
            let prize: Vec<(f32, f32)> = self.p.f.things.iter().filter(|t| t.room == r && matches!(t.kind, Gem | Key | Chest)).map(|t| (t.x, t.y)).collect();
            let far = move |x: i32, y: i32| prize.iter().map(|p| (p.0 - x as f32 - 0.5).abs() + (p.1 - y as f32 - 0.5).abs()).fold(20., Alike::smaller);
            let mut beds: Vec<(i32, i32)> = self.marks_in(r, b'Z').into_iter().filter(|&(x, y)| hid(self, x, y)).collect();
            if self.kind(r) == Trap && (beds.len() as i32) < n { continue; }
            beds.sort_by(|a, b| far(a.0, a.1).against(&far(b.0, b.1)));
            let mut lot: Vec<(i32, i32)> = vec![];
            for k in 0..n as usize {
                let near = |x: i32, y: i32| lot.iter().map(|b| (b.0 - x).abs() + (b.1 - y).abs()).min();
                // A drawn bed if it is by the others; or else a corner within reach of them.
                let bed = beds.iter().copied().find(|&(x, y)| near(x, y).is_none_or(|d| d > 0 && d < 9));
                let at = bed.or_else(|| self.spot(r, 12, |s, x, y| {
                    s.walls_by(x, y) as f32 * 1.5 - if light[s.at(x, y)] { 3. } else { 0. } - if hid(s, x, y) { 0. } else { 99. }
                        - near(x, y).map_or((far(x, y) - 2.5).abs(), |d| (d as f32 - 2.5).abs() * 1.5)
                }).filter(|&(x, y)| hid(self, x, y)));
                let Some(at) = at else { if k == 1 { lot.clear(); } break };
                beds.retain(|&b| b != at);
                lot.push(at);
            }
            if lot.len() < 2 { continue; }
            left -= lot.len() as i32;
            for (x, y) in lot { self.mob(MobKind::Bonehand, r, x, y); }
        } }
        // The beds nobody is in still say who sleeps here.
        for (r, _, x, y) in self.marks.clone().into_iter().filter(|m| m.1 == b'Z') { if self.free(r, x, y) && self.rng.chance(0.5) { self.put(r, Bones, x, y); } }

        let mut rats = 2 + deep;
        for (r, _, x, y) in self.marks.clone().into_iter().filter(|m| m.1 == b'R') { if rats > 0 && self.p.nodes[r].dist > 1 { self.mob(MobKind::Rat, r, x, y); rats -= 1; } }
        for k in 0..rats { let r = dens[(k + 1) % dens.len()]; if let Some((x, y)) = self.spot(r, 9, |s, x, y| s.walls_by(x, y) as f32 * 2.) { self.mob(MobKind::Rat, r, x, y); } }

        // Moths by a flame, bats where there is none, toads where it is wet.
        let mut bright: Vec<usize> = dens.iter().copied().filter(|&r| self.p.f.things.iter().any(|t| t.room == r && (t.kind == Torch || t.kind == Brazier && t.on))).collect();
        if bright.is_empty() { bright.clone_from(&dens); }
        for k in 0..deep.min(2) {
            let r = bright[k % bright.len()];
            let light = self.p.f.things.iter().find(|t| t.room == r && (t.kind == Torch || t.kind == Brazier && t.on)).map_or(centre(self, r), |t| (t.x as i32, t.y as i32));
            if let Some((x, y)) = self.spot(r, 9, |_, x, y| -((x - light.0).abs() + (y - light.1).abs()) as f32) { self.mob(MobKind::Moth, r, x, y); }
        }
        let mut dim = dens.clone();
        dim.sort_by_key(|&r| (self.glow(r) * 10.) as i32);
        for k in 0..deep { let r = dim[k % dim.len()]; if let Some((x, y)) = self.spot(r, 12, |s, x, y| -(s.walls_by(x, y) as f32)) { self.mob(MobKind::Bats, r, x, y); } }
        for (r, _, x, y) in self.marks.clone().into_iter().filter(|m| m.1 == b't') { if self.p.nodes[r].dist > 0 && !self.solid(self.at(x, y)) { self.mob(MobKind::Toad, r, x, y); } }

        // Still water in the upper galleries breeds toads, even in a room built for another purpose.
        // Leave the deepest pools to the creatures that live below.
        if deep < FLOORS as usize {
            let mut left = deep;
            for &r in &dens {
                if left == 0 { break; }
                let wet = self.floor(r).into_iter().filter(|&(x, y)| {
                    let i = self.at(x, y);
                    self.p.f.tiles[i] == Tile::Water && !self.taken[i] && !self.solid(i) && self.door2(r, x, y) >= 9
                }).max_by_key(|&(x, y)| self.door2(r, x, y));
                // A pool may dry up. Moss and cistern rooms still shelter toads in their dampest corners.
                let shelter = || {
                    if !matches!(self.p.f.rooms[r].biome, Biome::Moss | Biome::Cistern) { return None; }
                    self.floor(r).into_iter().filter(|&(x, y)| self.free(r, x, y) && !self.kept[self.at(x, y)] && self.door2(r, x, y) >= 9)
                        .max_by_key(|&(x, y)| (self.p.f.nature.at(x as f32 + 0.5, y as f32 + 0.5, crate::nature::Bent::Wet) * 255.) as u8)
                };
                if let Some((x, y)) = wet.or_else(shelter) { self.mob(MobKind::Toad, r, x, y); left -= 1; }
            }
        }

        // The thief keeps its nest off the beaten track.
        if deep > 1 {
            let mut order = wild.clone();
            order.sort_by_key(|&r| (self.p.nodes[r].lane == Lane::Short) as i32 * 3 + (self.kind(r) != Normal) as i32 + (r == lair) as i32 - self.p.nodes[r].dist.min(2));
            let (r, (x, y)) = order.into_iter().find_map(|r| self.spot(r, 12, |s, x, y| s.walls_by(x, y) as f32 * 4.).map(|p| (r, p)))?;
            self.put(r, Nest, x, y);
        }
        Some(())
    }

    // ------------------------------------------------------------ between rooms
    fn passage(&mut self, k: usize) {
        let w = &self.p.ways[k];
        let (a, b, hidden, tiles, nooks) = (w.a, w.b, w.hidden, w.tiles[..w.core].to_vec(), w.nooks.clone());
        let glow = (self.glow(a) + self.glow(b)) / 2.;
        for (n, (x, y)) in nooks.into_iter().enumerate() {
            let i = self.at(x, y);
            if self.solid(i) || self.taken[i] { continue; }
            // Somewhere to stand while it goes by: the first nook in a passage always has a barrel at its mouth.
            let kind = if n == 0 || self.rng.chance(0.6) { Barrel } else { Statue };
            self.put(a, kind, x, y);
        }
        // Light, if any, burns in the middle of the longest stretch and leaves both ends dark.
        let doors: Vec<(f32, f32)> = self.p.f.doors.iter().map(|d| d.center()).collect();
        let away = |x: i32, y: i32| doors.iter().map(|d| (d.0 - x as f32 - 0.5).abs() + (d.1 - y as f32 - 0.5).abs()).fold(99., Alike::smaller);
        // Every wall along the way: how far from a door, and better still if it is what you walk towards.
        let mut faces: Vec<(i32, i32, usize, f32, f32)> = vec![];
        if !hidden { for &(x, y) in &tiles { if self.solid(self.at(x, y)) || away(x, y) < 2. { continue; } for (s, &(dx, dy)) in DIRS.iter().enumerate() {
            if !self.wall(x - dx, y - dy) || !self.bare(x - dx, y - dy, s) { continue; }
            let ahead = (1..=5).all(|k| { let i = self.at(x + dx * k, y + dy * k); self.p.f.tiles[i].open() && self.p.f.room_at[i] < 0 && self.p.f.door_at[i] < 0 });
            faces.push((x - dx, y - dy, s, away(x, y), away(x, y) + if ahead { 6. } else { 0. }));
        } } }
        if !hidden && tiles.len() > 24 && self.rng.chance(glow * 0.75) {
            let face = faces.iter().copied().filter(|f| f.3 > 3.).max_by(|a, b| a.4.against(&b.4));
            if let Some((x, y, s, ..)) = face { self.hang(a, Torch, x, y, s); }
        }
        // At the end of a straight, something to know the place by.
        let mut ends: Vec<_> = faces.into_iter().filter(|f| f.4 - f.3 > 4.).collect();
        self.rng.shuffle(&mut ends);
        for (x, y, s, ..) in ends { if !self.p.ways[k].dug && self.bare(x, y, s) && self.rng.chance(0.5) { let kind = if self.rng.chance(0.75) { Banner } else { Shelf }; self.hang(a, kind, x, y, s); } }
        let litter = |b: Biome| match b { Biome::Moss | Biome::Cistern => Mushroom, Biome::Bone => Bones, Biome::Timber => Web, _ => Rubble };
        for _ in 0..tiles.len() / 14 {
            let (x, y) = *self.rng.pick(&tiles);
            let i = self.at(x, y);
            if self.taken[i] || self.p.f.door_at[i] >= 0 || self.walls_by(x, y) == 0 || away(x, y) < 2. { continue; }
            let kind = if self.rng.chance(0.6) { self.p.f.nature_litter(x, y).unwrap_or(litter(self.p.f.built_at(i))) } else if self.walls_by(x, y) > 1 { Web } else { Bones };
            self.put(a, kind, x, y);
        }
    }
}

/// Tiles within reach of a light that burns from the first moment.
pub fn lit(f: &crate::map::Floor) -> Vec<bool> {
    let mut out = vec![false; f.tiles.len()];
    for t in &f.things {
        let (r, x, y) = match t.kind { Torch => (4.5, t.x + t.out().0 * 0.4, t.y + t.out().1 * 0.4), Brazier if t.on => (5.5, t.x, t.y), Shopkeeper => (4., t.x, t.y), _ => continue };
        let n = r as i32 + 1;
        for ty in t.y as i32 - n..=t.y as i32 + n { for tx in t.x as i32 - n..=t.x as i32 + n {
            if tx < 0 || ty < 0 || tx >= f.w || ty >= f.h { continue; }
            let i = (ty * f.w + tx) as usize;
            let (cx, cy) = (tx as f32 + 0.5, ty as f32 + 0.5);
            if out[i] || !f.tiles[i].open() || (cx - x).raised(2) + (cy - y).raised(2) > r * r { continue; }
            // Doors are shut to begin with, and light does not pass them.
            out[i] = clear(f, x, y, cx, cy, true) && f.door_at[i] < 0 && (f.room_at[i] == f.room_at[f.idx(x, y)]);
        } }
    }
    out
}

/// Is this door one a player can simply open, or walk through?
pub fn plain(k: DoorKind) -> bool { matches!(k, DoorKind::Door | DoorKind::Arch) }
