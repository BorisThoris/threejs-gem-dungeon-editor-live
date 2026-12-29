//! Weapons taken up again: a hilt, a haft, a head or a blade that lies about, whoever's it was. What is in the hand is that very
//! body, grain for grain, and all it does comes out of it: how far it reaches is how long it is, how slowly it comes back is
//! how much of it is how far out, and its bite is its shape (`gem_matter::arms`). Its notches, its char, its temper and
//! what is bound to it go with it to the floor and up again (`Wear`).
//!
//! In the hand it has the last place in `Weapon`, so whatever is kept for every weapon is kept for it too. There is one at a time.

pub mod wrought;

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::craft::{Coat, Edge};
use crate::data::{Weapon, WeaponInfo};
use crate::ether::Body;
use crate::gear::{Gear, ironwork::Fitting, turns};
use crate::glands::full_of;
use crate::lost::Lost;
use crate::pack::{In, Out, Pack, Shape};
use crate::sim::angle_gap;
use crate::snaps::{Blade, length};
use crate::state::*;
use crate::tuning::contact::NEARER;
use crate::tuning::snaps::{FRAIL, STUMP};
use crate::tuning::takes::*;
use crate::tuning::{EYE_H, USE_REACH};
use gem_matter::arms::{Force, force};
use gem_matter::bank::{ALIGHT, fibrous};
use gem_matter::temper::{Temper, quenched};
use gem_matter::{Act, Figure, Part, Plan, R, Stuff, V, Zone, plan, pose};

const FOUND: usize = Weapon::Found as usize;

/// What use has done to a weapon that its grains do not show.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Wear { pub dull: f32, pub blade: Blade, pub temper: Temper, pub edge: Option<Edge>, pub coat: Option<Coat>, /// Whether it was laid there, and did not fall or break off.
    pub laid: bool, pub made: Option<crate::make::Make>, pub(crate) arm: Option<(Weapon, Fitting)>, pub(crate) arrow: Option<crate::arsenal::shafts::Lodged> }

// Tape checksums use the debug spelling of loose wear. Keep it for weapons from older runs.
impl std::fmt::Debug for Wear {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut wear = out.debug_struct("Wear");
        wear.field("dull", &self.dull).field("blade", &self.blade).field("temper", &self.temper)
            .field("edge", &self.edge).field("coat", &self.coat).field("laid", &self.laid).field("made", &self.made);
        if let Some(arm) = self.arm { wear.field("arm", &arm); }
        if let Some(arrow) = self.arrow { wear.field("arrow", &arrow); }
        wear.finish()
    }
}

impl Pack for Wear {
    fn put(&self, o: &mut Out) {
        self.dull.put(o);
        self.blade.put(o);
        self.temper.put(o);
        self.edge.put(o);
        self.coat.put(o);
        self.laid.put(o);
        // Tags 0 and 1 still encode the old optional forge mark.
        if let Some(arm) = self.arm {
            o.byte(2);
            arm.put(o);
            self.made.put(o);
        } else if let Some(arrow) = self.arrow {
            o.byte(3);
            arrow.put(o);
        } else {
            self.made.put(o);
        }
    }
    fn get(i: &mut In) -> Option<Self> {
        let (dull, blade, temper, edge) = Pack::get(i)?;
        let (coat, laid) = Pack::get(i)?;
        let (arm, made, arrow) = match i.byte()? {
            0 => (None, None, None),
            1 => (None, Some(Pack::get(i)?), None),
            2 => (Some(Pack::get(i)?), Pack::get(i)?, None),
            3 => (None, None, Some(Pack::get(i)?)),
            _ => return None,
        };
        Some(Self { dull, blade, temper, edge, coat, laid, arm, made, arrow })
    }
    fn shape(s: &mut Shape) {
        // Keep the previous save fingerprint. The old byte stream is also accepted by this reader.
        s.named(concat!(module_path!(), "::Wear dull blade temper edge coat laid made"), |s| {
            s.field(|w: &Self| &w.dull);
            s.field(|w: &Self| &w.blade);
            s.field(|w: &Self| &w.temper);
            s.field(|w: &Self| &w.edge);
            s.field(|w: &Self| &w.coat);
            s.field(|w: &Self| &w.laid);
            s.field(|w: &Self| &w.made);
        });
    }
}


/// A thing in the hand, and what that makes of it.
#[derive(Clone, Debug)]
pub struct Piece { pub figure: Figure, pub body: Body, pub is: WeaponInfo, /// The one of the five that is held, swung and heard as this is.
    pub like: Weapon, /// Most of what it hits with.
    pub stuff: Stuff, /// Where the hand is in the figure as it stands, and which way the thing goes from there: its flat, its thickness, its length.
    pub grip: (V, R), force: Force, /// Where each place is, from the butt at 0 to the tip at 1; below 0 it is not there.
    at: Vec<f32>, iron: (f32, f32), fist: f32, haft: bool, /// Its end from the hand that swings it, in the ways of the arm.
    pub(crate) strikes: V, /// How hard it is to swing, in swords.
    pub swings: f32, /// What is in it, if it is nothing but a bag of that: see `glands`.
    pub holds: Option<Stuff> }

/// What it is follows from its body, so that is all there is to write.
impl crate::pack::Pack for Piece {
    fn put(&self, o: &mut crate::pack::Out) { (self.figure, self.body.clone()).put(o); }
    fn get(i: &mut crate::pack::In) -> Option<Piece> { let (f, b) = <(Figure, Body)>::get(i)?; Piece::of(f, b) }
    fn shape(s: &mut crate::pack::Shape) { s.named("takes::Piece", <(Figure, Body)>::shape); }
}

/// How far from the middle of its length whatever is near one end of it stands out.
fn broad(spots: &[V], from: V, to: V) -> f32 {
    let (d, long) = ((to - from).norm(), (to - from).len());
    spots.iter().map(|s| *s - from).filter(|r| r.dot(d) < long * END).map(|r| (r - d * r.dot(d)).len()).fold(0., Alike::larger)
}

