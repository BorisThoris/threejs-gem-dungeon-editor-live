//! Lines said once, the first time each becomes worth knowing. What has been said is kept with the machine's records, so
//! nobody is told a thing twice. What the bank decides is worded from the bank.

use crate::draw::{ease, smooth};
use crate::Bind;
use crate::handbook::{fact, name};
use gem_core::ether::Mind;
use gem_core::learn::Learnt;
use gem_core::wounds::Ail;
use gem_core::map::ThingKind;
use gem_core::map::{DoorKind, MobKind};
use gem_core::powers::Power;
use gem_core::{Ev, Event, Mode, World};
use gem_matter::{Stuff, bank::{self, Pair}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lesson { Pieces, Lying, Light, Husk, /// Something was stopped by what a creature wears.
    Armour, /// What it held was struck out of its hand.
    Dropped, Legs, Eyes, Leaks, Charge, Slick, /// Something is the matter with the player.
    Hurt(Ail), /// Something is hard all through; something runs on what is in it; something is made of what it crosses.
    Hard, Runs, Drinks, /// Two stuffs met: a row of `MEETINGS`.
    Met(Pair), /// A power over matter, the first time it is to hand and can be paid for.
    Works(Power),
    /// What this is all for, first of anything: so many gems.
    Aim(i32),
    /// A button, the first time it is worth pressing.
    Press(Bind),
    /// A danger, where it is met.
    Sentry, Spikes, Harrier, Crack, Bomb, /// What a power is paid with, when there is not enough of it.
    Ether, /// There is more than one of them.
    Turns, /// There is enough of something for an edge, and somewhere to bind it.
    Edge, /// Plates lie there, with nobody in them.
    Plates, /// Somebody's weapon lies there.
    Takes, /// A traveller has gathered wood for the village signs.
    RoadSigns, /// Somebody new stands in the yard, and the way down is not in front of them.
    Down }

/// Seconds a line stands; the rest between two of them; and how long one may wait for its turn before the moment is gone.
/// One that has waited too long is not used up: it comes round again the next time it matters.
const STANDS: f32 = 5.;
const RESTS: f32 = 6.;
const KEEPS: f32 = 25.;
/// What is said of something that is happening now goes first, and is not worth saying a little later.
const NOW: f32 = 4.;
/// How near the Warden, and how near whoever else, for a button to be worth a word, in tiles.
const HUNTED: f32 = 12.;
const CLOSE: f32 = 2.2;
/// How near a thing has to happen to be worth a word, in tiles.
const NEAR: f32 = 9.;
/// The same for a place to forge at; and seconds between askings of what is not cheap to ask.
const FORGE_NEAR: f32 = 5.;
const ASKS: f32 = 0.25;
const PLATES_NEAR: f32 = 3.5;
/// Whoever is this near the gate has found it.
const GATE_NEAR: f32 = 5.;
/// The first four were always for people who have not been down often.
const NEW_HERE: u32 = 6;

fn those(is: fn(Stuff) -> bool) -> String {
    let all: Vec<&str> = Stuff::ALL.into_iter().filter(|s| is(*s) && s.row().flow.is_some()).map(name).collect();
    let s = match all.split_last() { Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")), Some((last, _)) => last.to_string(), None => String::new() };
    crate::satchel::heading(&s)
}
/// What each does and what helps, for whoever has it. The handbook says the same.
pub fn wound(a: Ail) -> &'static str {
    match a {
        Ail::Bleed => "You bleed, and it leaves a trail. Bind it with a banner or a dead man's rags, or sear it shut at the brazier.",
        Ail::Chill => "The cold is in your hands and feet, and slows both. A fire drives it out, or a run.",
        Ail::Burn => "Burnt skin takes the next fire worse, and is slow to kick. Water cools it, or ice.",
        Ail::Arm => "Your arm is shaken: it swings late, and wide. Stand still a while, or bind it with cloth.",
        Ail::Leg => "A bad leg does not run so fast. Stand still a while, or bind it with cloth.",
    }
}
impl Lesson {
    /// Its name in the records. Never change one: it would be said again.
    pub fn id(self) -> String {
        use Lesson::*;
        match self {
            Pieces => "pieces", Lying => "lying", Light => "light", Husk => "husk", Armour => "armour", Dropped => "dropped", Legs => "legs", Eyes => "eyes", Leaks => "leaks", Charge => "charge", Slick => "slick",
            Hurt(a) => ["wound_bleed", "wound_chill", "wound_burn", "wound_arm", "wound_leg"][a as usize],
            Works(p) => return format!("works_{}", p.name().to_lowercase()),
            Turns => "turns",
            Edge => "edge",
            Plates => "plates",
            Takes => "takes", RoadSigns => "road_signs", Down => "down",
            Aim(_) => "aim",
            Press(Bind::Slot1) => "press_belt",
            Press(b) => return format!("press_{b:?}").to_lowercase(),
            Sentry => "sentry", Spikes => "spikes", Harrier => "harrier", Crack => "crack", Bomb => "bomb", Ether => "ether",
            Hard => "hard", Runs => "runs", Drinks => "drinks",
            Met(Pair(a, b)) => return format!("{}+{}", a.row().name, b.row().name).replace(' ', "_"),
        }.into()
    }
    pub fn line(self) -> String {
        use Lesson::*;
        match self {
            Pieces => "Pieces of the dead come to you, if you look at them.", Lying => "Pieces left lying find each other, and get up.", Light => "Light holds loose pieces still.", Husk => "That is a Husk. Fire keeps it down.",
            Armour => "Armour can be cut off. Strike where you struck before.", Dropped => "Struck out of its hand, it is only a thing on the floor. Until it comes back for it.",
            Legs => "Aim low, and it has to do without its legs.", Eyes => "Aim high, and it has nothing left to see you with.", Leaks => "What a barrel holds runs out where it is holed.",
            Hard => "It is stone all through, and turns an edge. A ball cracks it, or an axe. It mends itself with rubble.", Runs => "It runs on oil. Hole it and it runs down; a charge or the cold stops it.", Drinks => "It is made of whatever it crossed last. Give it something worse to cross.",
            Charge => return format!("{} carry a charge. An ether shot sends one to whoever stands there, you as well.", those(bank::carries)),
            Slick => return format!("{} are slick underfoot, theirs and yours.", those(bank::slick)),
            Hurt(a) => wound(a),
            Met(p) => return fact(p),
            Works(p) => return p.line().into(),
            Edge => "What breaks loose is kept. A forge, an anvil or a lit brazier will bind it to your blade.",
            Plates => "Plates with nobody in them. Worn, they turn a blow, until they are off you too.",
            Takes => "What fell from a hand can go into yours. Look down at it and it stays.",
            RoadSigns => return format!("From the yard, clear the south gap and follow the lamp mark. {} wood pays for cave and cellar signs.", gem_core::tuning::road::WOOD),
            Down => "The gems are below. The stair down is behind the gate, at the north end of the yard.",
            Turns => "Hold the same button down, and another power comes to hand.",
            Aim(n) => return format!("Find {n} gems on this floor. The door down opens for them."),
            Press(b) => match b {
                Bind::Lamp => "Something heavy is near. With the lantern lowered you are harder to see.",
                Bind::Sprint => "Run: the Warden is slower. Then hide with the lantern lowered, or bar a door behind you.",
                Bind::Bar => "Go through a door and bar it. Planks hold the Warden for a while.",
                Bind::Kick => "Kick it off you, or into something worse. The heavier it is, the more of it comes back to you.",
                Bind::Slot1 => "A belt button brings its item to hand. Then your right hand uses it instead of striking.",
                Bind::NextWeapon => "You carry more than one weapon, and can change when you like.",
                _ => "",
            },
            Sentry => "A sentry has its eye on you. Get out of its sight before it tells the floor.",
            Spikes => "Spikes come up after that sound, into whoever stands there.",
            Harrier => "That is the Harrier. When its shadow settles on you, step aside.",
            Crack => "Where there is a draft, a wall is cracked. A bomb opens it.",
            Bomb => "A lit bomb hurts you as well. Get well away, or put a wall between.",
            Ether => "The dead leave ether. You can also eat a whole gem in Arms and runes. Save enough for the stairs.",
        }.into()
    }
    #[cfg(test)]
    pub fn all() -> Vec<Lesson> {
        use Lesson::*;
        const PRESSES: [Bind; 6] = [Bind::Lamp, Bind::Sprint, Bind::Bar, Bind::Kick, Bind::Slot1, Bind::NextWeapon];
        [Pieces, Lying, Light, Husk, Armour, Dropped, Legs, Eyes, Leaks, Charge, Slick, Hard, Runs, Drinks].into_iter().chain(Ail::ALL.map(Hurt)).chain(Pair::all().map(Met)).chain(Power::ALL.map(Works)).chain([Turns]).chain(PRESSES.map(Press)).chain([Aim(3), Sentry, Spikes, Harrier, Crack, Bomb, Ether])
            .chain([Edge, Plates, Takes, RoadSigns, Down]).collect()
    }
    /// The button it speaks of, to be shown with it.
    fn button(self) -> Option<Bind> { match self { Lesson::Press(b) => Some(b), Lesson::Works(_) | Lesson::Turns => Some(Bind::Power), _ => None } }
    /// 2 for what saves a life if it is read now, 1 for what comes before narration, 0 for what can wait.
    fn haste(self) -> u8 { match self { Lesson::Press(Bind::Sprint | Bind::Bar | Bind::Kick) | Lesson::Sentry | Lesson::Bomb => 2, Lesson::Aim(_) | Lesson::Down => 1, _ => 0 } }
    fn urgent(self) -> bool { self.haste() > 0 }
    /// For people who have not been down often.
    fn basic(self) -> bool { matches!(self, Lesson::Aim(_) | Lesson::Down | Lesson::Pieces | Lesson::Lying | Lesson::Light | Lesson::Husk | Lesson::Press(_) | Lesson::Sentry | Lesson::Spikes | Lesson::Harrier | Lesson::Crack) }
}

#[derive(Default)]
pub struct Hints {
    /// The button that goes with the line that is up.
    pub button: Option<Bind>,
    /// Something with a clock has the place: nothing new is said, and what was being said stops where it was.
    pub hold: bool,
    /// The haste of what is up, or was last.
    haste: u8,
     said: Vec<Lesson>, due: Vec<(Lesson, f32)>, up: Option<(String, f32, Option<Lesson>)>, rest: f32,
    /// Pages of the handbook, for when there is nothing else to say.
    grown: crate::grown::Grown, /// Until what costs something to ask is asked again.
    ask: f32 }
impl Hints {
    pub fn raise(&mut self, l: Lesson) { if !self.said.contains(&l) { self.said.push(l); let k = self.due.iter().take_while(|d| d.0.haste() >= l.haste()).count(); self.due.insert(k, (l, 0.)); } }
    /// It has been done: what said how goes, and is not said again.
    fn done(&mut self, b: Bind) {
        let l = Lesson::Press(b);
        self.due.retain(|d| d.0 != l);
        if !self.said.contains(&l) { self.said.push(l); }
        if self.button == Some(b) && let Some(u) = &mut self.up { u.1 = u.1.max(STANDS - 0.7); }
    }
    pub fn events(&mut self, w: &World, events: &[Event]) {
        for e in events {
            if (e.x - w.player.x).hypot(e.y - w.player.y) > NEAR { continue; }
            // One of those that are only rows says what kind of thing it is with its first sound.
            let like = e.mob.filter(|k| gem_core::beings::made(*k)).map(|k| gem_matter::anatomy(gem_core::ether::figure(k)));
            if let Some(a) = like { for (is, l) in [(a.hard, Lesson::Hard), (a.runs_on > 0., Lesson::Runs), (a.drinks, Lesson::Drinks)] { if is { self.raise(l); } } }
            match e.kind {
                Ev::Shed => self.raise(Lesson::Pieces), Ev::HuskRise => self.raise(Lesson::Husk),
                Ev::Clang if e.mob.is_some() && !like.is_some_and(|a| a.hard) => self.raise(Lesson::Armour), Ev::Disarm => self.raise(Lesson::Dropped), Ev::Arc => self.raise(Lesson::Charge),
                Ev::Pour => self.raise(Lesson::Leaks),
                Ev::Wound => if let Some(a) = Ail::ALL.get(e.cells as usize).filter(|a| w.player.wounds.shows(**a)) { self.raise(Lesson::Hurt(*a)); },
                // Only the bare hand has a button to turn.
                Ev::Worked if e.bare_power().is_some() => self.raise(Lesson::Turns),
                Ev::WardenStep if w.player.lamp_up => self.raise(Lesson::Press(Bind::Lamp)),
                Ev::Hit if w.player.weapons.len() > 1 => self.raise(Lesson::Press(Bind::NextWeapon)),
                Ev::SentrySees => self.raise(Lesson::Sentry),
                Ev::SpikesArm if e.n == 0. => self.raise(Lesson::Spikes),
                Ev::HarrierCome => self.raise(Lesson::Harrier),
                Ev::Kick => self.done(Bind::Kick),
                Ev::Draft => self.raise(Lesson::Crack),
                Ev::BombLit => self.raise(Lesson::Bomb),
                // Refused for want of ether: with what it is paid, and then what it would have done.
                Ev::Deny if e.n > 0. => { self.raise(Lesson::Ether); self.raise(Lesson::Works(w.player.craft.power)); }
                _ => {}
            }
        }
    }
    /// What to say now, if anything, and how strongly; and the name of a line that has just begun, to be remembered.
    pub fn say(&mut self, w: &World, known: &Learnt, runs: u32, quiet: bool, dt: f32) -> (Option<(&str, f32)>, Option<String>) {
        // There can be thousands; a few of them are enough to go by.
        if !(self.said.contains(&Lesson::Lying) && self.said.contains(&Lesson::Light)) { for g in w.grains.iter().step_by(15).filter(|g| (g.x - w.player.x).hypot(g.y - w.player.y) < NEAR) { match g.mind { Mind::Lie if g.t > 3. && g.worth > 0. => self.raise(Lesson::Lying), Mind::Creep => self.raise(Lesson::Light), _ => {} } } }
        for p in Pair::all().filter(|p| w.met.has(*p)) { self.raise(Lesson::Met(p)); }
        let p = &w.player;
        let road = Lesson::RoadSigns;
        if !crate::chart::dark(w) && w.lamp_for_signs().is_some() {
            self.raise(road);
        } else {
            if self.due.iter().any(|d| d.0 == road) {
                self.due.retain(|d| d.0 != road);
                self.said.retain(|l| *l != road);
            }
            if matches!(self.up, Some((_, _, Some(Lesson::RoadSigns)))) { self.up = None; self.rest = RESTS; }
        }
        self.buttons(w);
        self.ask -= dt;
        if self.ask <= 0. {
            self.ask = ASKS;
            // When it can be paid for and would find something: then it can be tried on the spot.
            let works = Lesson::Works(p.craft.power);
            if p.ether >= p.craft.power.cost() && !self.said.contains(&works) && !known.told(&works.id()) && w.foresee().is_ok() { self.raise(works); }
            if w.bindable().is_some() && w.floor.things.iter().any(|t| (t.kind == ThingKind::Anvil || t.on && matches!(t.kind, ThingKind::Forge | ThingKind::Brazier)) && (t.x - p.x).hypot(t.y - p.y) < FORGE_NEAR) { self.raise(Lesson::Edge); }
            if p.gear.plates.is_none() && w.lost.iter().any(|l| l.suit.is_some() && l.rests && (l.at.0 - p.x).hypot(l.at.1 - p.y) < PLATES_NEAR) { self.raise(Lesson::Plates); }
            if p.gear.piece.is_none() && w.lost.iter().any(|l| l.rests && w.would_do(l) && (l.at.0 - p.x).hypot(l.at.1 - p.y) < PLATES_NEAR) { self.raise(Lesson::Takes); }
        }
        if (p.x - p.px).hypot(p.y - p.py) > 0.005 && w.pools.at(p.x, p.y).is_some_and(|(s, _)| bank::slick(s)) { self.raise(Lesson::Slick); }
        self.due.retain(|(l, _)| !known.told(&l.id()) && (runs < NEW_HERE || !l.basic()));
        let said = &mut self.said;
        self.due.retain_mut(|(l, t)| { *t += dt; let keeps = if l.urgent() { NOW } else { KEEPS }; if *t > keeps { said.retain(|s| s != l); } *t <= keeps });

        if self.hold { return (None, None); }
        // What is more pressing waits neither for the line that is up nor for the rest after it.
        if self.due.first().is_some_and(|d| d.0.haste() > self.haste) { (self.up, self.rest) = (None, 0.); }
        // Narration goes before what can wait, which then goes on where it was.
        if !quiet && self.haste == 0 && self.up.is_some() { return (None, None); }
        if self.up.as_ref().is_some_and(|u| u.1 + dt >= STANDS) { self.up = None; self.rest = RESTS; }
        self.grown.watch(known, dt);
        let mut new = None;
        match &mut self.up {
            Some(u) => u.1 += dt,
            None => {
                self.rest -= dt;
                if self.rest <= 0. && self.due.first().is_some_and(|d| quiet || d.0.urgent()) { let l = self.due.remove(0).0; (self.button, self.haste) = (l.button(), l.haste()); new = Some(l.id()); self.up = Some((l.line(), 0., Some(l))); }
                else if quiet && self.rest <= 0. && let Some(l) = self.grown.line() { self.up = Some((l, 0., None)); }
            }
        }
        (self.up.as_ref().map(|(s, t, _)| (s.as_str(), ease(*t / 0.3) * (1. - smooth((*t - STANDS + 0.7) / 0.7)))), new)
    }
    /// Which buttons would help just now.
    fn buttons(&mut self, w: &World) {
        let p = &w.player;
        let near = |x: f32, y: f32| (x - p.x).hypot(y - p.y);
        if w.depth == 1 && w.toll > 0 && p.gems < w.toll { self.raise(Lesson::Aim(w.toll)); }
        if w.depth == 0 && w.floor.things.iter().any(|t| t.kind == ThingKind::Stairs && t.n == 0 && near(t.x, t.y) > GATE_NEAR) { self.raise(Lesson::Down); }
        if !p.items.is_empty() { self.raise(Lesson::Press(Bind::Slot1)); }
        for m in w.mobs.iter().filter(|m| !m.gone && m.mode == Mode::Chase) {
            if m.kind == MobKind::Warden {
                if near(m.x, m.y) > HUNTED { continue; }
                self.raise(Lesson::Press(Bind::Sprint));
                if p.kits > 0 && w.floor.doors.iter().any(|d| d.kind == DoorKind::Door && !d.locked && !d.barred && !d.broken && near(d.center().0, d.center().1) < 3.) { self.raise(Lesson::Press(Bind::Bar)); }
            } else if m.fightable() && near(m.x, m.y) < CLOSE { self.raise(Lesson::Press(Bind::Kick)); }
        }
    }
    #[cfg(test)]
    pub fn waiting(&self) -> Vec<Lesson> { self.due.iter().map(|d| d.0).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Delver, Input, Phase, Weapon, lab, nav};
    use std::f32::consts::PI;

    fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w }
    fn all() -> Vec<Lesson> { Lesson::all() }

    #[test]
    fn every_line_has_a_name_that_a_save_can_hold() {
        let ids: Vec<String> = all().into_iter().map(Lesson::id).collect();
        for (i, a) in ids.iter().enumerate() { assert!(a.chars().all(|c| c.is_ascii_lowercase() || "_+".contains(c)), "{a}"); assert!(!ids[..i].contains(a), "{a} twice"); }
        for l in all() { assert!(l.line().ends_with('.') && l.line().starts_with(char::is_uppercase), "{}", l.line()); }
    }

    /// A law that was seen before a run was stopped, and not told yet, is told when it goes on, and one that was told is not told again.
    #[test]
    fn a_law_is_told_once_however_often_a_run_is_taken_up() {
        let mut w = lab();
        let p = Pair(Stuff::Water, Stuff::Ember);
        w.met.add(p);
        let (mut left, mut back, mut known) = (Hints::default(), Hints::default(), Learnt::default());
        left.say(&w, &known, 9, false, 1. / 60.);
        assert!(left.waiting().contains(&Lesson::Met(p)), "it waits while something else is said");
        let told = (0..600).find_map(|_| back.say(&w, &known, 9, true, 1. / 60.).1);
        assert_eq!(told, Some(Lesson::Met(p).id()));
        known.told.extend(told);
        let mut again = Hints::default();
        for _ in 0..600 { assert_eq!(again.say(&w, &known, 9, true, 1. / 60.).1, None); }
    }

    /// Everything at once is still one line at a time, with a rest between, and none of it ever again.
    #[test]
    fn one_at_a_time_and_once_for_good() {
        let (w, mut h, mut known) = (lab(), Hints::default(), Learnt::default());
        for l in all() { h.raise(l); }
        let (mut last, mut shown) = (None, 0);
        for i in 0..60 * 24 {
            let (up, new) = h.say(&w, &known, 0, true, 1. / 60.);
            if let Some(id) = new { if let Some(t) = last { assert!(i - t > 60 * 10, "{id} after {}", i - t); } last = Some(i); shown += 1; known.told.push(id); }
            assert!(up.is_none() || last.is_some());
        }
        assert_eq!(shown, 3);
        // Another session, with the same records.
        let mut h = Hints::default();
        for _ in 0..4 { for l in all() { h.raise(l); } for _ in 0..60 * 30 { if let (_, Some(id)) = h.say(&w, &known, 0, true, 1. / 60.) { assert!(!known.told(&id), "{id} again"); known.told.push(id); } } }
        assert!(known.told.len() > 6);
    }

    /// Kept from speaking too long, a line is dropped, but not used up.
    #[test]
    fn a_line_that_missed_its_moment_waits_for_the_next() {
        let (w, mut h, known) = (lab(), Hints::default(), Learnt::default());
        h.raise(Lesson::Armour);
        for _ in 0..60 * 26 { assert_eq!(h.say(&w, &known, 9, false, 1. / 60.), (None, None)); }
        assert_eq!(h.waiting(), []);
        h.raise(Lesson::Armour);
        assert_eq!(h.say(&w, &known, 9, true, 1. / 60.).1, Some("armour".into()));
    }

    #[test]
    fn a_staff_spell_does_not_teach_the_power_button() {
        let told = |staff: bool| {
            let (mut w, mut h) = (lab(), Hints::default());
            w.lab_guard(9.5, 6.5, true);
            w.mobs[0].set(Mode::Stagger);
            w.player.weapons.push(Weapon::Staff);
            w.player.weapon = Weapon::Staff;
            (w.player.x, w.player.y, w.player.face, w.player.ether) = (9.5, 8.5, -std::f32::consts::FRAC_PI_2, 50.);
            // What a player sees is worked out by a step.
            w.step(&Input::default());
            w.events.clear();
            assert!(if staff { w.cast_spell() } else { w.lab_work() }, "staff {staff}: {}", w.notice);
            let mut heard = std::mem::take(&mut w.events);
            while w.player.gathering().is_some() { w.step(&Input::default()); heard.append(&mut w.events); }
            w.events = heard;
            assert!(w.events.iter().any(|e| e.kind == Ev::Worked));
            h.events(&w, &w.events);
            h.said.contains(&Lesson::Turns)
        };
        assert!(told(false) && !told(true));
    }

    /// The real thing: a ball into armour, a ball into a barrel, a foot in what came out.
    #[test]
    fn what_happens_raises_what_is_said_about_it() {
        let raised = |w: &mut World, steps: u32, input: Input| {
            let (mut h, known) = (Hints::default(), Learnt::default());
            for i in 0..steps { w.player.lives = 9; w.step(&Input { attack: input.attack && i == 0, ..input }); h.events(w, &w.events); w.events.clear(); h.say(w, &known, 9, false, 1. / 60.); }
            h.said
        };
        let mut w = lab();
        w.lab_guard(9.5, 6.5, true);
        w.mobs[0].set(Mode::Stagger);
        w.equip(Weapon::Sword);
        (w.player.x, w.player.y, w.player.ready_at) = (9.5, 7.8, 0.);
        let up = Some(-std::f32::consts::FRAC_PI_2);
        assert!(raised(&mut w, 60, Input { attack: true, aim: up, ..Default::default() }).contains(&Lesson::Armour));

        let mut w = lab();
        w.equip(Weapon::Pistol);
        (w.player.x, w.player.y, w.player.ready_at) = (lab::OIL.0, 7.5, 0.);
        let got = raised(&mut w, 60, Input { attack: true, aim: up, pitch: -0.2, ..Default::default() });
        assert!(got.contains(&Lesson::Leaks), "{got:?}");

        // A power is told of when it can be paid for, and that there are others once it has been used.
        let mut w = lab();
        w.lab_pour(Stuff::Water, 9.5, 6.5);
        (w.player.x, w.player.y, w.player.ether) = (9.5, 8.5, 40.);
        let looks = Input { aim: up, pitch: -((gem_core::tuning::EYE_H - 0.1) / 2.).atan(), ..Default::default() };
        let got = raised(&mut w, 30, looks);
        assert!(got.contains(&Lesson::Works(Power::Set)) && !got.contains(&Lesson::Turns), "{got:?}");
        raised(&mut w, 1, Input { power: true, ..looks });
        let got = raised(&mut w, 30, looks);
        assert!(got.contains(&Lesson::Turns), "{got:?}: {}", w.notice);
        // Held, it turns, and the next has its own line, once there is something for it: ice does not come when it is called.
        w.player.ether = 40.;
        assert!(!raised(&mut w, 30, Input { power: true, ..looks }).contains(&Lesson::Works(Power::Draw)));
        (w.player.craft.power, w.player.y) = (Power::Set, 9.);
        w.lab_pour(Stuff::Oil, 9.5, 7.);
        w.lab_pour(Stuff::Oil, 8.5, 7.);
        raised(&mut w, 30, Input { power: true, ..looks });
        let got = raised(&mut w, 1, looks);
        assert!(got.contains(&Lesson::Works(Power::Draw)), "{got:?} {:?} {:?}", w.player.craft.power, w.foresee());

        let mut w = lab();
        w.lab_pour(Stuff::Oil, 9.5, 8.5);
        (w.player.x, w.player.y) = (9.5, 9.0);
        let got = raised(&mut w, 30, Input { my: -1., aim: up, ..Default::default() });
        assert!(got.contains(&Lesson::Slick), "{got:?}");

        let mut w = lab();
        w.set_bites(gem_core::wounds::Bites::Light);
        (w.player.x, w.player.y, w.player.safe_until) = (9.5, 7., 0.);
        w.lab_light(9.5, 7.);
        let got = raised(&mut w, 30, Input { aim: up, ..Default::default() });
        assert!(got.contains(&Lesson::Hurt(Ail::Burn)), "{got:?}");

        // A bomb leaves three at once. They take turns, and none is lost for having had to wait.
        let mut w = lab();
        w.set_bites(gem_core::wounds::Bites::Full);
        let mut h = Hints::default();
        for a in [Ail::Bleed, Ail::Leg, Ail::Burn] { w.lab_wound(a, 1.); }
        let dealt: Vec<Event> = std::mem::take(&mut w.events);
        h.events(&w, &dealt);
        let mut told = vec![];
        for _ in 0..60 * 60 { if let Some(id) = h.say(&w, &Learnt::default(), 99, true, 1. / 60.).1 { told.push(id); } }
        for a in [Ail::Bleed, Ail::Leg, Ail::Burn] { assert!(told.contains(&Lesson::Hurt(a).id()), "{told:?}"); }
    }

    /// The first floor of all has plates near the way in, and the line comes when they can be reached, not before.
    /// Nobody told a new player in the yard what to do, or where the way down is.
    #[test]
    fn the_yard_says_where_the_way_down_is_to_whoever_is_new() {
        let w = World::above(7, gem_core::Delver::ALL[0]);
        let told = |runs: u32, w: &World| { let (known, mut h) = (Learnt::default(), Hints::default()); (0..300).find_map(|_| h.say(w, &known, runs, true, 1. / 60.).1) };
        assert_eq!(told(0, &w).as_deref(), Some("down"));
        assert_ne!(told(NEW_HERE, &w).as_deref(), Some("down"), "who has been down often knows");
        // Whoever has wood for the signs hears of the gate first, and of the signs all the same.
        let mut wood = w.clone();
        wood.lab_store(gem_matter::Stuff::Wood, 1);
        let (known, mut h) = (Learnt::default(), Hints::default());
        let all: Vec<String> = (0..60 * 20).filter_map(|_| h.say(&wood, &known, 0, true, 1. / 60.).1).collect();
        assert_eq!(all.iter().map(String::as_str).filter(|s| ["down", "road_signs"].contains(s)).collect::<Vec<_>>(), ["down", "road_signs"]);
        let stair = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 0).unwrap();
        let start = (w.player.x, w.player.y);
        assert!(stair.y < start.1 - 5. && (stair.x - start.0).abs() < 12., "north it is: {start:?}, {:?}", (stair.x, stair.y));
    }

    #[test]
    fn plates_are_spoken_of_beside_them() {
        let mut w = (0..40).map(|s| World::new(s, Delver::ALL[0])).find(|w| w.lost.iter().any(|l| l.suit.is_some())).expect("plates");
        let known = Learnt::default();
        let at = w.lost.iter().find(|l| l.suit.is_some()).unwrap().at;
        let mut h = Hints::default();
        h.say(&w, &known, 9, false, 0.3);
        assert!((at.0 - w.player.x).hypot(at.1 - w.player.y) < PLATES_NEAR || !h.waiting().contains(&Lesson::Plates));
        (w.player.x, w.player.y) = (at.0 + 1., at.1);
        h.say(&w, &known, 9, false, 0.3);
        assert!(h.waiting().contains(&Lesson::Plates));
    }

    #[test]
    fn a_weapon_on_the_floor_is_spoken_of_beside_it() {
        let mut w = World::lab(5);
        w.lost.clear();
        let mut h = Hints::default();
        h.say(&w, &Learnt::default(), 9, false, 0.3);
        assert!(!h.waiting().contains(&Lesson::Takes));
        w.lab_found(gem_matter::Figure::WAxe, (0., 1.), w.player.x + 1., w.player.y);
        for _ in 0..90 { w.step(&Input::default()); }
        h.say(&w, &Learnt::default(), 9, false, 0.3);
        assert!(h.waiting().contains(&Lesson::Takes));
    }

    /// "Run" stood under the bar of a turning blade, and both were in the way of the other.
    #[test]
    fn one_voice_at_a_time() {
        let (w, known, mut h) = (lab(), Learnt::default(), Hints::default());
        h.raise(Lesson::Armour);
        assert!(h.say(&w, &known, 0, true, 0.1).0.is_some());
        // Narration comes over it, and then it goes on.
        assert_eq!(h.say(&w, &known, 0, false, 0.1), (None, None));
        assert!(h.say(&w, &known, 0, true, 0.1).0.is_some());
        // What is urgent takes the place of either, but not of a clock; there it lapses.
        h.raise(Lesson::Sentry);
        assert_eq!(h.say(&w, &known, 0, false, 0.1).1.as_deref(), Some("sentry"));
        assert!(h.say(&w, &known, 0, false, 0.1).0.is_some());
        let mut h = Hints { hold: true, ..Default::default() };
        h.raise(Lesson::Sentry);
        for _ in 0..50 { assert_eq!(h.say(&w, &known, 0, true, 0.1), (None, None)); }
        assert_eq!(h.waiting(), []);
    }

    /// The Warden is heard, and is there three seconds later: "Run" waited eleven for what was said first.
    #[test]
    fn what_saves_a_life_does_not_wait_its_turn() {
        for first in [Lesson::Press(Bind::Lamp), Lesson::Aim(3)] { for after in [0.5, 5.5] {
            let (w, known, mut h) = (lab(), Learnt::default(), Hints::default());
            h.raise(first);
            for _ in 0..(after * 60.) as u32 { h.say(&w, &known, 0, true, 1. / 60.); }
            h.raise(Lesson::Press(Bind::Sprint));
            assert_eq!(h.say(&w, &known, 0, true, 1. / 60.).1.as_deref(), Some("press_sprint"), "{first:?}, {after} s on");
            // Its fellows do wait, so that it can be read.
            h.raise(Lesson::Press(Bind::Bar));
            for _ in 0..60 { assert_eq!(h.say(&w, &known, 0, true, 1. / 60.).1, None); }
        } }
    }

    /// "Set takes 14 ether" said nothing to a stranger, and nobody had said that a bomb does not know whose it is.
    #[test]
    fn a_power_refused_and_a_bomb_lit_are_explained_once() {
        let mut w = lab();
        w.player.ether = 0.;
        let (mut h, mut known) = (Hints::default(), Learnt::default());
        for i in 0..4 { w.step(&Input { power: i == 0, ..Default::default() }); h.events(&w, &w.events); w.events.clear(); }
        assert!(w.notice.contains("takes"), "{}", w.notice);
        assert_eq!(h.waiting(), [Lesson::Ether, Lesson::Works(Power::Set)]);
        assert_eq!(h.say(&w, &known, 9, false, 1. / 60.), (None, None), "not over what was just said");
        assert_eq!(h.say(&w, &known, 9, true, 1. / 60.).1.as_deref(), Some("ether"));
        (w.player.items, w.player.gaps) = (vec![gem_core::data::Item::Bomb], 0);
        let mut h = Hints::default();
        known.told.push("ether".into());
        w.step(&Input { slot: 1, ..Default::default() });
        h.events(&w, &w.events);
        let light = gem_core::tuning::item_use::LIGHT.0;
        for i in 0..light {
            assert!(h.waiting().is_empty(), "the bomb has not been lit after {i} steps");
            w.events.clear();
            w.step(&Input::default());
            h.events(&w, &w.events);
        }
        assert_eq!(h.waiting(), [Lesson::Bomb]);
    }

    /// A button is spoken of when it would help, and what was urgent is not said late.
    #[test]
    fn a_button_is_spoken_of_when_it_would_help() {
        let known = Learnt::default();
        let mut w = (0..40).map(|s| World::new(s, Delver::ALL[0])).find(|w| w.player.kits > 0 && w.floor.doors.iter().any(|d| d.kind == DoorKind::Door && !d.locked)).expect("a door");
        let door = w.floor.doors.iter().find(|d| d.kind == DoorKind::Door && !d.locked).unwrap().center();
        (w.player.x, w.player.y) = (door.0 + 1., door.1);
        let mut h = Hints::default();
        // Before anything else, what it is all for; and that only once.
        assert!(h.say(&w, &known, 0, true, 1. / 60.).0.is_some_and(|l| l.0.contains(&format!("{} gems", w.toll))));
        assert_eq!(h.waiting(), [], "nobody is after you");
        let known = Learnt { told: vec!["aim".into()], ..Default::default() };
        let mut h = Hints::default();
        let m = w.mobs.iter_mut().find(|m| m.kind == MobKind::Warden).expect("a Warden");
        (m.x, m.y) = (door.0 + 5., door.1);
        m.set(Mode::Chase);
        // At once, whatever else is being said, and with its button.
        let new = h.say(&w, &known, 0, false, 1. / 60.).1;
        assert_eq!((new.as_deref(), h.button), (Some("press_sprint"), Some(Bind::Sprint)));
        assert_eq!(h.waiting(), [Lesson::Press(Bind::Bar)]);
        // It has given up; what was not said by then is not said at all.
        w.mobs.clear();
        for _ in 0..60 * 5 { h.say(&w, &known, 0, false, 1. / 60.); }
        assert_eq!(h.waiting(), []);
        // Nobody who has been down often is told which button runs.
        let mut h = Hints::default();
        h.raise(Lesson::Press(Bind::Sprint));
        h.say(&w, &known, 99, false, 1. / 60.);
        assert_eq!(h.waiting(), []);
    }

    /// How to kick stood over the whole of a fight in which they had just been kicked.
    #[test]
    fn a_kick_is_not_explained_to_whoever_has_done_it() {
        let (mut w, known, mut h) = (lab(), Learnt::default(), Hints::default());
        let l = Lesson::Press(Bind::Kick);
        h.raise(l);
        assert_eq!(h.say(&w, &known, 0, true, 1. / 60.).1.as_deref(), Some("press_kick"));
        for i in 0..60 { w.step(&Input { kick: i == 0, ..Default::default() }); h.events(&w, &w.events); w.events.clear(); h.say(&w, &known, 0, true, 1. / 60.); }
        assert!(!h.say(&w, &known, 0, true, 1. / 60.).0.is_some_and(|s| s.0 == l.line()), "it is still up");
        h.raise(l);
        assert_eq!(h.waiting(), [], "once");
    }

    /// A stranger was told of pieces of the dead before there were any: something had been hurt far off.
    #[test]
    fn what_falls_apart_far_off_is_not_spoken_of() {
        let w = lab();
        for (d, said) in [(NEAR + 1., false), (2., true)] {
            let mut h = Hints::default();
            h.events(&w, &[Event { kind: Ev::Shed, x: w.player.x + d, y: w.player.y, ..Default::default() }]);
            assert_eq!(h.waiting().contains(&Lesson::Pieces), said, "{d}");
        }
    }

    /// The bank says which stuffs these are; if it changes its mind, so do they.
    #[test]
    fn what_is_said_of_stuffs_names_the_ones_the_bank_means() {
        for s in Stuff::ALL.into_iter().filter(|s| s.row().flow.is_some()) {
            let has = |l: Lesson| l.line().to_lowercase().contains(name(s));
            assert_eq!((has(Lesson::Charge), has(Lesson::Slick)), (bank::carries(s), bank::slick(s)), "{s:?}");
        }
    }

    /// A real shot at a real Bonehand, and then what is left is left alone.
    #[test]
    fn what_lies_about_is_remarked_on_and_then_what_creeps() {
        let (mut w, a) = (0..300).find_map(|seed| {
            let mut w = World::new(seed, Delver::ALL[0]);
            (w.floor.things, w.floor.made) = Default::default();
            let (x, y) = (w.player.x, w.player.y);
            let a = (0..4).map(|k| k as f32 * PI / 2.).find(|a| [-0.45, 0., 0.45].iter().all(|s| nav::ray(&w.floor, x - a.sin() * s, y + a.cos() * s, *a, 12.) > 5.5))?;
            let m = w.mobs.iter().find(|m| m.kind == MobKind::Bonehand)?.clone();
            w.mobs = vec![m];
            Some((w, a))
        }).expect("a floor that starts in the open");
        let m = &mut w.mobs[0];
        (m.x, m.y, m.hp) = (w.player.x + a.cos() * 4., w.player.y + a.sin() * 4., 1);
        (m.px, m.py) = (m.x, m.y);
        m.set(Mode::Idle);
        w.player.weapons.push(Weapon::Pistol);
        w.equip(Weapon::Pistol);
        (w.player.face, w.player.ready_at) = (a, 0.);
        (w.phase, w.phase_t) = (Phase::Play, 0.);
        for i in 0..8 { w.step(&Input { attack: i == 0, aim: Some(a), ..Default::default() }); }
        assert!(w.loose().0 > 50);
        let (mut h, known) = (Hints::default(), Learnt::default());
        // Turned away, so none of it comes.
        let mut run = |h: &mut Hints, s: u32| for _ in 0..s * 60 { w.player.lives = 3; w.step(&Input { aim: Some(a + PI), ..Default::default() }); h.say(&w, &known, 0, false, 1. / 60.); };
        run(&mut h, 2);
        assert_eq!(h.waiting(), [], "it has only just fallen");
        run(&mut h, 3);
        assert_eq!(h.waiting(), [Lesson::Lying]);
        run(&mut h, 8);
        assert_eq!(h.waiting(), [Lesson::Lying, Lesson::Light]);
    }
}
