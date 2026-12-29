//! What running water does to whatever is in it: it carries along what is light, washes away what is spilt, puts out what
//! burns, and makes a crust of slag that is a dam. It asks what a thing is made of, what it weighs, and how deep and fast the
//! water is there (`crate::stream`), and never what the thing is called.
//!
//! What is poured in is no pool: it is so much of a stuff on its way from tile to tile, `Streams::adrift`. Oil keeps, and can
//! burn as it goes; what mixes with water is thinner with every tile, and soon nothing.

use gem_matter::same::Alike;
use crate::flow::Why;
use crate::map::*;
use crate::state::*;
use crate::tuning::{DT, stream::*, flow::CRUST as CLINKER, wet::CELLS};
use gem_matter::bank::{meet, runs};
use crate::ether::Mind;
use gem_matter::{Meet, Stuff, V};

/// So much of something in the water.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Adrift { pub stuff: Stuff, pub much: f32, /// Which reach, and how far along it, 0 to 1.
    pub on: u32, pub along: f32, /// It burns as it goes.
    pub lit: bool }
impl Adrift {
    pub(crate) fn floats(&self) -> bool { gem_matter::laws::floats_on(self.stuff) }
}
crate::pack::pack!(Adrift { stuff, much, on, along, lit });

impl World {
    /// Water that stands or runs, whatever may lie on top of it.
    pub fn watery(&self, x: f32, y: f32) -> bool { self.floor.tile(x, y) == Tile::Water || self.stream_deep(x, y) > 0. }
    /// How fast what floats there goes, in tiles a second. Shallow water has less of a hold on things.
    pub fn current(&self, x: f32, y: f32) -> (f32, f32) {
        let Some(r) = self.streams.at(&self.floor, x, y) else { return (0., 0.) };
        let v = r.speed * ((r.z - r.bed) / STANDS).smaller(1.);
        let mut v = (r.dir.0 * v, r.dir.1 * v);
        // Where a fall comes down it goes away from there on both sides, and what is behind that back to the rock.
        if r.pool { for l in self.streams.falls.iter().filter(|l| l.drop() > VEILS && (l.foot - r.z).abs() < LEVEL) {
            let (dx, dy) = (x - l.x, y - l.y);
            let out = dx * l.dir.0 + dy * l.dir.1 - l.throw;
            if (dx * l.dir.1 - dy * l.dir.0).abs() > 0.5 || out.abs() > BOILS_OUT { continue; }
            let k = BOILS * l.open_share() * (1. - out.abs() / BOILS_OUT) * if out < 0. { -0.5 } else { 1. };
            v = (v.0 + l.dir.0 * k, v.1 + l.dir.1 * k);
        } }
        v
    }
    /// How much of a hold the ground gives whoever stands in it, up to the neck: 1 is none.
    fn borne(&self, x: f32, y: f32) -> f32 { TUGS + (1. - TUGS) * ((self.stream_deep(x, y) - WAIST) / WAIST).clamp(0., 1.) * 0.7 }
    /// How long what is adrift on a tile would burn there.
    pub(crate) fn adrift_fuel(&self, x: f32, y: f32) -> f32 {
        if self.streams.adrift.is_empty() { return 0.; }
        let at = self.floor.idx(x, y) as u32;
        let much: f32 = self.streams.adrift.iter().filter(|a| { let r = &self.streams.reaches[a.on as usize]; r.at == at && !r.top }).map(|a| a.stuff.row().flow.map_or(0., |f| f.fuel) * a.much).sum();
        if much > 0. { much.clamp(0.3, SLICK_BURNS) } else { 0. }
    }
    /// Something is poured into running water. Says what is left over, which is nothing but where a crust has filled the place.
    pub(crate) fn stream_drinks(&mut self, s: Stuff, x: f32, y: f32, much: f32) -> f32 {
        let Some(on) = self.streams.place(&self.floor, x, y) else { return much };
        if let Some((Meet::Set(into), true)) = meet(s, Stuff::Water) {
            let from = self.pools.cell(x, y);
            let mut cells: Vec<u32> = self.pools.tile(x.floor() as i32, y.floor() as i32).filter(|c| self.pools.place(*c).is_none()).collect();
            cells.sort_by_key(|c| { let k = |a: u32| (a as i32 % self.pools.w, a as i32 / self.pools.w); let (a, b) = (k(*c), k(from)); ((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2), *c) });
            let most = CLINKER.row().flow.map_or(0., |f| f.stands);
            let mut left = much;
            for c in cells {
                if left < 1e-4 { break; }
                let n = left.smaller(most);
                if !self.pools.put(c, CLINKER, n) { break; }
                self.pools.run.came(CLINKER, n);
                self.pools.run.went(s, n, Why::Set);
                self.set_hard(c, into);
                left -= n;
            }
            self.came(s, Stuff::Water, x, y);
            return left;
        }
        self.pools.run.went(s, much, Why::Sunk);
        if s != Stuff::Water {
            match self.streams.adrift.iter_mut().find(|a| a.on == on && a.stuff == s) {
                Some(a) => a.much += much,
                None => if self.streams.adrift.len() < ADRIFT { self.streams.adrift.push(Adrift { stuff: s, much, on, along: 0., lit: false }); }
            }
        }
        0.
    }

