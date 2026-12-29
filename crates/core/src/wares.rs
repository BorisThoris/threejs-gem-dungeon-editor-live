//! What is bought, carried and owed that has to do with matter: the relics that do something to it, and the handful of one stuff
//! that the man with the counter is short of. Each relic is one rule, and the rule asks the bank or an anatomy what is there; it
//! never knows a creature by name.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::*;
use crate::ether::parts;
use crate::map::*;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{craft::*, wares::*, FLOORS};
use gem_matter::{Stuff, breaks::Breaks, plan};

/// What the shopkeeper would pay for on this floor. Which it is follows from the floor; only whether he has it is remembered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Commission { pub stuff: Stuff, pub grains: u16, pub gems: i32, pub paid: bool }
crate::pack::pack!(Commission { stuff, grains, gems, paid });

impl World {
    pub(crate) fn has(&self, r: Relic) -> bool { self.player.relics.contains(&r) }
    pub(crate) fn pair(&self, p: Pair) -> bool { p.held(&self.player.relics) }

    // ------------------------------------------------------------ Gleaner's Hook
    /// How many times as far what is bound, dipped or mended with goes.
    pub(crate) fn thrift(&self) -> u16 { if self.has(Relic::Hook) { HOOK_GOES } else { 1 } }

    // ------------------------------------------------------------ Drowned Man's Boot
    /// Whoever a kick has thrown back is cold through, wherever he is by now.
    pub(crate) fn cold_touch(&mut self, m: &mut Mob) { if self.has(Relic::Glove) && m.mode != Mode::Dead && parts(m.kind) { self.chill_body(m); } }
    /// It has landed, or landed on nothing: there is cold in it either way, for the place it was meant for.
    pub(crate) fn cold_hand(&mut self) {
        if !self.has(Relic::Glove) { return; }
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let far = (crate::nav::ray(&self.floor, x, y, a, BOOT_REACH) - 0.1).larger(0.1);
        let at = (x + a.cosine() * far, y + a.sine() * far);
        if self.still(at, BOOT_WIDE, BOOT_SECS, crate::tuning::kick::REACH) { self.emit(Ev::Freeze, at.0, at.1, 4.); }
    }

    /// It has come down on the floor. What runs there is hard before the next step, and nobody stands fast on that.
    pub(crate) fn cold_step(&mut self, x: f32, y: f32) {
        if !self.has(Relic::Glove) { return; }
        // Where the foot is going, or a slide would end beyond its own ice.
        let (vx, vy) = (self.player.vx, self.player.vy);
        let k = BOOT_AHEAD / vx.hypotenuse(vy).larger(1.);
        self.frost(x + vx * k, y + vy * k, BOOT_TREADS, BOOT_STEP_SECS);
    }

