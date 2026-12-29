//! What stands about and is given a push: it stays where it is, goes over at its foot, or goes off whole, and which of them is for
//! its weight, its height, the breadth of its foot and what it has on its head to say.
//!
//! What goes off whole is a piece like any other from then on, see `shards`: it flies, rolls, knocks into people and breaks when it
//! lands hard. Only what was in it is kept here, for as long as it is shut in there.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::Body;
use crate::map::*;
use crate::props::{stance, stand};
use crate::shards::{Push, held};
use crate::state::*;
use crate::tuning::bowled::*;
use gem_matter::{Figure, GRAIN, Stuff, V, yaw};

/// Something on its way or lying where it ended, and still whole: its place in `floor.things`, which of `lost` it is now, where it was
/// last, of how many grains, and what runs in it, in full cells.
#[derive(Clone)]
pub struct Bowled { pub thing: usize, pub id: u32, x: f32, y: f32, all: u32, pub holds: Option<Stuff>, pub left: f32 }
crate::pack::pack!(Bowled { thing, id, x, y, all, holds, left });
impl Bowled {
    /// Whether a save may say this where there are so many things.
    pub(crate) fn sane(&self, things: usize) -> bool { self.thing < things && [self.x, self.y, self.left].iter().all(|v| v.is_finite()) }
}

/// What it is to push: what furniture is, and pots besides.
fn shape(t: &Thing) -> Option<(Figure, f32)> {
    stance(t).or_else(|| Some((match t.kind { ThingKind::Urn => Figure::Urn, ThingKind::Jar => crate::props::jar(t), _ => return None }, crate::props::askew(t))))
}
/// One that nobody has had a hand on, as full as it was filled.
fn untouched(i: usize, f: Figure, t: &Thing) -> crate::props::Prop {
    let mut p = crate::props::Prop::new(i, f, crate::props::holds(t));
    if p.holds.is_some() { p.left = crate::props::full(t); }
    p
}
/// What runs in it weighs besides, in grains of stone: as much of the room inside as is full.
pub(crate) fn inside(f: Figure, t: &Thing, p: &crate::props::Prop) -> f32 {
    let (wide, high) = { let s = gem_matter::plan(f).size; (s.0 / GRAIN, s.1 / GRAIN) };
    p.holds.map_or(0., |s| s.weighs().larger(0.) * wide * wide * high * ROOM_IN * (p.left / crate::props::full(t)).smaller(1.))
}
/// It has roots, or is let into the floor or a wall, and is no more to be pushed than they are.
fn planted(k: ThingKind) -> bool {
    in_floor(k) || is_set(k) || crate::elder::is_elder(k) || crate::green::is_wood(k) && k != ThingKind::Log || crate::garden::is_garden(k)
        || matches!(k, ThingKind::Lode | ThingKind::Sluice | ThingKind::Boards | ThingKind::Bars | ThingKind::Cleat | ThingKind::Bench | ThingKind::Coffer)
}