impl Piece {
    /// What a body would be in a hand; None if there is too little of it to hold.
    pub fn of(figure: Figure, body: Body) -> Option<Piece> {
        let p = plan(figure);
        let of: Vec<usize> = (0..p.slots.len()).filter(|i| body.skin.get(*i).is_some_and(|s| s.held)).collect();
        let holds = full_of(&body);
        if !firm(&body) && holds.is_none() { return None; }
        let mut parts = vec![];
        pose(figure, Act::Idle, 0., &mut parts);
        let spots: Vec<V> = of.iter().map(|i| parts[p.slots[*i].part as usize].put(p.slots[*i].at)).collect();
        let mean = |v: &mut dyn Iterator<Item = V>| { let (s, n) = v.fold((V::default(), 0.), |a, s| (a.0 + s, a.1 + 1.)); s * (1. / Alike::larger(n, 1.)) };
        let far = |from: V| spots.iter().copied().max_by(|a, b| (*a - from).len().against(&(*b - from).len())).unwrap_or_default();
        let a = far(mean(&mut spots.iter().copied()));
        let b = far(a);
        let hard = |k: usize| turns(body.skin[of[k]].stuff);
        let iron = (0..of.len()).filter(|k| hard(*k)).count() as f32 / of.len() as f32;
        let haft = of.iter().filter(|i| fibrous(body.skin[**i].stuff)).count() * 10 > of.len();
        // On a haft that is its wood, whatever else is at either end or beside it.
        let side = |wood: bool| mean(&mut (0..of.len()).filter(|k| fibrous(body.skin[of[*k]].stuff) == wood).map(|k| spots[k]));
        // It is held by what is not iron. With nothing to tell by, a blade is held where it is broad, and a stick where it is thin.
        let turned = if iron > BARE { broad(&spots, a, b) < broad(&spots, b, a) } else if iron == 0. { broad(&spots, a, b) > broad(&spots, b, a) } else if haft { (side(false) - side(true)).dot(b - a) < 0. } else { let h = mean(&mut (0..of.len()).filter(|k| hard(*k)).map(|k| spots[k])); (h - a).len() < (h - b).len() };
        let (butt, tip) = if turned { (b, a) } else { (a, b) };
        let (d, long) = ((tip - butt).norm(), (tip - butt).len().larger(0.01));
        let mut at = vec![-1.; p.slots.len()];
        for (k, i) in of.iter().enumerate() { at[*i] = ((spots[k] - butt).dot(d) / long).larger(0.); }
        // A knob at the butt is not its head.
        let mut head: Vec<f32> = of.iter().enumerate().filter(|(k, i)| hard(*k) && (iron > BARE || at[**i] > KNOB)).map(|(_, i)| at[*i]).collect();
        head.sort_by(Same::against);
        let pick = |k: f32| head.get(((head.len() as f32 - 1.) * k).larger(0.) as usize).copied().unwrap_or(1.);
        let ends = (pick(0.03), pick(1.));
        // What was made to be hung has no end to hold it by, and is carried by its middle.
        let fist = if holds.is_some() { crate::tuning::glands::STALK } else if hangs(figure) { of.iter().map(|i| at[*i]).sum::<f32>() / of.len() as f32 } else if iron > BARE { (PALM / long).smaller(0.3) } else if haft { ends.0 * HAFT_AT } else { ends.0 * HILT_AT };
        // Its flat is the way it stands out furthest from its length.
        let off = |s: V| { let r = s - butt; r - d * r.dot(d) };
        let mid = mean(&mut spots.iter().map(|s| off(*s)));
        let wide = spots.iter().map(|s| off(*s) - if haft { V::default() } else { mid }).max_by(|a, b| a.len().against(&b.len())).filter(|w| w.len() > 1e-3).unwrap_or(d.cross(V(0., 1., 0.)));
        let grip = (butt + d * (fist * long) + if haft { V::default() } else { mid }, gem_matter::aim(d, wide));

        // It strikes with the end that is seen in the fist: the mean of what is furthest along it, as for an arm.
        let shown: Vec<V> = spots.iter().map(|s| grip.1.back(*s - grip.0) * NEARER).collect();
        let furthest = shown.iter().map(|v| v.2).fold(0., Alike::larger);
        let strikes = mean(&mut shown.iter().copied().filter(|v| v.2 > furthest - crate::tuning::contact::END));

        let mass = |i: usize| body.skin[i].stuff.weighs() / Stuff::Iron.weighs() * (p.grain / gem_matter::GRAIN).raised(2);
        let swings: f32 = of.iter().map(|i| mass(*i) * ((at[*i] - fist) * long + WRIST).raised(2)).sum::<f32>() / SWORD_SWINGS;
        let held = |i: usize| body.skin.get(i).filter(|s| s.held).map(|s| s.stuff);
        let end = force(p, held, true).unwrap_or(Force::BLUNT);
        let thrust = haft && iron > 0. && end.point > POINTED && long > POLE && broad(&spots, tip, butt) < long * NARROW;
        let hook = gem_matter::arms::Shape::of(p, &parts, held, grip, WRIST).is_some_and(|s| s.hook);
        let k = if thrust { end } else { force(p, held, false).unwrap_or(Force::BLUNT) };
        let mut n = [0f32; Stuff::ALL.len()];
        for i in &of { if iron == 0. || turns(body.skin[*i].stuff) { n[body.skin[*i].stuff as usize] += mass(*i); } }
        let stuff = Stuff::ALL.into_iter().max_by(|a, b| n[*a as usize].against(&n[*b as usize])).unwrap_or(Stuff::Iron);
        let like = if thrust { Weapon::Spear } else if haft && iron > 0. { Weapon::Axe } else { Weapon::Sword };
        let (name, blurb) = match figure {
            Figure::Wallbow => ("A bow off a wall", "It wants a wall again, a weight beside it, and a wire in its row."),
            Figure::Sinker => ("A weight on its wheel", "It draws a bow, if it hangs beside one."),
            Figure::Snowball => ("A snowball", "Pressed hard. It will not keep in the warm."),
            _ if holds.is_some() => ("A full gland", "It is warm, and stretched tight. It would not stand being thrown."),
            Figure::Wrought => wrought::called(words(iron, haft, ends, long, k, thrust, hook), k, of.iter().filter(|i| at[**i] > KNOB).map(|i| body.skin[*i].stuff)),
            _ => words(iron, haft, ends, long, k, thrust, hook),
        };
        let pace = swings.larger(LIGHTEST).power_of(PACE);
        let is = WeaponInfo {
            name, blurb, price: 0, balls: 0, noise: Weapon::Sword.info().noise,
            // What has no iron in it is no great harm to anybody.
            damage: if iron == 0. { 1 } else { ((HARM * k.weight.larger(0.).sqrt() * (1. - BLUNTER * k.blunt)).round() as i32).clamp(1, Weapon::Axe.info().damage) },
            reach: ARM + (1. - fist) * long, arc: if thrust { Weapon::Spear.info().arc } else if like == Weapon::Axe { Weapon::Axe.info().arc } else { Weapon::Sword.info().arc },
            windup: Weapon::Sword.info().windup * pace, recovery: Weapon::Sword.info().recovery * pace,
        };
        Some(Piece { figure, body, is, like, stuff, grip, force: k, at, iron: ends, fist, haft, strikes, swings, holds })
    }
    /// Which place of a fire along it every slot is at: along its iron, or along the far half of what has none.
    pub(crate) fn along(&self) -> Vec<u8> {
        let from = if self.iron.0 < 1. { self.iron.0 } else { 0.5 };
        let long = (self.iron.1 - from).larger(1e-3);
        self.at.iter().map(|a| if *a < from { crate::blaze::NONE } else { (((a - from) / long * crate::blaze::LONG as f32) as u8).smaller(crate::blaze::LONG as u8 - 1) }).collect()
    }
    /// Whether it goes end first.
    pub fn thrusts(&self) -> bool { self.like == Weapon::Spear }
    pub fn force(&self) -> Force { self.force }
    /// Whether it is so heavy that a second hand on it helps.
    pub fn wants_both_hands(&self) -> bool { self.swings > BOTH_HANDS }
    /// The share of its time that a blow takes with both hands on it. It gets no quicker than what one hand still manages.
    pub(crate) fn eased(&self) -> f32 {
        if !self.wants_both_hands() { return 1.; }
        ((self.swings * HELPED).larger(BOTH_HANDS) / self.swings).power_of(PACE)
    }
    /// What all of it weighs, in grains of stone, and what it strikes with.
    pub(crate) fn weighs(&self) -> (f32, Stuff) { (self.body.skin.iter().filter(|s| s.held).map(|s| s.stuff.weighs()).sum(), self.stuff) }
    /// Whether there is wood in it to burn through.
    pub(crate) fn hafted(&self) -> bool { self.haft }
    /// Whether there is iron on it to be notched, quenched or bound to.
    pub fn edged(&self) -> bool { turns(self.stuff) }
    /// Whether a charge at the end of it gets to the hand.
    pub(crate) fn leads(&self) -> bool { crate::snaps::runs_up(&self.at, self.fist, |i| self.body.skin.get(i).filter(|s| s.held).map(|s| s.stuff)) }
    /// A line for the checkpoint, and back: which places are filled, with what, and what they come to.
    pub(crate) fn to_text(&self) -> String { format!("{:?}:{}:{}", self.figure, worth(&self.body), crate::scene::body_text(self.figure, &self.body)) }
    pub(crate) fn from_text(s: &str, accepts: impl FnOnce(Figure, &Body) -> bool) -> Option<Piece> {
        let mut f = s.splitn(3, ':');
        let (name, sum) = (f.next()?, f.next()?.parse::<f32>().ok().filter(|n| n.is_finite() && *n >= 0.)?);
        let figure = Figure::ALL.iter().copied().find(|k| format!("{k:?}") == name);
        let mut body = crate::scene::body_from(figure?, f.next()?)?;
        let figure = figure.filter(|k| accepts(*k, &body))?;
        let was = worth(&body);
        for s in body.skin.iter_mut().filter(|s| s.held) { s.worth = if was > 0. { s.worth * sum / was } else { 0. }; }
        Piece::of(figure, body)
    }
}
/// What it is called, by what it looks like: nobody asks whose it was.
fn words(iron: f32, haft: bool, head: (f32, f32), long: f32, k: Force, thrust: bool, hook: bool) -> (&'static str, &'static str) {
    match () {
        _ if iron == 0. && !haft => ("A bare hilt", "There is no blade to it. It is better than a fist."),
        _ if iron == 0. && long > POLE => ("A bare shaft", "Long, light, and it has no head."),
        _ if iron == 0. => ("A stick", "It is quick, and that is all."),
        _ if thrust && hook => ("A bill", "Long, and thrust like a spear. There is a hook on it as well."),
        _ if thrust => ("A spear", "It was somebody else's. Long reach, narrow thrust."),
        _ if k.blunt > HAMMERS && k.weight < HEAVY => ("A broken haft", "There is a little iron at the end of it."),
        _ if k.blunt > HAMMERS && haft => ("A maul", "Slow and heavy. It does not cut, and iron feels it."),
        _ if k.blunt > HAMMERS => ("A lump of iron", "Heavy, and hard to hold."),
        _ if haft && k.point > HAMMERS => ("A pick", "It goes in where it lands, and nowhere beside it."),
        _ if haft && long < SHORT => ("An axe head", "Short, and there is no swing in it."),
        _ if haft => ("An axe", "It was somebody else's. A broad swing, slow to recover."),
        _ if iron > BARE && long < SHORT => ("A snapped blade", "Short, quick and sharp. It is held where it broke."),
        _ if iron > BARE => ("A bare blade", "There is no hilt to it."),
        _ if long * (head.1 - head.0) < SHORT / 2. => ("A broken sword", "The hilt of it, and as much blade as is left."),
        _ => ("A sword", "It was somebody else's."),
    }
}
/// Whether there is enough of it for a hand to hold; a rag is nothing.
pub(crate) fn firm(b: &Body) -> bool { b.skin.iter().filter(|s| s.held && s.stuff.row().edge > Stuff::Cloth.row().edge).count() >= LEAST }
fn worth(b: &Body) -> f32 { b.skin.iter().filter(|s| s.held).map(|s| s.worth).sum() }
/// Whether that is a weapon and nothing besides, with nobody drawn at the end of it.
pub(crate) fn only_arms(f: Figure) -> bool { f.is_tool() }
/// Whether it is a part of a machine that was made to be hung.
fn hangs(f: Figure) -> bool { matches!(f, Figure::Wallbow | Figure::Sinker) }
/// Whether what lies there as this figure can be a weapon at all: a creature's, by what it holds, or one that is nothing else.
pub(crate) fn holdable(f: Figure) -> bool { !gem_matter::bulky(f) && f != Figure::Shield && (gem_matter::wields(f) || only_arms(f) || hangs(f)) }
/// Whether that is all there is of it here, and no arm is still at the end of it.
pub(crate) fn apart(f: Figure, b: &Body) -> bool { !gem_matter::wields(f) || plan(f).slots.iter().zip(&b.skin).all(|(s, k)| !k.held || s.zone == Zone::Held) }

