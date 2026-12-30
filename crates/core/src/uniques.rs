//! What there is only one of in a run, and what the stuff of it does. Each rule asks the bank what a thing is made of. None asks
//! what it is called, so the next thing made of the same does the same.
use gem_matter::same::{Alike, Same};
use gem_matter::{Figure, Stuff};
use gem_matter::bank::{calls, fumes, hungers, slops};
use crate::arsenal::outfit::{ROOT, ROOT_NAME, ROOT_STUFF};
use crate::craft::Coat;
use crate::damp::lives;
use crate::make::{Grade, Make};
use crate::nav::clear;
use crate::rng::Rng;
use crate::state::*;
use crate::tuning::{DT, uniques::*};
use crate::{Relic, Weapon};

/// What a run may hold one of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unique { Leech, Rod, Coat, Boot, Pick, Lodger, Glass }
crate::pack::pack_all!(Unique);
impl Unique {
    pub const ALL: [Unique; 7] = { use Unique::*; [Leech, Rod, Coat, Boot, Pick, Lodger, Glass] };
    /// One word, for saves, and how often it is drawn beside the others.
    fn row(self) -> (&'static str, u32) {
        match self { Unique::Leech => ("leech", 3), Unique::Rod => ("rod", 3), Unique::Coat => ("coat", 3), Unique::Boot => ("boot", 3), Unique::Pick => ("pick", 3), Unique::Lodger => ("lodger", 2), Unique::Glass => ("glass", 2) }
    }
    /// The number of its make, if it is a weapon.
    fn make(self) -> Option<usize> { match self { Unique::Leech => Some(0), Unique::Rod => Some(1), Unique::Pick => Some(2), Unique::Lodger => Some(3), Unique::Glass => Some(4), Unique::Coat | Unique::Boot => None } }
    fn one_of(dice: &mut Rng, all: &[Unique]) -> Unique {
        let mut n = dice.int(1, all.iter().map(|o| o.row().1 as i32).sum());
        all.iter().copied().find(|o| { n -= o.row().1 as i32; n <= 0 }).unwrap_or(all[0])
    }
}

/// What of all this a run holds: drawn once, as it begins, from dice of its own. The first chest somebody opens from that floor on has
/// it. Once it is given, by a chest or by one of the great ones, there is no other until the next run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gift { pub one: Option<Unique>, pub deep: u32, pub given: bool }
crate::pack::pack!(Gift { one, deep, given });
impl Gift {
    /// `bare`: how many runs before this one gave nothing, as far as anybody knows.
    pub fn drawn(seed: u32, bare: u32) -> Gift {
        let mut dice = Rng::named(seed, "unique");
        if !dice.chance((HOLDS + DRIER * bare as f32).smaller(1.)) { return Gift::default(); }
        Gift { one: Some(Unique::one_of(&mut dice, &Unique::ALL)), deep: dice.int(1, crate::tuning::FLOORS as i32) as u32, given: false }
    }
    /// Nothing is written for a run that has none, so a save from before all this reads the same.
    pub(crate) fn to_text(self) -> String {
        if self == Gift::default() { return String::new(); }
        format!(" gift={}:{}:{}", self.one.map_or("none", |o| o.row().0), self.deep, self.given as u8)
    }
    pub(crate) fn from_text(s: Option<&str>) -> Gift {
        let read = |s: &str| { let [one, deep, given] = s.split(':').collect::<Vec<_>>()[..] else { return None };
            Some(Gift { one: Unique::ALL.into_iter().find(|o| o.row().0 == one), deep: deep.parse().ok()?, given: given == "1" }) };
        s.and_then(read).unwrap_or_default()
    }
}

/// Whether a blade is of something that runs, and so is as long as there is enough of it.
pub(crate) fn fills_itself(m: Make) -> bool { runs(m).is_some() }
/// What a blade is made of, if that runs. It keeps its shape only as long as there is enough of it.
fn runs(m: Make) -> Option<Stuff> { Some(m.material()).filter(|s| s.row().flow.is_some()) }

impl Player {
    /// How full a blade of something that runs is, 0 to 1. None: it is of something that stays as it is.
    pub fn fullness(&self, w: Weapon) -> Option<f32> {
        let of = runs(self.loot.get(w)?)?;
        Some(self.gear.bound.coats[w as usize].filter(|c| c.stuff == of).map_or(0., |c| c.left as f32 / LEECH_HOLDS as f32).smaller(1.))
    }
    /// The make of a weapon as it is in the hand now, which for a blade that fills and dries is not always as the smith left it.
    pub fn shown(&self, w: Weapon) -> Option<Make> { let m = self.loot.get(w)?; Some(self.fullness(w).map_or(m, |k| m.filled(k))) }
    /// Whether the coat has hold of the ground.
    pub fn rooted(&self, still: f32) -> bool {
        still >= ROOTS_AFTER && self.vz == 0. && !self.motion.swim && !self.climbing()
            && self.gear.plates.as_ref().is_some_and(|(f, b)| living(*f, b))
    }
}
/// One drop less.
fn dries(coat: &mut Option<Coat>, of: Stuff) { if let Some(c) = coat.filter(|c| c.stuff == of) { *coat = (c.left > 1).then_some(Coat { left: c.left - 1, ..c }); } }
/// Whether a coat is of something that still grows.
fn living(f: Figure, b: &crate::ether::Body) -> bool { crate::gear::coat_material(crate::gear::lining(f, b), 0).is_some_and(lives) }
/// A coat that is alive does not fall to dust where it lies, nor does a weapon there is no other of.
pub(crate) fn lasts(l: &crate::lost::Lost) -> bool { l.suit.is_some() && l.limp.is_none() && living(l.figure, &l.body) || l.wear.as_ref().and_then(|w| w.made).is_some_and(|m| !matches!(m.grade(), Grade::Tier(_))) }

