//! A player with a pick who does not look for the stair. It digs where it stands, lets itself down the hole, and on the last floor,
//! which does not give, it is the bot it has been all along. It has the same `Input` a person has, and learns where a floor was
//! laid to stay by striking it.

use gem_matter::same::Same;
use crate::bot::Bot;
use crate::map::*;
use crate::state::*;
use crate::tuning::{EYE_H, FLOORS};
use std::f32::consts::FRAC_PI_2;

/// How near somebody who is awake may come before the hole has to wait; the seconds it walks on when nothing gives where it
/// is; and the steps without anything coming of them after which it gives a place up.
const LEAVES: f32 = 3.5;
const WALKS_ON: f32 = 3.;
const IDLE: u32 = 200;

#[derive(Default)]
pub struct Digger {
    pub bot: Bot,
    /// The tile it stands on, which way it digs from there, and how far that has got.
    site: Option<(i32, i32)>, way: usize, gone: f32, idle: u32,
    walks: f32, depth: u32,
    /// Blows at a floor, and places that did not give.
    pub blows: u32, pub refused: u32,
}
impl Digger {
    pub fn new(greedy: bool) -> Digger { Digger { bot: Bot::new(greedy), ..Default::default() } }

    fn next(&mut self, w: &World) {
        (self.way, self.gone, self.idle) = (self.way + 1, 0., 0);
        self.refused += 1;
        if self.way > 3 { (self.site, self.walks) = (None, w.time + WALKS_ON); }
    }
    pub fn play(&mut self, w: &World) -> Input {
        let p = &w.player;
        if self.depth != w.depth { (self.depth, self.site, self.walks) = (w.depth, None, 0.); }
        // The bot knows what to do with a hole, once there is one.
        self.bot.falls = w.ways_down().next().is_some();
        let foe = w.mobs.iter().any(|m| !m.gone && !matches!(m.mode, Mode::Dead | Mode::Sleep) && (m.x - p.x).hypotenuse(m.y - p.y) < LEAVES && crate::nav::clear(&w.floor, p.x, p.y, m.x, m.y, false));
        if w.phase != Phase::Play || w.depth == 0 || w.depth >= FLOORS || self.bot.falls || foe || p.lives < 2 || w.time < self.walks || p.gear.piece.as_ref().is_none_or(|p| !p.digs()) { return self.bot.play(w); }
        if w.digs() == 0. { return Input { next: true, ..Default::default() }; }

        let (x, y) = *self.site.get_or_insert_with(|| { (self.way, self.gone, self.idle) = (0, 0., 0); (p.x.floor() as i32, p.y.floor() as i32) });
        let a = self.way as f32 * FRAC_PI_2;
        let (tx, ty) = ((x as f32 + 0.5 + a.cosine()).floor() + 0.5, (y as f32 + 0.5 + a.sine()).floor() + 0.5);
        if !w.floor.tile(tx, ty).open() { self.next(w); return Input::default(); }
        let mut i = Input { aim: Some(a), pitch: -((EYE_H - 0.1) / 1f32).arctangent(), ..Default::default() };
        self.idle += 1;
        let (dx, dy) = (x as f32 + 0.5 - p.x, y as f32 + 0.5 - p.y);
        if dx.hypotenuse(dy) > 0.12 { let l = dx.hypotenuse(dy); (i.mx, i.my) = (dx / l * 0.5, dy / l * 0.5); if self.idle > IDLE { self.next(w); } return i; }
        let slab = w.floor.things.iter().find(|t| t.kind == ThingKind::Slab && !t.gone && (t.x, t.y) == (tx, ty));
        // It is on its way down: nothing is left to do but to stand clear.
        if slab.is_some_and(|t| t.state >= crate::ground::GOING) { return i; }
        let now = slab.map_or(0., |t| t.t);
        if now > self.gone { (self.gone, self.idle) = (now, 0); }
        if self.idle > IDLE { self.next(w); return i; }
        // Every other step, for a button that is held is one blow.
        if w.time >= p.ready_at && self.idle % 2 == 1 { i.attack = true; self.blows += 1; }
        i
    }
}
