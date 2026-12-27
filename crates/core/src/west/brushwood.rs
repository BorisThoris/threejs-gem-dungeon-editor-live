//! A finite pile of fallen branches beside the road through the Wood.

use super::{PENDING, WITHDRAWN};
use crate::World;
use crate::garden::GATE;
use crate::heights::Go;
use crate::land::{SKY, Soil, Spot};
use crate::map::{Floor, SOLID, Thing, ThingKind, Tile};
use crate::tuning::{brushwood::CLEAR, ether::GRAINS_MAX};
use gem_matter::{Stuff, same::Same};

const BRUSHWOOD: u8 = 2;

pub(crate) fn is_brushwood(t: &Thing) -> bool { t.kind == ThingKind::Log && t.v == BRUSHWOOD }

pub(super) fn lay(f: &mut Floor) -> Option<usize> {
    if !f.is_country() || f.things.iter().any(|t| is_brushwood(t) && t.n != WITHDRAWN) { return None; }
    let walked = f.steps(GATE);
    let room = Spot::Wood as usize;
    let middle = |i: usize| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
    let dry = |i: usize| f.tiles[i] == Tile::Floor && f.ceil[i] >= SKY && f.flags[i] & SOLID == 0;
    let site = f.soil.iter().enumerate().filter(|&(i, soil)| {
        *soil == Soil::Wood && f.room_at[i] == room as i16 && dry(i)
    }).filter_map(|(i, _)| {
        let road = f.beside(i).filter(|&j| f.soil[j] == Soil::Path && dry(j) && walked[j] != u16::MAX
            && f.feet(j, i) == Go::Walk).min_by_key(|&j| (walked[j], j))?;
        let (x, y) = middle(i);
        if f.things.iter().any(|t| !t.gone && (x - t.x).hypotenuse(y - t.y) < CLEAR) { return None; }
        let (a, b) = middle(road);
        Some((walked[road], i, (x, y), (b - y).arctangent2(a - x)))
    }).min_by_key(|&(steps, i, _, _)| (steps, i));
    let (_, _, (x, y), face) = site?;
    let withdrawn = f.things.iter().position(|t| is_brushwood(t) && t.n == WITHDRAWN);
    let t = f.add_thing(ThingKind::Log, x, y, room);
    (t.v, t.face) = (BRUSHWOOD, face);
    let id = t.id;
    if let Some(i) = withdrawn {
        let mut pile = f.things.pop().expect("a new pile");
        pile.id = i;
        f.things[i] = pile;
        return Some(i);
    }
    Some(id)
}

impl World {
    pub(super) fn stands_brushwood(&mut self) {
        if !self.keeps_village_jobs() { return; }
        for t in self.floor.things.iter_mut().filter(|t| is_brushwood(t) && t.n == PENDING) { t.n = 0; }
        if let Some(i) = lay(&mut self.floor) { self.floor.things[i].n = PENDING; }
    }

    pub(super) fn withdraw_brushwood(&mut self) {
        let Some(i) = self.floor.things.iter().position(|t| is_brushwood(t) && t.n == PENDING && !t.gone) else { return };
        if self.prop(i).is_some() { return; }
        if i + 1 == self.floor.things.len() { self.floor.things.pop(); }
        else { (self.floor.things[i].gone, self.floor.things[i].n) = (true, WITHDRAWN); }
    }

    pub(crate) fn brushwood_project(&self) -> (Option<(f32, f32)>, String) {
        let Some(t) = self.floor.things.iter().find(|t| is_brushwood(t) && t.n != WITHDRAWN) else {
            return (None, "No fallen branches were found off the trail in this yard.".into());
        };
        if t.gone { return (None, "The pile in the Wood has been gathered.".into()); }
        let wood = self.wood_stock(t, |s| s == Stuff::Wood);
        if wood == 0 { return (None, "Nothing sound remains in the pile in the Wood.".into()); }
        (Some((t.x, t.y)), format!("{wood} wood in fallen branches beside the trail in the Wood. Pull them apart and gather them for a repair or delivery."))
    }

    pub(crate) fn brushwood_line(&self, t: &Thing) -> Option<(String, bool)> {
        if t.gone || !self.village_jobs_here() || !crate::nav::clear(&self.floor, self.player.x, self.player.y, t.x, t.y, false) { return None; }
        let wood = self.wood_stock(t, |s| s == Stuff::Wood);
        if wood == 0 { return Some(("Nothing sound left in the brushwood".into(), false)); }
        if self.watery(t.x, t.y) { return Some(("The brushwood is under water".into(), false)); }
        if self.player.craft.store.room(Stuff::Wood) == 0 { return Some(("Make room for loose wood".into(), false)); }
        let grains = self.wood_stock(t, |_| true);
        if self.grains.len() + grains > GRAINS_MAX { return Some(("Clear the loose debris before taking the branches".into(), false)); }
        Some((format!("Pull apart the brushwood\n{wood} wood in the fallen branches"), true))
    }

    pub(crate) fn pull_brushwood(&mut self, t: &Thing) {
        if self.brushwood_line(t).is_some_and(|(_, ok)| ok) && self.loosen_wood(t.id, |_| true) {
            self.say("The branches are loose. Walk over the wood to gather it.");
        }
    }
}
