//! What the hands are doing and what they have let fly. A chamber is paid for as it fills.
use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Weapon::{self, *};
use crate::state::*;
use crate::tuning::{DT, arms::*, ether::ETHER_SHOT};
use gem_matter::{Figure, Stuff, V};
#[path = "guard.rs"] mod guard;
pub use guard::{Drawn, Side};
#[path = "outfit.rs"] pub(crate) mod outfit;
#[path = "strokes.rs"] mod strokes;
#[path = "shafts.rs"] pub(crate) mod shafts;
pub use shafts::FlyingShaft;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shaft { pub at: V, pub v: V, pub head: u8, pub(crate) left: f32, pub(crate) damage: i32, pub(crate) rune: Option<crate::powers::Rune> }
crate::pack::pack!(Shaft { at, v, head, left, damage, rune });
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Effort {
    #[default] Light, Special, Charged, Punch, PowerPunch, Shove,
    PunchRight, PowerRight, PunchLeft, PowerLeft,
}
impl crate::pack::Pack for Effort {
    fn put(&self, out: &mut crate::pack::Out) { out.byte(*self as u8); }
    fn get(input: &mut crate::pack::In) -> Option<Self> {
        [Self::Light, Self::Special, Self::Charged, Self::Punch, Self::PowerPunch, Self::Shove,
            Self::PunchRight, Self::PowerRight, Self::PunchLeft, Self::PowerLeft].get(input.byte()? as usize).copied()
    }
    // Old light and heavy strikes already occupy byte values zero and one.
    fn shape(s: &mut crate::pack::Shape) { <bool as crate::pack::Pack>::shape(s); }
}
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Arms {
    pub steadied: bool, heavy: Effort, pub wedged: bool, pub draw: f32, pub loaded: u8, pub casting: bool,
    pub kit: u8, pub head: u8, pub arrows: u8, pub stone: bool, pub conserve: bool,
    pub heard: Option<(f32, f32)>, pub clamp: Option<usize>, pub shutter: bool, pub braced: Option<usize>, pub device: u8, pub bulbs: [u8; 3], pub lining: u8, pub load: f32,
    pub shot: Vec<Shaft>, pub held: bool, pub pressed: bool, pub queued: bool,
    pub beat: u8, pub taps: u8,
    /// The last blow was stopped by something that is no body: the hand has to come back before another click counts.
    pub rang: bool,
    pub anchor: u32, pub counter: f32, pub pull: bool, pub primed: bool, pub quick: bool,
    pub drawn: Drawn,
}
crate::pack::pack!(Arms { steadied, heavy, wedged, draw, loaded, casting, kit, head, arrows, stone, conserve, heard, clamp, shutter, braced, device, bulbs, lining, load, shot, held, pressed, queued, beat, taps, rang, anchor, counter, pull, primed, quick } sided { drawn });

impl Weapon {
    /// Bonus harm and the maximum offset in degrees from directly behind an unaware enemy.
    pub(crate) fn sneak_profile(self) -> Option<(i32, f32)> {
        let profile = match self {
            Knife => (3, 70.0),
            Sword => (2, 55.0),
            Spear => (2, 45.0),
            Bill | Pick => (1, 50.0),
            Staff => (1, 60.0),
            Axe | Greatsword | Maul | Flail => (1, 40.0),
            // Held pieces inherit the profile of their working shape. Ranged weapons get no melee bonus.
            _ => return None,
        };
        Some(profile)
    }
}