impl World {
    // ------------------------------------------------------------ a blade of what runs in others
    /// How many drops there are of what the blade of `w` is made of, and as many as that from now on. What it was dipped in stays on it.
    fn blade_holds(&self, w: Weapon, of: Stuff) -> u8 { self.player.gear.bound.coats[w as usize].filter(|c| c.stuff == of).map_or(0, |c| c.left) }
    fn fills_to(&mut self, w: Weapon, of: Stuff, left: u8) {
        let c = &mut self.player.gear.bound.coats[w as usize];
        if c.is_none_or(|c| c.stuff == of) { *c = (left > 0).then_some(Coat { stuff: of, left: left.smaller(LEECH_HOLDS) }); }
    }
    /// The blade in hand has gone into somebody, and is of something that has to do with that. Says whether that was all of it, and
    /// nothing it was dipped in went in as well.
    pub(crate) fn blade_lands(&mut self, m: &mut Mob) -> bool {
        let w = self.player.weapon;
        let Some(of) = self.player.loot.get(w).and_then(runs) else { return false };
        let had = self.blade_holds(w, of);
        let cut = m.hurt_until > self.time;
        if hungers(of) { if cut { self.fills_to(w, of, had + VOID_EATS); self.player.starved = 0.; } }
        else if of.row().warmth.melts.is_some() { if cut && had > 0 { self.chill_body(m); self.fills_to(w, of, had - ICE_CUTS); } }
        else if !slops(of) { return self.blade_drinks(m); }
        self.player.gear.bound.coats[w as usize].is_none_or(|c| c.stuff == of)
    }
    /// If what runs out of them is what it is made of, it takes it up. Says whether it did.
    fn blade_drinks(&mut self, m: &Mob) -> bool {
        let w = self.player.weapon;
        let Some(of) = self.player.loot.get(w).and_then(runs) else { return false };
        // What stopped at a shield drew nothing.
        if m.sap() != Some(of) || m.hurt_until <= self.time { return false; }
        let had = self.player.gear.bound.coats[w as usize].filter(|c| c.stuff == of).map_or(0, |c| c.left);
        self.player.gear.bound.coats[w as usize] = Some(Coat { stuff: of, left: (had + LEECH_DRINKS).smaller(LEECH_HOLDS) });
        true
    }
    /// It dries as fast as a pool of it does, in the hand and in the pack.
    fn blades_dry(&mut self) {
        for &w in Weapon::ALL {
            let Some(of) = self.player.loot.get(w).and_then(runs) else { continue };
            let (x, y) = (self.player.x, self.player.y);
            let lit = w == self.player.weapon && self.player.blade_heat(self.time) > 0.;
            match self.blade_drips(of, x, y, lit) { 0 => {} 1 => { let n = self.blade_holds(w, of) + 1; self.fills_to(w, of, n); } _ => dries(&mut self.player.gear.bound.coats[w as usize], of) }
        }
    }
    /// Whether what runs loses a drop there with this step, or gains one: less than nothing, nothing or 1. `lit`: there is fire on it.
    fn blade_drips(&self, of: Stuff, x: f32, y: f32, lit: bool) -> i8 {
        if let Some((at, _)) = of.row().warmth.melts {
            let warm = self.about(x, y);
            if !lit && (warm < at || self.wades(x, y)) { return self.beats(ICE_GROWS) as i8; }
            return -(self.beats(ICE_THAWS[if lit { 2 } else { (warm > ICE_WARM) as usize }]) as i8);
        }
        let lasts = of.row().flow.map_or(0., |f| f.lasts);
        -((lasts > 0. && lasts < f32::INFINITY && self.beats(lasts / LEECH_HOLDS as f32)) as i8)
    }
    /// What is in either hand and lives on what it touches touches the hand. It is as hungry when it is taken out as when it was put away.
    fn blade_acts(&mut self) {
        if self.phase != Phase::Play || self.depth == 0 && !self.sim.lab || !self.player.stands() { return; }
        for hand in crate::wield::Hand::ALL {
            let Some(w) = self.player.visible_weapon_in(hand) else { continue };
            let Some(of) = self.player.loot.get(w).and_then(runs) else { continue };
            if hungers(of) && self.blade_holds(w, of) == 0 { self.blade_starves(w, of); }
            if fumes(of).is_some() && w == self.player.weapon && self.player.blade_heat(self.time) > 0. { self.poison_me(SLOP_FUMES * DT, "the fumes of your own sword"); }
        }
    }
    fn blade_starves(&mut self, w: Weapon, of: Stuff) {
        if self.player.starved <= 0. { self.say("It has had nothing for a while. It has noticed your hand."); }
        self.player.starved = (self.player.starved + DT).smaller(VOID_WAITS);
        // A life, never the last one, and not on top of another.
        if self.player.starved < VOID_WAITS || self.player.lives <= 1 || self.time < self.player.safe_until { return; }
        self.player.starved = 0.;
        let (x, y) = (self.player.x, self.player.y);
        self.fills_to(w, of, VOID_BITES);
        self.lose(1, "something you were holding, which was hungry", of, x, y);
        self.say("It has eaten. Not much is missing.");
    }
    /// A blow begins. What slops in the blade has gone somewhere else.
    pub(crate) fn blade_slops(&mut self) {
        let w = self.player.weapon;
        let Some(of) = self.player.loot.get(w).and_then(runs).filter(|s| slops(*s)) else { return };
        let k = Rng::named(self.seed, &format!("slops/{}/{}", self.seated(), (self.time / DT).round() as u64)).unit();
        self.fills_to(w, of, 1 + (k * LEECH_HOLDS as f32) as u8);
    }
    /// For the lab: one of them in the right hand, so full from 0 to 1.
    pub fn lab_unique(&mut self, one: Unique, full: f32) {
        let m = Make::rare(7, one.make().expect("a weapon"));
        let w = m.weapon();
        if !self.player.weapons.contains(&w) { self.player.weapons.push(w); }
        self.player.loot.put(w, m);
        let said = self.equip_in(crate::wield::Hand::Right, w);
        assert!(said.is_empty(), "{said}");
        if let Some(of) = runs(m) { self.player.gear.bound.coats[w as usize] = None; self.fills_to(w, of, (full * LEECH_HOLDS as f32) as u8); }
    }
    /// Whatever the blade of `w` is made of has run out of it.
    pub(crate) fn empties_blade(&mut self, w: Weapon) {
        if let Some(of) = self.player.loot.get(w).and_then(runs) { self.fills_to(w, of, 0); }
    }
    /// And so does one that lies on the floor.
    pub(crate) fn lying_blades_dry(&mut self) {
        for k in 0..self.lost.len() {
            let Some(of) = self.lost[k].wear.as_ref().and_then(|w| w.made).and_then(runs) else { continue };
            let at = self.lost[k].at;
            let by = self.blade_drips(of, at.0, at.1, false);
            let Some(w) = &mut self.lost[k].wear else { continue };
            if by < 0 { dries(&mut w.coat, of); }
            else if by > 0 && w.coat.is_none_or(|c| c.stuff == of) { w.coat = Some(Coat { stuff: of, left: (w.coat.map_or(0, |c| c.left) + 1).smaller(LEECH_HOLDS) }); }
        }
    }
    /// Whether another of so many seconds is over with this step.
    fn beats(&self, secs: f32) -> bool { (self.time / secs).floor() > ((self.time - DT) / secs).floor() }

