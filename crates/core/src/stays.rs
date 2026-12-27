//! A place stays as it was left: its bodies, holes and doors, the keys to it and what its door asks. Whoever goes away takes along
//! what is the run's, and the place sleeps until somebody comes back; nothing in it moves meanwhile, only the clock has gone on.
//! That holds within a run. The next one finds everything as its seed makes it.
//!
//! Funding the road keeps the surface through the trip. The same rule applies below only in a run whose `Ways::stays` is set.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Mind;
use crate::ground::What;
use crate::land::ways;
use crate::map::*;
use crate::nav;
use crate::places::{Lifted, PlaceId};
use crate::state::*;
use crate::tuning::{ether::ETHER_MAX, *};
use crate::ways::DEEP;
use std::sync::Arc;

/// The places nobody is in. A copy of the world shares them, for they do not change.
#[derive(Clone, Default)]
pub struct Asleep(pub(crate) Vec<Arc<Lifted>>);
impl Asleep {
    /// Which they are.
    pub fn places(&self) -> impl Iterator<Item = PlaceId> + '_ { self.0.iter().map(|l| l.floor.place) }
    pub(crate) fn floor(&self, id: PlaceId) -> Option<&crate::map::Floor> { self.0.iter().map(|l| &l.floor).find(|f| f.place == id) }
    pub(crate) fn wakes(&mut self, id: PlaceId) -> Option<Lifted> { let k = self.places().position(|p| p == id)?; Some(Arc::unwrap_or_clone(self.0.swap_remove(k))) }
}

impl World {
    /// Whether the places of this run stay as they are left. To be said before anybody has gone from one to another.
    pub fn set_stays(&mut self, on: bool) { self.ways.stays = on && self.ways.above; }
    pub(crate) fn keeps_place(&self, depth: u32) -> bool {
        self.ways.stays || depth == 0 && self.ways.above && self.home.road
    }