    pub(crate) fn torrent_step(&mut self) {
        if self.streams.reaches.is_empty() { return; }
        self.torrent_pulls();
        if self.streams.beat() % BEAT != 0 { return; }
        // What the water has come to is in it now.
        for i in (0..self.pools.cells.len()).rev() {
            let Some(c) = self.pools.cells.get(i).copied() else { continue };
            let (x, y) = self.pools.spot(c.at);
            if runs(c.stuff) == 0. || self.stream_deep(x, y) <= 0. { continue; }
            let c = self.pools.take(i);
            for (s, much) in [Some((c.stuff, c.deep)), c.under].into_iter().flatten() { let left = self.stream_drinks(s, x, y, much); self.pools.run.went(s, left, Why::Lost); }
        }
        self.torrent_drifts();
        let mut out = vec![];
        for f in &self.fires { let (x, y) = (f.x as f32 + 0.5, f.y as f32 + 0.5); if self.stream_deep(x, y) > 0. && self.adrift_fuel(x, y) <= 0. { out.push((f.x, f.y)); } }
        for (x, y) in out {
            if let Some(f) = self.fires.iter_mut().find(|f| (f.x, f.y) == (x, y)) { f.fuel = 0.; }
            self.sim.doused.push((x, y));
            self.steam(x as f32 + 0.5, y as f32 + 0.5);
        }
    }

