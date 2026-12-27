//! A creel goes on the lake island. Reed bait waits in open water, and a catch yields oil for the lantern.

use crate::World;
use crate::building::SIDES;
use crate::heights::Go;
use crate::land::Spot;
use crate::map::{SOLID, Thing, ThingKind, Tile};
use crate::sim::Target;
use crate::state::{Ev, Prompt};
use crate::tuning::{DT, OIL_MAX, creel::*};
use gem_matter::{Figure, Stuff, plan, same::{Alike, Same}};

const MARK: i32 = -766;
const EMPTY: u8 = 0;
const SET: u8 = 1;
const CAUGHT: u8 = 2;

pub(crate) fn is_creel(t: &Thing) -> bool { t.kind == ThingKind::Trellis && t.n == MARK }

fn wood() -> u16 { plan(Figure::Creel).slots.iter().filter(|s| s.stuff == Stuff::Wood).count() as u16 }

struct Bank { tile: usize, face: f32 }

impl World {
    fn creel_here(&self) -> Option<&Thing> {
        self.garden_work_here().then(|| self.floor.things.iter().find(|t| is_creel(t) && !t.gone))?
    }

    fn island_ground(&self, i: usize) -> bool {
        let (x, y) = self.plot_middle(i);
        let (a, b, r) = crate::country::ISLE;
        let f = &self.floor;
        f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.room_at[i] == Spot::Lake as i16
            && (x - a).hypotenuse(y - b) < r && f.under_sky(x, y) && f.deck_over(i).is_none() && !self.watery(x, y)
    }

    fn takes_creel(&self, x: f32, y: f32) -> bool {
        let f = &self.floor;
        let i = f.idx(x, y);
        f.tiles[i] == Tile::Water && f.under_sky(x, y) && f.deck_over(i).is_none()
            && self.stream_deep(x, y) == 0. && f.water_at(i).is_some_and(|top| top - f.bed(i) <= REACH_DOWN)
    }

