//! Working beds at the kitchen garden. Each trellis keeps its crop while the yard is here.

pub(crate) mod shore;
pub(crate) mod nursery;
pub(crate) mod creel;
mod extension;
mod sunflower;

use crate::land::Soil;
use crate::map::{SOLID, Thing, ThingKind, Tile};
use crate::state::{Ev, World};
use crate::tuning::{DT, garden_work::*};
use crate::Item;
use gem_matter::Stuff;
use gem_matter::same::Alike;

const CROP: i32 = -742;
const BARE: u8 = 0;
const ROOTING: u8 = 1;
const TEND: u8 = 2;
const GROWING: u8 = 3;
const RIPE: u8 = 4;
const PICKED: u8 = 5;
const REED_MULCH: u8 = 1;
const FROST: &str = "The bed is cold. Wait for a thaw.";

fn planted(t: &Thing) -> (f32, f32) { (t.x, t.y + PLANTED_AT) }
fn is_herb(t: &Thing) -> bool { t.kind == ThingKind::Herbs && t.n == CROP }
fn empty(t: &Thing) -> bool { matches!(t.state, BARE | PICKED) }

impl World {
    fn garden_work_here(&self) -> bool {
        self.ways.above && self.home.road && self.floor.is_country() && self.seats() == 1
    }

    fn work_beds(&self) -> [Option<&Thing>; 2] {
        if !self.garden_work_here() { return [None, None]; }
        let mut trellises = self.floor.things.iter().filter(|t| t.kind == ThingKind::Trellis && !nursery::is_marker(t) && !creel::is_creel(t));
        let first = trellises.next().filter(|t| !t.gone);
        let mut framed = trellises.filter(|t| t.on && !t.gone);
        [first.or_else(|| framed.next()), framed.next()]
    }

    fn work_bed_for(&self, t: &Thing) -> Option<&Thing> {
        self.work_beds().into_iter().flatten().find(|bed| bed.id == t.id
            || (is_herb(t) || sunflower::is_flower(t)) && (t.x, t.y) == planted(bed))
    }

    fn work_crop(&self, bed: &Thing) -> Option<&Thing> {
        let at = planted(bed);
        self.floor.things.iter().find(|t| !t.gone && (t.x, t.y) == at
            && if sunflower::sown(bed) { sunflower::is_flower(t) } else { is_herb(t) })
    }

