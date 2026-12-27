//! A saw for the windfall beside the lean-to. Both the tool and what it cuts come from held grains.

use super::is_windfall;
use crate::heights::{CLIMB, HEAD, WAYS};
use crate::map::{SOLID, Thing, ThingKind, Tile};
use crate::state::{Ev, World};
use crate::tuning::{ether::GRAINS_MAX, noise};
use gem_matter::same::Alike;
use gem_matter::{Figure, GRAIN, Stuff, plan};

mod coppice;

const SAW: u8 = 1;
const MATERIALS: [Stuff; 2] = [Stuff::Wood, Stuff::Iron];

pub(crate) fn is_saw(t: &Thing) -> bool { t.kind == ThingKind::Bench && t.v == SAW }

/// What a workbench looks like, and what it is made of.
pub fn bench_figure(t: &Thing) -> Figure {
    if is_saw(t) { Figure::TimberSaw } else { Figure::Bench }
}

pub(super) fn saw_cost() -> [u16; 2] {
    MATERIALS.map(|stuff| plan(Figure::TimberSaw).slots.iter().filter(|s| s.stuff == stuff).count() as u16)
}

impl World {
    /// What is available beside the lean-to, for the village work page.
    pub fn timber_saw_note(&self) -> Option<String> {
        if !self.saw_work_allowed() { return None; }
        let log = self.floor.things.iter().find(|t| is_windfall(t))?;
        if let Some(saw) = self.floor.things.iter().find(|t| is_saw(t) && !t.gone && t.n == log.id as i32) {
            if log.gone && let Some((line, _)) = self.coppice_line(saw) { return Some(line.replace('\n', " ")); }
            return Some("The timber saw is ready at the lean-to.".into());
        }
        if log.gone { return Some("The windfall by the lean-to is gone.".into()); }
        let [wood, iron] = saw_cost();
        Some(format!("Timber saw at the lean-to for {wood} wood and {iron} iron."))
    }

    fn saw_work_allowed(&self) -> bool {
        self.home.road && self.ways.above && self.floor.is_country() && self.seats() == 1
    }

    fn saw_placed(&self, log: usize) -> bool {
        self.floor.things.iter().any(|t| is_saw(t) && !t.gone && t.n == log as i32)
    }

    fn saw_site(&self, log: &Thing) -> Option<(f32, f32)> {
        let f = &self.floor;
        WAYS.into_iter().map(|(a, b)| (log.x + a as f32, log.y + b as f32)).find(|&(x, y)| {
            let i = f.idx(x, y);
            let p = &self.player;
            f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.deck_over(i).is_none()
                && f.idx(p.x, p.y) != i && !self.doused_at(x, y) && !self.watery(x, y)
                && (f.ground_at(x, y) - f.foot_of(log)).abs() <= CLIMB && f.ceil_at(x, y) - f.ground_at(x, y) >= HEAD
                && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)
                && !self.mobs.iter().any(|m| !m.gone && f.idx(m.x, m.y) == i)
        })
    }

    pub(crate) fn windfall_line(&self, t: &Thing) -> (String, bool) {
        if !self.saw_work_allowed() { return ("Windfall by the lean-to. Split it for wood".into(), false); }
        if self.saw_placed(t.id) { return ("Windfall by the lean-to. Use the saw beside it".into(), false); }
        if self.saw_site(t).is_none() { return ("Make room beside the windfall for a saw".into(), false); }
        let [wood, iron] = saw_cost();
        let [had_wood, had_iron] = MATERIALS.map(|s| self.player.craft.store.of(s));
        if had_wood < wood || had_iron < iron {
            (format!("Fit a timber saw\n{had_wood}/{wood} wood and {had_iron}/{iron} iron"), false)
        } else {
            (format!("Fit a timber saw\nSpend {wood} wood and {iron} iron"), true)
        }
    }

    pub(crate) fn fit_timber_saw(&mut self, log: usize) {
        let t = &self.floor.things[log];
        if !is_windfall(t) || t.gone || !self.windfall_line(t).1 { return; }
        let Some((x, y)) = self.saw_site(t) else { return };
        let face = t.face;
        let room = self.floor.room_of(x, y).max(0) as usize;
        for (stuff, n) in MATERIALS.into_iter().zip(saw_cost()) { self.stock_used(stuff, n); }
        let saw = self.floor.add_thing(ThingKind::Bench, x, y, room);
        (saw.v, saw.n, saw.face) = (SAW, log as i32, face);
        self.sim.dirty = true;
        self.emit(Ev::Bar, x, y, 0.);
        self.noise(x, y, noise::BAR, true);
        self.say("The saw is fitted. Use it to cut the windfall.");
    }

    fn saw_log(&self, saw: &Thing) -> Option<&Thing> {
        if !self.saw_work_allowed() || !is_saw(saw) || saw.gone { return None; }
        self.floor.things.get(saw.n as usize).filter(|t| is_windfall(t) && !t.gone)
    }

    pub(super) fn wood_stock(&self, t: &Thing, takes: fn(Stuff) -> bool) -> usize {
        self.prop(t.id).map_or_else(
            || crate::props::stance(t).map_or(0, |(f, _)| plan(f).slots.iter().filter(|s| takes(s.stuff)).count()),
            |p| p.body.skin.iter().filter(|s| s.held && takes(s.stuff)).count(),
        )
    }

    pub(crate) fn saw_line(&self, t: &Thing) -> (String, bool) {
        let Some(log) = self.saw_log(t) else {
            return self.coppice_line(t).unwrap_or_else(|| ("The timber saw has no log to cut".into(), false));
        };
        let held = self.wood_stock(log, |_| true);
        if held == 0 { return ("The timber saw has no log to cut".into(), false); }
        if self.grains.len() + held > GRAINS_MAX { return ("Clear the loose debris before sawing".into(), false); }
        ("Saw the windfall\nGather wood for the ravine crossing".into(), true)
    }

    pub(crate) fn use_timber_saw(&mut self, i: usize) {
        let Some(log) = self.saw_log(&self.floor.things[i]) else { return self.use_coppice(i) };
        if self.loosen_wood(log.id, |_| true) { self.say("The windfall is cut. Gather the wood around it."); }
    }

    pub(super) fn loosen_wood(&mut self, id: usize, takes: fn(Stuff) -> bool) -> bool {
        let held = self.wood_stock(&self.floor.things[id], takes);
        if held == 0 || self.grains.len() + held > GRAINS_MAX { return false; }
        let mut p = self.unprop(id);
        let mut parts = vec![];
        let f = crate::props::stand(&self.floor.things[id], p.sunk, &mut parts).expect("a log has a figure");
        for (k, slot) in plan(f).slots.iter().enumerate() {
            if !p.body.skin[k].held || !takes(p.body.skin[k].stuff) { continue; }
            let at = parts[slot.part as usize].put(slot.at);
            let (x, y) = self.home(at.0, at.1, at.2, self.within(at.0, at.1));
            let s = p.body.drop(slot, k);
            self.free(s.loose(x, y, at.2.larger(GRAIN * 0.5), (0., 0., 0.), false).splinter());
        }
        self.props.push(p);
        self.smash(id);
        true
    }
}
