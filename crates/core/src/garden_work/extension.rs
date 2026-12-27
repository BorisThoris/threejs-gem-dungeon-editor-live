//! A spare trellis can be framed into a second bed, so lamps and herbs can both be provisioned.

use super::{nursery, planted};
use crate::{Ev, World, map::{Thing, ThingKind}};
use crate::tuning::garden_work::{FRAME_AIM, FRAME_IRON, FRAME_WOOD};
use gem_matter::Stuff;

fn spare_trellis(t: &Thing) -> bool {
    t.kind == ThingKind::Trellis && !t.on && !t.gone && !nursery::is_marker(t)
        && crate::garden::walled(t.x.floor() as i32, t.y.floor() as i32)
}

impl World {
    pub(super) fn garden_extension_line(&self, t: &Thing) -> Option<(String, bool)> {
        if !self.village_jobs_here() || self.player.motion.bend < 0.5 || self.sim.pitch > FRAME_AIM
            || !spare_trellis(t) { return None; }
        let [first, second] = self.work_beds();
        if first.is_some_and(|bed| bed.id == t.id) || second.is_some() { return None; }
        if let Some(why) = self.bed_ground_waits(t) { return Some((why.into(), false)); }
        let (x, y) = planted(t);
        let i = self.floor.idx(x, y);
        if self.floor.things.iter().any(|other| other.id != t.id && !other.gone && self.floor.idx(other.x, other.y) == i) {
            return Some(("Clear the ground at the foot of this trellis before framing it".into(), false));
        }
        let store = &self.player.craft.store;
        let (wood, iron) = (store.of(Stuff::Wood), store.of(Stuff::Iron));
        Some((format!("Frame a second work bed\n{wood}/{FRAME_WOOD} wood and {iron}/{FRAME_IRON} iron"), wood >= FRAME_WOOD && iron >= FRAME_IRON))
    }

    /// The offer checked both materials before either is taken.
    pub(super) fn fit_garden_extension(&mut self, id: usize) {
        self.stock_used(Stuff::Wood, FRAME_WOOD);
        self.stock_used(Stuff::Iron, FRAME_IRON);
        let t = &mut self.floor.things[id];
        t.on = true;
        let (x, y) = (t.x, t.y);
        self.emit(Ev::Bar, x, y, 0.);
        self.say("The second work bed is ready. Grow herbs in one and oil seeds in the other, or sow both alike.");
    }

    pub(crate) fn garden_project_brief(&self) -> (Option<(f32, f32)>, String) {
        let [first, second] = self.work_beds();
        let at = |t: &Thing| (t.x, t.y);
        if let Some(bed) = first {
            let mut note = self.garden_work_line(bed).map_or_else(|| "Check this trellis.".into(), |(line, _)| line.replace('\n', ". "));
            if !note.ends_with('.') { note.push('.'); }
            if second.is_some() { note.push_str(" The second bed has its own crop."); }
            else { note.push_str(&format!(" Frame a spare for {FRAME_WOOD} wood and {FRAME_IRON} iron. Crouch and look down.")); }
            (Some(at(bed)), note)
        } else if let Some(spare) = self.floor.things.iter().find(|t| spare_trellis(t)) {
            (Some(at(spare)), format!("Frame this spare trellis for {FRAME_WOOD} wood and {FRAME_IRON} iron to work the garden again."))
        } else { (None, "The kitchen garden needs a standing trellis.".into()) }
    }
}
