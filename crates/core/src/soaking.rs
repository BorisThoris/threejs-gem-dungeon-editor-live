//! How damp bodies are, and what comes of it while nobody touches them. It is kept by patches: some eight to forty grains of one
//! stuff that lie together have one `Damp`, and a grain has that of its patch. What a stuff makes of it is in `gem_matter::damp`.
//! Nothing is kept for a body that nothing has wetted, dried or frozen; and what is as it will stay is not looked at.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Body, Grain, whim};
use crate::map::ThingKind;
use crate::pack::{In, Out, Pack, Shape};
use crate::state::*;
use crate::tuning::soaking::*;
use crate::tuning::{DT, heat::EVERY};
use gem_matter::bank::ALIGHT;
use gem_matter::damp::Damp;
use gem_matter::{Act, Figure, NONE, Part, Stuff, plan, pose};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// How a figure is parted: which patch each place is in, what each is of, which places it has, and which patches touch.
#[derive(Debug)]
pub struct Patches { who: Figure, of: Vec<u16>, pub stuff: Vec<Stuff>, places: Vec<Vec<u16>>, touch: Vec<(u16, u16)> }
pub fn patches(f: Figure) -> &'static Patches {
    static ALL: [OnceLock<Patches>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    let make = || {
        let p = plan(f);
        let mut seen: BTreeMap<(u16, u8, [i16; 3]), u16> = BTreeMap::new();
        let mut out = Patches { who: f, of: Vec::with_capacity(p.slots.len()), stuff: vec![], places: vec![], touch: vec![] };
        for (i, s) in p.slots.iter().enumerate() {
            let k = |v: f32| (v / (p.grain * WIDE)).floor() as i16;
            let n = *seen.entry((s.part, s.stuff as u8, [k(s.at.0), k(s.at.1), k(s.at.2)])).or_insert_with(|| { out.stuff.push(s.stuff); out.places.push(vec![]); out.stuff.len() as u16 - 1 });
            out.of.push(n);
            out.places[n as usize].push(i as u16);
        }
        for (i, near) in p.near.iter().enumerate() { for j in near.iter().filter(|j| **j != NONE) { let (a, b) = (out.of[i], out.of[*j as usize]); if a < b { out.touch.push((a, b)); } } }
        out.touch.sort_unstable();
        out.touch.dedup();
        out
    };
    match gem_matter::sheet::of(f) { Some(s) => s.keep(9, make), None => ALL[f as usize].get_or_init(make) }
}

/// How damp a body is, if it is not at rest.
#[derive(Clone, Default, Debug)]
pub struct Damps { all: Vec<Damp>, of: Option<&'static Patches>, /// Something in it is going on.
    awake: bool }
/// Whose the patches are is written, and which places they have is not.
impl Pack for Damps {
    fn put(&self, o: &mut Out) { let Damps { all, of, awake } = self; (of.map(|p| p.who), *awake).put(o); all.put(o); }
    fn get(i: &mut In) -> Option<Damps> {
        let ((who, awake), all) = (<(Option<Figure>, bool)>::get(i)?, Vec::<Damp>::get(i)?);
        let of = who.map(patches);
        (all.len() == of.map_or(0, |p| p.stuff.len()) && (of.is_some() || !awake)).then_some(Damps { all, of, awake })
    }
    fn shape(s: &mut Shape) { s.named("soaking::Damps who awake all", |s| { <(Option<Figure>, bool)>::shape(s); Vec::<Damp>::shape(s); }); }
}
impl Damps { /// Nothing at all is kept, or it is of a figure with so many places.
    pub(crate) fn fits(&self, places: usize) -> bool { self.of.is_none_or(|p| p.of.len() == places) } }

