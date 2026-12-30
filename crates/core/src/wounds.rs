//! What a blow, the cold or a fire leaves on the player besides the heart it took. (Poison is `poison.rs`'s.) Everything that would hurt the
//! player goes through `struck` or `ails`, so there is one place that says how much of it bites, and one setting for it: the
//! dungeon does the same thing to everybody, and only the player's side of it is ever softened.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::coat_finish::Work;
use crate::map::{Biome, ThingKind};
use crate::state::*;
use crate::tuning::wounds::*;
use crate::tuning::{DT, USE_REACH, gear::{KILN_SHADE, KILN_TILE_WEIGHT, QUILT_PAD_WEIGHT, QUILT_WARMTH}};
use gem_matter::arms::Force;
use gem_matter::{Stuff, chills};

/// What can be wrong with the player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Ail { Bleed, Chill, Burn, /// The arm that holds the weapon is shaken.
    Arm, Leg }
impl Ail { pub const ALL: [Ail; 5] = [Ail::Bleed, Ail::Chill, Ail::Burn, Ail::Arm, Ail::Leg];
    /// Two words for it.
    pub fn name(self) -> &'static str { ["Bleeding", "Chilled", "Burnt", "Shaken arm", "Bad leg"][self as usize] }
}

/// How much of it the player is to feel. It changes nothing for anybody else.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Bites { Off, #[default] Light, Full }
crate::pack::pack_all!(Bites);
impl Bites {
    pub const ALL: [Bites; 3] = [Bites::Off, Bites::Light, Bites::Full];
    pub fn word(self) -> &'static str { ["Off", "Light", "Full"][self as usize] }
}

/// What hits the player: what kind of blow, of what stuff, and how high up.
#[derive(Clone, Copy, Debug)]
pub struct Strike { pub force: Force, pub stuff: Stuff, pub h: f32 }
impl Default for Strike { fn default() -> Strike { Strike { force: Force::BLUNT, stuff: Stuff::Stone, h: 1. } } }
impl Strike {
    pub const fn of(force: Force, stuff: Stuff, h: f32) -> Strike { Strike { force, stuff, h } }
    /// What the ones hit with that have no hands to look at: the Keeper, the thing that comes when you stay, the Crown's beat
    /// through the floor, an arm of the arena, a bomb at the feet, and a sac.
    pub const HALBERD: Strike = Strike::of(Force { edge: 0.6, point: 0.1, blunt: 0.3, weight: 2. }, Stuff::Iron, 1.1);
    pub const SCYTHE: Strike = Strike::of(Force { edge: 0.8, point: 0.2, blunt: 0., weight: 1. }, Stuff::Iron, 1.1);
    pub const QUAKE: Strike = Strike::of(Force { edge: 0., point: 0., blunt: 1., weight: 2. }, Stuff::Stone, 0.1);
    pub const SWEEP: Strike = Strike::of(Force { edge: 0., point: 0.3, blunt: 0.7, weight: 1.5 }, Stuff::Iron, 0.42);
    pub const BLAST: Strike = Strike::of(Force { edge: 0., point: 0.4, blunt: 0.6, weight: 2.5 }, Stuff::Iron, 0.3);
    pub const SPLASH: Strike = Strike::of(Force { edge: 0., point: 0., blunt: 0.2, weight: 0.6 }, Stuff::Bile, 0.8);
}

/// What can be done about a wound where the player stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Treatment { /// With what hangs or lies there, by thing, or with loose rags.
    Bind(Option<usize>), /// With something hot. It costs a burn.
    Sear, /// With the cloth the delver has kept.
    BindStock }
pub(crate) const SEAR_IN_COALS: &str = "Sear the wound shut at the brazier";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wounds { much: [f32; Ail::ALL.len()], pub bites: Bites, /// Quarters already told of, and what somebody is still adding to in this step.
    told: [u8; Ail::ALL.len()], fresh: [bool; Ail::ALL.len()], /// Seconds of the worst bleeding, so far.
    bled: f32 }
