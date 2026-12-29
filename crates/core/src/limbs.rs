//! What the player is made of. There are four places in them, and each is flesh, or a stuff that has taken its place there.
//! Nothing here says what an iron arm does: the bank says what iron is, and what that comes to in an arm is worked out the
//! same way for every stuff. Flesh is always found beneath, so nobody is ever without a hand.
//!
//! It is one anatomy with `wounds`: `World::limb_hit` says which limb a blow finds, and both go by it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::craft::{Job, Work, edge_rgb, named};
use crate::ether::{Body, Cut, Skin};
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::heat::{BRITTLE, COOLS, EVERY};
use crate::tuning::limbs::*;
use crate::tuning::wounds::LOW;
use crate::wounds::Strike;
use gem_matter::bank::{ALIGHT, SEARING, acts, degrees, shines};
use gem_matter::breaks::Breaks;
use gem_matter::{Act, Figure, Meet, Part, Stuff, V, Zone, meet, plan, pose, yaw};

/// Where in a body a stuff can take its place. `Hands` is the arm that holds no weapon: it carries the lantern, and the shield.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Place { Hands, Legs, Skin, Blood }
crate::pack::pack_all!(Place);
impl Place {
    pub const ALL: [Place; 4] = [Place::Hands, Place::Legs, Place::Skin, Place::Blood];
    pub fn name(self) -> &'static str { ["left arm", "legs", "skin", "blood"][self as usize] }
    /// Which place a zone of the body belongs to.
    fn of(z: Zone) -> Place { match z { Zone::ArmL => Place::Hands, Zone::LegL | Zone::LegR => Place::Legs, _ => Place::Skin } }
}

/// A stuff in a place, and how it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limb { pub stuff: Stuff, /// Grains of it, of `TAKES`.
    pub left: u16, /// In the steps of `bank::degrees`, up to `ALIGHT`.
    pub heat: f32, /// Seconds for which it is still brittle.
    pub frail: f32 }
crate::pack::pack!(Limb { stuff, left, heat, frail });
impl Limb {
    pub fn new(stuff: Stuff, left: u16) -> Limb { Limb { stuff, left: left.clamp(1, TAKES), heat: 0., frail: 0. } }
    pub fn share(&self) -> f32 { self.left as f32 / TAKES as f32 }
    /// As good as open fire to whatever it touches.
    pub fn sears(&self) -> bool { acts(self.stuff, self.heat as u8) == Stuff::Ember }
    /// The share of all its grains that one ordinary blow takes off it: less the harder it is, and more if it does not ring.
    fn chips(&self) -> f32 { CHIPS / self.stuff.row().edge * if self.stuff.breaks() == Breaks::Rings { 1. } else { CRUMBLES } }
}
/// Whether a mould makes a limb of it: it takes warmth, does not burn or run off, and gives before it cracks.
pub fn casts(s: Stuff) -> bool { holds_hot(s) && s.breaks() == Breaks::Rings && s.hone().is_some() }
/// Whether it can be held in the coals and only be hot afterwards.
fn holds_hot(s: Stuff) -> bool { let r = s.row(); r.warmth.takes > 0. && r.warmth.melts.is_none() && r.tinder == 0. }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limbs([Option<Limb>; 4]);
crate::pack::pack_tuple!(Limbs 0 a);
impl Limbs {
    /// Flesh but for one place.
    pub fn only(p: Place, l: Limb) -> Limbs { let mut a = [None; 4]; a[p as usize] = Some(l); Limbs(a) }
    /// None for flesh.
    pub fn of(&self, p: Place) -> Option<&Limb> { self.0[p as usize].as_ref() }
    pub fn all(&self) -> impl Iterator<Item = (Place, &Limb)> { Place::ALL.into_iter().filter_map(|p| Some((p, self.of(p)?))) }
    /// What it all weighs beyond what flesh would there, in grains of stone. Below 0 for who is lighter than flesh.
    pub fn weighs(&self) -> f32 { self.all().map(|(_, l)| l.left as f32 * (l.stuff.weighs() - Stuff::Flesh.weighs())).sum() }
    /// How much further the player's steps are heard, for that.
    pub fn loud(&self) -> f32 {
        // What grows swallows a step on a body as it does on the floor.
        let hush = self.all().filter_map(|(_, l)| Some(l.stuff.row().grows?.hush * l.share())).fold(0., Alike::larger);
        (1. + CLANKS * (self.weighs() / (TAKES as f32 * (Stuff::Iron.weighs() - Stuff::Flesh.weighs()))).larger(0.)) * (1. - hush)
    }
    /// How much of the light that falls on the player is lost on what grows on them, 0 to 1, for as long as they keep still.
    pub fn hides(&self) -> f32 { self.of(Place::Skin).filter(|l| l.stuff.row().grows.is_some()).map_or(0., |l| HIDES * l.share()) }
    /// Whether poison finds anything in the player's veins to go round with: what mixes with water does it, as in anybody.
    pub fn quick(&self) -> bool { let s = self.bleeds(); !crate::poison::sickens(s) && meet(s, Stuff::Water).is_some_and(|m| m.0 == Meet::Foul) }
    /// What runs out of the player where they are open.
    pub fn bleeds(&self) -> Stuff { self.of(Place::Blood).map_or(Stuff::Blood, |l| l.stuff) }
    /// Changes whenever what it looks like does.
    pub fn look(&self) -> u64 { self.0.iter().fold(0u64, |n, l| n.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(l.map_or(0, |l| (1 + l.stuff as u64) | ((l.left as u64).div_ceil(8) << 8) | ((l.heat as u64 / 8) << 16) | (((l.frail > 0.) as u64) << 24)))) }

