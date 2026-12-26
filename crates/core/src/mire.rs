//! Sand that has gone quick (`sands`) under somebody's feet. A body goes down in it by the rule a stone does: what is lighter
//! than the sand and the water in it floats, so deep as it is heavy against them. Flesh floats up to the chest, bones go under, and
//! whoever is hung with iron lies lower.
//!
//! Who struggles goes down further than they float, and slower the deeper they are; who keeps still comes up to where
//! they float again, and nobody who keeps still is ever drowned. The deeper, the harder it is to wade. So there is always a way
//! out for whoever has the patience: some steps, a rest, and some steps more. Quicker it goes with something to hold on to: wood that lies on
//! the sand within reach, a chain, a rope that is made fast there, or the hand of somebody who stands firm.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::state::*;
use crate::tuning::mire::*;
use crate::tuning::DT;
use gem_matter::{Figure, bank::stands_up, plan};
use std::sync::OnceLock;

/// Somebody who is in it: a creature's id and one, or 0 for the player; how deep, in tiles; and for how long their mouth has been under.
#[derive(Clone, Copy, Debug)]
struct Stuck { who: u32, deep: f32, under: f32 }
crate::pack::pack!(Stuck { who, deep, under });
#[derive(Clone, Default)]
pub struct Mire { stuck: Vec<Stuck> }
crate::pack::pack!(Mire { stuck });
impl Mire {
    fn deep(&self, who: u32) -> f32 { self.stuck.iter().find(|s| s.who == who).map_or(0., |s| s.deep) }
    /// How deep the player is in it, and a creature.
    pub fn me(&self) -> f32 { self.deep(0) }
    pub fn mob(&self, m: &Mob) -> f32 { self.deep(m.id + 1) }
    pub(crate) fn sane(&self) -> bool { self.stuck.iter().all(|s| (0. ..4.).contains(&s.deep) && (0. ..1e3).contains(&s.under)) }
}

/// How heavy a grain of a figure is in the middle, as it was made: what it floats by.
fn dense(f: Figure) -> f32 {
    static ALL: [OnceLock<f32>; Figure::ALL.len()] = [const { OnceLock::new() }; Figure::ALL.len()];
    *ALL[f as usize].get_or_init(|| { let s = &plan(f).slots; s.iter().map(|s| s.stuff.weighs()).sum::<f32>() / s.len().max(1) as f32 })
}
/// What a leg still does so deep in it, 1 for all.
fn wades(deep: f32) -> f32 { 1. / (1. + deep * deep * DRAGS) }

/// Somebody as the sand has them.
struct Body { who: u32, x: f32, y: f32, tall: f32, /// How deep they float.
    floats: f32, /// 0 for one who keeps still, 1 for one who runs or fights.
    struggles: f32, /// Their feet are on this very ground.
    treads: bool, breathes: bool }

impl World {
    /// How much slower the player is for it, and a creature.
    pub(crate) fn mire_slows_me(&self) -> f32 { if self.mire.stuck.is_empty() { 1. } else { wades(self.mire.me()).larger(if self.mire_holds(self.player.x, self.player.y, 0) { HELPED } else { 0. }) } }
    pub(crate) fn mire_slows(&self, m: &Mob) -> f32 { if self.mire.stuck.is_empty() || m.flies() { 1. } else { wades(self.mire.mob(m)) } }

