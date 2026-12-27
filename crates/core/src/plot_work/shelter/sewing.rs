//! The standing screen gives a dry place to weave and close a padded jacket beside the fire.

use super::{SCREEN, plot_contains, span_at, span_of};
use crate::arsenal::outfit::QUILT;
use crate::gear::suit_with;
use crate::map::{Thing, ThingKind};
use crate::tuning::{gear::QUILT_TOGGLES, shelter_sewing::*};
use crate::{Ev, Phase, World};
use gem_matter::{Figure, Stuff};
use std::sync::OnceLock;

const COAT: Figure = Figure::Ironhand;

pub(super) fn quilt_cloth() -> u16 {
    static STOCK: OnceLock<u16> = OnceLock::new();
    *STOCK.get_or_init(|| suit_with(COAT, QUILT_PLATES).worn as u16)
}

#[derive(Clone, Copy)]
enum Work { Weave, Sew }
impl Work {
    fn title(self) -> &'static str { match self { Self::Weave => "Weave reed cloth", Self::Sew => "Sew a Buttoned Quilted jack" } }
}

impl World {
    pub(super) fn sewing_fire(&self, middle: usize) -> Option<&Thing> {
        let f = &self.floor;
        f.things.iter().find(|t| t.kind == ThingKind::Brazier && !t.gone && plot_contains(t.x, t.y)
            && f.beside(middle).any(|i| f.idx(t.x, t.y) == i))
    }

    fn sewing_offer(&self, screen: &Thing) -> Option<(Work, String, bool)> {
        let span = span_of(screen)?;
        let p = &self.player;
        if screen.v != SCREEN || screen.gone || !self.village_jobs_here() || self.phase != Phase::Play
            || p.vz != 0. || self.sim.pitch.abs() > LOOK_LEVEL || !plot_contains(p.x, p.y) { return None; }
        let tile = self.floor.idx(p.x, p.y);
        let (x, y) = self.plot_middle(tile);
        if span != span_at(x, y) || self.player_place() != tile
            || !crate::nav::clear(&self.floor, p.x, p.y, screen.x, screen.y, false) { return None; }

        let work = if p.motion.bend >= 0.5 { Work::Weave } else { Work::Sew };
        let no = |words: &str| Some((work, words.into(), false));
        if !self.shelter_middle(tile) { return no("The work needs the middle roof panel."); }
        if self.doused_at(x, y) { return no("The work needs dry ground. Let it drain."); }
        if !self.sewing_fire(tile).is_some_and(|t| t.on) { return no("Light a brazier beside this shelter."); }
        let stock = &p.craft.store;
        match work {
            Work::Weave => {
                if stock.room(Stuff::Cloth) < CLOTH { return no("Make room in your pouch for the cloth."); }
                let leaf = stock.of(Stuff::Leaf);
                Some((work, format!("{leaf}/{LEAF} loose leaf for {CLOTH} cloth. Stand to sew a coat."), leaf >= LEAF))
            }
            Work::Sew => {
                if p.gear.plates.is_some() { return no("Put away the coat you are wearing."); }
                let (cloth, wood, price) = (stock.of(Stuff::Cloth), stock.of(Stuff::Wood), quilt_cloth());
                Some((work, format!("{cloth}/{price} cloth and {wood}/{QUILT_TOGGLES} wood. Crouch to weave cloth."), cloth >= price && wood >= QUILT_TOGGLES))
            }
        }
    }

    pub(crate) fn meadow_sewing_line(&self, t: &Thing) -> Option<(String, bool)> {
        let (work, note, ok) = self.sewing_offer(t)?;
        Some((format!("{}\n{note}", work.title()), ok))
    }

    pub(crate) fn meadow_sew(&mut self, t: &Thing) -> bool {
        let Some((work, _, ok)) = self.sewing_offer(t) else { return false };
        if !ok { return true; }
        let notice = match work {
            Work::Weave => {
                if !self.stock_used(Stuff::Leaf, LEAF) { return true; }
                self.player.craft.store.add(Stuff::Cloth, CLOTH);
                format!("You weave {CLOTH} cloth from the reeds.")
            }
            Work::Sew => {
                // Both amounts were checked before the first payment.
                self.stock_used(Stuff::Cloth, quilt_cloth());
                self.stock_used(Stuff::Wood, QUILT_TOGGLES);
                self.player.gear.plates = Some((COAT, suit_with(COAT, QUILT_PLATES)));
                self.player.arms.lining = QUILT;
                self.player.clothe();
                if let Some((f, body)) = &mut self.player.gear.plates { crate::coat_finish::close_quilt(*f, body); }
                "You sew and button a Quilted jack. The padded cloth slows the chill.".into()
            }
        };
        self.write_checkpoint();
        self.emit(Ev::Whet, t.x, t.y, 0.);
        self.say(notice);
        true
    }
}
