//! What is this made of? Follows a line of sight to the first grain, puddle or flame on it and says everything the rules
//! know about it. For tools: nothing in the game asks.

use crate::props::stand;
use crate::state::*;
pub use gem_matter::bank::AIR;
use gem_matter::bank::degrees;
use gem_matter::{Can, Figure, Part, Stuff, V, Zone, plan};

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
    Owner, /// By how much of what it bears is asked of it, by what lies on it: what is red is about to go. Of the roof, bay by bay.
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

impl World {
    /// The first thing on a line from `eye` along `dir` (of length one), no further than `most`.
    pub fn look(&self, eye: V, dir: V, most: f32) -> Option<Look> {
        let wall = crate::nav::ray(&self.floor, eye.0, eye.1, dir.1.atan2(dir.0), most) / dir.0.hypot(dir.1).max(0.05);
        let mut most = most.min(wall);
        let mut best: Option<Look> = None;
        let blank = |what, far: f32, stuff| Look { what, far, at: eye + dir * far, stuff, zone: None, worn: false, heat: 0., degrees: AIR, brittle: false, figure: None, left: (0, 0), held_by: (0, 0), able: vec![], armour: 0., deep: 0. };
        // How far along the line a grain is, if the line goes through it.
        let hit = |p: V, r: f32| { let d = p - eye; let k = d.dot(dir); (k > 0.05 && d.dot(d) - k * k < r * r).then_some(k) };
        let near = |x: f32, y: f32, r: f32| hit(V(x, y, eye.2 + dir.2 * ((x - eye.0) * dir.0 + (y - eye.1) * dir.1)), r).is_some();
        let mut parts: Vec<Part> = vec![];
        let mut spare = Default::default();
        let mut body = |what, f: Figure, b: &crate::ether::Body, parts: &[Part], most: &mut f32| {
            let p = plan(f);
            let there = |i: usize| b.skin.is_empty() || b.skin[i].held;
            let first = p.slots.iter().enumerate().filter(|(i, _)| there(*i)).filter_map(|(i, s)| hit(parts[s.part as usize].put(s.at), 0.036).filter(|k| k < most).map(|k| (k, i))).min_by(|a, b| a.0.total_cmp(&b.0));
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
        for m in self.mobs.iter().filter(|m| !m.gone && near(m.x, m.y, 1.6)) { m.stand(1., &mut parts, &mut spare); body(What::Mob(m.id), m.figure(), &m.body, &parts, &mut most); }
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
    pub fn look_from(&self, pitch: f32) -> Option<Look> { let ((s, c), (up, flat)) = (self.player.face.sin_cos(), pitch.sin_cos()); self.look(V(self.player.x, self.player.y, crate::tuning::EYE_H), V(c * flat, s * flat, up), 12.) }
}