impl Player {
    /// The motion shared by the blow and the hands that show it.
    pub fn blow_motion(&self, weapon: Weapon) -> gem_matter::Act {
        use gem_matter::Act;
        if weapon.info().balls > 0 || weapon == Crossbow || self.arms.casting { Act::Cast }
        else if self.arms.charged() { self.held_motion() }
        else if self.arms.special() { Act::Open }
        else if self.arms.beat == 2 { Act::Stir }
        else if self.arms.beat == 3 && matches!(weapon, Greatsword | Maul) { Act::Dive }
        else if self.arms.beat == 3 && weapon == Bill { Act::Open }
        else { Act::Attack }
    }
    pub(crate) fn points_first(&self) -> bool {
        let w = self.weapon;
        if self.arms.charged() { return charge(self.gear.like(w)).point; }
        if follow(w, self.arms.beat).is_some() { return self.arms.beat == 3 && matches!(w, Knife | Spear | Pick); }
        matches!(w, Knife | Spear | Pick) || w == Sword && self.arms.special() || w == Greatsword && (!self.arms.special() || self.arms.quick)
            || !self.arms.special() && self.found().is_some_and(|p| p.thrusts())
    }
    /// How far a held blow reaches and how wide its full cut goes, which is what gives it its force from whichever side it comes.
    pub(crate) fn held_sweep(&self) -> (f32, f32) {
        (self.working_arm().reach * CHARGE_REACH, charge(self.gear.like(self.weapon)).arc * self.handling().arc)
    }
    /// Whether it is a held blow from above.
    pub(crate) fn fells(&self) -> bool { self.arms.charged() && self.held_motion() == gem_matter::Act::Fell }
    pub(crate) fn stroke_span(&self) -> (f32, f32, i32) {
        if self.arms.charged() {
            let (reach, arc) = self.held_sweep();
            (reach, if self.fells() { FELL_ARC } else { arc }, self.working_arm().damage + charge(self.gear.like(self.weapon)).harm)
        } else if self.arms.special() {
            let (_, _, reach, arc, damage) = stroke(self.weapon);
            let shape = self.handling();
            (reach * shape.reach + self.gear.purchase_reach(self.weapon), arc * shape.arc, (damage + shape.damage).max(1))
        } else {
            let w = self.working_arm();
            let arc = if self.blow_motion(self.weapon) == gem_matter::Act::Dive { 180. } else { w.arc };
            (w.reach, arc, w.damage)
        }
    }
    pub fn swing_times(&self) -> (f32, f32) {
        if let Some(blow) = self.arms.hand_blow() { return blow.times(); }
        let w = self.working_arm();
        let (start, end) = if self.arms.charged() { return self.charged_times(); }
        else if self.arms.special() { return self.special_times(); }
        else if self.arms.quick { (w.windup * 0.5, w.recovery) }
        else { (w.windup, w.recovery) };
        (start, (end + self.draws(self.arms.beat)) * self.gear.recovery(self.weapon) - self.drawn())
    }
    /// How much of the windup of the blow this arm is at only draws the weapon back, in seconds.
    pub(crate) fn drawn(&self) -> f32 {
        if self.arms.special() || self.arms.hand_blow().is_some() { return 0.; }
        self.draws(self.arms.beat) * if self.arms.charged() { CHARGE_WIND } else if self.arms.quick { 0.5 } else { 1. }
    }
    /// How long it is from this blow to the next, in seconds, for an arm so many times as slow as a whole one.
    pub fn blow_takes(&self, slow: f32) -> f32 {
        if self.arms.heavy() || self.arms.quick || self.arms.hand_blow().is_some() { let (a, b) = self.swing_times(); return between(a, b, self.drawn(), slow); }
        self.gear.bound.takes(self.weapon, &self.working_arm(), self.drawn(), slow * self.gear.recovery(self.weapon))
    }
    /// How long the head of this stroke is on its way, in seconds: the windup without what only draws the weapon back. Links and specials have
    /// times of their own, and nothing is taken off those.
    pub(crate) fn comes_in(&self) -> f32 {
        self.swing_times().0 - self.drawn()
    }
    /// The same for a blow with full weight, a special and a plain one, whatever this arm is doing now.
    pub fn charged_times(&self) -> (f32, f32) {
        let (w, drawn) = (self.working_arm(), self.draws(self.arms.beat));
        (w.windup * CHARGE_WIND + CHARGE_SET, (w.recovery + drawn) * CHARGE_RETURN * self.gear.recovery(self.weapon) - drawn * CHARGE_WIND)
    }
    pub fn special_times(&self) -> (f32, f32) {
        let ((wind, back, ..), h) = (stroke(self.weapon), self.handling());
        (wind * h.windup, back * h.recovery * self.gear.recovery(self.weapon))
    }
    pub fn plain_times(&self) -> (f32, f32) { self.times_in(self.arms.beat) }
    pub fn crossbow_loaded(&self) -> bool {
        self.weapon == Crossbow && self.arms.draw >= 1. && self.arms.arrows > 0
    }

