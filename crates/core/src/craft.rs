//! What the player makes of loose matter. Grains of a stuff that would do for an edge are drawn in as ether is, and kept: a
//! few handfuls, worth nothing, for nothing but this. At a forge, an anvil or lit coals they are bound to the edge of the
//! blade in hand, and from then on it does what that stuff does, until it is worn off it. What runs is not kept: a blade is
//! dipped in it where it lies. What each stuff makes of an edge is in the bank (`Stuff::hone`); nothing here knows one by name.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::answers::{Lacks, alone};
use crate::poison::sickens;
use crate::data::Weapon;
use crate::arms_slots::WeaponSlots;
use crate::ether::{Body, Grain};
use crate::map::MobKind;
use crate::powers::{Power, Spell, Working};
use crate::state::*;
use crate::tuning::craft::*;
use crate::tuning::wares::HOOK_GOES;
use gem_matter::bank::Hone;
pub(crate) use gem_matter::laws::lights as flares;
use gem_matter::laws::{eats_metal, mixes_with_water};
use gem_matter::{Meet, Stuff, Zone, meet, plan};

/// Handfuls of loose stuff, by `Stuff`, in grains.
#[derive(Clone, Debug, PartialEq)]
pub struct Store([u16; Stuff::ALL.len()]);
crate::pack::pack_tuple!(Store 0 a);
/// So many grains of each stuff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Owed([u32; Stuff::ALL.len()]);
crate::pack::pack_tuple!(Owed 0 a);
impl Default for Owed { fn default() -> Owed { Owed(Store::count()) } }
impl std::ops::Deref for Owed { type Target = [u32]; fn deref(&self) -> &[u32] { &self.0 } }
impl std::ops::DerefMut for Owed { fn deref_mut(&mut self) -> &mut [u32] { &mut self.0 } }
impl Default for Store { fn default() -> Store { Store([0; Stuff::ALL.len()]) } }
impl Store {
    pub fn of(&self, s: Stuff) -> u16 { self.0[s as usize] }
    /// What there is, in the bank's order.
    pub fn all(&self) -> impl Iterator<Item = (Stuff, u16)> + '_ { Stuff::ALL.into_iter().map(|s| (s, self.of(s))).filter(|k| k.1 > 0) }
    /// Loose edge stock, leaf for the garden and cloth for Orra's bench.
    pub fn room(&self, s: Stuff) -> u16 { if s.hone().is_some() || matches!(s, Stuff::Leaf | Stuff::Cloth) { STORE_HOLDS.saturating_sub(self.of(s)) } else { 0 } }
    pub(crate) fn add(&mut self, s: Stuff, n: u16) { self.0[s as usize] += n.smaller(self.room(s)); }
    /// All of `n` or nothing.
    pub(crate) fn spend(&mut self, s: Stuff, n: u16) -> bool { let had = self.of(s); if had >= n { self.0[s as usize] = had - n; } had >= n }
    /// How much there is for a work that takes `n` of it: of the stuff itself, and if that is not enough, but some, of what makes it up.
    pub fn towards(&self, s: Stuff, n: u16) -> u16 { let had = self.of(s); had + if had < n { self.fills(s, n) } else { 0 } }
    /// Only where that would not do it by itself.
    fn fills(&self, s: Stuff, n: u16) -> u16 { s.made_up().map_or(0, |o| self.of(o)).smaller(n) }
    /// `n` for such a work, its own first, or nothing. Says how much of each went.
    pub(crate) fn pays(&mut self, s: Stuff, n: u16) -> Option<[(Stuff, u16); 2]> {
        if self.towards(s, n) < n { return None; }
        let own = self.of(s).smaller(n);
        let o = s.made_up().unwrap_or(s);
        self.0[s as usize] -= own;
        self.0[o as usize] -= n - own;
        Some([(s, own), (o, n - own)])
    }
    pub(crate) fn count() -> [u32; Stuff::ALL.len()] { [0; Stuff::ALL.len()] }
    pub(crate) fn clear(&mut self) { *self = Store::default(); }
}

