//! One bed at the kitchen garden. The trellis keeps the work while the yard is here.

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

fn planted(t: &Thing) -> (f32, f32) { (t.x, t.y + PLANTED_AT) }
fn is_crop(t: &Thing) -> bool { t.kind == ThingKind::Herbs && t.n == CROP }

impl World {
    fn garden_work_here(&self) -> bool {
        self.ways.above && self.home.road && self.floor.is_country() && self.seats() == 1
    }

    fn working_bed(&self) -> Option<&Thing> {
        self.garden_work_here().then(|| self.floor.things.iter().find(|t| t.kind == ThingKind::Trellis))?
    }

    fn work_crop(&self) -> Option<&Thing> {
        self.floor.things.iter().find(|t| is_crop(t) && !t.gone)
    }

    fn bed_waits(&self, bed: &Thing) -> Option<&'static str> {
        let (x, y) = planted(bed);
        let i = self.floor.idx(x, y);
        if self.floor.tile(x, y) != Tile::Floor || self.floor.flags[i] & SOLID != 0 || self.floor.soil[i] != Soil::Bed {
            return Some("The bed needs clear soil.");
        }
        if self.doused_at(x, y) { return Some("The bed is flooded. Let it drain."); }
        if !self.floor.under_sky(x, y) { return Some("The bed needs open sky."); }
        if self.sky_air(x, y) < THAW { return Some("The bed is cold. Wait for a thaw."); }
        None
    }

    pub(crate) fn garden_work_line(&self, t: &Thing) -> Option<(String, bool)> {
        let bed = self.working_bed().filter(|b| !b.gone)?;
        if t.id != bed.id && !is_crop(t) { return None; }
        let stock = self.player.craft.store.of(Stuff::Wood);
        if t.gone { return None; }
        if bed.state == RIPE && self.work_crop().is_some() {
            return Some(if self.player.items.len() >= self.player.slots {
                ("Herbs are ready
Make room for a Potion of Healing".into(), false)
            } else {
                ("Brew a Potion of Healing from the herbs".into(), true)
            });
        }
        if let Some(reason) = self.bed_waits(bed) { return Some((reason.into(), false)); }
        Some(match bed.state {
            BARE | PICKED => (format!("Mulch and sow the herb bed
{stock}/{WOOD} wood"), stock >= WOOD),
            ROOTING => (format!("Cuttings are taking root
Tend in {} s", bed.t.ceil() as u32), false),
            TEND => ("Tend the herb bed".into(), true),
            GROWING => (format!("Herbs are growing
Ready in {} s", bed.t.ceil() as u32), false),
            _ => return None,
        })
    }

    pub(crate) fn use_garden_work(&mut self, i: usize) {
        let t = &self.floor.things[i];
        if !self.garden_work_line(t).is_some_and(|(_, ok)| ok) { return; }
        let bed = self.working_bed().expect("offered a bed").id;
        let (x, y) = planted(&self.floor.things[bed]);
        match self.floor.things[bed].state {
            BARE | PICKED => {
                if !self.stock_used(Stuff::Wood, WOOD) { return; }
                let t = &mut self.floor.things[bed];
                (t.state, t.t) = (ROOTING, EARLY);
                self.emit(Ev::Buy, x, y, 0.);
                self.say("The mulch holds the cuttings. Tend them when they have taken root.");
            }
            TEND => {
                let t = &mut self.floor.things[bed];
                (t.state, t.t) = (GROWING, LATE);
                self.emit(Ev::Whet, x, y, 0.);
                self.say("You clear the weeds. Leave the herbs a little longer.");
            }
            RIPE => {
                let Some(crop) = self.work_crop() else { return };
                let k = crop.id;
                self.floor.things[k].gone = true;
                self.props.retain(|p| p.thing != k);
                self.floor.things[bed].state = PICKED;
                self.give(Item::Healing);
                if !self.knows(Item::Healing) { self.player.known.push(Item::Healing); }
                self.say("The fresh herbs make one Potion of Healing.");
            }
            _ => {}
        }
    }

    pub(crate) fn garden_work_step(&mut self) {
        let Some(t) = self.working_bed().filter(|t| !t.gone) else { return };
        let (id, state, (x, y)) = (t.id, t.state, planted(t));
        if state == RIPE && self.work_crop().is_none() {
            self.floor.things[id].state = PICKED;
            return;
        }
        if !matches!(state, ROOTING | GROWING) || self.bed_waits(t).is_some() { return; }
        let t = &mut self.floor.things[id];
        t.t = (t.t - DT).larger(0.);
        if t.t > 0. { return; }
        if state == ROOTING { t.state = TEND; }
        else {
            t.state = RIPE;
            let (room, face) = (t.room, t.face);
            if let Some(crop) = self.floor.things.iter_mut().find(|t| is_crop(t)) {
                crop.gone = false;
                self.props.retain(|p| p.thing != crop.id);
            } else {
                let crop = self.floor.add_thing(ThingKind::Herbs, x, y, room);
                (crop.n, crop.face) = (CROP, face);
            }
        }
    }
}