    pub fn crossbow_load_progress(&self) -> f32 {
        if self.weapon != Crossbow { return 0.; }
        if self.arms.load > 0. { 1. - self.arms.load / CROSSBOW_LOAD } else if self.crossbow_loaded() { 1. } else { 0. }
    }

    pub fn ether_round(&self) -> bool { matches!(self.weapon, Pistol | Blunderbuss) && self.charges == 0 && !self.arms.conserve && self.ether >= ETHER_SHOT }
    /// Whether it goes off if it is asked to now. The sights show it.
    pub fn supplied(&self) -> bool {
        match self.weapon {
            Bailiff => self.arms.loaded > 0,
            Crossbow => self.crossbow_loaded(),
            Ram => self.arms.stone && self.charges > 0,
            Caster => self.charges > 0 && self.arms.bulb().is_some(),
            _ => self.charges > 0 || self.ether_round()
        }
    }
}
impl Arms {
    pub fn heavy(&self) -> bool { matches!(self.heavy, Effort::Special | Effort::Charged) }
    pub fn hand_blow(&self) -> Option<crate::fists::Blow> {
        use crate::fists::Blow;
        match self.heavy {
            Effort::Punch | Effort::PunchRight | Effort::PunchLeft => Some(Blow::Punch),
            Effort::PowerPunch | Effort::PowerRight | Effort::PowerLeft => Some(Blow::Power),
            Effort::Shove => Some(Blow::Shove),
            _ => None,
        }
    }

    pub(crate) fn punch_hand(&self) -> Option<crate::wield::Hand> {
        use crate::wield::Hand;
        match self.heavy {
            Effort::PunchRight | Effort::PowerRight => Some(Hand::Right),
            Effort::PunchLeft | Effort::PowerLeft => Some(Hand::Left),
            _ => None,
        }
    }

    pub(crate) fn set_hand_blow(&mut self, blow: crate::fists::Blow, hand: crate::wield::Hand) {
        use crate::{fists::Blow, wield::Hand};
        self.heavy = match (blow, hand) {
            (Blow::Punch, Hand::Right) => Effort::PunchRight,
            (Blow::Power, Hand::Right) => Effort::PowerRight,
            (Blow::Punch, Hand::Left) => Effort::PunchLeft,
            (Blow::Power, Hand::Left) => Effort::PowerLeft,
            (Blow::Shove, _) => Effort::Shove,
        };
    }
    pub fn charged(&self) -> bool { self.heavy == Effort::Charged }
    pub(crate) fn special(&self) -> bool { self.heavy == Effort::Special }