/// What is bound to a blade, and how many grains of it are left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge { pub stuff: Stuff, pub left: u16 }
crate::pack::pack!(Edge { stuff, left });
/// What a blade was dipped in, and how many blows it is good for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coat { pub stuff: Stuff, pub left: u8 }
crate::pack::pack!(Coat { stuff, left });
/// Both, for each weapon in the order of `Weapon`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bound { pub edges: WeaponSlots<Option<Edge>>, pub coats: WeaponSlots<Option<Coat>> }
crate::pack::pack!(Bound { edges, coats });

/// How much of it a blade takes up, in full cells.
fn takes(s: Stuff) -> f32 { if sickens(s) { crate::tuning::poison::COAT } else { DIP_TAKES } }
/// Whether an edge of it may have something harder in it. Never the other way about: that would be a worse edge than it says.
fn edge_filled(s: Stuff) -> bool { s.made_up().is_some_and(|o| o.row().edge > s.row().edge) }
/// Whether a blade comes out of it wet with something worth having there.
pub fn coats(s: Stuff) -> bool { s.row().flow.is_some() && (flares(s) || eats_metal(s) || sickens(s)) }

pub(crate) fn named(s: &str) -> Option<Stuff> { Stuff::ALL.into_iter().find(|k| format!("{k:?}") == s) }
fn list(all: impl Iterator<Item = String>) -> String { let v: Vec<String> = all.collect(); if v.is_empty() { "none".into() } else { v.join(",") } }

impl Bound {
    pub(crate) fn brought(k: &crate::data::Kit) -> Bound { let mut b = Bound::default(); b.edges[Weapon::Sword as usize] = k.edge.map(|stuff| Edge { stuff, left: EDGE_TAKES }); b }
    /// Seconds from one swing of it to the next, for an arm so many times as slow as a whole one, where `drawn` of the windup only draws it back.
    pub fn takes(&self, w: Weapon, i: &crate::data::WeaponInfo, drawn: f32, slow: f32) -> f32 {
        crate::tuning::arms::between(i.windup, i.recovery, drawn, self.hone(w).map_or(1., |h| h.heft) * slow)
    }
    pub fn hone(&self, w: Weapon) -> Option<&'static Hone> { self.edges[w as usize].and_then(|e| e.stuff.hone()) }
    /// Changes whenever what a blade looks like does, and fits in 18 bits.
    pub(crate) fn look(&self, w: Weapon) -> u32 {
        let e = self.edges[w as usize].map_or(0, |e| (e.stuff as u32 + 1) | (e.left as u32 * 15).div_ceil(EDGE_TAKES as u32).min(15) << 7);
        e | self.coats[w as usize].map_or(0, |c| c.stuff as u32 + 1) << 11
    }
    /// Two words for the checkpoint, and back. Whatever is missing or makes no sense is bare iron.
    pub(crate) fn to_text(&self) -> String {
        format!("edges={} coats={}", list(self.edges.iter().enumerate().filter_map(|(i, e)| e.map(|e| format!("{i}:{:?}:{}", e.stuff, e.left)))), list(self.coats.iter().enumerate().filter_map(|(i, c)| c.map(|c| format!("{i}:{:?}:{}", c.stuff, c.left)))))
    }
    pub(crate) fn from_text(edges: Option<&str>, on: Option<&str>) -> Bound {
        let read = |s: Option<&str>| s.unwrap_or("").split(',').filter_map(|p| { let mut p = p.split(':'); let w = Weapon::from_index(p.next()?.parse().ok()?)?; Some((w as usize, named(p.next()?)?, p.next()?.parse::<u16>().ok().filter(|n| *n > 0)?)) }).filter(|k| Weapon::ALL[k.0].info().balls == 0).collect::<Vec<_>>();
        let mut b = Bound::default();
        for (w, stuff, left) in read(edges) { if stuff.hone().is_some() { b.edges[w] = Some(Edge { stuff, left: left.smaller(EDGE_TAKES) }); } }
        for (w, stuff, left) in read(on) { if coats(stuff) { b.coats[w] = Some(Coat { stuff, left: left.smaller(COAT_LASTS as u16 * HOOK_GOES) as u8 }); }
            // What a blade is made of may be on it in any amount it holds.
            else if stuff.row().flow.is_some() { b.coats[w] = Some(Coat { stuff, left: left.smaller(crate::tuning::uniques::LEECH_HOLDS as u16) as u8 }); } }
        b
    }
}