impl Player {
    /// What the weapon in hand is good for: the five are what they are, and what was found is what its grains make it.
    pub fn holds(&self) -> &WeaponInfo { self.gear.info(self.weapon) }
    /// Whether it goes end first.
    pub(crate) fn thrusts(&self) -> bool { self.weapon == Weapon::Spear || self.found().is_some_and(|p| p.thrusts()) }
    /// What a save says was taken up, and the place for it among the weapons only if there is one.
    pub(crate) fn weapons_with(&mut self, piece: Option<&str>) -> Option<()> {
        self.weapons.retain(|w| *w != Weapon::Found);
        if self.gear.piece_from(piece) { self.weapons.push(Weapon::Found); } else if self.weapon == Weapon::Found { self.weapon = *self.weapons.first()?; }
        Some(())
    }
    /// What was taken up, if that is what is in hand.
    pub fn found(&self) -> Option<&Piece> { self.gear.piece.as_ref().filter(|_| self.weapon == Weapon::Found) }
}
impl Gear {
    pub fn info(&self, w: Weapon) -> &WeaponInfo { match &self.piece { Some(p) if w == Weapon::Found => &p.is, _ => w.info() } }
    /// The one of the five that a weapon is most like, to be shown and heard as.
    pub fn like(&self, w: Weapon) -> Weapon { match &self.piece { Some(p) if w == Weapon::Found => p.like, _ => if w == Weapon::Found { Weapon::Sword } else { w } } }
    fn wear_of_found(&mut self) -> Wear { Wear { dull: std::mem::take(&mut self.dull[FOUND]), blade: std::mem::take(&mut self.blades[FOUND]), temper: std::mem::take(&mut self.irons.temper[FOUND]), edge: self.bound.edges[FOUND].take(), coat: self.bound.coats[FOUND].take(), ..Default::default() } }
    /// It is cold when it comes into the hand, whatever was there before.
    fn wear_on_found(&mut self, w: Wear) { self.irons.heat[FOUND] = 0.; self.irons.held = None; (self.dull[FOUND], self.blades[FOUND], self.irons.temper[FOUND], self.bound.edges[FOUND], self.bound.coats[FOUND]) = (w.dull, w.blade, w.temper, w.edge, w.coat); }
    /// Words for the checkpoint: none of them if there is nothing to tell.
    pub(crate) fn piece_text(&self) -> String { self.piece.as_ref().map_or(String::new(), |p| format!(" piece={}", p.to_text())) }
    /// Whatever makes no sense was never taken up. Says whether there is one.
    pub(crate) fn piece_from(&mut self, s: Option<&str>) -> bool {
        self.piece = s.and_then(|s| Piece::from_text(s, |f, b| full_of(b).is_some() || holdable(f) && apart(f, b)));
        match &self.piece { None => { self.wear_of_found(); } Some(p) if !p.hafted() => self.blades[FOUND].char = 0., _ => {} }
        self.piece.is_some()
    }
}

impl World {
    /// The condition and forge work belong to the weapon, whether on the floor or in a locker.
    pub(crate) fn pack_arm(&mut self, w: Weapon) -> Option<(Wear, Fitting)> {
        if w == Weapon::Found || !self.player.weapons.contains(&w) || self.arm_on_floor() == Some(w)
            || w == Weapon::Staff && self.planted_staff().is_some() { return None; }
        let active = self.player.weapon_in(self.player.weapon_hand()) == Some(w);
        self.clear_other_weapon(w);
        self.player.weapons.retain(|a| *a != w);
        self.player.forget_loadout(w);
        if active { self.empty_weapon_hand(); }
        let p = &mut self.player;
        let k = w as usize;
        let g = &mut p.gear;
        if g.irons.held.is_some_and(|(_, a)| a == w) { g.irons.held = None; }
        g.irons.heat[k] = 0.;
        let wear = Wear { dull: std::mem::take(&mut g.dull[k]), blade: std::mem::take(&mut g.blades[k]),
            temper: std::mem::take(&mut g.irons.temper[k]), edge: g.bound.edges[k].take(),
            coat: g.bound.coats[k].take(), made: p.loot.take(w), laid: true, ..Default::default() };
        Some((wear, std::mem::take(&mut g.fittings[k])))
    }

    pub(crate) fn unpack_arm(&mut self, w: Weapon, wear: Wear, fitting: Fitting) -> bool {
        let p = &mut self.player;
        if p.weapons.contains(&w) || !arm_fits(w, wear, fitting) { return false; }
        p.weapons.push(w);
        let k = w as usize;
        let g = &mut p.gear;
        (g.dull[k], g.blades[k], g.irons.temper[k], g.bound.edges[k], g.bound.coats[k], g.fittings[k])
            = (wear.dull, wear.blade, wear.temper, wear.edge, wear.coat, fitting);
        if let Some(m) = wear.made { crate::loot::Loot::put(&mut p.loot, w, m); }
        true
    }

    pub fn can_lay_arm(&self, w: Weapon) -> bool {
        self.can_move_weapon() && self.player.weapons.contains(&w) && self.arm_on_floor() != Some(w)
            && !(w == Weapon::Staff && self.planted_staff().is_some())
    }

    pub fn lay_arm(&mut self, w: Weapon) -> bool {
        if !self.can_lay_arm(w) { return false; }
        if w == Weapon::Found { return self.lays_found(None); }
        let hand = crate::wield::Hand::ALL.into_iter().find(|&hand| self.player.weapon_in(hand) == Some(w));
        let f = w.figure();
        let k = w as usize;
        let body = arm_body(f, self.player.gear.blades[k], self.player.loot.get(w));
        let Some(piece) = Piece::of(f, body) else { return false };
        let Some((mut wear, fitting)) = self.pack_arm(w) else { return false };
        wear.arm = Some((w, fitting));
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let h = self.player.z + LAYS_FROM;
        let at = self.home(x + a.cosine() * LAYS, y + a.sine() * LAYS, h, (x, y));
        let n = self.lost.len();
        self.lays_piece(piece, wear, at, h);
        if let (Some(hand), Some(loose)) = (hand, self.lost.get(n)) {
            let lay = crate::wield::WeaponLay { seat: self.seated(), hand, weapon: w, loose: loose.id };
            self.events.push(lay.event(at));
        }
        true
    }

    pub fn can_lay_hand_weapon(&self) -> bool {
        let w = self.player.weapon;
        self.player.visible_weapon_in(self.player.weapon_hand()) == Some(w)
            && (w == Weapon::Found || w.sling().is_none() && self.can_lay_arm(w))
    }

    pub(crate) fn lays_hand_weapon(&mut self) -> bool {
        if !self.can_lay_hand_weapon() { return false; }
        let w = self.player.weapon;
        if w == Weapon::Found { self.lays_found(None) } else { self.lay_arm(w) }
    }

    pub(crate) fn can_move_weapon(&self) -> bool {
        let p = &self.player;
        self.phase == Phase::Play && p.stands() && p.using.is_none() && !p.arms.wedged && p.arms.load == 0.
            && !matches!(p.act, crate::Act::Attack | crate::Act::Kick | crate::Act::Hurt | crate::Act::Dead)
    }

    pub fn throwable_weapon(&self) -> Option<Weapon> {
        let p = &self.player;
        let hand = p.weapon_hand();
        self.can_move_weapon().then(|| p.visible_weapon_in(hand).or_else(|| p.visible_weapon_in(hand.other()))).flatten()
    }