crate::pack::pack!(Wounds { much, bites, told, fresh, bled });
impl Wounds {
    /// How bad it is, 0 to 1.
    pub fn of(&self, a: Ail) -> f32 { self.much[a as usize] }
    /// Bad enough to be worth showing, or doing something about.
    pub fn shows(&self, a: Ail) -> bool { self.of(a) > SCRATCH }
    pub fn any(&self) -> bool { Ail::ALL.iter().any(|a| self.shows(*a)) }
    /// What there is to put a binding on, the worst first: blood, and then whichever limb it is.
    pub fn binds(&self) -> Option<Ail> {
        if self.shows(Ail::Bleed) { return Some(Ail::Bleed); }
        let limb = if self.of(Ail::Arm) >= self.of(Ail::Leg) { Ail::Arm } else { Ail::Leg };
        self.shows(limb).then_some(limb)
    }
    /// Seconds until it is over, if nobody does anything about it.
    pub fn left(&self, a: Ail) -> f32 { self.of(a) * self.lasts(a) }
    fn lasts(&self, a: Ail) -> f32 { LASTS[a as usize] * if self.bites == Bites::Full { LINGERS } else { 1. } }

    // What comes of it. Every one of these is nothing at all for whoever is whole.
    /// The share of the player's pace that is left.
    pub fn gait(&self, sprints: bool) -> f32 { (1. - if sprints { LIMP * self.of(Ail::Leg) } else { 0. } - STIFF * self.of(Ail::Chill)).larger(WORST_GAIT) }
    /// How many times as long it is from one blow to the next, and from one kick to the next.
    pub fn slowness(&self) -> f32 { 1. + SHAKEN * self.of(Ail::Arm) + NUMB * self.of(Ail::Chill) }
    pub fn soreness(&self) -> f32 { 1. + SORE * self.of(Ail::Burn) }
    /// How far off its line a shaken arm has the weapon.
    pub fn waver(&self, time: f32) -> f32 { WAVERS * self.of(Ail::Arm) * (time * 4.3).sine() }

    pub(crate) fn whole(&self) -> bool { self.much.iter().all(|n| *n == 0.) }
    /// All of it that decides anything, for a sum over the run.
    pub(crate) fn told_by(&self) -> [f32; Ail::ALL.len() + 1] { let [a, b, c, d, e] = self.much; [a, b, c, d, e, self.bled] }
    pub(crate) fn audit(&self) -> Result<(), String> { if self.much.iter().all(|n| (0. ..=1.).contains(n)) && (0. ..=BLEEDS_OUT).contains(&self.bled) { Ok(()) } else { Err(format!("wounds of {:?}, bled {}", self.much, self.bled)) } }
    pub(crate) fn to_text(self) -> String { format!("wounds={}", self.much.iter().chain([&self.bled]).map(f32::to_string).collect::<Vec<_>>().join(",")) }
    /// All of it or, if any of it is nonsense, none.
    pub(crate) fn from_text(s: Option<&str>) -> Wounds {
        let n: Vec<f32> = s.unwrap_or("").split(',').filter_map(|n| n.parse().ok()).collect();
        let Ok([much @ .., bled]) = <[f32; Ail::ALL.len() + 1]>::try_from(n) else { return Wounds::default() };
        let w = Wounds { much, bled, told: much.map(quarter), ..Default::default() };
        if w.audit().is_ok() { w } else { Wounds::default() }
    }
}
fn quarter(n: f32) -> u8 { (n * 4.).ceil() as u8 }
/// An initial layer can shield a body before every fitted place is covered.
fn layered(cover: f32, weight: f32, most: f32) -> f32 {
    let covered = cover * weight;
    most * covered / (1. - cover + covered)
}