    pub(crate) fn audit(&self) -> Result<(), String> { match self.all().find(|(_, l)| l.left == 0 || l.left > TAKES || !(0. ..=ALIGHT as f32).contains(&l.heat) || !(0. ..=BRITTLE_FOR).contains(&l.frail) || l.stuff == Stuff::Flesh) { Some(l) => Err(format!("a limb that cannot be: {l:?}")), None => Ok(()) } }
    /// A word for the checkpoint, and back. Whatever makes no sense is flesh.
    pub(crate) fn to_text(&self) -> String {
        let v: Vec<String> = self.all().map(|(p, l)| format!("{p:?}:{:?}:{}:{}:{}", l.stuff, l.left, l.heat, l.frail)).collect();
        format!("limbs={}", if v.is_empty() { "flesh".into() } else { v.join(",") })
    }
    pub(crate) fn from_text(s: Option<&str>) -> Limbs {
        let mut all = Limbs::default();
        for w in s.unwrap_or("").split(',') {
            let v: Vec<&str> = w.split(':').collect();
            let [p, stuff, left, heat, frail] = v[..] else { continue };
            let (Some(p), Some(stuff), Ok(left), Ok(heat), Ok(frail)) = (Place::ALL.into_iter().find(|k| format!("{k:?}") == p), named(stuff), left.parse(), heat.parse(), frail.parse()) else { continue };
            let one = Limbs::only(p, Limb { stuff, left, heat, frail });
            if one.audit().is_ok() { all.0[p as usize] = one.0[p as usize]; }
        }
        all
    }
}