    /// The weapon in the striking hand leaves as the body that was held, with all its work on it.
    pub fn throw_held_arm(&mut self) -> String {
        if !self.can_move_weapon() { return "Finish what your hands are doing first.".into(); }
        let Some(w) = self.throwable_weapon() else { return "There is no weapon in hand.".into(); };
        let p = &self.player;
        let hand = crate::wield::Hand::ALL.into_iter().find(|&hand| p.visible_weapon_in(hand) == Some(w));
        let name = p.loot.get(w).map_or_else(|| p.gear.info(w).name.into(), |m| m.name(w));
        let (piece, wear) = if w == Weapon::Found {
            let Some(found) = self.remove_found() else { return "There is no weapon in hand.".into(); };
            found
        } else {
            let k = w as usize;
            let f = w.figure();
            let Some(piece) = Piece::of(f, arm_body(f, p.gear.blades[k], p.loot.get(w))) else {
                return "Too little of the weapon remains to throw.".into();
            };
            let Some((mut wear, fitting)) = self.pack_arm(w) else {
                return "Free the weapon before throwing it.".into();
            };
            wear.arm = Some((w, fitting));
            (piece, wear)
        };
        let sent = self.sends(piece.figure, 2);
        let (v, spin) = crate::lost::hurled::leaves(&piece, sent.v);
        let (s, c) = self.player.face.sine_cosine();
        // It points the way it goes, with its flat upright.
        let (side, on) = (V(s, -c, 0.), v.norm());
        let parts = lying(piece.figure, piece.grip, R(side.cross(on), side, on));
        let (x, y) = sent.at;
        let at = (self.player.x, self.player.y);
        let (seat, thrower) = (self.seated(), self.party.feet());
        let k = self.lost.len();
        self.throws_piece(piece.figure, piece.body, parts, V(x, y, sent.h), (v.0, v.1), Some(Wear { laid: true, ..wear }));
        let release = self.lost.get_mut(k).and_then(|l| {
            (l.v, l.spin, l.owner) = (v, spin, thrower);
            hand.filter(|_| w != Weapon::Found).map(|hand| crate::wield::WeaponLay { seat, hand, weapon: w, loose: l.id })
        });
        if let Some(release) = release { self.events.push(release.thrown(at)); }
        else { self.emit(Ev::Thrown, at.0, at.1, 0.); }
        self.say(format!("Threw {name}."));
        String::new()
    }

    /// What is set down to go unarmed, in the order the hands put it away.
    pub fn unarmed_drops(&self) -> impl Iterator<Item = Weapon> {
        self.weapons_without_straps().into_iter().flatten()
    }

    fn weapons_without_straps(&self) -> [Option<Weapon>; 2] {
        let p = &self.player;
        let mut mounts = p.slung_arms();
        crate::wield::Hand::ALL.map(|hand| p.weapon_in(hand).filter(|w| {
            let Some(k) = w.sling() else { return true };
            if (k == 1 && !p.wears_satchel()) || mounts[k].is_some() { return true; }
            mounts[k] = Some(*w);
            false
        }))
    }

    pub fn go_unarmed(&mut self) -> String {
        if !self.can_move_weapon() { return "Finish what your hands are doing first.".into(); }
        let drops: Vec<_> = self.unarmed_drops().collect();
        if drops.iter().any(|&w| !self.can_lay_arm(w)) { return "Free the weapon before setting it down.".into(); }
        for w in drops {
            if !self.lay_arm(w) { return "There is too little left to set down.".into(); }
        }
        for hand in crate::wield::Hand::ALL {
            if let Some(w) = self.player.weapon_in(hand) { self.stow_arm(w); }
        }
        self.empty_weapon_hand();
        self.player.wield.set_lift(None);
        String::new()
    }

    fn lifted_arm(&self, l: &Lost) -> Option<(Weapon, Fitting)> {
        let (w, fitting) = l.placed_arm().or_else(|| l.find().map(|m| (m.weapon(), Fitting::default())))?;
        (!self.sim.lab && w.sling().is_none()).then_some((w, fitting))
    }

    /// Every held weapon on a lift has a place to go before either hand moves.
    fn lift_room(&self, w: Weapon, wear: Wear, fitting: Fitting) -> Result<[Option<Weapon>; 2], String> {
        if !self.can_move_weapon() { return Err("Finish what your hands are doing first.".into()); }
        if !arm_fits(w, wear, fitting) { return Err("That weapon cannot be equipped.".into()); }
        let p = &self.player;
        let drops = self.weapons_without_straps();
        if let Some(old) = p.weapons.iter().copied().find(|old| old.sling().is_none() && !drops.contains(&Some(*old))
            && (*old == w || p.back_weapon() != Some(*old))) {
            return Err(format!("Set down {} first.", p.gear.info(old).name));
        }
        if let Some(old) = drops.into_iter().flatten().find(|old| !self.can_lay_arm(*old)) {
            return Err(format!("Free {} first.", p.gear.info(old).name));
        }
        Ok(drops)
    }

    fn lift_words(&self, l: &Lost, name: &str) -> Option<(String, bool)> {
        let (w, fitting) = self.lifted_arm(l)?;
        let wear = **l.wear.as_ref()?;
        Some(match self.lift_room(w, wear, fitting) {
            Ok(drops) => {
                let dropped_names = drops.into_iter().flatten();
                let swap = dropped_names.clone().any(|old| old.sling().is_none());
                let action = if swap { "swap for" } else { "pick up" };
                let mut text = format!("Hold to {action} {name}");
                if drops.iter().any(Option::is_some) {
                    let p = &self.player;
                    let names: Vec<_> = dropped_names.map(|old| p.loot.get(old)
                        .map_or_else(|| p.gear.info(old).name.into(), |m| m.name(old))).collect();
                    text.push_str(&format!("\nSets down {}", names.join(" and ")));
                }
                (text, true)
            }
            Err(why) => (why, false),
        })
    }

    pub fn lift_progress(&self) -> Option<f32> {
        let lift = self.player.wield.lift().filter(|l| l.place == self.floor.place)?;
        let (target, prompt) = self.target()?;
        (prompt.ok && matches!(target, crate::sim::Target::Piece(id) if id == lift.id))
            .then(|| f32::from(lift.steps) / f32::from(LIFT_STEPS))
    }

    /// A hold names one weapon and one trade. Looking away or letting go calls it off.
    pub(crate) fn lift_floor_weapon(&mut self, input: &Input, target: Option<&(crate::sim::Target, Prompt)>) -> bool {
        let previous = self.player.wield.lift();
        self.player.wield.set_lift(None);
        let Some((crate::sim::Target::Piece(id), prompt)) = target else { return false };
        let Some(k) = self.lost.iter().position(|l| l.id == *id) else { return false };
        let l = &self.lost[k];
        let Some((w, fitting)) = self.lifted_arm(l) else { return false };
        if !prompt.ok { return false; }
        if !input.use_held { return true; }
        let Some(wear) = l.wear.as_deref().copied() else { return true };
        let Ok(drops) = self.lift_room(w, wear, fitting) else { return true };
        let place = self.floor.place;
        let steps = if input.use_ { 1 }
            else if let Some(lift) = previous.filter(|l| (l.place, l.id, l.drops) == (place, *id, drops)) { lift.steps + 1 }
            else { return true };
        if steps < LIFT_STEPS {
            self.player.wield.set_lift(Some(crate::wield::Lift { place, id: *id, drops, steps }));
            return true;
        }

        for old in drops.into_iter().flatten() {
            if !self.lay_arm(old) { self.say("That weapon cannot be set down here."); return true; }
        }
        let hand = self.player.weapon_hand();
        if let Some(off) = self.player.weapon_in(hand.other()) { self.stow_arm(off); }
        // The striking hand stows its old weapon as part of the pickup motion.
        if self.unpack_arm(w, wear, fitting) {
            let said = self.equip_from(hand, w, Some(crate::wield::DrawFrom::Floor));
            if said.is_empty() { self.finish_picking_arm(w, hand, k); }
            else { self.pack_arm(w); self.say(said); }
        }
        true
    }

    pub(crate) fn claim_arm(&mut self, w: Weapon, wear: Wear, fitting: Fitting, from: crate::wield::DrawFrom) -> Result<crate::wield::Hand, String> {
        let hand = self.pickup_hand(w)?;
        if !self.unpack_arm(w, wear, fitting) { return Err("That weapon cannot be equipped.".into()); }
        self.make_weapon_room(hand, w);
        let said = self.equip_from(hand, w, Some(from));
        if !said.is_empty() {
            self.pack_arm(w);
            return Err(said);
        }
        self.select_weapon_hand(hand);
        Ok(hand)
    }

    fn picked_named_arm(&mut self, w: Weapon, wear: Wear, fitting: Fitting, k: usize) {
        let hand = match self.claim_arm(w, wear, fitting, crate::wield::DrawFrom::Floor) {
            Ok(hand) => hand,
            Err(why) => return self.say(why),
        };
        self.finish_picking_arm(w, hand, k);
    }

    fn finish_picking_arm(&mut self, w: Weapon, hand: crate::wield::Hand, k: usize) {
        let lost = self.lost.swap_remove(k);
        if let Some(grip) = floor_grip(lost.figure, &lost.parts, self.floor.ground_at(lost.at.0, lost.at.1)) {
            self.events.push(crate::wield::FloorPickup { seat: self.seated(), hand, weapon: w, grip }.event());
        } else {
            self.emit(Ev::WeaponGet, lost.at.0, lost.at.1, w as usize as f32);
        }
    }

