//! What is this made of? Follows a line of sight to the first grain, puddle or flame on it and says everything the rules
//! know about it. For tools: nothing in the game asks.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::props::stand;
use crate::state::*;
pub use gem_matter::bank::AIR;
use gem_matter::bank::degrees;
use gem_matter::{Can, Figure, Part, Stuff, V, Zone, plan};
use std::sync::OnceLock;

/// The colours of a lens that says how much, from nothing to all.
pub const RAMP: [[u8; 3]; 5] = [[36, 70, 190], [30, 170, 190], [70, 210, 80], [255, 210, 40], [255, 40, 30]];
/// What the picture is coloured by while the inspector is up.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lens { /// As it looks.
    #[default] Off, /// By what it is made of.
    Stuff, /// By which part of the body it belongs to.
    Zone, /// By how hot it is.
    Heat, /// By how many of its neighbours are left: the red ones are about to come off.
    Bonds, /// Armour, and what is under it.
    Worn, /// By how far it is from the heart, grain by grain: what is red hangs by the longest way, and what has none is about to fall.
    Hangs, /// What a charge runs through.
    Carries, /// What runs, what is frozen and what is dry.
    Wet, /// Whose it is: the body's own, what it has taken in since, the Warden's, on its way to somebody, or nobody's.
    Owner, /// By how much of what it bears is asked of it: what is red is about to go. What nobody works that out for is hatched. See `borne`.
    Load }