pub(crate) fn whim(i: usize, k: u32) -> f32 { ((i as u32 ^ k.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. }
/// How a stuff looks there, for a grain that was `was`: its own colour, with the light and dark of the arm still in it.
pub(crate) fn tint(l: &Limb, was: [u8; 3], i: usize) -> ([u8; 3], u8) {
    let lum = was.iter().map(|c| *c as f32).sum::<f32>() / 765.;
    let k = (0.32 + 1.3 * lum).smaller(0.95) * (0.88 + 0.24 * whim(i, 5));
    let pale = if l.frail > 0. { 0.35 } else { 0. };
    let rgb = edge_rgb(l.stuff).map(|c| { let c = c as f32 * k; (c + (215. - c) * pale).clamp(0., 255.) as u8 });
    shines(rgb, l.heat as u8).unwrap_or((rgb, 0))
}
/// Those places, the ones that hold out longest first: it goes in flakes, as plates do.
fn flakes(f: Figure, of: impl Fn(Zone) -> bool) -> Vec<usize> {
    let p = plan(f);
    let k = 1. / (p.grain * 4.);
    let c = |v: f32| (v * k).floor() as i32 as u32;
    let mut all: Vec<(f32, usize)> = p.slots.iter().enumerate().filter(|(_, s)| of(s.zone) && !s.worn).map(|(i, s)| (whim((s.part as u32 ^ c(s.at.0).wrapping_mul(31) ^ c(s.at.1).wrapping_mul(1009) ^ c(s.at.2).wrapping_mul(9176)) as usize, 1) + 0.15 * whim(i, 7), i)).collect();
    all.sort_by(|a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)));
    all.into_iter().map(|a| a.1).collect()
}
/// Repaints a body with what it is made of: the player's own hands, or the whole figure as somebody else sees it. Where that is
/// gone there is a person under it. What runs in the veins is not seen before it runs out.
pub fn dress(b: &mut Body, f: Figure, limbs: &Limbs) {
    // Hands by themselves have a heart as well, somewhere in the middle, and it is not theirs.
    let trunk = plan(f).slots.iter().any(|s| s.zone == Zone::Torso);
    // A skin lies over all of it, and in patches, for one is still in it; and an arm or a leg of something is that all through.
    for (p, most) in [(Place::Skin, SKIN_COVERS), (Place::Hands, 1.), (Place::Legs, 1.)] {
        let Some(l) = limbs.of(p) else { continue };
        let all = flakes(f, |z| match p {
            Place::Hands => z == Zone::ArmL,
            Place::Legs => matches!(z, Zone::LegL | Zone::LegR),
            _ => matches!(z, Zone::ArmL | Zone::ArmR) || trunk && !matches!(z, Zone::Held | Zone::Loose),
        });
        for &i in &all[..(all.len() as f32 * l.share() * most).ceil() as usize] {
            let s = &mut b.skin[i];
            if s.held { ((s.rgb, s.glow), s.stuff) = (tint(l, s.rgb, i), l.stuff); }
        }
    }
}