impl World {
    /// The nearest thing that stands within reach of a boot, if it is a body at all.
    pub(crate) fn stands_ahead(&self, reach: f32, arc: f32) -> Option<usize> {
        let (x, y, face) = (self.player.x, self.player.y, self.player.face);
        let far = |t: &Thing| (t.x - x).hypotenuse(t.y - y);
        self.floor.things.iter().enumerate().filter(|(_, t)| !t.gone && (t.solid || is_breakable(t.kind) || in_stone(t.kind) || holds_roof(t.kind)) && !in_floor(t.kind) && far(t) - 0.3 < reach && shape(t).is_some())
            .filter(|(_, t)| crate::sim::angle_gap((t.y - y).arctangent2(t.x - x), face) < arc && self.level_with_thing(t) && crate::nav::clear(&self.floor, x, y, x + (t.x - x) * 0.6, y + (t.y - y) * 0.6, false))
            .min_by(|a, b| far(a.1).against(&far(b.1))).map(|(i, _)| i)
    }
    /// A push of so much, weight times speed, that way and so high over its foot. Says what it did.
    pub(crate) fn push_thing(&mut self, i: usize, a: f32, much: f32, high: f32) -> Push {
        let t = &self.floor.things[i];
        if planted(t.kind) || self.floor.courtyard_ward(t.x, t.y) || self.building.falls.iter().any(|f| f.thing == i) { return Push::Stands; }
        // A pot is nothing to push.
        let how = if stance(&self.floor.things[i]).is_some() { self.thing_takes(i, V(a.cosine(), a.sine(), 0.), much, high) } else { Push::Goes(much / self.thing_weighs(i)) };
        let t = &self.floor.things[i];
        match how {
            Push::Goes(v) => self.goes_off(i, a, v.smaller(FASTEST)),
            Push::Over(turns) => if let Some(k) = self.off_foot(i) { self.tips(k, V(a.cosine(), a.sine(), 0.), turns); }
            Push::Under => if !self.sim.felled.iter().any(|f| f.0 == i) { let from = (t.x - a.cosine(), t.y - a.sine()); self.sim.felled.push((i, from)); }
            Push::Stands => {}
        }
        how
    }
    pub(crate) fn thing_weighs(&self, i: usize) -> f32 {
        let t = &self.floor.things[i];
        let Some((f, _)) = shape(t) else { return f32::INFINITY };
        self.prop(i).map_or_else(|| crate::shards::made_weight(f).abs() + inside(f, t, &untouched(i, f, t)), |p| crate::shards::weight(f, &p.body).abs() + inside(f, t, p)).larger(1.)
    }
    /// For a test.
    pub fn lab_thing_weighs(&self, i: usize) -> f32 { self.thing_weighs(i) }
    /// It is off its feet, and whole. Heavier than a leg can lift, it goes along the floor; what is light goes through the air.
    fn goes_off(&mut self, i: usize, a: f32, v: f32) {
        let light = (1. - self.thing_weighs(i) / LEG_LIFTS).larger(0.);
        let Some(k) = self.off_foot(i) else { return };
        let (c, s, v) = (a.cosine(), a.sine(), v * (1. - DRAGS * (1. - light)));
        (self.lost[k].v, self.lost[k].spin) = (V(c * v, s * v, LIFTS * light * v), V(-s, c, 0.) * (v * (ROLLS + TURNS * light)));
    }
    /// What stood there is a piece from now on, as whole as it was. Says which of `lost`.
    fn off_foot(&mut self, i: usize) -> Option<usize> {
        self.snow_drops(i);
        let (f, face) = shape(&self.floor.things[i])?;
        let (x, y) = (self.floor.things[i].x, self.floor.things[i].y);
        let mut parts = vec![];
        let mut p = if stance(&self.floor.things[i]).is_some() { self.unprop(i) } else { untouched(i, f, &self.floor.things[i]) };
        if stand(&self.floor.things[i], p.sunk, &mut parts).is_none() {
            gem_matter::pose(f, gem_matter::Act::Idle, 0., &mut parts);
            for q in &mut parts { *q = gem_matter::Part { at: yaw(face).go(q.at) + V(x, y, 0.), turn: yaw(face).then(q.turn) }; }
        }
        let up = self.floor.foot_of(&self.floor.things[i]) - self.floor.ground_at(x, y);
        for q in &mut parts { q.at.2 += up; }
        let all: Vec<usize> = held(&p.body).collect();
        let mut b: Body = std::mem::replace(&mut p.body, Body::of(f, false, 0));
        let Some(k) = self.cast(f, &mut b, &parts, yaw(face), &all, V::default(), V::default(), 0) else { self.smash(i); return None };
        if let Some(s) = &mut self.lost[k].shard { s.sent_by_you(); }
        let (id, n) = (self.lost[k].id, self.lost[k].body.left);
        self.floor.things[i].gone = true;
        if self.floor.things[i].solid { self.unblock(x, y); }
        self.bowled.push(Bowled { thing: i, id, x, y, all: n, holds: p.holds, left: p.left });
        Some(k)
    }
    /// Whatever has been broken open gives out what was in it, where it is now.
    pub(crate) fn bowled_step(&mut self) {
        if self.bowled.is_empty() { return; }
        for mut b in std::mem::take(&mut self.bowled) {
            let is = self.lost.iter().find(|l| l.id == b.id);
            if let Some(l) = is { (b.x, b.y) = (l.at.0, l.at.1); }
            if is.is_some_and(|l| l.body.left as f32 > b.all as f32 * OPENS) { self.bowled.push(b); continue; }
            let (x, y) = self.within(b.x, b.y);
            (self.floor.things[b.thing].x, self.floor.things[b.thing].y) = (x, y);
            if let Some(s) = b.holds.filter(|_| b.left > 0.) { self.spilt(s, x, y, b.left); }
            self.gives_out(b.thing);
        }
    }
}
