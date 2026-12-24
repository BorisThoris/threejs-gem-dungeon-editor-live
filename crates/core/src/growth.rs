//! What grows. It stands in cells like what runs (`wet`), in a map of its own, so that it can stand over a pool and drink it.
//! It spreads only to where there is something for it to live on, and what that is, what eats it and what burns it is all in
//! the bank. A few cells are looked at in a step, so a floor full of it costs what an empty one does.

use crate::blame::Spark;
use crate::ether::{Grain, Mind};
use crate::map::*;
use crate::nav::clear;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::growth::*;
use crate::tuning::wet::CELLS;
use gem_matter::bank::{Grows, MEETINGS};
use gem_matter::{Can, Meet, Stuff, meet};
use std::f32::consts::{PI, TAU};

/// What `s` does where it has taken hold, if it is a stuff that does.
fn grows(s: Stuff) -> Option<Grows> { s.row().grows }
fn feeds(s: Stuff, on: Stuff) -> bool { meet(s, on) == Some((Meet::Feed, true)) }
/// The same for the same two numbers every time.
fn dice(a: u32, b: u32) -> u32 { let h = (a ^ b.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0x9e37_79b1); (h ^ h >> 15).wrapping_mul(0xc2b2_ae35) >> 8 }

impl World {
    /// How thick anything grows at a point, 0 to 1.
    pub fn grown(&self, x: f32, y: f32) -> f32 { self.growth.at(x, y).map_or(0., |g| g.1) }
    /// Whether what is small, or a crack in a wall, is behind it.
    pub fn overgrown(&self, x: f32, y: f32) -> bool { self.grown(x, y) >= HIDES }
    /// A crack nobody can see for what grows over it.
    pub fn door_overgrown(&self, d: &Door) -> bool {
        let ((x, y), (a, b)) = (d.center(), if d.across { (1., 0.) } else { (0., 1.) });
        d.kind == DoorKind::Crack && d.open == 0. && [1., -1.].into_iter().any(|k| [-0.5, 0.5].into_iter().filter(|o| self.overgrown(x + a * k * 0.8 + b * o, y + b * k * 0.8 + a * o)).count() == 2)
    }
    /// How much is left of a footstep here.
    pub(crate) fn growth_hush(&self, x: f32, y: f32) -> f32 { self.growth.at(x, y).and_then(|(s, d)| Some(1. - grows(s)?.hush * d)).unwrap_or(1.) }
    /// Whether the dead lie still here.
    pub(crate) fn growth_holds(&self, x: f32, y: f32) -> bool { self.growth.at(x, y).is_some_and(|(s, d)| d > HOLDS && grows(s).is_some_and(|g| g.holds)) }
    /// How long what grows on a tile would burn, in seconds.
    pub(crate) fn growth_fuel(&self, tx: i32, ty: i32) -> f32 {
        if self.growth.cells.is_empty() { return 0.; }
        Stuff::ALL.into_iter().filter_map(|s| Some((s, grows(s)?))).map(|(s, g)| g.fuel * (self.growth.on(tx, ty, |o| o == s) / ((CELLS * CELLS) as f32 * 0.4)).min(1.)).fold(0., f32::max)
    }
    /// The tile has burnt out.
    pub(crate) fn growth_burnt(&mut self, tx: i32, ty: i32) { self.growth.drain(tx, ty, f32::MAX, |s| meet(s, Stuff::Ember) == Some((Meet::Light, true))); }

