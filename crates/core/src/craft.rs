//! What the player makes of loose matter. Grains of a stuff that would do for an edge are drawn in as ether is, and kept: a
//! few handfuls, worth nothing, for nothing but this. At a forge, an anvil or lit coals they are bound to the edge of the
//! blade in hand, and from then on it does what that stuff does, until it is worn off it. What runs is not kept: a blade is
//! dipped in it where it lies. What each stuff makes of an edge is in the bank (`Stuff::hone`); nothing here knows one by name.

use crate::poison::sickens;
use crate::data::Weapon;
use crate::ether::{Body, Grain};
use crate::map::MobKind;
use crate::powers::Power;
use crate::state::*;
use crate::tuning::craft::*;
use gem_matter::bank::Hone;
use gem_matter::{Meet, Stuff, Zone, meet, plan};

/// Handfuls of loose stuff, by `Stuff`, in grains.
#[derive(Clone, Debug, PartialEq)]
pub struct Store([u16; Stuff::ALL.len()]);
impl Default for Store { fn default() -> Store { Store([0; Stuff::ALL.len()]) } }
impl Store {
    pub fn of(&self, s: Stuff) -> u16 { self.0[s as usize] }
    /// What there is, in the bank's order.
    pub fn all(&self) -> impl Iterator<Item = (Stuff, u16)> + '_ { Stuff::ALL.into_iter().map(|s| (s, self.of(s))).filter(|k| k.1 > 0) }
    /// How much more of it there is room for: none of what would make no edge.
    pub fn room(&self, s: Stuff) -> u16 { if s.hone().is_some() { STORE_HOLDS.saturating_sub(self.of(s)) } else { 0 } }
    pub(crate) fn add(&mut self, s: Stuff, n: u16) { self.0[s as usize] += n.min(self.room(s)); }
    /// All of `n` or nothing.
    pub(crate) fn spend(&mut self, s: Stuff, n: u16) -> bool { let had = self.of(s); if had >= n { self.0[s as usize] = had - n; } had >= n }
    pub(crate) fn count() -> [u32; Stuff::ALL.len()] { [0; Stuff::ALL.len()] }
    pub(crate) fn clear(&mut self) { *self = Store::default(); }
}

/// What is bound to a blade, and how many grains of it are left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge { pub stuff: Stuff, pub left: u16 }
/// What a blade was dipped in, and how many blows it is good for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coat { pub stuff: Stuff, pub left: u8 }
/// Both, for each weapon in the order of `Weapon`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bound { pub edges: [Option<Edge>; Weapon::ALL.len()], pub coats: [Option<Coat>; Weapon::ALL.len()] }

/// How much of it a blade takes up, in full cells.
fn takes(s: Stuff) -> f32 { if sickens(s) { crate::tuning::poison::COAT } else { DIP_TAKES } }
/// Whether a blade comes out of it wet with something worth having there.
pub fn coats(s: Stuff) -> bool { s.row().flow.is_some() && (flares(s) || eats(s) || sickens(s)) }
fn flares(s: Stuff) -> bool { meet(s, Stuff::Ember) == Some((Meet::Light, true)) }
fn eats(s: Stuff) -> bool { meet(s, Stuff::Iron) == Some((Meet::Eat, true)) }

fn named(s: &str) -> Option<Stuff> { Stuff::ALL.into_iter().find(|k| format!("{k:?}") == s) }
fn list(all: impl Iterator<Item = String>) -> String { let v: Vec<String> = all.collect(); if v.is_empty() { "none".into() } else { v.join(",") } }

impl Bound {
    /// Seconds from one swing of it to the next.
    pub fn takes(&self, w: Weapon) -> f32 { w.info().windup + w.info().recovery * self.hone(w).map_or(1., |h| h.heft) }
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
        for (w, stuff, left) in read(edges) { if stuff.hone().is_some() { b.edges[w] = Some(Edge { stuff, left: left.min(EDGE_TAKES) }); } }
        for (w, stuff, left) in read(on) { if coats(stuff) { b.coats[w] = Some(Coat { stuff, left: left.min(COAT_LASTS as u16) as u8 }); } }
        b
    }
}

