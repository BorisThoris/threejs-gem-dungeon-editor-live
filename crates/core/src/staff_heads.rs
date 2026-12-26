//! The five heads of a staff. Once made they go in the bag, even the coal still in the fork.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use super::*;
use crate::craft::Craft;

const HEADS: [(&str, Stuff, &str); 5] = [
    ("Ferryman’s crook", Stuff::Wood, "Draw reaches further for loose matter and spills."),
    ("Glazier’s rod", Stuff::Gem, "The sight widens a line of cold."),
    ("Bell staff", Stuff::Iron, "A wider shoe hears a footfall sooner."),
    ("Collier’s fork", Stuff::Iron, "Carry three coals for Stoke. Fill from a fire or your lamp."),
    ("Mason’s rule", Stuff::Stone, "Plant beside a failing load to hold it up. Lift to release."),
];
const BARE: u8 = HEADS.len() as u8;
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Rig { head: u8, kept: u8, coals: u8 }
crate::pack::pack!(Rig { head, kept, coals });
impl Default for Rig { fn default() -> Self { Self { head: BARE, kept: 0, coals: 0 } } }
impl Rig {
    fn has(self, k: u8) -> bool { k < BARE && self.kept & (1 << k) != 0 }
    pub(super) fn sane(self) -> bool {
        (self.head == BARE || self.has(self.head)) && self.kept < (1 << BARE) && self.coals <= COALS && (self.coals == 0 || self.has(3))
    }
}
impl Craft {
    pub(crate) fn coals(&self) -> u8 { self.working.rig.coals }
    pub(crate) fn limit_coals(&mut self, n: u8) { self.working.rig.coals = self.coals().smaller(n); }
    pub(crate) fn bring_fork(&mut self) { self.start_staff(3); self.working.rig.coals = 1; }
    pub(crate) fn start_staff(&mut self, k: u8) {
        let r = &mut self.working.rig;
        if k < BARE { r.head = k; r.kept |= 1 << k; }
    }
    pub(crate) fn rig_text(&self) -> String {
        let r = self.working.rig;
        if r == Rig::default() { String::new() } else { format!("~{},{},{}", r.head, r.kept, r.coals) }
    }
    pub(crate) fn rig_from(&mut self, s: &str) {
        let mut v = s.split(',').map(str::parse::<u8>);
        if let (Some(Ok(head)), Some(Ok(kept)), Some(Ok(coals)), None) = (v.next(), v.next(), v.next(), v.next()) {
            let r = Rig { head, kept, coals };
            if r.sane() { self.working.rig = r; }
        }
    }
}
fn coals_of(p: &Player) -> u8 { if fits(p) == 3 { p.craft.coals() } else { 0 } }
impl Player {
    /// Which head is on their staff, and how many coals lie in it.
    pub fn staff_head(&self) -> (u8, u8) { (fits(self), coals_of(self)) }
}
fn fits(p: &Player) -> u8 {
    let k = Weapon::Staff as usize;
    if p.gear.blades[k].broke != crate::snaps::Broke::No || p.gear.dull[k] >= WORN { BARE } else { p.craft.working.rig.head }
}
impl World {
    /// A broken or worn-out staff no longer holds the head in place. The smith can set it right.
    pub fn staff_fit(&self) -> u8 { fits(&self.player) }
    /// Whose staff it is is nothing to the roof.
    pub(crate) fn mason_braces(&self, x: f32, y: f32) -> bool {
        self.anybody(|p| fits(p) == 4 && self.planted_by(p).is_some_and(|(a, b, _)| (a - x).hypotenuse(b - y) < BRACE && clear(&self.floor, a, b, x, y, false)))
    }
    /// Somebody has a prop under that tile.
    pub(crate) fn propped(&self, x: f32, y: f32) -> bool { let at = Some(self.floor.idx(x, y)); self.anybody(|p| p.arms.braced == at) }
    pub(super) fn staff_draws(&self) -> f32 {
        if self.staff_fit() == 0 && (self.player.weapon == Weapon::Staff || self.planted_staff().is_some()) { CROOK } else { 1. }
    }
    pub fn staff_coals(&self) -> u8 { coals_of(&self.player) }
    pub(super) fn carried_coals(&self) -> u8 {
        if self.staff_fit() == 3 && self.player.weapon == Weapon::Staff && self.planted_staff().is_none() { self.player.craft.working.rig.coals } else { 0 }
    }
    pub(super) fn use_coals(&mut self, n: u8) { self.player.craft.working.rig.coals -= n; }
    pub(super) fn fit_staff(&mut self, k: u8) {
        if self.planted_staff().is_some() { return self.say("Take up the staff first."); }
        if self.player.weapon != Weapon::Staff { return self.say("Hold the staff to fit it."); }
        if k == BARE {
            if self.staff_fit() != 3 { return self.say("Fit a sound Collier’s fork first."); }
            let n = COALS - self.staff_coals();
            if n == 0 { return self.say("The fork is full."); }
            let cost = EMBER * n as f32;
            let source = match self.ember_source(cost) { Ok(s) => s, Err(e) => return self.say(e) };
            self.take_embers(source, cost);
            self.player.craft.working.rig.coals = COALS;
            return self.say("Three embers in the cup.");
        }
        let Some(&(name, matter, _)) = HEADS.get(k as usize) else { return };
        if !self.player.craft.working.rig.has(k) && !self.stock_used(matter, FIT_GRAINS) {
            return self.say(format!("Make the head with {FIT_GRAINS} grains of {}.", matter.row().name));
        }
        self.player.craft.start_staff(k);
        if self.staff_fit() == BARE { self.say("The head is loose. Mend the staff at a forge."); } else { self.say(name); }
    }
    pub fn rune_choices(&self) -> Vec<(u8, &'static str, String, String, bool)> {
        let mut choices = Vec::new();
        let p = &self.player;
        let rig = p.craft.working.rig;
        let ready = p.weapon == Weapon::Staff && self.planted_staff().is_none();
        if p.weapons.contains(&Weapon::Staff) {
            for (i, &(name, s, how)) in HEADS.iter().enumerate() {
                let k = i as u8;
                let title = if rig.head == k {
                    format!("{name} · {}", if self.staff_fit() == k { "fitted" } else { "needs repair" })
                } else if rig.has(k) { format!("Fit {name}") } else { format!("{name} · {FIT_GRAINS} {}", s.row().name) };
                choices.push((72 + k, "Staff", title, if ready { how.into() } else { "Hold the staff to fit it.".into() }, ready && (rig.has(k) || p.craft.store.of(s) >= FIT_GRAINS)));
            }
            if rig.head == 3 { choices.push((77, "Staff", format!("Fill fork · {}/{}", rig.coals, COALS), "One fuel per coal. A visible flame or a raised lamp.".into(), ready && rig.coals < COALS)); }
        }
        choices.push((78, "Patterns", "Rehearse here".into(), "Test this aim for free. A foot tests your spot. For a shot, assume a hit here now.".into(), true));
        for (i, &(name, s, how)) in PATTERNS.iter().enumerate() {
            choices.push((80 + i as u8, "Patterns", format!("{name} · {}", s.cost()), format!("{}. {how}", s.title()), true));
        }
        choices
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{building::Fall, support::Load};

    #[test]
    fn the_rule_holds_the_load_only_until_you_take_it_up() {
        let mut w = World::lab(7);
        w.mobs.clear();
        (w.player.x, w.player.y, w.player.ether, w.player.weapon) = (9.5, 8.5, 40., Weapon::Staff);
        w.player.craft.start_staff(4);
        w.spell_command(87);
        assert!(w.cast_spell());
        let thing = w.lab_rest(ThingKind::Boards, 9.5, 8.5);
        let tile = w.floor.idx(9.5, 8.5);
        w.building.falls.push(Fall { thing, x: 9.5, y: 8.5, at: w.time, load: Load::Boards(tile), loose: false });
        w.building_step(Default::default());
        assert_eq!(w.building.falls.len(), 1);
        w.spell_command(8);
        w.building_step(Default::default());
        assert!(w.building.falls.is_empty());
    }
}