    /// Everything adrift, a little further down.
    fn torrent_drifts(&mut self) {
        let secs = BEAT as f32 * DT;
        let mut all = std::mem::take(&mut self.streams.adrift);
        all.retain_mut(|a| {
            let r = self.streams.reaches[a.on as usize];
            let (x, y) = ((r.at as i32 % self.floor.w) as f32 + 0.5, (r.at as i32 / self.floor.w) as f32 + 0.5);
            let fuel = a.stuff.row().flow.map_or(0., |f| f.fuel);
            a.lit |= fuel > 0. && !r.top && self.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == (x as i32, y as i32));
            if a.lit { a.much -= SLICK_USES * secs; }
            let floats = a.floats();
            // The shaft takes whole drops. Leave the remainder in the stream until there is enough to fall.
            if floats && !r.top && r.to.is_none() && (self.floor.floor_hole(r.at as usize) || self.floor.shaft_port(r.at as usize, false).is_some()) {
                return a.much > 0.;
            }
            a.along += r.speed * secs;
            if a.along >= 1. {
                a.along -= 1.;
                match r.to { Some(to) => a.on = to, None => a.much = 0. }
                // What floats keeps together; what mixes is thinner every time.
                a.much *= if floats { KEEPS } else { MIXES };
            }
            a.much > 0.02
        });
        all.sort_by_key(|a| (a.on, a.stuff as usize));
        all.dedup_by(|b, a| { let one = (a.on, a.stuff) == (b.on, b.stuff); if one { a.much += b.much; a.lit |= b.lit; } one });
        self.streams.adrift = all;
        for k in 0..self.streams.adrift.len() {
            let a = self.streams.adrift[k];
            let r = self.streams.reaches[a.on as usize];
            if a.lit && !r.top { self.ignite((r.at as i32 % self.floor.w) as f32 + 0.5, (r.at as i32 / self.floor.w) as f32 + 0.5, 0.); }
        }
    }

    fn in_current(&self, x: f32, y: f32, foot: f32) -> bool {
        self.streams.at(&self.floor, x, y).is_some_and(|r| foot < r.z) && self.wades(x, y)
    }

    /// Whoever and whatever is in it goes along, the lighter the faster.
    fn torrent_pulls(&mut self) {
        let hold = |weighs: f32| (CARRIES / weighs.larger(1.)).smaller(1.);
        self.each(|w| {
            let (x, y) = (w.player.x, w.player.y);
            if w.wades(x, y) {
                let (v, z) = (w.current(x, y), w.player.z);
                // Right under a heavy fall there is no standing: it beats whoever is there down into its hole and out of it.
                let beaten = w.streams.falls.iter().any(|l| { let (dx, dy) = (x - l.x, y - l.y); l.weighs() > BEATS && z < l.lip - 1. && (dx * l.dir.0 + dy * l.dir.1 - l.throw).abs() < 0.45 && (dx * l.dir.1 - dy * l.dir.0).abs() < 0.5 });
                if beaten { w.sim.reels_until = w.sim.reels_until.larger(w.time + 0.25); w.player.vz = 0.; w.player.blade_lit_until = 0.; }
                if !beaten && (!w.in_current(x, y, z) || w.player.motion.swim || w.player.climbing() || w.player.vz != 0.) { return; }
                let by = if beaten { 1. } else { w.borne(x, y) } * DT;
                w.slide_player(z, v.0 * by, v.1 * by, false);
            }
        });
        // Nobody is borne off either while a floor waits for its door to be opened.
        if !self.landing_waits() {
            let mut mobs = std::mem::take(&mut self.mobs);
            let mut wants: Vec<_> = mobs.iter().map(|m| {
                let (x, y) = (m.x, m.y);
                if m.gone || m.rooted() || m.h > 0.4 { return V::default(); }
                let foot = if self.floor.tall { m.z } else { self.floor.ground_at(x, y) };
                if !self.in_current(x, y, foot + m.h) { return V::default(); }
                let f = m.figure();
                let weighs = if m.body.skin.is_empty() { gem_matter::plan(f).slots.iter().map(|s| s.stuff.weighs()).sum::<f32>() } else { crate::shards::weight(f, &m.body) };
                let (v, by) = (self.current(x, y), hold(weighs) * DT * self.mire_slows(m));
                V(v.0 * by, v.1 * by, 0.)
            }).collect();
            self.current_moves(&mut mobs, &mut wants);
            self.mobs = mobs;
        }
        if self.streams.beat() % BEAT != 0 { return; }
        let secs = BEAT as f32 * DT;
        for k in 0..self.grains.len() {
            let g = &self.grains[k];
            if g.mind != Mind::Lie || g.iron || g.stuff.row().ball >= 2. || g.stuff.row().flow.is_some() || !self.wades(g.x, g.y) { continue; }
            let v = self.current(g.x, g.y);
            // Not all of it at the same pace.
            let way = secs * (0.7 + 0.3 * crate::wet::whim(k as u32));
            let (nx, ny) = (g.x + v.0 * way, g.y + v.1 * way);
            if self.shut(nx, ny, 0.) { continue; }
            self.lift(k);
            (self.grains[k].x, self.grains[k].y) = (nx, ny);
            self.settle(k);
        }
    }
}
const _: () = assert!(CELLS == 4);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, World};

    fn leaf_in_current() -> (World, f32, f32) {
        use crate::doors::placement;
        use crate::stream::Spring;

        let mut setup = World::lab(5);
        setup.floor.rooms[0].biome = Biome::Timber;
        setup.lab_leaf(9., 7.);
        let door = &mut setup.floor.doors[0];
        (door.open, door.barred, door.locked) = (1., false, true);
        let (panel, _) = placement(&setup.floor, &setup.floor.doors[0], 1.);
        let (x, y) = (panel.0, panel.1 + 0.58);
        setup.floor.springs.push(Spring { x: x.floor() as i32, y: y.floor() as i32, wide: 1, high: None, deep: STANDS });
        let mut w = World::lab_on(setup.floor);
        w.mobs.clear();
        let at = w.floor.idx(x, y);
        assert!(w.floor.door_at[at] < 0, "seed 5, step 0: the current is outside the doorway grid");
        let reach = w.streams.reaches.iter_mut().find(|r| r.at == at as u32 && !r.top).expect("the test spring has its first reach");
        (reach.dir, reach.speed, reach.z) = ((0., -1.), 3., reach.bed + STANDS);
        // Keep the staged shallow northward reach while the world runs normally.
        w.floor.springs.clear();
        assert!(w.wades(x, y), "seed 5, step 0: this lane has shallow running water");
        (w, panel.0, panel.1)
    }

    #[test]
    fn a_current_cannot_carry_a_delver_through_an_open_leaf() {
        let (mut w, x, panel_y) = leaf_in_current();
        let y = panel_y + 0.58;
        w.sets_down(x, y);

        let staged = w.streams.clone();
        let mut clear = w.clone();
        clear.floor.doors[0].open = 0.;
        for world in [&mut w, &mut clear] {
            world.step(&Input::default());
            assert!(world.player.y < y, "seed 5, step 1: the current moved the delver");
            assert_eq!(world.drawn_delver_xy(0, 0.), (x, y), "seed 5, step 1: the push records its starting place");
            for _ in 1..25 {
                // The bed has no spring to feed it, so the staged reach is put back before each step.
                world.streams = staged.clone();
                world.step(&Input::default());
            }
        }
        assert!(clear.player.y < panel_y + 0.28, "seed 5, step 25: the current carries the delver along the clear lane");
        assert!(w.player.y > panel_y + 0.28 && w.player.y < y - 0.08, "seed 5, step 25: the current carries the delver up to the leaf at {}", w.player.y);
    }

    #[test]
    fn the_current_carries_a_rat_to_the_leaf_without_passing_through() {
        use crate::wall_pose::Room;
        use gem_matter::V;

        let (mut stopped, x, panel_y) = leaf_in_current();
        let y = panel_y + 0.58;
        let rat = stopped.spawn(MobKind::Rat, x, y);
        (rat.mode, rat.face) = (Mode::Idle, -std::f32::consts::FRAC_PI_2);
        let id = rat.id;
        let mut clear = stopped.clone();
        clear.floor.doors[0].open = 0.;

        let mut steps = 0;
        while clear.mobs[0].y > panel_y + 0.07 && steps < 120 {
            clear.torrent_pulls();
            stopped.torrent_pulls();
            steps += 1;
        }
        let rat = &stopped.mobs[0];
        assert_eq!(rat.id, id, "seed 5, pull {steps}: the same rat remains in the current");
        assert!(clear.mobs[0].y <= panel_y + 0.07, "seed 5, pull {steps}: the current carries the rat along the clear lane to {}", clear.mobs[0].y);
        assert!(rat.y > panel_y + 0.18 && rat.y < y - 0.03, "seed 5, pull {steps}: the current takes the rat up to the leaf at {}", rat.y);
        let root = V(rat.x, rat.y, rat.z);
        let room = Room::around_world(&stopped, root, 1.);
        let mut parts = vec![];
        rat.stand_in(&stopped, 1., &mut parts, &mut Default::default());
        assert!(!room.stops_pose(rat.figure(), &rat.body, &parts, V(0., 0., root.2), root), "seed 5, pull {steps}: the fitted rat clears the leaf");
    }

    #[test]
    fn the_current_does_not_move_a_rat_above_the_water() {
        let (mut w, x, panel_y) = leaf_in_current();
        w.floor.tall = true;
        let y = panel_y + 0.58;
        let high = w.streams.at(&w.floor, x, y).unwrap().z + 0.4;
        let rat = w.spawn(MobKind::Rat, x, y);
        rat.z = high;
        let mut wet = w.clone();
        wet.mobs[0].z = wet.streams.at(&wet.floor, x, y).unwrap().bed;
        w.torrent_pulls();
        wet.torrent_pulls();
        assert_eq!((w.mobs[0].x, w.mobs[0].y), (x, y));
        assert!(wet.mobs[0].y < y, "the same current can move the rat in the water");
    }

    fn rats_at_the_end_of_a_current() -> (World, World) {
        use crate::stream::Spring;
        use crate::wall_pose::Room;
        use gem_matter::V;

        const Y: f32 = 7.5;
        let mut floor = Floor::lab(5);
        floor.things.clear();
        floor.spawns.clear();
        let wall = floor.idx(7.5, Y);
        (floor.tiles[wall], floor.flags[wall]) = (Tile::Wall, SOLID | OPAQUE);
        floor.springs.push(Spring { x: 9, y: 7, wide: 1, high: None, deep: STANDS });
        let mut blocked = World::lab_on(floor);
        let at = blocked.floor.idx(9.5, Y);
        let reach = blocked.streams.reaches.iter().position(|r| r.at == at as u32 && !r.top).unwrap();
        for r in &mut blocked.streams.reaches { (r.speed, r.z) = (0., r.bed); }
        let r = &mut blocked.streams.reaches[reach];
        (r.dir, r.speed, r.z) = ((-1., 0.), 3., r.bed + STANDS);
        blocked.floor.springs.clear();

        let wet = blocked.spawn(MobKind::Rat, 9.4, Y);
        (wet.mode, wet.face) = (Mode::Idle, std::f32::consts::PI);
        let dry = blocked.spawn(MobKind::Rat, 8.75, Y);
        (dry.mode, dry.face) = (Mode::Idle, 0.);
        // Start just clear of the wall even if a future rat pose changes the reach of its tail.
        let dry = &blocked.mobs[1];
        let root = V(dry.x, dry.y, dry.z);
        let mut parts = vec![];
        dry.stand_in(&blocked, 1., &mut parts, &mut Default::default());
        let room = Room::around_world(&blocked, root, 1.);
        let swept = room.translation_room(dry.figure(), &dry.body, &parts, V(0., 0., root.2), V(-0.7, 0., 0.));
        assert!(swept > 0. && swept < 1., "seed 5, pull 0: the downstream wall is within the dry rat's reach");
        let x = root.0 - 0.7 * swept + 0.008;
        (blocked.mobs[1].x, blocked.mobs[1].px) = (x, x);
        assert!(blocked.in_current(9.4, Y, blocked.mobs[0].z) && !blocked.wades(x, Y), "seed 5, pull 0: only the upstream rat is wet");

        let mut open = blocked.clone();
        (open.floor.tiles[wall], open.floor.flags[wall]) = (Tile::Floor, 0);
        (blocked, open)
    }

    #[test]
    fn a_drifting_rat_pushes_a_dry_rat() {
        let (_, mut open) = rats_at_the_end_of_a_current();
        let from = open.mobs[1].x;
        for step in 1..=120 {
            open.torrent_pulls();
            let (wet, dry) = (&open.mobs[0], &open.mobs[1]);
            assert!(wet.x > dry.x && !open.wades(dry.x, dry.y), "seed 5, pull {step}: the receiver stays ahead of the driver and out of the current");
        }
        assert!(open.mobs[1].x < from - 0.025, "seed 5, pull 120: the dry rat is pushed downstream from {from} to {}", open.mobs[1].x);
    }

    #[test]
    fn a_drifting_rat_stops_at_a_rat_pinned_by_the_wall() {
        let (mut blocked, _) = rats_at_the_end_of_a_current();
        let (wet_from, dry_from) = (blocked.mobs[0].x, blocked.mobs[1].x);
        let mut alone = blocked.clone();
        alone.mobs.pop();
        for _ in 0..120 {
            blocked.torrent_pulls();
            alone.torrent_pulls();
        }
        let (wet, dry) = (&blocked.mobs[0], &blocked.mobs[1]);
        assert!(wet.x < wet_from - 0.025 && wet.x > alone.mobs[0].x + 0.025, "seed 5, pull 120: the driver reaches the pinned rat and stops at {}, alone it reaches {}", wet.x, alone.mobs[0].x);
        assert!((dry.x - dry_from).abs() < 0.02 && (dry.y - 7.5).abs() < 0.02, "seed 5, pull 120: the dry rat remains held by the wall at ({}, {})", dry.x, dry.y);
    }

    #[test]
    fn rats_in_the_same_current_keep_their_spacing() {
        use crate::crowd::{CurrentPeers, CurrentPose};

        let (_, mut w) = rats_at_the_end_of_a_current();
        let (near, far) = (9.24, 10.95);
        for (m, x) in w.mobs.iter_mut().zip([far, near]) {
            (m.x, m.px, m.face) = (x, x, std::f32::consts::PI);
        }
        let by = V(-1.6, 0., 0.);
        let peers = CurrentPeers::new(&w, [(1, &w.mobs[1])].into_iter());
        let hit = peers.first_hit(&CurrentPose::at(&w, &w.mobs[0]), by).expect("the trailing rat can reach the leading rat");
        assert!(hit.time > 0.02, "the initial bodies must start apart");
        let x = far + by.0 * hit.time + 0.002;
        (w.mobs[0].x, w.mobs[0].px) = (x, x);
        let spacing = x - near;
        let mut reversed = w.clone();
        reversed.mobs.reverse();
        for world in [&mut w, &mut reversed] {
            let mut rats = std::mem::take(&mut world.mobs);
            world.current_moves(&mut rats, &mut [V(-0.075, 0., 0.); 2]);
            world.mobs = rats;
            let (lo, hi) = world.mobs.iter().map(|m| m.x).fold((f32::MAX, f32::MIN), |(lo, hi), at| (lo.smaller(at), hi.larger(at)));
            assert!((lo - (near - 0.075)).abs() < 0.0002 && (hi - lo - spacing).abs() < 0.0002, "seed 5, pull 1: the rats at {near} and {x} should drift together, found {lo} and {hi}");
        }
    }

    #[test]
    fn whoever_stands_in_it_leaves_no_scent() {
        let far = |bank: bool| {
            let mut w = World::lab_falls(1);
            w.mobs.clear();
            let r = *w.streams.reaches.iter().filter(|r| !r.pool && !r.top).nth(2).expect("a brook");
            (w.player.x, w.player.y) = if bank { (12.5, 18.5) } else { ((r.at as i32 % w.floor.w) as f32 + 0.5, (r.at as i32 / w.floor.w) as f32 + 0.5) };
            for _ in 0..300 { w.step(&Input::default()); }
            w.sim.scent.reach()
        };
        let (bank, brook) = (far(true), far(false));
        assert!(bank > 1. && brook < 0.1, "{bank} and {brook}");
    }
}