    // ------------------------------------------------------------ Flint Pommel
    /// A blow is over, and `met` of what it met was as hard as iron. The spark goes for whatever will burn: where it was struck,
    /// and then back along the blow to the feet of whoever struck it.
    pub(crate) fn flint(&mut self, met: f32) {
        if !self.has(Relic::Flint) || met < SPARKS { return; }
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let far = (crate::nav::ray(&self.floor, x, y, a, FLINT_REACH) - 0.1).larger(0.1);
        for k in [1., 0.5, 0.] { if self.ignite_by(x + a.cosine() * far * k, y + a.sine() * far * k, 0., crate::blame::Spark::You) { break; } }
        if self.pair(Pair::ColdIron) { self.split(x + a.cosine() * far, y + a.sine() * far); }
    }
    /// Cold Iron: what is brittle with cold there falls to pieces all at once. Plates off whoever wears them, ice, a frozen door.
    fn split(&mut self, x: f32, y: f32) {
        self.shatter(x, y, SPLIT_REACH);
        for i in 0..self.floor.doors.len() {
            let c = self.floor.doors[i].center();
            if self.iced(i) && (c.0 - x).hypotenuse(c.1 - y) < SPLIT_REACH { self.thaw_door(i); self.burst(i, self.player.face); }
        }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.fightable() && parts(m.kind) && (m.x - x).hypotenuse(m.y - y) < SPLIT_REACH) {
            let p = plan(m.figure());
            let off: Vec<usize> = (0..m.body.skin.len()).filter(|i| m.body.skin[*i].held && m.body.skin[*i].frail > 0 && p.slots[*i].worn).collect();
            let to = self.within(m.x, m.y);
            for &i in &off {
                let (s, a) = (m.body.drop(&p.slots[i], i), i as f32 * 2.4);
                let h = 0.4 + (i % 11) as f32 * 0.1;
                let (gx, gy) = self.home(m.x + a.cosine() * 0.25, m.y + a.sine() * 0.25, h, to);
                self.free(s.loose(gx, gy, h, (a.cosine() * 1.6, a.sine() * 1.6, 1.2), m.kind == MobKind::Warden));
            }
            if !off.is_empty() { self.emit(Ev::IceBreaks, m.x, m.y, off.len() as f32); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }

    // ------------------------------------------------------------ The Full Count
    /// An edge's worth of whatever there is least of, out of a chest.
    pub(crate) fn full_count(&mut self) -> Option<Stuff> {
        if !self.pair(Pair::FullCount) { return None; }
        let least = Stuff::ALL.into_iter().filter(|s| s.hone().is_some()).min_by_key(|s| self.player.craft.store.of(*s))?;
        self.player.craft.store.add(least, EDGE_TAKES);
        Some(least)
    }

    // ------------------------------------------------------------ a commission
    /// What he is short of, now that the floor is furnished and peopled: something there is plenty of on it, wherever it is now,
    /// and that a store takes. He throws for it with dice of his own, so nothing else on the floor hears of it.
    pub(crate) fn commission(&mut self) {
        self.sim.commission = None;
        if self.depth > FLOORS || !self.floor.things.iter().any(|t| t.kind == ThingKind::Shopkeeper) { return; }
        let there = self.there_is();
        let all: Vec<Stuff> = Stuff::ALL.into_iter().filter(|s| s.hone().is_some() && there[*s as usize] >= ASKS as f32 * PLENTY).collect();
        if all.is_empty() { return; }
        let stuff = *Rng::named(self.seed, &format!("wants{}:{}", self.depth, self.cycle)).pick(&all);
        self.sim.commission = Some(Commission { stuff, grains: ASKS, gems: PAYS, paid: false });
    }
    /// About how many grains of each stuff could be had here by breaking things, killing things and prising things out, wherever
    /// one can walk to without a key or a bomb.
    pub(crate) fn there_is(&self) -> [f32; Stuff::ALL.len()] {
        let mut n = [0.; Stuff::ALL.len()];
        let walk = self.passage_reach();
        // Most of a thing goes to blocks, planks and plates, and only what crumbles is gathered: least of what is heaviest.
        let mut add = |f: gem_matter::Figure, body: bool| {
            let mut of = [0.; Stuff::ALL.len()];
            for s in &plan(f).slots { of[s.stuff as usize] += match s.stuff.breaks() { Breaks::Rings => RINGS, _ if body => BODIES, Breaks::Blocks => BLOCKS, _ => SPLINTERS }; }
            // No more of one thing than a bag takes.
            for (n, k) in n.iter_mut().zip(of) { *n += k.smaller(STORE_HOLDS as f32); }
        };
        // What there is one of in a whole run is worth more whole: he does not send anybody to break it.
        for t in self.floor.things.iter().filter(|t| !t.gone && is_breakable(t.kind) && !self.wondrous(t.room) && self.passage_near(&walk, t)) { if let Some((f, _)) = crate::props::stance(t) { add(f, false); } }
        // Nobody can be told to go and kill the Warden.
        for m in self.mobs.iter().filter(|m| m.fightable() && parts(m.kind) && !matches!(m.kind, MobKind::Warden | MobKind::Keeper | MobKind::Crown) && walk[self.floor.idx(m.x, m.y)]) { add(m.figure(), true); }
        n[Stuff::Gem as usize] += self.floor.things.iter().filter(|t| t.kind == ThingKind::Vein && !t.gone && self.passage_near(&walk, t)).count() as f32 * VEIN_SHEDS as f32;
        n
    }
    /// What he still wants, if he wants anything.
    pub fn wanted(&self) -> Option<Commission> { self.sim.commission.filter(|c| !c.paid) }
    /// The same, if there is enough of it in the bag.
    pub(crate) fn can_hand_over(&self) -> Option<Commission> { self.wanted().filter(|c| self.player.craft.store.of(c.stuff) >= c.grains) }
    /// Whether Use would hand it over rather than have him do what else he does. Looking down at the counter says so; if only one
    /// of the two can be had, it is that one.
    pub(crate) fn hands_over(&self, served: bool) -> bool { self.can_hand_over().is_some() && (!served || self.sim.pitch < LOOKS_DOWN) }
    /// His prompt: what he does, as always, and under it what he is short of. `service`: what he would do, and whether it can be
    /// paid for.
    pub(crate) fn counter(&self, service: Option<(String, bool)>) -> (String, bool) {
        let Some(c) = self.wanted() else { return service.unwrap_or(("He has nothing to tell you".into(), false)) };
        let (what, n) = (c.stuff.row().name, self.player.craft.store.of(c.stuff));
        let gems = format!("{} gem{}", c.gems, if c.gems == 1 { "" } else { "s" });
        let give = format!("ive him {} {what} for {gems}", c.grains);
        match service {
            None if n >= c.grains => (format!("G{give}"), true),
            None => (format!("He wants {} {what} and pays {gems}. You have {n}", c.grains), false),
            Some((s, ok)) if n < c.grains => (format!("{s}\nHe wants {} {what} too, for {gems}. You have {n}", c.grains), ok),
            Some((s, ok)) if self.hands_over(ok) => (format!("G{give}\n{}{s}", if ok { "Look up: " } else { "After that: " }), true),
            Some((s, ok)) => (format!("{s}\nLook down: g{give}"), ok),
        }
    }
    pub(crate) fn hand_over(&mut self) {
        let Some(c) = self.can_hand_over() else { return };
        if !self.player.craft.store.spend(c.stuff, c.grains) { return; }
        self.sim.commission = Some(Commission { paid: true, ..c });
        // Paid over a counter, and nobody hears it.
        self.player.gems += c.gems;
        self.stats.taken += c.gems;
        let (x, y) = (self.player.x, self.player.y);
        self.taken(gem_matter::Figure::Gem, x, y);
        self.emit(Ev::Gem, x, y, c.gems as f32);
        self.say(format!("He weighs the {} in his hand, and pays. \u{201c}That will do for this floor.\u{201d}", c.stuff.row().name));
    }
}