/// Something that can be done to the gear at a forge, an anvil or lit coals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work { /// Runs so much ether into whatever is nicked or cracked.
    Mend { what: &'static str, takes: i32 }, /// Puts a stuff on the blade in hand, in the place of what is there.
    Bind(Stuff), /// Holds the blade in hand in the coals until it glows.
    Glow, /// Puts the coals out.
    Snuff,
    /// Casts an arm of it, or fills up what is missing of one. See `crate::limbs`.
    Mould(Stuff),
    /// Holds a hand that does not burn in the fire.
    Heat }
/// One of them, and what stands in its way.
#[derive(Clone, Debug, PartialEq)]
pub struct Job { pub work: Work, pub can: Result<(), String> }
/// All of them, at one place.
#[derive(Clone, Debug, PartialEq)]
pub struct Bench { pub coals: bool, pub jobs: Vec<Job> }

/// What the player keeps for working matter with, and which power comes to hand.
#[derive(Clone, Debug, Default)]
pub struct Craft { pub store: Store, pub power: Power, /// How long the button has been down, and whether that has already done something.
    pub(crate) held: f32, pub(crate) turned: bool,
    pub spell: Spell, pub(crate) working: Working }
crate::pack::pack!(Craft { store, power, held, turned, spell, working });
impl Craft {
    pub(crate) fn sane(&self) -> bool {
        self.spell.check().is_ok() && self.working.sane(self.spell) && self.store.all().all(|(_, n)| n <= STORE_HOLDS)
    }
    pub(crate) fn brought(k: &crate::data::Kit) -> Craft { let mut c = Craft { power: k.power, ..Default::default() }; for (s, n) in k.store { c.store.add(*s, *n); } c }
    pub(crate) fn to_text(&self) -> String { format!("store={} power={}{}{}", list(self.store.all().map(|(s, n)| format!("{s:?}:{n}"))), self.power as usize, self.spell.suffix(), self.rig_text()) }
    pub(crate) fn from_text(store: Option<&str>, power: Option<&str>) -> Craft {
        let power = power.unwrap_or("");
        let (power, rig) = power.split_once('~').unwrap_or((power, ""));
        let (power, cut) = power.split_once(':').unwrap_or((power, ""));
        let mut c = Craft { power: power.parse::<usize>().ok().and_then(|i| Power::ALL.get(i).copied()).unwrap_or_default(), spell: Spell::read(cut).unwrap_or_default(), ..Default::default() };
        c.rig_from(rig);
        for (s, n) in store.unwrap_or("").split(',').filter_map(|p| p.split_once(':')) { if let (Some(s), Ok(n)) = (named(s), n.parse()) { c.store.add(s, n); } }
        c
    }
}

impl World {
    // ------------------------------------------------------------ gathering
    /// Whether another grain of it would be kept, counting those on their way.
    pub(crate) fn salvages(&self, s: Stuff) -> bool { self.player.craft.store.room(s) > self.sim.salvaging.of(s) }
    /// One has come in. What Mend put there out of nothing goes back to nothing first, so that breaking and mending the same
    /// door is no way to get rich.
    pub(crate) fn salvage(&mut self, s: Stuff) {
        let owing = &mut self.sim.owing[s as usize];
        if *owing > 0 { *owing -= 1; } else { self.player.craft.store.add(s, 1); }
    }
    /// So many places of a body made new again: more than was paid for, as a rule.
    pub(crate) fn owes(&mut self, f: gem_matter::Figure, missing: impl Fn(usize) -> bool) {
        for (i, s) in plan(f).slots.iter().enumerate() { if missing(i) { self.sim.owing[s.stuff as usize] += 1; } }
    }

