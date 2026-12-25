//! What was taken at a rest is asked for on the floor after it, in one place, and never on the way down. What is heavy is asked for by
//! a pan that wants more than anybody weighs; what runs in the player, by bars it eats or burns through; what grows on them, by
//! something that lies in front of somebody with eyes. Which of these it is, the bank says. A stuff that does none of it is not asked for.

use gem_matter::same::Same;
use crate::cages::{burns, kinds, stuff};
use crate::life::kinds::habit;
use crate::limbs::{Limb, Limbs, Place};
use crate::map::*;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::asks::*;
use crate::tuning::limbs::{LETS, OPENS, TAKES};
use gem_matter::{Meet, Stuff, meet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask { /// A pan.
    Weight, /// Bars of that.
    Bars(Stuff), /// Something under somebody's eyes.
    Stillness }

/// Whether what runs would get through bars of that by itself or with a spark.
fn through(runs: Stuff, bars: Stuff) -> bool { meet(runs, bars) == Some((Meet::Eat, true)) || runs.row().flow.is_some_and(|f| f.fuel > 0.) && bars.row().tinder > 0. }
/// What a floor asks of somebody who has a whole one of that in that place and is flesh for the rest.
pub fn asks_for(p: Place, s: Stuff) -> Option<Ask> {
    match p {
        Place::Blood => kinds().find(|b| through(s, *b)).map(Ask::Bars),
        _ if s.row().grows.is_some() => Some(Ask::Stillness),
        _ => (crate::tuning::cages::YOU + Limbs::only(p, Limb::new(s, TAKES)).weighs() >= crate::tuning::cages::LIFTS).then_some(Ask::Weight),
    }
}

impl World {
    pub(crate) fn floor_asks(&self) -> Option<Ask> { self.slab.took.and_then(|(p, s)| asks_for(p, s)) }
    /// Pans and bars are cut with the other alcoves (`cages_lay`). This lays the third kind.
    pub(crate) fn asks_lay(&mut self) {
        // Whoever is up again begins anew.
        if self.depth == 0 { self.slab.took = None; }
        if self.depth == 0 || self.depth > crate::tuning::FLOORS || self.floor_asks() != Some(Ask::Stillness) { return; }
        let Some((_, s)) = self.slab.took else { return };
        let mut rng = Rng::named(self.floor.seed, &format!("asks{}", self.floor.depth));
        let way = crate::secrets::way_down(&self.floor);
        let reach = self.floor.reachable(false);
        let may = |r: usize| matches!(self.floor.rooms[r].kind, RoomKind::Normal | RoomKind::Treasure) && !self.secrets.keeps(r as i32) && !self.wondrous(r);
        let plain = |r: usize| self.floor.rooms[r].kind == RoomKind::Normal && self.floor.made_of(r).is_none();
        let mut eyes: Vec<((bool, bool), f32, f32, usize)> = self.mobs.iter().filter(|m| !m.gone && m.kind != MobKind::Warden && habit(m.kind).is_some_and(|h| h.senses.sight > SEES))
            .filter_map(|m| { let r = usize::try_from(self.floor.room_of(m.x, m.y)).ok()?; may(r).then_some(((way.contains(&r), !plain(r)), m.x, m.y, r)) }).collect();
        rng.shuffle(&mut eyes);
        // Rather off the way down, where nobody has to go at all, and in a room that is nothing else.
        eyes.sort_by_key(|e| e.0);
        for (_, mx, my, room) in eyes {
            let mut fit: Vec<(f32, f32)> = self.bare_floor(room).into_iter().filter(|p| reach[self.floor.idx(p.0, p.1)] && NEAR.contains(&(p.0 - mx).hypotenuse(p.1 - my)) && crate::nav::clear(&self.floor, mx, my, p.0, p.1, true)).collect();
            rng.shuffle(&mut fit);
            let Some((x, y)) = fit.pop() else { continue };
            let item = crate::data::roll_item(&mut rng, self.depth);
            self.floor.add_thing(ThingKind::Drop, x, y, room).n = item as i32;
            // Somewhere to stand that looks like the player does, unless it would hold them there.
            if s.row().grows.is_some_and(|g| !g.holds) && let Some((x, y)) = fit.pop() { self.growth_sow(s, x, y, PATCH); }
            self.sim.dirty = true;
            return;
        }
    }

    /// For the lab: a floor as it is after a rest where that was taken.
    pub fn lab_asks(&mut self, depth: u32, took: Option<(Place, Stuff)>) { self.slab.took = took; self.enter(depth); }

    /// What Use says of bars to whoever has something in them that would get through.
    pub(crate) fn offers_vein(&self, t: &Thing) -> Option<(String, bool)> {
        let runs = self.player.limbs.of(Place::Blood)?.stuff;
        let bars = stuff(t);
        if t.on || !through(runs, bars) { return None; }
        // One heart at a time: what has been let out is given its time first.
        if self.pools.on(t.x.floor() as i32, t.y.floor() as i32, |o| o == runs) > crate::tuning::cages::LEAST { return None; }
        let (a, b) = (runs.row().name, bars.row().name);
        let does = if meet(runs, bars) == Some((Meet::Eat, true)) { format!("{a} eats {b}") } else if burns(t) { format!("{a} burns, and so does {b}") } else { return None };
        Some(if self.player.lives > OPENS { (format!("Open your arm over the bars, for a heart. {}", crate::craft::capital(&does)), true) } else { (format!("{}, but you have no more to give", crate::craft::capital(&does)), false) })
    }
    pub(crate) fn opens_vein(&mut self, i: usize) {
        let t = &self.floor.things[i];
        let Some((_, true)) = self.offers_vein(t) else { return };
        let (x, y) = (t.x, t.y);
        let Some(s) = self.player.limbs.of(Place::Blood).map(|l| l.stuff) else { return };
        self.lose(OPENS, "your own hand", s, self.player.x, self.player.y);
        self.pour(s, x, y, LETS);
        self.limb_loses(Place::Blood, (TAKES as f32 * crate::tuning::limbs::SPENT * OPENS as f32) as u16, true);
        self.say(format!("It runs down the bars. {}", if burns(&self.floor.things[i]) { "All it wants now is a light." } else { "Stand back and give it time." }));
    }
}