    /// Whether anything could stand in a cell: open floor, and not behind what is shut.
    fn growth_room(&self, x: f32, y: f32) -> bool {
        let t = self.floor.tile(x, y);
        if !t.open() || t == Tile::Water || self.stream_deep(x, y) > 0. { return false; }
        let i = self.floor.idx(x, y);
        self.floor.door_at.get(i).is_none_or(|d| *d < 0)
    }
    /// Sets a round patch of it down, thick in the middle, over so many cells.
    pub(crate) fn growth_sow(&mut self, s: Stuff, x: f32, y: f32, cells: f32) {
        if grows(s).is_none() { return; }
        let (k, r) = (CELLS as f32, (cells / PI).sqrt());
        let n = (r * 1.3 + 1.).ceil() as i32;
        let room = self.floor.room_of(x, y);
        for j in -n..=n { for i in -n..=n {
            let (cx, cy) = (x + i as f32 / k, y + j as f32 / k);
            if cx < 0. || cy < 0. || cx >= self.floor.w as f32 || cy >= self.floor.h as f32 { continue; }
            let d = (i as f32).hypot(j as f32) / (r * (0.75 + 0.5 * self.growth.whim(cx, cy)));
            if d > 1. || self.growth.cells.len() >= GROWTH_MAX || !self.growth_room(cx, cy) || self.floor.room_of(cx, cy) != room || !clear(&self.floor, x, y, cx, cy, false) { continue; }
            let at = self.growth.cell(cx, cy);
            let deep = (1.15 - 0.6 * d).min(1.);
            if self.growth.place(at).is_none_or(|p| self.growth.cells[p].deep < deep) { self.growth.put(at, s, deep); }
        } }
    }

