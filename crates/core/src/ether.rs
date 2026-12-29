//! What everything down there is made of: grains. A grain is one coloured pixel of some stuff, and it is either held in a
//! place on a body or free, with a position, a speed and a mind of its own. A creature is a blueprint that grains are
//! holding to; a blow lets some of them go. What is let go still exists, and goes to whoever is nearest and wants it: you,
//! the thing it came off, or the other loose ones. Fire is the only thing that ends it.
//!
//! One rule keeps the books straight: a grain is worth the same whoever has it, and one of them has it.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::nav::clear;
use crate::pack::{In, Out, Pack, Shape, column, columns};
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::ether::*;
use crate::tuning::tumble::{STEPS, STRIDE};
use crate::tuning::{DT, EYE_H, beings::CRACKED, heat::{BRITTLE_COSTS, LOOSE_COOLS}, noise};
use crate::blows::Thrust;
use crate::tuning::blows::{BRUISES, HEARD, SKIDS};
use gem_matter::bank::ALIGHT;
use gem_matter::{Act, Can, Figure, GRAIN, Meet, Part, Plan, Stuff, V, Zone, able, anatomy, meet, plan, pose, span, strike, yaw};

pub fn figure(kind: MobKind) -> Figure {
    use MobKind::*;
    match kind { Warden => Figure::Warden, Bonehand => Figure::Bonehand, Cutpurse => Figure::Cutpurse, Harrier => Figure::Harrier, Keeper => Figure::Keeper, Reaper => Figure::Reaper, Crown => Figure::Crown, Husk => Figure::Husk, Rat => Figure::Rat, Toad => Figure::Toad, Moth => Figure::Moth, Bats => Figure::Bat, Wisp => Figure::Wisp, Sentry => Figure::Sentry,
        Louse => Figure::Louse, Stoat => Figure::Stoat,
        Golem => Figure::Golem, Clockwork => Figure::Clockwork, Slime => Figure::Slime, Gob => Figure::Gob,
        Smith => Figure::Smith, Lamplighter => Figure::Lamplighter, Watcher => Figure::Watcher, Outfitter => Figure::Outfitter,
        Olm => Figure::Olm, Chiton => Figure::Chiton,
        Cinder => Figure::Cinder, Prism => Figure::Prism, Briar => Figure::Briar, Mimic => Figure::Mimic,
        k => crate::kept::figure(k).expect("whoever is not named here is a sheet") }
}
/// The same in the armour it died in, if it has that on.
pub fn dressed(kind: MobKind, clad: bool) -> Figure { if clad { Figure::Ironhand } else { figure(kind) } }
/// Whether a creature comes apart at all. The Keeper is one stone.
pub fn parts(kind: MobKind) -> bool { anatomy(figure(kind)).apart }
/// Whether loose grains climb onto it. What the Crown loses it has lost.
fn knits(kind: MobKind) -> bool { let a = anatomy(figure(kind)); a.apart && !a.sheds }
/// What is left of its heat when it is fixed to a body: what burns goes out, and only what holds warmth keeps any.
fn kept(s: Stuff, heat: u8) -> u8 { if heat > ALIGHT || s.row().warmth.takes <= 0. { 0 } else { heat } }
/// Whether it can take fire. The Wardens are iron, and what fire there is in them is their own.
pub fn burnable(kind: MobKind) -> bool { let a = anatomy(figure(kind)); a.apart && !a.fired && !a.hard && !crate::changes::fireproof(kind) }
/// Ether in a whole creature. The Warden's keeps little, or it would be a well.
pub(crate) fn worth(f: Figure) -> f32 { match f { Figure::Warden => 5., Figure::Rat | Figure::Louse | Figure::Toad => 2., Figure::Stoat => 4., Figure::Harrier => 16., Figure::Bonehand | Figure::Ironhand | Figure::Cutpurse => 12.,
    Figure::Golem => 20., Figure::Clockwork => 8., Figure::Slime => 12., Figure::Gob => 5.,
    Figure::Olm => 8., Figure::Chiton => 4.,
    Figure::Cinder => 14., Figure::Prism => 12., Figure::Briar => 10., Figure::Mimic => 12., f => crate::kept::worth(f) } }
/// What a fire may take from the player: never anything a floor needs. (A chest is wood too.)
pub fn flammable(kind: ThingKind) -> bool { use ThingKind::*; matches!(kind, Barrel | Crate | Table | Shelf | Banner | Web | Tub | Cask | Sac | Sporecap
    | Sluice | Post | Cleat | Boards | Lamppost
    | Oak | Pine | Birch | Bush | Log
    | Cabbage | Herbs | Sunflower | Beans | Trellis | Wicket
    | Wallbow
    | Ledge | Bed | Rind | Gland) }
/// The same of one that stands there: the boards of a gate that is up are in its frame, out of the way of any fire.
pub(crate) fn takes_fire(t: &Thing) -> bool { crate::cages::burns(t) && !(t.kind == ThingKind::Sluice && t.t > 0.5)
    || t.kind == ThingKind::Coffer && crate::hoard::Case::of(t).burns() }
/// What is in one place on a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin { pub rgb: [u8; 3], pub stuff: Stuff, pub held: bool, /// How hot, in the steps of `bank::degrees`: to 200 it is only that, above it is alight.
    pub heat: u8, pub glow: u8, /// Quenched, and brittle for so much longer.
    pub frail: u8, pub worth: f32 }
// There are fourteen thousand of them on the Warden.
const _: () = assert!(size_of::<Skin>() == 12);
impl Skin {
    /// The grain that was in this place, by itself again. What runs and is worth nothing is as much as it was in the body, and no drop.
    pub(crate) fn loose(&self, x: f32, y: f32, h: f32, v: (f32, f32, f32), iron: bool) -> Grain { let worth = if self.worth == 0. && self.stuff.row().flow.is_some() { Grain::ITSELF } else { self.worth }; Grain { iron, heat: self.heat as f32 / 255., worth, ..Grain::new(x, y, h, v, self.rgb, self.stuff, Mind::Fly) } }
}

/// The grains a creature is holding. Nothing is stored for one that has never been touched.
#[derive(Clone, Default, Debug)]
pub struct Body { pub skin: Vec<Skin>, pub left: u32, /// Grains held and places there are, by zone.
    zones: [u32; Zone::COUNT], whole: [u32; Zone::COUNT], /// Of what it wears: grains left, and grains there were.
    pub worn: u32, pub clad: u32, /// The same of its armour alone, without what is soft under that: `Slot::plate`.
    pub plated: u32, pub plates: u32, /// The same by what it is worn over.
    over: [u32; Zone::COUNT], laid: [u32; Zone::COUNT], /// How much of what runs in it is still to come out, in drops.
    pub leak: f32, /// How much poison is in its blood: see `poison`.
    pub ill: f32, /// The poison that runs in it by nature has gone out of it: that is there once.
    pub drawn: bool, /// Harm that has done and not dealt yet; below 0, balm that has gone towards mending it.
    pub(crate) sick: f32, /// And how much of it has: only what runs on it cares.
    pub spent: f32, /// Grains alight.
    pub hot: u32, /// Grains that are hot or brittle without burning, when they were last looked at; and harm done by what it wears.
    pub warm: u32, pub(crate) roast: f32, /// Grains taken in since it was last said.
    knit: u32, /// Goes up whenever anything in it changes, and never down: see `changed`.
    pub rev: u32, /// The `rev` at which each `BLOCK` of places last changed.
    stamps: Vec<u32>, /// The stuffs it has places for, one bit each, and the `rev` at which that was so.
    room: (u128, u32), /// What stays on it after it was done.
    pub(crate) stains: crate::stain::Stains, /// How damp it is, where it is not as it was made.
    pub(crate) damps: crate::soaking::Damps,
    /// What Orra worked while the coat was on the counter.
    pub(crate) finish: crate::coat_finish::Finish }