    // ------------------------------------------------------------ a point that calls a charge
    /// The nearest point in the room that a charge would go to before anything else, and whose hand it is in.
    fn calling(&self, x: f32, y: f32) -> Option<(f32, f32, Option<usize>)> {
        let room = self.floor.room_of(x, y);
        let held = self.everybody().filter(|(_, p)| p.stands() && p.loot.get(p.weapon).is_some_and(|m| calls(m.material())) && p.weapon_in(p.weapon_hand()) == Some(p.weapon)).map(|(k, p)| {
            let far = (crate::nav::ray(&self.floor, p.x, p.y, p.face, ROD_AHEAD) - 0.1).larger(0.);
            (p.x + p.face.cosine() * far, p.y + p.face.sine() * far, Some(k))
        });
        let lying = self.lost.iter().filter(|l| l.wear.as_ref().is_some_and(|w| w.made.is_some_and(|m| calls(m.material())))).map(|l| (l.at.0, l.at.1, None));
        let far = |p: &(f32, f32, Option<usize>)| (p.0 - x).hypotenuse(p.1 - y);
        held.chain(lying).filter(|p| self.floor.room_of(p.0, p.1) == room && far(p) < ROD_CALLS).min_by(|a, b| far(a).against(&far(b)))
    }
    /// A charge comes down in the room. If something calls it, it goes there, through whoever is at the point and whoever holds it.
    /// Says where it runs on from, and that is where it came down if nothing did.
    pub(crate) fn called_away(&mut self, x: f32, y: f32) -> (f32, f32) {
        let Some((px, py, whose)) = self.calling(x, y) else { return (x, y) };
        self.emit(Ev::Arc, px, py, 1.);
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.fightable() && (m.x - px).hypotenuse(m.y - py) < ROD_STRIKES + m.girth()) {
            if !clear(&self.floor, px, py, m.x, m.y, false) || self.prism_feeds(m, 0.) { continue; }
            self.wound(m, crate::tuning::wet::ARC_IRON, (m.y - py).arctangent2(m.x - px), 0.1, crate::ether::Cut::None);
            self.being_shorts(m);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        if let Some(k) = whose { self.each_of(1 << k, |w| w.sear("a charge, down the rod in your hand", px, py)); }
        (px, py)
    }

    // ------------------------------------------------------------ a coat that is alive
    /// Somebody would be off again. A coat that has taken root lets go only after a pull. Says whether it holds them yet.
    pub(crate) fn roots_hold(&mut self, input: &Input) -> bool {
        if !self.player.rooted(self.sim.still) { return false; }
        if input.mx.hypotenuse(input.my) > 0.1 || input.jump {
            // Every step adds one of stillness.
            self.sim.still = self.sim.still.smaller(ROOTS_AFTER + ROOT_PULLS) - 2. * DT;
            if self.sim.still < ROOTS_AFTER { self.sim.still = 0.; return false; }
        }
        true
    }
    /// It drinks where its wearer stands in the wet, and closes its own gaps.
    fn coat_mends(&mut self) {
        let Some((f, b)) = &self.player.gear.plates else { return };
        if !living(*f, b) { return; }
        let whole = b.worn >= b.clad;
        if self.sim.still >= ROOTS_AFTER && self.sim.still - DT < ROOTS_AFTER { self.say("The coat has taken root. Pull to be off."); }
        if whole || !self.beats(ROOT_BEAT) { return; }
        let (x, y) = (self.player.x, self.player.y);
        let wet = self.wades(x, y) || self.streams.spate.showers(self.floor.idx(x, y)) || self.sky.on && self.rains_on(x, y) > 0.
            || self.pools.drain(x as i32, y as i32, ROOT_DRINKS, |s| s == Stuff::Water) > 0.;
        if !wet { return; }
        let cut = self.player.arms.lining;
        let (f, b) = self.player.gear.plates.as_mut().expect("just asked");
        let p = gem_matter::plan(*f);
        let gaps: Vec<usize> = (0..p.slots.len()).filter(|&i| p.slots[i].worn && !b.skin[i].held).take(ROOT_GROWS).collect();
        for i in gaps { if let Some(s) = crate::gear::coat_material(cut, i) { b.put(p, i, crate::gear::coat_grain(&p.slots[i], b.skin[i], s)); } }
    }

    pub(crate) fn uniques_step(&mut self) { self.blades_dry(); self.blade_acts(); self.coat_mends(); }