    /// What was growing before anybody came. The floor says where: by water, over cracks where it is damp, round mushrooms.
    pub(crate) fn growth_lay(&mut self) {
        self.moss_lay();
        let damp = |w: &World, r: i32| r >= 0 && matches!(w.floor.rooms[r as usize].biome, Biome::Moss | Biome::Cistern);
        for m in self.floor.made.clone() { for l in &m.lies { self.growth_sow(l.stuff, l.x, l.y, l.much); } }
        for d in self.floor.doors.clone() {
            if d.kind != DoorKind::Crack { continue; }
            let ((x, y), (a, b)) = (d.center(), if d.across { (1., 0.) } else { (0., 1.) });
            for k in [0.6, -0.6] { let (x, y) = (x + a * k * 1.6, y + b * k * 1.6); if damp(self, self.floor.room_of(x, y)) { for o in [-0.5, 0.5] { self.growth_sow(Stuff::Creeper, x + b * o, y + a * o, 26.); } } }
        }
        let start = self.floor.start;
        // Those that somebody drew count first.
        let mut caps: Vec<usize> = (0..self.floor.things.len()).filter(|&i| self.floor.things[i].kind == ThingKind::Sporecap).collect();
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            let (x, y, r) = (t.x, t.y, t.room);
            if t.gone || t.kind != ThingKind::Mushroom || self.growth.cells.len() > SOWN { continue; }
            let roll = dice(i as u32, self.seed);
            if roll.is_multiple_of(3) { self.growth_sow(Stuff::Fungus, x, y, 9.); }
            // Some of them are not mushrooms.
            let far = |a: (f32, f32), d: f32| (a.0 - x).hypot(a.1 - y) > d;
            if (roll / 3).is_multiple_of(6) && caps.len() < CAPS_MAX && far(start, 6.) && self.floor.rooms[r].kind == RoomKind::Normal && self.floor.doors.iter().all(|d| far(d.center(), 1.8)) && caps.iter().all(|c| far((self.floor.things[*c].x, self.floor.things[*c].y), 3.)) {
                self.floor.things[i].kind = ThingKind::Sporecap;
                caps.push(i);
            }
        }
        self.sim.caps = caps;
        for i in 0..self.floor.tiles.len() {
            if self.growth.cells.len() > SOWN { break; }
            let (x, y) = ((i as i32 % self.floor.w) as f32 + 0.5, (i as i32 / self.floor.w) as f32 + 0.5);
            if dice(i as u32, self.seed ^ 7) % 5 < 2 && damp(self, self.floor.room_of(x, y)) && self.growth_room(x, y) && self.by_water(x, y, 1.) { self.growth_sow(Stuff::Creeper, x, y, 10.); }
        }
        self.growth_glows();
    }
    fn by_water(&self, x: f32, y: f32, d: f32) -> bool { [(d, 0.), (-d, 0.), (0., d), (0., -d)].into_iter().any(|o| self.watery(x + o.0, y + o.1)) }

    /// What there is here for it to live on, if anything.
    fn growth_food(&self, s: Stuff, x: f32, y: f32) -> Option<Stuff> {
        if let Some((on, _)) = self.pools.at(x, y) && feeds(s, on) { return Some(on); }
        if feeds(s, Stuff::Water) && self.by_water(x, y, 0.7) { return Some(Stuff::Water); }
        let at = self.growth.cell(x, y);
        self.sim.rot.binary_search_by_key(&at, |r| r.0).ok().map(|i| self.sim.rot[i].1).filter(|on| feeds(s, *on))
    }

    pub(crate) fn growth_step(&mut self) {
        self.caps_step();
        if self.growth.cells.is_empty() { return; }
        if self.sim.beat.is_multiple_of(32) { self.growth_rot(); self.growth_glows(); }
        for _ in 0..self.growth.cells.len().div_ceil(LOOKS) {
            if self.growth.cells.is_empty() { break; }
            let i = self.growth.next % self.growth.cells.len();
            self.growth.next = i + 1;
            self.growth_look(i);
        }
    }
    /// About once a second for each cell.
    fn growth_look(&mut self, i: usize) {
        let c = self.growth.cells[i];
        let (x, y) = self.growth.spot(c.at);
        if self.kept(x, y) || self.untold(x, y) { return; }
        let under = self.pools.at(x, y).map(|p| p.0);
        if let Some(u) = under {
            let eaten = meet(u, c.stuff) == Some((Meet::Eat, true));
            if eaten { self.came(u, c.stuff, x, y); }
            if eaten || u.row().warmth.melts.is_some() { self.growth.lift(c.at, WITHERS); return; }
        }
        let Some(food) = self.growth_food(c.stuff, x, y) else { return };
        self.came(c.stuff, food, x, y);
        if under == Some(food) { self.pools.lift(self.growth.cell(x, y), SIPS.min(self.pools.at(x, y).map_or(0., |p| p.1))); }
        self.growth.cells[i].deep = (c.deep + THICKENS).min(1.);
        // Thick enough, it puts out a runner now and then, and it takes where there is more of the same.
        let roll = dice(c.at, self.sim.beat);
        if c.deep < 0.5 || !roll.is_multiple_of(RUNNERS) || self.growth.cells.len() >= GROWTH_MAX { return; }
        let k = 1. / CELLS as f32;
        let (dx, dy) = [(k, 0.), (-k, 0.), (0., k), (0., -k)][(roll / RUNNERS % 4) as usize];
        let (nx, ny) = (x + dx, y + dy);
        if self.growth_room(nx, ny) && self.growth.at(nx, ny).is_none() && self.growth_food(c.stuff, nx, ny).is_some() { let at = self.growth.cell(nx, ny); self.growth.put(at, c.stuff, 0.12); }
    }
    /// Which cells have something of the dead lying in them, for what lives on that.
    fn growth_rot(&mut self) {
        let mut rot = std::mem::take(&mut self.sim.rot);
        rot.clear();
        let eaten = |s: Stuff| s.row().flow.is_none() && MEETINGS.iter().any(|m| m.1 == s && m.2 == Meet::Feed);
        rot.extend(self.grains.iter().filter(|g| matches!(g.mind, Mind::Lie | Mind::Creep) && eaten(g.stuff)).map(|g| (self.growth.cell(g.x, g.y), g.stuff)));
        rot.sort_unstable_by_key(|r| (r.0, r.1 as u8));
        rot.dedup_by_key(|r| r.0);
        self.sim.rot = rot;
    }
    /// Where enough of what shines stands together to light a place, and how far.
    fn growth_glows(&mut self) {
        let mut all = std::mem::take(&mut self.sim.glows);
        all.clear();
        for c in self.growth.cells.iter().filter(|c| c.deep > 0.4 && grows(c.stuff).is_some_and(|g| g.light > 0)) {
            let (x, y) = self.growth.spot(c.at);
            match all.iter_mut().find(|g| (g.0 - x).hypot(g.1 - y) < 1.4) {
                Some(g) => { g.2 += c.deep; let k = c.deep / g.2; (g.0, g.1) = (g.0 + (x - g.0) * k, g.1 + (y - g.1) * k); }
                None => if all.len() < 48 { all.push((x, y, c.deep)); },
            }
        }
        all.retain(|g| g.2 > GLOWS);
        self.sim.glows = all;
    }
    /// The nearest few of them, as lights: they show the way, and whoever stands in it.
    pub(crate) fn growth_lights(&self, out: &mut Vec<Light>) {
        let (px, py) = (self.player.x, self.player.y);
        let mut near: Vec<(f32, Light)> = self.sim.glows.iter().map(|g| ((g.0 - px).hypot(g.1 - py), Light { x: g.0, y: g.1, h: 0.3, radius: (1.3 + g.2.sqrt() * 0.4).min(3.4), kind: LightKind::Glow })).filter(|g| g.0 < 20.).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.extend(near.into_iter().take(GLOWS_SEEN).map(|g| g.1));
        // Well over its back, or it would be nothing but a glare.
        for m in self.mobs.iter().filter(|m| m.fed > 0.1 && !m.gone && m.mode != Mode::Dead && (m.x - px).hypot(m.y - py) < 20.) { out.push(Light { x: m.x, y: m.y, h: 0.85, radius: 1. + 1.8 * m.fed.min(1.), kind: LightKind::Glow }); }
    }

    /// Something cold is by: `secs` of it.
    pub(crate) fn growth_chill(&mut self, x: f32, y: f32, r: f32, secs: f32) {
        let all: Vec<u32> = self.chilled(x, y, r).collect();
        for cell in all { let p = self.growth.spot(cell); if self.growth.at(p.0, p.1).is_some() { self.growth.lift(cell, FROST_KILLS * secs); } }
    }
    /// What grows where something that cold gets at it.
    pub(crate) fn chilled(&self, x: f32, y: f32, r: f32) -> impl Iterator<Item = u32> + '_ {
        let k = CELLS as f32;
        let n = if self.growth.cells.is_empty() { -1 } else { (r * k).ceil() as i32 };
        (-n..=n).flat_map(move |j| (-n..=n).map(move |i| (i, j))).filter_map(move |(i, j)| {
            let (cx, cy) = (x + i as f32 / k, y + j as f32 / k);
            ((i as f32).hypot(j as f32) <= r * k && self.growth.at(cx, cy).is_some() && clear(&self.floor, x, y, cx, cy, false)).then(|| self.growth.cell(cx, cy))
        })
    }
    /// A blade goes through it. What was behind it can be seen.
    pub(crate) fn growth_cut(&mut self, reach: f32, arc: f32) -> usize {
        if self.growth.cells.is_empty() { return 0; }
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let hid: Vec<usize> = (0..self.floor.doors.len()).filter(|i| self.door_overgrown(&self.floor.doors[*i])).collect();
        let r = reach.min(CUTS);
        let k = CELLS as f32;
        let n = (r * k).ceil() as i32;
        let mut cut = 0;
        for j in -n..=n { for i in -n..=n {
            let (dx, dy) = (i as f32 / k, j as f32 / k);
            let (cx, cy, d) = (x + dx, y + dy, dx.hypot(dy));
            if d > r || d > 0.4 && angle_gap(dy.atan2(dx), face) > arc { continue; }
            let Some((s, _)) = self.growth.at(cx, cy) else { continue };
            if !clear(&self.floor, x, y, cx, cy, false) { continue; }
            self.growth.lift(self.growth.cell(cx, cy), 1.);
            cut += 1;
            let a = self.growth.whim(cx, cy) * TAU;
            if cut % 2 == 0 && let Some(g) = grows(s) { self.free(Grain::dust(cx, cy, 0.15, (a.cos() * 0.8, a.sin() * 0.8, 1.6), s, g.rgb)); }
        } }
        if cut == 0 { return 0; }
        self.emit(Ev::Reap, x + face.cos(), y + face.sin(), cut as f32);
        for i in hid { if !self.door_overgrown(&self.floor.doors[i]) { self.floor.doors[i].seen = true; self.say("Behind the creeper the wall is cracked."); } }
        cut
    }

    // ------------------------------------------------------------ spore caps
    /// Whoever comes near one sets it swelling, and has that long to be somewhere else.
    fn caps_step(&mut self) {
        let mut k = 0;
        while k < self.sim.caps.len() {
            let i = self.sim.caps[k];
            // The floor owns what stands on it: one that has been taken off it is no longer here to go off.
            let Some(t) = self.floor.things.get(i).filter(|t| t.kind == ThingKind::Sporecap) else { self.sim.caps.swap_remove(k); continue };
            let (x, y) = (t.x, t.y);
            if t.gone { self.sim.caps.swap_remove(k); self.cap_bursts(x, y); continue; }
            k += 1;
            // The first cut lets it out.
            if self.prop(i).is_some_and(|p| (p.body.left as usize) < p.body.skin.len()) { self.floor.things[i].gone = true; }
            else if t.state == 0 {
                if self.kept(x, y) { continue; }
                // What lives down here goes round them, or there would be none left.
                let near = |a: f32, b: f32| (a - x).hypot(b - y) < CAP_FEELS;
                if near(self.player.x, self.player.y) && self.player.moving || self.mobs.iter().any(|m| m.grounded() && m.moving && !crate::appetite::small(m.kind) && near(m.x, m.y)) { let t = &mut self.floor.things[i]; (t.state, t.t) = (1, 0.); self.emit(Ev::Swell, x, y, 0.); }
            } else {
                let t = &mut self.floor.things[i];
                t.t += DT;
                if t.t >= CAP_SWELLS { t.gone = true; }
            }
        }
    }
    /// Spores: they close a throat, they knock what walks off its stroke, and near a flame they are fire.
    fn cap_bursts(&mut self, x: f32, y: f32) {
        self.emit(Ev::Burst, x, y, 0.);
        let rgb = grows(Stuff::Fungus).map_or([200; 3], |g| g.rgb);
        for k in 0..26 { let a = k as f32 * 2.4; let v = 0.6 + 1.6 * (dice(k, self.sim.beat) % 100) as f32 / 100.; self.free(Grain::dust(x, y, 0.4, (a.cos() * v, a.sin() * v, 1.2 + v), Stuff::Fungus, rgb)); }
        let reached = |w: &World, a: f32, b: f32| (a - x).hypot(b - y) < SPORES && clear(&w.floor, x, y, a, b, false);
        if reached(self, self.player.x, self.player.y) && self.phase == Phase::Play { self.player.mire_until = self.player.mire_until.max(self.time + CHOKES); self.say("Spores. Your chest shuts, and your legs with it."); }
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            // Whoever has arms to swing loses its swing.
            let swings = crate::ether::burnable(m.kind) && gem_matter::anatomy(m.figure()).organs.iter().any(|o| o.can == Can::Claw);
            if swings && m.fightable() && !matches!(m.mode, Mode::Sleep | Mode::Rise) && m.h < 1. && reached(self, m.x, m.y) { self.mobs[i].reel(CHOKES * 0.6); }
        }
        let lit = self.fires.iter().any(|f| reached(self, f.x as f32 + 0.5, f.y as f32 + 0.5)) || self.floor.things.iter().any(|t| is_alight(t) && !t.gone && reached(self, t.x, t.y)) || self.time < self.player.blade_lit_until && reached(self, self.player.x, self.player.y);
        if lit { for (a, b) in [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)] { if reached(self, x + a, y + b) { self.ignite_by(x + a, y + b, CAP_BURNS, Spark::Stray); } } }
        self.growth_sow(Stuff::Fungus, x, y, 7.);
    }
}