    fn creel_bank(&self, i: usize) -> Option<Bank> {
        let f = &self.floor;
        if !self.island_ground(i) { return None; }
        let (x, y) = self.plot_middle(i);
        if f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i) { return None; }
        SIDES.into_iter().find_map(|(a, b)| {
            let (a, b) = (a as f32, b as f32);
            let back = f.idx(x + a, y + b);
            (self.island_ground(back) && f.feet(back, i) == Go::Walk && f.feet(i, back) == Go::Walk
                && self.takes_creel(x - a, y - b)).then(|| Bank { tile: i, face: b.arctangent2(a) })
        })
    }

    fn aimed_creel_bank(&self) -> Option<Bank> {
        if !self.garden_work_here() || self.creel_here().is_some() || self.player.motion.bend < 0.5 || self.sim.pitch.abs() > LOOK_LEVEL { return None; }
        let f = &self.floor;
        let from = self.player_place();
        if from >= f.tiles.len() || !self.island_ground(from) { return None; }
        let i = self.aimed_plot(|i, x, y| self.creel_bank(i).is_some() && f.feet(from, i) == Go::Walk
            && self.sees_plot(x, y, f.ground_at(x, y)) && !self.mobs.iter().any(|m| !m.gone && f.idx(m.x, m.y) == i))?;
        self.creel_bank(i)
    }

    pub(crate) fn creel_build_offer(&self) -> Option<(Target, Prompt)> {
        let Bank { tile, .. } = self.aimed_creel_bank()?;
        let (x, y) = self.plot_middle(tile);
        let (held, cost) = (self.player.craft.store.of(Stuff::Wood), wood());
        let text = format!("Build a fishing creel\n{held}/{cost} loose wood. Use reed cuttings for bait.");
        Some((Target::Plot(tile), Prompt { text, x, y, ok: held >= cost }))
    }

    pub(crate) fn build_creel(&mut self, tile: usize) -> bool {
        let Some(Bank { face, .. }) = self.aimed_creel_bank().filter(|s| s.tile == tile) else { return false; };
        if self.stock_used(Stuff::Wood, wood()) {
            let (x, y) = self.plot_middle(tile);
            let t = self.floor.add_thing(ThingKind::Trellis, x, y, Spot::Lake as usize);
            (t.n, t.face) = (MARK, face);
            self.write_checkpoint();
            self.emit(Ev::Bar, x, y, 0.);
            self.say("The creel is set on the bank. Bait it with Shore cuttings.");
        }
        true
    }

    fn creel_waits(&self, t: &Thing) -> Option<&'static str> {
        let (dx, dy) = t.out();
        let (x, y) = (t.x - dx, t.y - dy);
        if !self.has_arm(t.id) { return Some("The creel has lost its handle. Break the frame to make room for a new one."); }
        if !self.takes_creel(x, y) { return Some("The creel needs still water with room to lift it."); }
        if self.frozen_over(x, y) { return Some("Ice holds the creel. Wait for a thaw or break the ice."); }
        if self.watery(t.x, t.y) { return Some("Water covers the bank. Let it drain before working the creel."); }
        None
    }

    pub(super) fn creel_line(&self, t: &Thing) -> Option<(String, bool)> {
        if !self.garden_work_here() || t.gone { return None; }
        if let Some(why) = self.creel_waits(t) { return Some((why.into(), false)); }
        if self.watery(self.player.x, self.player.y) || self.player.motion.swim { return Some(("Stand on the bank to work the creel.".into(), false)); }
        Some(match t.state {
            SET => (format!("The bait is out\nCheck the creel in {} s", t.t.ceil() as u32), false),
            CAUGHT if self.player.oil > 0. && self.player.gear.fuel != Stuff::Oil => ("The catch is ready. Bring an empty lantern or one with lamp oil.".into(), false),
            CAUGHT if OIL_MAX - self.player.oil < OIL => (format!("The catch is ready. Leave room for {OIL} lamp oil."), false),
            CAUGHT => (format!("Press the catch for {OIL} lamp oil"), true),
            _ => {
                let leaf = self.player.craft.store.of(Stuff::Leaf);
                (format!("Bait the creel\n{leaf}/{BAIT} loose leaf"), leaf >= BAIT)
            }
        })
    }

    pub(super) fn use_creel(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if !self.creel_line(t).is_some_and(|(_, ok)| ok) { return; }
        let (x, y, state) = (t.x, t.y, t.state);
        if state == CAUGHT {
            self.lamp_takes(Stuff::Oil, OIL);
            self.floor.things[i].state = EMPTY;
            self.emit(Ev::LampUp, x, y, 0.);
            self.say(format!("The catch yields {OIL} lamp oil."));
        } else if self.stock_used(Stuff::Leaf, BAIT) {
            let t = &mut self.floor.things[i];
            (t.state, t.t) = (SET, SOAK);
            self.emit(Ev::Buy, x, y, 0.);
            self.say("The bait is in the lake. Check the creel after it soaks.");
        }
        self.write_checkpoint();
    }

    pub(super) fn creel_step(&mut self) {
        let Some(id) = self.creel_here().filter(|t| t.state == SET && self.creel_waits(t).is_none()).map(|t| t.id) else { return; };
        let t = &mut self.floor.things[id];
        t.t = (t.t - DT).larger(0.);
        if t.t == 0. { t.state = CAUGHT; }
    }

    pub(crate) fn creel_brief(&self) -> (Option<(f32, f32)>, String) {
        if let Some(t) = self.creel_here() {
            let note = if let Some(why) = self.creel_waits(t) { why.into() }
                else if t.state == CAUGHT { format!("Collect {OIL} lamp oil from the catch.") }
                else if t.state == SET { "The bait is out. The catch will wait for you.".into() }
                else { format!("Bring {BAIT} Shore leaf to bait the creel again.") };
            return (Some((t.x, t.y)), note);
        }
        let (x, y, r) = crate::country::ISLE;
        let f = &self.floor;
        let bank = ((y - r).floor() as i32..=(y + r).ceil() as i32).find_map(|b| {
            ((x - r).floor() as i32..=(x + r).ceil() as i32).find_map(|a| {
                self.creel_bank(f.idx(a as f32 + 0.5, b as f32 + 0.5)).map(|s| self.plot_middle(s.tile))
            })
        });
        (bank, format!("Bring {} wood to the island. Crouch and look level at a clear bank to build a fishing creel.", wood()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Phase, garden::GATE, plot_work::tests::{crouch, face, walk, yard}, road_orders::Project, sky::Weather, west::bridge_wood};

    const FAIR: Weather = Weather { hour: 12., warm: 14., cloud: 0., rain: 0., snow: 0., mist: 0., wind: 0. };

    #[track_caller]
    fn use_at(w: &mut World, to: (f32, f32), pitch: f32, words: &str, can: bool) {
        let aim = Some((to.1 - w.player.y).arctangent2(to.0 - w.player.x));
        let look = Input { aim, pitch, ..Default::default() };
        w.step(&look);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok == can && p.text.contains(words)), "expected {words:?}, {:?}", w.prompt);
        w.step(&Input { use_: true, ..look });
    }

    fn step_until_caught(w: &mut World, i: usize) {
        for _ in 0..(SOAK / DT) as usize + 8 {
            if w.floor.things[i].state == CAUGHT { return; }
            w.step(&Input::default());
        }
        panic!("the creel still waits: {:?}, {} s", w.creel_waits(&w.floor.things[i]), w.floor.things[i].t);
    }

    #[test]
    fn a_wooden_creel_uses_shore_bait_and_keeps_each_catch_until_it_is_pressed() {
        let mut w = yard(7);
        w.sky.fix(Some(FAIR));
        w.lab_ice(0.);
        w.lab_stand(GATE.0, GATE.1);
        super::super::shore::tests::cut_and_gather(&mut w, BAIT as usize, 6);
        let leaf = |w: &World| w.player.craft.store.of(Stuff::Leaf);
        let gathered = leaf(&w);
        assert!(gathered >= BAIT);

        let (x, y) = w.project_brief(Project::Footbridge).unwrap().at.unwrap();
        let sections = (1..=7).take_while(|k| w.floor.tile(x, y + *k as f32) == Tile::Water).count();
        let stock = |w: &World| w.player.craft.store.of(Stuff::Wood);
        let wood_on_arrival = stock(&w);
        w.lab_store(Stuff::Wood, sections as u16 * bridge_wood());
        face(&mut w, (x, y), (x, y + 1.));
        crouch(&mut w);
        for k in 1..=sections {
            let to = (x, y + k as f32);
            use_at(&mut w, to, -0.5, "Lay lake boards", true);
            walk(&mut w, to);
            assert!(!w.player.motion.swim);
        }
        walk(&mut w, (x, y + sections as f32 + 1.));
        assert!(w.island_ground(w.player_place()));
        assert_eq!(stock(&w), wood_on_arrival);

        let site = w.project_brief(Project::Creel).unwrap().at.expect("an island bank with still water");
        let tile = w.floor.idx(site.0, site.1);
        let bank = w.creel_bank(tile).unwrap();
        let from = (site.0 + bank.face.cosine(), site.1 + bank.face.sine());
        face(&mut w, from, site);
        crouch(&mut w);
        use_at(&mut w, site, 0., "Build a fishing creel", false);
        let price = wood();
        assert!((1..=crate::tuning::craft::STORE_HOLDS).contains(&price), "the pouch must hold {price} wood");
        w.lab_store(Stuff::Wood, price - wood_on_arrival);
        use_at(&mut w, site, 0., "Build a fishing creel", true);
        assert_eq!(stock(&w), 0);
        let t = w.creel_here().unwrap();
        let (i, (dx, dy)) = (t.id, t.out());
        assert_eq!((t.x, t.y), site);
        assert_eq!(crate::props::stance(t).unwrap().0, Figure::Creel);
        let water = (t.x - dx, t.y - dy);
        assert!(w.takes_creel(water.0, water.1));
        assert!(w.work_beds()[0].is_some_and(|b| b.id != i));
        use_at(&mut w, site, 0., "Bait the creel", true);
        assert_eq!(leaf(&w), gathered - BAIT);
        assert_eq!(w.floor.things[i].state, SET);

        w.sky.fix(Some(Weather { warm: -8., ..FAIR }));
        w.lab_ice(0.72);
        assert!(w.frozen_over(water.0, water.1));
        let left = w.floor.things[i].t;
        use_at(&mut w, site, 0., "Ice holds the creel", false);
        for _ in 0..160 { w.step(&Input::default()); }
        assert_eq!((w.floor.things[i].t, leaf(&w)), (left, gathered - BAIT));

        w.lab_under();
        w.phase = Phase::Play;
        for _ in 0..60 { w.step(&Input::default()); }
        w.finish_ahead();
        w = World::resume(&w.save_exact()).expect("the baited creel stays with the sleeping yard");
        w.lab_up();
        w.phase = Phase::Play;
        assert_eq!(w.floor.things[i].t, left);
        w.sky.fix(Some(FAIR));
        w.lab_ice(0.);
        face(&mut w, from, site);
        w.player.lamp_up = false;
        step_until_caught(&mut w, i);
        w.finish_ahead();
        w = World::resume(&w.save_exact()).expect("a catch can wait through a save");
        assert_eq!(w.floor.things[i].state, CAUGHT);
        w.player.oil = OIL_MAX - OIL + 1.;
        use_at(&mut w, site, 0., "Leave room", false);
        assert_eq!(w.player.oil, OIL_MAX - OIL + 1.);
        (w.player.oil, w.player.gear.fuel) = (2., Stuff::Tallow);
        use_at(&mut w, site, 0., "empty lantern", false);
        assert_eq!((w.floor.things[i].state, w.player.oil), (CAUGHT, 2.));
        w.player.oil = 0.;
        use_at(&mut w, site, 0., "Press the catch", true);
        assert_eq!((w.player.gear.fuel, w.player.oil, w.floor.things[i].state), (Stuff::Oil, OIL, EMPTY));
        w.lab_stand(GATE.0, GATE.1);
        super::super::shore::tests::cut_and_gather(&mut w, BAIT as usize, 6);
        let fresh = leaf(&w);
        assert!(fresh >= BAIT);
        face(&mut w, from, site);
        use_at(&mut w, site, 0., "Bait the creel", true);
        assert_eq!((w.player.oil, leaf(&w)), (OIL, fresh - BAIT));
        step_until_caught(&mut w, i);
        use_at(&mut w, site, 0., "Press the catch", true);
        assert_eq!((w.player.oil, w.floor.things[i].state), (2. * OIL, EMPTY));
        w.audit().unwrap();
        w.finish_ahead();

        let creel = plan(Figure::Creel);
        w.lab_lacks(i, |k| creel.slots[k].zone == gem_matter::Zone::Held);
        use_at(&mut w, site, 0., "lost its handle", false);
        assert!(w.creel_here().is_some());
        w.lab_break(i);
        assert!(w.creel_here().is_none());
        assert_eq!(w.player.oil, 2. * OIL);
        crouch(&mut w);
        use_at(&mut w, site, 0., "Build a fishing creel", false);
        w.lab_store(Stuff::Wood, price - stock(&w));
        use_at(&mut w, site, 0., "Build a fishing creel", true);
        assert!(w.creel_here().is_some_and(|t| t.id != i && t.state == EMPTY));
        assert_eq!(stock(&w), 0);
        println!("Seed 7: {sections} bridge sections, {price} wood for the creel, {} Shore leaf gathered and {} oil from two catches.", gathered + fresh, 2. * OIL);
    }
}