    /// Whether something on the floor would do for a weapon: it lies there by itself, cool enough to hold.
    pub fn would_do(&self, l: &Lost) -> bool { !crate::arsenal::shafts::arrow_figure(l.figure) && l.suit.is_none() && l.shard.is_none() && l.limp.is_none() && l.body.hot == 0 && ((holdable(l.figure) || l.figure == Figure::Torch) && firm(&l.body) && apart(l.figure, &l.body) || full_of(&l.body).is_some()) }
    /// Whether the player looks down at something on the floor.
    fn eyes_on(&self, l: &Lost) -> bool {
        let p = &self.player;
        let (dx, dy) = (l.at.0 - p.x, l.at.1 - p.y);
        let d = dx.hypotenuse(dy);
        self.sim.pitch < LOOKS_DOWN && (d < 0.5 || angle_gap(dy.arctangent2(dx), p.face) < LOOKS_AT) && (self.sim.pitch + EYE_H.arctangent2(d)).abs() < LOOKS_AT * 1.5
    }
    /// What would do for a weapon waits for as long as the player looks down at it, and whatever they laid down waits as long as a
    /// suit does: it has been in a hand.
    pub(crate) fn waits(&self, l: &Lost) -> bool { l.wear.as_ref().is_some_and(|w| w.laid) || full_of(&l.body).is_some() && l.figure != Figure::Snowball || self.would_do(l) && self.eyes_on(l) }
    /// What of all that lies there Use would take up: how far off, whether it is looked at, which, and what it says.
    pub(crate) fn offers_piece(&self) -> Option<(f32, bool, u32, Prompt)> {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let (_, l, look, d) = self.lost.iter().filter(|l| l.rests && l.body.hot == 0 && (if l.find().is_some() || l.placed_arm().is_some() { crate::nav::clear(&self.floor, x, y, l.at.0, l.at.1, false) } else { self.would_do(l) })).filter_map(|l| {
            let d = (l.at.0 - x).hypotenuse(l.at.1 - y);
            let off = if d < 0.55 { 0. } else { angle_gap((l.at.1 - y).arctangent2(l.at.0 - x), face) };
            let look = self.eyes_on(l);
            (d <= USE_REACH && off <= 1.1).then_some((!look, l, look, d + off * 1.4 - 0.3))
        }).min_by(|a, b| (a.0).cmp(&b.0).then(a.3.against(&b.3)).then(a.1.id.cmp(&b.1.id)))?;
        if let Some((w, _)) = l.placed_arm() {
            let name = l.wear.as_ref().and_then(|wear| wear.made).map_or_else(|| w.info().name.into(), |m| m.name(w));
            let (text, ok) = self.lift_words(l, &name).unwrap_or_else(|| match self.pickup_hand(w) {
                Ok(_) => (format!("Take up {name}"), true),
                Err(why) => (why, false),
            });
            return Some((d, look, l.id, Prompt { text, x: l.at.0, y: l.at.1, ok }));
        }
        if let Some(m) = l.find() {
            let w = m.weapon();
            let name = format!("{} · {} · Q{}", m.name(w), m.grade().word(), m.quality());
            if let Some((text, ok)) = self.lift_words(l, &name) {
                return Some((d, look, l.id, Prompt { text, x: l.at.0, y: l.at.1, ok }));
            }
            let compare = w.sling().is_some() && self.player.weapons.contains(&w);
            let why = if compare { (self.player.loot.count() >= crate::tuning::loot::POCKETS).then(|| format!("Make room in Finds for {name}.")) }
                else { self.pickup_hand(w).err() };
            let ok = why.is_none();
            let verb = if compare { "Collect parts from" } else { "Take" };
            let text = why.unwrap_or_else(|| format!("{verb} {name}"));
            return Some((d, look, l.id, Prompt { text, x: l.at.0, y: l.at.1, ok }));
        }
        if l.figure == Figure::Torch { let (text, ok) = self.torch_offer(); return Some((d, look, l.id, Prompt { text, x: l.at.0, y: l.at.1, ok })); }
        let p = Piece::of(l.figure, l.body.clone())?;
        let why = self.pickup_hand(Weapon::Found).err();
        let ok = why.is_none();
        let text = why.unwrap_or_else(|| match &self.player.gear.piece {
            Some(had) => format!("Take up {}, and leave {}", small(p.is.name), small(had.is.name)),
            None => format!("Take up {}", small(p.is.name)),
        });
        Some((d, look, l.id, Prompt { text, x: l.at.0, y: l.at.1, ok }))
    }
    /// Into the hand it goes, and what was found before it takes its place on the floor.
    pub(crate) fn take_up(&mut self, id: u32) {
        let Some(k) = self.lost.iter().position(|l| l.id == id) else { return };
        let l = &self.lost[k];
        if l.figure == Figure::Torch { return self.take_loose_torch(k); }
        if let Some((w, fitting)) = l.placed_arm() {
            if l.body.hot == 0 { self.picked_named_arm(w, **l.wear.as_ref().unwrap(), fitting, k); }
            return;
        }
        if let Some(m) = l.find() {
            let w = m.weapon();
            if w.sling().is_none() || !self.player.weapons.contains(&w) {
                if l.body.hot == 0 { self.picked_named_arm(w, **l.wear.as_ref().unwrap(), Fitting::default(), k); }
                return;
            }
            if !self.player.loot.add((w, m)) { return self.say("No space for another find."); }
            let at = self.lost.swap_remove(k).at;
            self.emit(Ev::WeaponGet, at.0, at.1, w as usize as f32);
            return self.say(format!("Packed {}. See Weapon finds in the satchel.", m.name(w)));
        }
        let hand = match self.pickup_hand(Weapon::Found) { Ok(h) => h, Err(why) => return self.say(why) };
        let (figure, mut body, at, mut wear) = (l.figure, l.body.clone(), (l.at.0, l.at.1), l.wear.as_ref().map_or(Wear::default(), |w| **w));
        if wear.arm.is_some() {
            // A damaged body can still be scavenged for the parts that are left.
            wear = Wear { dull: wear.dull, temper: wear.temper, laid: wear.laid, ..Default::default() };
        }
        // What cold water did to its grains is one temper for all of its iron from here on, and the hand warms it.
        let iron = body.skin.iter().filter(|s| s.held && turns(s.stuff)).fold((0, 0), |n, s| (n.0 + 1, n.1 + (s.frail > 0) as u32));
        if !wear.temper.any() && iron.0 > 0 && iron.1 as f32 >= iron.0 as f32 * FRAIL { wear.temper = quenched(Stuff::Iron, ALIGHT, Stuff::Water).unwrap_or_default(); }
        for i in 0..body.skin.len() { let s = body.skin[i]; if s.held && (s.heat > 0 || s.frail > 0) { body.warms(i, 0, 0); } }
        // It leaves the floor only for a hand.
        let Some(piece) = Piece::of(figure, body) else { return };
        self.lost.swap_remove(k);
        self.into_hand(hand, piece, wear, Some(at));
    }
    /// What was found before it is laid there, or before the player.
    pub(crate) fn into_hand(&mut self, hand: crate::wield::Hand, piece: Piece, wear: Wear, at: Option<(f32, f32)>) {
        self.lays_found(at);
        let (x, y, n) = (self.player.x, self.player.y, piece.body.left);
        self.say(format!("{}. {}", piece.is.name, piece.is.blurb));
        self.player.gear.wear_on_found(wear);
        self.sim.had = self.player.weapon_in(hand).unwrap_or(Weapon::Found);
        self.make_weapon_room(hand, Weapon::Found);
        self.player.gear.piece = Some(piece);
        self.player.weapons.push(Weapon::Found);
        let from = if at.is_some() { crate::wield::DrawFrom::Floor } else { crate::wield::DrawFrom::Carried };
        let said = self.equip_from(hand, Weapon::Found, Some(from));
        debug_assert!(said.is_empty(), "{said}");
        self.select_weapon_hand(hand);
        self.events.push(Event { kind: Ev::Rearm, x, y, h: 1., n: 1., cells: n as u64, mob: None });
        self.noise(x, y, crate::tuning::noise::HIT, true);
    }
    /// It is out of the hand. A consumed or mounted tool can restore the arm it
    /// temporarily displaced. A deliberate weapon throw or set-down frees the grip.
    pub(crate) fn unhands(&mut self) -> Option<(Piece, Wear)> {
        let was = self.player.weapon_in(self.player.weapon_hand()) == Some(Weapon::Found);
        let piece = self.remove_found()?;
        if was && self.player.weapons.contains(&self.sim.had) && self.arm_on_floor() != Some(self.sim.had) {
            let previous = self.sim.had;
            if self.player.weapon_in(self.player.weapon_hand().other()) == Some(previous) {
                self.select_weapon_hand(self.player.weapon_hand().other());
            } else { self.draws(previous); }
        }
        Some(piece)
    }

    fn remove_found(&mut self) -> Option<(Piece, Wear)> {
        let piece = self.player.gear.piece.take()?;
        let wear = self.player.gear.wear_of_found();
        self.player.weapons.retain(|w| *w != Weapon::Found);
        self.player.forget_loadout(Weapon::Found);
        self.clear_other_weapon(Weapon::Found);
        if self.player.weapon == Weapon::Found {
            self.player.blade_lit_until = self.player.blade_lit_until.smaller(self.time);
            self.empty_weapon_hand();
        }
        Some((piece, wear))
    }
    /// It is laid down as the body it is, there or before the player. Says whether there was one.
    pub(crate) fn lays_found(&mut self, at: Option<(f32, f32)>) -> bool {
        let Some((p, wear)) = self.remove_found() else { return false };
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let at = at.unwrap_or_else(|| self.within(x + a.cosine() * LAYS, y + a.sine() * LAYS));
        self.lays_piece(p, wear, at, LAYS_FROM);
        true
    }