impl Body {
    /// How damp a grain is.
    pub fn damp(&self, i: usize) -> Damp {
        let s = self.skin[i].stuff;
        // What has climbed into a place since is of another stuff, and dry.
        match self.damps.of { Some(p) if p.stuff[p.of[i] as usize] == s => self.damps.all[p.of[i] as usize], _ => Damp::rest(s) }
    }
    /// Whether anything at all is kept for it, and whether that is still changing.
    pub fn damped(&self) -> bool { self.damps.of.is_some() }
    /// Of each patch, for whoever counts all there is.
    pub(crate) fn damps(&self) -> &[Damp] { &self.damps.all }
    pub fn dampens(&self) -> bool { self.damps.awake }
    /// How much more of a grain a blow breaks than if nothing had been done to it.
    pub(crate) fn brittle(&self, i: usize) -> f32 { if self.damped() { self.damp(i).brittle(self.skin[i].stuff) } else { 1. } }
    /// The most that is of any of it: no blow gets further than that.
    pub(crate) fn brittlest(&self) -> f32 { self.damps.of.map_or(1., |p| self.damps.all.iter().zip(&p.stuff).map(|(d, s)| d.brittle(*s)).fold(1., Alike::larger)) }
    /// What a grain weighs, where one of stone at rest weighs 1.
    pub fn weighs(&self, i: usize) -> f32 { let s = self.skin[i].stuff; s.weighs() + if self.damped() { self.damp(i).adds(s) } else { 0. } }
    /// How far over rest, dried out and frozen it is on the whole, 0 to 1 each.
    pub fn dampness(&self) -> [f32; 3] {
        let Some(p) = self.damps.of else { return [0.; 3] };
        let (mut a, mut n) = ([0.; 3], 0.);
        for ((d, s), at) in self.damps.all.iter().zip(&p.stuff).zip(&p.places) {
            let k = at.len() as f32;
            for (a, v) in a.iter_mut().zip([d.over(*s), d.parched(*s), d.cold]) { *a += v * k; }
            n += k;
        }
        a.map(|v| v / n)
    }
    /// The same of some of its places.
    pub(crate) fn dampness_of(&self, of: &[usize]) -> [f32; 3] {
        if !self.damped() { return [0.; 3]; }
        let mut a = [0.; 3];
        for i in of { let (d, s) = (self.damp(*i), self.skin[*i].stuff); for (a, v) in a.iter_mut().zip([d.over(s), d.parched(s), d.cold]) { *a += v / of.len() as f32; } }
        a
    }
    /// It is a piece of that one, and as damp.
    pub(crate) fn stays_damp(&mut self, of: &Body) { if of.damped() && !self.damped() { self.damps = of.damps.clone(); } }
    /// Changes how damp its patches are: `by` is given where the middle of each is on its part, its stuff, and what it was. It is
    /// kept from then on, until all of it is at rest again. Which places froze just now.
    pub(crate) fn dampen(&mut self, f: Figure, by: impl Fn(usize, Stuff, Damp) -> Damp) -> Vec<usize> {
        let p = patches(f);
        // A creature on a sheet can be drawn anew, and then its patches are others.
        if self.damps.of.is_none_or(|o| !std::ptr::eq(o, p)) { self.damps = Damps { all: p.stuff.iter().map(|s| Damp::rest(*s)).collect(), of: Some(p), awake: false }; }
        let mut froze = vec![];
        for (n, s) in p.stuff.iter().enumerate() {
            let was = self.damps.all[n];
            let is = by(p.places[n][0] as usize, *s, was);
            if was == is { continue; }
            if is.frozen() && !was.frozen() { froze.extend(p.places[n].iter().map(|i| *i as usize)); }
            self.damps.all[n] = is;
            if was.seen(*s) != is.seen(*s) { for i in &p.places[n] { self.touch(*i as usize); } }
        }
        self.damps.awake = self.damps.all.iter().zip(&p.stuff).any(|(d, s)| !d.sleeps(*s));
        if self.damps.all.iter().zip(&p.stuff).all(|(d, s)| *d == Damp::rest(*s)) { self.damps = Damps::default(); }
        froze
    }
    /// `secs` in the air: it goes from patch to patch, dries where it burns or stands free, and thaws.
    pub(crate) fn damp_step(&mut self, f: Figure, secs: f32) {
        if !self.damps.awake { return; }
        let p = patches(f);
        let mut next = self.damps.all.clone();
        for &(a, b) in &p.touch {
            let (a, b) = (a as usize, b as usize);
            let (was, s, o) = ((self.damps.all[a], self.damps.all[b]), p.stuff[a], p.stuff[b]);
            next[a].draws(s, was.1, o, secs);
            next[b].draws(o, was.0, s, secs);
        }
        for (n, d) in next.iter_mut().enumerate() {
            let burns = if self.hot > 0 { p.places[n].iter().filter(|i| { let s = &self.skin[**i as usize]; s.held && s.heat > ALIGHT }).count() as f32 / p.places[n].len() as f32 } else { 0. };
            if burns > 0. { d.heated(p.stuff[n], burns, secs); }
            // What grew on something and is on nothing any more: nothing feeds a body here yet.
            d.airs(p.stuff[n], true, secs);
        }
        self.dampen_to(f, &next);
    }
    fn dampen_to(&mut self, f: Figure, next: &[Damp]) { let p = patches(f); self.dampen(f, |i, _, _| next[p.of[i] as usize]); }
}