impl World {
    /// Where on the player a blow from (fx, fy) lands. The weapon is in the right hand. What came from nowhere in particular
    /// came from in front.
    pub(crate) fn limb_hit(&self, s: &Strike, fx: f32, fy: f32) -> Zone {
        let p = &self.player;
        let side = if (fx, fy) == (p.x, p.y) { 0. } else { ((fy - p.y).arctangent2(fx - p.x) - p.face).sine() };
        if s.h < LOW { Zone::LegL } else if side < -0.3 { Zone::ArmL } else { Zone::ArmR }
    }
    fn limb_said(&mut self, kind: Ev, p: Place, s: Stuff, n: f32) { self.events.push(Event { kind, x: self.player.x, y: self.player.y, h: 1., n, cells: p as u64 | (s as u64) << 8, mob: None }); }
    /// So many grains of a place come off it, and lie on the floor as what they were unless they were `eaten`.
    pub(crate) fn limb_loses(&mut self, p: Place, n: u16, eaten: bool) {
        let Some(l) = &mut self.player.limbs.0[p as usize] else { return };
        let (s, n) = (l.stuff, n.smaller(l.left));
        l.left -= n;
        let (left, share) = (l.left, l.share());
        if left == 0 { self.player.limbs.0[p as usize] = None; }
        let (x, y, a) = (self.player.x, self.player.y, self.player.face);
        if !eaten { self.edge_dust(s, n, x, y, a + std::f32::consts::PI); }
        if left > 0 { return self.limb_said(Ev::LimbChips, p, s, share); }
        self.limb_said(Ev::LimbGoes, p, s, 0.);
        self.say(format!("The last of the {} is gone from your {}. There is flesh under it.", s.row().name, p.name()));
    }
    /// A blow has landed there, having cost `n` hearts. True if what it found was not flesh: then nothing bleeds there and
    /// nothing is shaken, and what it did find pays.
    pub(crate) fn limb_struck(&mut self, at: Zone, s: &Strike, n: i32, fx: f32, fy: f32) -> bool {
        let p = Place::of(at);
        let Some(l) = self.player.limbs.of(p).copied() else { if n > 0 { self.limb_spills(n, fx, fy); } return false };
        // Plates that stopped it were in the way.
        if n == 0 { return true; }
        if meet(s.stuff, l.stuff) == Some((Meet::Eat, true)) { self.limb_eaten(p, s.stuff, SPLASHED); return true; }
        if l.frail > 0. && s.force.weight >= HEAVY { self.limb_off(p); return true; }
        let shatters = l.stuff.breaks() == Breaks::Shatters && crate::gear::turns(s.stuff);
        let lost = if shatters { TAKES } else { (TAKES as f32 * l.chips() * s.force.weight).ceil() as u16 };
        let (x, y) = (self.player.x, self.player.y);
        self.events.push(Event { kind: Ev::Clang, x, y, h: s.h, n: (l.stuff.row().edge / Stuff::Iron.row().edge).smaller(1.), ..Default::default() });
        self.limb_loses(p, lost, false);
        true
    }
    /// Flesh was opened. What runs in it goes on the floor, and further towards whoever did it, if it is not blood: that is seen to elsewhere.
    fn limb_spills(&mut self, n: i32, fx: f32, fy: f32) {
        let Some(s) = self.player.limbs.of(Place::Blood).map(|l| l.stuff) else { return };
        let (x, y) = (self.player.x, self.player.y);
        let (dx, dy) = (fx - x, fy - y);
        let k = SPURTS / dx.hypotenuse(dy).larger(SPURTS);
        self.pour(s, x + dx * k, y + dy * k, SPILLS * n as f32);
        self.limb_loses(Place::Blood, (TAKES as f32 * SPENT) as u16, true);
    }
    /// The player has been burnt: whatever in them burns has burnt too.
    pub(crate) fn limbs_scorched(&mut self) {
        for p in Place::ALL { if self.player.limbs.of(p).is_some_and(|l| l.stuff.row().tinder > 0.) { self.limb_loses(p, (TAKES as f32 * SCORCHED) as u16, true); } }
    }
    /// Something takes a place. What was there falls out of it.
    pub(crate) fn limb_set(&mut self, p: Place, l: Limb) {
        if self.player.limbs.of(p).is_some() { self.limb_loses(p, TAKES, false); }
        self.player.limbs.0[p as usize] = Some(l);
        self.limb_said(Ev::LimbSets, p, l.stuff, l.share());
    }
    pub(crate) fn limb_grows(&mut self, p: Place, n: u16) { if let Some(l) = &mut self.player.limbs.0[p as usize] { l.left = (l.left + n).smaller(TAKES); } }
    /// What eats it has touched it.
    fn limb_eaten(&mut self, p: Place, by: Stuff, share: f32) { self.limb_bitten(p, by, (TAKES as f32 * share).ceil() as u16); }
    /// The same, for so many grains of it.
    fn limb_bitten(&mut self, p: Place, by: Stuff, n: u16) {
        let Some(s) = self.player.limbs.of(p).map(|l| l.stuff) else { return };
        let (x, y) = (self.player.x, self.player.y);
        self.came(by, s, x, y);
        self.limb_loses(p, n, true);
    }
    /// It breaks off whole, and lies there as an arm.
    fn limb_off(&mut self, p: Place) {
        let Some(l) = self.player.limbs.0[p as usize].take() else { return };
        let (f, face) = (Figure::Vagrant, self.player.face);
        let (bp, mine) = (plan(f), |z: Zone| Place::of(z) == p);
        let mut body = Body::of(f, false, 0);
        let mut n = 0u32;
        for (i, s) in bp.slots.iter().enumerate().filter(|(_, s)| mine(s.zone) && !s.worn) {
            let (rgb, glow) = tint(&l, s.rgb, i);
            body.put(bp, i, Skin { rgb, stuff: l.stuff, held: true, heat: l.heat as u8, glow, frail: 0, worth: 0. });
            n += 1;
        }
        // The figure has more places than the limb had grains. What is over was made out of nothing, and goes back to it first.
        let (x, y) = (self.player.x, self.player.y);
        if n > l.left as u32 { self.sim.owing[l.stuff as usize] += n - l.left as u32; } else { self.edge_dust(l.stuff, l.left - n as u16, x, y, face); }
        let mut parts = vec![];
        pose(f, Act::Idle, 0., &mut parts);
        let turn = yaw(face);
        for q in &mut parts { *q = Part { at: turn.go(q.at) + V(x, y, 0.), turn: turn.then(q.turn) }; }
        let sum = body.skin.iter().zip(&bp.slots).filter(|(s, _)| s.held).fold(V::default(), |a, (_, s)| a + parts[s.part as usize].put(s.at));
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        let out = face - 1.2;
        self.lost.push(crate::lost::Lost { id, figure: f, body, parts, at: sum * (1. / n.max(1) as f32), v: V(out.cosine() * 1.4, out.sine() * 1.4, 2.2), spin: V(3., -2., 4.), rests: false, t: 0., owner: u32::MAX, suit: None, shard: None, wear: None, limp: None });
        self.limb_said(Ev::LimbGoes, p, l.stuff, 1.);
        self.say(format!("The {} was brittle, and it is off at the shoulder. Your own arm is under it.", l.stuff.row().name));
    }

