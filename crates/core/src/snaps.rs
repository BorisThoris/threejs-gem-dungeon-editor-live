//! What is held breaks. A blade that is iron from the hand up snaps on something as hard as itself, once it is notched from end
//! to end, and sooner if a bath has made it hard (`temper`). A head on a haft is thick enough to hold, and there it is the haft that goes:
//! under a burning head it chars until the head comes off. Whoever has it goes on with what is left. And iron from
//! the hand to the point carries a charge back up.
//!
//! None of it knows a weapon by name: it asks what the thing is made of, along its length.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::blows::arm;
use crate::data::Weapon;
use crate::ether::Body;
use crate::gear::{Gear, turns, ironwork::Fitting};
use crate::lost::Lost;
use crate::state::*;
use crate::tuning::snaps::*;
use crate::tuning::gear::NICKS;
use crate::tuning::DT;
use gem_matter::bank::{fibrous, leads};
use gem_matter::{Act, Figure, Part, Stuff, V, Zone, plan, pose};
use std::sync::OnceLock;

/// What has become of a weapon besides its edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blade { pub broke: Broke, /// How far through its haft is burnt, 0 to 1.
    pub char: f32 }
crate::pack::pack!(Blade { broke, char });
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Broke { #[default] No, /// A stump of the blade is left.
    Snapped, /// The haft is, and no head.
    Headless }
crate::pack::pack_enum!(Broke { No, Snapped, Headless });

/// A thing one holds, along its length.
pub struct Length { /// Where each place is, from the butt at 0 to the tip at 1; below 0 is no part of it.
    pub at: Vec<f32>, /// Where its iron begins and ends, and where the hand does.
    iron: (f32, f32), fist: f32, haft: bool }
pub fn length(f: Figure) -> &'static Length {
    static ALL: [OnceLock<Length>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    ALL[f as usize].get_or_init(|| {
        let p = plan(f);
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let spot = |i: usize| parts[p.slots[i].part as usize].put(p.slots[i].at);
        let any = p.slots.iter().any(|s| s.zone == Zone::Held);
        let of: Vec<usize> = (0..p.slots.len()).filter(|i| !any || p.slots[*i].zone == Zone::Held).collect();
        let mean = |of: &mut dyn Iterator<Item = usize>| { let (s, n) = of.fold((V::default(), 0.), |a, i| (a.0 + spot(i), a.1 + 1.)); s * (1. / Alike::larger(n, 1.)) };
        let far = |from: V| of.iter().map(|i| spot(*i)).max_by(|a, b| (*a - from).len().against(&(*b - from).len())).unwrap_or_default();
        let a = far(mean(&mut of.iter().copied()));
        let b = far(a);
        // The end where most of the iron is.
        let head = mean(&mut of.iter().copied().filter(|i| turns(p.slots[*i].stuff)));
        let (butt, tip) = if (head - a).len() < (head - b).len() { (b, a) } else { (a, b) };
        let (d, long) = ((tip - butt).norm(), (tip - butt).len().larger(0.01));
        let h = |i: usize| (spot(i) - butt).dot(d) / long;
        let mut at = vec![-1.; p.slots.len()];
        for i in &of { at[*i] = h(*i).larger(0.); }
        // A knob at the butt is not its head.
        let mut iron: Vec<f32> = of.iter().filter(|i| turns(p.slots[**i].stuff) && at[**i] > 0.25).map(|i| at[*i]).collect();
        iron.sort_by(Same::against);
        let pick = |k: f32| iron.get(((iron.len() as f32 - 1.) * k).larger(0.) as usize).copied().unwrap_or(1.);
        let fist = (0..p.slots.len()).filter(|i| p.slots[*i].zone == Zone::ArmR).filter(|i| { let r = spot(*i) - butt; (r - d * r.dot(d)).len() < 0.13 }).map(h).filter(|h| (0. ..0.6).contains(h)).fold(0., Alike::larger);
        let wood = of.iter().filter(|i| fibrous(p.slots[**i].stuff)).count();
        Length { at, iron: (pick(0.03), pick(1.)), fist, haft: wood * 10 > of.len() }
    })
}
impl Length {
    /// How much of its length is there once it is broken.
    fn ends(&self, b: Broke) -> f32 { match b { Broke::No => 2., Broke::Snapped => self.iron.0 + (self.iron.1 - self.iron.0) * STUMP, Broke::Headless => self.iron.0 - 0.01 } }
    pub fn keeps(&self, b: Broke, i: usize) -> bool { self.at[i] < self.ends(b) }
}
/// Whether a charge at the end of a thing gets to the hand: there has to be something that leads all the way. `held` says what
/// is in a place.
pub fn climbs(f: Figure, held: impl Fn(usize) -> Option<Stuff>) -> bool {
    let l = length(f);
    runs_up(&l.at, l.fist, held)
}
/// The same of anything held at `fist`, whose places are `at` along it.
pub(crate) fn runs_up(at: &[f32], fist: f32, held: impl Fn(usize) -> Option<Stuff>) -> bool {
    led(at, fist, held) >= WHOLE_WAY
}
/// Of the way from the hand to the end that is left, how many tenths have something in them that leads.
fn led(at: &[f32], fist: f32, held: impl Fn(usize) -> Option<Stuff>) -> usize {
    let top = (0..at.len()).filter(|i| at[*i] >= 0. && held(*i).is_some()).map(|i| at[i]).fold(0., Alike::larger);
    if top <= fist + 0.05 { return 0; }
    let mut way = [false; 10];
    for (i, h) in at.iter().enumerate().filter(|(_, h)| **h >= fist) { if held(i).is_some_and(leads) { way[(((h - fist) / (top - fist) * 10.) as usize).min(9)] = true; } }
    way.iter().filter(|w| **w).count()
}
/// With so many tenths of it the way is whole: a charge jumps the one that is missing.
const WHOLE_WAY: usize = 9;