    /// A gem comes out of a vein, and splinters of what it sat in with it.
    pub(crate) fn shed_shards(&mut self, x: f32, y: f32) { let to = self.within(x, y); let a = (y - self.player.y).arctangent2(x - self.player.x); self.edge_dust(Stuff::Gem, VEIN_SHEDS, to.0, to.1, a); }

    // ------------------------------------------------------------ binding
    /// How much there is of a stuff for the blade in hand: what is kept, and what is left of it on the edge, for that comes off
    /// again.
    pub fn to_hand(&self, s: Stuff) -> u16 { let (on, store) = (self.on_edge(s), &self.player.craft.store); on + if edge_filled(s) && store.of(s) + on > 0 { store.towards(s, EDGE_TAKES.saturating_sub(on)) } else { store.of(s) } }
    fn on_edge(&self, s: Stuff) -> u16 { let p = &self.player; p.gear.bound.edges[p.weapon as usize].filter(|e| e.stuff == s).map_or(0, |e| e.left) }
    /// Whether a stuff would go on the blade in hand, and what is wrong if not.
    fn binds(&self, s: Stuff) -> Result<(), String> {
        if self.player.weapon.info().balls > 0 { return Err("Take a blade in hand: this has no edge.".into()); }
        if !self.player.edged() { return Err("There is no iron on this to bind anything to.".into()); }
        if s.hone().is_none() { return Err("It would make no edge.".into()); }
        if self.player.gear.glows(self.player.weapon) { return Err("The blade glows. Let it go dark first.".into()); }
        if self.on_edge(s) >= EDGE_TAKES { return Err("It is on the edge already, and none of it is gone.".into()); }
        let had = self.to_hand(s);
        if had < EDGE_TAKES { return Err(format!("An edge takes {EDGE_TAKES} grains of {}. You are {} short.", s.row().name, EDGE_TAKES - had)); }
        Ok(())
    }
    /// What would go on the blade in hand next: the first stuff after the one it has of which there is enough.
    pub fn bindable(&self) -> Option<Stuff> {
        let p = &self.player;
        let from = p.gear.bound.edges[p.weapon as usize].map_or(0, |e| e.stuff as usize + 1);
        (0..Stuff::ALL.len()).map(|k| Stuff::ALL[(from + k) % Stuff::ALL.len()]).find(|&s| self.binds(s).is_ok())
    }
    /// What Use says of it. Coals take only a bare blade, or nobody could put them out any more.
    pub(crate) fn offers_edge(&self, coals: bool) -> Option<String> {
        let p = &self.player;
        if coals && p.gear.bound.edges[p.weapon as usize].is_some() { return None; }
        let s = self.bindable()?;
        Some(format!("Bind {} to the edge ({})", s.row().name, s.hone()?.says))
    }
    /// What can be done where the player stands and looks, if it is a place for such work: everything an edge could be made
    /// of, what else there is, and for each what stands in its way. The same answers decide whether it is done.
    pub fn bench(&self) -> Option<Bench> {
        let coals = self.at_bench()?;
        let mut jobs = vec![];
        if coals && let Some((what, takes)) = self.mending() {
            let short = takes as f32 - self.player.ether;
            jobs.push(Job { work: Work::Mend { what, takes }, can: if short <= 0. { Ok(()) } else { Err(format!("That takes {takes} ether. You are {} short.", short.ceil() as i32)) } });
        }
        jobs.extend(Stuff::ALL.into_iter().filter(|s| s.hone().is_some()).map(|s| Job { work: Work::Bind(s), can: self.binds(s) }));
        jobs.extend(self.limb_jobs(coals));
        if self.hot_bench().is_some() { jobs.push(Job { work: Work::Glow, can: self.heats() }); }
        // Last, so that nobody puts a fire out on the way to something else.
        if coals { jobs.push(Job { work: Work::Snuff, can: Ok(()) }); }
        Some(Bench { coals, jobs })
    }
    /// Whether Use has more than one thing to do here, so that somebody ought to be asked: two things that could go on or be
    /// put right, or one that would take the place of what is on the edge. Coals under a blade that has its edge are only
    /// put out, as ever; an anvil that can do nothing yet with what has been gathered is still worth a look at what it would take.
    pub fn bench_asks(&self) -> Option<Bench> {
        let b = self.bench()?;
        // Whoever bleeds has something else to do with the coals.
        if b.coals && self.sears_here() { return None; }
        let edge = self.player.gear.bound.edges[self.player.weapon as usize].is_some();
        let n = b.jobs.iter().filter(|j| j.can.is_ok() && match j.work { Work::Snuff | Work::Glow => false, Work::Bind(_) => !(b.coals && edge && self.forge().is_none()), Work::Mend { .. } | Work::Mould(_) | Work::Heat => true }).count();
        // A fire nobody has seen to is trimmed first, if there is nothing else to be done at it.
        if n == 0 && self.fire_low() { return None; }
        // A gun has no edge to look anything up for.
        let heats = b.jobs.iter().any(|j| j.work == Work::Glow && j.can.is_ok());
        (n > 1 || heats || !b.coals && self.player.weapon.info().balls == 0 && (n == 0 || edge)).then_some(b)
    }
    /// One thing of those `bench` lists, and only if it says so.
    pub fn work_bench(&mut self, work: Work) -> Result<(), String> {
        let job = self.bench().and_then(|b| b.jobs.into_iter().find(|j| j.work == work)).ok_or("Not here.")?;
        job.can?;
        match work { Work::Mend { takes, .. } => self.mend_at(takes), Work::Bind(s) => self.bind(s), Work::Snuff => self.snuff(), Work::Mould(_) => self.mould(), Work::Heat => self.hold_in_coals(), Work::Glow => self.holds_in() }
        self.prompt = self.target().map(|t| t.1);
        Ok(())
    }
    pub(crate) fn bind_edge(&mut self) {
        match self.bindable() { Some(s) => self.bind(s), None => self.say(format!("There is nothing to bind yet. An edge takes {EDGE_TAKES} grains of one stuff, broken loose and gathered.")) }
    }
    fn bind(&mut self, s: Stuff) {
        let (x, y, w) = (self.player.x, self.player.y, self.player.weapon as usize);
        if let Some(e) = self.player.gear.bound.edges[w].take() { let over = e.left.saturating_sub(self.player.craft.store.room(e.stuff)); self.player.craft.store.add(e.stuff, e.left); self.edge_dust(e.stuff, over, x, y, self.player.face); }
        let store = &mut self.player.craft.store;
        if !(store.spend(s, EDGE_TAKES) || edge_filled(s) && store.pays(s, EDGE_TAKES).is_some()) { return; }
        self.player.gear.bound.edges[w] = Some(Edge { stuff: s, left: EDGE_TAKES });
        // Whoever works at the edge has the blade out of the fire.
        self.player.gear.irons.held = None;
        self.sees_to_fire();
        self.codex_saw(s, crate::codex::Trait::Hones, x, y);
        self.events.push(Event { kind: Ev::Bound, x, y, h: 1., n: s as usize as f32, ..Default::default() });
        self.noise(x, y, crate::tuning::noise::HIT, true);
    }
    /// What comes off an edge lies on the floor as what it was.
    pub(crate) fn edge_dust(&mut self, s: Stuff, n: u16, x: f32, y: f32, a: f32) {
        let rgb = edge_rgb(s);
        for k in 0..n {
            let (u, v) = { let r = self.rng(); (r.between(-1., 1.), r.unit()) };
            self.free(Grain::dust(x, y, 1.1, (u - a.cosine() * (0.4 + v), (k % 5) as f32 * 0.5 - 1. - a.sine() * (0.4 + v), 1. + 1.6 * v), s, rgb));
        }
    }