    pub fn clear_grip(&mut self) {
        self.beat = 0; self.taps = 0; self.rang = false;
        self.steadied = false; self.heavy = Effort::Light; self.casting = false; self.wedged = false; self.draw = 0.; self.load = 0.; self.queued = false;
        self.counter = 0.; self.pull = false; self.quick = false; self.primed = false;
        self.drawn = Drawn::default();
    }
    /// Whether a tape counts any of it. Which way one looked when a blow was drawn says nothing until a side is chosen,
    /// so a tape from before there were sides still holds.
    pub(crate) fn counts(&self) -> bool {
        self.drawn.side != Side::Own || Arms { drawn: Drawn::default(), ..self.clone() } != Arms::default()
    }
    pub(crate) fn put_for_tape(&self, out: &mut crate::pack::Out) {
        use crate::pack::Parts;
        for (k, name) in self.names().iter().enumerate() {
            if *name != "drawn" || self.drawn.side != Side::Own { self.part(k, out); }
        }
    }
    /// A wall gives nothing back to go on from. Without this a chain is a cheaper way through every wall.
    pub(crate) fn rings(&mut self) { self.rang = true; self.taps = 0; self.queued &= self.primed; }
    pub(crate) fn bulb(&self) -> Option<usize> { let i = match self.head { 3 => 0, 7 => 1, 8 => 2, _ => return None }; (self.bulbs[i] > 0).then_some(i) }
    pub(crate) fn new_floor(&mut self) { self.clear_grip(); self.shot.clear(); self.heard = None; self.clamp = None; self.braced = None; self.held = false; self.pressed = false; }
}
impl World {
    /// How far to either side of the sights a shot may go, in degrees. The sights show the same.
    pub fn shot_strays(&self) -> f32 {
        let p = &self.player;
        let steady = p.arms.steadied || p.act != Act::Attack && self.surveyor_rest();
        if p.weapon == Surveyor && !steady { SNAP_ARC * p.handling().spread } else { p.working_arm().arc }
    }
    /// A gun with powder for it and nothing else in it clicks, and says what it is short of.
    pub(crate) fn wants_load(&mut self) {
        let (x, y, w) = (self.player.x, self.player.y, self.player.weapon);
        if w == Bailiff { self.say("Loading one. Kick to stop."); return self.reload_pair(); }
        self.player.ready_at = self.time + CLICK;
        self.emit(Ev::DryFire, x, y, 0.);
        self.noise(x, y, crate::tuning::noise::WALK, true);
        self.say(if w == Ram { "No stone in the Ram." } else { "No full bulb in the Clerk." });
    }
    pub fn surveyor_rest(&self) -> bool {
        let p = &self.player;
        if p.weapon != Surveyor || p.moving || p.vx.hypotenuse(p.vy) > STAND { return false; }
        if !p.lamp_up && p.gear.shield.is_some() && (p.gear.raise >= 1. || p.arms.steadied) { return true; }
        self.floor.things.iter().any(|t| {
            use crate::map::ThingKind::*;
            let (dx, dy) = (t.x - p.x, t.y - p.y);
            !t.gone && matches!(t.kind, Table | Crate | Anvil | Barrel) && dx.hypotenuse(dy) < BRACE
                && dx * p.face.cosine() + dy * p.face.sine() > 0. && (self.floor.foot_of(t) - p.z).abs() < WIDE
                && crate::nav::clear(&self.floor, p.x, p.y, t.x, t.y, false)
        })
    }
    pub fn shafts(&self) -> &[Shaft] { &self.player.arms.shot }
    pub(crate) fn reload_pair(&mut self) {
        let p = &mut self.player;
        if p.weapon != Bailiff || p.arms.loaded >= 2 || p.charges < 1 || p.ready_at > self.time || p.arms.load > 0. { return self.say("Take the Bailiff in hand with powder and an empty chamber."); }
        p.arms.load = LOAD * p.handling().recovery;
        p.gear.loads_until = self.time + p.arms.load;
    }
    fn crossbow_hands(&mut self, mut input: Input, pressed: bool) -> Input {
        input.attack = false;
        input.heavy = false;
        let p = &mut self.player;
        if input.kick || input.next || input.prev || input.bag || input.slot != 0 || input.drop_key {
            if p.arms.load > 0. {
                p.arms.load = 0.;
                p.gear.loads_until = self.time;
            }
        } else if p.arms.load > 0. {
            p.arms.load = (p.arms.load - DT).larger(0.);
            // The bolt on the rail is part of the pouch count until it leaves the weapon.
            if p.arms.load == 0. && p.arms.arrows > 0 {
                p.arms.draw = 1.;
                let (x, y) = (p.x, p.y);
                self.emit(Ev::BowDraws, x, y, 1.);
            }
        } else if pressed && !input.use_ && self.time >= p.ready_at && matches!(p.act, Act::Idle | Act::Walk | Act::Run) {
            if p.crossbow_loaded() {
                input.attack = true;
            } else if p.arms.arrows > 0 {
                p.arms.load = CROSSBOW_LOAD;
                p.gear.loads_until = self.time + CROSSBOW_LOAD;
                let (x, y) = (p.x, p.y);
                self.emit(Ev::BowDraws, x, y, 3.);
            } else {
                p.ready_at = self.time + CLICK;
                self.say("No bolts. Cut shafts or recover one.");
            }
        }
        input
    }