impl Gear {
    /// What of a weapon is still on it, by the places of the arm that holds it.
    pub fn there(&self, w: Weapon, i: usize) -> bool { length(arm(w)).keeps(self.blades[w as usize].broke, i) }
    /// Changes when it would look different.
    pub fn look_of(&self, w: Weapon) -> u32 { let b = &self.blades[w as usize]; b.broke as u32 | ((b.char * 12.) as u32) << 2 }
    /// What more it takes to make every weapon whole, in ether; 0 if they are.
    pub(crate) fn breaks_cost(&self, weapons: &[Weapon]) -> f32 { weapons.iter().map(|w| &self.blades[*w as usize]).map(|b| if b.broke != Broke::No { WHOLE_ETHER } else if b.char >= CHAR_MENDS { b.char * CHAR_ETHER } else { 0. }).sum() }
    pub(crate) fn blades_text(&self) -> String {
        let crossbow = Weapon::Crossbow as usize;
        let n = if self.blades[crossbow] == Blade::default() && self.fittings[crossbow] == Fitting::Bare {
            crate::arms_slots::LEGACY
        } else { Weapon::ALL.len() };
        self.blades.iter().zip(self.fittings).take(n).map(|(b, fit)| {
            let mut line = format!("{}:{}", b.broke as u8, b.char);
            if fit != Fitting::Bare { line.push_str(&format!(":{}", fit as u8)); }
            line
        }).collect::<Vec<_>>().join(",")
    }
    /// Whatever makes no sense is whole.
    pub(crate) fn blades_from(&mut self, s: &str) {
        for (i, (b, s)) in self.blades.iter_mut().zip(s.split(',')).enumerate() {
            let mut f = s.split(':');
            let broke = match f.next() { Some("1") => Broke::Snapped, Some("2") => Broke::Headless, _ => Broke::No };
            let char = f.next().and_then(|n| n.parse().ok()).filter(|n: &f32| n.is_finite()).unwrap_or(0.).clamp(0., 1.);
            *b = Blade { broke, char };
            self.fittings[i] = if broke == Broke::No { Fitting::read(Weapon::ALL[i], f.next()) } else { Fitting::Bare };
        }
        // A gun does not break, and only wood burns through. What was found is asked itself, once it is there: `Gear::piece_from`.
        for &w in Weapon::ALL.iter().filter(|w| **w != Weapon::Found) { let b = &mut self.blades[w as usize]; if *b == Blade::default() { continue; } if w.info().balls > 0 { *b = Blade::default(); } else if !length(arm(w)).haft && (b.broke == Broke::Headless || b.char > 0.) { *b = Blade::default(); } else if length(arm(w)).haft && b.broke == Broke::Snapped { *b = Blade::default(); } }
        self.blades[Weapon::Found as usize].broke = Broke::No;
    }
}
impl Player {
    /// Whether a head on wood is in hand, or only the wood: that burns, and does not snap.
    pub(crate) fn hafted(&self) -> bool { self.found().map_or_else(|| length(arm(self.weapon)).haft, |p| p.hafted()) }
    /// Whether there is iron on it to be notched or bound to.
    pub(crate) fn edged(&self) -> bool {
        if let Some(p) = self.found() { return p.edged(); }
        let w = self.weapon;
        w.info().balls == 0 && plan(arm(w)).slots.iter().enumerate().any(|(i, s)| s.zone == Zone::Held && s.stuff == Stuff::Iron && self.gear.there(w, i))
    }
}
/// The same weapon, seen in the hand.
pub(crate) fn mar(b: &mut Body, f: Figure, w: Weapon, g: &Gear) {
    let (l, p, of) = (length(f), plan(f), &g.blades[w as usize]);
    for (i, s) in p.slots.iter().enumerate().filter(|(i, _)| l.at[*i] >= 0.) {
        if !l.keeps(of.broke, i) { b.drop(s, i); continue; }
        if of.char <= 0. || !fibrous(s.stuff) { continue; }
        // Black from the head down.
        let k = (of.char * 1.5 - (l.iron.0 - l.at[i]).larger(0.) * 2.2).clamp(0., 0.88);
        b.skin[i].rgb = s.rgb.map(|c| (c as f32 * (1. - k)) as u8);
    }
}