/// Places are watched for change so many at a time.
const BLOCK: usize = 64;
impl Body {
    /// `rev`: that of the body this one takes over from, so that nobody who watched that takes this for old.
    /// One nobody has touched.
    pub fn whole(f: Figure) -> Body { Body::of(f, true, 0) }
    pub(crate) fn of(f: Figure, full: bool, rev: u32) -> Body {
        let l = lean(f);
        let mut b = Body { skin: l.skin.clone(), rev: rev + 1, stamps: vec![rev + 1; l.skin.len().div_ceil(BLOCK)], whole: l.whole, clad: l.clad, plates: l.plates, laid: l.laid, ..Default::default() };
        if full { b.zones = l.whole; b.worn = l.clad; b.plated = l.plates; b.over = l.laid; b.left = l.skin.len() as u32; } else { for s in &mut b.skin { s.held = false; } }
        b
    }
    #[inline]
    pub(crate) fn touch(&mut self, i: usize) { self.rev += 1; self.stamps[i / BLOCK] = self.rev; }
    /// The places that have changed since `rev` was this much, for whoever draws it. 0 asks for all of them.
    pub fn changed(&self, since: u32) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
        let mut k = 0;
        std::iter::from_fn(move || {
            while k < self.stamps.len() && self.stamps[k] <= since { k += 1; }
            let from = k;
            while k < self.stamps.len() && self.stamps[k] > since { k += 1; }
            (k > from).then(|| from * BLOCK..(k * BLOCK).smaller(self.skin.len()))
        })
    }
    #[inline]
    pub(crate) fn drop(&mut self, p: &gem_matter::Slot, i: usize) -> Skin {
        let mut s = self.skin[i];
        if s.held { self.finish.clear(i); s.rgb = self.sees_off(p, i); self.skin[i].rgb = s.rgb; self.touch(i); self.skin[i].held = false; (self.skin[i].heat, self.skin[i].frail) = (0, 0); self.left -= 1; self.zones[p.zone as usize] -= 1; self.worn -= p.worn as u32; self.plated -= p.plate() as u32; self.over[p.over as usize] -= p.worn as u32; if s.heat > 200 { self.hot -= 1; } }
        s
    }
    fn take(&mut self, p: &Plan, i: usize, g: &Grain) {
        if self.skin[i].held { return; }
        self.put(p, i, Skin { rgb: g.rgb, stuff: g.stuff, held: true, heat: kept(g.stuff, (g.heat * 255.) as u8), frail: 0, glow: if g.stuff == Stuff::Ether { 200 } else { 0 }, worth: g.worth });
    }
    /// A place that was empty is not.
    pub(crate) fn put(&mut self, p: &Plan, i: usize, s: Skin) {
        // Warm it may be; what burns goes out.
        self.finish.clear(i);
        self.skin[i] = Skin { held: true, heat: kept(s.stuff, s.heat), ..s };
        self.unstain(i);
        self.warm += (self.skin[i].heat > 0 || s.frail > 0) as u32;
        self.left += 1;
        self.zones[p.slots[i].zone as usize] += 1;
        self.worn += p.slots[i].worn as u32;
        self.plated += p.slots[i].plate() as u32;
        self.over[p.slots[i].over as usize] += p.slots[i].worn as u32;
        self.touch(i);
    }
    /// Takes back what another holds of the same blueprint, where it has room; the rest stays with the other. Says how many.
    pub(crate) fn regain(&mut self, p: &Plan, of: &mut Body) -> usize {
        let gaps: Vec<usize> = (0..self.skin.len()).filter(|i| of.skin[*i].held && !self.skin[*i].held).collect();
        for &i in &gaps {
            let work = of.finish.at(i);
            let s = of.drop(&p.slots[i], i);
            self.put(p, i, s);
            if let Some(work) = work { self.finish.set(i, work); }
            self.inherits(of, i);
        }
        gaps.len()
    }
    /// Grains of something else take the empty places of a zone, from what it hangs on outwards, stuff to its own stuff if there
    /// is any. Gives back those there was no room for.
    pub(crate) fn graft(&mut self, p: &Plan, zone: Zone, mut of: Vec<Skin>) -> Vec<Skin> {
        let n = p.slots.len();
        let here = |i: usize| p.slots[i].zone == zone;
        let mut line: std::collections::VecDeque<usize> = (0..n).filter(|&i| here(i) && p.near[i].iter().any(|j| (*j as usize) < n && !here(*j as usize) && self.skin[*j as usize].held)).collect();
        let (mut seen, mut from) = (vec![false; n], 0);
        for i in &line { seen[*i] = true; }
        while !of.is_empty() {
            let Some(i) = line.pop_front().or_else(|| { while from < n && (seen[from] || !here(from)) { from += 1; } (from < n).then(|| { seen[from] = true; from }) }) else { break };
            if !self.skin[i].held { let k = of.iter().rposition(|s| s.stuff == p.slots[i].stuff).unwrap_or(of.len() - 1); let s = of.remove(k); self.put(p, i, s); }
            for j in p.near[i].iter().map(|j| *j as usize).filter(|j| *j < n && here(*j)) { if !std::mem::replace(&mut seen[j], true) { line.push_back(j); } }
        }
        of
    }
    /// Whether a loose grain may climb into this place. A body is made of anything; what is worn, and what is in the hand, only
    /// of what it was made of. A weapon that is gone does not grow again: it lies somewhere. That of one who cannot drop it does.
    fn takes(&self, f: Figure, s: &gem_matter::Slot, i: usize, g: Stuff) -> bool { !self.skin[i].held && if s.zone == Zone::Held { s.stuff == g && (self.zones[Zone::Held as usize] > 0 || !drops(f)) } else { !s.worn || s.stuff == g || anatomy(f).plates } }
    /// Which stuffs it has any place for at all. Nobody else has any business climbing after it.
    fn wants(&mut self, f: Figure) -> u128 {
        if self.room.1 != self.rev {
            let held = self.zones[Zone::Held as usize] > 0 || !drops(f);
            let mask = plan(f).slots.iter().zip(&self.skin).filter(|(_, k)| !k.held).fold(0, |m, (s, _)| m | if s.zone == Zone::Held { (held as u128) << s.stuff as u32 } else if s.worn && !anatomy(f).plates { 1 << s.stuff as u32 } else { u128::MAX });
            self.room = (mask, self.rev);
        }
        self.room.0
    }
    /// How much of its armour is on it, 0 to 1. Padding with no iron over it is none.
    pub fn armour(&self) -> f32 { self.plated as f32 / self.plates.max(1) as f32 }
    /// How much of a zone is still there, 0 to 1.
    pub fn share(&self, z: Zone) -> f32 { let n = self.whole[z as usize]; if self.skin.is_empty() || n == 0 { 1. } else { self.zones[z as usize] as f32 / n as f32 } }
    /// How much is left of what is worn over a zone, 0 to 1; 1 if nothing ever was.
    pub fn cover(&self, z: Zone) -> f32 { let n = self.laid[z as usize]; if self.skin.is_empty() || n == 0 { 1. } else { self.over[z as usize] as f32 / n as f32 } }
    /// What is wet through does not take.
    pub(crate) fn light(&mut self, i: usize) { if self.damped() && !self.damp(i).takes_fire(self.skin[i].stuff) { return; } self.skin[i].heat = 255; self.hot += 1; self.touch(i); }
    /// A place grows warmer or cooler, or less brittle. Whoever draws it is only told of what can be seen.
    pub(crate) fn warms(&mut self, i: usize, heat: u8, frail: u8) {
        if self.skin[i].heat / 8 != heat / 8 || self.skin[i].frail.div_ceil(25) != frail.div_ceil(25) { self.touch(i); }
        (self.skin[i].heat, self.skin[i].frail) = (heat, frail);
        self.warm = self.warm.max(1);
    }
    /// White with cold, in patches, or not any more. It lies over whatever else there is to see, but not over what shines: eyes stay eyes.
    pub(crate) fn rime(&mut self, _: &Plan, i: usize, on: bool) { let on = on && self.skin[i].glow == 0; let was = self.stain(i); self.stain_with(i, gem_matter::looks::Stain { rime: if on { 255 } else { 0 }, ..was }); }

    /// What is in a place is something else from now on, and cold.
    pub(crate) fn becomes(&mut self, i: usize, stuff: Stuff, rgb: [u8; 3]) {
        if self.skin[i].heat > ALIGHT { self.hot -= 1; }
        self.skin[i] = Skin { stuff, rgb, heat: 0, frail: 0, ..self.skin[i] };
        self.unstain(i);
        self.touch(i);
    }
    /// What is left of it is, for the ear.
    pub fn mostly(&self, f: Figure) -> Stuff {
        if self.skin.is_empty() { return crate::groan::mostly(f); }
        crate::groan::loudest(self.skin.iter().filter(|s| s.held).map(|s| s.stuff)).unwrap_or(Stuff::Iron)
    }
    /// No more fire on it.
    pub(crate) fn douse(&mut self) { for i in 0..self.skin.len() { if self.skin[i].heat > ALIGHT { self.skin[i].heat = 0; self.singe(i, 0.8); } } self.hot = 0; }
    /// A place goes black, that much of the way, and stays so.
    /// It goes out where it is, and is black from then on if it burnt.
    pub(crate) fn chars(&mut self, i: usize, black: bool) { let s = &mut self.skin[i]; if s.heat > ALIGHT { self.hot = self.hot.saturating_sub(1); } s.heat = 0; if black { self.singe(i, 1.); } self.touch(i); }
    pub(crate) fn singe(&mut self, i: usize, by: f32) { let was = self.stain(i); self.stain_with(i, gem_matter::looks::Stain { char: was.char + ((255 - was.char) as f32 * by).ceil() as u8, ..was }); }
    /// A coal that burns no more: black, and as hot as it still is.
    pub(crate) fn goes_out(&mut self, i: usize) { self.hot = self.hot.saturating_sub(1); self.singe(i, 0.8); }
    pub(crate) fn pales(&mut self) { for i in 0..self.skin.len() { let s = &mut self.skin[i]; if !s.held { continue; } let l = s.rgb.iter().map(|c| *c as f32).sum::<f32>() / 3.; s.rgb = [1.02, 0.98, 0.9].map(|k| ((34. + l * 0.8) * k).smaller(255.) as u8); self.touch(i); } }
    /// What no longer hangs on the heart, in `out`.
    pub(crate) fn loose(&self, l: &Lean, f: &mut Flood, out: &mut Vec<u32>) {
        // One bit for each place that is held and not yet reached: all of a big one fits where the processor is quickest.
        let Flood { bits, todo } = f;
        bits.clear();
        bits.extend(self.skin.chunks(64).map(|c| c.iter().enumerate().fold(0u64, |b, (i, s)| b | (s.held as u64) << i)));
        let mut reach = |i: usize| { let (w, b) = (i / 64, 1u64 << (i % 64)); let new = bits.get(w).is_some_and(|x| x & b != 0); if new { bits[w] ^= b; } new };
        todo.clear();
        todo.extend(l.heart.iter().copied().filter(|i| reach(*i as usize)));
        while let Some(i) = todo.pop() { for n in l.plan.near[i as usize] { if n != gem_matter::NONE && reach(n as usize) { todo.push(n); } } }
        out.clear();
        for (w, b) in bits.iter().enumerate() { let mut b = *b; while b != 0 { out.push((w * 64) as u32 + b.trailing_zeros()); b &= b - 1; } }
    }
}
/// What of a body is written as it is, and what is not. Reading, writing and `shape` all go by the first list, so that a field that
/// is added has to be in one of the two, and in the first gives every save another shape. Where one is missing the compiler asks
/// for `..`: put the name in instead.
macro_rules! plainly { ($($f:ident)+; not $($g:ident)+) => { impl Body {
    fn plain_put(&self, o: &mut Out) { let Body { $($f,)+ $($g: _,)+ } = self; $($f.put(o);)+ }
    fn plain_get(&mut self, i: &mut In) -> Option<()> { $(self.$f = Pack::get(i)?;)+ Some(()) }
    fn plain_shape(s: &mut Shape) { $(s.say(stringify!($f)); s.field(|b: &Body| &b.$f);)+ }
} } }
// The skin is written by what is different in it. `zones`, `left`, `worn`, `plated` and `over` are counted out of it, `whole`,
// `clad`, `plates` and `laid` out of the blueprint. The rest is for whoever draws it, and what it has room for is asked again whenever `rev` is another.
plainly!(leak ill drawn sick spent hot warm roast knit stains damps; not skin zones left worn plated over whole clad plates laid rev stamps room finish);
/// The same for a place in it: every field but `held`, and which bit says that it is not as it was made. `held` is only a bit.
macro_rules! places { ($($f:ident $k:literal)+) => { impl Skin {
    fn unlike(&self, n: &Skin) -> u8 { let Skin { held, $($f,)+ } = self; ((held != &n.held) as u8) << HELD $(| (($f != &n.$f) as u8) << $k)+ }
    fn put_odd(all: &[(u8, &Skin)], o: &mut Out) { $(column(all.iter().filter(|s| s.0 >> $k & 1 == 1).map(|s| &s.1.$f), o);)+ }
    fn get_odd(skin: &mut [Skin], all: &[(usize, u8)], i: &mut In) -> Option<()> {
        $(let of = || all.iter().filter(|a| a.1 >> $k & 1 == 1).map(|a| a.0);
        for (at, v) in of().zip(columns(of().count(), i)?) { skin[at].$f = v; })+
        for (at, _) in all.iter().filter(|a| a.1 >> HELD & 1 == 1) { skin[*at].held ^= true; }
        Some(())
    }
    fn odd_shape(s: &mut Shape) { $(const { assert!($k != HELD) }; s.say(concat!(stringify!($f), $k)); s.field(|p: &Skin| &p.$f);)+ }
} } }
const HELD: u8 = 6;
places!(rgb 0 stuff 1 heat 2 glow 3 frail 4 worth 5);
// A body in a save: where it is not as one of its figure is at first, in runs of places of which the same is different.
impl Body {
    /// The places that are not as they were made: which, what is there, and what was.
    pub(crate) fn odd(&self, f: Figure) -> impl Iterator<Item = (usize, &Skin, &'static Skin)> { self.skin.iter().zip(&lean(f).skin).enumerate().filter(|(_, (s, n))| s != n).map(|(i, (s, n))| (i, s, n)) }
    pub(crate) fn save_put(&self, f: Figure, o: &mut Out) {
        let skin = &self.skin;
        // Plain bodies use 0 and 1, an unsigned oil-tempered coat uses 2. A work and seal are written under 3.
        if self.finish.any() { o.byte(if self.finish.legacy() { 2 } else { 3 }); self.finish.write(o); }
        else { skin.is_empty().put(o); }
        self.plain_put(o);
        if skin.is_empty() { return; }
        let (mut runs, mut all): (Vec<(usize, usize, u8)>, Vec<(u8, &Skin)>) = (vec![], vec![]);
        let mut end = 0;
        for (i, s, n) in self.odd(f) {
            let is = s.unlike(n);
            // Each says how far it is from the end of the one before.
            match runs.last_mut() { Some(r) if i == end && r.2 == is => r.1 += 1, _ => runs.push((i - end, 1, is)) }
            end = i + 1;
            all.push((is, s));
        }
        lean(f).print.put(o);
        runs.put(o);
        Skin::put_odd(&all, o);
    }
    pub(crate) fn save_get(f: Figure, i: &mut In) -> Option<Body> {
        let present = i.byte()?;
        if present > 3 { return None; }
        let none = present == 1;
        let mut b = if none { Body::default() } else { Body { zones: [0; Zone::COUNT], over: [0; Zone::COUNT], left: 0, worn: 0, plated: 0, ..Body::of(f, true, 0) } };
        if present >= 2 { b.finish = crate::coat_finish::Finish::read(i, b.skin.len(), present == 2)?; }
        b.plain_get(i)?;
        if !b.stains.fits(b.skin.len()) || !b.damps.fits(b.skin.len()) { return None; }
        if none { return (b.hot == 0).then_some(b); }
        // Somebody has drawn this figure anew since, and one place is not the other.
        if u32::get(i)? != lean(f).print { i.other = true; return None; }
        let (mut all, mut at): (Vec<(usize, u8)>, usize) = (vec![], 0);
        for (gap, n, is) in Vec::<(usize, usize, u8)>::get(i)? {
            at = at.checked_add(gap)?;
            let to = at.checked_add(n).filter(|to| *to <= b.skin.len())?;
            all.extend((at..to).map(|k| (k, is)));
            at = to;
        }
        Skin::get_odd(&mut b.skin, &all, i)?;
        let mut alight = 0;
        for (s, p) in b.skin.iter().zip(&plan(f).slots).filter(|(s, _)| s.held) { b.left += 1; b.zones[p.zone as usize] += 1; b.worn += p.worn as u32; b.plated += p.plate() as u32; b.over[p.over as usize] += p.worn as u32; alight += (s.heat > 200) as u32; }
        (b.hot >= alight && b.finish.fits(f, &b)).then_some(b)
    }
    pub(crate) fn save_shape(s: &mut Shape) { s.named("body", |s| { Body::plain_shape(s); Skin::odd_shape(s); }); }
}
/// A suit, off whoever it was made for.
impl Pack for (Figure, Body) {
    fn put(&self, o: &mut Out) { self.0.put(o); self.1.save_put(self.0, o); }
    fn get(i: &mut In) -> Option<Self> { let f = Figure::get(i)?; Some((f, Body::save_get(f, i)?)) }
    fn shape(s: &mut Shape) { Figure::shape(s); Body::save_shape(s); }
}
/// Whether what it has in its hand can be struck out of it, and lie there.
pub(crate) fn drops(f: Figure) -> bool { f != Figure::Warden && (gem_matter::wields(f) || !anatomy(f).vitals.is_empty()) }
/// One a grain may climb into: its id, where it is, whether it is the Warden, and what it has places for.
type Host = (u32, f32, f32, f32, bool, u128);
/// Scratch for `Body::loose`.
#[derive(Default, Clone)]
pub struct Flood { bits: Vec<u64>, todo: Vec<u16> }

/// A blueprint with only what a blow asks for, close together: the places by runs that share a part, where the heart is, and a
/// body as it is before anything has happened to it.
pub(crate) struct Lean { plan: &'static Plan, at: Vec<V>, runs: Vec<(u16, u32, u32)>, heart: Vec<u16>, pub(crate) skin: Vec<Skin>, whole: [u32; Zone::COUNT], clad: u32, print: u32, plates: u32, laid: [u32; Zone::COUNT] }
pub(crate) fn lean(f: Figure) -> &'static Lean {
    use std::sync::OnceLock;
    static ALL: [OnceLock<Lean>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    static OWN: [OnceLock<Lean>; crate::Delver::ALL.len()] = [const { OnceLock::new() }; crate::Delver::ALL.len()];
    let make = || {
        let plan = plan(f);
        let each = worth(f) / plan.slots.len() as f32;
        let mut l = Lean { print: 0, plan, at: plan.slots.iter().map(|s| s.at).collect(), runs: vec![], heart: vec![], whole: [0; Zone::COUNT], laid: [0; Zone::COUNT], clad: plan.slots.iter().filter(|s| s.worn).count() as u32, plates: plan.slots.iter().filter(|s| s.plate()).count() as u32, skin: plan.slots.iter().map(|s| Skin { rgb: s.rgb, stuff: s.stuff, held: true, heat: 0, glow: s.glow, frail: 0, worth: each }).collect() };
        for (i, s) in plan.slots.iter().enumerate() {
            match l.runs.last_mut() { Some(r) if r.0 == s.part => r.2 += 1, _ => l.runs.push((s.part, i as u32, i as u32 + 1)) }
            if s.zone == Zone::Heart { l.heart.push(i as u16); }
            l.whole[s.zone as usize] += 1;
            l.laid[s.over as usize] += s.worn as u32;
        }
        l.print = plan.slots.iter().zip(&l.skin).fold(0x811c_9dc5, |h, (p, s)| [p.part as u32, p.zone as u32 | (p.worn as u32) << 8, u32::from_be_bytes([s.stuff as u8, s.rgb[0], s.rgb[1], s.rgb[2]]), s.glow as u32, s.worth.to_bits()].into_iter().fold(h, |h, n| (h ^ n).wrapping_mul(0x0100_0193).rotate_left(5)));
        l
    };
    if f == Figure::OwnLimbs { return OWN[gem_matter::moves::own_class() as usize - Figure::Vagrant as usize].get_or_init(make); }
    match gem_matter::sheet::of(f) { Some(s) => s.keep(1, make), None => ALL[f as usize].get_or_init(make) }
}
impl Lean {
    /// Nothing in it is the middle that the rest hangs on.
    pub(crate) fn heartless(&self) -> bool { self.heart.is_empty() }
    /// Where every place is, for a body standing so.
    fn spots(&self, pose: &[Part], out: &mut Vec<V>) {
        out.clear();
        for (part, from, to) in &self.runs { let q = &pose[*part as usize]; out.extend(self.at[*from as usize..*to as usize].iter().map(|p| put(q, *p))); }
    }
}
// The same as the operators of `V`, but part of this crate: a build that is quick to make does not look inside another.
#[inline(always)]
fn put(q: &Part, p: V) -> V { let (o, a, b, c) = (q.at, q.turn.0, q.turn.1, q.turn.2); V(o.0 + a.0 * p.0 + b.0 * p.1 + c.0 * p.2, o.1 + a.1 * p.0 + b.1 * p.1 + c.1 * p.2, o.2 + a.2 * p.0 + b.2 * p.1 + c.2 * p.2) }
#[inline(always)]
fn less(a: V, b: V) -> V { V(a.0 - b.0, a.1 - b.1, a.2 - b.2) }
#[inline(always)]
fn dot(a: V, b: V) -> f32 { a.0 * b.0 + a.1 * b.1 + a.2 * b.2 }
/// A number that sorts as `d` does, and then by place. What is no number comes last: which sign one has is up to the processor.
#[inline(always)]
fn rank(d: f32, i: usize) -> u64 { let b = if d.is_nan() { i32::MAX } else { d.to_bits() as i32 }; let b = b ^ ((b >> 31) as u32 >> 1) as i32; ((b as u32 ^ 0x8000_0000) as u64) << 32 | i as u64 }

/// What a free grain is about.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum Mind { #[default] Fly, Lie, /// On its way: to a body, or to the others.
    Creep, /// Coming to the player.
    Reel }
crate::pack::pack_enum!(Mind { Fly, Lie, Creep, Reel });

/// Laid out as it can be handed to a graphics card: 48 bytes, in this order.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Grain {
    pub x: f32, pub y: f32, pub h: f32, pub vx: f32, pub vy: f32, pub vh: f32,
    pub rgb: [u8; 3], pub stuff: Stuff, pub mind: Mind, /// Held still by the lantern.
    pub pinned: bool, /// Of the Warden, and going back to it.
    pub iron: bool, /// 0..1; above 0.8 it burns.
    pub heat: f32, /// Seconds in this mind.
    pub t: f32, pub worth: f32, /// The creature it is climbing onto; in the air, the piece it is part of; on its way to the player, which way round.
    pub(crate) host: u32,
}
impl Grain {
    /// Somebody's already: it is on its way onto their body.
    pub fn claimed(&self) -> bool { self.mind == Mind::Creep && self.host != 0 }
    pub(crate) fn new(x: f32, y: f32, h: f32, v: (f32, f32, f32), rgb: [u8; 3], stuff: Stuff, mind: Mind) -> Grain { Grain { x, y, h, vx: v.0, vy: v.1, vh: v.2, rgb, stuff, mind, pinned: false, iron: false, heat: 0., t: 0., worth: 0., host: 0 } }
    /// The same grain where another place has other measures: by itself, whatever it was part of or on its way to.
    pub(crate) fn elsewhere(self, by: [f32; 3]) -> Grain { Grain { x: self.x + by[0], y: self.y + by[1], h: self.h + by[2], mind: Mind::Fly, pinned: false, t: 0., host: 0, ..self } }
    /// What `worth` is of a bit that came off a wall: nothing, but it is no dust. It lies there until somebody takes it up, or it settles into
    /// what lies about it.
    const STAYS: f32 = -1.;
    const SPLINTER: f32 = -2.;
    /// A roof grain waits for the heap to accept it.
    const RUBBLE: f32 = -3.;
    /// Liquid carried through a shaft has volume of its own.
    const SHAFT_DROP: f32 = -4.;
    /// What runs, out of a body: one grain of it, where a splash is a whole drop out of a pool.
    const ITSELF: f32 = -5.;
    fn protected(&self) -> bool { self.worth == Self::SPLINTER || self.is_rubble() || self.is_shaft_drop() }
    /// Whether nobody would miss it: it is worth nothing, and is no splinter that somebody may still want.
    pub(crate) fn spare(&self) -> bool { self.worth <= 0. && self.worth != Self::SPLINTER && !self.is_shaft_drop() }
    /// `secs` in the air or on the floor take some of its warmth. What is alight burns on.
    fn cools(&mut self, secs: f32) { if self.heat > 0. && self.heat <= 0.8 { self.heat = (self.heat - LOOSE_COOLS * secs).larger(0.); } }
    pub(crate) fn is_shaft_drop(&self) -> bool { self.worth == Self::SHAFT_DROP }
    pub(crate) fn shaft_drop(self) -> Grain { self.worthy(Self::SHAFT_DROP) }
    pub(crate) fn is_rubble(&self) -> bool { self.worth == Self::RUBBLE }
    pub(crate) fn rubble(self) -> Grain { self.worthy(Self::RUBBLE) }
    pub fn stays(&self) -> bool { self.worth < 0. }
    /// How much of a full cell it is when it comes to lie in one. A full cell of what runs stands a cell high, and one of what heaps
    /// a tile.
    fn holds(&self) -> f32 {
        if self.worth != Self::ITSELF { return crate::tuning::wet::DROP; }
        crate::crumbs::BIT * if gem_matter::bank::rests(self.stuff).is_some() { 1. } else { crate::tuning::wet::CELLS as f32 }
    }
    /// Such a bit.
    pub(crate) fn chip(at: (f32, f32, f32), mind: Mind, v: (f32, f32, f32), stuff: Stuff, rgb: [u8; 3]) -> Grain { Grain::new(at.0, at.1, at.2, v, rgb, stuff, mind).worthy(Grain::STAYS) }
    pub(crate) fn splinter(self) -> Grain { self.worthy(Grain::SPLINTER) }
    /// It is coming to the player, and is worth no less than nothing to them.
    fn sets_out(&mut self, k: usize) { (self.mind, self.t, self.pinned, self.host, self.worth) = (Mind::Reel, 0., false, (whim(k) < 0.5) as u32, self.worth.larger(0.)); }
    /// Reed cuttings and cloth scraps carry no ether. Living fragments only pay ether.
    pub(crate) fn drawn_stock(&self) -> Option<Stuff> {
        debug_assert_eq!(self.mind, Mind::Reel);
        (!matches!(self.stuff, Stuff::Leaf | Stuff::Cloth) || self.worth == 0.).then_some(self.stuff)
    }
    pub(crate) fn worthy(self, worth: f32) -> Grain { Grain { worth, ..self } }
}
const _: () = assert!(size_of::<Grain>() == 48);
crate::pack::pack!(Grain { x, y, h, vx, vy, vh, rgb, stuff, mind, pinned, iron, heat, t, worth, host });

#[test]
fn a_full_grain_pool_keeps_splinters_and_incoming_ether() {
    let mut w = World::lab(5);
    let at = (8., 8., 0.1);
    let v = (0., 0., 0.);
    let ether = Grain::chip(at, Mind::Lie, v, Stuff::Ether, [100; 3]).worthy(1.);
    let wood = Grain::chip(at, Mind::Lie, v, Stuff::Wood, [100; 3]).splinter();
    w.grains = vec![ether; GRAINS_MAX];
    let rubble = Grain::chip(at, Mind::Lie, v, Stuff::Brick, [100; 3]).rubble();
    w.grains[..32].fill(wood);
    w.grains[32..64].fill(rubble);
    w.sim.sink = 0;
    w.free(ether);
    assert!(w.grains[..32].iter().all(|g| g.stuff == Stuff::Wood && g.worth == Grain::SPLINTER));
    assert!(w.grains[32..64].iter().all(|g| g.stuff == Stuff::Brick && g.is_rubble()));
    assert_eq!(w.grains[64].worth, 2.);
}