impl World {
    fn wound_said(&mut self, kind: Ev, a: Ail, n: f32) { self.events.push(Event { kind, x: self.player.x, y: self.player.y, h: 1., n, cells: a as u64, mob: None }); }
    /// How much of anything the setting lets through.
    fn bitten(&self) -> f32 { match self.player.wounds.bites { Bites::Off => 0., Bites::Light => LIGHT, Bites::Full => 1. } }
    pub(crate) fn wound_is(&mut self, a: Ail, much: f32) {
        let (w, k) = (&mut self.player.wounds, a as usize);
        let (now, was) = (much.clamp(0., 1.), w.much[k]);
        w.much[k] = now;
        if now == 0. {
            w.told[k] = 0; if a == Ail::Bleed { w.bled = 0.; }
            if was > 0. { self.wound_said(Ev::Eased, a, 0.); }
            return;
        }
        // Said when it begins and each time it is a good deal worse, not all the while something lasts, and not twice for a
        // wound that is a little better and a little worse again.
        let q = quarter(now);
        if q > w.told[k] { w.told[k] = q; self.wound_said(Ev::Wound, a, now); } else { w.told[k] = w.told[k].smaller(q + 1); }
    }
    /// Something is the matter with the player from now on, or more so: `much` is a share of as bad as it gets. This is the way
    /// in for whatever chills or burns; what comes of it is decided here. Whoever does it a little in every step can:
    /// nothing wears off while it is still being added to.
    pub(crate) fn ails(&mut self, a: Ail, much: f32) {
        let k = self.bitten();
        if k == 0. || self.phase != Phase::Play || self.spared() || much.is_nan() || much <= 0. { return; }
        let had = self.player.wounds.of(a);
        let worse = if a == Ail::Burn && had > 0. { TENDER } else { 1. };
        let gear = &self.player.gear;
        let through = match a {
            Ail::Chill => 1. - layered(gear.worked(Work::Quilt), QUILT_PAD_WEIGHT, QUILT_WARMTH),
            Ail::Burn => 1. - layered(gear.worked(Work::Kiln), KILN_TILE_WEIGHT, KILN_SHADE),
            _ => 1.,
        };
        self.player.wounds.fresh[a as usize] = true;
        self.wound_is(a, had + much * k * worse * through);
        if self.sim.closes { self.wound_is(a, 0.); }
    }
    /// And less so. Says whether there was anything to ease.
    pub(crate) fn eases(&mut self, a: Ail, much: f32) -> bool {
        let had = self.player.wounds.of(a);
        if had <= 0. { return false; }
        self.wound_is(a, (had - much).larger(0.));
        true
    }
    /// How open the player is to what is on a blade, in the water or underfoot, 0 to 1: it gets in where blood gets out.
    pub fn open_wound(&self) -> f32 { self.player.wounds.of(Ail::Bleed) }
    /// The setting. The shell says it before it steps.
    pub fn set_bites(&mut self, b: Bites) { if self.player.wounds.bites != b { self.player.wounds = Wounds { bites: b, ..if b == Bites::Off { Wounds::default() } else { self.player.wounds } }; } }
    /// Whatever heals a heart heals the rest.
    pub(crate) fn wounds_mend(&mut self) { for a in Ail::ALL { self.eases(a, 1.); } }

    /// A blow that got to the player, having taken `n` hearts: what it leaves behind.
    pub(crate) fn wounded(&mut self, s: &Strike, n: i32, fx: f32, fy: f32) {
        // Whether there is flesh there to be hurt is no matter of the setting.
        let at = self.limb_hit(s, fx, fy);
        if self.limb_struck(at, s, n, fx, fy) { return; }
        let (p, f) = (&self.player, &s.force);
        let sharp = f.edge + f.point;
        // Iron that stopped the blow stopped what is sharp about it, and not all of the weight.
        let (cuts, jars) = if n > 0 { (sharp * (1. - 0.5 * p.gear.armour()), f.blunt) } else { (0., (f.blunt + sharp * EDGE_JARS) * THROUGH_IRON) };
        let jars = jars * (f.weight / STUNS).smaller(1.);
        self.ails(Ail::Bleed, cuts);
        if at == gem_matter::Zone::LegL { self.ails(Ail::Leg, (jars + cuts * HAMSTRINGS).smaller(1.)); } else { self.ails(Ail::Arm, jars * if at == gem_matter::Zone::ArmL { FAR_SIDE } else { 1. }); }
    }