    fn lays_piece(&mut self, p: Piece, wear: Wear, at: (f32, f32), h: f32) {
        let a = self.player.face;
        // Flat, and across the way one looks.
        let lie = R(V(a.cosine(), a.sine(), 0.), V(0., 0., 1.), V(-a.sine(), a.cosine(), 0.));
        self.falls(p.figure, p.body, &lying(p.figure, p.grip, lie), V(at.0, at.1, h), Some(Wear { laid: true, ..wear }));
    }
    /// A body comes down from there, with nothing to throw it.
    pub(crate) fn falls(&mut self, f: Figure, body: Body, parts: &[Part], to: V, wear: Option<Wear>) {
        self.throws_piece(f, body, parts.to_vec(), to, (0., 0.), wear);
        if let Some(l) = self.lost.last_mut() { (l.v, l.spin) = (V::default(), V::default()); }
    }
    /// Iron that was found snaps as any does, and what is left of it may be too little to hold.
    pub(crate) fn found_snaps(&mut self, far: f32) {
        let Some(p) = &self.player.gear.piece else { return };
        let cut = p.iron.0.larger(p.fist) + (p.iron.1 - p.iron.0.larger(p.fist)) * STUMP;
        self.parts_at(cut, far, 1. - STUMP);
    }
    /// The haft of it has burnt through: the head falls, or if it had none there is nothing left worth holding.
    pub(crate) fn found_burns(&mut self) {
        let Some(p) = &self.player.gear.piece else { return };
        let cut = if p.edged() { p.iron.0 - 0.01 } else { p.fist };
        self.parts_at(cut, 0.6, 1.);
    }
    /// Whatever of it is beyond `cut` comes off and lies there, with that share of its notches.
    fn parts_at(&mut self, cut: f32, far: f32, share: f32) {
        let hand = crate::wield::Hand::ALL.into_iter().find(|&hand| self.player.weapon_in(hand) == Some(Weapon::Found));
        let Some((mut p, wear)) = self.remove_found() else { return };
        let slots = &plan(p.figure).slots;
        let mut off = Body::of(p.figure, false, 0);
        for i in 0..slots.len() { if p.at[i] >= cut && p.body.skin[i].held { let s = p.body.drop(&slots[i], i); off.put(plan(p.figure), i, s); } }
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        let to = self.home(x + a.cosine() * far, y + a.sine() * far, 1., (x, y));
        let lie = R(V(0., 0., 1.), V(a.sine(), -a.cosine(), 0.), V(a.cosine(), a.sine(), 0.));
        let parts = lying(p.figure, p.grip, lie);
        self.throws_piece(p.figure, off, parts.clone(), V(to.0, to.1, 1.), (a.cosine() * 0.8 - a.sine(), a.sine() * 0.8 + a.cosine()), Some(Wear { dull: wear.dull * share, temper: wear.temper, ..Default::default() }));
        self.events.push(Event { kind: Ev::Snaps, x: to.0, y: to.1, h: 1., n: cut.clamp(0., 1.), ..Default::default() });
        self.noise(to.0, to.1, crate::tuning::noise::HIT, true);
        let kept = Wear { blade: Blade::default(), ..wear };
        match Piece::of(p.figure, p.body.clone()) {
            Some(left) => { self.player.gear.wear_on_found(kept); self.player.gear.piece = Some(left); self.player.weapons.push(Weapon::Found); if let Some(hand) = hand { self.restore_weapon_in(hand, Weapon::Found); } }
            None => { self.falls(p.figure, p.body, &parts, V(x, y, 1.), None); self.too_little(); }
        }
    }
    pub(crate) fn too_little(&mut self) { self.say("What is left of it is not worth holding."); }
    pub(crate) fn audit_piece(&self) -> Result<(), String> {
        let (p, n) = (&self.player, self.player.weapons.iter().filter(|w| **w == Weapon::Found).count());
        if n != p.gear.piece.is_some() as usize || !p.weapon_selection_sane() { return Err(format!("{:?} in hand, of {:?}, and a piece: {}", p.weapon, p.weapons, p.gear.piece.is_some())); }
        let Some(k) = &p.gear.piece else { return Ok(()) };
        let held = k.body.skin.iter().filter(|s| s.held).count();
        if held != k.body.left as usize || held < if k.holds.is_some() { crate::tuning::glands::LEAST } else { LEAST } || !(0. ..4.).contains(&k.is.reach) || !(k.is.recovery > 0.) { return Err(format!("a piece of {held}, says {}: {:?}", k.body.left, k.is.name)); }
        Ok(())
    }
    /// A complete find lies on the same floor as any broken blade. Heat, a fall or a bite can still ruin it.
    pub(crate) fn drop_make(&mut self, m: crate::make::Make, x: f32, y: f32) {
        let f = m.weapon().figure();
        let b = arm_body(f, Blade::default(), Some(m));
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let lie = R(V(1., 0., 0.), V(0., 0., 1.), V(0., -1., 0.));
        for q in &mut parts { *q = Part { at: lie.go(q.at), turn: lie.then(q.turn) }; }
        self.falls(f, b, &parts, V(x, y, LAYS_FROM), Some(Wear { made: Some(m), laid: true, ..Default::default() }));
    }
    /// For the lab: a whole weapon on the floor there, or as much of it as is left (`from`..`to` of its length).
    pub fn lab_found(&mut self, figure: Figure, part: (f32, f32), x: f32, y: f32) -> u32 { self.lies_found(figure, part, x, y) }
    /// The same, for whoever left one there.
    pub(crate) fn lies_found(&mut self, figure: Figure, (from, to): (f32, f32), x: f32, y: f32) -> u32 {
        let (mut body, p) = (Body::of(figure, true, 0), plan(figure));
        if gem_matter::wields(figure) { for (i, s) in p.slots.iter().enumerate() { if s.zone != Zone::Held { body.drop(s, i); } } }
        let whole = Piece::of(figure, body.clone()).expect("a weapon");
        for (i, s) in p.slots.iter().enumerate() { if body.skin[i].held && !(from..=to).contains(&whole.at[i]) { body.drop(s, i); } }
        self.falls(figure, body, &lying(figure, whole.grip, R(V(1., 0., 0.), V(0., 0., 1.), V(0., -1., 0.))), V(x, y, LAYS_FROM), Some(Wear { laid: true, ..Default::default() }));
        self.lost.last().map_or(0, |l| l.id)
    }
}
/// Recover the hand's frame by matching the first authored part with the same part on the floor.
pub fn floor_grip(figure: Figure, parts: &[Part], ground: f32) -> Option<gem_matter::moves::Grip> {
    use gem_matter::moves::{Grip, hold};
    let there = parts.first()?;
    let mut reference = Vec::new();
    hold(figure, &Grip { at: V::default(), turn: R::ID }, &mut reference);
    let held = reference.first()?;
    let from = gem_matter::aim(held.turn.2, held.turn.0);
    let to = gem_matter::aim(there.turn.2, there.turn.0);
    let turn = R(to.go(from.back(R::ID.0)), to.go(from.back(R::ID.1)), to.go(from.back(R::ID.2)));
    let at = there.at - turn.go(held.at) + V(0., 0., ground);
    Some(Grip { at, turn })
}

/// The parts of a figure turned so that what is held goes the way `to` says.
fn lying(f: Figure, grip: (V, R), to: R) -> Vec<Part> { in_grip(f, grip, V::default(), to, 1.) }
/// The parts of a figure with its grip at `at`, turned as `to` says and `k` times as large.
pub fn in_grip(f: Figure, grip: (V, R), at: V, to: R, k: f32) -> Vec<Part> {
    let mut parts = vec![];
    pose(f, Act::Idle, 0., &mut parts);
    let go = |v: V| to.go(grip.1.back(v)) * k;
    for q in &mut parts { *q = Part { at: at + go(q.at - grip.0), turn: R(go(q.turn.0), go(q.turn.1), go(q.turn.2)) }; }
    parts
}
fn arm_fits(w: Weapon, wear: Wear, fitting: Fitting) -> bool {
    w != Weapon::Found && fitting.sane(w, wear.blade.broke) && wear.made.is_none_or(|m| m.sane(w))
}

fn small(name: &str) -> String { let mut c = name.chars(); c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect()) }

/// The same thing as it is seen in the fist, with its notches and its char. For whoever draws it; `rev` as for any body.
pub fn in_hand(g: &Gear, rev: u32) -> Option<(Figure, Body)> {
    let k = g.piece.as_ref()?;
    let p: &Plan = plan(k.figure);
    let mut b = Body::of(k.figure, true, rev);
    for (i, s) in p.slots.iter().enumerate() { if k.body.skin[i].held { b.skin[i] = k.body.skin[i]; } else { b.drop(s, i); } }
    crate::gear::shows_use(&mut b, k.figure, Weapon::Found, g);
    let char = g.blades[FOUND].char;
    if char > 0. { for i in 0..p.slots.len() { if b.skin[i].held && fibrous(b.skin[i].stuff) { let k = (char * 1.5 - (k.iron.0 - k.at[i]).larger(0.) * 2.2).clamp(0., 0.88); b.skin[i].rgb = b.skin[i].rgb.map(|c| (c as f32 * (1. - k)) as u8); } } }
    Some((k.figure, b))
}