    // ------------------------------------------------------------ what a foot is
    /// What a kick does besides sending somebody off: harm, by the weight of the foot. None for one of flesh, or no heavier.
    pub fn stamp(&self) -> Option<i32> {
        let l = self.player.limbs.of(Place::Legs)?;
        let n = (l.stuff.weighs() * l.share() * FIST).round() as i32;
        (n > 0).then_some(n.smaller(FIST_MOST))
    }
    pub(crate) fn stamp_sears(&self) -> bool { self.player.limbs.of(Place::Legs).is_some_and(|l| l.sears()) }
    /// It lands along a line, and not as an edge does.
    pub(crate) fn punches(&self, angle: f32, ground: f32) -> Cut { self.aimed_at(angle, true, ground) }
    /// It went into somebody: what runs in them is on it now.
    pub(crate) fn stamp_wets(&mut self, m: &Mob) {
        let (Some(sap), Some(l)) = (m.sap(), self.player.limbs.of(Place::Legs)) else { return };
        if meet(sap, l.stuff) == Some((Meet::Eat, true)) { self.limb_eaten(Place::Legs, sap, WETTED); }
    }
    /// The kick is over. What it was done with wears by it, and if it met nothing and was aimed at water, that cools it.
    pub(crate) fn stamp_wears(&mut self, any: bool, reach: f32) {
        let Some(l) = self.player.limbs.of(Place::Legs).copied() else { return };
        if any { if l.stuff.breaks() != Breaks::Rings { self.limb_loses(Place::Legs, (TAKES as f32 * l.chips() * 0.5).ceil() as u16, false); } return; }
        if let Some((x, y)) = self.floor_ahead(reach) && self.doused_at(x, y) { self.limb_quenched(Place::Legs, x, y); }
    }

