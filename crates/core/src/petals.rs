//! What a hawthorn flowers with. Its petals are grains of the bush like any other (`gem_matter::tree::petals`): each comes out as the leaf
//! opens, in its turn, stays for a while, and lets go. Then that same grain falls from where it was and lies under it, in the litter. What
//! has been struck off before is not there to fall, and what is on a bough that was cut off falls from there.
//!
//! None of it is kept but on bodies: which are out follows from the leaf, as the leaf does from the days there have been.

use gem_matter::same::{Same, Alike};
use crate::ether::{Body, Grain};
use crate::map::ThingKind;
use crate::props::stand;
use crate::season::{lies_at, own};
use crate::state::*;
use crate::tuning::{litter::*, season::*};
use gem_matter::{Figure, Part, Stuff, V, plan, tree::petals};

/// How far a leaf has opened, as the picture has it.
pub(crate) fn step(leaf: f32) -> u8 { (leaf.clamp(0., 2.) * 127.).round() as u8 }
/// How far open the bush is when the `k`th of `n` lets go, in 127ths.
pub fn lets_go(k: usize, n: usize) -> u8 { LETS_GO.1 - ((LETS_GO.1 - LETS_GO.0) as usize * k / n.max(1)) as u8 }
fn out(now: u8, lets: u8) -> bool { now < lets && now + LASTS >= lets }
/// The share of them that has let go at that age.
fn gone(leaf: f32) -> f32 { ((leaf * 127. - LETS_GO.0 as f32) / (LETS_GO.1 - LETS_GO.0) as f32).clamp(0., 1.) }
/// Those that are not out are not on it.
pub(crate) fn only_out(f: Figure, b: &mut Body, leaf: f32) {
    let all = petals(f);
    for (k, i) in all.clone().enumerate() { if !out(step(leaf), lets_go(k, all.len())) { b.drop(&plan(f).slots[i], i); } }
}

impl World {
    /// How many petals are on something rooted here.
    pub fn petals_on(&self, thing: usize) -> usize {
        if self.floor.things[thing].gone || self.floor.things[thing].kind != ThingKind::Bush { return 0; }
        let (all, now, p) = (petals(Figure::Bush), step(self.leaves.of(thing)), self.prop(thing));
        all.clone().enumerate().filter(|(k, i)| p.map_or(out(now, lets_go(*k, all.len())), |p| p.body.skin[*i].held)).count()
    }
    /// The land has been opened. Those that let go last lie there still, each under where it was.
    pub(crate) fn petals_lay(&mut self, thing: usize) {
        let t = &self.floor.things[thing];
        if t.gone || t.kind != ThingKind::Bush { return; }
        let all = petals(Figure::Bush);
        let lies = (lies_at(self.sky.days(), BELOW * self.sky.hearth(t.x, t.y), own(thing), gone, TENDER) * all.len() as f32) as usize;
        if lies == 0 { return; }
        let now = step(self.leaves.of(thing));
        let mut parts = vec![];
        let Some(f) = stand(&self.floor.things[thing], 0., &mut parts) else { return };
        // In summer all have gone; those out now, and those to come, have not.
        let first = (0..all.len()).find(|k| now >= lets_go(*k, all.len())).unwrap_or(0);
        for i in all.skip(first).take(lies) { self.petal_falls(place(f, &parts, i), plan(f).slots[i].rgb, false); }
    }
    /// A leaf on it is so much older than it was.
    pub(crate) fn petals_step(&mut self, thing: usize, was: f32, now: f32) {
        if self.floor.things[thing].gone || self.floor.things[thing].kind != ThingKind::Bush { return; }
        let (was, now) = (step(was), step(now));
        // Outside blossom time there is no body to pose or detach.
        if was == now || was.smaller(now) >= LETS_GO.1 || was.larger(now) < LETS_GO.0 - LASTS { return; }
        let all = petals(Figure::Bush);
        if self.prop(thing).is_none() && (now < LETS_GO.0 || now < was) { return; }
        let mut parts = vec![];
        let sunk = self.prop(thing).map_or(0., |p| p.sunk);
        let Some(f) = stand(&self.floor.things[thing], sunk, &mut parts) else { return };
        let mut p = self.prop(thing).is_some().then(|| self.unprop(thing));
        for (k, i) in all.clone().enumerate() {
            let lets = lets_go(k, all.len());
            if was < lets && now >= lets {
                let rgb = match &mut p { Some(p) if p.body.skin[i].held => p.body.drop(&plan(f).slots[i], i).rgb, Some(_) => continue, None => plan(f).slots[i].rgb };
                self.petal_falls(place(f, &parts, i), rgb, true);
            } else if out(now, lets) && !out(was, lets) && let Some(p) = &mut p {
                // It comes out where there is still a leaf for it.
                let s = &plan(f).slots[i];
                if !p.body.skin[i].held && plan(f).near[i].iter().any(|j| p.body.skin.get(*j as usize).is_some_and(|s| s.held)) { p.body.put(plan(f), i, crate::powers::fresh(s, 0.)); }
            }
        }
        if let Some(p) = p { self.props.push(p); }
    }
    /// Those on boughs that have been cut off let go when the others do.
    pub(crate) fn petals_lost(&mut self) {
        if self.lost.is_empty() { return; }
        let all = petals(Figure::Bush);
        for n in 0..self.lost.len() {
            let l = &self.lost[n];
            if l.figure != Figure::Bush || !all.clone().any(|i| l.body.skin[i].held) { continue; }
            let now = step(self.leaf_by(l.figure, l.at.0, l.at.1));
            let mut parts = vec![];
            self.lost_parts(l, 0., &mut parts);
            for (k, i) in all.clone().enumerate() {
                if !self.lost[n].body.skin[i].held || out(now, lets_go(k, all.len())) { continue; }
                let rgb = self.lost[n].body.drop(&plan(Figure::Bush).slots[i], i).rgb;
                self.petal_falls(place(Figure::Bush, &parts, i), rgb, true);
            }
        }
    }
    /// One grain, from there, `at.2` over the ground. Where nobody sees it, it is down at once.
    fn petal_falls(&mut self, at: V, rgb: [u8; 3], seen: bool) {
        let w = self.wind_at(at.0, at.1);
        if seen && self.anybody(|p| (at.0 - p.x).hypotenuse(at.1 - p.y) < SEEN) { self.free(Grain::dust(at.0, at.1, at.2, (w.0 * 0.25, w.1 * 0.25, 0.), Stuff::Petal, rgb)); }
        else { self.litter_takes(at.0 + w.0 * 0.1, at.1 + w.1 * 0.1, PETALS); }
    }
}
fn place(f: Figure, parts: &[Part], i: usize) -> V { let s = &plan(f).slots[i]; parts[s.part as usize].put(s.at) }