    pub(crate) fn hands(&mut self, input: &Input) -> Input {
        let mut i = *input;
        self.shafts_step();
        if self.player.unarmed() {
            if i.bench != 0 { self.work_arms(i.bench); }
            return i;
        }
        if self.player.visible_weapon_in(self.player.weapon_hand()).is_none() {
            (i.attack, i.heavy) = (false, false);
            let counter = if matches!(self.player.act, Act::Hurt | Act::Dead) { 0. } else { self.player.arms.counter };
            self.player.arms.clear_grip();
            (self.player.arms.counter, self.player.arms.pressed) = (counter, false);
            if i.bench != 0 { self.work_arms(i.bench); }
            return i;
        }
        if self.player.arms.steadied && (self.player.act != Act::Attack || !self.surveyor_rest()) { self.player.arms.steadied = false; }
        let p = &mut self.player;
        let (heavy, mut fresh) = (i.heavy && !p.arms.held, i.attack && !p.arms.pressed);
        (p.arms.held, p.arms.pressed) = (i.heavy || i.combat && !i.attack, i.attack);
        if p.act == Act::Hurt || p.act == Act::Dead { p.arms.clear_grip(); return i; }
        // The hand can come back before the weight has passed the shoulder.
        if i.kick && p.act == Act::Attack && p.arms.heavy() && !self.sim.struck && p.act_t < p.swing_times().0 * BACK_OUT {
            p.act = Act::Idle; p.arms.clear_grip();
            p.ready_at = self.time + RECOVER; p.kick_at = p.kick_at.larger(p.ready_at);
            p.gear.loads_until = p.ready_at;
            i.kick = false; i.attack = false;
            return i;
        }
        if i.bench != 0 {
            if i.bench == 5 && p.weapon == Staff && p.craft.spell.carrier != crate::powers::Carrier::Impact { fresh = true; }
            else { self.work_arms(i.bench); }
        }
        let p = &mut self.player;
        if p.weapon == Crossbow {
            return self.crossbow_hands(i, fresh || heavy);
        }
        if p.arms.load > 0. {
            if i.kick || i.next || i.prev || fresh && p.arms.loaded > 0 { p.arms.load = 0.; p.gear.loads_until = self.time; }
            else {
                p.arms.load = (p.arms.load - DT).larger(0.);
                if p.arms.load == 0. && p.charges > 0 && p.arms.loaded < 2 { p.charges -= 1; p.arms.loaded += 1; let (x, y) = (p.x, p.y); self.emit(Ev::Draw, x, y, Bailiff as usize as f32); }
                i.attack = false; return i;
            }
        }
        let p = &mut self.player;
        let ready = !matches!(p.act, Act::Attack | Act::Kick | Act::Hurt) && self.time >= p.ready_at;
        if p.arms.wedged && (fresh || i.kick) {
            if ready { self.turn_piece(i.kick); }
            i.kick = false; i.attack = false; return i;
        }
        if p.weapon == Bow {
            i.attack = false;
            let pulling = input.attack || input.heavy;
            // Keep a let-down cancelled while the draw button is still held.
            if !pulling { p.arms.queued = false; }
            let cancel = i.kick || i.next || i.prev || i.use_ || i.bag || i.slot != 0 || i.drop_key;
            if p.act != Act::Attack && p.arms.draw > 0. && cancel {
                (p.arms.draw, p.arms.queued) = (0., pulling);
                p.gear.loads_until = self.time;
                i.kick = false;
            } else if ready && !cancel && !p.arms.queued {
                if pulling && p.arms.arrows == 0 {
                    (p.arms.draw, p.arms.queued) = (0., true);
                    self.say(shafts::NO_SHAFTS);
                } else if pulling {
                    p.arms.draw = (p.arms.draw + DT / (DRAW * p.handling().windup)).smaller(1.);
                    p.gear.loads_until = self.time + BUSY;
                } else if p.arms.draw > 0. { i.attack = true; }
            }
        } else {
            if matches!(p.weapon, Bailiff | Ram | Caster | Surveyor | Pistol | Blunderbuss | Staff) { i.attack = fresh; }
            // Count press edges, never held frames. A quick triple click can pay for two returns.
            let chain = follow(p.weapon, 2).is_some();
            if p.act != Act::Attack && self.time > p.ready_at + LINK { p.arms.beat = 0; p.arms.taps = 0; }
            if i.kick || heavy || i.next || i.prev { p.arms.taps = 0; }
            let link = chain && matches!(p.arms.beat, 1 | 2) && !p.arms.rang && !i.kick && !heavy && !p.arms.primed;
            if link && fresh && !ready {
                p.arms.taps = (p.arms.taps + 1).smaller(3 - p.arms.beat);
            } else if !ready && (fresh && !p.arms.rang || heavy) && p.ready_at - self.time <= BUFFER && p.ready_at >= self.time { p.arms.queued = true; p.arms.primed = heavy; }
            if ready {
                let hard = heavy || p.arms.queued && p.arms.primed;
                let clicked = fresh || p.arms.queued;
                let next = link && (clicked || p.arms.taps > 0) && !hard;
                i.attack |= hard || p.arms.queued || next;
                p.arms.primed = false;
                p.arms.queued = false;
                p.arms.heavy = if hard && i.combat && input.attack { Effort::Charged } else if hard { Effort::Special } else { Effort::Light };
                if p.act != Act::Charge && p.arms.heavy != Effort::Charged { p.arms.drawn = Drawn::default(); }
                if i.attack {
                    p.arms.rang = false;
                    p.arms.beat = if next { p.arms.beat + 1 } else if chain && clicked && !hard { 1 } else { 0 };
                    p.arms.taps = if next { (p.arms.taps + fresh as u8).saturating_sub(1).smaller(3 - p.arms.beat) } else { 0 };
                }
                p.arms.quick = !next && fresh && !matches!(p.weapon, Bailiff | Ram | Caster | Surveyor | Pistol | Blunderbuss | Staff) && !hard && i.attack && p.arms.counter > self.time;
                if p.arms.quick { p.arms.counter = 0.; }
                p.arms.casting = p.weapon == Staff && !hard && i.attack;
                if p.weapon == Staff && self.planted_staff().is_some() && i.attack { i.attack = false; self.say("Take the planted staff up first."); }
            }
        }
        i
    }
}
impl Arms {
    pub(crate) fn carried(&self) -> String {
        [self.kit, self.head, self.arrows, self.loaded, self.stone as u8, self.conserve as u8, self.device, self.lining, self.bulbs[0], self.bulbs[1], self.bulbs[2]].map(|n| n.to_string()).join(",")
    }
    pub(crate) fn read(s: &str) -> Option<Self> {
        let v = s.split(',').map(str::parse::<u8>).collect::<Result<Vec<_>, _>>().ok()?;
        let [kit, head, arrows, loaded, stone, keep, device, lining, water, bile, balm] = v[..] else { return None };
        if kit != 0 && !(20..=30).contains(&kit) || head >= 9 || loaded > 2 || stone > 1 || keep > 1 || device >= 8 || lining > outfit::ROOT { return None; }
        Some(Self { kit, head, arrows, loaded, stone: stone != 0, conserve: keep != 0, device, lining, bulbs: [water, bile, balm], ..Default::default() })
    }
    pub(crate) fn left(&mut self, now: Self) {
        self.arrows = self.arrows.smaller(now.arrows);
        self.loaded = self.loaded.smaller(now.loaded);
        self.stone &= now.stone;
        for (a, b) in self.bulbs.iter_mut().zip(now.bulbs) { *a = (*a).smaller(b); }
    }
}
impl Player {
    pub(crate) fn arms_sane(&self, tiles: usize, things: usize) -> bool {
        let a = &self.arms;
        a.beat <= 3 && a.taps <= 2 && a.beat + a.taps <= 3 && (a.beat != 0 || a.taps == 0)
            && (a.beat == 0 || follow(self.weapon, 2).is_some()) && self.loot.sane(&self.weapons) && (a.kit == 0 || (20..=30).contains(&a.kit)) && a.head < 9 && a.device < 8 && a.lining <= outfit::ROOT && a.loaded <= 2
            && (0..=crate::tuning::CHARGES_MAX - a.loaded as i32).contains(&self.charges)
            && (0. ..=1.).contains(&a.draw) && (0. ..=LOAD * 2.).contains(&a.load) && a.counter.is_finite()
            && a.clamp.is_none_or(|i| i < things) && a.braced.is_none_or(|i| i < tiles)
            && a.heard.is_none_or(|(x, y)| x.is_finite() && y.is_finite())
            && a.shot.len() <= SHAFTS && a.shot.iter().all(Shaft::sane)
    }
}