impl World {
    /// The reach and the harm of the weapon in the player's hand, broken as it is.
    pub(crate) fn with_what_is_left(&self, reach: f32, damage: i32) -> (f32, i32) {
        let (w, g) = (self.player.weapon, &self.player.gear);
        let broke = g.blades[w as usize].broke;
        if broke == Broke::No { return (reach, damage); }
        let (l, p) = (length(arm(w)), plan(arm(w)));
        let weight = |all: bool| gem_matter::arms::force(p, |i| (l.at[i] >= 0. && (all || l.keeps(broke, i))).then(|| p.slots[i].stuff), false).map_or(0., |f| f.weight);
        let k = (weight(false) / weight(true).larger(1e-6)).clamp(0., 1.);
        (reach * (1. - SHORTER * (1. - l.ends(broke).clamp(0., 1.))), ((damage as f32 * k.sqrt()).round() as i32).max(1))
    }
    /// A blow has been taken off the edge, which had `had` notches and is `dull` now: `met` says how much of what it found was as
    /// hard as it is, and `far` how far off that was. Whether it was one too many.
    pub(crate) fn blade_gives(&mut self, w: Weapon, had: u32, met: f32, far: f32) -> bool {
        let g = &self.player.gear;
        let (b, bears) = (g.blades[w as usize], g.bears(w));
        let full = had >= bears && (bears < NICKS || g.dull[w as usize] >= 1.);
        if b.broke != Broke::No || w.info().balls > 0 || self.player.hafted() || !self.player.edged() { return false; }
        if met >= HARD && full {
            if w == Weapon::Found { self.found_snaps(far); } else { self.breaks_off(w, Broke::Snapped, far); }
            self.say(if bears < NICKS { "The bath had made it hard, and too hard to give. It snaps." } else { "The blade snaps. What is left of it will still cut." });
            return true;
        }
        if had < bears && g.nicks(w) >= bears { self.say(if bears < NICKS { "It is hard, and has as many notches as hard iron bears. It will not take many more knocks on iron." } else { "It is notched from end to end. It will not take many more knocks on iron." }); }
        false
    }
    /// The far end of a weapon comes off, and lies there.
    fn breaks_off(&mut self, w: Weapon, broke: Broke, far: f32) {
        // Its notches are all along it, and those of the end that goes go with it.
        let (temper, dull) = (self.player.gear.temper(w), self.player.gear.dull[w as usize]);
        let wear = crate::takes::Wear { dull: if broke == Broke::Snapped { dull * (1. - STUMP) } else { dull }, temper, ..Default::default() };
        self.player.gear.blades[w as usize] = Blade { broke, ..Default::default() };
        self.lose_fitting(w);
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let (x, y) = self.home(x + a.cosine() * far, y + a.sine() * far, 1., (x, y));
        let f = w.figure();
        let (l, p) = (length(f), plan(f));
        let mut body = Body::of(f, true, 0);
        for (i, s) in p.slots.iter().enumerate() { if l.keeps(broke, i) || l.at[i] < 0. { body.drop(s, i); } }
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let ring = crate::bulk::Bulk::of_figure(f, Some(&body));
        if let Some(r) = ring { self.rung.tell(Ev::Snaps, x, y, r); }
        self.throws_piece(f, body, parts, V(x, y, 1.), (a.cosine() * 0.8 - a.sine(), a.sine() * 0.8 + a.cosine()), Some(wear));
        self.events.push(Event { kind: Ev::Snaps, x, y, h: 1., n: l.ends(broke).clamp(0., 1.), ..Default::default() });
        self.noise(x, y, crate::tuning::noise::HIT, true);
    }
    /// Something that has broken off, from where its parts are to `to`.
    pub(crate) fn throws_piece(&mut self, figure: Figure, body: Body, mut parts: Vec<Part>, to: V, v: (f32, f32), wear: Option<crate::takes::Wear>) {
        let (sum, n) = body.skin.iter().zip(&plan(figure).slots).filter(|(s, _)| s.held).fold((V::default(), 0.), |a, (_, s)| (a.0 + parts[s.part as usize].put(s.at), a.1 + 1.));
        if n == 0. { return; }
        let shift = to - sum * (1. / n);
        for q in &mut parts { q.at = q.at + shift; }
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        self.lost.push(Lost { id, figure, body, parts, at: to, v: V(v.0, v.1, 2.2), spin: V(3., 4., 2.), rests: false, t: 0., owner: u32::MAX, suit: None, shard: None, wear: wear.map(Box::new), limp: None });
    }