#[test]
fn wet_ground_keeps_the_grains_of_a_cut_until_they_can_settle() {
    use crate::map::Tile;
    use crate::tuning::shards::SETTLES;
    let land = World::above(crate::land::LAND, crate::Delver::ALL[0]);
    for (mut w, water) in [(land.clone(), true), (land, false)] {
        let tile = (0..w.floor.tiles.len()).find(|&i| {
            let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
            let p = (x as f32 + 0.375, y as f32 + 0.375);
            let away = (w.player.x - p.0).abs() + (w.player.y - p.1).abs() > 5.;
            away && w.floor.deck_over(i).is_none() && !w.shut(p.0, p.1, 0.) &&
                if water { w.floor.tiles[i] == Tile::Water && w.wades(p.0, p.1) }
                else { w.floor.tiles[i] == Tile::Floor && !w.watery(p.0, p.1) && w.floor.door_at[i] < 0 }
        }).expect("a place for excavation spoil on the generated surface");
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let at = (x as f32 + 0.375, y as f32 + 0.375, GRAIN);
        let wet = w.pools.cell(at.0, at.1);
        if !water { w.pools.lay(wet, Stuff::Water, 0.3, 10.); }
        w.mobs.clear();
        w.grains.clear();
        w.heaps_sized();
        let falling = (0., 0., -3.);
        let chip = |of| Grain::chip(at, Mind::Fly, falling, of, [108; 3]);
        w.free(chip(Stuff::Gem).splinter());
        w.free(chip(Stuff::Wood).splinter());
        w.free(chip(Stuff::Stone));
        w.free(Grain::dust(at.0, at.1, at.2, falling, Stuff::Stone, [108; 3]));
        w.minds();
        assert_eq!(w.grains.iter().filter(|g| g.stuff == Stuff::Gem && g.protected()).count(), 1);
        assert_eq!(w.grains.iter().filter(|g| g.stuff == Stuff::Wood && g.protected()).count(), 1);
        assert_eq!(w.grains.iter().filter(|g| g.stuff == Stuff::Stone && g.is_rubble()).count(), 1);
        if water { assert_eq!(w.grains.len(), 3); }
        if !water {
            // A pool can rise over an older chip while it is waiting to settle.
            let mut older = Grain::chip(at, Mind::Lie, (0., 0., 0.), Stuff::Stone, [108; 3]);
            older.t = 2. * crate::tuning::drifts::SETTLES;
            w.free(older);
            for _ in 0..16 { w.minds(); }
            assert_eq!(w.grains.iter().filter(|g| g.is_rubble()).count(), 2);
        }
        let mut w = World::resume(&w.save_exact()).expect("wet chips survive an exact save");
        w.heaps_sized();
        for _ in 0..(SETTLES / DT).ceil() as usize + 160 { w.minds(); }
        assert_eq!(w.grains.iter().filter(|g| g.protected()).count(), if water { 3 } else { 4 });
        if !water {
            let (of, deep) = w.pools.at(at.0, at.1).expect("the pool still holds water");
            assert_eq!(of, Stuff::Water);
            assert_eq!(w.pools.lift(wet, deep), Stuff::Water);
            assert!(w.pools.at(at.0, at.1).is_none());
            let gravel = w.pools.all_of(Stuff::Gravel);
            let chip = w.grains.iter().find(|g| g.is_rubble()).unwrap();
            let cell = w.pools.cell(chip.x, chip.y);
            for _ in 0..128 { w.minds(); }
            assert!(w.grains.iter().all(|g| !g.is_rubble()));
            assert_eq!(w.pools.all_of(Stuff::Gravel) - gravel, 2. * crate::sands::whole(crate::crumbs::BIT));
            assert_eq!(w.pools.stuff_in(cell), Some(Stuff::Gravel));
        }
    }
}

/// Scratch for a blow, kept from one to the next.
#[derive(Default, Clone)]
pub struct Cutting { spots: Vec<V>, order: Vec<u64>, off: Vec<(usize, bool)>, fell: Vec<u32>, broke: Vec<u32>, flood: Flood, /// Places struck off that were hot or brittle, and how much.
    warm: Vec<(usize, u8, u8)> }

/// Something cut off, on its way to the floor: its grains keep their places in it until it touches anything.
#[derive(Clone, Copy)]
pub struct Piece { at: V, v: V, spin: V, t: f32, broken: bool, done: bool }
crate::pack::pack!(Piece { at, v, spin, t, broken, done });
/// The turn of a body in one step: `spin` is about which axis, in radians a second.
pub(crate) fn turned(spin: V) -> gem_matter::R {
    let a = spin.len() * DT;
    let (n, (s, c)) = (spin.norm(), a.sine_cosine());
    let of = |p: V| p * c + n.cross(p) * s + n * (n.dot(p) * (1. - c));
    gem_matter::R(of(V(1., 0., 0.)), of(V(0., 1., 0.)), of(V(0., 0., 1.)))
}

/// Wandering grains on one tile: how many, what they come to, and where they are off to, once somebody has asked.
#[derive(Clone, Copy)]
pub struct Crowd { x: f32, y: f32, n: u32, worth: f32, to: Option<(f32, f32)> }

/// Somebody loose grains can climb onto now: its id and one, where it stands, and its place among the creatures.
struct Taker { host: u32, x: f32, y: f32, i: usize }
fn takers(mobs: &[Mob]) -> Vec<Taker> { mobs.iter().enumerate().filter(|(_, m)| knits(m.kind) && m.h < 1.2 && !m.gone && m.mode != Mode::Dead && !m.whole() && !m.burning()).map(|(i, m)| Taker { host: m.id + 1, x: m.x, y: m.y, i }).collect() }
impl Taker {
    /// Whether a grain that is on its way here has arrived. The square says no to nearly all of them, with room to spare; the
    /// rest are measured.
    #[inline]
    fn has(&self, g: &Grain) -> bool { let (dx, dy) = (self.x - g.x, self.y - g.y); self.host == g.host && dx * dx + dy * dy < 0.31 && dx.hypotenuse(dy) < 0.55 }
}

/// How a blow meets a body, in the world: x east, y south, z up.
#[derive(Clone, Copy, Debug)]
pub enum Cut {
    /// Nothing comes off: a kick.
    None,
    /// A blade sweeps the plane through `eye` with this normal.
    Blade { eye: V, normal: V },
    /// Something small goes along a line.
    Ball { eye: V, dir: V },
}
impl Cut {
    /// Where it meets a body whose middle is there: an edge at the height it goes through it, and a kick so far over the middle.
    pub(crate) fn nears(self, at: V, chest: f32) -> V {
        match self {
            Cut::Blade { eye, normal } if normal.2.abs() > 0.3 => V(at.0, at.1, eye.2 - ((at.0 - eye.0) * normal.0 + (at.1 - eye.1) * normal.1) / normal.2),
            Cut::Ball { eye, dir } => { let n = dir.norm(); eye + n * (at - eye).dot(n) }
            _ => at + V(0., 0., chest),
        }
    }
}

/// The same for a grain every time, different for each: 0..1.
#[inline]
pub(crate) fn whim(i: usize) -> f32 { ((i as u32).wrapping_mul(0x9e37_79b1) >> 16) as f32 / 65536. }

impl Mob {
    /// Its blueprint.
    pub fn figure(&self) -> Figure { dressed(self.kind, self.clad) }
    /// A toad that has gone under: two eyes in the water, and nothing to strike.
    pub(crate) fn ducks(&self) -> bool { self.kind == MobKind::Toad && self.v > 0.5 }
    /// What it is doing, and how far through, for the blueprint.
    pub fn act(&self) -> (Act, f32) {
        use Mode::*;
        if let Some(act) = self.reigns() { return act; }
        let f = self.figure();
        if self.kind == MobKind::Harrier && self.flag && !matches!(self.mode, Dead | Away) {
            let (long, _) = span(f, Act::Walk);
            return if self.moving { (Act::Walk, (self.t / long).fract()) } else { (Act::Down, 0.) };
        }
        let flies = self.h > 0.4 && matches!(self.kind, MobKind::Harrier | MobKind::Moth);
        // Pushed, its feet go along: back a step or two, or on if it was struck from behind.
        let far = self.slips.0.hypotenuse(self.slips.1);
        if self.mode == Stagger && far > STEPS { let on = (self.slips.0 * self.face.cosine() + self.slips.1 * self.face.sine()) * -1.; return (Act::Walk, (far.copysign(on) / STRIDE).rem_euclid(1.)); }
        let act = match self.mode {
            Dead => Act::Dead, Sleep => Act::Sleep, Rise => Act::Rise, Kneel => Act::Kneel, Down => Act::Down, Carry => Act::Carry, Stagger => Act::Stagger,
            // The blow lands when the rules say so, whatever the figure's own time.
            Windup => return (Act::Attack, (self.t / self.tell()).smaller(1.) * strike(f) * crate::tuning::minds::DRAWN),
            Attack => return (Act::Attack, strike(f) + (1. - strike(f)) * (self.t / crate::tuning::minds::SWING_S).smaller(1.)),
            _ if self.ducks() => Act::Under,
            _ if self.kind == MobKind::Bats => if self.v >= 1. { Act::Fly } else if self.v > 0. { Act::Stir } else { Act::Idle },
            _ if flies => Act::Fly, _ if self.moving => Act::Walk, _ => Act::Idle,
        };
        let (long, round) = span(f, act);
        (act, if round { (self.t / long).fract() } else { (self.t / long).smaller(1.) })
    }
    /// Whether enough is left to go on with.
    pub fn stands_up(&self) -> bool {
        if self.mode == Mode::Rise && anatomy(self.figure()).vitals.is_empty() { return true; }
        self.enough()
    }
    pub(crate) fn laid_low(&self) -> bool { self.mode == Mode::Down && !anatomy(self.figure()).vitals.is_empty() }
    pub(crate) fn enough(&self) -> bool {
        self.body.skin.is_empty() || self.mass() > ENOUGH && self.body.share(Zone::Heart) > crate::tuning::able::BEATS && self.vital_loss().is_none()
    }
    pub(crate) fn vital_loss(&self) -> Option<(Zone, f32)> {
        use crate::tuning::able::{LIVING_HEAD, LIVING_TORSO};
        anatomy(self.figure()).vitals.iter().map(|&z| (z, match z {
            Zone::Head => LIVING_HEAD,
            Zone::Torso => LIVING_TORSO,
            _ => unreachable!("a vital zone must say how much it needs"),
        })).find(|&(z, needs)| self.body.share(z) <= needs)
    }

    /// Where every part of it is in the world, `ahead` of a step from its last place to this one. What it was doing before
    /// runs into what it does now.
    pub fn stand(&self, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        self.wants_pose(ahead, out, spare);
        self.sways(ahead, out);
    }

    /// The parts its muscles would bring into place if the room gave them room.
    pub(crate) fn wants_pose(&self, ahead: f32, out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        let at = (self.px + (self.x - self.px) * ahead, self.py + (self.y - self.py) * ahead);
        self.wants_pose_at(at, out, spare);
        self.lays_lumps(ahead, out);
    }

    pub(crate) fn wants_pose_at(&self, (x, y): (f32, f32), out: &mut Vec<Part>, spare: &mut [Vec<Part>; 2]) {
        let f = self.figure();
        let (act, t) = self.act();
        let mut round = self.turns_in(act, t);
        // But a blow falls when it falls.
        if self.since < 0.12 && !(self.mode == Mode::Attack && self.was.0 == act) {
            let [a, b] = spare;
            pose(f, self.was.0, self.was.1, a);
            pose(f, act, t, b);
            gem_matter::mix(a, b, self.since / 0.12, out);
            let was = self.turns_in(self.was.0, self.was.1);
            round = was + (round - was) * (self.since / 0.12);
        } else { pose(f, act, t, out); }
        let low = if matches!(self.mode, Mode::Dead | Mode::Sleep) || self.laid_low() { 0. } else { self.crawl_low() };
        if low > 0. {
            // A low body keeps its arms near enough to catch it.
            let [a, b] = spare;
            pose(f, Act::Idle, t, a);
            std::mem::swap(out, b);
            gem_matter::mix(b, a, low, out);
        }
        if let Some(h) = &self.shield { crate::shields::lift(f, h.up, out); }
        let face = yaw(self.face + round);
        let (tips, rolls, up) = self.poise();
        let (turn, shift) = if let Some((braces, shift)) = self.brace(out, tips, rolls) { (face.then(braces), face.go(shift)) } else if (tips, rolls) == (0., 0.) { (face, V::default()) } else { (face.then(gem_matter::pitch(tips)).then(gem_matter::roll(rolls)), V::default()) };
        let root = V(x, y, self.h + (1. - low) * up) + shift;
        for p in out.iter_mut() { *p = Part { at: turn.go(p.at) + root, turn: turn.then(p.turn) }; }
    }

    /// How high its head reaches over the ground it stands on, as it holds itself now, or without one whatever is left of it.
    pub fn top(&self) -> f32 {
        let (mut parts, mut spare) = (vec![], [vec![], vec![]]);
        self.stand(1., &mut parts, &mut spare);
        let reaches = |head: bool| plan(self.figure()).slots.iter().enumerate()
            .filter(|(i, s)| if head { s.zone == Zone::Head } else { !matches!(s.zone, Zone::Held | Zone::Loose) } && self.body.skin.get(*i).is_none_or(|q| q.held))
            .map(|(_, s)| parts[s.part as usize].put(s.at).2).fold(0., Alike::larger);
        let head = reaches(true);
        if head > 0. { head } else { reaches(false) }
    }

    pub fn whole(&self) -> bool { self.body.skin.is_empty() || self.body.left as usize == self.body.skin.len() }
    /// How well it can still do a thing, 0 to 1. The rules ask this, and never what is missing.
    pub fn can(&self, what: Can) -> f32 {
        if self.body.skin.is_empty() { return 1.; }
        let (f, b) = (self.figure(), &self.body);
        able(f, what, |z| if gem_matter::bulky(f) { b.share(z).smaller(b.cover(z)) } else { b.share(z) })
    }
    /// A part missing from the blueprint offers no purchase, just as a part cut away offers none.
    pub(crate) fn limb(&self, z: Zone) -> f32 {
        let n = if self.body.skin.is_empty() { lean(self.figure()).whole[z as usize] } else { self.body.whole[z as usize] };
        if n == 0 { 0. } else { self.body.share(z) }
    }
    /// How much of its armour is still on it, 0 to 1; 0 for one that never had any.
    pub fn armour(&self) -> f32 { if self.body.skin.is_empty() { if lean(self.figure()).plates > 0 { 1. } else { 0. } } else { self.body.armour() } }
    /// Without most of a head there is nothing to see with.
    pub fn blind(&self) -> bool { self.can(Can::See) < crate::tuning::able::BLIND }
    /// How fast it still goes, 0.35 to 1: on one leg it limps, and on none it drags itself along.
    pub fn legs(&self) -> f32 { (0.35 + 0.65 * self.can(Can::Walk)) * self.pep() * self.wits.turn.pace() }
    /// How much longer a blow takes with what arms it has: 1 to 1.7.
    pub fn arms(&self) -> f32 { 1.7 - 0.7 * (self.can(Can::Grip) * 0.4 + self.can(Can::Strike) * 0.6) }
    /// Takes whole places off it, for whoever wants to see it without them. What was there is gone, not on the floor.
    pub fn strip(&mut self, zones: &[Zone]) {
        if self.body.skin.is_empty() { self.body = Body::of(self.figure(), true, self.body.rev); }
        for (i, s) in plan(self.figure()).slots.iter().enumerate() { if zones.contains(&s.zone) && self.body.skin[i].held { self.body.drop(s, i); } }
    }
    /// It has lost what it hits with.
    pub fn disarmed(&self) -> bool { self.can(Can::Strike) < crate::tuning::able::UNARMED }
    pub fn burning(&self) -> bool { self.body.hot > 0 }
    /// How much of it is left. What it has put on since it stood up is not it.
    fn mass(&self) -> f32 { let b = &self.body; if b.skin.is_empty() { 1. } else if self.kind != MobKind::Husk { b.left as f32 / b.skin.len() as f32 } else { (b.left - b.worn) as f32 / (b.skin.len() as u32 - b.clad) as f32 } }
}

/// What a blow is to do to a body.
pub(crate) struct Blow { pub share: f32, pub cut: Cut, pub push: (f32, f32), /// Its middle, if it has lost its heart.
    pub at: V, /// What comes off is the Warden's.
    pub iron: bool, /// Somebody made it: every grain costs what its stuff costs, not only what is worn.
    pub built: bool, /// What it leaves hanging on nothing is not its business: whoever struck asks. See `shards`.
    pub apart: bool, /// The harm it would do to flesh: some stuffs crack under a heavy one.
    pub weight: i32, /// What creature it is, and which.
    pub who: Option<(MobKind, u32)> }

impl World {
    /// The cut the player's hands make now, along `angle`.
    pub(crate) fn aimed(&self, angle: f32, ball: bool) -> Cut { self.aimed_at(angle, ball, self.player.z) }
    /// The same, told in heights over ground that is so high: what is struck may stand on another level.
    pub(crate) fn aimed_at(&self, angle: f32, ball: bool, ground: f32) -> Cut {
        let ((s, c), (up, flat)) = (angle.sine_cosine(), self.sim.pitch.sine_cosine());
        let mut eye = self.sight_eye(ground);
        // What a gun sends starts under the eye, where its barrel is.
        if self.player.weapon.info().balls > 0 { eye.2 -= 0.1; }
        if ball { return Cut::Ball { eye, dir: V(c * flat, s * flat, up) }; }
        let (ts, tc) = self.sim.swing_tilt.sine_cosine();
        // The view's own up and right, turned by the slant of the swing.
        Cut::Blade { eye, normal: V(-c * up * tc - s * ts, -s * up * tc + c * ts, flat * tc) }
    }