impl Lens {
    pub const ALL: [Lens; 11] = [Lens::Off, Lens::Stuff, Lens::Zone, Lens::Heat, Lens::Bonds, Lens::Worn, Lens::Hangs, Lens::Carries, Lens::Wet, Lens::Owner,
        Lens::Load];
    pub fn next(self) -> Lens { Lens::ALL[(self as usize + 1) % Lens::ALL.len()] }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What { /// By id.
    Mob(u32), /// Its place in `floor.things`.
    Prop(usize), Lost(u32), Grain, Pool }

#[derive(Clone, Debug)]
pub struct Look {
    pub what: What, pub far: f32, pub at: V, pub stuff: Stuff, /// Only a body has places.
    pub zone: Option<Zone>, pub worn: bool, /// 0..1.
    pub heat: f32, /// The same by the thermometer.
    pub degrees: f32, /// Quenched, and not over it.
    pub brittle: bool, pub figure: Option<Figure>, /// Grains left, and grains there were.
    pub left: (u32, u32), /// How many of the grains it touches are still there, of how many.
    pub held_by: (u32, u32), pub able: Vec<(Can, f32)>, /// Of what it wears.
    pub armour: f32, /// How deep a pool is, or how much is still in a barrel.
    pub deep: f32,
}

/// How near a line has to pass the middle of a grain to go through it.
const GRAIN_R: f32 = 0.036;
/// Of every part of a blueprint the middle of all that is in it, and how far that goes from there each way: less than nothing where
/// there is nothing.
fn boxes(f: Figure) -> &'static [(V, V)] {
    static BOXES: [OnceLock<Vec<(V, V)>>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    BOXES[f as usize].get_or_init(|| {
        let p = plan(f);
        let mut all = vec![(V(f32::MAX, f32::MAX, f32::MAX), V(f32::MIN, f32::MIN, f32::MIN)); p.parts];
        for s in &p.slots { let (a, b) = &mut all[s.part as usize]; (*a, *b) = (V(a.0.smaller(s.at.0), a.1.smaller(s.at.1), a.2.smaller(s.at.2)), V(b.0.larger(s.at.0), b.1.larger(s.at.1), b.2.larger(s.at.2))); }
        all.into_iter().map(|(a, b)| if a.0 > b.0 { (V::default(), V(-1., -1., -1.)) } else { ((a + b) * 0.5, (b - a) * 0.5) }).collect()
    })
}
/// Whether a line may go through a grain of a part before `most`. It says yes too often, and never no where one is hit.
fn may_hit(part: &Part, (mid, half): (V, V), eye: V, dir: V, most: f32) -> bool {
    if half.0 < 0. { return false; }
    let r = part.turn.0.len() * half.0 + part.turn.1.len() * half.1 + part.turn.2.len() * half.2 + GRAIN_R + 0.02;
    let d = part.put(mid) - eye;
    let k = d.dot(dir);
    k > -r && k < most + r && d.dot(d) - k * k < r * r + 0.01
}

impl World {
    /// The first thing on a line from `eye` along `dir` (of length one), no further than `most`.
    pub fn look(&self, eye: V, dir: V, most: f32) -> Option<Look> { self.looks(eye, dir, most, true) }
    /// The same. `skips`: a part the line cannot hit is not asked grain by grain, which changes nothing but the time it takes.
    fn looks(&self, eye: V, dir: V, most: f32, skips: bool) -> Option<Look> {
        let wall = crate::nav::ray(&self.floor, eye.0, eye.1, dir.1.arctangent2(dir.0), most) / dir.0.hypotenuse(dir.1).larger(0.05);
        let mut most = most.smaller(wall);
        let mut best: Option<Look> = None;
        let blank = |what, far: f32, stuff| Look { what, far, at: eye + dir * far, stuff, zone: None, worn: false, heat: 0., degrees: AIR, brittle: false, figure: None, left: (0, 0), held_by: (0, 0), able: vec![], armour: 0., deep: 0. };
        // How far along the line a grain is, if the line goes through it.
        let hit = |p: V, r: f32| { let d = p - eye; let k = d.dot(dir); (k > 0.05 && d.dot(d) - k * k < r * r).then_some(k) };
        // How near the line goes by on the plan. Straight down it is one spot there, and whatever stands on that is in its way.
        let flat = dir.0 * dir.0 + dir.1 * dir.1;
        let near = |x: f32, y: f32, r: f32| {
            let (dx, dy) = (x - eye.0, y - eye.1);
            let k = if flat > 1e-9 { ((dx * dir.0 + dy * dir.1) / flat).larger(0.) } else { 0. };
            (dx - dir.0 * k).hypotenuse(dy - dir.1 * k) < r
        };
        let mut parts: Vec<Part> = vec![];
        let mut spare = Default::default();
        let mut on: Vec<bool> = vec![];
        let mut body = |what, f: Figure, b: &crate::ether::Body, parts: &[Part], most: &mut f32| {
            on.clear();
            on.extend(parts.iter().zip(boxes(f)).map(|(part, of)| !skips || may_hit(part, *of, eye, dir, *most)));
            if !on.contains(&true) { return; }
            let p = plan(f);
            let there = |i: usize| b.skin.is_empty() || b.skin[i].held;
            let first = p.slots.iter().enumerate().filter(|(i, s)| on[s.part as usize] && there(*i)).filter_map(|(i, s)| hit(parts[s.part as usize].put(s.at), GRAIN_R).filter(|k| k < most).map(|k| (k, i))).min_by(|a, b| a.0.against(&b.0));
            let Some((k, i)) = first else { return };
            *most = k;
            let s = &p.slots[i];
            let (all, near) = (p.slots.len() as u32, p.near[i].iter().filter(|j| (**j as usize) < p.slots.len()));
            let near: Vec<bool> = near.map(|j| there(*j as usize)).collect();
            best = Some(Look {
                zone: Some(s.zone), worn: s.worn, figure: Some(f), heat: b.skin.get(i).map_or(0., |s| s.heat as f32 / 255.), degrees: b.skin.get(i).map_or(AIR, |s| degrees(s.heat)), brittle: b.skin.get(i).is_some_and(|s| s.frail > 0), left: (if b.skin.is_empty() { all } else { b.left }, all),
                held_by: (near.iter().filter(|n| **n).count() as u32, near.len() as u32), ..blank(what, k, b.skin.get(i).map_or(s.stuff, |s| s.stuff))
            });
        };
        for m in self.mobs.iter().filter(|m| !m.gone && near(m.x, m.y, 1.6)) { m.stand_with(&self.floor, &self.props, &self.building.leaves, self.time, 1., &mut parts, &mut spare); body(What::Mob(m.id), m.figure(), &m.body, &parts, &mut most); }
        let whole = crate::ether::Body::default();
        for (i, t) in self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && near(t.x, t.y, 1.2)) {
            let Some(f) = stand(t, self.prop(i).map_or(0., |p| p.sunk), &mut parts) else { continue };
            body(What::Prop(i), f, self.prop(i).map_or(&whole, |p| &p.body), &parts, &mut most);
        }
        for l in &self.lost { body(What::Lost(l.id), l.figure, &l.body, &l.parts, &mut most); }
        for g in &self.grains { if let Some(k) = hit(V(g.x, g.y, g.h), 0.03).filter(|k| *k < most) { most = k; best = Some(Look { heat: g.heat, degrees: degrees((g.heat * 255.) as u8), left: (1, 1), ..blank(What::Grain, k, g.stuff) }); } }
        // Nothing stood in the way: the floor, and what lies on it.
        if dir.2 < -0.01 { let k = eye.2 / -dir.2; if k < most { let p = eye + dir * k; if let Some((s, deep)) = self.pools.at(p.0, p.1) { let warm = self.pools.warmth(p.0, p.1).unwrap_or(AIR); best = Some(Look { deep, degrees: warm, heat: ((warm - AIR) / (degrees(255) - AIR)).clamp(0., 1.), ..blank(What::Pool, k, s) }); } } }
        let mut l = best?;
        match l.what {
            What::Mob(id) => if let Some(m) = self.mobs.iter().find(|m| m.id == id) {
                l.able = Can::ALL.iter().filter(|c| gem_matter::anatomy(m.figure()).organs.iter().any(|o| o.can == **c)).map(|c| (*c, m.can(*c))).collect();
                l.armour = m.armour();
            },
            What::Prop(i) => l.deep = self.prop(i).map_or(if crate::props::holds(&self.floor.things[i]).is_some() { 1. } else { 0. }, |p| p.left / crate::tuning::wet::BARREL_HOLDS),
            _ => {}
        }
        Some(l)
    }
    /// The same from the player's own eye.
    pub fn look_from(&self, pitch: f32) -> Option<Look> { let ((s, c), (up, flat)) = (self.player.face.sine_cosine(), pitch.sine_cosine()); self.look(V(self.player.x, self.player.y, crate::tuning::EYE_H), V(c * flat, s * flat, up), 12.) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, map::ThingKind};