impl Shaft {
    pub(crate) fn sane(&self) -> bool {
        self.head <= shafts::BOLT && (1..=4).contains(&self.damage)
            && (0. ..=Crossbow.info().reach * 2.).contains(&self.left)
            && self.at.len().is_finite() && self.v.len() <= BOLT_SPEED * 2. && self.rune.is_none_or(|r| r.face.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A weapon is drawn back as long as its weight takes, and the game is no harder for it: from one blow to the next, plain, quick or with full weight,
    /// it is as long as it was when nothing was drawn back, with a stone edge on it and with hurt arms as well.
    #[test]
    fn what_a_weapon_takes_to_be_drawn_back_is_gone_from_its_recovery() {
        // Windup and recovery of 2.1.10.
        for (a, wind, back) in [(Sword, 0.14, 0.5), (Greatsword, 0.2, 0.55), (Maul, 0.24, 0.58), (Axe, 0.32, 0.95)] {
            let mut w = World::lab(7);
            if !w.player.weapons.contains(&a) { w.player.weapons.push(a); }
            w.player.weapon = a;
            for slow in [1., 1.4] { for heft in [1., 1.2, 0.9] {
                let i = a.info();
                let (is, was) = (between(i.windup, i.recovery, drawn_back(a), slow * heft), wind + back * slow * heft);
                assert!((is - was).abs() < 1e-4, "{a:?}, {slow} times as slow with an edge of {heft}: {is}, and it was {was}");
            } }
            for slow in [1., 1.4] { for (how, quick, was) in [(Effort::Light, false, wind + back * slow), (Effort::Light, true, wind * 0.5 + back * slow),
                (Effort::Charged, false, wind * CHARGE_WIND + CHARGE_SET + back * CHARGE_RETURN * slow)] {
                (w.player.arms.heavy, w.player.arms.quick) = (how, quick);
                let is = w.player.blow_takes(slow);
                assert!((is - was).abs() < 1e-3, "{a:?}, quick {quick}, {how:?}, {slow} times as slow: {is}, and it was {was}");
                assert!(w.player.swing_times().1 > 0.2, "{a:?} is hardly recovered from");
            } }
            // And the hands are as soon free for a kick, a run or a door, but for the two steps a maul takes to be through.
            (w.player.arms.heavy, w.player.arms.beat) = (Effort::Light, 0);
            for (quick, wind) in [(false, wind), (true, wind * 0.5)] {
                w.player.arms.quick = quick;
                let (is, was) = (w.player.attack_pose_time(), wind + 0.2);
                assert!((-1e-4..0.04).contains(&(is - was)), "{a:?}, quick {quick}: busy for {is}, and it was {was}");
            }
        }
    }
}