    // ------------------------------------------------------------ using it
    /// How well the blade in hand bites, against iron as good as new.
    pub(crate) fn bites(&self) -> f32 { let p = &self.player; p.gear.bound.hone(p.weapon).map_or_else(|| p.gear.keen(p.weapon) * p.gear.temper(p.weapon).bites(), |h| h.bite) }
    /// Whether the blow that is landing is a hammer's, whatever swung it.
    pub(crate) fn hammers(&self) -> bool { self.sim.fist || self.sim.edge.is_some() && self.player.gear.bound.hone(self.player.weapon).is_some_and(|h| h.blunt) }
    /// The weight of what is in hand: 1 for iron. How long it takes to come back, and how far it throws.
    pub(crate) fn heft(&self) -> f32 { self.player.gear.bound.hone(self.player.weapon).map_or(1., |h| h.heft) }
    /// How much more harm a blow does.
    pub(crate) fn cuts(&self) -> i32 { self.player.gear.bound.hone(self.player.weapon).map_or(0, |h| h.cuts) }

    /// A blow is over. `met`: how much of what it met was as hard as iron; `far`: where. True if something bound to the
    /// blade took the wear, and the iron did not.
    pub(crate) fn edge_wears(&mut self, met: f32, far: f32) -> bool {
        let (x, y, a, w) = (self.player.x, self.player.y, self.player.face, self.player.weapon as usize);
        // Iron on something hard is a spark, and a spark is enough for oil. Over 1 it is being eaten, not struck.
        if (SPARKS..=1.).contains(&met) && self.player.gear.bound.coats[w].is_some_and(|c| flares(c.stuff)) && self.player.blade_heat(self.time) <= 0. { self.light_blade(0.6); }
        let Some(mut e) = self.player.gear.bound.edges[w] else { return false };
        let Some(h) = e.stuff.hone() else { return false };
        let all = h.shatters && met >= SHATTERS;
        let lost = if all { e.left } else { ((EDGE_TAKES as f32 * EDGE_WEAR * h.chips * met.larger(SOFT)).ceil() as u16).smaller(e.left) };
        let lost = lost.div_ceil(self.thrift());
        let (x, y) = self.home(x + a.cosine() * far, y + a.sine() * far, 1.1, (x, y));
        // Some of it is ground to nothing.
        self.edge_dust(e.stuff, if all { lost / 2 } else { (lost / 2).min(6) }, x, y, a);
        e.left -= lost;
        self.player.gear.bound.edges[w] = (e.left > 0).then_some(e);
        if e.left == 0 {
            self.events.push(Event { kind: Ev::EdgeGoes, x, y, h: 1.1, n: e.stuff as usize as f32, cells: lost as u64, mob: None });
            self.say(format!("{} is gone from the edge. The iron is as you left it.", capital(e.stuff.row().name)));
        }
        true
    }
    /// The blade has gone into somebody, with whatever it was dipped in. `lit`: and with fire on it.
    pub(crate) fn coat_lands(&mut self, m: &mut Mob, lit: bool) {
        // What a blow cannot reach, the coat on the blade does not reach either.
        if self.floor.courtyard_ward(m.x, m.y) { return; }
        if self.blade_lands(m) { return; }
        let w = self.player.weapon as usize;
        // What a blade is made of does nothing to whoever has none of it.
        let Some(mut c) = self.player.gear.bound.coats[w].filter(|c| coats(c.stuff)) else { return };
        if sickens(c.stuff) && !lit {
            c.left -= 1;
            self.player.gear.bound.coats[w] = (c.left > 0).then_some(c);
            self.poison_mob(m, takes(c.stuff) / COAT_LASTS as f32);
            if !m.quick() { self.idles(c.stuff, m); }
            return;
        }
        if flares(c.stuff) {
            // Once, and all of it, unless there was enough for twice.
            if !lit { return; }
            for h in [0.4, 0.9, 1.3] { self.kindle(m, h); }
            self.ignite_by(m.x, m.y, OIL_FLARES, crate::blame::Spark::You);
            c.left = c.left.saturating_sub(COAT_LASTS);
            self.player.gear.bound.coats[w] = (c.left > 0).then_some(c);
            return;
        }
        let eaten = self.eat_iron(m, c.stuff);
        c.left -= 1;
        self.player.gear.bound.coats[w] = (c.left > 0).then_some(c);
        // It does not ask whose iron it is.
        if self.player.gear.bound.edges[w].is_none_or(|e| e.stuff == Stuff::Iron) { let d = &mut self.player.gear.dull[w]; *d = (*d + BILE_DULLS).smaller(1.); }
        if eaten > 0 { self.steam(m.x, m.y); } else { self.idles(c.stuff, m); }
    }
    /// What was on the blade did nothing to what it went into.
    fn idles(&mut self, s: Stuff, m: &Mob) { let of = m.body.mostly(m.figure()); if alone(s, of) { self.tries(s, of, Lacks::Much, m.x, m.y); } }
    /// Iron on a creature comes away in flakes. Says how many grains.
    fn eat_iron(&mut self, m: &mut Mob, by: Stuff) -> usize {
        if !crate::ether::parts(m.kind) || m.mode == Mode::Dead { return 0; }
        let f = m.figure();
        if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
        let (p, n) = (plan(f), m.body.skin.len());
        let iron = |i: &usize| m.body.skin[*i].held && m.body.skin[*i].stuff == Stuff::Iron && (p.slots[*i].worn || p.slots[*i].zone == Zone::Held);
        let start = self.rng().int(0, n as i32 - 1) as usize;
        let off: Vec<usize> = (0..n).map(|k| (start + k * 7919) % n).filter(iron).take((n as f32 * BILE_EATS) as usize).collect();
        if off.is_empty() { return 0; }
        self.came(by, Stuff::Iron, m.x, m.y);
        let to = self.within(m.x, m.y);
        for &i in &off {
            let s = m.body.drop(&p.slots[i], i);
            m.body.gnawed(p, i);
            let a = i as f32 * 2.4;
            let (x, y) = self.home(m.x + a.cosine() * 0.25, m.y + a.sine() * 0.25, 0.5, to);
            self.free(s.loose(x, y, 0.5 + (i % 9) as f32 * 0.1, (a.cosine() * 0.7, a.sine() * 0.7, 0.8), m.kind == MobKind::Warden));
        }
        off.len()
    }
    /// What the blade in hand meets things with.
    pub(crate) fn blade_is(&self) -> Stuff { self.player.gear.bound.edges[self.player.weapon as usize].map_or_else(|| self.player.found().map_or_else(|| self.player.loot.get(self.player.weapon).map_or(Stuff::Iron, |m| m.material()), |p| p.stuff), |e| e.stuff) }
    /// Water takes off a blade whatever mixes with it, and has it from then on; and what undoes it is spent on it. Says whether either came about.
    pub(crate) fn rinse(&mut self, x: f32, y: f32) -> bool {
        let w = self.player.weapon as usize;
        let Some(c) = self.player.gear.bound.coats[w] else { return false };
        let much = takes(c.stuff) * c.left as f32 / COAT_LASTS as f32;
        if self.soaked_at(x, y) && mixes_with_water(c.stuff) { self.pour(c.stuff, x, y, much); }
        else if self.pools.drain(x as i32, y as i32, much, |s| meet(s, c.stuff) == Some((Meet::Cure, true))) > 0. { self.came(Stuff::Balm, c.stuff, x, y); }
        else { return false; }
        self.player.gear.bound.coats[w] = None;
        self.events.push(Event { kind: Ev::EdgeGoes, x, y, h: 0.1, n: c.stuff as usize as f32, ..Default::default() });
        true
    }
    /// The blade has gone through what lies on the floor there.
    pub(crate) fn dip(&mut self, x: f32, y: f32) {
        let w = self.player.weapon as usize;
        let Some((s, _)) = self.pools.at(x, y) else { return };
        // Nothing stays on a blade that runs itself.
        if self.player.shown(self.player.weapon).is_some_and(|m| m.material().row().flow.is_some()) { return; }
        let of = self.blade_is();
        // What is hard there is only struck.
        if !coats(s) { if gem_matter::bank::runs(s) > 0. { self.tries(of, s, Lacks::Heat(0.), x, y); } return; }
        let lasts = COAT_LASTS * self.thrift() as u8;
        if self.player.gear.bound.coats[w].is_some_and(|c| c.stuff == s && c.left >= lasts) { return; }
        // The hook makes more of what works by touching. Of what gets into somebody it only holds more.
        let most = takes(s) * if sickens(s) { self.thrift() as f32 } else { 1. };
        let got = self.pools.drain(x as i32, y as i32, most, |o| o == s);
        if got < takes(s) * 0.5 { return self.wets_little(s, x, y); }
        // What is in somebody afterwards is no more than was on the floor.
        let left = if sickens(s) { (got / takes(s) * COAT_LASTS as f32 + 0.01) as u8 } else { lasts };
        self.player.gear.bound.coats[w] = Some(Coat { stuff: s, left });
        self.events.push(Event { kind: Ev::Bound, x, y, h: 0.1, n: s as usize as f32, ..Default::default() });
        self.say(if sickens(s) { format!("The blade comes up wet with {}. Whoever has blood will sicken of it; and one spark, and it burns.", s.row().name) } else if flares(s) { format!("The blade comes up wet with {}. One spark, and it burns once.", s.row().name) } else { format!("The blade comes up wet with {}. It eats iron: theirs first, and then yours.", s.row().name) });
    }
    /// How much longer than iron the edge in hand stays alight.
    pub(crate) fn burns_on(&self) -> f32 { self.player.gear.bound.edges[self.player.weapon as usize].map_or(1., |e| 1. + EDGE_BURNS * e.stuff.row().tinder) }
    /// An edge that can burn does, for as long as there is fire on it.
    pub(crate) fn craft_step(&mut self) {
        let w = self.player.weapon as usize;
        if self.player.blade_lit_until <= self.time || !self.sim.beat.is_multiple_of(EDGE_BURNS_EVERY * self.thrift() as u32) { return; }
        let Some(e) = &mut self.player.gear.bound.edges[w] else { return };
        if e.stuff.row().tinder <= 0. { return; }
        e.left = e.left.saturating_sub(1);
        let e = *e;
        if e.left > 0 { return; }
        self.player.gear.bound.edges[w] = None;
        let (x, y) = (self.player.x, self.player.y);
        self.player.blade_lit_until = self.time;
        self.events.push(Event { kind: Ev::EdgeGoes, x, y, h: 1.1, n: e.stuff as usize as f32, ..Default::default() });
        self.say(format!("{} has burnt away from the edge.", capital(e.stuff.row().name)));
    }
}
pub(crate) fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