    /// The place that is here is left behind, if it is one that stays. The world is nowhere then, until `arrives`.
    pub(crate) fn leaves(&mut self) {
        if !self.keeps_place(self.depth) { return; }
        self.party_home();
        self.party_puts_down();
        self.purse_fills();
        self.grains.retain(|g| g.mind != Mind::Reel);
        // The hour and the weather are the run's, and what falls is told by them wherever one comes out.
        let weather = (self.sky.clone(), self.clouds.clone(), self.snow.clone(), self.stars.clone());
        let mut l = self.place_lifts();
        // It has only the room it needs while nobody is there.
        l.grains.shrink_to_fit();
        // How hot it was is what one still feels on the way.
        (self.sky, self.clouds, self.snow, self.stars, self.heat) = (weather.0, weather.1, weather.2, weather.3, l.heat);
        // What has fallen gets a number where it lands. The one it had was of the place it fell from.
        for f in &mut self.fallen { if let What::Piece(p) = &mut f.what { p.id = 0; } }
        // Nobody comes back out of the last chamber.
        if l.depth <= FLOORS { self.asleep.0.push(Arc::new(l)); }
    }
    /// What is on its way to the player arrives.
    pub(crate) fn purse_fills(&mut self) {
        for k in 0..self.grains.len() { if self.grains[k].mind == Mind::Reel { self.salvage(self.grains[k].stuff); } }
        let coming: f32 = self.grains.iter().filter(|g| g.mind == Mind::Reel).map(|g| g.worth).sum();
        self.player.ether = (self.player.ether + coming).smaller(ETHER_MAX);
    }
    /// The place with this name, if it sleeps. Those of the last cycle are not come to again.
    pub(crate) fn wakes(&mut self, id: PlaceId) -> Option<Lifted> {
        let first = PlaceId::of(1, self.cycle);
        self.asleep.0.retain(|l| l.floor.is_land() || l.floor.place >= first);
        self.asleep.wakes(id)
    }
    /// Somebody is here again, from a place so deep.
    pub(crate) fn comes_back(&mut self, l: Lifted, from: u32) {
        let (sky, clouds, snow, stars) = (std::mem::take(&mut self.sky), std::mem::take(&mut self.clouds), std::mem::take(&mut self.snow), std::mem::take(&mut self.stars));
        self.place_lays(l);
        self.sim.links.bind_floor(&mut self.floor);
        self.party_opens();
        self.fitting_lays();
        self.stands_hoist();
        self.stands_worksite();
        self.wakes_village_bell();
        (self.sky, self.clouds, self.snow) = (sky, clouds, snow);
        let fell = self.fallen.iter().any(|f| f.depth == self.depth && matches!(f.what, What::You));
        let (x, y, face) = self.comes_in(from);
        self.sets_down(x, y);
        self.player.face = face;
        if self.first_here() { (self.player.keys, self.player.kits) = (0, crate::tuning::KITS); }
        self.weather_lays();
        self.star_stays(stars.had);
        // The door has not been told yet of what came down with whoever fell.
        if fell && self.toll <= self.floor.toll { self.slate_follows(); }
        self.warden_gone_gives();
        self.prompt = None;
        self.emit(Ev::FloorStart, x, y, self.depth as f32);
        self.rebuild();
        self.ground_lands();
        self.party_settles();
        self.links_wake();
        self.write_checkpoint();
    }
    /// Where one comes in, and which way one looks there: at the foot of the stair one took, or before its head in the open.
    pub(crate) fn comes_in(&mut self, from: u32) -> (f32, f32, f32) {
        let by = self.ways.by as usize;
        if self.depth == 0 {
            let (x, y) = if self.phase == Phase::Won { self.floor.start } else { ways(self.floor.seed)[by] };
            return (x, y, -std::f32::consts::FRAC_PI_2);
        }
        if from == 0 && DEEP[by] == self.depth && let Some((x, y, face)) = self.floor.foot_of_way(by) { return (x, y, face); }
        // Down the stair from the floor above.
        let f = &self.floor;
        let home = f.rooms.iter().find(|r| r.kind == RoomKind::Start).filter(|r| r.id as i32 != f.room_of(f.start.0, f.start.1));
        let (x, y) = home.map_or(f.start, |r| self.free_near(r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2.));
        (x, y, self.long_view(x, y))
    }
    /// The longest view there is from a point.
    pub(crate) fn long_view(&self, x: f32, y: f32) -> f32 { (0..24).map(|k| k as f32 * std::f32::consts::TAU / 24.).max_by(|a, b| nav::ray(&self.floor, x, y, *a, 30.).against(&nav::ray(&self.floor, x, y, *b, 30.))).unwrap_or(0.) }
    /// Puts the player on a spot, at rest, and lets them be for a moment.
    pub(crate) fn sets_down(&mut self, x: f32, y: f32) {
        self.player.motion = Default::default();
        let p = &mut self.player;
        (p.x, p.y) = (x, y);
        p.z = self.floor.ground_at(p.x, p.y);
        if self.floor.shaft_port(self.floor.idx(p.x, p.y), false).is_some() {
            p.z = self.floor.bears(p.x, p.y, p.z);
        }
        (p.pz, p.vz, p.stood) = (p.z, 0., (p.x, p.y));
        (p.px, p.py, p.room, p.gloom_until, p.mire_until) = (p.x, p.y, -2, 0., 0.);
        (p.vx, p.vy) = (0., 0.);
        p.safe_until = self.time + 1.5;
    }
    /// What the hour and the weather make of the place that is here.
    pub(crate) fn weather_lays(&mut self) {
        self.sky_lay();
        self.clouds_lay();
        self.snow_lay();
        self.lake_lay();
        self.icefall_lay();
        self.leaves_lay();
        self.litter_lay();
    }
    /// The star that lay here still does, unless one has come down since. `had` is the last night whose star has been seen to.
    fn star_stays(&mut self, had: u32) {
        let lies = self.stars.lies;
        self.stars.had = lies.map_or(had, |l| had.larger(l.1));
        self.stars_lay();
        if lies.is_some() && self.stars.lies.is_none() { (self.stars.had, self.stars.lies) = (had, lies); }
    }
    /// Where no Warden is, nobody holds the ether that was taken.
    pub(crate) fn warden_gone_gives(&mut self) {
        if !self.mobs.iter().any(|m| m.kind == MobKind::Warden) { self.player.ether = (self.player.ether + std::mem::take(&mut self.sim.stolen)).smaller(ETHER_MAX); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Delver;

    #[test]
    fn returning_to_the_locker_wakes_the_yard_at_the_gate() {
        let home = crate::home::Home { road: true, ..Default::default() };
        let mut w = World::above_as(7, Delver::ALL[0], 7, home, Default::default());
        let cart = w.worksite_at().unwrap();
        let id = w.floor.things.iter().find(|t| (t.x, t.y) == cart).unwrap().id;
        w.lab_break(id);
        w.lab_under_by(1);
        assert_eq!(w.depth, 1);
        w.phase = Phase::Won;
        w.return_to_locker();
        assert_eq!((w.player.x, w.player.y), w.floor.start);
        assert!(w.floor.things[id].gone);
        w.phase = Phase::Play;
        assert!(w.locker_near(), "the victory option arrives beside the locker");
        w.finish_ahead();
    }

    /// So the sixteen copies the lab keeps cost no more for places that nobody is in.
    #[test]
    fn a_copy_of_the_world_shares_what_sleeps() {
        let mut w = World::above(3, Delver::ALL[0]);
        w.set_stays(true);
        w.go_under(0);
        let copy = w.clone();
        assert_eq!(copy.asleep.0.len(), 1);
        assert!(Arc::ptr_eq(&copy.asleep.0[0], &w.asleep.0[0]));
        w.lab_up();
        assert_eq!((w.asleep.0.len(), copy.asleep.0.len()), (1, 1));
        assert!(copy.asleep.0[0].floor.is_land() && w.floor.is_land());
    }

    /// A floor first come to by a back way has its start at that way's foot, and the stair from the floor above still ends elsewhere.
    #[test]
    fn the_stair_from_above_ends_in_the_first_room() {
        for seed in gem_asked::seeds(24) {
            let mut w = World::above(seed, Delver::ALL[0]);
            w.set_stays(true);
            w.go_under(2);
            assert_eq!(w.depth, 2);
            w.lab_up();
            w.go_under(0);
            w.enter(2);
            let (f, p) = (&w.floor, &w.player);
            assert!(f.tile(p.x, p.y).open(), "seed {seed}: inside a wall at {},{}", p.x, p.y);
            assert_eq!(f.rooms[f.room_of(p.x, p.y) as usize].kind, RoomKind::Start, "seed {seed}");
            assert_eq!(w.audit(), Ok(()));
        }
    }
    /// The dungeon of the next cycle is another, and nothing that fell in the last one lies in it.
    #[test]
    fn what_fell_waits_for_this_dungeon_only() {
        let mut w = World::above(3, Delver::ALL[0]);
        w.set_stays(true);
        w.go_under(0);
        w.fallen.push(crate::ground::Fallen { depth: 2, x: 9., y: 9., what: What::Thing(ThingKind::Gem, 0) });
        w.lab_up();
        w.go_under(0);
        assert_eq!(w.fallen.len(), 1, "it waits while one is elsewhere");
        w.phase = Phase::Crossroads;
        w.continue_cycle();
        assert!(w.fallen.is_empty());
    }
}