    // ------------------------------------------------------------ where they are
    /// The first chest somebody opens from the floor on that the run says holds it besides, if the run has one. Says its name.
    pub(crate) fn unique_out_of(&mut self, chest: usize) -> Option<String> {
        let gift = self.odds.gift;
        if gift.given || self.depth < gift.deep || self.depth == 0 || self.sim.lab { return None; }
        let mut dice = Rng::named(self.seed, &format!("unique/{chest}"));
        let mut one = gift.one?;
        if one == Unique::Boot && self.has(Relic::Glove) { one = Unique::Leech; }
        self.unique_given();
        Some(self.gives_unique(one, dice.next()))
    }
    /// Now and then one of the great ones has a weapon like that on them, if nobody has found one yet. Says its name.
    pub(crate) fn unique_off(&mut self, mark: u32, x: f32, y: f32) -> Option<String> {
        let mut dice = Rng::named(mark, "unique");
        if self.odds.gift.given || !dice.chance(GREAT) { return None; }
        let arms: Vec<Unique> = Unique::ALL.into_iter().filter(|o| o.make().is_some()).collect();
        let m = Make::rare(dice.next(), Unique::one_of(&mut dice, &arms).make()?);
        self.unique_given();
        self.lays_unique(m, x, y);
        Some(m.name(m.weapon()))
    }
    fn unique_given(&mut self) {
        self.odds.gift.given = true;
        if let Some(k) = &mut self.odds.known { k.bare = 0; }
    }
    /// How much of it there is when it is found. Blood has long dried.
    fn found_full(m: Make) -> Option<Coat> { runs(m).filter(|s| hungers(*s) || slops(*s) || s.row().warmth.melts.is_some()).map(|stuff| Coat { stuff, left: LEECH_HOLDS }) }
    fn lays_unique(&mut self, m: Make, x: f32, y: f32) {
        let n = self.lost.len();
        self.drop_make(m, x, y);
        if let Some(w) = self.lost.get_mut(n).and_then(|l| l.wear.as_mut()) { w.coat = World::found_full(m); }
        self.emit(Ev::RelicGet, x, y, 0.);
    }
    pub(crate) fn gives_unique(&mut self, one: Unique, seed: u32) -> String {
        let (x, y) = (self.player.x, self.player.y);
        match one {
            Unique::Leech | Unique::Rod | Unique::Pick | Unique::Lodger | Unique::Glass => {
                let m = Make::rare(seed, one.make().expect("a weapon"));
                let w = m.weapon();
                let name = m.name(w);
                let the = if name.starts_with("The ") { "" } else { "the " };
                // One of the kind may be in use already. Then it lies there, and nothing runs out of it in a pocket.
                if self.player.weapons.contains(&w) || self.receive_arm(w, m).is_err() { self.lays_unique(m, x, y); return format!("{the}{name} on the floor"); }
                self.player.gear.bound.coats[w as usize] = World::found_full(m);
                self.emit(Ev::RelicGet, x, y, 0.);
                format!("{the}{name}")
            }
            Unique::Coat => {
                let mut b = crate::gear::suit(Figure::Ironhand);
                crate::gear::clothe(&mut b, ROOT_STUFF);
                if self.player.gear.plates.is_none() {
                    self.player.gear.plates = Some((Figure::Ironhand, b));
                    self.player.arms.lining = ROOT;
                    return format!("the {ROOT_NAME}, which closes round you");
                }
                let a = self.player.face;
                let at = self.within(x + a.cosine() * 0.6, y + a.sine() * 0.6);
                self.lay_suit(Figure::Ironhand, b, at, a, 9.);
                format!("the {ROOT_NAME} on the floor")
            }
            Unique::Boot => {
                self.player.relics.push(Relic::Glove);
                self.emit(Ev::RelicGet, x, y, Relic::Glove as usize as f32);
                format!("the {}", Relic::Glove.info().name)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Delver, Input, map::{MobKind, ThingKind}};
    const UP: f32 = -std::f32::consts::FRAC_PI_2;

    fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.lab_stand(9.5, 8.5); w.player.face = UP; w }
    fn step(w: &mut World, i: Input) { (w.player.lives, w.player.max_lives) = (9, 9); w.step(&Input { aim: Some(UP), ..i }); w.audit().unwrap(); }
    fn wait(w: &mut World, secs: f32) { for _ in 0..(secs / DT) as usize { step(w, Input::default()); } }
    fn wields(w: &mut World, which: usize) -> Weapon {
        let m = Make::rare(7, which);
        if !w.player.weapons.contains(&m.weapon()) { w.receive_arm(m.weapon(), m).unwrap(); }
        w.player.loot.put(m.weapon(), m);
        assert_eq!(w.equip_in(crate::wield::Hand::Right, m.weapon()), "");
        m.weapon()
    }
    /// The hand has got over the last thing it did.
    fn ready(w: &mut World) { while w.time <= w.player.ready_at || w.player.act != crate::state::Act::Idle { step(w, Input::default()); } }
    /// One blow at whoever stands there, who neither moves nor dies of it.
    fn cuts(w: &mut World, kind: MobKind) {
        w.mobs.clear();
        let m = w.spawn(kind, 9.5, 7.5);
        (m.hp, m.max_hp) = (90, 90);
        ready(w);
        for k in 0..70 {
            for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; }
            step(w, Input { attack: k == 0, ..Default::default() });
        }
    }
    /// Either save, read again.
    fn saves(w: &mut World) -> [World; 2] {
        w.write_checkpoint();
        w.finish_ahead();
        [w.checkpoint_now(), w.save_exact()].map(|s| World::resume(&s).unwrap())
    }

