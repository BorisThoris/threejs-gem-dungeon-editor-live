//! A spent windfall leaves room for one coppice. The saw keeps the planting, and cuts what is left on the grown shrub.

use super::{is_saw, is_windfall};
use crate::land::Soil;
use crate::map::{SOLID, Thing, ThingKind, Tile};
use crate::tuning::{DT, coppice::*, ether::GRAINS_MAX};
use crate::World;
use gem_matter::{Stuff, same::Alike};

const GROWING: u8 = 1;
const COPPICE: u8 = 1;

fn is_coppice(t: &Thing, saw: usize) -> bool { t.kind == ThingKind::Bush && t.v == COPPICE && t.n == saw as i32 }
fn wood(stuff: Stuff) -> bool { stuff == Stuff::Wood }

impl World {
    fn coppice_plot(&self, saw: &Thing) -> Option<&Thing> {
        if !is_saw(saw) || saw.gone || !self.village_jobs_here() { return None; }
        self.floor.things.get(saw.n as usize).filter(|t| is_windfall(t) && t.gone)
    }

    fn coppice_crop(&self, saw: usize) -> Option<&Thing> { self.floor.things.iter().find(|t| is_coppice(t, saw)) }

    fn coppice_waits(&self, plot: &Thing) -> Option<&'static str> {
        let (x, y) = (plot.x, plot.y);
        let f = &self.floor;
        let tile = f.idx(x, y);
        if f.tiles[tile] != Tile::Floor || f.flags[tile] & SOLID != 0 || !matches!(f.soil[tile], Soil::Meadow | Soil::Wood)
            || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == tile) {
            return Some("Clear the ground where the windfall lay.");
        }
        if f.deck_over(tile).is_some() || !f.under_sky(x, y) { return Some("The coppice needs open sky."); }
        if self.watery(x, y) || self.doused_at(x, y) { return Some("The coppice is flooded. Let it drain."); }
        (self.sky_air(x, y) < WARM).then_some("The coppice needs warmer ground.")
    }

    pub(super) fn coppice_line(&self, saw: &Thing) -> Option<(String, bool)> {
        let plot = self.coppice_plot(saw)?;
        if let Some(crop) = self.coppice_crop(saw.id).filter(|t| !t.gone) {
            let held = self.wood_stock(crop, wood);
            return Some(if held == 0 { ("Clear the spent coppice before planting again.".into(), false) }
                else if self.grains.len() + held > GRAINS_MAX { ("Clear the loose debris before sawing".into(), false) }
                else { (format!("Saw the coppice\n{held} wood on the stems"), true) });
        }
        if let Some(why) = self.coppice_waits(plot) { return Some((why.into(), false)); }
        if saw.state == GROWING { return Some((format!("Coppice taking root\n{:.0} seconds of warm ground left", saw.t.ceil()), false)); }
        let had = self.player.craft.store.of(Stuff::Leaf);
        Some((format!("Plant a coppice beside the saw\n{had}/{CUTTINGS} leaf"), had >= CUTTINGS))
    }

    pub(super) fn use_coppice(&mut self, i: usize) {
        if !self.coppice_line(&self.floor.things[i]).is_some_and(|(_, ok)| ok) { return; }
        if let Some(crop) = self.coppice_crop(i).filter(|t| !t.gone) {
            if self.loosen_wood(crop.id, wood) { self.say("The coppice is cut. Gather the wood, and plant again for another crop."); }
            return;
        }
        if !self.stock_used(Stuff::Leaf, CUTTINGS) { return; }
        (self.floor.things[i].state, self.floor.things[i].t) = (GROWING, ROOTS);
        self.say("You mulch the coppice with reed cuttings. Come back when the stems stand.");
    }

    pub(crate) fn coppice_step(&mut self) {
        if !self.village_jobs_here() { return; }
        let Some(saw) = self.floor.things.iter().find(|t| is_saw(t) && !t.gone && t.state == GROWING) else { return };
        let Some(plot) = self.coppice_plot(saw) else { return };
        if self.coppice_waits(plot).is_some() { return; }
        let (i, room, x, y, face) = (saw.id, plot.room, plot.x, plot.y, plot.face);
        let t = (saw.t - DT).larger(0.);
        self.floor.things[i].t = t;
        if t > 0. { return; }
        self.floor.things[i].state = 0;
        if let Some(crop) = self.coppice_crop(i) {
            let id = crop.id;
            self.props.retain(|p| p.thing != id);
            self.floor.things[id].gone = false;
        } else {
            let crop = self.floor.add_thing(ThingKind::Bush, x, y, room);
            (crop.v, crop.n, crop.face) = (COPPICE, i as i32, face);
            let id = crop.id;
            self.leaves_add(id);
        }
        self.sim.dirty = true;
    }
}