fn arm_body(f: Figure, blade: Blade, made: Option<crate::make::Make>) -> Body {
    let p = plan(f);
    let mut b = Body::of(f, true, 0);
    // What has no edge at all is let into a spine of iron, or there would be nothing to hold.
    let edged = made.is_none_or(|m| m.material().row().edge > Stuff::Cloth.row().edge);
    for (i, slot) in p.slots.iter().enumerate() {
        if blade.broke != crate::snaps::Broke::No && !length(f).keeps(blade.broke, i) {
            b.drop(slot, i);
            continue;
        }
        let s = &mut b.skin[i];
        if let Some(m) = made.filter(|_| s.stuff != Stuff::Cloth) {
            if s.stuff == Stuff::Iron && edged || i % 3 == 0 { s.stuff = m.material(); }
            let c = if m.enchant() != 0 && i % 9 == 0 { m.inlay() } else { m.colour() };
            s.rgb = [0,1,2].map(|j| ((s.rgb[j] as u16 + c[j] as u16 * 2) / 3) as u8);
        }
    }
    b
}

impl Lost {
    pub fn find(&self) -> Option<crate::make::Make> {
        let wear = self.wear.as_ref()?;
        wear.made.filter(|_| wear.arm.is_none() && self.body.hot == 0 && self.body.left as usize == self.body.skin.len())
    }
    /// The original fitting and its position, while the loose weapon can still be recovered whole.
    pub fn attachment(&self) -> Option<(Figure, bool)> {
        let fit = self.wear.as_ref()?.arm?.1.attachment()?;
        self.placed_arm().map(|_| fit)
    }

    pub(crate) fn placed_arm(&self) -> Option<(Weapon, Fitting)> {
        let wear = self.wear.as_ref()?;
        let arm = wear.arm?;
        let intact = if wear.blade.broke == crate::snaps::Broke::No { self.body.left as usize == self.body.skin.len() }
            else { let span = length(self.figure); self.body.skin.iter().enumerate().all(|(i, s)| s.held == span.keeps(wear.blade.broke, i)) };
        intact.then_some(arm)
    }
    pub(crate) fn mark_sane(&self) -> bool {
        self.wear.as_ref().is_none_or(|wear| {
            wear.arrow.is_none_or(|_| crate::arsenal::shafts::arrow_figure(self.figure) && wear.laid && wear.arm.is_none() && wear.made.is_none())
                && wear.arm.is_none_or(|(w, fitting)| wear.laid && w != Weapon::Found && w.figure() == self.figure
                && fitting.sane(w, wear.blade.broke) && wear.made.is_none_or(|m| m.weapon() == w))
                && wear.made.is_none_or(|m| m.weapon() != Weapon::Found && m.weapon().figure() == self.figure && m.sane(m.weapon()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{make::Make, tape::Between, wield::Hand};

    fn floor_find(w: &mut World, arm: Weapon, seed: u32) -> (u32, Make) {
        let made = Make::roll(seed, 3, arm);
        w.drop_make(made, w.player.x + 0.8, w.player.y);
        let loose = w.lost.last_mut().unwrap();
        loose.rests = true;
        (loose.id, made)
    }

    fn lifting() -> World {
        let mut w = World::lab(7);
        w.sim.lab = false;
        w.mobs.clear();
        w.lab_stand(8.5, 6.5);
        w
    }

    fn interact(w: &mut World, edge: bool, held: bool) {
        w.step(&Input { aim: Some(0.), pitch: -1.05, use_: edge, use_held: held, ..Default::default() });
    }

    #[test]
    fn a_large_pickup_stows_both_weapons_only_after_the_hold() {
        let mut w = lifting();
        w.player.weapons = vec![Weapon::Sword, Weapon::Bow];
        assert!(w.equip_in(Hand::Left, Weapon::Bow).is_empty());
        let (id, made) = floor_find(&mut w, Weapon::Greatsword, 230);
        interact(&mut w, false, false);
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.starts_with("Hold to pick up ")));
        interact(&mut w, true, true);
        for _ in 1..LIFT_STEPS - 1 { interact(&mut w, false, true); }
        assert!(w.lift_progress().is_some_and(|n| n > 0.9));
        assert_eq!(w.player.weapon_in(Hand::Left), Some(Weapon::Bow));
        assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
        assert!(w.lost.iter().any(|l| l.id == id));

        interact(&mut w, false, false);
        for _ in 0..LIFT_STEPS { interact(&mut w, false, true); }
        assert!(w.lift_progress().is_none());
        assert!(w.lost.iter().any(|l| l.id == id));

        interact(&mut w, true, true);
        for _ in 1..LIFT_STEPS { interact(&mut w, false, true); }
        assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Greatsword));
        assert_eq!(w.player.weapon_in(Hand::Left), None);
        assert_eq!(w.player.slung_arms(), [Some(Weapon::Sword), Some(Weapon::Bow)]);
        assert_eq!(w.player.loot.get(Weapon::Greatsword), Some(made));
        assert!(w.events.iter().any(|e| e.weapon_stow().is_some_and(|s| s.weapon == Weapon::Bow)));
        assert!(w.events.iter().any(|e| e.weapon_draw().is_some_and(|s| s.stowed == Some((Weapon::Sword, crate::wield::DrawFrom::Hip)))));
        assert!(w.lost.iter().all(|l| l.id != id));
        w.audit().unwrap();
    }

    #[test]
    fn a_swap_names_and_preserves_the_weapon_it_puts_down_even_of_the_same_kind() {
        let mut w = lifting();
        let kind = Weapon::Greatsword;
        let old = Make::roll(230, 3, kind);
        w.player.weapons = vec![Weapon::Sword, kind];
        assert!(w.equip(kind).is_empty());
        crate::loot::Loot::put(&mut w.player.loot, kind, old);
        w.player.gear.dull[kind as usize] = 0.25;
        let (id, new) = floor_find(&mut w, kind, 231);
        interact(&mut w, true, true);
        let text = &w.prompt.as_ref().unwrap().text;
        assert!(text.contains("Hold to swap") && text.contains(&old.name(kind)) && text.contains(&new.name(kind)), "{text}");
        w = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
        for _ in 1..LIFT_STEPS { interact(&mut w, false, true); }
        assert_eq!(w.player.loot.get(kind), Some(new));
        assert_eq!(w.player.weapons.iter().filter(|&&a| a == kind).count(), 1);
        assert!(w.lost.iter().all(|l| l.id != id));
        let on_floor = w.lost.iter().find(|l| l.placed_arm().is_some_and(|(a, _)| a == kind)).unwrap();
        let wear = on_floor.wear.as_deref().unwrap();
        assert_eq!((wear.made, wear.dull), (Some(old), 0.25));
        w.audit().unwrap();
    }

    #[test]
    fn changing_targets_cancels_the_hold_and_a_full_strap_is_named_before_releasing_anything() {
        let mut w = lifting();
        w.player.weapons = vec![Weapon::Sword, Weapon::Pistol];
        let (first, _) = floor_find(&mut w, Weapon::Greatsword, 230);
        w.lab_stand(8.5, 8.5);
        let (second, _) = floor_find(&mut w, Weapon::Spear, 231);
        w.lab_stand(8.5, 6.5);

        interact(&mut w, true, true);
        for _ in 1..LIFT_STEPS - 1 { interact(&mut w, false, true); }
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains(&format!("Sets down {}", Weapon::Sword.info().name))));
        assert!(w.lift_progress().is_some());
        w.lab_stand(8.5, 8.5);
        for _ in 0..LIFT_STEPS { interact(&mut w, false, true); }
        assert_eq!(w.player.weapon, Weapon::Sword);
        assert!(w.lost.iter().any(|l| l.id == first) && w.lost.iter().any(|l| l.id == second));
        assert!(w.lift_progress().is_none());