/// What the player keeps for working matter with, and which power comes to hand.
#[derive(Clone, Debug, Default)]
pub struct Craft { pub store: Store, pub power: Power, /// How long the button has been down, and whether that has already done something.
    pub(crate) held: f32, pub(crate) turned: bool }
impl Craft {
    pub(crate) fn to_text(&self) -> String { format!("store={} power={}", list(self.store.all().map(|(s, n)| format!("{s:?}:{n}"))), self.power as usize) }
    pub(crate) fn from_text(store: Option<&str>, power: Option<&str>) -> Craft {
        let mut c = Craft { power: power.and_then(|p| Power::ALL.get(p.parse::<usize>().ok()?).copied()).unwrap_or_default(), ..Default::default() };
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
    pub(crate) fn shed_shards(&mut self, x: f32, y: f32) { let to = self.within(x, y); let a = (y - self.player.y).atan2(x - self.player.x); self.edge_dust(Stuff::Gem, VEIN_SHEDS, to.0, to.1, a); }

    // ------------------------------------------------------------ binding
    /// What would go on the blade in hand next: the first stuff after the one it has of which there is enough. What is left of
    /// an old edge comes off it again, so that counts.
    pub fn bindable(&self) -> Option<Stuff> {
        let p = &self.player;
        if p.weapon.info().balls > 0 { return None; }
        let on = p.gear.bound.edges[p.weapon as usize];
        let from = on.map_or(0, |e| e.stuff as usize + 1);
        let had = |s: Stuff| on.filter(|e| e.stuff == s).map_or(0, |e| e.left);
        (0..Stuff::ALL.len()).map(|k| Stuff::ALL[(from + k) % Stuff::ALL.len()]).find(|&s| s.hone().is_some() && had(s) < EDGE_TAKES && p.craft.store.of(s) + had(s) >= EDGE_TAKES)
    }
    /// What Use says of it. Coals take only a bare blade, or nobody could put them out any more.
    pub(crate) fn offers_edge(&self, coals: bool) -> Option<String> {
        let p = &self.player;
        if coals && p.gear.bound.edges[p.weapon as usize].is_some() { return None; }
        let s = self.bindable()?;
        Some(format!("Bind {} to the edge ({})", s.row().name, s.hone()?.says))
    }
    pub(crate) fn bind_edge(&mut self) {
        let Some(s) = self.bindable() else { return };
        let (x, y, w) = (self.player.x, self.player.y, self.player.weapon as usize);
        if let Some(e) = self.player.gear.bound.edges[w].take() { let over = e.left.saturating_sub(self.player.craft.store.room(e.stuff)); self.player.craft.store.add(e.stuff, e.left); self.edge_dust(e.stuff, over, x, y, self.player.face); }
        if !self.player.craft.store.spend(s, EDGE_TAKES) { return; }
        self.player.gear.bound.edges[w] = Some(Edge { stuff: s, left: EDGE_TAKES });
        self.events.push(Event { kind: Ev::Bound, x, y, h: 1., n: s as usize as f32, ..Default::default() });
        self.noise(x, y, crate::tuning::noise::HIT, true);
    }
    /// What comes off an edge lies on the floor as what it was.
    fn edge_dust(&mut self, s: Stuff, n: u16, x: f32, y: f32, a: f32) {
        let rgb = edge_rgb(s);
        for k in 0..n {
            let (u, v) = { let r = self.rng(); (r.between(-1., 1.), r.unit()) };
            self.free(Grain::dust(x, y, 1.1, (u - a.cos() * (0.4 + v), (k % 5) as f32 * 0.5 - 1. - a.sin() * (0.4 + v), 1. + 1.6 * v), s, rgb));
        }
    }

    // ------------------------------------------------------------ using it
    /// How well the blade in hand bites, against iron as good as new.
    pub(crate) fn bites(&self) -> f32 { let p = &self.player; p.gear.bound.hone(p.weapon).map_or_else(|| p.gear.keen(p.weapon), |h| h.bite) }
    /// Whether the blow that is landing is a hammer's, whatever swung it.
    pub(crate) fn hammers(&self) -> bool { self.sim.edge.is_some() && self.player.gear.bound.hone(self.player.weapon).is_some_and(|h| h.blunt) }
    /// The weight of what is in hand: 1 for iron. How long it takes to come back, and how far it throws.
    pub(crate) fn heft(&self) -> f32 { self.player.gear.bound.hone(self.player.weapon).map_or(1., |h| h.heft) }
    /// How much more a cut does to whatever bleeds.
    pub(crate) fn cuts(&self) -> i32 { self.player.gear.bound.hone(self.player.weapon).map_or(0, |h| h.cuts) }

    /// A blow is over. `met`: how much of what it met was as hard as iron; `far`: where. True if something bound to the
    /// blade took the wear, and the iron did not.
    pub(crate) fn edge_wears(&mut self, met: f32, far: f32) -> bool {
        let (x, y, a, w) = (self.player.x, self.player.y, self.player.face, self.player.weapon as usize);
        // Iron on something hard is a spark, and a spark is enough for oil. Over 1 it is being eaten, not struck.
        if (SPARKS..=1.).contains(&met) && self.player.gear.bound.coats[w].is_some_and(|c| flares(c.stuff)) && self.player.blade_heat(self.time) <= 0. { self.light_blade(); }
        let Some(mut e) = self.player.gear.bound.edges[w] else { return false };
        let Some(h) = e.stuff.hone() else { return false };
        let all = h.shatters && met >= SHATTERS;
        let lost = if all { e.left } else { ((EDGE_TAKES as f32 * EDGE_WEAR * h.chips * met.max(SOFT)).ceil() as u16).min(e.left) };
        let (x, y) = self.home(x + a.cos() * far, y + a.sin() * far, 1.1, (x, y));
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
        let w = self.player.weapon as usize;
        let Some(mut c) = self.player.gear.bound.coats[w] else { return };
        if sickens(c.stuff) && !lit {
            c.left -= 1;
            self.player.gear.bound.coats[w] = (c.left > 0).then_some(c);
            return self.poison_mob(m, takes(c.stuff) / COAT_LASTS as f32);
        }
        if flares(c.stuff) {
            // Once, and all of it.
            if !lit { return; }
            for h in [0.4, 0.9, 1.3] { self.kindle(m, h); }
            self.ignite_by(m.x, m.y, OIL_FLARES, crate::blame::Spark::You);
            self.player.gear.bound.coats[w] = None;
            return;
        }
        let eaten = self.eat_iron(m, c.stuff);
        c.left -= 1;
        self.player.gear.bound.coats[w] = (c.left > 0).then_some(c);
        // It does not ask whose iron it is.
        if self.player.gear.bound.edges[w].is_none_or(|e| e.stuff == Stuff::Iron) { let d = &mut self.player.gear.dull[w]; *d = (*d + BILE_DULLS).min(1.); }
        if eaten > 0 { self.steam(m.x, m.y); }
    }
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
            let a = i as f32 * 2.4;
            let (x, y) = self.home(m.x + a.cos() * 0.25, m.y + a.sin() * 0.25, 0.5, to);
            self.free(s.loose(x, y, 0.5 + (i % 9) as f32 * 0.1, (a.cos() * 0.7, a.sin() * 0.7, 0.8), m.kind == MobKind::Warden));
        }
        off.len()
    }
    /// Water takes off a blade whatever mixes with it, and has it from then on; and what undoes it is spent on it.
    pub(crate) fn rinse(&mut self, x: f32, y: f32) {
        let w = self.player.weapon as usize;
        let Some(c) = self.player.gear.bound.coats[w] else { return };
        let much = takes(c.stuff) * c.left as f32 / COAT_LASTS as f32;
        if self.doused_at(x, y) && meet(c.stuff, Stuff::Water) == Some((Meet::Foul, true)) { self.pour(c.stuff, x, y, much); }
        else if self.pools.drain(x as i32, y as i32, much, |s| meet(s, c.stuff) == Some((Meet::Cure, true))) > 0. { self.came(Stuff::Balm, c.stuff, x, y); }
        else { return; }
        self.player.gear.bound.coats[w] = None;
        self.events.push(Event { kind: Ev::EdgeGoes, x, y, h: 0.1, n: c.stuff as usize as f32, ..Default::default() });
    }
    /// The blade has gone through what lies on the floor there.
    pub(crate) fn dip(&mut self, x: f32, y: f32) {
        let w = self.player.weapon as usize;
        let Some((s, _)) = self.pools.at(x, y).filter(|p| coats(p.0)) else { return };
        if self.player.gear.bound.coats[w].is_some_and(|c| c.stuff == s && c.left == COAT_LASTS) { return; }
        let got = self.pools.drain(x as i32, y as i32, takes(s), |o| o == s);
        if got < takes(s) * 0.5 { return; }
        // What is in somebody afterwards is no more than was on the floor.
        let left = if sickens(s) { (got / takes(s) * COAT_LASTS as f32 + 0.01) as u8 } else { COAT_LASTS };
        self.player.gear.bound.coats[w] = Some(Coat { stuff: s, left });
        self.events.push(Event { kind: Ev::Bound, x, y, h: 0.1, n: s as usize as f32, ..Default::default() });
        self.say(if sickens(s) { format!("The blade comes up wet with {}. Whoever has blood will sicken of it; and one spark, and it burns.", s.row().name) } else if flares(s) { format!("The blade comes up wet with {}. One spark, and it burns once.", s.row().name) } else { format!("The blade comes up wet with {}. It eats iron: theirs first, and then yours.", s.row().name) });
    }
    /// How much longer than iron the edge in hand stays alight.
    pub(crate) fn burns_on(&self) -> f32 { self.player.gear.bound.edges[self.player.weapon as usize].map_or(1., |e| 1. + EDGE_BURNS * e.stuff.row().tinder) }
    /// An edge that can burn does, for as long as there is fire on it.
    pub(crate) fn craft_step(&mut self) {
        let w = self.player.weapon as usize;
        if self.player.blade_lit_until <= self.time || !self.sim.beat.is_multiple_of(EDGE_BURNS_EVERY) { return; }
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
fn capital(s: &str) -> String { let mut c = s.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }

/// The colour of a stuff by itself, for an edge of it and what comes off that.
pub fn edge_rgb(s: Stuff) -> [u8; 3] { s.hone().map(|h| h.rgb).or(s.row().flow.map(|f| f.rgb)).unwrap_or([150, 156, 166]) }

/// Repaints the blade of a hand with what is bound to it. `edge`: the places along it, in an order that is the same every
/// time; `flat`: all the rest of its iron.
pub(crate) fn dress(b: &mut Body, g: &Bound, w: Weapon, edge: &[usize], flat: &[usize]) {
    let tint = |rgb: [u8; 3], i: usize| { let k = 0.78 + 0.44 * ((i as u32).wrapping_mul(0x9e37_79b1) >> 24) as f32 / 255.; rgb.map(|c| (c as f32 * k).min(255.) as u8) };
    if let Some(e) = g.edges[w as usize] {
        let n = (edge.len() * e.left as usize).div_ceil(EDGE_TAKES as usize);
        for &i in &edge[..n] { (b.skin[i].rgb, b.skin[i].stuff) = (tint(edge_rgb(e.stuff), i), e.stuff); }
    }
    if let Some(c) = g.coats[w as usize] {
        // Wet runs down the flat of it, thicker in some places than in others.
        for &i in flat.iter().chain(edge) { if (i as u32).wrapping_mul(0x85eb_ca6b) >> 30 != 0 { let (was, wet) = (b.skin[i].rgb, tint(edge_rgb(c.stuff), i)); b.skin[i].rgb = std::array::from_fn(|k| ((was[k] as u16 + wet[k] as u16 * 3) / 4) as u8); } }
    }
}