    /// A creature's weapon has just struck something, `sim.rung` of it as hard as itself. What was brittle breaks there.
    pub(crate) fn weapon_gives(&mut self, m: &mut Mob) {
        let met = std::mem::take(&mut self.sim.rung);
        if met < HARD || m.wits.by != crate::minds::Move::Blow || m.disarmed() || m.body.skin.is_empty() { return; }
        let f = m.figure();
        let (l, p) = (length(f), plan(f));
        if l.haft { return; }
        let iron = |i: &usize| l.at[*i] >= 0. && m.body.skin[*i].held && turns(m.body.skin[*i].stuff);
        let (all, frail) = (0..p.slots.len()).filter(iron).fold((0, 0), |n, i| (n.0 + 1, n.1 + (m.body.skin[i].frail > 0) as u32));
        if all == 0 || (frail as f32) < all as f32 * FRAIL { return; }
        let off: Vec<usize> = (0..p.slots.len()).filter(|i| l.at[*i] >= 0. && p.slots[*i].zone == Zone::Held && m.body.skin[*i].held && !l.keeps(Broke::Snapped, *i)).collect();
        if off.len() < 12 { return; }
        let mut parts = vec![];
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut parts, &mut self.sim.spare);
        let mut body = Body::of(f, false, 0);
        for i in &off { let s = m.body.drop(&p.slots[*i], *i); body.put(p, *i, s); }
        let sum = off.iter().fold(V::default(), |a, i| a + parts[p.slots[*i].part as usize].put(p.slots[*i].at)) * (1. / off.len() as f32);
        let (x, y) = self.home(sum.0, sum.1, sum.2, (m.x, m.y));
        let ring = crate::bulk::Bulk::of_figure(f, Some(&body));
        if let Some(r) = ring { self.rung.tell(Ev::Snaps, x, y, r); }
        self.throws_piece(f, body, parts, V(x, y, sum.2.larger(0.2)), (0.6, 0.4), None);
        self.events.push(Event { kind: Ev::Snaps, x, y, h: sum.2, n: l.ends(Broke::Snapped).clamp(0., 1.), mob: Some(m.kind), ..Default::default() });
    }

    // ------------------------------------------------------------ hafts
    /// Fire on the head goes on into what carries it.
    pub(crate) fn hafts_step(&mut self) {
        // Whoever stands in it with iron in the hand has it a second time; on a wooden haft it is over with the flash.
        if self.time < self.sim.live.0 && self.time >= self.player.safe_until && self.live(self.player.x, self.player.y) && self.hand_leads() {
            let (x, y) = (self.player.x, self.player.y);
            self.sear("a charge in the wet, up the iron in your hand", x, y);
            self.sim.live.0 = self.time;
        }
        let w = self.player.weapon;
        if self.player.blade_lit_until <= self.time || w.info().balls > 0 || !self.player.hafted() { return; }
        let b = &mut self.player.gear.blades[w as usize];
        if b.broke == Broke::Headless { self.player.blade_lit_until = 0.; return; }
        let was = b.char;
        b.char = (was + DT / HAFT_BURNS).smaller(1.);
        if b.char >= 1. {
            self.player.blade_lit_until = 0.;
            let head = w != Weapon::Found || self.player.edged();
            if w == Weapon::Found { self.found_burns(); } else { self.breaks_off(w, Broke::Headless, 0.6); }
            self.say(if head { "The haft has burnt through. The head of it is on the floor." } else { "It has burnt through." });
        } else if was < 0.5 && b.char >= 0.5 { self.say("The haft is charring under the head. Put it out in water, or take another blade."); }
    }

    // ------------------------------------------------------------ charge
    /// Whether what the player has in their hand would bring a charge to it.
    pub fn hand_leads(&self) -> bool {
        if let Some(p) = self.player.found() { return p.leads(); }
        climbs(arm(self.player.weapon), |i| self.in_place(i))
    }
    /// What is in a place of the weapon in the player's hand, if that is still on it: where the pattern has iron, what it was made of.
    fn in_place(&self, i: usize) -> Option<Stuff> {
        let (p, w) = (&self.player, self.player.weapon);
        let s = &plan(arm(w)).slots[i];
        if s.zone != Zone::Held || !p.gear.there(w, i) { return None; }
        Some(if s.stuff == Stuff::Iron { p.loot.get(w).map_or(s.stuff, |m| m.material()) } else { s.stuff })
    }
    /// How much of the way from the grip to the place that strikes carries an inscription, 0 to 1. A staff, a bow and a crossbow have
    /// their inlay as a thread of metal along all of it, and out of a barrel the powder carries it.
    pub(crate) fn rune_way(&self) -> f32 {
        let w = self.player.weapon;
        if w == Weapon::Staff || w.uses_shafts() || w.info().balls > 0 { return 1.; }
        let (l, slots) = (length(arm(w)), &plan(arm(w)).slots);
        // It is on what was forged to strike. A ring on the wood or a guard at the hand leads to nothing where that is gone, or is of stone.
        let strikes = |i: usize| l.at[i] >= l.fist && slots[i].stuff == Stuff::Iron && self.in_place(i).is_some_and(leads);
        let headless = self.player.gear.blades[w as usize].broke == Broke::Headless;
        if headless || w != Weapon::Found && !(0..l.at.len()).any(strikes) { return 0.; }
        let n = led(&l.at, l.fist, |i| self.in_place(i));
        if n >= WHOLE_WAY { 1. } else { n as f32 / 10. }
    }
    /// What an inscription is stopped by on that way: whatever does not lead, nearest the end.
    pub(crate) fn rune_stops(&self) -> Option<Stuff> {
        let l = length(arm(self.player.weapon));
        (0..l.at.len()).filter(|i| l.at[*i] >= l.fist).filter_map(|i| Some((l.at[i], self.in_place(i).filter(|s| !leads(*s))?))).max_by(|a, b| a.0.against(&b.0)).map(|a| a.1)
    }
    /// Whether there is a charge in what lies on the floor here.
    pub fn live(&self, x: f32, y: f32) -> bool { self.time < self.sim.live.0 && self.sim.live.1.contains(&self.pools.cell(x, y)) }
    /// The player has struck somebody. If they stand in a charge it comes up the iron.
    pub(crate) fn charge_climbs(&mut self, m: &Mob) { if m.h < 0.4 && self.live(m.x, m.y) && self.hand_leads() { self.sear("a charge, up the iron in your hand", m.x, m.y); } }
    /// And the other way about.
    pub(crate) fn charge_climbs_to(&mut self, m: &mut Mob) {
        if m.disarmed() || !self.live(self.player.x, self.player.y) || !m.hand_leads() { return; }
        let a = (m.y - self.player.y).arctangent2(m.x - self.player.x);
        self.wound(m, crate::tuning::wet::ARC_HURTS, a, 0.1, crate::ether::Cut::None);
    }
}
impl Mob {
    /// Whether what it has in its hand would bring a charge to it.
    pub fn hand_leads(&self) -> bool {
        let f = self.figure();
        let p = plan(f);
        p.slots.iter().any(|s| s.zone == Zone::Held) && climbs(f, |i| if p.slots[i].zone != Zone::Held { None } else { match self.body.skin.get(i) { Some(s) => s.held.then_some(s.stuff), None => Some(p.slots[i].stuff) } })
    }
}