    /// Grains leave a creature: `share` of what it has left, or all of it if that finishes it. What it wears costs a blow
    /// more than what it is, and takes some of the harm. Says whether that was the end of it.
    pub(crate) fn cleave(&mut self, m: &mut Mob, share: f32, damage: i32, cut: Cut, push: (f32, f32), finish: bool) -> bool {
        if !parts(m.kind) || matches!(cut, Cut::None) { m.hp -= damage; return finish || m.hp <= 0; }
        if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut self.sim.pose, &mut self.sim.spare);
        let blow = Blow { share, cut, push, at: V(m.x, m.y, m.h + 0.8), iron: m.kind == MobKind::Warden, built: false, apart: false, weight: damage, who: Some((m.kind, m.id)) };
        let (mut hp, f, footing, left) = (m.hp, m.figure(), m.leg_support(), m.body.left);
        let done = self.carve(f, &mut m.body, &blow, |stopped| { hp -= (damage as f32 * crate::minds::harm(f, stopped)).round() as i32; finish || hp <= 0 });
        m.hp = hp;
        if !done && m.body.left != left { m.refit_limp(&self.sim.pose, footing); }
        done
    }

    /// The blow itself, on anything that has a blueprint and stands as `sim.pose` says. `end` hears how much of the blow the
    /// armour stopped, 0 to 1, and says whether all of it comes down.
    pub(crate) fn carve(&mut self, f: Figure, b: &mut Body, blow: &Blow, end: impl FnOnce(f32) -> bool) -> bool {
        let Blow { share, cut, push, .. } = *blow;
        let l = lean(f);
        let slots = &l.plan.slots;
        // A big one has fourteen thousand places: each is worked out once, and nothing is allocated for them.
        let mut s = std::mem::take(&mut self.sim.cut);
        l.spots(&self.sim.pose, &mut s.spots);
        let (spots, skin) = (&s.spots, &b.skin);
        let at = |i: usize| spots[i];
        let heart = l.heart.iter().map(|i| *i as usize).filter(|i| skin[*i].held).fold((V(0., 0., 0.), 0.), |a, i| (a.0 + at(i), a.1 + 1.));
        let heart = if heart.1 > 0. { heart.0 * (1. / heart.1) } else { blow.at };
        // What kind of blow it is matters to whatever wears something.
        let force = self.sim.force.filter(|_| b.plated > 0 && !blow.built && share < 1.);
        let (cut, thrust) = crate::blows::aims(force, cut, heart, anatomy(f).straps > 0., slots, skin, spots);
        let shy = |i: usize| crate::blows::shies(thrust, &slots[i], &skin[i]);
        s.order.clear();
        // The same for one so big that no blow goes through it.
        let (big, solid) = (gem_matter::bulky(f), anatomy(f).hard);
        let roof = f == Figure::RoofTile;
        let hammer = self.hammers();
        let held = (0..skin.len()).filter(|i| skin[*i].held);
        match cut {
            Cut::None => {}
            // What does not flinch is bitten where it is struck: round and deep by a ball, long and shallow by an edge.
            _ if blow.built || big || anatomy(f).sets => {
                let (eye, line, flat) = match cut { Cut::Ball { eye, dir } => (eye, dir, None), Cut::Blade { eye, normal } => (eye, V(push.0, push.1, 0.), Some(normal)), Cut::None => unreachable!() };
                let off = |i: usize| { let d = less(at(i), eye); let k = dot(d, line); (match flat { Some(n) => dot(d, n).abs(), None => (dot(d, d) - k * k).larger(0.).sqrt() }, dot(d, d)) };
                // Where on so much of it an edge lands is where it is looked at, and not whatever of it is nearest.
                let ahead = flat.filter(|_| big || gem_matter::elder::is(f)).map(|n| line * n.2 - V(0., 0., dot(line, n))).map(|v| v * (1. / v.len()));
                let aside = |i: usize| ahead.map_or(0., |v| { let d = less(at(i), eye); let k = dot(d, v); 1000. * (1. - k * k / dot(d, d)) });
                let v = |i| {
                    if roof && let Some(t) = self.sim.touch { let d = at(i) - t.at; return dot(d, d); }
                    let (o, d) = off(i);
                    (o - 0.05).larger(0.) * 100. + d + aside(i)
                };
                let Some(hit) = held.clone().min_by(|a, b| v(*a).against(&v(*b))) else { return false };
                // Wood takes a cut; nothing hard takes a slit, and a hollow is chipped out of it, if it is thick enough for one.
                let thin = if blow.built && (gem_matter::solid(f) || roof) && !matches!(skin[hit].stuff.breaks(), gem_matter::breaks::Breaks::Splinters | gem_matter::breaks::Breaks::Gives) { 0. } else { 5. };
                let hit = at(hit);
                s.order.extend(held.map(|i| { let d = less(at(i), hit); let up = flat.map_or(0., |n| dot(d, n)); rank(dot(d, d) + thin * up * up, i) }));
            }
            // An edge that is known to have met it there goes in there.
            Cut::Blade { eye, normal } if self.sim.touch.is_some() => {
                let t = self.sim.touch.unwrap();
                // An edge that does not crack sound stone chips the surface before reaching whatever lies underneath.
                let resist = if solid && share < 1. && !hammer {
                    let near = |i| { let v = at(i) - t.at; v.dot(v) };
                    held.clone().min_by(|&a, &b| near(a).against(&near(b))).map_or(0., |i| {
                        let r = skin[i].stuff.row();
                        if skin[i].frail == 0 && (r.cracks == 0 || blow.weight < r.cracks) { (r.edge - 1.).larger(0.) } else { 0. }
                    })
                } else { 0. };
                let wedge = |v| crate::contact::wedge(&t, eye, normal, v);
                if resist > 0. {
                    let inward = (t.at - eye).norm() * resist;
                    s.order.extend(held.map(|i| { let v = at(i); rank(wedge(v) + (v - t.at).dot(inward).larger(0.), i) }));
                } else { s.order.extend(held.map(|i| rank(wedge(at(i)), i))); }
            }
            Cut::Blade { eye, normal } => { let side = if (heart - eye).dot(normal) >= 0. { 1. } else { -1. }; s.order.extend(held.map(|i| rank(dot(less(at(i), eye), normal) * side, i))); }
            Cut::Ball { eye, dir } => s.order.extend(held.map(|i| { let d = less(at(i), eye); let k = dot(d, dir); let off = dot(d, d) - k * k; rank(off + shy(i), i) })),
        }
        // A point that found a gap spends its blow on the body inside the plate.
        let share = if thrust == Thrust::Gap { share * (1. - b.plated as f32 / s.order.len().max(1) as f32) } else { share };
        // An edge that goes in somewhere opens it there, and does not take a third of whoever it is along. Plates pay for a blow by
        // themselves: with those on, only what is soft costs it more.
        let gash = if self.sim.touch.is_some() && share < 1. && !blow.built && !big { crate::tuning::contact::GASH } else { 1. };
        let share = if b.worn > 0 { share } else { share * gash };
        let budget = s.order.len() as f32 * share;
        // What is brittle gives way further off than a blow would get.
        let brittle = if share < 1. { b.brittlest() } else { 1. };
        let mut n = ((budget * brittle).ceil() as usize).smaller(s.order.len());
        if n > 0 && n < s.order.len() { s.order.select_nth_unstable(n - 1); }
        // Flesh and bone cost one each, for that is what a blow is measured in. Armour, and what somebody built, cost what
        // their stuff does, so there the same blow gets less far.
        let (mut stopped, mut iron, mut cold) = (0., 0., false);
        let (mut plate_hit, mut struck) = (None, None);
        let edge = matches!(cut, Cut::Blade { .. }) && force.is_some();
        let keen = self.sim.edge.map_or(1., |e| e.0);
        // Stone bound on a blade breaks the plate itself, and is felt under it as well.
        // One that runs closes behind an edge, but where it has set.
        let melt = anatomy(f).sets;
        let mut binds = [1.; 5];
        if gem_matter::closes(f) { use gem_matter::breaks::Breaks::*; (binds[Splinters as usize], binds[Rings as usize]) = crate::tuning::shards::BINDS; }
        if share < 1. && (blow.built || big || b.worn > 0 || solid || melt || b.damped()) {
            s.order[..n].sort_unstable();
            let (mut left, mut k) = (budget, 0);
            while k < n && left > 0. {
                let i = s.order[k] as u32 as usize;
                let hard = if slots[i].worn || blow.built || solid || big || melt && !gem_matter::bank::sears(skin[i].stuff) {
                    let r = skin[i].stuff.row();
                    let cracks = if r.cracks > 0 && blow.weight >= r.cracks { CRACKED } else { 1. };
                    if skin[i].frail > 0 { BRITTLE_COSTS } else if matches!(cut, Cut::Ball { .. }) { (r.ball * cracks / keen).larger(1.) } else if hammer { (r.ball * cracks).larger(1.) } else { (r.edge * cracks / keen).larger(1.) }
                } else if melt { crate::tuning::changes::cinder::CLOSES } else if b.worn > 0 { 1. / gash } else { 1. };
                // One inside stands for more than itself; and what is the same all through closes on a blade, if it is timber or iron.
                let hard = if blow.built { hard * binds[skin[i].stuff.breaks() as usize] * if slots[i].core { crate::tuning::shards::CORE_WEIGHS } else { 1. } } else { hard };
                let hard = if hammer { hard } else { crate::blows::costs(force, (thrust, cut), &slots[i], &skin[i], keen, hard, left) };
                let hard = if b.damped() { hard / b.brittle(i) } else { hard };
                let plated = slots[i].plate();
                if edge && self.sim.touch.is_some() && plated && plate_hit.is_none() { plate_hit = Some((at(i), skin[i].stuff)); struck = Some(i); }
                // A blade that runs out of force on sound plate still meets it but leaves it attached.
                let can_cut = !edge || hammer || !plated || skin[i].frail > 0 || left >= hard;
                let spent = if can_cut { hard } else { left };
                left -= spent;
                if crate::gear::turns(skin[i].stuff) { iron += spent; cold |= plated && skin[i].frail > 0; }
                // Of what is hard all through, only what it costs beyond flesh was stopped.
                // On a big one what is brittle stops nothing: it goes, and what is under it is hit.
                if big { if skin[i].frail == 0 && !matches!(slots[i].zone, Zone::Heart | Zone::Head) { stopped += hard; } } else if plated { stopped += spent; } else if solid && !slots[i].worn { stopped += hard - 1.; }
                if !can_cut { break; }
                k += 1;
            }
            n = k;
            stopped = (stopped / budget.larger(1.)).smaller(1.);
        }
        // Nobody cuts a piece out of a fire, or out of the cage it is in. They take the blow, and it is felt.
        if big { let mut k = 0; for j in 0..n { if !matches!(slots[s.order[j] as u32 as usize].zone, Zone::Heart | Zone::Torso) { s.order.swap(k, j); k += 1; } } if share < 1. { n = k; } }
        if let Some(t) = &mut self.sim.touch { t.stopped = stopped; }
        self.codex_cut(cut, blow.weight, blow.at, s.order[..n].iter().map(|i| skin[*i as u32 as usize].stuff));
        if let Some(e) = &mut self.sim.edge { e.1 = e.1.larger(s.order[..n].iter().filter(|i| crate::gear::turns(skin[**i as u32 as usize].stuff)).count() as f32 / n.max(1) as f32); }
        // In a gash few grains go, and what the edge was spent on is what it is worn by.
        if self.sim.touch.is_some() && let Some(e) = &mut self.sim.edge { e.1 = e.1.larger((iron / budget.larger(1.)).smaller(1.)); }
        // Plates that are brittle with cold cost a blow little, and are as hard as ever where an edge meets them: they spark.
        if edge && cold && self.sim.touch.is_some() && let Some(e) = &mut self.sim.edge { e.1 = e.1.larger(crate::tuning::craft::SPARKS); }
        let (felt, place) = crate::blows::under(force.filter(|f| stopped > 0. && (f.blunt > 0. || thrust == Thrust::Square)), stopped, (cut, push, plate_hit.map(|(at, _)| at)), &s.order[n..], (slots, skin, spots), b.left, &mut s.broke);
        self.sim.felt = felt;
        let done = end((stopped - self.sim.felt * BRUISES).larger(0.));
        // However hard it was, the blow that ends somebody takes off a bite where it met them. The rest of them goes down.
        if done && !big && self.falls_whole(f, blow) {
            let bite = if share >= 1. && blow.push == (0., 0.) { 0 } else { (s.order.len() as f32 * crate::tuning::tumble::BITE) as usize };
            if n > bite { if bite > 0 { s.order[..n].select_nth_unstable(bite); } n = bite; }
        }
        if roof && n > self.splinter_room() as usize {
            self.sim.cut = s;
            return false;
        }
        // The piece it met, as it was when it was met, and what broke behind it.
        let struck = struck.or_else(|| s.order[..n.max(1).smaller(s.order.len())].iter().min().map(|i| *i as u32 as usize)).filter(|_| !matches!(cut, Cut::None));
        let rung = struck.and_then(|i| crate::bulk::Bulk::met(slots, skin, spots, plan(f).grain, i));
        let under = s.broke.first().and_then(|i| crate::bulk::Bulk::met(slots, skin, spots, plan(f).grain, *i as usize));
        if let Some(r) = rung && blow.who.is_some() && let Some(e) = self.events.iter().rev().find(|e| e.kind == Ev::Hit) { let (x, y) = (e.x, e.y); self.rung.tell(Ev::Hit, x, y, r); }
        // Which places, and whether they were struck off or only came down with the rest.
        let mut off = std::mem::take(&mut s.off);
        off.clear();
        off.extend(s.order[..n].iter().map(|i| (*i as u32 as usize, true)));
        // A place that is empty is cold. What was in it is not, unless it was alight: the blow puts that out.
        let mut warm = std::mem::take(&mut s.warm);
        warm.clear();
        let mut goes = |b: &mut Body, i: usize| { let w = b.drop(&slots[i], i); if w.heat <= ALIGHT && (w.heat > 0 || w.frail > 0) { warm.push((i, w.heat, w.frail)); } };
        for (i, _) in &off { goes(b, *i); }
        let mut down = n;
        if done { off.extend(s.order[n..].iter().map(|i| (*i as u32 as usize, false))); } else {
            for i in s.broke.iter().map(|i| *i as usize) { b.drop(&slots[i], i); off.push((i, false)); }
            crate::minds::unstrapped(f, b, &mut off);
            for (i, _) in &off[n..] { goes(b, *i); }
            down = off.len();
            if blow.apart { s.fell.clear(); } else { b.loose(l, &mut s.flood, &mut s.fell); } off.extend(s.fell.iter().map(|i| (*i as usize, false))); self.why_loose(s.fell.len()); }
        for (i, _) in &off[down..] { goes(b, *i); }
        for (i, heat, frail) in &warm { (b.skin[*i].heat, b.skin[*i].frail) = (*heat, *frail); }
        let cool = |b: &mut Body, warm: &[(usize, u8, u8)]| for (i, ..) in warm { if !b.skin[*i].held { (b.skin[*i].heat, b.skin[*i].frail) = (0, 0); } };
        // Before what is left goes down as one body: that would take the gland along, and nobody could have it any more.
        if let Some((_, id)) = blow.who { self.gland_goes(f, b, id, &mut off, &s.spots, blow); }
        if big { if let Some((_, id)) = blow.who { self.crown_sheds(f, b, id, &mut off, &s.spots, blow); } }
        else if done && !self.goes_down(f, b, &mut off, blow) { self.leave_suit(f, b, &mut off, blow, share >= 1.); }
        if let Some((_, id)) = blow.who { self.let_go(f, b, id, &mut off, &s.spots, blow); }
        let rings = stopped > 0.25;
        if let Some((at, stuff)) = plate_hit.filter(|_| rings) {
            let back = push.1.arctangent2(push.0) + std::f32::consts::PI;
            self.blow_clashes(stuff, (at.0, at.1, at.2), back, stopped, matches!(cut, Cut::Blade { .. }));
            self.events.push(Event { kind: Ev::Clang, x: at.0, y: at.1, h: at.2, n: stopped, cells: off.len() as u64, mob: blow.who.map(|w| w.0) });
            if let Some(r) = rung { self.rung.tell(Ev::Clang, at.0, at.1, r); }
        }
        if off.is_empty() { cool(b, &warm); (s.off, s.warm) = (off, warm); self.sim.cut = s; return done; }
        if anatomy(f).bleeds.is_some() && !done { b.leak = (b.leak + off.iter().filter(|(i, _)| !slots[*i].worn).count() as f32 * DRIPS).smaller(LEAK_MAX); }

        // A piece flies as one: thrown together, turning about its middle. It is grains again when it lands.
        let at = |i: usize| s.spots[i];
        let mut mid = [(V(0., 0., 0.), 0.); 2];
        for (i, a) in &off { let g = &mut mid[*a as usize]; *g = (g.0 + at(*i), g.1 + 1.); }
        let mid = mid.map(|g| g.0 * (1. / Alike::larger(g.1, 1.)));
        // What flies goes the way the blade went.
        let push = match &self.sim.touch { Some(t) if push != (0., 0.) => { let k = crate::tuning::contact::ASIDE; (push.0 * (1. - k) + t.way.0 * k, push.1 * (1. - k) + t.way.1 * k) } _ => push };
        let rng = self.rng();
        let way = [0, 1].map(|k| { let k = if k == 0 { 0.5 } else if matches!(cut, Cut::Ball { .. }) { 0.6 } else { 1. }; (push.0 * rng.between(1.4, 2.6) * k + rng.between(-0.6, 0.6), push.1 * rng.between(1.4, 2.6) * k + rng.between(-0.6, 0.6), rng.between(1.2, 3.) * k, V(rng.between(-5., 5.), rng.between(-5., 5.), rng.between(-3., 3.))) });
        // Some of it is spray: more from a ball than from an edge. The rest stays together, unless there is no more creature.
        let (blast, spray) = if matches!(cut, Cut::Ball { .. }) { (5., 0.12) } else { (0.8, 0.05) };
        // Two at a time, and never more in the air than a save takes (`whole.rs`): past that it is all spray.
        let room = self.sim.pieces.len() + 2 <= PIECES;
        let whole = [!done, true].map(|w| w && room);
        let first = self.sim.pieces.len() as u32;
        if room { for (mid, w) in mid.iter().zip(&way) { self.sim.pieces.push(Piece { at: *mid, v: V(w.0, w.1, w.2), spin: w.3, t: 0., broken: false, done: false }); } }
        let within = self.within(blow.at.0, blow.at.1);
        let mut unkept = crate::flakes::Tally::default();
        // What the blow met first, and was stopped by.
        let met = off.iter().find(|o| o.1).map(|o| b.skin[o.0].stuff);
        for (i, a) in &off {
            // Furniture is worth nothing to anybody: some of it lies there, and the rest is only seen to fly.
            if blow.built && !roof && whim(*i ^ 0x33) > CRUMBS { unkept.add(&b.skin[*i]); continue; }
            let (at, s, mid, w) = (at(*i), b.skin[*i], mid[*a as usize], way[*a as usize]);
            let r = at - mid;
            let spin = w.3.cross(r);
            let loose = !whole[*a as usize] || whim(*i ^ 0x55) < spray;
            let k: f32 = if loose { blast * whim(*i) * whim(*i) } else { 0. };
            let (x, y) = self.home(at.0, at.1, at.2, within);
            let host = if loose || (x, y) != (at.0, at.1) { 0 } else { first + *a as u32 + 1 };
            let grain = Grain { host, ..s.loose(x, y, at.2, (w.0 + spin.0 + r.0 * k * 3., w.1 + spin.1 + r.1 * k * 3., w.2 + spin.2 + r.2 * k), blow.iron) };
            self.free(if roof && s.worth == 0. { grain.rubble() } else { grain });
        }
        cool(b, &warm);
        s.warm = warm;
        // The way an edge went that met it somewhere; that of a swing that was not looked at so closely is the one it had.
        let tilt = match cut {
            Cut::Blade { normal: n, .. } if self.sim.touch.is_some() => { let (s, c) = self.player.face.sine_cosine(); let n = if n.2 < 0. { n * -1. } else { n }; (n.1 * c - n.0 * s).arctangent2(n.2) }
            _ => self.sim.swing_tilt,
        };
        let at = mid[(n > 0) as usize];
        let (spot, back) = ((at.0, at.1, at.2), (push.1).arctangent2(push.0) + std::f32::consts::PI);
        self.off_all(&unkept, spot, (-push.0 * 1.6, -push.1 * 1.6, 1.3));
        if let Some(s) = met.filter(|_| rings && plate_hit.is_none() || blow.built) { self.blow_clashes(s, spot, back, stopped, matches!(cut, Cut::Blade { .. })); }
        self.prism_rings(f, at, stopped, blow.who);
        if let Some(r) = rung { for ev in [Ev::Clang, Ev::Shed, Ev::Chip] { self.rung.tell(ev, at.0, at.1, r); } self.rung.tell(Ev::Skids, place.0, place.1, r); }
        if let Some(r) = under { self.rung.tell(Ev::Crunch, place.0, place.1, r); }
        if rings && plate_hit.is_none() { self.events.push(Event { kind: Ev::Clang, x: at.0, y: at.1, h: at.2, n: stopped, cells: off.len() as u64, mob: blow.who.map(|w| w.0) }); }
        if !done && s.broke.len() >= HEARD { self.events.push(Event { kind: Ev::Crunch, x: place.0, y: place.1, h: place.2, n: self.sim.felt, cells: s.broke.len() as u64, mob: blow.who.map(|w| w.0) }); }
        if thrust == Thrust::Square && stopped > SKIDS { self.events.push(Event { kind: Ev::Skids, x: place.0, y: place.1, h: place.2, n: stopped, cells: 0, mob: blow.who.map(|w| w.0) }); }
        match blow.who {
            Some((kind, _)) => self.events.push(Event { kind: Ev::Shed, x: at.0, y: at.1, h: at.2, n: tilt, cells: off.len() as u64, mob: Some(kind) }),
            None => self.events.push(Event { kind: Ev::Chip, x: at.0, y: at.1, h: at.2, n: f as usize as f32, cells: off.len() as u64, mob: None }),
        }
        s.off = off;
        self.sim.cut = s;
        done
    }

    /// What was in its hand leaves it: because the arm did, because the hand cannot hold, or because the blow was on the
    /// thing itself. It goes as one, and lies where it lands. A ball breaks what it hits; a blade that takes the arm does not.
    fn let_go(&mut self, f: Figure, b: &mut Body, owner: u32, off: &mut Vec<(usize, bool)>, spots: &[V], blow: &Blow) {
        let (push, blade) = (blow.push, matches!(blow.cut, Cut::Blade { .. }));
        let slots = &lean(f).plan.slots;
        let all = b.whole[Zone::Held as usize];
        if all == 0 || !drops(f) { return; }
        let count = |hit: bool| off.iter().filter(|(i, a)| *a == hit && slots[*i].zone == Zone::Held).count() as u32;
        let (hit, fell) = (count(true), count(false));
        let holds = b.zones[Zone::Held as usize];
        if holds + fell + if blade { hit } else { 0 } < all / 4 || fell == 0 && hit as f32 <= all as f32 * KNOCKED && able(f, Can::Grip, |z| b.share(z)) > 0. { return; }
        let mut body = Body::of(f, false, 0);
        off.retain(|(i, a)| { let mine = (!*a || blade) && slots[*i].zone == Zone::Held; if mine { body.put(lean(f).plan, *i, b.skin[*i]); body.inherits(b, *i); } !mine });
        for i in 0..slots.len() { if slots[i].zone == Zone::Held && b.skin[i].held { let s = b.drop(&slots[i], i); body.put(lean(f).plan, i, s); body.inherits(b, i); } }
        let (sum, n) = body.skin.iter().zip(spots).filter(|(s, _)| s.held).fold((V::default(), 0.), |a, (_, p)| (a.0 + *p, a.1 + 1.));
        let mid = sum * (1. / Alike::larger(n, 1.));
        let to = self.within(mid.0, mid.1);
        let at = self.home(mid.0, mid.1, mid.2, to);
        let shift = V(at.0 - mid.0, at.1 - mid.1, 0.);
        let parts = self.sim.pose.iter().map(|p| Part { at: p.at + shift, turn: p.turn }).collect();
        let id = self.sim.next_id;
        self.sim.next_id += 1;
        let rng = self.rng();
        let (v, spin) = (V(push.0 * rng.between(1.5, 2.8) + rng.between(-0.8, 0.8), push.1 * rng.between(1.5, 2.8) + rng.between(-0.8, 0.8), rng.between(1.8, 3.2)), V(rng.between(-6., 6.), rng.between(-6., 6.), rng.between(-4., 4.)));
        // The dead drop theirs: nobody struck it from them.
        if b.left > 0 { self.events.push(Event { kind: Ev::Disarm, x: mid.0, y: mid.1, h: mid.2, n: 1., cells: n as u64, mob: None }); }
        self.lost.push(crate::lost::Lost { id, figure: f, body, parts, at: mid + shift, v, spin, rests: false, t: 0., owner, suit: None, shard: None, wear: None, limp: None });
    }

    /// Whatever a creature still holds drops where it stands.
    pub(crate) fn fall(&mut self, m: &mut Mob) { self.change_falls(m); if m.body.skin.is_empty() || m.body.left > 0 { self.cleave(m, 1., 0, Cut::Ball { eye: V(m.x, m.y, m.h + 0.8), dir: V(0., 0., 1.) }, (0., 0.), true); }
        // What does not come apart has no grains to leave: if heat, ice or a coat gave it a skin, that goes with it.
        if !parts(m.kind) { m.body = Body { rev: m.body.rev + 1, ..Body::default() }; }
        m.body.leak = 0.; self.appetite_drops(m); }

    pub(crate) fn free(&mut self, g: Grain) {
        if self.grains.len() < GRAINS_MAX { return self.grains.push(g); }
        // The floor can only hold so much: dust makes room, and if there is none within reach, two of a kind become one
        // that is worth both.
        let at = self.sim.sink;
        self.sim.sink = (at + 64) % GRAINS_MAX;
        let mut near = (at..at + 64).map(|k| k % GRAINS_MAX);
        if let Some(k) = near.clone().find(|k| self.grains[*k].worth <= 0. && !self.grains[*k].protected()) { self.lift(k); self.grains[k] = g; }
        else if g.worth > 0. {
            let k = near.find(|k| self.grains[*k].iron == g.iron && !self.grains[*k].protected())
                .or_else(|| (!self.grains[at].protected()).then_some(at))
                .or_else(|| self.grains.iter().position(|p| !p.protected()));
            if let Some(k) = k {
                if self.grains[k].worth <= 0. { self.lift(k); self.grains[k] = g; }
                else { self.grains[k].worth += g.worth; }
            }
        }
    }

    // ------------------------------------------------------------ places
    /// Whether something at this height cannot be here: a wall, a shut door, or furniture it is not above.
    #[inline]
    pub(crate) fn shut(&self, x: f32, y: f32, h: f32) -> bool { let i = self.floor.idx(x, y); let f = self.floor.flags[i]; !self.floor.tiles[i].open() || f & OPAQUE != 0 || f & SOLID != 0 && h < 0.8 }
    /// The nearest open place on the side from which it was struck.
    pub(crate) fn within(&self, x: f32, y: f32) -> (f32, f32) {
        let toward = if self.sim.nobody {
            if !self.shut(x, y, 0.) { return (x, y); }
            // On an empty floor the placeholder player stands inside the outer wall.
            let (a, b) = (x.floor(), y.floor());
            if let Some(near) = (-1..=1).flat_map(|j| (-1..=1).map(move |i| {
                let (u, v) = (a + i as f32, b + j as f32);
                (x.clamp(u + 0.02, u + 0.98), y.clamp(v + 0.02, v + 0.98))
            })).filter(|&(u, v)| !self.shut(u, v, 0.))
                .min_by(|p, q| (p.0 - x).hypotenuse(p.1 - y).against(&(q.0 - x).hypotenuse(q.1 - y)))
            { return near; }
            self.floor.start
        } else { (self.player.x, self.player.y) };
        let (dx, dy) = (toward.0 - x, toward.1 - y);
        let n = (dx.hypotenuse(dy) * 4.).ceil().larger(1.);
        (0..n as i32).map(|k| (x + dx * k as f32 / n, y + dy * k as f32 / n)).find(|p| !self.shut(p.0, p.1, 0.)).unwrap_or(toward)
    }
    /// A body reaches into the walls it stands against; what comes off it may not. `to` is somewhere open.
    pub(crate) fn home(&self, x: f32, y: f32, h: f32, to: (f32, f32)) -> (f32, f32) {
        if !self.shut(x, y, h) { return (x, y); }
        (1..12).map(|k| { let u = k as f32 / 12.; (x + (to.0 - x) * u, y + (to.1 - y) * u) }).find(|p| !self.shut(p.0, p.1, h)).unwrap_or(to)
    }
    /// The shortest way off a tile with furniture on it.
    fn way_out(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (u, v) = (x - x.floor(), y - y.floor());
        [(1. - u, 1., 0.), (u, -1., 0.), (1. - v, 0., 1.), (v, 0., -1.)].into_iter().filter(|o| !self.shut(x + o.1, y + o.2, 0.)).min_by(|a, b| a.0.against(&b.0)).map(|o| (o.1, o.2))
    }
    /// Whether the player could see this tile, asked once a step for each.
    fn seen(&mut self, x: f32, y: f32) -> bool {
        let i = self.floor.idx(x, y);
        if self.sim.view[i] == 0 { self.sim.view[i] = 1 + self.sees_tile(x, y) as u8; }
        self.sim.view[i] == 2
    }
    fn sees_tile(&self, x: f32, y: f32) -> bool { clear(&self.floor, self.player.x, self.player.y, x.floor() + 0.5, y.floor() + 0.5, false) }

    // ------------------------------------------------------------ heaps
    #[inline(always)]
    pub(crate) fn heap_at(&self, x: f32, y: f32) -> usize { let w = self.floor.w as usize * HEAPS; ((y * HEAPS as f32) as usize).smaller(self.floor.h as usize * HEAPS - 1) * w + ((x * HEAPS as f32) as usize).smaller(w - 1) }
    /// How high the grains lie at a point.
    // Asked by every grain that moves; the web build, made small, would call it.
    #[inline(always)]
    pub fn heap(&self, x: f32, y: f32) -> f32 { self.sim.heaps.get(self.heap_at(x, y)).map_or(0., |n| ((*n).min(255) / LAYER) as f32 * GRAIN) }
    /// A floor that has just been laid has none yet, and nothing lies there.
    pub(crate) fn heaps_sized(&mut self) {
        let want = self.floor.w as usize * self.floor.h as usize * HEAPS * HEAPS;
        if self.sim.heaps.len() != want { self.sim.heaps = vec![0; want]; }
    }
    pub(crate) fn settle(&mut self, k: usize) { if self.grains[k].stuff.rises() { return; } let i = self.heap_at(self.grains[k].x, self.grains[k].y); if let Some(n) = self.sim.heaps.get_mut(i) { *n = n.saturating_add(1); } }
    /// Takes a grain off its heap, if it was on one.
    pub(crate) fn grain_out(&mut self, k: usize) { self.lift(k); self.grains.swap_remove(k); }
    pub(crate) fn lift(&mut self, k: usize) { if self.grains[k].mind == Mind::Lie && !self.grains[k].stuff.rises() { let i = self.heap_at(self.grains[k].x, self.grains[k].y); if let Some(n) = self.sim.heaps.get_mut(i) { *n = n.saturating_sub(1); } } }

    pub(crate) fn add_ether(&mut self, n: f32) {
        self.player.ether += n;
        self.mend();
        self.player.ether = self.player.ether.smaller(ETHER_MAX);
    }
    /// A full purse is a life, whether it fills with one missing or one goes missing with it full. What is over stays.
    fn mend(&mut self) {
        while self.player.ether >= ETHER_MAX - 0.01 && self.player.lives < self.player.max_lives && self.phase == Phase::Play {
            self.player.ether = (self.player.ether - ETHER_MAX).larger(0.);
            self.player.lives += 1;
            self.party_rises();
            self.emit(Ev::Mend, self.player.x, self.player.y, 1.);
            self.say("Your ether is full, and becomes a life.");
        }
    }
    /// Whether a grain would be taken in, if it can be seen.
    fn reels(&self, g: &Grain, at: (f32, f32), r: f32) -> bool { !(g.mind == Mind::Reel || g.iron || g.heat > 0.8 || (g.x - at.0).hypotenuse(g.y - at.1) > r || g.worth > self.room() || g.worth <= 0. && !self.salvages_grain(g)) }
    /// Fallen leaves, mown grass and cloth dust are litter.
    fn salvages_grain(&self, g: &Grain) -> bool {
        self.salvages(g.stuff) && match g.stuff {
            Stuff::Leaf => g.worth == Grain::SPLINTER,
            Stuff::Cloth => g.stays(),
            _ => true,
        }
    }
    pub(crate) fn salvage_drawn(&mut self, g: &Grain) { if let Some(s) = g.drawn_stock() { self.salvage(s); } }
    /// Whether `reel_in` would find any.
    pub(crate) fn would_reel(&self, at: (f32, f32), r: f32) -> bool {
        let seen = |x: f32, y: f32| match self.sim.view.get(self.floor.idx(x, y)) { Some(1) => false, Some(2) => true, _ => self.sees_tile(x, y) };
        self.grains.iter().any(|g| self.reels(g, at, r) && seen(g.x, g.y))
    }
    /// Every loose grain within `r` of a place that would be taken in close by sets out from there. Says how many.
    pub(crate) fn reel_in(&mut self, at: (f32, f32), r: f32) -> usize {
        let mut n = 0;
        for k in 0..self.grains.len() {
            let (gx, gy) = (self.grains[k].x, self.grains[k].y);
            if !self.reels(&self.grains[k], at, r) || !self.seen(gx, gy) { continue; }
            self.lift(k);
            let g = &mut self.grains[k];
            g.sets_out(k);
            g.host |= self.party.hosts();
            self.sim.coming += g.worth;
            if let Some(s) = g.drawn_stock() { self.sim.salvaging.add(s, 1); }
            n += 1;
        }
        n
    }
    /// Nothing lies on a tile any more: what did is beside it, on the player's side.
    pub(crate) fn clear_tile(&mut self, x: i32, y: i32) {
        let on = |a: f32, b: f32| a.floor() as i32 == x && b.floor() as i32 == y;
        let (px, py) = (self.player.x, self.player.y);
        for k in 0..self.grains.len() {
            if !on(self.grains[k].x, self.grains[k].y) { continue; }
            self.lift(k);
            let g = &mut self.grains[k];
            for _ in 0..16 { if !on(g.x, g.y) { break; } let d = (px - g.x).hypotenuse(py - g.y).larger(0.01); g.x += (px - g.x) / d * 0.15; g.y += (py - g.y) / d * 0.15; }
            if on(g.x, g.y) { (g.x, g.y) = (px, py); }
            (g.mind, g.t, g.host) = (Mind::Fly, 0., 0);
        }
        self.pools.drain(x, y, f32::MAX, |_| true);
        self.fires.retain(|f| (f.x, f.y) != (x, y));
    }
    /// What the purse can still take, counting what is on its way.
    fn room(&self) -> f32 { if self.phase != Phase::Play { 0. } else if self.player.lives < self.player.max_lives { f32::MAX } else { (ETHER_MAX - self.player.ether - self.sim.coming).larger(0.) } }

    /// Whether lantern light is on a point: the beam goes where the player looks.
    pub(crate) fn beamed(&self, x: f32, y: f32) -> bool {
        let p = &self.player;
        let (dx, dy) = (x - p.x, y - p.y);
        p.lamp_up && p.raise > 0.8 && dx.hypotenuse(dy) < p.sees * BEAM_REACH && angle_gap(dy.arctangent2(dx), p.face) < BEAM_HALF && clear(&self.floor, p.x, p.y, x, y, false)
    }

    pub(crate) fn ether_step(&mut self) {
        self.heaps_sized();
        self.minds();
        self.join();
        self.sits_back();
        self.why_mark("grains");
        self.lost_step();
        self.goods_step();
        self.bowled_step();
        self.props_step();
        self.why_mark("furniture");
        self.made_step();
        crate::icehouse::step(self);
        crate::gullet::step(self);
        crate::adrift::step(self);
        crate::caldera::step(self);
        self.secrets_step();
        self.sits_back();
        self.hoard_step();
        self.wonder_step();
        self.odd_step();
        self.sits_back();
        self.stores_step();
        self.bleed();
        self.stream_step();
        self.torrent_step();
        self.sky_step();
        self.snow_step();
        self.lake_step();
        self.icefall_step();
        self.leaves_step();
        self.leaf_blown();
        self.litter_step();
        self.stars_step();
        self.heavens_step();
        self.gathered_step();
        self.wet_step();
        self.flow_step();
        self.growth_step();
        self.hems_step();
        self.roots_step();
        self.green_step();
        self.flies_step();
        self.sits_back();
        self.why_mark("pools");
        self.flames();
        self.smoulder();
        self.why_mark("fires");
        self.heat_step();
        self.being_step();
        self.sits_back();
        self.stain_step();
        self.each(|w| w.shields_step());
        let (live, mut left) = (self.sim.live.0, f32::MAX);
        self.each(|w| { w.sim.live.0 = live; w.hafts_step(); left = left.smaller(w.sim.live.0); });
        self.sim.live.0 = left;
        self.soaking_step();
        self.pull();
        self.sits_back();
        self.each(|w| {
            w.mend();
            w.gear_step();
            w.craft_step();
            w.blaze_step();
            w.irons_step();
            w.powers_step();
            if !w.lies_down() { w.wounds_step(); }
            w.limbs_step();
            w.slab_step();
            w.stews_step();
            // A dry lamp drinks.
            let p = &mut w.player;
            if p.lamp_up && p.oil < 1. && p.ether > 0. { (p.oil, p.gear.fuel) = (1., Stuff::Oil); p.ether = (p.ether - LAMP_DRINKS * DT).larger(0.); }
        });
    }

    /// Water cools a chip. Solid material waits until it can be gathered or the bed can take it.
    fn wet_chip(&self, g: &mut Grain) -> bool {
        let wades = self.wades(g.x, g.y);
        // Whatever puts a fire out cools it. Only water takes hold of what lies in it.
        let lies = |is: fn(Stuff) -> bool| self.pools.bare_at(g.x, g.y, is) > g.h.larger(0.);
        let (cooled, soaked) = (wades || g.heat > 0. && lies(crate::wet::douses), wades || g.stays() && lies(|s| s == Stuff::Water));
        if cooled || soaked {
            g.heat = 0.;
            if soaked && g.worth == Grain::STAYS {
                *g = if g.stuff == Stuff::Gem || crate::crumbs::settles_as(g.stuff).is_none() {
                    g.splinter()
                } else { g.rubble() };
            }
        }
        wades
    }

    /// Every free grain, by itself. Thinking is dear, so each does it eight times a second and in turn.
    fn minds(&mut self) { if self.party.alone() { self.minds_of::<false>() } else { self.minds_of::<true>() } }
    fn minds_of<const PARTY: bool>(&mut self) {
        let (time, px, py, face) = (self.time, self.player.x, self.player.y, self.player.face);
        self.sim.beat = self.sim.beat.wrapping_add(1);
        let beat = self.sim.beat;
        let hosts: Vec<Host> = self.mobs.iter_mut().filter(|m| knits(m.kind) && !m.gone && m.mode != Mode::Dead && !m.whole()).map(|m| (m.id, m.x, m.y, m.h, m.kind == MobKind::Warden, { let f = m.figure(); m.body.wants(f) })).collect();
        // Where the wandering ones are thickest, by tile.
        let mut crowd = std::mem::take(&mut self.sim.crowd);
        crowd.clear();
        let mut spot = std::mem::take(&mut self.sim.spot);
        spot.clear();
        spot.resize(self.floor.tiles.len(), 0);
        self.sim.view.clear();
        self.sim.view.resize(self.floor.tiles.len(), 0);
        self.sim.coming = 0.;
        self.sim.salvaging.clear();
        for g in &self.grains {
            if g.mind == Mind::Reel { self.sim.coming += g.worth; if let Some(s) = g.drawn_stock() { self.sim.salvaging.add(s, 1); } }
            if g.mind != Mind::Creep || g.host != 0 || g.iron { continue; }
            let i = self.floor.idx(g.x, g.y);
            if spot[i] == 0 { crowd.push(Crowd { x: g.x.floor() + 0.5, y: g.y.floor() + 0.5, n: 0, worth: 0., to: None }); spot[i] = crowd.len() as u16; }
            let c = &mut crowd[spot[i] as usize - 1];
            c.n += 1;
            c.worth += g.worth;
        }
        // The beam, and what the eyes take in: the cosines of their half angles.
        let (look, wide, narrow) = ((face.cosine(), face.sine()), 1.05f32.cosine(), BEAM_HALF.cosine());
        let beam = if self.player.lamp_up && self.player.raise > 0.8 { (self.player.sees * BEAM_REACH).smaller(14.) } else { 0. };
        // Whoever has something to bind leaves the cloth where it is, to bind it with.
        let rags = self.player.wounds.binds().is_some();
        self.party_counts();
        let eyes = self.party_eyes();
        let mut pieces = std::mem::take(&mut self.sim.pieces);
        // One that was broken in the last pass has let everybody go by now.
        let turns: Vec<Part> = pieces.iter_mut().map(|p| {
            p.done |= p.broken;
            p.t += DT;
            p.broken |= p.t > 3.;
            p.v.2 -= 14. * DT;
            self.adrift_pulls(p.at.0, p.at.1, &mut p.v.0, &mut p.v.1, &mut p.v.2);
            let was = p.at;
            p.at = p.at + p.v * DT;
            // Off its old middle, round, and onto the new one.
            let turn = turned(p.spin);
            Part { at: p.at - turn.go(was), turn }
        }).collect();
        let (mut got, mut from, mut k) = (0f32, (0f32, 0f32, 0f32, 0f32), 0);
        // Who has arrived is noticed on the way past, for `join`. What leaves is replaced by one that has not had its turn, so
        // the places noted stay right.
        let (mut open, mut feet) = (takers(&self.mobs), std::mem::take(&mut self.sim.feet));
        open.retain(|o| !self.untold(o.x, o.y));
        feet.clear();
        while k < self.grains.len() {
            let think = (beat as usize + k) % 8 == 0;
            if think && self.adrift_stirs(k) { k += 1; continue; }
            // Most of them lie there or creep, most of the time, and that must cost next to nothing.
            if !think && matches!(self.grains[k].mind, Mind::Lie | Mind::Creep) {
                self.crawl(k, time);
                let g = &self.grains[k];
                if g.mind == Mind::Creep && open.iter().any(|o| o.has(g)) { feet.push(k as u32); }
                k += 1;
                continue;
            }
            let mut g = self.grains[k];
            g.t += DT;
            let (px, py, look, beam) = if PARTY { self.party_eye(&eyes, &g, (px, py, look, beam)) } else { (px, py, look, beam) };
            let (dx, dy) = (g.x - px, g.y - py);
            let d = (dx * dx + dy * dy).sqrt();
            let ahead = dx * look.0 + dy * look.1;
            // Whoever looks at them from close by has them: out of the air too, if they are long about falling.
            let ripe = match g.mind { Mind::Fly => 0.35 + 0.7 * whim(k), Mind::Lie | Mind::Creep => 0.1 + 0.4 * whim(k), _ => f32::MAX };
            if think && (g.worth > 0. || self.salvages_grain(&g)) && g.heat <= 0.8 && g.t > ripe && d < UNRAVEL_REACH && !(rags && g.stuff == Stuff::Cloth) && (d < 0.8 || ahead > d * wide) && g.worth <= self.room() && self.seen(g.x, g.y) {
                self.lift(k);
                g.sets_out(k);
                g.host |= self.party.hosts();
                self.sim.coming += g.worth;
                if let Some(s) = g.drawn_stock() { self.sim.salvaging.add(s, 1); }
                self.grains[k] = g;
                k += 1;
                continue;
            }
            let mut gone = false;
            match g.mind {
                Mind::Fly => {
                    g.cools(DT);
                    if let Some(p) = pieces.get_mut((g.host as usize).wrapping_sub(1)) {
                        let to = put(&turns[g.host as usize - 1], V(g.x, g.y, g.h));
                        (g.vx, g.vy, g.vh) = ((to.0 - g.x) / DT, (to.1 - g.y) / DT, (to.2 - g.h) / DT);
                        if !p.broken && to.2 > GRAIN && !self.shut(to.0, to.1, to.2) {
                            (g.x, g.y, g.h) = (to.0, to.1, to.2);
                            self.grains[k] = g;
                            k += 1;
                            continue;
                        }
                        // It has touched something: from here on each is by itself.
                        p.broken = true;
                    }
                    g.host = 0;
                    let rises = g.stuff.rises();
                    let floor = self.fly_grain(&mut g, rises);
                    if rises { gone = self.grain_rises(&mut g, floor, whim(k)); }
                    else if g.h <= floor {
                        g.h = floor;
                        if self.grain_meets(&mut g) { self.grains.swap_remove(k); continue; }
                        // What runs does not lie there as a grain: it joins what is on the floor, or starts a pool.
                        if g.stuff == Stuff::Ice && g.worth <= 0. && self.snow_takes(g.x, g.y) { self.grains.swap_remove(k); continue; }
                        if matches!(g.stuff, Stuff::Leaf | Stuff::Petal) && g.worth <= 0. && g.worth != Grain::SPLINTER && self.litter_lands(&g) { self.grains.swap_remove(k); continue; }
                        if g.stuff.row().flow.is_some() && g.worth <= 0. && !g.is_rubble() { if !self.runs_off(&g) { self.pour(g.stuff, g.x, g.y, g.holds()); } self.grains.swap_remove(k); continue; }
                        if self.wet_chip(&mut g) && g.worth == 0. { gone = true; }
                        if g.vh < -1.8 { g.vh *= -0.22 - 0.2 * whim(k); g.vx *= 0.55; g.vy *= 0.55; }
                        else if self.adrift_slides(&mut g) {}
                        else if g.vx.abs() + g.vy.abs() > 0.5 { g.vh = 0.; g.vx *= 0.8; g.vy *= 0.8; }
                        else {
                            // Down the side of the heap, if it is steep here.
                            let here = self.sim.heaps[self.heap_at(g.x, g.y)];
                            let e = 1. / HEAPS as f32;
                            let low = [(e, 0.), (-e, 0.), (0., e), (0., -e)].into_iter().filter(|o| !self.shut(g.x + o.0, g.y + o.1, 0.)).map(|o| (self.sim.heaps[self.heap_at(g.x + o.0, g.y + o.1)], o)).min_by_key(|a| a.0);
                            match low { Some((n, o)) if here > n + LAYER * 2 => { g.x += o.0; g.y += o.1; } _ => { (g.mind, g.t, g.vx, g.vy, g.vh) = (Mind::Lie, 0., 0., 0., 0.); } }
                        }
                    }
                }
                Mind::Lie | Mind::Creep => {
                    g.pinned = g.worth > 0. && d < beam && ahead > d * narrow && self.seen(g.x, g.y);
                    g.cools(8. * DT);
                    // Now and then it is asked what it lies in, which may have come there after it.
                    if (beat as usize + k).is_multiple_of(64) && !self.pools.cells.is_empty() && self.grain_meets(&mut g) { self.lift(k); gone = true; }
                    // Alight, it lasts about a second more.
                    else if g.heat > 0.8 { g.heat += 8. * DT * (0.6 + 0.6 * whim(k)); if g.heat > 1.6 { self.lift(k); gone = true; } }
                    else if g.is_rubble() {
                        if g.heat == 0. && g.t > crate::tuning::shards::SETTLES && (beat as usize + k).is_multiple_of(64) && self.roof_chip_settles(&g) {
                            self.lift(k);
                            gone = true;
                        }
                    }
                    else if g.worth <= 0. { if !g.protected() && g.t > if g.stays() { crate::tuning::drifts::SETTLES } else { DUST_LASTS } * (0.6 + 0.8 * whim(k)) {
                        // Water can reach it after it has landed, too.
                        if g.stays() { self.wet_chip(&mut g); }
                        if !g.protected() {
                            self.lift(k);
                            gone = true;
                            if g.stays() && let Some(into) = crate::crumbs::settles_as(g.stuff) { self.pour(into, g.x, g.y, crate::crumbs::BIT); }
                        }
                    } }
                    else if g.mind == Mind::Lie { if g.t > STIR_AFTER + 3. * whim(k) && !g.pinned && !self.growth_holds(g.x, g.y) { self.lift(k); (g.mind, g.t) = (Mind::Creep, 0.); } }
                    else {
                        // Back to what it was cut from; else to anything with a gap; else to the others.
                        let mut host = None;
                        let mut most = if g.iron { f32::MAX } else { CREEP_SEES };
                        for h in hosts.iter().filter(|h| h.4 == g.iron && h.5 >> g.stuff as u32 & 1 == 1) {
                            // Measured only if the square, which costs less, does not already say it is further.
                            let (dx, dy) = (h.1 - g.x, h.2 - g.y);
                            if dx * dx + dy * dy > most * most * 1.0001 { continue; }
                            let d = dx.hypotenuse(dy);
                            if d < most { (host, most) = (Some(h), d); }
                        }
                        let to = host.map(|h| (h.1, h.2)).or_else(|| {
                            let c = (spot[self.floor.idx(g.x, g.y)] as usize).checked_sub(1).filter(|_| !g.iron)?;
                            Some(match crowd[c].to { Some(to) => to, None => { let to = self.best(&crowd, c); crowd[c].to = Some(to); to } })
                        });
                        g.host = host.map_or(0, |h| h.0 + 1);
                        (g.vx, g.vy) = (0., 0.);
                        if let (Some((x, y)), false) = (to, g.pinned) {
                            let (dx, dy) = (x - g.x, y - g.y);
                            let n = dx.hypotenuse(dy).larger(0.05);
                            let v = CREEP * if g.iron { 2.2 } else { 1. } * (0.6 + 0.8 * whim(k)) * (n * 3.).smaller(1.);
                            // They go in files, not in a line: each leans aside, now one way, now the other.
                            let lean = (time * 3. + g.x * 2. + g.y * 1.3).sine() * 0.7;
                            (g.vx, g.vy) = ((dx - dy * lean) / n * v, (dy + dx * lean) / n * v);
                        }
                    }
                },
                Mind::Reel => {
                    // Not straight: it swings wide and tightens, as water does.
                    let (dx, dy, dh) = (px - g.x, py - g.y, EYE_H - 0.3 - g.h);
                    let d = (dx * dx + dy * dy + dh * dh).sqrt().larger(0.05);
                    let v = 1.5 + g.t * 14.;
                    let bend = (0.9 - g.t * 1.5).larger(0.) * if g.host & 1 == 1 { 1. } else { -1. };
                    g.x += (dx - dy * bend) / d * v * DT;
                    g.y += (dy + dx * bend) / d * v * DT;
                    g.h += dh / d * v * DT + (0.6 - g.t).larger(0.) * 1.2 * DT;
                    if d < 0.55 || g.t > 1.2 {
                        got += if PARTY { self.party_takes(&g) } else { g.worth };
                        from = (from.0 + g.x, from.1 + g.y, from.2 + g.h, from.3 + 1.);
                        self.salvage_drawn(&g);
                        self.fly_to_glass(&g, if g.worth > 0. { 0. } else { 3. });
                        gone = true;
                    }
                }
            }
            if gone { self.grains.swap_remove(k); } else {
                let lies = g.mind == Mind::Lie && self.grains[k].mind != Mind::Lie;
                self.grains[k] = g;
                if lies { self.settle(k); }
                if g.mind == Mind::Creep && open.iter().any(|o| o.has(&g)) { feet.push(k as u32); }
                k += 1;
            }
        }
        (self.sim.crowd, self.sim.spot, self.sim.feet) = (crowd, spot, feet);
        if pieces.iter().all(|p| p.done) { pieces.clear(); }
        self.sim.pieces = pieces;
        self.party_got();
        if got > 0. {
            self.add_ether(got);
            let n = from.3.larger(1.);
            self.events.push(Event { kind: Ev::Unravel, x: from.0 / n, y: from.1 / n, h: from.2 / n, n: got, cells: from.3 as u64, mob: None });
        }
    }

    /// Advance the same flight and contacts whether or not a floor is being watched.
    fn fly_grain(&mut self, g: &mut Grain, rises: bool) -> f32 {
        self.adrift_pulls(g.x, g.y, &mut g.vx, &mut g.vy, &mut g.vh);
        g.vh -= if rises { -14. } else { 14. } * DT;
        let (x, y) = (g.x + g.vx * DT, g.y + g.vy * DT);
        // What comes down on furniture slips off it.
        let here = self.shut(g.x, g.y, g.h);
        let off = if here { self.way_out(g.x, g.y) } else { None };
        if let Some(o) = off { (g.vx, g.vy) = (o.0 * 3., o.1 * 3.); g.x += g.vx * DT; g.y += g.vy * DT; }
        else {
            // Most steps end on the tile they began on, and that has just been asked.
            let (tx, ty, h) = (g.x.floor(), g.y.floor(), g.h);
            // How high it is goes by the ground under it, and higher ground than it is itself is a wall.
            let tall = self.floor.tall;
            let from = if tall { self.floor.ground_at(g.x, g.y) } else { 0. };
            let shut = |x: f32, y: f32| if (x.floor(), y.floor()) == (tx, ty) { here } else { self.shut(x, y, h) || tall && self.floor.ground_at(x, y) - from > h };
            if shut(x, g.y) { g.vx *= -0.35; } else { g.x = x; }
            if shut(g.x, y) { g.vy *= -0.35; } else { g.y = y; }
            if tall { g.h += from - self.floor.ground_at(g.x, g.y); }
        }
        g.h += g.vh * DT;
        let floor = self.heap(g.x, g.y) + GRAIN * 0.5;
        // What runs and falls from high up is heard, and whoever is under it is met on the way.
        if g.vh < -crate::tuning::drips::MEETS && g.worth <= 0. && g.stuff.row().flow.is_some() {
            let on = self.drop_meets(g);
            if on.is_some() || g.h <= floor && g.vh < -crate::tuning::drips::LOUD { self.drop_lands(g, on); }
            // The rest of its way it runs down them.
            if on.is_some() { g.vh = -1.; }
        }
        floor
    }

    /// Liquid that has already entered a shaft keeps moving without waking the whole room clock.
    pub(crate) fn shaft_drops_fall(&mut self) {
        let mut k = 0;
        while k < self.grains.len() {
            let mut g = self.grains[k];
            if !g.is_shaft_drop() { k += 1; continue; }
            g.t += DT;
            let floor = self.fly_grain(&mut g, false);
            if g.h <= floor {
                g.h = floor;
                self.grain_meets(&mut g);
                self.pour(g.stuff, g.x, g.y, crate::tuning::wet::DROP);
                self.grains.swap_remove(k);
            } else {
                self.grains[k] = g;
                k += 1;
            }
        }
    }

    /// A grain that is not thinking: older, and a little further on if it was going anywhere.
    #[inline(always)]
    fn crawl(&mut self, k: usize, time: f32) {
        let Grain { x, y, vx, vy, mind, pinned, .. } = self.grains[k];
        self.grains[k].t += DT;
        if mind != Mind::Creep || pinned || vx == 0. && vy == 0. { return; }
        // Under doors, but not under furniture.
        let open = |x: f32, y: f32| { let i = self.floor.idx(x, y); self.floor.tiles[i].open() && self.floor.flags[i] & SOLID == 0 };
        let (mut to, tile) = ((x + vx * DT, y + vy * DT), |a: f32, b: f32| a as i32 != b as i32);
        if tile(to.0, x) && !open(to.0, y) { to.0 = x; }
        if tile(to.1, y) && !open(to.0, to.1) { to.1 = y; }
        // Up and down as it goes, each in its own time: there and back in a third of a second.
        let hop = (time * 2.9 + k as f32 * 0.32).fract() - 0.5;
        let hops = GRAIN * 0.5 + 0.03 * (1. - 4. * hop * hop);
        let h = if self.grains[k].stuff.rises() { self.head_room(to.0, to.1) - hops } else { self.heap(to.0, to.1) + hops };
        let g = &mut self.grains[k];
        (g.x, g.y, g.h) = (to.0, to.1, h);
    }

    /// Where those on one tile are drawn: the most, the nearest, that they could walk to.
    fn best(&self, crowd: &[Crowd], from: usize) -> (f32, f32) {
        let me = &crowd[from];
        let mut best = (me.n as f32, (me.x, me.y));
        // From no distance at all a crowd pulls as hard as it is big: one that is not big enough need not be measured.
        for c in crowd.iter().filter(|c| c.n as f32 > me.n as f32) {
            let d = (c.x - me.x).hypotenuse(c.y - me.y);
            let pull = c.n as f32 / (1. + d);
            if pull > best.0 && d < CREEP_SEES && clear(&self.floor, me.x, me.y, c.x, c.y, false) { best = (pull, (c.x, c.y)); }
        }
        best.1
    }

    /// One grain crosses between the world and the glass: `to` 0 the purse, 1 the gems, 2 out of the purse to here.
    fn fly_to_glass(&mut self, g: &Grain, to: f32) { self.events.push(Event { kind: Ev::Grain, x: g.x, y: g.y, h: g.h, n: to, cells: u32::from_be_bytes([0, g.rgb[0], g.rgb[1], g.rgb[2]]) as u64, mob: None }); }
    /// A thing taken goes through the glass as what it was made of.
    pub(crate) fn taken(&mut self, f: Figure, x: f32, y: f32) {
        let p = plan(f);
        let step = (p.slots.len() / 48).max(1);
        for s in p.slots.iter().step_by(step) { let g = Event { kind: Ev::Grain, x: x + s.at.0, y: y + s.at.1, h: 0.4 + s.at.2, n: 1., cells: u32::from_be_bytes([0, s.rgb[0], s.rgb[1], s.rgb[2]]) as u64, mob: None }; self.events.push(g); }
    }

    /// Grains that have reached a body find a place on it. Enough of them with nobody to go to make one.
    fn join(&mut self) {
        let mut mobs = std::mem::take(&mut self.mobs);
        let mut open = takers(&mobs);
        open.retain(|o| !self.untold(o.x, o.y));
        let feet = std::mem::take(&mut self.sim.feet);
        let mut changing = Vec::new();
        // So many find a place in a step; the others wait at its feet. Where one leaves, the last of all comes to stand, and may
        // want to climb too: so the same place is asked again.
        let (mut next, mut turns) = (0, JOIN_AT_ONCE);
        while turns > 0 && let Some(k) = feet.get(next).map(|k| *k as usize).filter(|k| *k < self.grains.len()) {
            let g = self.grains[k];
            let o = open.iter().position(|o| o.has(&g)).filter(|_| g.mind == Mind::Creep && g.host != 0 && !g.pinned);
            let Some(o) = o else { next += 1; continue };
            let m = &mut mobs[open[o].i];
            turns -= 1;
            let p = plan(m.figure());
            let n = p.slots.len();
            // A gap beside something it can hold on to, and the heart before the rest. It looks at so many places a step: on
            // a body that is nearly whole it may take a few.
            let start = self.rng().int(0, n as i32 - 1) as usize;
            // What it needs to do anything with comes before the rest; and once it can stand, iron goes on the outside.
            let (f, up) = (m.figure(), m.enough());
            let wants = |i: usize| { let s = &p.slots[i]; if s.zone == Zone::Heart || up && s.worn { 8 } else if anatomy(f).organs.iter().any(|o| o.of.contains(&s.zone) && m.body.share(s.zone) < o.full) { 7 } else { 0 } };
            let gap = (0..n.min(512)).map(|i| (start + i * 7919) % n).filter(|i| m.body.takes(f, &p.slots[*i], *i, g.stuff)).take(24).max_by_key(|i| wants(*i) + p.near[*i].iter().filter(|j| (**j as usize) < n && m.body.skin[**j as usize].held).count());
            let Some(i) = gap else { next += 1; continue };
            let i = m.prism_seat(i);
            m.body.take(p, i, &g);
            if m.limp.is_some() && !changing.contains(&open[o].i) { changing.push(open[o].i); }
            self.prism_sets(m, i);
            m.body.knit += 1;
            m.hp = m.hp.larger((m.max_hp as f32 * m.mass()).floor() as i32);
            if m.body.knit >= KNITS || m.whole() { let n = std::mem::take(&mut m.body.knit); self.events.push(Event { kind: Ev::Knit, x: m.x, y: m.y, h: m.h + 0.9, n: m.id as f32, cells: n as u64, mob: Some(m.kind) }); }
            if m.whole() { open.swap_remove(o); }
            self.grains.swap_remove(k);
        }
        let mut pose = std::mem::take(&mut self.sim.pose);
        for i in changing {
            let m = &mut mobs[i];
            m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
            m.refit_limp(&pose, m.leg_support());
        }
        self.sim.pose = pose;
        self.sim.feet = feet;
        mobs.append(&mut self.mobs);
        self.mobs = mobs;

        if self.mobs.iter().filter(|m| m.kind == MobKind::Husk && m.mode != Mode::Dead).count() >= HUSKS_MAX { return; }
        let Some((x, y)) = self.sim.crowd.iter().find(|c| c.worth >= HUSK_WORTH && !self.ends_who_rises(c.x, c.y) && !self.in_haven(c.x, c.y)).map(|c| (c.x, c.y)) else { return };
        self.sim.crowd.clear();
        // It is paid for by those who get up, whatever becomes of it, or the same ones could do it for ever.
        let mut cost = 0.;
        for g in self.grains.iter_mut().filter(|g| g.mind == Mind::Creep && g.host == 0 && !g.iron && (g.x.floor(), g.y.floor()) == (x.floor(), y.floor())) { cost += g.worth * HUSK_RISES_FOR; g.worth *= 1. - HUSK_RISES_FOR; }
        self.turns_to(x, y);
        let (px, py) = (self.player.x, self.player.y);
        let m = self.spawn(MobKind::Husk, x, y);
        // It starts as a blueprint with nobody in it. They climb in.
        m.body = Body::of(Figure::Husk, false, 0);
        m.hp = 1;
        m.face = (py - y).arctangent2(px - x);
        m.set(Mode::Rise);
        let who = Some(m.kind);
        self.events.push(Event { kind: Ev::HuskRise, x, y, h: 0.8, n: cost, cells: 0, mob: who });
        self.noise(x, y, noise::HIT, false);
        if !self.sim.told_husk && self.news(x, y) { self.sim.told_husk = true; self.say("You left the pieces. They have found each other."); }
    }

    /// Whether getting up here is the end of whoever does it: on a trap, or in a fire. The pieces lie as they lay, and would try again.
    fn ends_who_rises(&self, x: f32, y: f32) -> bool { self.hot(x, y) || self.floor.things.iter().any(|t| !t.gone && crate::traps::live(t) && (t.x - x).abs() < 0.6 && (t.y - y).abs() < 0.6) }

    // ------------------------------------------------------------ fire
    /// Sets a tile alight, if there is anything there to burn or `fuel` of its own.
    pub(crate) fn ignite(&mut self, x: f32, y: f32, fuel: f32) -> bool {
        if self.floor.courtyard_ward(x, y) { return false; }
        let (tx, ty) = (x.floor() as i32, y.floor() as i32);
        if tx < 0 || ty < 0 || tx >= self.floor.w || ty >= self.floor.h || !self.floor.tile(x, y).open() || self.watery(x, y) && self.adrift_fuel(x, y) <= 0. || self.fires.iter().any(|f| (f.x, f.y) == (tx, ty)) || self.fires.len() >= FIRES_MAX { return false; }
        let wood = self.floor.things.iter().any(|t| !t.gone && takes_fire(t) && t.x.floor() as i32 == tx && t.y.floor() as i32 == ty) || self.elder_on(tx, ty);
        let fuel = fuel.larger(if wood { WOOD_BURNS } else { 0. }).larger(self.fuel_on(tx, ty)).larger(self.adrift_fuel(x, y)).larger(self.growth_fuel(tx, ty)).larger(self.green_fuel(tx, ty)).larger(self.door_fuel(x, y));
        if fuel <= 0. { return false; }
        self.fires.push(Fire { x: tx, y: ty, heat: 0.15, fuel });
        self.came_to_fire(Meet::Light, tx, ty);
        self.emit(Ev::Ignite, tx as f32 + 0.5, ty as f32 + 0.5, fuel);
        self.noise(tx as f32 + 0.5, ty as f32 + 0.5, 8., true);
        true
    }

    /// A flame is knocked off its perch and lands where it is sent.
    pub(crate) fn spill(&mut self, i: usize, angle: f32) {
        let t = &self.floor.things[i];
        if self.floor.courtyard_ward(t.x, t.y) { return; }
        let t = &mut self.floor.things[i];
        let (x, y) = match t.kind {
            ThingKind::Torch => { let o = t.out(); (t.x + o.0 * 0.6, t.y + o.1 * 0.6) }
            _ => { t.on = false; (t.x + angle.cosine(), t.y + angle.sine()) }
        };
        // It goes the way it was pushed, and what was in it goes first.
        if t.kind == ThingKind::Cauldron { t.face = angle; let to = self.within(x, y); self.pour(Stuff::Tallow, to.0, to.1, crate::tuning::made::CAULDRON_HOLDS); self.events.push(Event { kind: Ev::Pour, x, y, h: 0.4, n: Stuff::Tallow as usize as f32, cells: crate::tuning::made::CAULDRON_HOLDS as u64, mob: None }); }
        if crate::perches::is_perch(self.floor.things[i].kind) { self.floor.things[i].on = true; self.perch_goes(i, angle); }
        self.emit(Ev::Smash, x, y, 1.);
        self.coals_fall(i, x, y);
    }

    fn flames(&mut self) {
        let time = self.time;
        let spread = (time * 4.) as i32 != ((time - DT) * 4.) as i32;
        let mut fires = std::mem::take(&mut self.fires);
        let mut next = vec![];
        for f in &mut fires {
            f.fuel -= DT;
            f.heat = if f.fuel > 1. { (f.heat + DT * 0.9).smaller(1.) } else { f.fuel.larger(0.) };
            // Along anything that has been spilt it runs.
            if spread && f.heat > 0.6 { for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] { let runs = self.fuel_on(f.x + dx, f.y + dy).larger(self.growth_fuel(f.x + dx, f.y + dy)).larger(self.green_fuel(f.x + dx, f.y + dy)) > 0.8; let fans = self.sky_fans(f.x, f.y, dx, dy) * self.green_slows(f.x + dx, f.y + dy); if self.rng().chance((if runs { RUNS } else { 0.1 }) * fans) { next.push((f.x + dx, f.y + dy, self.lit_by(f.x, f.y))); } } }
        }
        if spread { for f in fires.iter().filter(|f| f.heat > 0.3) { self.blades_catch(f.x, f.y); } }
        // What burnt is gone, and so is what was in it.
        fires.retain(|f| {
            if f.fuel > 0. { return true; }
            // Put out is not burnt out.
            if self.sim.doused.contains(&(f.x, f.y)) { return false; }
            self.pools.drain(f.x, f.y, f32::MAX, |s| meet(s, Stuff::Ember) == Some((Meet::Light, true)));
            self.growth_burnt(f.x, f.y);
            self.green_burnt(f.x, f.y);
            for i in 0..self.floor.things.len() {
                let t = &self.floor.things[i];
                if t.gone || !takes_fire(t) || t.x.floor() as i32 != f.x || t.y.floor() as i32 != f.y { continue; }
                self.burnt(i);
            }
            false
        });
        self.sim.doused.clear();
        fires.append(&mut self.fires);
        self.fires = fires;
        for (x, y, by) in next { self.ignite_by(x as f32 + 0.5, y as f32 + 0.5, 0., by); }
        self.forget_sparks();

        self.each(|w| { if w.burns(w.player.x, w.player.y) && !w.legs_bear() { let (x, y) = (w.player.x, w.player.y); let slag = !w.fires.iter().any(|f| (f.x, f.y) == (x as i32, y as i32)); w.sear(if w.slaking(x, y) { "wet quicklime, underfoot" } else if slag { "slag, underfoot" } else { w.lit_by(x.floor() as i32, y.floor() as i32).says() }, x, y); } });
        if self.fires.is_empty() { return; }
        // Loose grains on a hot tile take the heat, each as its stuff does.
        let beat = self.sim.beat as usize;
        let (a, b) = self.fires.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), f| ((a.0.smaller(f.x as f32), a.1.smaller(f.y as f32)), (b.0.larger(f.x as f32 + 1.), b.1.larger(f.y as f32 + 1.))));
        // Which tiles are hot, by tile: there may be forty of them, and thousands of grains to ask.
        let mut hot = vec![false; self.floor.tiles.len()];
        for f in self.fires.iter().filter(|f| f.heat > 0.35) { hot[(f.y * self.floor.w + f.x) as usize] = true; }
        for k in (beat % 4..self.grains.len()).step_by(4) {
            let g = &self.grains[k];
            if g.h > 0.6 || g.x < a.0 || g.x > b.0 || g.y < a.1 || g.y > b.1 || g.mind == Mind::Reel || g.heat > 0.8 || !hot[self.floor.idx(g.x, g.y)] { continue; }
            let (s, x, y, r) = (g.stuff, g.x, g.y, g.stuff.row());
            // What does not burn only grows hot.
            if r.tinder > 0. {
                self.grains[k].heat += r.tinder * 4. * DT * 2.;
                if self.grains[k].heat > 0.8 { self.came(s, Stuff::Ember, x, y); }
            } else if r.warmth.takes > 0. { self.grains[k].heat += (ALIGHT as f32 / 255. - g.heat) * r.warmth.takes * 4. * DT * 2.; }
        }
    }
    /// A thing that fire has had all of.
    pub(crate) fn burnt(&mut self, i: usize) {
        self.snow_bared(i);
        if self.tree_burnt(i) { return; }
        self.leaves_remains(i);
        let (x, y, kind) = { let t = &mut self.floor.things[i]; t.gone = true; (t.x, t.y, t.kind) };
        // What hangs over something solid never stood in the way itself.
        if self.floor.things[i].solid { self.unblock(x, y); }
        self.spill_out(i);
        if kind == ThingKind::Coffer { self.coffer_bursts(i, true); }
        self.emit(Ev::Consumed, x, y, kind as usize as f32);
    }
    pub(crate) fn hot(&self, x: f32, y: f32) -> bool { let t = (x.floor() as i32, y.floor() as i32); self.fires.iter().any(|f| f.heat > 0.35 && (f.x, f.y) == t) || self.pools.at(x, y).is_some_and(|(s, d)| d > crate::tuning::made::SEARS && gem_matter::bank::sears(s)) || self.slaking(x, y) }

    /// The same for feet: slag no wider than a stride is stepped over.
    pub(crate) fn burns(&self, x: f32, y: f32) -> bool {
        let slag = |x: f32, y: f32| self.pools.at(x, y).is_some_and(|(s, d)| d > crate::tuning::made::SEARS && gem_matter::bank::sears(s));
        self.hot(x, y) && !(slag(x, y) && [(0.3, 0.), (0., 0.3)].iter().any(|(dx, dy)| !self.hot(x + dx, y + dy) && !self.hot(x - dx, y - dy)))
    }

    /// Puts fire to a creature at a height, or all over its feet.
    pub(crate) fn kindle(&mut self, m: &mut Mob, h: f32) {
        // The ward that stops a blow stops the fire on the blade.
        if self.floor.courtyard_ward(m.x, m.y) { return; }
        if self.shield_catches(m) { return; }
        if !burnable(m.kind) || m.mode == Mode::Dead { return; }
        if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
        let p = plan(m.figure());
        let mut pose = std::mem::take(&mut self.sim.pose);
        m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
        let mut lit = 0;
        for (i, s) in p.slots.iter().enumerate() {
            let k = m.body.skin[i];
            if lit >= 40 || !k.held || k.heat > 200 || k.stuff.row().tinder == 0. { continue; }
            let q = &pose[s.part as usize];
            if (q.put(s.at).2 - m.h - h).abs() < 0.12 { m.body.light(i); lit += 1; }
        }
        self.sim.pose = pose;
    }

    /// Every grain that burns tries those beside it, and may be done.
    pub(crate) fn catch(&mut self, p: &Plan, b: &mut Body) {
        for i in 0..p.slots.len() {
            let s = b.skin[i];
            if !s.held || s.heat <= 200 { continue; }
            for n in p.near[i] {
                let cold = |n: u16| b.skin.get(n as usize).filter(|o| o.held && o.heat <= 200).map(|o| o.stuff.row().tinder);
                // Iron does not burn, but it does not keep the fire from what is on the other side of it.
                let n = match cold(n) { Some(0.) => p.near[n as usize][self.sim.beat as usize / 6 % 6], _ => n };
                let Some(t) = cold(n) else { continue };
                // Packed under iron it gets little air.
                let t = if p.slots[n as usize].worn && b.plated > 0 { t * crate::tuning::blows::AIRLESS } else { t };
                let t = if b.damped() { t * b.damp(n as usize).burns(b.skin[n as usize].stuff) } else { t };
                if self.rng().chance(t * CATCHES) { b.light(n as usize); }
            }
            if self.rng().chance(BURNS_OUT) { b.drop(&p.slots[i], i); for n in p.near[i] { b.singe(n as usize, 0.35); } }
        }
    }
    /// What nothing holds up any more falls straight down.
    pub(crate) fn come_down(&mut self, f: Figure, b: &mut Body, pose: &[Part], within: (f32, f32)) {
        let (l, mut c) = (lean(f), std::mem::take(&mut self.sim.cut));
        b.loose(l, &mut c.flood, &mut c.fell);
        for i in c.fell.iter().map(|i| *i as usize) {
            let slot = &l.plan.slots[i];
            let (s, at) = (b.drop(slot, i), pose[slot.part as usize].put(slot.at));
            if s.worth <= 0. && whim(i ^ 0x33) > CRUMBS { continue; }
            let (x, y) = self.home(at.0, at.1, at.2, within);
            self.free(s.loose(x, y, at.2, (0.4 * whim(i) - 0.2, 0.4 * whim(i + 9) - 0.2, 0.), false));
        }
        self.sim.cut = c;
    }

    /// Bodies that are alight: it goes from grain to grain, and what has burnt is not theirs any more.
    fn smoulder(&mut self) {
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && parts(m.kind)) {
            // Whoever is falling is over the pool and not in it.
            let wet = m.h < 0.4 && !m.falling() && self.doused_at(m.x, m.y);
            if !wet && m.h < 0.8 && m.body.hot < 40 && self.hot(m.x, m.y) { self.kindle(m, 0.1); }
            if m.body.hot == 0 { continue; }
            if wet { self.came_to_fire(Meet::Quench, m.x.floor() as i32, m.y.floor() as i32); m.body.douse(); continue; }
            if m.mode == Mode::Sleep { m.set(Mode::Rise); }
            if (self.sim.beat.wrapping_add(m.id)) % 6 != 0 { continue; }
            // It carries the fire to whatever it blunders into.
            let (x, y) = (m.x, m.y);
            self.ignite(x, y, 0.);
            let p = plan(m.figure());
            let mut pose = std::mem::take(&mut self.sim.pose);
            m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
            let (footing, left) = (m.leg_support(), m.body.left);
            self.catch(p, &mut m.body);
            // What it was holding up comes down.
            let within = self.within(m.x, m.y);
            if self.sim.beat.wrapping_add(m.id) % 24 == 0 { self.come_down(m.figure(), &mut m.body, &pose, within); }
            if m.body.left != left { m.refit_limp(&pose, footing); }
            if !m.stands_up() { m.hp = 0; }
            self.sim.pose = pose;
            m.hp = m.hp.smaller((m.max_hp as f32 * (m.mass() - ENOUGH) / (1. - ENOUGH)).ceil() as i32);
            if m.hp <= 0 {
                let at = (m.x, m.y, m.h + 0.8);
                self.events.push(Event { kind: Ev::Consumed, x: at.0, y: at.1, h: at.2, n: -1., cells: m.body.left as u64, mob: Some(m.kind) });
                self.die(m);
            }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }

    // ------------------------------------------------------------ what runs in them
    /// Where a creature has been cut, what is in it comes out, drop by drop, and it eats at iron if that is what it does.
    fn bleed(&mut self) {
        let beat = self.sim.beat;
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && parts(m.kind)) {
            let turn = beat.wrapping_add(m.id * 5);
            let corrodes = turn % 12 == 0 && m.h < 0.4 && !self.untold(m.x, m.y) && self.pools.at(m.x, m.y).is_some_and(|(s, _)| crate::traps::eats(s));
            let drips = turn % DRIP_EVERY == 0 && m.body.leak >= 1.;
            if !corrodes && !drips { continue; }
            if m.body.skin.is_empty() { m.body = Body::of(m.figure(), true, m.body.rev); }
            let f = m.figure();
            let p = plan(f);
            let n = p.slots.len();
            let mut pose = std::mem::take(&mut self.sim.pose);
            m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut pose, &mut self.sim.spare);
            let (footing, left) = (m.leg_support(), m.body.left);
            let place = |i: usize| pose[p.slots[i].part as usize].put(p.slots[i].at);
            let within = self.within(m.x, m.y);
            if let (true, Some(stuff)) = (drips, m.sap()) {
                let (rgb, start) = (stuff.row().flow.map_or([0; 3], |f| f.rgb), self.rng().int(0, n as i32 - 1) as usize);
                // Out of the edge of a gap: a grain still held, next to one that is not.
                let edge = |&i: &usize| m.body.skin[i].held && !p.slots[i].worn && p.near[i].iter().any(|j| m.body.skin.get(*j as usize).is_some_and(|s| !s.held) && !p.slots[*j as usize].worn);
                let drops = m.body.leak.smaller(DRIPS_AT_ONCE) as usize;
                let mut raw: Vec<usize> = (0..n.min(400)).map(|k| (start + k * 7919) % n).filter(edge).take(drops).collect();
                // A narrow wound can fall between sampled grains. Check the rest before calling it closed.
                if raw.is_empty() { raw.extend((start..n).chain(0..start).filter(edge).take(drops)); }
                if raw.is_empty() { m.body.leak = 0.; }
                for i in raw {
                    m.body.leak -= 1.;
                    m.body.spent += 1.;
                    let at = place(i);
                    let (x, y) = self.home(at.0, at.1, at.2, within);
                    let v = (0.5 * whim(i) - 0.25 + 0.3 * m.face.cosine(), 0.5 * whim(i + 5) - 0.25 + 0.3 * m.face.sine(), 0.4 * whim(i + 11));
                    let (stuff, rgb) = m.body.drips((stuff, rgb));
                    self.free(Grain::dust(x, y, at.2, v, stuff, rgb));
                }
            }
            if corrodes {
                let pool = self.pools.at(m.x, m.y).map(|p| p.0);
                let start = self.rng().int(0, n as i32 - 1) as usize;
                let mut eaten: Vec<usize> = (0..n.min(600)).map(|k| (start + k * 7919) % n).filter(|&i| m.body.skin[i].held && pool.is_some_and(|s| meet(s, m.body.skin[i].stuff) == Some((Meet::Eat, true))) && place(i).2 - m.h < 0.9).take(EATS).collect();
                if let Some(s) = pool { eaten.truncate(self.acid_bites(m.x, m.y, s, eaten.len())); }
                if let (Some(s), Some(i)) = (pool, eaten.first()) { self.came(s, m.body.skin[*i].stuff, m.x, m.y); }
                for i in eaten {
                    let (s, at) = (m.body.drop(&p.slots[i], i), place(i));
                    m.body.gnawed(p, i);
                    let (x, y) = self.home(at.0, at.1, at.2, within);
                    self.free(s.loose(x, y, at.2, (0., 0., 0.), m.kind == MobKind::Warden));
                }
            }
            if m.body.left != left { m.refit_limp(&pose, footing); }
            self.sim.pose = pose;
            self.living_injuries(m);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }

    // ------------------------------------------------------------ the Warden and the purse
    /// Close enough, it takes the substance back out of you, through the glass, and wears it.
    fn pull(&mut self) {
        let Some(k) = self.mobs.iter().position(|m| m.kind == MobKind::Warden && !m.gone) else { return };
        // The Warden pulls the one it is after.
        let whom = self.party_after(self.mobs[k].kind);
        self.sit(whom);
        let m = &self.mobs[k];
        let (x, y, d, mode) = (m.x, m.y, (m.x - self.player.x).hypotenuse(m.y - self.player.y), m.mode);
        if matches!(mode, Mode::Chase | Mode::Windup | Mode::Attack) && d < PULL_REACH && self.player.ether > 0. {
            let n = (PULLS * DT).smaller(self.player.ether);
            if !std::mem::replace(&mut self.sim.told_pull, true) { self.say("The Warden draws the ether out of your glass. Stagger it, and it comes back."); }
            self.player.ether -= n;
            self.sim.stolen += n;
            self.sim.pulled += n;
            let g = Grain { iron: true, ..Grain::new(x, y, 1.4, (0., 0., 0.), [120, 240, 220], Stuff::Ether, Mind::Lie) };
            self.fly_to_glass(&g, 2.);
            let p = plan(Figure::Warden);
            let at = self.rng().int(0, p.slots.len() as i32 - 1) as usize;
            let b = &mut self.mobs[k].body;
            if !b.skin.is_empty() { for i in 0..12 { b.take(p, (at + i) % p.slots.len(), &g); } }
            if self.sim.pulled >= 1.5 { let n = std::mem::take(&mut self.sim.pulled); self.emit(Ev::Pull, x, y, n); }
        } else if matches!(mode, Mode::Stagger | Mode::Flee | Mode::Dead) && self.sim.stolen > 0. {
            self.sim.told_pull = false;
            // As much as there is room for; the rest when there is.
            let n = self.sim.stolen.smaller(self.room());
            if n <= 0. { return; }
            self.sim.stolen -= n;
            self.sim.pulled = 0.;
            self.events.push(Event { kind: Ev::Unravel, x, y, h: 1.6, n, cells: 0, mob: Some(self.mobs[k].kind) });
            self.add_ether(n);
        }
    }

    /// The Warden stands up whole somewhere else, and what is left of it here goes too.
    pub(crate) fn warden_whole(&mut self, m: &mut Mob) {
        m.body = Body { rev: m.body.rev, ..Default::default() };
        let mut k = 0;
        while k < self.grains.len() { if self.grains[k].iron { self.lift(k); self.grains.swap_remove(k); } else { k += 1; } }
    }

    /// Whether the books agree with what is there: for tests, on any step. What it finds wrong, in words.
    pub fn audit(&self) -> Result<(), String> {
        self.clouds.audit()?;
        for m in self.mobs.iter().filter(|m| !m.body.skin.is_empty()) {
            let (b, p) = (&m.body, plan(m.figure()));
            let mut zones = [0; Zone::COUNT];
            let worn = b.skin.iter().zip(&p.slots).filter(|(s, k)| s.held && k.worn).count() as u32;
            let plated = b.skin.iter().zip(&p.slots).filter(|(s, k)| s.held && k.plate()).count() as u32;
            if plated != b.plated { return Err(format!("{:?} {} has {plated} grains of armour, says {}", m.kind, m.id, b.plated)); }
            if worn != b.worn { return Err(format!("{:?} {} wears {worn}, says {}", m.kind, m.id, b.worn)); }
            for (s, k) in b.skin.iter().zip(&p.slots) { zones[k.zone as usize] += s.held as u32; }
            let (left, hot) = (b.skin.iter().filter(|s| s.held).count() as u32, b.skin.iter().filter(|s| s.held && s.heat > 200).count() as u32);
            if (zones, left, hot) != (b.zones, b.left, b.hot) { return Err(format!("{:?} {}: holds {left} ({hot} hot) in {zones:?}, says {} ({}) in {:?}", m.kind, m.id, b.left, b.hot, b.zones)); }
            if let Some(s) = b.skin.iter().find(|s| if s.stuff.row().tinder > 0. { s.heat > 0 && s.heat <= ALIGHT } else { s.heat > ALIGHT }) { return Err(format!("{:?} {} has {s:?}", m.kind, m.id)); }
            if b.warm == 0 && b.skin.iter().any(|s| s.held && (s.heat > 0 && s.heat <= ALIGHT || s.frail > 0)) { return Err(format!("{:?} {} is warm and does not know it", m.kind, m.id)); }
            if m.body.clad > 0 { let mut over = [0; Zone::COUNT]; for (s, k) in b.skin.iter().zip(&p.slots) { over[k.over as usize] += (s.held && k.worn) as u32; } if over != b.over { return Err(format!("{:?} {} wears {over:?}, says {:?}", m.kind, m.id, b.over)); } }
            if m.mode == Mode::Dead && left > 0 { return Err(format!("{:?} {} is dead and holds {left}", m.kind, m.id)); }
        }
        self.pools.audit()?;
        self.growth.audit()?;
        self.smoke.audit(&self.floor)?;
        self.player.gear.audit()?;
        if !self.player.arms_sane(self.floor.tiles.len(), self.floor.things.len()) { return Err("The load or a flying shaft is out of bounds.".into()); }
        self.audit_shields()?;
        self.audit_piece()?;
        if !self.player.loadout_sane() { return Err("A weapon is assigned somewhere it cannot be carried.".into()); }
        self.player.wounds.audit()?;
        self.player.limbs.audit()?;
        if let Some(c) = self.pools.cells.iter().find(|c| { let p = self.pools.spot(c.at); self.floor.tile(p.0, p.1) == Tile::Water && c.stuff.row().warmth.melts.is_none() }) { return Err(format!("{c:?} lies in standing water")); }
        let mut heaps = vec![0u32; self.sim.heaps.len()];
        for (k, g) in self.grains.iter().enumerate() {
            if ![g.x, g.y, g.h, g.vx, g.vy, g.vh, g.heat, g.t, g.worth].iter().all(|v| v.is_finite()) { return Err(format!("grain {k}: {g:?}")); }
            if matches!(g.mind, Mind::Fly | Mind::Lie | Mind::Creep) && !self.floor.tile(g.x, g.y).open() { return Err(format!("grain {k} is in a wall: {g:?}")); }
            if g.mind == Mind::Lie && !g.stuff.rises() { if let Some(n) = heaps.get_mut(self.heap_at(g.x, g.y)) { *n += 1; } }
        }
        if let Some(i) = (0..heaps.len()).find(|i| heaps[*i] != self.sim.heaps[*i] as u32) { return Err(format!("heap {i}: {} lie there, {} counted", heaps[i], self.sim.heaps[i])); }
        if !self.player.ether.is_finite() || !(0. ..=ETHER_MAX).contains(&self.player.ether) { return Err(format!("a purse of {}", self.player.ether)); }
        Ok(())
    }

    /// Everything loose, for tests and for the curious: how many, and what they come to.
    pub fn loose(&self) -> (usize, f32) {
        let lost = self.lost.iter().flat_map(|l| &l.body.skin).filter(|s| s.held).map(|s| s.worth);
        self.grains.iter().map(|g| g.worth).chain(lost).filter(|w| *w > 0.).fold((0, 0.), |a, w| (a.0 + 1, a.1 + w))
    }
}