    /// Every step: what the place does to the player, what the wounds do, and what is left of them.
    pub(crate) fn wounds_step(&mut self) {
        if self.player.wounds.bites == Bites::Off || self.phase != Phase::Play { return; }
        self.catch_cold();
        let w = self.player.wounds;
        self.player.wounds.fresh = Default::default();
        if w.much.iter().all(|n| *n <= 0.) { return; }
        for a in Ail::ALL {
            if w.of(a) <= 0. { continue; }
            let helped = self.helps(a);
            let wears = if w.fresh[a as usize] || a == Ail::Burn && self.by_a_fire(SMARTS) { 0. } else { 1. / w.lasts(a) };
            if helped + wears > 0. { self.eases(a, (helped + wears) * DT); }
        }
        self.bleeds();
    }
    /// What about this place and about standing in it is good for one of them, as a share a second.
    fn helps(&self, a: Ail) -> f32 {
        let p = &self.player;
        match a {
            Ail::Chill if self.warm_here() => 1. / FIRE_WARMS,
            Ail::Chill if p.sprinting => 1. / RUN_WARMS,
            Ail::Burn if self.doused_at(p.x, p.y) || self.icy_here() => 1. / WATER_COOLS,
            Ail::Arm | Ail::Leg if self.sim.still > REST_AFTER && !matches!(p.act, Act::Attack | Act::Kick) => 1. / REST_HEALS,
            _ => 0.,
        }
    }
    fn warm_here(&self) -> bool { self.about(self.player.x, self.player.y) > gem_matter::bank::AIR }
    fn by_a_fire(&self, r: f32) -> bool { self.fires.iter().any(|f| f.heat > 0.35 && (f.x as f32 + 0.5 - self.player.x).hypotenuse(f.y as f32 + 0.5 - self.player.y) < r) }
    fn icy_here(&self) -> bool { self.pools.at(self.player.x, self.player.y).is_some_and(|(s, _)| s.row().warmth.melts.is_some_and(|m| m.0 <= gem_matter::bank::AIR)) }
    /// Ice underfoot, the water of a cistern, and whatever freezes what it goes by. Not beside a fire.
    fn catch_cold(&mut self) {
        let p = &self.player;
        let near = self.mobs.iter().any(|m| !m.gone && m.mode != Mode::Dead && { let r = chills(crate::ether::figure(m.kind)); r > 0. && (m.x - p.x).hypotenuse(m.y - p.y) < r + COLD_FELT });
        let cistern = || self.wades(p.x, p.y) && self.floor.rooms.get(p.room as usize).is_some_and(|r| r.biome == Biome::Cistern);
        let (rate, most) = if near { COLD_ONES_CHILL } else if self.icy_here() { ICE_CHILLS } else if cistern() { WATER_CHILLS } else { return };
        if self.warm_here() || p.wounds.of(Ail::Chill) >= most * self.bitten() { return; }
        self.ails(Ail::Chill, rate * DT);
    }
    /// It leaves a trail that anybody can read, and on the full setting there is an end to how much of it there is.
    fn bleeds(&mut self) {
        let (x, y, o) = (self.player.x, self.player.y, self.player.wounds);
        let much = o.of(Ail::Bleed);
        if !o.shows(Ail::Bleed) { return; }
        if self.sim.beat.is_multiple_of(DRIP_EVERY) { let s = self.player.limbs.bleeds(); self.pour(s, x, y, DRIP * much); }
        if o.bites != Bites::Full { return; }
        let w = &mut self.player.wounds;
        w.bled = (w.bled + much * DT).smaller(BLEEDS_OUT);
        if w.bled < BLEEDS_OUT || self.player.lives <= 1 || self.sim.unharmed { return; }
        self.player.wounds.bled = 0.;
        self.fate_lost(1, "a wound left open", x, y);
        self.player.lives -= 1;
        self.stats.lives_lost += 1;
        self.emit(Ev::Hurt, x, y, self.player.lives as f32);
        self.say("You have bled for too long. Bind it, or burn it shut.");
        self.eases(Ail::Bleed, CLOSES);
    }

