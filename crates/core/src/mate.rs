//! A bot that does not go down alone: it plays as the bot does, goes to whoever lies there if it has something to give, and to
//! whoever waits at the stair once the toll is together. Its world has it seated.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::bot::Bot;
use crate::data::Item;
use crate::map::{SOLID, ThingKind};
use crate::nav::{FAR, Field};
use crate::passage::Terms;
use crate::state::*;
use crate::tuning::{ARENA_SPIN, WALK, party::WAITS};

/// How much of what is wanting to its place among the arms it makes good in a second.
const EASES: f32 = 1.5;
/// So near the stair everybody is in time.
const NEARBY: f32 = 10.;

pub struct Mate { bot: Bot, /// The way to where it is going, until when that is good, and what for.
    to: Option<(Field, f32, (u32, u32, i32, i32))>, /// Until when it need not ask the door again, and whether that lets them out: paid, or owing what the floor has not got.
    door: (f32, bool), owes: bool, /// Whether they all come to the Keeper before the bomb is thrown, and whether a bomb is asked for on trust.
    pub gathers: bool, pub asks: bool }
impl Mate {
    pub fn new(careful: bool) -> Mate { Mate { bot: Bot::new(careful), to: None, door: (0., false), owes: false, gathers: false, asks: false } }
    /// What it is after, in words, for whoever asks why a run stands still.
    pub fn wants(&self, w: &World) -> String { self.bot.goal_text(w) }
    pub fn play(&mut self, w: &World) -> Input {
        let i = self.bot.play(w);
        let p = &w.player;
        if w.seats() < 2 || w.phase != Phase::Play || !p.stands() { return i; }
        // Where the grates are down, or the Crown Warden stands, one has enough to do.
        if w.boss.is_some() { return i; }
        if let Some(a) = w.arena.as_ref().filter(|a| a.room == p.room) { return self.turns(w, a, i); }
        let far = |x: f32, y: f32| (p.x - x).hypotenuse(p.y - y);
        let others = || w.everybody().filter(|(k, _)| *k != w.seated());
        let lies = others().filter(|(_, o)| !o.stands() && (p.gems > 0 || p.lives > 1)).min_by(|a, b| far(a.1.x, a.1.y).against(&far(b.1.x, b.1.y))).map(|(_, o)| (o.x, o.y));
        if let Some((x, y)) = lies {
            if far(x, y) > 1.1 { return self.goes(w, x, y, i); }
            let beat = ((w.time * 60.) as u32).is_multiple_of(12);
            let offered = w.prompt.as_ref().is_some_and(|q| q.ok && (q.x - x).hypotenuse(q.y - y) < 0.2);
            return Input { mx: 0., my: 0., aim: Some((y - p.y).arctangent2(x - p.x)), use_: beat && offered, ..i };
        }
        let Some(s) = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < crate::ways::UP) else { return i };
        if w.time > self.door.0 || self.door.0 > w.time + 1. {
            let terms = w.door_terms();
            self.door = (w.time + 1., !w.stair_kept() && matches!(terms, Terms::Pays | Terms::Owes(_)));
            self.owes = matches!(terms, Terms::Owes(_));
        }
        if w.stair_kept() {
            let bomb = |o: &Player| o.items.contains(&Item::Bomb);
            if self.asks && !bomb(p) && !others().any(|(_, o)| bomb(o)) && w.powder().is_some_and(|q| q.ready()) && let Some(t) = w.floor.things.iter().find(|t| t.kind == ThingKind::Shopkeeper && !t.gone) {
                if far(t.x, t.y) > 1.6 { return self.goes(w, t.x, t.y, i); }
                let beat = ((w.time * 60.) as u32).is_multiple_of(12) && w.prompt.as_ref().is_some_and(|q| q.ok);
                return Input { mx: 0., my: 0., aim: Some((t.y - p.y).arctangent2(t.x - p.x)), use_: beat, ..i };
            }
            if self.gathers && p.gems >= w.toll {
                // Out of the Keeper's reach and of the bomb's, and near enough to be there while it kneels.
                let late = others().any(|(_, o)| o.stands() && (o.x - s.x).hypotenuse(o.y - s.y) > NEARBY);
                if bomb(p) { return if late && i.slot > 0 && p.items.get(i.slot as usize - 1) == Some(&Item::Bomb) { Input { slot: 0, ..i } } else { i }; }
                if others().any(|(_, o)| bomb(o)) && far(s.x, s.y) > NEARBY - 2. { return self.goes(w, s.x, s.y, i); }
            }
        }
        let waits = others().any(|(_, o)| o.stands() && (o.x - s.x).hypotenuse(o.y - s.y) < WAITS);
        if !self.door.1 || !waits && !self.owes { return i; }
        // Stay with the party through the last steps, even when the toll is paid. Going
        // back to the bot here sends two of them out after the same treasure again.
        if far(s.x, s.y) > 1.2 { return self.goes(w, s.x, s.y, i); }
        let offered = w.prompt.as_ref().is_some_and(|q| q.ok && (q.x - s.x).hypotenuse(q.y - s.y) < 0.1);
        let beat = ((w.time * 60.) as u32).is_multiple_of(12);
        Input { mx: 0., my: 0., aim: Some((s.y - p.y).arctangent2(s.x - p.x)), use_: beat && offered, ..i }
    }
    /// Along with the arms, at their own speed, and only gently towards the middle between two of them. What is pressed here counts a
    /// quarter of a second late over a line: whoever runs for the middle itself runs past it by as much, and in the end through the hub.
    fn turns(&self, w: &World, a: &Arena, i: Input) -> Input {
        use std::f32::consts::{PI, TAU};
        let (p, to) = (&w.player, self.bot.gap(w, a));
        let (dx, dy, tx, ty) = (p.x - a.x, p.y - a.y, to.0 - a.x, to.1 - a.y);
        let (d, spin) = (dx.hypotenuse(dy).larger(0.1), if w.time < a.from { 0. } else { ARENA_SPIN });
        let off = (ty.arctangent2(tx) - dy.arctangent2(dx) + PI).rem_euclid(TAU) - PI;
        let (round, out) = ((spin + off * EASES) * d / WALK, (tx.hypotenuse(ty) - d) * EASES / WALK);
        Input { mx: (dx * out - dy * round) / d, my: (dy * out + dx * round) / d, sprint: false, ..i }
    }
    fn goes(&mut self, w: &World, x: f32, y: f32, i: Input) -> Input {
        let (p, of) = (&w.player, (w.depth, w.cycle, x as i32, y as i32));
        if self.to.as_ref().is_none_or(|t| w.time > t.1 || t.2 != of) {
            let mut f = Field::new(&w.floor);
            let mut shut: Vec<bool> = w.floor.flags.iter().map(|g| g & SOLID != 0).collect();
            for d in w.floor.doors.iter().filter(|d| d.locked) { for (x, y) in d.tiles() { shut[(y * w.floor.w + x) as usize] = true; } }
            f.flood(x, y, &shut, FAR - 1);
            self.to = Some((f, w.time + 1., of));
        }
        let Some((x, y)) = self.to.as_ref().and_then(|t| t.0.step(p.x, p.y, false)) else { return i };
        let d = (x - p.x).hypotenuse(y - p.y).larger(0.01);
        Input { mx: (x - p.x) / d, my: (y - p.y) / d, ..i }
    }
}