    // ------------------------------------------------------------ warmth
    pub(crate) fn limb_quenched(&mut self, p: Place, x: f32, y: f32) {
        let bath = self.bath_at(x, y).unwrap_or(Stuff::Water);
        let Some(l) = &mut self.player.limbs.0[p as usize] else { return };
        if l.heat <= 0. { return; }
        let sharp = degrees(l.heat as u8) > Stuff::Water.row().warmth.boils.unwrap_or(f32::MAX) && meet(l.stuff, bath) == Some((Meet::Temper, true));
        l.heat = 0.;
        if !sharp { return; }
        l.frail = BRITTLE_FOR;
        let s = l.stuff;
        self.came(s, bath, x, y);
        self.steam(x, y);
        self.say(format!("It screams in the {}. The {} is brittle now, for a while: let nothing heavy find it.", bath.row().name, s.row().name));
    }
    /// Whether the coals there would do anything for a foot that does not burn.
    fn limb_heats(&self) -> Option<&Limb> { self.player.limbs.of(Place::Legs).filter(|l| holds_hot(l.stuff) && l.heat < SEARING as f32) }
    /// What Use says of live coals to whoever has such a foot.
    pub(crate) fn offers_coals(&self) -> Option<String> { self.limb_heats().map(|l| format!("Hold your {} foot in the coals", l.stuff.row().name)) }
    pub(crate) fn hold_in_coals(&mut self) {
        let Some(l) = &mut self.player.limbs.0[Place::Legs as usize] else { return };
        l.heat = ALIGHT as f32;
        self.sees_to_fire();
        let (x, y) = (self.player.x, self.player.y);
        self.emit(Ev::BladeLit, x, y, 0.);
        self.say("You feel nothing. It glows to the knee, and will light what it touches.");
    }
    /// Every so often: they cool, and the legs stand in whatever is there.
    pub(crate) fn limbs_step(&mut self) {
        if self.player.limbs.0.iter().all(|l| l.is_none()) || !self.sim.beat.is_multiple_of(EVERY) { return; }
        let (x, y, secs) = (self.player.x, self.player.y, EVERY as f32 * DT);
        let under = self.pools.at(x, y).filter(|p| p.1 > 0.1).map(|p| p.0);
        let (fierce, doused) = (self.fierce(x, y).is_some(), self.doused_at(x, y));
        let mut said = None;
        for p in Place::ALL {
            let Some(l) = &mut self.player.limbs.0[p as usize] else { continue };
            let takes = l.stuff.row().warmth.takes;
            l.frail = (l.frail - secs).larger(0.);
            if p == Place::Legs && fierce && holds_hot(l.stuff) {
                let was = l.heat;
                l.heat += (ALIGHT as f32 - l.heat) * (takes * secs).smaller(1.);
                if l.share() >= BEARS { said = if was <= 0. { Some((l.stuff, false)) } else if was < TELLS && l.heat >= TELLS { Some((l.stuff, true)) } else { said }; }
            } else if l.heat > 0. { l.heat = (l.heat - (l.heat * takes * COOLS * secs).larger(0.5)).larger(0.); }
            if p != Place::Legs { continue; }
            let s = l.stuff;
            if doused { self.limb_quenched(p, x, y); }
            if let Some(u) = under && meet(u, s) == Some((Meet::Eat, true)) {
                // A splash is spent by itself. What they stand in has to pay for it.
                let n = self.acid_bites(x, y, u, (TAKES as f32 * (STEEPED * secs)).ceil() as usize);
                if n > 0 { self.limb_bitten(p, u, n as u16); }
            }
        }
        if let Some((s, soon)) = said {
            let s = s.row().name;
            self.say(if soon { format!("The heat has come through the {s}. Get out of it.") } else { format!("You stand in it to the knees. The {s} takes it, for now.") });
        }
    }
    /// Whether what the player stands on is hot and their legs do not mind yet: they are of something that only grows warm by it, there
    /// is enough of it round the flesh, and it does not sear by itself so far. How long that is, is in the bank: iron takes warmth fast, stone does not.
    pub(crate) fn legs_bear(&self) -> bool { self.player.limbs.of(Place::Legs).is_some_and(|l| holds_hot(l.stuff) && l.share() >= BEARS && !l.sears()) }
    /// Whether a charge that near would sooner go through the player than past them: metal draws it.
    pub(crate) fn draws_charge(&self) -> bool { self.player.limbs.all().any(|(p, l)| p != Place::Blood && l.stuff.breaks() == Breaks::Rings) }