    // ------------------------------------------------------------ doing something about it
    /// What the player could do about a wound here and now, and what the prompt says about it.
    pub(crate) fn treatment(&self) -> Option<(Treatment, Prompt)> {
        let (p, w) = (&self.player, &self.player.wounds);
        let what = match w.binds()? { Ail::Arm => "arm", Ail::Leg => "leg", _ => "wound" };
        let hung = self.floor.things.iter().filter(|t| !t.gone && (t.kind == ThingKind::Banner || t.kind == ThingKind::Bones && !t.on) && !self.floor.courtyard_ward(t.x, t.y)).filter_map(|t| {
            let d = (t.x - p.x).hypotenuse(t.y - p.y);
            let ahead = d < 0.55 || crate::sim::angle_gap((t.y - p.y).arctangent2(t.x - p.x), p.face) < 1.1;
            (d < USE_REACH && ahead).then_some((d, t))
        }).min_by(|a, b| a.0.against(&b.0));
        if let Some((_, t)) = hung {
            let from = if t.kind == ThingKind::Banner { "a strip of the banner" } else { "a dead man's rags" };
            return Some((Treatment::Bind(Some(t.id)), Prompt { text: format!("Bind the {what} with {from}"), x: t.x, y: t.y, ok: true }));
        }
        if self.rags().take(RAGS).count() == RAGS { return Some((Treatment::Bind(None), Prompt { text: format!("Bind the {what} with rags off the floor"), x: p.x, y: p.y, ok: true })); }
        if p.craft.store.of(Stuff::Cloth) >= RAGS as u16 {
            return Some((Treatment::BindStock, Prompt { text: format!("Bind the {what} with {RAGS} cloth from your pouch"), x: p.x, y: p.y, ok: true }));
        }
        if w.shows(Ail::Bleed) && self.blade_sears() && p.weapon.info().balls == 0 { return Some((Treatment::Sear, Prompt { text: "Sear the wound shut with the hot blade".into(), x: p.x, y: p.y, ok: true })); }
        None
    }
    /// Whether coals are for shutting a wound first: after mending, before everything else that is done at them.
    pub(crate) fn sears_here(&self) -> bool { self.forge().is_none() && self.player.wounds.shows(Ail::Bleed) }
    /// Loose cloth at the player's feet, that is not alight.
    fn rags(&self) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = (self.player.x, self.player.y);
        self.grains.iter().enumerate().filter(move |(_, g)| g.stuff == Stuff::Cloth && matches!(g.mind, crate::ether::Mind::Lie | crate::ether::Mind::Creep) && g.heat <= 0.8 && (g.x - x).hypotenuse(g.y - y) < RAGS_REACH).map(|g| g.0)
    }
    pub(crate) fn treat(&mut self, t: Treatment) {
        match t {
            // A banner is torn down for it; the dead have only the one coat.
            Treatment::Bind(Some(i)) => { let t = &mut self.floor.things[i]; if t.kind == ThingKind::Banner { t.gone = true; } else { t.on = true; } }
            // Cloth splinters carry no ether. Whatever ether was in the rags goes into the purse.
            Treatment::Bind(None) => {
                let mut n: Vec<usize> = self.rags().take(RAGS).collect();
                n.sort_unstable();
                let mut worth = 0.;
                for k in n.into_iter().rev() { worth += self.grains[k].worth.larger(0.); self.grain_out(k); }
                self.add_ether(worth);
            }
            Treatment::BindStock => { if !self.stock_used(Stuff::Cloth, RAGS as u16) { return; } }
            Treatment::Sear => {
                self.eases(Ail::Bleed, 1.);
                self.ails(Ail::Burn, SEARING_BURNS);
                self.say("It stops bleeding. It does not stop hurting.");
            }
        }
        if t != Treatment::Sear {
            self.eases(Ail::Bleed, 1.);
            self.eases(Ail::Arm, SPLINTS);
            self.eases(Ail::Leg, SPLINTS);
            self.say("You tie it off with your teeth. It holds.");
        }
        let (x, y) = (self.player.x, self.player.y);
        self.noise(x, y, crate::tuning::noise::WALK, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carried_cloth_binds_a_wound_at_the_usual_price() {
        let mut w = World::lab(7);
        w.mobs.clear();
        w.lab_wound(Ail::Bleed, 0.6);
        w.lab_store(Stuff::Cloth, RAGS as u16 - 1);
        w.step(&Input { use_: true, ..Default::default() });
        assert!(w.player.wounds.shows(Ail::Bleed));
        assert_eq!(w.player.craft.store.of(Stuff::Cloth), RAGS as u16 - 1);
        w.lab_store(Stuff::Cloth, 2);
        w.step(&Input::default());
        assert!(w.prompt.as_ref().is_some_and(|p| p.text.contains("cloth from your pouch")), "{:?}", w.prompt);
        w.step(&Input { use_: true, ..Default::default() });
        assert_eq!(w.player.wounds.of(Ail::Bleed), 0.);
        assert_eq!(w.player.craft.store.of(Stuff::Cloth), 1);
        assert!(w.treatment().is_none());
        w.audit().unwrap();
    }

    #[test]
    fn loose_rags_are_still_used_before_carried_cloth() {
        use crate::ether::{Grain, Mind};
        let mut w = World::lab(7);
        w.mobs.clear();
        w.lab_wound(Ail::Bleed, 0.6);
        w.lab_store(Stuff::Cloth, RAGS as u16);
        w.player.ether = 1.;
        let at = (w.player.x, w.player.y);
        let scrap = Grain::chip((at.0, at.1, 0.1), Mind::Fly, (0., 0., 0.), Stuff::Cloth, [150; 3]);
        for i in 0..RAGS {
            w.free(if i == 0 { scrap.worthy(0.75) } else { scrap });
        }
        for _ in 0..90 { w.step(&Input::default()); }
        assert_eq!(w.treatment().map(|(from, _)| from), Some(Treatment::Bind(None)));
        w.step(&Input { use_: true, ..Default::default() });
        assert_eq!(w.player.wounds.of(Ail::Bleed), 0.);
        assert_eq!(w.player.craft.store.of(Stuff::Cloth), RAGS as u16);
        assert_eq!(w.player.ether, 1.75);
        assert!(w.grains.iter().all(|g| g.stuff != Stuff::Cloth));
        w.audit().unwrap();
    }
}