    fn bed_ground_waits(&self, bed: &Thing) -> Option<&'static str> {
        let (x, y) = planted(bed);
        let i = self.floor.idx(x, y);
        if self.floor.tile(x, y) != Tile::Floor || self.floor.flags[i] & SOLID != 0 || self.floor.soil[i] != Soil::Bed {
            return Some("The bed needs clear soil.");
        }
        if self.doused_at(x, y) { return Some("The bed is flooded. Let it drain."); }
        if !self.floor.under_sky(x, y) { return Some("The bed needs open sky."); }
        None
    }

    fn bed_waits(&self, bed: &Thing) -> Option<&'static str> {
        if let Some(why) = self.bed_ground_waits(bed) { return Some(why); }
        let (x, y) = planted(bed);
        let warm = self.sky_air(x, y);
        if sunflower::sown(bed) { return sunflower::waits(warm); }
        let thaw = if bed.v == REED_MULCH { REED_THAW } else { THAW };
        (warm < thaw).then_some(FROST)
    }

    fn mulch_aimed(&self, t: &Thing, bed: &Thing) -> bool {
        t.id == bed.id && bed.state != RIPE && !sunflower::sown(bed) && self.player.motion.bend >= 0.5 && self.sim.pitch <= -0.55
    }

    pub(crate) fn garden_work_line(&self, t: &Thing) -> Option<(String, bool)> {
        if nursery::is_marker(t) { return self.reed_nursery_line(t); }
        if creel::is_creel(t) { return self.creel_line(t); }
        if t.gone { return None; }
        let Some(bed) = self.work_bed_for(t) else { return self.garden_extension_line(t); };
        let stock = self.player.craft.store.of(Stuff::Wood);
        if self.mulch_aimed(t, bed) {
            let leaf = self.player.craft.store.of(Stuff::Leaf);
            return Some(if let Some(why) = self.bed_ground_waits(bed) { (why.into(), false) }
                else if bed.v == REED_MULCH { ("Reed mulch protects this crop from light frost".into(), false) }
                else { (format!("Lay reed mulch around the bed\n{leaf}/{REEDS} leaf. Cut the brown reed heads on the Shore"), leaf >= REEDS) });
        }
        if bed.state == RIPE && self.work_crop(bed).is_some() {
            if sunflower::sown(bed) { return Some(self.sunflower_harvest_line()); }
            return Some(if self.player.items.len() >= self.player.slots {
                ("Herbs are ready
Make room for a Potion of Healing".into(), false)
            } else {
                ("Brew a Potion of Healing from the herbs".into(), true)
            });
        }
        if empty(bed) && self.aims_to_sow_sunflowers() {
            let (x, y) = planted(bed);
            return Some(self.sunflower_sow_line(bed, self.bed_ground_waits(bed).or_else(|| sunflower::waits(self.sky_air(x, y)))));
        }
        if let Some(reason) = self.bed_waits(bed) {
            let note = if reason == FROST && bed.v != REED_MULCH { format!("{reason}\nCrouch and look down to lay reed mulch.") } else { reason.into() };
            return Some((note, false));
        }
        Some(match bed.state {
            BARE | PICKED => (format!("Mulch and sow the herb bed\n{stock}/{WOOD} wood. Crouch and look level for sunflowers."), stock >= WOOD),
            ROOTING if sunflower::sown(bed) => (format!("Sunflower shoots are taking root\nTend in {} s", bed.t.ceil() as u32), false),
            ROOTING => (format!("Cuttings are taking root
Tend in {} s", bed.t.ceil() as u32), false),
            TEND if sunflower::sown(bed) => ("Tend the sunflowers".into(), true),
            TEND => ("Tend the herb bed".into(), true),
            GROWING if sunflower::sown(bed) => (format!("Sunflower seeds are ripening\nReady in {} s", bed.t.ceil() as u32), false),
            GROWING => (format!("Herbs are growing
Ready in {} s", bed.t.ceil() as u32), false),
            _ => return None,
        })
    }

    pub(crate) fn use_garden_work(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if nursery::is_marker(t) { return self.replant_reeds(i); }
        if creel::is_creel(t) { return self.use_creel(i); }
        if !self.garden_work_line(t).is_some_and(|(_, ok)| ok) { return; }
        let Some(work) = self.work_bed_for(t) else { return self.fit_garden_extension(i); };
        let (bed, (x, y)) = (work.id, planted(work));
        if self.mulch_aimed(t, work) {
            if self.stock_used(Stuff::Leaf, REEDS) {
                self.floor.things[bed].v = REED_MULCH;
                self.emit(Ev::Buy, x, y, 0.);
                self.say("Reed mulch will protect this crop from light frost.");
            }
            return;
        }
        match self.floor.things[bed].state {
            BARE | PICKED => {
                if self.aims_to_sow_sunflowers() {
                    if self.stock_used(Stuff::Wood, SUNFLOWER_WOOD) { self.sow_sunflowers(bed, x, y); }
                    return;
                }
                if !self.stock_used(Stuff::Wood, WOOD) { return; }
                let t = &mut self.floor.things[bed];
                (t.state, t.t) = (ROOTING, EARLY);
                self.emit(Ev::Buy, x, y, 0.);
                self.say("The mulch holds the cuttings. Tend them when they have taken root.");
            }
            TEND => {
                let t = &mut self.floor.things[bed];
                (t.state, t.t) = (GROWING, if sunflower::sown(t) { SUNFLOWER_LATE } else { LATE });
                self.emit(Ev::Whet, x, y, 0.);
                self.say("You clear the weeds. Leave the bed a little longer.");
            }
            RIPE => {
                let Some(crop) = self.work_crop(&self.floor.things[bed]) else { return };
                let oil = sunflower::sown(&self.floor.things[bed]);
                let k = crop.id;
                self.floor.things[k].gone = true;
                self.props.retain(|p| p.thing != k);
                self.empty_garden_bed(bed);
                if oil { return self.take_sunflower_oil(x, y); }
                self.give(Item::Healing);
                if !self.knows(Item::Healing) { self.player.known.push(Item::Healing); }
                self.say("The fresh herbs make one Potion of Healing.");
            }
            _ => {}
        }
    }

    fn empty_garden_bed(&mut self, bed: usize) {
        let t = &mut self.floor.things[bed];
        (t.state, t.v, t.n) = (PICKED, 0, 0);
    }

    pub(crate) fn garden_work_step(&mut self) {
        self.reed_nursery_step();
        self.creel_step();
        self.coppice_step();
        let beds = self.work_beds().map(|bed| bed.map(|t| t.id));
        for id in beds.into_iter().flatten() { self.garden_bed_step(id); }
    }

    fn garden_bed_step(&mut self, id: usize) {
        let t = &self.floor.things[id];
        let (state, (x, y)) = (t.state, planted(t));
        if state == RIPE && self.work_crop(t).is_none() {
            self.empty_garden_bed(id);
            return;
        }
        if !matches!(state, ROOTING | GROWING) || self.bed_waits(t).is_some() { return; }
        let t = &mut self.floor.things[id];
        t.t = (t.t - DT).larger(0.);
        if t.t > 0. { return; }
        if state == ROOTING { t.state = TEND; }
        else {
            t.state = RIPE;
            let oil = sunflower::sown(t);
            let (room, face) = (t.room, t.face);
            if let Some(crop) = self.floor.things.iter_mut().find(|t| (t.x, t.y) == (x, y)
                && if oil { sunflower::is_flower(t) } else { is_herb(t) }) {
                crop.gone = false;
                self.props.retain(|p| p.thing != crop.id);
            } else {
                let (kind, mark) = if oil { (ThingKind::Sunflower, sunflower::FLOWER) } else { (ThingKind::Herbs, CROP) };
                let crop = self.floor.add_thing(kind, x, y, room);
                (crop.n, crop.face) = (mark, face);
            }
        }
    }
}