/// The colour of a stuff by itself, for an edge of it and what comes off that.
pub fn edge_rgb(s: Stuff) -> [u8; 3] { s.rgb().unwrap_or([150, 156, 166]) }

/// Repaints the blade of a hand with what is bound to it. `edge`: the places along it, in an order that is the same every
/// time; `flat`: all the rest of its iron.
pub(crate) fn dress(b: &mut Body, gear: &crate::gear::Gear, w: Weapon, edge: &[usize], flat: &[usize], along: &[u8]) {
    let (g, bare) = (&gear.bound, gear.blaze.bare(w));
    let tint = |rgb: [u8; 3], i: usize| { let k = 0.78 + 0.44 * ((i as u32).wrapping_mul(0x9e37_79b1) >> 24) as f32 / 255.; rgb.map(|c| (c as f32 * k).smaller(255.) as u8) };
    if let Some(e) = g.edges[w as usize] {
        let n = (edge.len() * e.left as usize).div_ceil(EDGE_TAKES as usize);
        for &i in &edge[..n] { (b.skin[i].rgb, b.skin[i].stuff) = (tint(edge_rgb(e.stuff), i), e.stuff); }
    }
    if let Some(c) = g.coats[w as usize] {
        // Wet runs down the flat of it, thicker in some places than in others.
        // And where it has burnt off there is none.
        for &i in flat.iter().chain(edge).filter(|i| bare == 0 || along[**i] == crate::blaze::NONE || bare >> along[**i] & 1 == 0) { if (i as u32).wrapping_mul(0x85eb_ca6b) >> 30 != 0 { let (was, wet) = (b.skin[i].rgb, tint(edge_rgb(c.stuff), i)); b.skin[i].rgb = std::array::from_fn(|k| ((was[k] as u16 + wet[k] as u16 * 3) / 4) as u8); } }
    }
}