    /// Whoever looks down on a creature or a thing sees it, and not the floor under it.
    #[test]
    fn what_is_straight_below_is_seen() {
        let mut w = World::lab(5);
        w.mobs.clear();
        let id = w.lab_guard(6.5, 9.5, false);
        let i = w.floor.add_thing(ThingKind::Barrel, 8.5, 7.5, 0).id;
        for dir in [V(0., 0., -1.), V(0.01, 0., -1.).norm()] {
            // Not every line down goes through a grain.
            let sees = |x: f32, y: f32, is: &dyn Fn(What) -> bool| (0..49).any(|k| {
                let eye = V(x + (k % 7 - 3) as f32 * 0.05, y + (k / 7 - 3) as f32 * 0.05, 3.);
                w.look(eye, dir, 4.).is_some_and(|l| is(l.what))
            });
            assert!(sees(6.5, 9.5, &|a| matches!(a, What::Mob(m) if m == id)), "the guard, along {dir:?}");
            assert!(sees(8.5, 7.5, &|a| matches!(a, What::Prop(p) if p == i)), "the barrel, along {dir:?}");
        }
    }

    /// From wherever one looks, and whichever way, it is the same grain as when every one of them is asked.
    #[test]
    fn what_a_line_cannot_hit_may_be_left_out() {
        let mut w = World::lab(5);
        w.mobs.clear();
        for (k, kind) in [ThingKind::Statue, ThingKind::Table, ThingKind::Pillar, ThingKind::Barrel, ThingKind::Chest, ThingKind::Shelf].into_iter().enumerate() {
            w.floor.add_thing(kind, 6.5 + k as f32 * 1.2, 7.5, 0);
            let i = w.floor.things.len() - 1;
            if k % 2 == 0 { w.lab_break(i); }
        }
        for k in 0..6 { w.lab_guard(6.5 + k as f32 * 1.1, 9.5, k % 2 == 0); }
        let mut hits = [0; 4];
        for beat in 0..12 {
            for k in 0..400 {
                let a = k as f32 * 2.399 + beat as f32;
                let up = ((k * 7 % 200) as f32 / 100. - 1.) * 1.2;
                let eye = V(5.5 + (k * 13 % 70) as f32 / 10., 6.5 + (k * 29 % 40) as f32 / 10., 0.1 + (k * 17 % 15) as f32 / 10.);
                let dir = V(a.cosine() * up.cosine(), a.sine() * up.cosine(), up.sine());
                let (new, old) = (w.looks(eye, dir, 12., true), w.looks(eye, dir, 12., false));
                assert_eq!(format!("{new:?}"), format!("{old:?}"), "from {eye:?} along {dir:?}");
                match new.map(|l| l.what) { Some(What::Mob(_)) => hits[0] += 1, Some(What::Prop(_)) => hits[1] += 1, Some(What::Lost(_)) => hits[2] += 1, _ => hits[3] += 1 }
            }
            if beat == 3 { for m in 0..w.mobs.len() { let (x, y) = (w.mobs[m].x, w.mobs[m].y); let push = w.shove(x, y, 1.6); w.blast(&push, w.floor.ground_at(x, y)); } }
            for _ in 0..12 { w.player.lives = 9; w.step(&Input::default()); }
        }
        println!("{hits:?} hits on creatures, furniture, pieces and nothing; {} pieces", w.lost.len());
        assert!(w.lost.len() > 10 && hits.iter().all(|h| *h > 100), "{hits:?}");
    }
}