/// What the lab can do to a body: the first letters say it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deed { Soak(Stuff), Dry, Freeze }

/// How far over rest, dried out and frozen something is, 0 to 1 each, in what an event has left of its number beside a stuff.
pub(crate) fn damp_word(d: [f32; 3]) -> f32 { d.iter().rev().fold(0., |n, v| n * 8. + (v.clamp(0., 1.) * 7.).round()) / 512. }
pub fn damp_of(n: f32) -> [f32; 3] { let k = (n.fract() * 512.) as u32; [k & 7, k >> 3 & 7, k >> 6].map(|v| v as f32 / 7.) }

impl World {
    /// Every body that is damp and will not stay so, once in a fifth of a second.
    pub(crate) fn soaking_step(&mut self) {
        let (beat, secs) = (self.sim.beat, EVERY as f32 * DT);
        if beat.is_multiple_of(EVERY) { self.perches_dim(); }
        let due = |id: u32| beat.wrapping_add(id.wrapping_mul(5)).is_multiple_of(EVERY);
        for m in self.mobs.iter_mut().filter(|m| m.body.damps.awake && due(m.id)) { let f = m.figure(); m.body.damp_step(f, secs); }
        for q in self.props.iter_mut().filter(|q| q.body.damps.awake && due(q.thing as u32)) { if let Some((f, _)) = crate::props::stance(&self.floor.things[q.thing]) { q.body.damp_step(f, secs); } }
        for l in self.building.leaves.iter_mut().filter(|l| l.body.damps.awake && due(l.door as u32)) { let f = crate::doors::figure(&self.floor, &self.floor.doors[l.door]); l.body.damp_step(f, secs); }
        for l in self.lost.iter_mut().filter(|l| l.body.damps.awake && due(l.id)) { l.body.damp_step(l.figure, secs); }
    }
    /// How far over rest, dried out and frozen what stands here is.
    pub fn dampness_at(&self, x: f32, y: f32) -> [f32; 3] {
        let near = |a: f32, b: f32| (a - x).hypotenuse(b - y) < 0.6;
        self.props.iter().filter(|q| { let t = &self.floor.things[q.thing]; near(t.x, t.y) }).map(|q| &q.body)
            .chain(self.building.leaves.iter().filter(|l| { let c = self.floor.doors[l.door].center(); near(c.0, c.1) }).map(|l| &l.body))
            .chain(self.mobs.iter().filter(|m| near(m.x, m.y)).map(|m| &m.body))
            .map(Body::dampness).max_by(|a, b| a.iter().sum::<f32>().against(&b.iter().sum())).unwrap_or_default()
    }
    /// For the lab and for pictures: whatever stands within `r` of a point, as if this had been done to it for a long time. `high`:
    /// only what is lower than that, as if it stood so deep in it. Says how many bodies there were.
    pub fn lab_damp(&mut self, deed: Deed, x: f32, y: f32, r: f32, high: f32) -> usize {
        let near = |a: f32, b: f32| (a - x).hypotenuse(b - y) < r;
        let (mut n, mut froze) = (0, vec![]);
        let mut on = |b: &mut Body, f: Figure, at: (f32, f32)| {
            n += 1;
            let (p, mut parts) = (plan(f), vec![]);
            pose(f, Act::Idle, 0., &mut parts);
            let cold = b.dampen(f, |i, s, mut d| {
                let q = &p.slots[i];
                if parts[q.part as usize].put(q.at).2 > high { return d; }
                match deed {
                    Deed::Soak(what) => for _ in 0..LONG { d.drinks(s, Damp::of(what), 0.2); },
                    Deed::Dry => d = Damp { wet: 0., ..Damp::rest(s) },
                    Deed::Freeze => { d.chilled(9.); }
                }
                d
            });
            shed(f, b, &parts, at, &cold, &mut froze);
        };
        for m in self.mobs.iter_mut().filter(|m| near(m.x, m.y) && m.mode != Mode::Dead) {
            let f = m.figure();
            if m.body.skin.is_empty() { m.body = Body::of(f, true, m.body.rev); }
            on(&mut m.body, f, (m.x, m.y));
        }
        // A pillar bears a roof and its body is `support`'s, as in `lab_stain`.
        let things: Vec<usize> = self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && t.kind != ThingKind::Pillar && crate::props::stance(t).is_some() && near(t.x, t.y)).map(|t| t.0).collect();
        for i in things {
            let mut q = self.unprop(i);
            let t = &self.floor.things[i];
            on(&mut q.body, crate::props::stance(t).expect("furniture").0, (t.x, t.y));
            self.props.push(q);
        }
        for d in 0..self.floor.doors.len() {
            let c = self.floor.doors[d].center();
            if !near(c.0, c.1) { continue; }
            let mut l = self.leaf(d);
            on(&mut l.body, crate::doors::figure(&self.floor, &self.floor.doors[d]), c);
            self.building.leaves.push(l);
        }
        for l in self.lost.iter_mut().filter(|l| near(l.at.0, l.at.1)) { on(&mut l.body, l.figure, (l.at.0, l.at.1)); }
        for g in froze { self.free(g); }
        n
    }
}
/// What was full when it froze splits, and some of it comes off: into `out`, for whoever has the world. `at`: where it stands.
fn shed(f: Figure, b: &mut Body, parts: &[Part], at: (f32, f32), froze: &[usize], out: &mut Vec<Grain>) {
    let p = plan(f);
    for &i in froze {
        let s = &b.skin[i];
        if !s.held || s.glow > 0 || p.slots[i].core || whim(i ^ 0x5a) >= BURSTS * b.damp(i).bursts(s.stuff) { continue; }
        let q = parts[p.slots[i].part as usize].put(p.slots[i].at);
        out.push(b.drop(&p.slots[i], i).loose(at.0 + q.0, at.1 + q.1, q.2, (0.8 * whim(i) - 0.4, 0.8 * whim(i + 9) - 0.4, 0.3), false));
    }
}