    #[test]
    fn a_blade_of_blood_grows_with_what_bleeds_and_dries_again() {
        let mut w = lab();
        let k = wields(&mut w, 0);
        let reach = |w: &World| w.player.working_arm().reach;
        let harm = |w: &World| w.player.working_arm().damage;
        let (dry, weak) = (reach(&w), harm(&w));
        cuts(&mut w, MobKind::Bonehand);
        assert_eq!(w.player.fullness(k), Some(0.), "there is no blood in bones");
        // Nor does blood eat iron, or take the edge off.
        w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Blood, left: LEECH_HOLDS });
        w.player.gear.dull[k as usize] = 0.;
        cuts(&mut w, MobKind::Bonehand);
        assert!(w.player.gear.bound.coats[k as usize].unwrap().left >= LEECH_HOLDS - 1 && w.player.gear.dull[k as usize] < crate::tuning::craft::BILE_DULLS);
        w.player.gear.bound.coats[k as usize] = None;
        for _ in 0..8 { cuts(&mut w, MobKind::Stoat); }
        w.mobs.clear();
        assert!(w.player.fullness(k).unwrap() > 0.7, "{:?}", w.player.fullness(k));
        assert!(reach(&w) > dry * 1.5 && harm(&w) >= weak + 2, "{} and {} after {dry} and {weak}", reach(&w), harm(&w));
        let full = w.player.fullness(k);
        // It is the same blade put away and taken up again.
        let (wear, fitting) = w.pack_arm(k).unwrap();
        assert!(w.unpack_arm(k, wear, fitting));
        assert_eq!(w.player.fullness(k), full);
        w.player.draw_weapon(k);
        let lasts = Stuff::Blood.row().flow.unwrap().lasts;
        wait(&mut w, lasts * 0.3);
        assert!(w.player.fullness(k) < full && reach(&w) > dry);
        wait(&mut w, lasts * 0.8);
        assert_eq!((w.player.fullness(k), reach(&w), harm(&w)), (Some(0.), dry, weak));
        // On the floor it dries as well.
        w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Blood, left: LEECH_HOLDS });
        w.drop_make(Make::rare(9, 0), 6.5, 6.5);
        let l = w.lost.last_mut().unwrap();
        l.wear.as_mut().unwrap().coat = Some(Coat { stuff: Stuff::Blood, left: LEECH_HOLDS });
        let id = l.id;
        wait(&mut w, lasts * 0.5);
        let left = w.lost.iter().find(|l| l.id == id).and_then(|l| l.wear.as_ref()).unwrap().coat.unwrap().left;
        assert!((LEECH_HOLDS / 2 - 1..=LEECH_HOLDS / 2 + 1).contains(&left), "{left}");
    }
    #[test]
    fn water_washes_a_blade_of_blood_away() {
        let mut w = lab();
        let k = wields(&mut w, 0);
        w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Blood, left: LEECH_HOLDS });
        for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 7.6); }
        w.rinse(9.5, 7.6);
        assert_eq!(w.player.fullness(k), Some(0.));
        w.audit().unwrap();
    }

    #[test]
    fn any_charge_in_the_room_goes_to_the_point_of_the_rod() {
        let shot = |held: bool, rod: bool| {
            let mut w = lab();
            // It comes down on dry stone three tiles from anybody.
            w.lab_guard(9.5, 6.9, false);
            for m in &mut w.mobs { (m.hp, m.max_hp) = (40, 40); m.set(Mode::Stagger); m.timer = 9.; }
            if rod && held { wields(&mut w, 1); }
            if rod && !held { w.drop_make(Make::rare(7, 1), 9.5, 6.9); }
            // Whoever has only just come in cannot be hurt yet.
            w.player.safe_until = 0.;
            let lives = w.player.lives;
            w.arc(12.5, 8.5);
            w.audit().unwrap();
            (w.mobs[0].hp < 40, w.player.lives < lives)
        };
        assert_eq!(shot(true, false), (false, false));
        assert_eq!(shot(true, true), (true, true), "in the hand it goes through the hand");
        assert_eq!(shot(false, true), (true, false), "on the floor it is only the floor");
    }
    #[test]
    fn a_charge_leaves_the_pool_it_came_down_in_for_the_rod() {
        for rod in [false, true] {
            let mut w = lab();
            w.lab_pour(Stuff::Water, 12.5, 8.5);
            w.lab_guard(12.5, 8.5, false);
            for m in &mut w.mobs { (m.hp, m.max_hp) = (40, 40); }
            if rod { w.drop_make(Make::rare(7, 1), 9.5, 5.5); }
            w.arc(12.5, 8.5);
            assert_eq!(w.mobs[0].hp < 40, !rod);
        }
    }

    /// The coat on, with a third of it gone.
    fn torn() -> World {
        let mut w = lab();
        w.gives_unique(Unique::Coat, 1);
        let (f, b) = w.player.gear.plates.as_mut().unwrap();
        let p = gem_matter::plan(*f);
        for i in (0..p.slots.len()).filter(|&i| p.slots[i].worn).step_by(3) { b.drop(&p.slots[i], i); }
        w
    }
    fn worn(w: &World) -> u32 { w.player.gear.plates.as_ref().unwrap().1.worn }
    #[test]
    fn a_coat_of_roots_mends_in_water_and_nowhere_else() {
        let mut w = torn();
        let had = worn(&w);
        wait(&mut w, 2.);
        assert_eq!(worn(&w), had);
        let i = w.floor.idx(9.5, 8.5);
        w.floor.tiles[i] = crate::map::Tile::Water;
        wait(&mut w, 2.);
        assert!(worn(&w) >= had + 7 * ROOT_GROWS as u32);
        wait(&mut w, 45.);
        let (f, b) = w.player.gear.plates.as_ref().unwrap();
        assert_eq!((b.worn, crate::gear::lining(*f, b)), (b.clad, ROOT));
        // Any other coat has to be patched by hand.
        let mut w = torn();
        w.player.arms.lining = crate::arsenal::outfit::WATCH;
        w.player.clothe();
        w.floor.tiles[i] = crate::map::Tile::Water;
        let had = worn(&w);
        wait(&mut w, 2.);
        assert_eq!(worn(&w), had);
    }
    #[test]
    fn a_coat_of_roots_holds_whoever_stands_still_until_they_pull() {
        let go = |w: &mut World, steps: usize| { let y = w.player.y; for _ in 0..steps { step(w, Input { my: -1., ..Default::default() }); } y - w.player.y };
        let mut w = lab();
        w.gives_unique(Unique::Coat, 1);
        wait(&mut w, ROOTS_AFTER * 0.8);
        assert!(go(&mut w, 20) > 0.5, "it has not had the time");
        wait(&mut w, ROOTS_AFTER + 1.5);
        let pull = (ROOT_PULLS / DT) as usize;
        assert!(go(&mut w, pull - 3) < 0.01);
        assert!(go(&mut w, 25) > 0.5, "one pull is enough");
        assert!(go(&mut w, 25) > 0.5);
    }

    #[test]
    fn each_of_them_is_the_same_after_either_save() {
        for one in Unique::ALL {
            let mut w = World::new(3, Delver::ALL[0]);
            w.gives_unique(one, 11);
            if one == Unique::Leech {
                w.player.loot.put(Weapon::Sword, Make::rare(11, 0));
                w.player.loot.unpack_find(Weapon::Sword, Make::rare(11, 0).seed());
                w.player.gear.bound.coats[Weapon::Sword as usize] = Some(Coat { stuff: Stuff::Blood, left: 20 });
            }
            for back in saves(&mut w) {
                let (a, b) = (&w.player, &back.player);
                assert_eq!((&a.relics, &a.loot, &a.weapons, a.arms.lining), (&b.relics, &b.loot, &b.weapons, b.arms.lining), "{one:?}");
                assert_eq!(a.gear.plates.as_ref().map(|p| &p.1.skin), b.gear.plates.as_ref().map(|p| &p.1.skin), "{one:?}");
                assert_eq!(a.gear.bound.coats, b.gear.bound.coats, "{one:?}");
            }
            w.finish_ahead();
        }
    }
    /// A run that holds this one, from the first floor on.
    fn holding(seed: u32, one: Unique) -> World {
        let mut w = World::new(seed, Delver::ALL[0]);
        w.phase = Phase::Play;
        w.mobs.clear();
        w.odds.gift = Gift { one: Some(one), deep: 1, given: false };
        w
    }
    fn chest(w: &World) -> Option<usize> { w.floor.things.iter().position(|t| t.kind == ThingKind::Chest && !t.on && !crate::locker::is_locker(t)) }

    #[test]
    fn few_runs_hold_one_and_a_long_wait_ends() {
        const RUNS: u32 = 4000;
        assert!(gem_asked::seeds(RUNS).all(|s| Gift::drawn(s * 7919 + 3, 15).one.is_some()), "after fifteen it is certain");
        // How long somebody waits who opens every chest, and which it is then.
        let (mut waits, mut seen) = (vec![], [0; Unique::ALL.len()]);
        let mut bare = 0;
        for s in gem_asked::seeds(RUNS) {
            let g = Gift::drawn(s * 104729 + 11, bare);
            let Some(one) = g.one else { bare += 1; continue };
            assert!((1..=crate::tuning::FLOORS).contains(&g.deep) && !g.given && Gift::from_text(g.to_text().strip_prefix(" gift=")) == g);
            seen[one as usize] += 1;
            waits.push(bare + 1);
            bare = 0;
        }
        if !gem_asked::all("how often each comes in 4000 runs") { return; }
        let holds = |bare: u32| (0..RUNS).filter(|s| Gift::drawn(s * 7919 + 3, bare).one.is_some()).count() as f32 / RUNS as f32;
        let (first, fifth) = (holds(0), holds(5));
        assert!((first - HOLDS).abs() < 0.02 && (fifth - HOLDS - 5. * DRIER).abs() < 0.03, "{first} at first and {fifth} after five");
        let mean = waits.iter().sum::<u32>() as f32 / waits.len() as f32;
        println!("one in {mean} runs, {seen:?}");
        assert!((3. ..6.).contains(&mean) && seen.iter().all(|n| *n > 40), "one in {mean}, {seen:?}");
        assert!(seen[Unique::Lodger as usize] < seen[Unique::Rod as usize], "{seen:?}");
    }
    #[test]
    fn whoever_opens_the_chest_has_what_it_says_and_the_next_has_nothing() {
        for (seed, one) in Unique::ALL.into_iter().enumerate() {
            let mut w = holding(seed as u32, one);
            w.odds.known = Some(crate::odd::Known { bare: 4, ..Default::default() });
            let i = chest(&w).unwrap();
            let (x, y) = w.free_near(w.floor.things[i].x, w.floor.things[i].y);
            w.lab_stand(x, y);
            w.use_target(crate::sim::Target::Thing(i));
            assert!(w.floor.things[i].on, "{one:?}");
            let p = &w.player;
            let name = one.make().map(|k| { let m = Make::rare(0, k); m.name(m.weapon()) });
            let is = |m: Option<Make>| m.is_some_and(|m| Some(m.name(m.weapon())) == name);
            let has = match one {
                Unique::Boot => p.relics.contains(&Relic::Glove),
                Unique::Coat => p.arms.lining == ROOT || w.lost.iter().any(lasts),
                _ => Weapon::ALL.iter().any(|&k| is(p.loot.get(k))) || w.lost.iter().any(|l| is(l.wear.as_ref().and_then(|w| w.made))),
            };
            assert!(has, "{one:?}: {}", w.notice);
            assert!(w.odds.gift.given && w.odds.known.as_ref().unwrap().bare == 0);
            assert_eq!(w.unique_out_of(i), None);
            w.audit().unwrap();
        }
    }
    #[test]
    fn nothing_lies_above_the_floor_the_run_says_and_a_save_remembers() {
        let mut w = holding(3, Unique::Rod);
        w.odds.gift.deep = 2;
        assert_eq!(w.unique_out_of(0), None);
        for r in saves(&mut w) { assert_eq!(r.odds.gift, w.odds.gift); }
        w.odds.gift.deep = 1;
        assert!(w.unique_out_of(0).is_some());
        for r in saves(&mut w) { assert!(r.odds.gift.given); }
    }
    #[test]
    fn one_of_the_great_ones_has_one_now_and_then_and_never_the_second() {
        let mut had = 0;
        let mut w = holding(5, Unique::Rod);
        for mark in gem_asked::seeds(600) {
            w.odds.gift = Gift::default();
            w.lost.clear();
            let Some(name) = w.unique_off(mark, 9.5, 8.5) else { continue };
            had += 1;
            let m = w.lost.last().and_then(|l| l.wear.as_ref()).and_then(|k| k.made).unwrap();
            assert!(m.name(m.weapon()) == name && !matches!(m.grade(), Grade::Tier(_)));
            assert!((0..60).all(|k| w.unique_off(k, 9.5, 8.5).is_none()) && w.unique_out_of(0).is_none());
        }
        if gem_asked::all("a share of 600 great ones") { assert!((35..90).contains(&had), "{had} of 600"); }
    }
    #[test]
    fn the_same_dungeon_does_not_pay_twice() {
        let mut w = World::above(7, Delver::ALL[0]);
        w.phase = Phase::Play;
        w.set_stays(true);
        w.odds.gift = Gift { one: Some(Unique::Rod), deep: 1, given: false };
        let mut opened = 0;
        for _ in 0..3 {
            w.lab_under();
            w.phase = Phase::Play;
            assert_eq!(w.depth, 1);
            if let Some(i) = chest(&w) {
                if w.unique_out_of(i).is_some() { opened += 1; }
                w.floor.things[i].on = true;
            }
            w.lab_up();
            w.phase = Phase::Play;
        }
        assert_eq!(opened, 1);
        w.finish_ahead();
    }
    #[test]
    fn a_pick_of_ice_melts_by_a_fire_and_grows_in_the_water() {
        let mut w = lab();
        let k = wields(&mut w, 2);
        let of = Stuff::Ice;
        w.fills_to(k, of, LEECH_HOLDS);
        let long = w.player.working_arm().reach;
        wait(&mut w, 10.);
        let room = w.blade_holds(k, of);
        assert!((LEECH_HOLDS - 2..LEECH_HOLDS).contains(&room), "{room} after ten seconds in a room");
        cuts(&mut w, MobKind::Bonehand);
        let rime = |m: &Mob| (0..m.body.skin.len()).any(|i| m.body.stain(i).rime > 0);
        println!("{room} drops, then {}; {} hp", w.blade_holds(k, of), w.mobs[0].hp);
        assert!(w.mobs[0].hp < 90 && rime(&w.mobs[0]) && w.blade_holds(k, of) < room);
        w.mobs.clear();
        w.player.blade_lit_until = w.time + 9.;
        wait(&mut w, 7.);
        assert_eq!(w.blade_holds(k, of), 0, "there was fire on it");
        assert!(w.player.working_arm().reach < long);
        w.player.blade_lit_until = 0.;
        let i = w.player_place();
        w.floor.tiles[i] = crate::map::Tile::Water;
        assert!(w.wades(w.player.x, w.player.y));
        wait(&mut w, 6.);
        assert!(w.blade_holds(k, of) >= 4, "{}", w.blade_holds(k, of));
    }
    #[test]
    fn a_blade_of_void_eats_what_it_cuts_and_then_whoever_holds_it() {
        let mut w = lab();
        let k = wields(&mut w, 3);
        let of = Stuff::Void;
        let (weak, quick) = (w.player.working_arm().damage, w.player.working_arm().windup);
        // It does not ask what they are made of.
        for _ in 0..3 { cuts(&mut w, MobKind::Bonehand); }
        w.mobs.clear();
        assert!(w.blade_holds(k, of) > VOID_EATS && w.player.working_arm().damage > weak && w.player.working_arm().windup > quick);
        w.fills_to(k, of, 0);
        w.player.safe_until = 0.;
        let stands = |w: &mut World, secs: f32| { let had = w.player.lives; for _ in 0..(secs / DT) as usize { w.step(&Input { aim: Some(UP), ..Default::default() }); } had - w.player.lives };
        (w.player.lives, w.player.max_lives) = (4, 4);
        assert_eq!(stands(&mut w, VOID_WAITS - 1.), 0);
        assert!(w.player.starved > 1., "and it has said so");
        assert_eq!(stands(&mut w, 2.), 1);
        assert!(w.blade_holds(k, of) > 0, "that fed it");
        // Whoever has one life left keeps it, and in a strap it touches nobody.
        w.fills_to(k, of, 0);
        w.player.lives = 1;
        assert_eq!(stands(&mut w, VOID_WAITS * 2.), 0);
        w.player.lives = 4;
        w.player.draw_weapon(Weapon::Sword);
        w.fills_to(k, of, 0);
        assert_eq!(stands(&mut w, VOID_WAITS * 2.), 0);
        w.audit().unwrap();
    }
    #[test]
    fn each_can_be_laid_down_and_taken_up_and_does_not_fall_to_dust() {
        for one in Unique::ALL.into_iter().filter(|o| o.make().is_some()) {
            let mut w = lab();
            let m = Make::rare(11, one.make().unwrap());
            let k = m.weapon();
            // Two long ones do not go on one back.
            if k.sling().is_none() { w.pack_arm(k); }
            w.lays_unique(m, 9.5, 7.9);
            for _ in 0..(70. / DT) as usize { w.step(&Input::default()); }
            let id = w.lost.iter().find(|l| l.wear.as_ref().and_then(|w| w.made) == Some(m)).unwrap_or_else(|| panic!("{one:?} is gone")).id;
            w.take_up(id);
            // Whoever has one like it already has it among their finds.
            assert!(w.player.loot.get(k) == Some(m) || w.player.loot.offer == Some((k, m)), "{one:?}: {}", w.notice);
            assert!(!w.lost.iter().any(|l| l.id == id));
            w.player.loot.offer = None;
            wields(&mut w, one.make().unwrap());
            let m = w.player.loot.get(k).unwrap();
            assert!(w.lay_arm(k), "{one:?} cannot be laid down");
            wait(&mut w, 1.);
            assert!(w.lost.iter().any(|l| l.wear.as_ref().and_then(|w| w.made) == Some(m)));
        }
    }
    #[test]
    fn what_was_given_stays_given_on_a_floor_that_woke_before() {
        let mut w = holding(3, Unique::Rod);
        w.odds.known = Some(crate::odd::Known { bare: 4, ..Default::default() });
        let woke = w.odds.clone();
        w.sim.links.firsts.push((w.floor.place, woke));
        assert!(w.unique_out_of(0).is_some() && w.first_here());
        assert!(w.odds.gift.given && w.odds.known.as_ref().unwrap().bare == 0);
        assert_eq!(w.unique_out_of(0), None);
    }
    #[test]
    fn oil_does_not_stay_on_a_blade_that_runs() {
        let mut w = lab();
        w.lab_pour(Stuff::Oil, 9.5, 7.5);
        for (which, of) in [(2, Stuff::Ice), (3, Stuff::Void), (4, Stuff::Quicksilver)] {
            let k = wields(&mut w, which);
            w.fills_to(k, of, 20);
            w.dip(9.5, 7.5);
            assert_eq!(w.blade_holds(k, of), 20, "{of:?}");
        }
        // On iron it does.
        w.player.loot.take(Weapon::Sword);
        assert_eq!(w.equip_in(crate::wield::Hand::Right, Weapon::Sword), "");
        w.dip(9.5, 7.5);
        assert!(w.blade_holds(Weapon::Sword, Stuff::Oil) > 0);
    }
    #[test]
    fn what_was_on_the_old_blade_does_not_keep_the_new_one_empty() {
        let mut w = lab();
        let k = wields(&mut w, 3);
        let one = w.player.loot.take(k).unwrap();
        w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Oil, left: 3 });
        w.player.loot.offer = Some((k, one));
        step(&mut w, Input { bench: 108, ..Default::default() });
        assert_eq!((w.player.loot.get(k), w.player.gear.bound.coats[k as usize]), (Some(one), None), "{}", w.notice);
        w.fills_to(k, Stuff::Void, 5);
        assert_eq!(w.blade_holds(k, Stuff::Void), 5);
    }
    #[test]
    fn wherever_it_waits_there_is_a_chest_from_there_on() {
        let asked = gem_asked::map(gem_asked::seeds(40), |seed| {
            let floors = std::array::from_fn::<_, { crate::tuning::FLOORS as usize }, _>(|k| crate::map::Floor::generate(seed, k as u32 + 1, Default::default()).things.iter().filter(|t| t.kind == ThingKind::Chest && !crate::locker::is_locker(t)).count());
            assert!(floors.iter().all(|n| *n > 0), "seed {seed}: {floors:?}");
            floors
        });
        assert!(!asked.is_empty());
    }
    #[test]
    fn a_blade_of_quicksilver_is_another_length_with_every_swing() {
        let mut w = lab();
        let k = wields(&mut w, 4);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..8 {
            // As a hand does it: drawn, held for a while, and let go.
            ready(&mut w);
            for n in 0..40 { step(&mut w, Input { attack: n < 20, combat: n < 20, ..Default::default() }); }
            seen.insert(w.blade_holds(k, Stuff::Quicksilver));
        }
        assert!(seen.len() >= 5 && seen.iter().all(|n| (1..=LEECH_HOLDS).contains(n)), "{seen:?}");
        let last = w.blade_holds(k, Stuff::Quicksilver);
        wait(&mut w, 30.);
        assert_eq!(w.blade_holds(k, Stuff::Quicksilver), last, "it does not dry");
        assert_eq!(w.player.ill, 0.);
        w.player.blade_lit_until = w.time + 5.;
        wait(&mut w, 2.);
        assert!(w.player.ill > 0.1, "warm, it goes up as poison: {}", w.player.ill);
    }
    #[test]
    fn a_friend_with_the_rod_takes_the_charge_meant_for_nobody() {
        if !crate::party::SEVERAL { return; }
        let mut w = World::shared_yard(7, Delver::ALL[0]);
        assert!(w.joins(Delver::ALL[1]).is_some());
        w.phase = Phase::Play;
        let (x, y) = crate::land::START;
        w.sit(1);
        w.lab_stand(x + 1., y);
        wields(&mut w, 1);
        w.player.safe_until = 0.;
        let friend = w.player.lives;
        w.sit(0);
        w.lab_stand(x, y);
        w.player.safe_until = 0.;
        let mine = w.player.lives;
        w.arc(x, y);
        assert_eq!((w.seated(), w.player.lives), (0, mine));
        w.sit(1);
        assert!(w.player.lives < friend);
        w.sit(0);
        w.audit().unwrap();
        w.finish_ahead();
    }
    #[test]
    fn the_locker_gives_each_of_them_back_as_it_was() {
        let stand = |w: &mut World| { w.phase = Phase::Play; w.lab_stand(crate::land::START.0, crate::land::START.1); assert!(w.locker_near()); };
        for one in [Unique::Leech, Unique::Rod, Unique::Coat] {
            let mut w = World::above(7, Delver::ALL[0]);
            stand(&mut w);
            w.player.gear.plates = None;
            w.player.arms.lining = 0;
            if one == Unique::Coat { w.gives_unique(one, 11); }
            let m = Make::rare(11, (one == Unique::Rod) as usize);
            let k = m.weapon();
            if one != Unique::Coat { wields(&mut w, (one == Unique::Rod) as usize); w.player.loot.put(k, m); }
            if one == Unique::Leech { w.player.gear.bound.coats[k as usize] = Some(Coat { stuff: Stuff::Blood, left: 20 }); }
            let name = if one == Unique::Coat { ROOT_NAME.to_string() } else { m.name(k) };
            let what = w.locker_choices().into_iter().find(|c| c.1.contains(&name)).unwrap_or_else(|| panic!("{name} in {:?}", w.locker_choices())).0;
            assert!(w.use_locker(what));
            assert!(if one == Unique::Coat { w.player.gear.plates.is_none() } else { w.player.loot.get(k) != Some(m) });
            w.finish_ahead();
            let mut w = World::resume(&w.save_exact()).unwrap();
            stand(&mut w);
            if one != Unique::Coat && w.player.weapons.contains(&k) { w.pack_arm(k); }
            let back = w.locker_contents().into_iter().find(|c| c.1.contains(&name)).unwrap().0;
            assert!(w.use_locker(back), "{name}: {}", w.notice);
            match one {
                Unique::Coat => assert_eq!((w.player.arms.lining, w.player.gear.plates.as_ref().map(|(f, b)| crate::gear::lining(*f, b))), (ROOT, Some(ROOT))),
                _ => assert_eq!(w.player.loot.get(k), Some(m)),
            }
            if one == Unique::Leech { assert_eq!(w.player.gear.bound.coats[k as usize].map(|c| c.left), Some(20)); }
            w.finish_ahead();
        }
    }
    #[test]
    fn a_coat_of_roots_lies_where_it_is_laid_and_goes_on_again() {
        let mut w = torn();
        w.player.keys = 0;
        let had = worn(&w);
        w.lay_down();
        assert_eq!((w.player.gear.plates.is_none(), w.player.arms.lining), (true, 0));
        wait(&mut w, crate::tuning::gear::SUIT_LASTS + 5.);
        let l = w.lost.iter().find(|l| lasts(l)).expect("it is alive, and lies there still");
        let (id, at) = (l.id, l.at);
        w.lab_stand(at.0, at.1 + 0.6);
        w.put_on(id);
        assert_eq!((worn(&w), w.player.arms.lining), (had, ROOT));
        w.audit().unwrap();
    }
}