/// What a creature's grains come to, and those it has eaten.
pub fn weight(m: &Mob) -> f32 { m.maw.iter().map(|g| g.worth).sum::<f32>() + if m.body.skin.is_empty() { worth(m.figure()) } else { m.body.skin.iter().filter(|s| s.held).map(|s| s.worth).sum() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_a_torso_cannot_keep_a_living_figure_up() {
        let mut w = World::lab(5);
        let m = w.spawn(MobKind::Smith, 9.5, 5.);
        let f = m.figure();
        m.body = Body::whole(f);
        let p = plan(f);
        let torso: Vec<_> = p.slots.iter().enumerate().filter(|(_, s)| s.zone == Zone::Torso).collect();
        let half = torso.len().div_ceil(2);
        for &(i, s) in &torso[..half - 1] { m.body.drop(s, i); }
        assert!(m.stands_up());
        let (i, s) = torso[half - 1];
        m.body.drop(s, i);
        assert!(m.hp > 0 && m.mass() > ENOUGH && m.body.share(Zone::Heart) == 1.);
        assert!(!m.stands_up());
    }

    /// The colour a place is seen in, whatever else is on it.
    fn seen(b: &Body, p: &Plan, i: usize) -> [u8; 3] { b.seen(&p.slots[i], i) }
    /// A PC makes what is no number with a sign and a phone without: one cut that place first and the other last.
    #[test]
    fn what_is_no_number_is_cut_last_on_every_machine() {
        let d = [2., f32::from_bits(0xffc0_0000), -1., f32::INFINITY, f32::from_bits(0x7fc0_0000), 0., f32::NEG_INFINITY];
        let mut l: Vec<usize> = (0..d.len()).collect();
        l.sort_by_key(|i| rank(d[*i], *i));
        assert_eq!(l, [6, 2, 5, 0, 3, 1, 4]);
    }
    /// Frost was painted over whatever was there, and the blueprint's own colour put back after it: burnt wood came out of the
    /// cold as good as new, and a bound edge as iron.
    #[test]
    fn frost_that_goes_leaves_char_and_tints_alone() {
        let f = Figure::Ironhand;
        let (p, mut b) = (plan(f), Body::of(f, true, 0));
        b.singe(3, 0.8);
        b.skin[4].rgb = [222, 210, 178];
        let was: Vec<_> = (0..9).map(|i| seen(&b, p, i)).collect();
        assert_ne!(was[3], p.slots[3].rgb);
        for i in 0..9 { b.rime(p, i, true); }
        assert!((0..9).any(|i| seen(&b, p, i) != was[i]));
        for i in 0..9 { b.rime(p, i, false); }
        assert_eq!((0..9).map(|i| seen(&b, p, i)).collect::<Vec<_>>(), was);
    }
    /// What leaves a body keeps the colour it was seen in; and what goes over to another body as it is keeps what is on it.
    #[test]
    fn what_comes_off_looks_as_it_did_there() {
        let f = Figure::Ironhand;
        let (p, mut b, mut to) = (plan(f), Body::of(f, true, 0), Body::of(f, false, 0));
        b.rusts(150);
        b.singe(7, 0.8);
        let i = (0..p.slots.len()).find(|i| p.slots[*i].stuff == Stuff::Iron && b.seen(&p.slots[*i], *i) != b.skin[*i].rgb).unwrap();
        for i in [i, 7] {
            let (was, on) = (b.seen(&p.slots[i], i), b.stain(i));
            let s = b.drop(&p.slots[i], i);
            assert_eq!((s.rgb, b.skin[i].rgb), (was, was));
            to.put(p, i, b.skin[i]);
            to.inherits(&b, i);
            assert_eq!((to.seen(&p.slots[i], i), to.stain(i), to.skin[i].rgb), (was, on, p.slots[i].rgb));
            b.put(p, i, s);
            assert_eq!((b.seen(&p.slots[i], i), b.stain(i)), (was, Default::default()), "painted once and not twice");
        }
    }
}