    /// Whether there is something in reach to hold on to, or to lie on.
    fn mire_holds(&self, x: f32, y: f32, who: u32) -> bool {
        let near = |a: f32, b: f32, reach: f32| (a - x).hypotenuse(b - y) < reach;
        let floats = |l: &crate::lost::Lost| l.shard.as_ref().is_some_and(|s| s.far() >= PLANK && near(l.at.0, l.at.1, s.far() + ARM * 0.5)) && dense(l.figure) < QUICK;
        self.lost.iter().any(|l| l.rests && floats(l) || l.figure == Figure::Mooring && near(l.at.0, l.at.1, ARM))
            || self.floor.things.iter().any(|t| !t.gone && t.kind == crate::map::ThingKind::Cleat && near(t.x, t.y, ARM))
            || self.mobs.iter().any(|m| m.id + 1 != who && crate::folk::is(m.kind) && !m.gone && !matches!(m.mode, Mode::Dead | Mode::Sleep) && near(m.x, m.y, HAND) && self.mire.mob(m) < 0.1 && self.quick(m.x, m.y) <= 0.)
    }
    /// Everybody goes down in it, or comes up. After all have moved.
    pub(crate) fn mire_step(&mut self) {
        if self.mire.stuck.is_empty() && self.pools.runs == self.pools.cells.len() { return; }
        let p = &self.player;
        let me = crate::heft::figure(self.delver);
        let tall = crate::smoke::tall(me);
        // What is hung on them pulls them lower, but never so low that keeping still would not help.
        let floats = (dense(me) / QUICK * p.heft(self.delver) / crate::heft::bare(self.delver) * tall).smaller(tall * MOUTH - SPARE);
        let fights = matches!(p.act, Act::Attack | Act::Shove);
        // Set down somewhere else is not dragged there.
        let far = (p.x - p.px).hypotenuse(p.y - p.py) > 1.;
        if far { self.mire.stuck.retain(|s| s.who != 0); }
        let it = Body { who: 0, x: p.x, y: p.y, tall, floats, struggles: if p.sprinting || fights { 1. } else if p.moving { WADES } else { 0. }, treads: p.vz == 0. && self.level_with(p.x, p.y), breathes: true };
        let was = self.mire.me();
        let gasps = self.phase == Phase::Play && self.mire_takes(it);
        let is = self.mire.me();
        if was < KNEE && is >= KNEE { self.say("The sand has you by the knees. Go slowly, and rest when it is at your chest."); }
        else if was < tall * MOUTH && is >= tall * MOUTH { self.say("Keep still. It will bear you up."); }
        if gasps { let (x, y) = (self.player.x, self.player.y); self.lose(1, "quicksand", gem_matter::Stuff::Sand, x, y); }
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| !m.gone && m.mode != Mode::Dead && !m.flies() && m.h < 0.4) {
            let f = m.figure();
            let tall = crate::smoke::tall(f);
            let hard = matches!(m.mode, Mode::Chase | Mode::Flee | Mode::Windup | Mode::Attack);
            let it = Body { who: m.id + 1, x: m.x, y: m.y, tall, floats: dense(f) / QUICK * tall, struggles: if hard { 1. } else if m.moving { WADES } else { 0. }, treads: m.vz == 0. && self.mob_treads(m, m.x, m.y), breathes: crate::smoke::breathes(f) };
            if self.mire_takes(it) && m.fightable() { let a = m.face; self.wound(m, 1, a, 0., crate::ether::Cut::None); }
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        self.mire.stuck.retain(|s| s.who == 0 || self.mobs.iter().any(|m| m.id + 1 == s.who && !m.gone));
    }
    /// A step for one of them. Says whether it costs them something.
    fn mire_takes(&mut self, b: Body) -> bool {
        let deep = self.mire.deep(b.who);
        let quick = if b.treads { self.quick(b.x, b.y) } else { 0. };
        if deep <= 0. && quick <= 0. { return false; }
        let mouth = b.tall * MOUTH;
        let held = self.mire_holds(b.x, b.y, b.who);
        let by = if held { -HAULED }
            else if quick > 0. {
                let most = quick.smaller(mouth + 0.05);
                if deep > most { -OUT } else if deep < KNEE.smaller(b.floats) { TAKES } else if deep < b.floats { SINKS } else if b.struggles > 0. { DEEPER * b.struggles } else { -FLOATS }
            }
            // The water has gone out of it, and it has set about them: they work themselves loose.
            else if self.pools.place(self.pools.cell(b.x, b.y)).is_some_and(|i| { let c = &self.pools.cells[i]; stands_up(c.stuff) && c.wet > 0. && crate::piles::high(c) > deep * 0.5 }) { -LOOSE * b.struggles }
            else { -OUT };
        let i = self.mire.stuck.iter().position(|s| s.who == b.who).unwrap_or_else(|| { self.mire.stuck.push(Stuck { who: b.who, deep: 0., under: 0. }); self.mire.stuck.len() - 1 });
        let s = &mut self.mire.stuck[i];
        let most = if quick > 0. { quick.smaller(mouth + 0.05).larger(deep) } else { deep };
        // Who comes up to where they float stays there, and does not bob.
        let least = if by == -FLOATS { b.floats } else { 0. };
        s.deep = (s.deep + by * DT).clamp(least.smaller(s.deep), most);
        s.under = if b.breathes && s.deep >= mouth { s.under + DT } else { 0. };
        let gasps = s.under >= BREATH;
        if gasps { s.under -= GASPS; }
        if s.deep <= 0. { self.mire.stuck.swap_remove(i); }
        gasps
    }
}