        interact(&mut w, true, true);
        for _ in 1..LIFT_STEPS { interact(&mut w, false, true); }
        assert_eq!(w.player.weapon, Weapon::Spear);
        assert_eq!(w.player.slung_arms(), [Some(Weapon::Pistol), None]);
        assert!(w.lost.iter().any(|l| l.placed_arm().is_some_and(|(a, _)| a == Weapon::Sword)));
        assert!(w.lost.iter().any(|l| l.id == first) && w.lost.iter().all(|l| l.id != second));
        w.audit().unwrap();
    }

    #[test]
    fn unarmed_uses_the_straps_and_sets_down_what_cannot_fit() {
        let mut w = lifting();
        w.player.weapons = vec![Weapon::Sword, Weapon::Greatsword];
        assert!(w.equip_in(Hand::Left, Weapon::Greatsword).is_empty());
        assert_eq!(w.unarmed_drops().collect::<Vec<_>>(), [Weapon::Greatsword]);
        let action = Between::Unarmed;
        Between::from_text(&action.text()).unwrap().on(&mut w);
        assert_eq!([Hand::Right, Hand::Left].map(|hand| w.player.weapon_in(hand)), [None, None]);
        assert_eq!(w.player.slung_arms(), [Some(Weapon::Sword), None]);
        assert!(w.lost.iter().any(|l| l.placed_arm().is_some_and(|(a, _)| a == Weapon::Greatsword)));
        w.step(&Input { kick: true, ..Default::default() });
        assert_eq!(w.player.act, crate::Act::Kick);
        w.audit().unwrap();
    }

    #[test]
    fn throwing_a_held_weapon_preserves_the_body_until_it_is_taken_back() {
        let mut w = World::lab(7);
        w.mobs.clear();
        w.lab_stand(8.5, 6.5);
        let arm = Weapon::Greatsword;
        let k = arm as usize;
        let made = Make::roll(230, 3, arm);
        w.player.weapons = vec![Weapon::Sword, arm];
        assert!(w.equip(arm).is_empty());
        crate::loot::Loot::put(&mut w.player.loot, arm, made);
        w.player.gear.dull[k] = 0.25;
        let belt = w.player.items.clone();
        let press = Input { aim: Some(0.), throw_arm: true, ..Default::default() };
        let saved = crate::tape::Given::from(&press);
        assert!(saved.input().throw_arm);
        w.step(&saved.input());
        assert_eq!(w.player.items, belt);
        assert!(!w.player.weapons.contains(&arm));
        let lost = w.lost.iter().find(|l| l.placed_arm().is_some_and(|(a, _)| a == arm)).expect("the weapon left the hand");
        assert!(lost.v.0 > 0. && lost.at.0 > 8.5);
        let id = lost.id;
        let mut w = World::save_unpack(&w.save_pack()).0.expect("the airborne blade survives a save");
        assert!(w.lost.iter().any(|l| l.id == id && l.placed_arm().is_some()));
        for _ in 0..180 {
            if w.lost.iter().any(|l| l.id == id && l.rests) { break; }
            w.step(&Input::default());
        }
        let landed = w.lost.iter().find(|l| l.id == id && l.rests).expect("the thrown weapon lands");
        let (x, y) = (landed.at.0, landed.at.1);
        w.lab_stand(x, y);
        let take = Input { aim: Some(0.), pitch: -1.32, use_: true, ..Default::default() };
        w.step(&take);
        assert!(!w.lost.iter().any(|l| l.id == id), "{:?}", w.prompt);
        assert_eq!((w.player.weapon, w.player.loot.get(arm), w.player.gear.dull[k]), (arm, Some(made), 0.25));
        w.audit().unwrap();
    }

    #[test]
    fn bulky_finds_need_a_hand_and_can_be_recovered_after_throwing() {
        let mut w = World::lab(7);
        w.mobs.clear();
        w.sim.lab = false;
        w.player.weapons = vec![Weapon::Sword, Weapon::Pistol];
        w.lab_stand(8.5, 6.5);
        let greatsword = Make::roll(230, 3, Weapon::Greatsword);
        let spear = Make::roll(231, 3, Weapon::Spear);
        let (x, y) = (w.player.x, w.player.y);
        w.drop_make(greatsword, x, y);
        let blade = w.lost.last().unwrap().id;
        w.take_up(blade);
        assert!(w.player.arm_assigned(Weapon::Greatsword));
        assert_eq!(w.player.loot.get(Weapon::Greatsword), Some(greatsword));
        let hand = Hand::ALL.into_iter().find(|&hand| w.player.weapon_in(hand) == Some(Weapon::Greatsword)).unwrap();
        assert!(!w.stow_arm(Weapon::Greatsword));
        assert!(!w.equip_in(hand, Weapon::Pistol).is_empty());
        w.drop_make(spear, x, y);
        let other = w.lost.last().unwrap().id;
        w.take_up(other);
        assert!(!w.player.weapons.contains(&Weapon::Spear));
        assert!(w.lost.iter().any(|l| l.id == other && l.find() == Some(spear)));
        assert!(w.lay_arm(Weapon::Greatsword));
        w.take_up(other);
        assert!(w.player.arm_assigned(Weapon::Spear));
        assert!(w.player.loot.offer.is_none());
        assert_eq!(w.player.loot.get(Weapon::Spear), Some(spear));
    }

    #[test]
    fn switching_between_two_held_weapons_selects_the_other_without_swapping_hands() {
        let mut w = World::lab(7);
        w.mobs.clear();
        w.sim.lab = false;
        w.player.weapons = vec![Weapon::Sword, Weapon::Pistol];
        assert!(w.equip_in(Hand::Left, Weapon::Pistol).is_empty());
        w.step(&Input { next: true, ..Default::default() });
        assert_eq!(w.player.weapon_hand(), Hand::Left);
        assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
        assert_eq!(w.player.weapon_in(Hand::Left), Some(Weapon::Pistol));
        w.step(&Input { throw_arm: true, ..Default::default() });
        assert_eq!(w.player.weapon_in(Hand::Right), Some(Weapon::Sword));
        assert_eq!(w.player.weapon_in(Hand::Left), None);
        assert_eq!(w.lost.last().unwrap().placed_arm().map(|(weapon, _)| weapon), Some(Weapon::Pistol));
    }

    #[test]
    fn an_empty_hand_stays_empty_even_with_a_weapon_on_the_strap() {
        let mut w = World::lab(7);
        w.mobs.clear();
        w.player.weapons = vec![Weapon::Sword, Weapon::Bow];
        assert_eq!(w.player.weapon, Weapon::Sword);
        assert!(w.stow_arm(Weapon::Sword));
        assert_eq!(w.player.slung_arms(), [Some(Weapon::Sword), Some(Weapon::Bow)]);
        assert!(w.player.weapon_in(Hand::Right).is_none());
        let mut w = World::save_unpack(&w.save_pack()).0.expect("the empty hand survives a save");
        w.step(&Input { attack: true, ..Default::default() });
        assert_eq!(w.player.arms.hand_blow(), Some(crate::fists::Blow::Punch));
        assert!(w.player.weapon_in(Hand::Right).is_none());
        for _ in 0..30 { w.step(&Input::default()); }
        assert!(w.equip(Weapon::Sword).is_empty());
        w.step(&Input { throw_arm: true, aim: Some(0.), ..Default::default() });
        assert_eq!(w.player.slung_arms(), [None, Some(Weapon::Bow)]);
        assert!(w.player.weapon_in(Hand::Right).is_none());
        assert!(w.equip(Weapon::Bow).is_empty());
        w.step(&Input { throw_arm: true, aim: Some(0.), ..Default::default() });
        assert!(w.player.weapons.is_empty());
        assert!(World::save_unpack(&w.save_pack()).0.unwrap().player.weapon_in(Hand::Right).is_none());
    }

    #[test]
    fn a_laid_weapon_keeps_its_work_through_a_save_and_is_taken_once() {
        let mut w = World::lab(7);
        w.mobs.clear();
        let arm = Weapon::Greatsword;
        let k = arm as usize;
        let made = Make::roll(230, 3, arm);
        w.player.weapons = vec![Weapon::Sword, Weapon::Pistol, arm];
        crate::loot::Loot::put(&mut w.player.loot, arm, made);
        w.player.gear.dull[k] = 0.25;
        w.player.gear.fittings[k] = Fitting::Slid;
        assert!(w.equip_in(Hand::Left, arm).is_empty());
        assert_ne!(w.player.weapon, arm);
        let action = Between::LayArm(arm);
        Between::from_text(&action.text()).unwrap().on(&mut w);
        assert!(!w.player.weapons.contains(&arm));
        assert_eq!(w.player.weapon_in(Hand::Left), None);
        let l = w.lost.last_mut().unwrap();
        let id = l.id;
        l.t = crate::tuning::gear::SUIT_LASTS + 1.;
        for _ in 0..100 { w.step(&Input::default()); }
        let mut w = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{}", w.save_why_not()));
        let l = w.lost.iter().find(|l| l.id == id).unwrap();
        assert!(l.rests && l.find().is_none());
        assert_eq!(l.placed_arm(), Some((arm, Fitting::Slid)));
        w.player.weapons.push(arm);
        w.take_up(id);
        assert!(w.lost.iter().any(|l| l.id == id), "a second copy cannot be taken");
        w.player.weapons.retain(|a| *a != arm);
        w.events.clear();
        w.take_up(id);
        w.take_up(id);
        let draws: Vec<_> = w.events.iter().filter_map(|e| e.weapon_draw()).collect();
        assert_eq!(draws.len(), 1);
        assert_eq!((draws[0].weapon, draws[0].from), (arm, crate::wield::DrawFrom::Floor));
        assert!(!w.lost.iter().any(|l| l.id == id));
        assert_eq!(w.player.weapons.iter().filter(|a| **a == arm).count(), 1);
        assert_eq!(w.player.loot.get(arm), Some(made));
        assert_eq!(w.player.gear.dull[k], 0.25);
        assert_eq!(w.player.gear.fittings[k], Fitting::Slid);
        w.audit().unwrap();
    }
    #[test]
    fn a_found_weapon_keeps_the_char_on_its_shaft_and_one_without_a_shaft_has_none() {
        for (piece, keeps) in [("WPick:0:whole", true), ("WSword:0:whole", false)] {
            let mut g = World::new(5, crate::Delver::ALL[0]).player.gear;
            assert!(g.piece_from(Some(piece)), "{piece}");
            g.blades[FOUND].char = 0.25;
            let told = g.blades_text();
            g.blades_from(&told);
            assert!(g.piece_from(Some(piece)));
            assert_eq!(g.blades[FOUND].char, if keeps { 0.25 } else { 0. }, "{piece}");
        }
    }
}