/// As in a line of text: how wet, how cold, how much of it is something else, in steps of a hundredth; then what of. Nothing at rest.
pub(crate) fn damp_text(b: &Body, i: usize) -> String {
    let d = b.damp(i);
    if d == Damp::rest(b.skin[i].stuff) { return String::new(); }
    let q = |v: f32| (v * 100.).round() as u8;
    format!("^{},{},{},{:?},{:?}", q(d.wet), q(d.cold), q(d.share), d.of, d.with)
}
pub(crate) fn damp_from(t: &str) -> Option<Damp> {
    let v: Vec<&str> = t.split(',').collect();
    let [wet, cold, share, of, with] = v[..] else { return None };
    let n = |t: &str| t.parse::<u8>().ok().filter(|n| *n <= 100).map(|n| n as f32 / 100.);
    let s = |t: &str| Stuff::ALL.into_iter().find(|s| format!("{s:?}") == t);
    Some(Damp { wet: n(wet)?, cold: n(cold)?, share: n(share)?, of: s(of)?, with: s(with)? })
}
/// What the figure of `f` has at a place, for whoever reads such a line.
pub(crate) fn patch_of(f: Figure, i: usize) -> usize { patches(f).of[i] as usize }

#[cfg(test)]
mod tests {
    use super::*;
    /// A patch is a handful, so that it is two bytes a grain at the most; and nothing lies in none.
    #[test]
    fn a_patch_is_a_handful_of_grains_of_one_stuff() {
        for f in Figure::ALL {
            let (p, q) = (patches(*f), plan(*f));
            assert_eq!(p.places.iter().map(Vec::len).sum::<usize>(), q.slots.len());
            assert!(p.places.iter().zip(&p.stuff).all(|(at, s)| at.iter().all(|i| q.slots[*i as usize].stuff == *s)));
            assert!(p.stuff.len() < u16::MAX as usize);
        }
        let each = |f| plan(f).slots.len() as f32 / patches(f).stuff.len() as f32;
        for f in [Figure::Barrel, Figure::Warden, Figure::DoorTimber, Figure::Statue] { assert!(size_of::<Damp>() as f32 / each(f) < 2.1 && each(f) < 40., "{f:?} {}", each(f)); }
    }
}