    // ------------------------------------------------------------ the mould
    /// What the forge would make of the left leg, how many grains that takes and how much ether; and whether there is as much.
    pub fn moulds(&self) -> Option<(Stuff, u16, i32, bool)> {
        let p = &self.player;
        let on = p.limbs.of(Place::Legs);
        Stuff::ALL.into_iter().filter(|s| casts(*s)).find_map(|s| {
            let had = on.filter(|l| l.stuff == s).map_or(0, |l| l.left);
            // Whoever has a leg of something else wears that one out first.
            if on.is_some_and(|l| l.stuff != s) || had as f32 > TAKES as f32 * MENDS_UNDER { return None; }
            let (n, ether) = (TAKES - had, (ETHER * (TAKES - had) as f32 / TAKES as f32).ceil() as i32);
            let has = p.craft.store.of(s);
            // Not a word of it to whoever has next to nothing of the stuff.
            (has >= n.smaller(TAKES / 4)).then_some((s, n, ether, has >= n && p.ether >= ether as f32))
        })
    }
    /// What the table lists for the player's own body: at the forge a mould, and at any fire the foot that can be held in it.
    pub(crate) fn limb_jobs(&self, coals: bool) -> Vec<Job> {
        let fire = coals || self.target().is_some_and(|(t, _)| self.is_forge(t));
        let mut jobs = vec![];
        if fire && !coals && let Some((s, n, ether, ok)) = self.moulds() { jobs.push(Job { work: Work::Mould(s), can: if ok { Ok(()) } else { Err(format!("That takes {n} grains of {} and {ether} ether.", s.row().name)) } }); }
        if fire && self.limb_heats().is_some() { jobs.push(Job { work: Work::Heat, can: Ok(()) }); }
        jobs
    }
    pub(crate) fn offers_mould(&self) -> Option<(String, bool)> {
        let (s, n, ether, ok) = self.moulds()?;
        let name = s.row().name;
        Some((if self.player.limbs.of(Place::Legs).is_some() { format!("Fill what is missing of your {name} leg ({n} {name}, {ether} ether)") } else if ok { format!("Put your left leg in the mould ({n} {name}, {ether} ether)") } else { format!("A mould as long as a leg. It would take {n} {name} and {ether} ether") }, ok))
    }
    pub(crate) fn mould(&mut self) {
        let Some((s, n, ether, true)) = self.moulds() else { return };
        if !self.player.craft.store.spend(s, n) { return; }
        self.player.ether -= ether as f32;
        self.sees_to_fire();
        let (new, x, y) = (self.player.limbs.of(Place::Legs).is_none(), self.player.x, self.player.y);
        self.player.limbs.0[Place::Legs as usize] = Some(Limb { heat: SEARING as f32 - 1., ..Limb::new(s, TAKES) });
        self.limb_said(Ev::LimbSets, Place::Legs, s, 1.);
        self.noise(x, y, crate::tuning::noise::SMASH, true);
        if new { self.say(format!("It does not hurt for long. The leg is {}: it is heavy, it is loud, and it is yours.", s.row().name)); }
    }

    /// For the lab: a place of that stuff, so much of a whole one. 0 for flesh.
    pub fn lab_limb(&mut self, p: Place, s: Stuff, share: f32) { let n = (share * TAKES as f32) as u16; self.player.limbs.0[p as usize] = (n > 0).then(|| Limb::new(s, n)); }
    /// The save as it would be if the floor began now.
    pub fn lab_checkpoint(&mut self) { self.write_checkpoint(); }
    /// And as hot or as brittle as wanted.
    pub fn lab_limb_is(&mut self, p: Place, heat: f32, frail: f32) { if let Some(l) = &mut self.player.limbs.0[p as usize] { (l.heat, l.frail) = (heat, frail); } }
}
/// Seconds for which quenched iron stays brittle anywhere.
pub const BRITTLE_FOR: f32 = BRITTLE as f32 * EVERY as f32 * DT;
