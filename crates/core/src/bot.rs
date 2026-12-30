//! A player made of rules. It plays whole runs through the same `Input` a person uses, so tests can ask whether the
//! dungeon can be finished, benches can measure real play, and captures can film it. It knows the floor plan, which a
//! person does not, but it has no other privileges.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::passage::Terms;
use crate::data::*;
use crate::map::*;
use crate::nav::{self, FAR, Field, clear};
use crate::play::{Errand, Habits, Piece};
use crate::state::*;
use crate::tuning::*;

#[derive(Default)]
pub struct Bot {
    walk: Vec<bool>, soft: Vec<bool>, to: Field, depth: (u32, u32), /// How many tiles the floor has that it thinks of. `to` has a place more for each deck.
    tiles: usize,
    think: u32, goal: Option<Goal>, given_up: Vec<(usize, f32)>, since: f32, last: (f32, f32), stuck: f32, dodge: f32, bombed: f32,
    /// Leaves with exactly the toll when false; otherwise clears what it can reach first.
    pub greedy: bool,
    /// Goes down through thin ground wherever there is some and it can bear the fall.
    pub falls: bool,
    pub why: &'static str,
    /// What this one does besides getting through. Nothing, unless it was asked for.
    pub habits: Habits,
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct Goal { what: What, x: f32, y: f32, near: f32 }
#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Thing(usize), Bomb, Wait, /// By id, in `lost`.
    Suit(u32),
    /// Something one of its habits wants done.
    Errand(Errand) }

impl Bot {
    pub fn new(greedy: bool) -> Bot { Bot { greedy, ..Default::default() } }
    /// One with habits: see `play::Style`.
    pub fn with(greedy: bool, has: &[Piece]) -> Bot { Bot { habits: Habits::new(has), ..Bot::new(greedy) } }

    fn chart(&mut self, w: &World) {
        let f = &w.floor;
        self.walk.clear();
        self.walk.extend(f.flags.iter().map(|g| g & SOLID != 0));
        for d in &f.doors { if d.locked && w.player.keys == 0 || d.barred || d.grate_until > w.time { for t in d.tiles() { self.walk[(t.1 * f.w + t.0) as usize] = true; } } }
        self.soft.clone_from(&self.walk);
        for t in f.things.iter().filter(|t| !t.gone) {
            let i = f.idx(t.x, t.y);
            if crate::ground::open(t) { self.walk[i] = true; }
            if crate::traps::live(t) || t.kind == ThingKind::Vent && t.on || t.kind == ThingKind::Slab || t.kind == ThingKind::Plate && t.puzzle == Puzzle::Memory { self.soft[i] = true; }
        }
        for t in &w.fires { self.soft[(t.y * f.w + t.x) as usize] = true; }
        for c in w.pools.cells.iter().filter(|c| gem_matter::bank::sears(c.stuff)) { let (x, y) = w.pools.spot(c.at); self.soft[f.idx(x, y)] = true; }
        for m in w.mobs.iter().filter(|m| m.kind == MobKind::Keeper && m.mode != Mode::Kneel) {
            for y in -2..=2 { for x in -2..=2 { let i = f.idx(m.x + x as f32, m.y + y as f32); self.soft[i] = true; } }
        }
    }

    /// Floods from the goal over safe ground, then over any ground if safe ground does not connect.
    fn route(&mut self, w: &World, x: f32, y: f32) -> u16 {
        self.to.flood(x, y, &self.soft, FAR - 1);
        let d = self.to.at(w.player.x, w.player.y);
        if d != FAR { return d; }
        self.to.flood(x, y, &self.walk, FAR - 1);
        self.to.at(w.player.x, w.player.y).saturating_add(if self.to.at(w.player.x, w.player.y) == FAR { 0 } else { 40 })
    }

    fn choose(&mut self, w: &World) -> Option<Goal> {
        let (p, time) = (&w.player, w.time);
        self.given_up.retain(|g| g.1 > time);
        if w.floor.things.iter().any(|t| t.kind == ThingKind::Stairs && t.n < crate::ways::UP && t.on) {
            let (x, y) = (w.floor.exit.0.floor() + 0.5, w.floor.exit.1.floor() + 0.5);
            return Some(Goal { what: What::Wait, x, y, near: 0.2 });
        }
        if self.falls && p.lives > 1 {
            let thin: Vec<(usize, f32, f32, bool)> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab && !t.gone).map(|t| (t.id, t.x, t.y, crate::ground::open(t))).collect();
            let near = thin.into_iter().map(|t| (self.route(w, t.1, t.2), t)).filter(|t| t.0 != FAR).min_by_key(|t| t.0);
            if let Some((_, (id, x, y, open))) = near { return Some(Goal { what: What::Thing(id), x, y, near: if open { 1.2 } else { 0.25 } }); }
        }
        // One fire's worth of coal, before the door below is opened: a life, or an edge.
        if let Some(t) = w.hearth_wanted().map(|i| &w.floor.things[i]) { return Some(Goal { what: What::Thing(t.id), x: t.x, y: t.y, near: 1.3 }); }
        // The drink that was thawed with it comes before the door as well, even with the toll in hand.
        if w.landing_waits() && p.lives < p.max_lives && let Some(t) = w.floor.things.iter().find(|t| t.kind == ThingKind::Font && !t.on && !t.gone && t.room == w.landing.room && self.given_up.iter().all(|g| g.0 != t.id)) {
            return Some(Goal { what: What::Thing(t.id), x: t.x, y: t.y, near: 1.3 });
        }
        let kept = w.mobs.iter().find(|m| m.kind == MobKind::Keeper);
        let bombs = p.items.iter().filter(|i| **i == Item::Bomb).count();
        let ready = p.gems >= w.toll && (kept.is_none() || bombs > 0 || kept.is_some_and(|m| m.mode == Mode::Kneel));
        let hurry = w.heat > 5. || p.lives == 1;
        if ready && (!self.greedy || hurry || p.gems >= w.toll + 6) || kept.is_some_and(|m| m.mode == Mode::Kneel) && p.gems >= w.toll { if let Some(g) = self.leave(w) { return Some(g); } }
        let mut best: Option<(u16, Goal)> = None;
        let short = p.gems < w.toll;
        let skip: Vec<usize> = self.given_up.iter().map(|g| g.0).collect();
        for t in w.floor.things.iter().filter(|t| !t.gone && !skip.contains(&t.id)) {
            let (worth, near) = match t.kind {
                ThingKind::Gem => (0, 0.9),
                ThingKind::Vein if w.sees_veins() => (6, 1.2),
                ThingKind::Chest if !t.on && p.items.len() < p.slots => (4, 1.3),
                ThingKind::Key if w.floor.doors.iter().any(|d| d.locked) => (4, 0.9),
                ThingKind::Font if !t.on && p.lives < p.max_lives => (0, 1.3),
                ThingKind::Plinth if !t.on && (short || self.greedy) && p.lives > 1 => (18, 1.3),
                ThingKind::Drop if p.items.len() < p.slots => (4, 0.9),
                ThingKind::Stand if t.goods == Goods::Bomb && !t.on && kept.is_some() && bombs == 0 && p.gems >= BOMB_PRICE => (0, 1.3),
                ThingKind::Nest if t.n > 0 => (2, 1.2),
                _ => continue,
            };
            let d = self.route(w, t.x, t.y);
            if d == FAR { continue; }
            let d = d + worth;
            if best.is_none_or(|b| d < b.0) { best = Some((d, Goal { what: What::Thing(t.id), x: t.x, y: t.y, near })); }
        }
        // Iron off the dead is worth a few steps, not a journey.
        if p.gear.armour() < 0.5 { for l in w.lost.iter().filter(|l| l.suit.is_some() && l.rests && l.body.worn > 0) {
            // For another's cut its own have to come off, and would be the next to lie there.
            if p.gear.plates.as_ref().is_some_and(|m| m.0 != l.figure && l.body.worn as f32 <= l.body.clad as f32 * (p.gear.armour() + 0.25)) { continue; }
            let d = self.route(w, l.at.0, l.at.1);
            if d < 9 && best.is_none_or(|b| d < b.0) { best = Some((d, Goal { what: What::Suit(l.id), x: l.at.0, y: l.at.1, near: 0.9 })); }
        } }
        for e in self.habits.errands(w) {
            let d = self.route(w, e.x, e.y);
            if d > e.far { continue; }
            let d = d.saturating_sub(e.worth);
            if best.is_none_or(|b| d < b.0) { best = Some((d, Goal { what: What::Errand(e), x: e.x, y: e.y, near: e.near })); }
        }
        // Whoever is short, with no more to be had, is let down all the same and owes the rest.
        let owes = (kept.is_none() || bombs > 0 || kept.is_some_and(|m| m.mode == Mode::Kneel)) && matches!(w.door_terms(), Terms::Owes(_));
        if best.is_none() && (ready || owes) { return self.leave(w); }
        // Whoever has used up the bombs, and still has the Keeper on the stair before them, asks for another at the counter.
        if best.is_none() && p.items.len() < p.slots && w.powder().is_some_and(|q| q.ready()) && let Some(t) = w.floor.things.iter().find(|t| t.kind == ThingKind::Shopkeeper && !t.gone && !skip.contains(&t.id)) && self.route(w, t.x, t.y) != FAR {
            return Some(Goal { what: What::Thing(t.id), x: t.x, y: t.y, near: 1.3 });
        }
        best.map(|b| b.1).or(Some(Goal { what: What::Wait, x: w.floor.start.0, y: w.floor.start.1, near: 0.5 }))
    }

    fn leave(&mut self, w: &World) -> Option<Goal> {
        let stairs = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < crate::ways::UP)?;
        let kept = w.mobs.iter().find(|m| m.kind == MobKind::Keeper && m.mode != Mode::Kneel);
        let Some(k) = kept else { return Some(Goal { what: What::Thing(stairs.id), x: stairs.x, y: stairs.y, near: 1.3 }) };
        if w.time < self.bombed { return Some(Goal { what: What::Wait, x: self.last.0, y: self.last.1, near: 99. }); }
        // Anywhere in the Keeper's room, clear of its reach.
        let r = &w.floor.rooms[k.room.max(0) as usize];
        let mut best: Option<(f32, f32, f32)> = None;
        for y in r.y..r.y + r.h { for x in r.x..r.x + r.w {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = w.floor.idx(x, y);
            let d = (x - k.x).hypotenuse(y - k.y);
            if self.soft[i] || w.floor.room_at[i] as i32 != k.room || d < 3.4 { continue; }
            if best.is_none_or(|b| d < b.2) { best = Some((x, y, d)); }
        } }
        best.map(|b| Goal { what: What::Bomb, x: b.0, y: b.1, near: 0.4 })
    }

    pub fn play(&mut self, w: &World) -> Input {
        let mut i = self.decide(w);
        // Keep looking at the target while the foot or the blade is on its way.
        if matches!(w.player.act, Act::Kick | Act::Attack) { i.aim = Some(w.player.face); }
        self.habits.reflex(w, &mut i);
        i
    }
    fn decide(&mut self, w: &World) -> Input {
        let mut i = Input::default();
        let p = &w.player;
        if w.phase != Phase::Play { return i; }
        if self.depth != (w.depth, w.cycle) || self.tiles != w.floor.tiles.len() { *self = Bot { habits: self.habits.again(), greedy: self.greedy, falls: self.falls, depth: (w.depth, w.cycle), tiles: w.floor.tiles.len(), to: Field::new(&w.floor), last: (p.x, p.y), ..Default::default() }; }
        if p.using.is_some() { return Input { aim: Some(p.face), ..i }; }
        if p.lives < p.max_lives && p.lives <= 2 && !matches!(p.act, Act::Attack | Act::Kick | Act::Hurt)
            && p.arms.load <= 0. && p.arms.draw <= 0. && !p.arms.wedged
            && let Some(k) = p.find(Item::Healing).filter(|_| w.knows(Item::Healing)) {
            return Input { slot: k as u8 + 1, aim: Some(p.face), ..i };
        }
        if let Some(b) = &w.boss { return self.duel(w, b); }

        // --- keep breathing
        let near = |k: MobKind| w.mobs.iter().filter(|m| m.kind == k && !m.gone && !matches!(m.mode, Mode::Dead | Mode::Sleep)).map(|m| ((m.x - p.x).hypotenuse(m.y - p.y), m)).min_by(|a, b| a.0.against(&b.0));
        let sees = |m: &Mob| clear(&w.floor, p.x, p.y, m.x, m.y, false);
        let edge = p.weapons.iter().rev().copied().find(|w| w.info().balls == 0).unwrap_or(p.weapon);
        let gun = p.weapons.iter().rev().copied().find(|w| w.info().balls > 0).filter(|_| p.charges > 0);
        // A thing coming at us from across the room is worth powder, unless the Warden is near enough to come and see.
        let mut shot = false;
        if p.act != Act::Attack && p.act != Act::Kick { if let Some(g) = gun {
            let quarry = w.mobs.iter().filter(|m| (crate::beings::made(m.kind) || matches!(m.kind, MobKind::Bonehand | MobKind::Husk | MobKind::Cutpurse | MobKind::Harrier)) && m.fightable() && m.mode != Mode::Sleep)
                .map(|m| ((m.x - p.x).hypotenuse(m.y - p.y), m)).filter(|(d, m)| *d > 1.9 && *d < 7. && sees(m)).min_by(|a, b| a.0.against(&b.0));
            if let Some((_, m)) = quarry {
                shot = true;
                i.aim = Some((m.y - p.y).arctangent2(m.x - p.x));
                if p.weapon != g { i.next = true; } else { i.attack = w.time >= p.ready_at; }
            } else if p.weapon.info().balls > 0 && p.weapon != edge { i.next = true; }
        } else if p.weapon != edge { i.next = true; } }
        // Into a blow that is drawn back, and only if the boot is there before it: whoever is struck on one leg is thrown.
        let in_time = |m: &Mob| w.time >= p.kick_at && m.mode == Mode::Windup && m.tell() - m.t > kick::WINDUP + 0.03;
        if p.act != Act::Attack && p.act != Act::Kick && !shot {
            for k in [MobKind::Bonehand, MobKind::Husk, MobKind::Cutpurse, MobKind::Harrier, MobKind::Warden,
                MobKind::Golem, MobKind::Clockwork, MobKind::Slime, MobKind::Gob,
                MobKind::Cinder, MobKind::Prism, MobKind::Briar, MobKind::Mimic].into_iter().chain(crate::kept::homely()) { if let Some((d, m)) = near(k) {
                let a = (m.y - p.y).arctangent2(m.x - p.x);
                if !sees(m) || m.h > 1. { continue; }
                // Not with that.
                if gem_matter::anatomy(m.figure()).hard && p.weapon.info().damage < gem_matter::Stuff::Stone.row().cracks { continue; }
                if k == MobKind::Warden {
                    if d < kick::REACH && in_time(m) { i.kick = true; i.aim = Some(a); }
                    else if m.mode == Mode::Stagger && d < p.weapon.info().reach.smaller(2.9) + 0.2 && w.time >= p.ready_at { i.attack = true; i.aim = Some(a); }
                } else if d < p.weapon.info().reach.smaller(2.9) + 0.3 && w.time >= p.ready_at { i.attack = true; i.aim = Some(a); }
                else if d < 1.4 && in_time(m) { i.kick = true; i.aim = Some(a); }
            } }
        }

        // --- decide, a few times a second
        self.think += 1;
        let spent = match self.goal { Some(Goal { what: What::Thing(t), .. }) => { let t = &w.floor.things[t]; t.gone || t.on && t.kind != ThingKind::Stairs }, Some(Goal { what: What::Suit(id), .. }) => w.lost.iter().all(|l| l.id != id), Some(Goal { what: What::Errand(_), .. }) => false, _ => true };
        if self.think % 20 == 1 || spent && self.think % 4 == 0 {
            self.chart(w);
            let was = self.goal;
            self.goal = self.choose(w);
            if was.map(|g| g.what) != self.goal.map(|g| g.what) { self.since = w.time; }
            if let Some(g) = self.goal { self.route(w, g.x, g.y); if self.to.at(p.x, p.y) == FAR { self.to.flood(g.x, g.y, &self.walk, FAR - 1); } }
        }
        let Some(g) = self.goal else { return i };
        if w.time - self.since > 40. { if let What::Errand(e) = g.what { self.habits.tire(e.piece, e.id, w, 60.); } if let What::Thing(t) = g.what { self.given_up.push((t, w.time + 30.)); } self.since = w.time; self.goal = None; return i; }

        // --- get there
        let d = (g.x - p.x).hypotenuse(g.y - p.y);
        let there = d < g.near;
        let mut to = if there { None } else {
            self.to.step(p.x, p.y, false).map(|a| self.to.step(a.0, a.1, false).filter(|b| self.straight(w, *b)).unwrap_or(a)).or((d < 2.5).then_some((g.x, g.y)))
        };
        if there { match g.what {
            What::Thing(id) => { if w.prompt.as_ref().is_some_and(|q| q.ok && (q.x - g.x).abs() < 0.1 && (q.y - g.y).abs() < 0.1) { i.use_ = self.think % 6 == 0 && (w.floor.things[id].kind != ThingKind::Shopkeeper || w.powder().is_some_and(|q| q.ready())); } else if w.floor.things[id].kind != ThingKind::Stairs || d > 0.5 { to = Some((g.x, g.y)); } }
            What::Suit(_) => { if w.prompt.as_ref().is_some_and(|q| q.ok && (q.x - g.x).abs() < 0.1 && (q.y - g.y).abs() < 0.1) { i.use_ = self.think % 6 == 0; } else { to = Some((g.x, g.y)); } }
            What::Bomb => if let Some(k) = p.find(Item::Bomb) { if w.time > self.bombed { i.slot = k as u8 + 1; self.bombed = w.time + 4.; self.last = (p.x, p.y); } },
            What::Errand(e) => self.habits.arrived(w, &e, &mut i),
            _ => {}
        } }

        if w.prompt.as_ref().is_some_and(|q| q.ok && (q.text.starts_with("Unlock") || q.text.starts_with("Work the lock") || q.text.starts_with("Mend"))) { i.use_ = self.think % 6 == 0; }

        // --- get away: from fuses, from things that touch, from the arms
        let mut flee: Option<(f32, f32)> = None;
        for t in w.floor.things.iter().filter(|t| !t.gone && t.kind == ThingKind::Bomb && t.on) { if (t.x - p.x).hypotenuse(t.y - p.y) < BOMB_RADIUS + 0.8 { flee = Some((t.x, t.y)); } }
        for m in w.mobs.iter().filter(|m| !m.gone) {
            let md = (m.x - p.x).hypotenuse(m.y - p.y);
            match (m.kind, m.mode) {
                (MobKind::Harrier, Mode::Windup | Mode::Attack) if md < 2.5 => { i.sprint = true; if there || to.is_none() { self.dodge += 0.03; to = Some((p.x + self.dodge.cosine() * 2., p.y + self.dodge.sine() * 2.)); } }
                (MobKind::Warden, Mode::Windup) if md < 2.2 => flee = Some((m.x, m.y)),
                (MobKind::Bonehand | MobKind::Husk, Mode::Windup) if md < 1.6 && !i.attack => flee = Some((m.x, m.y)),
                (k, Mode::Windup) if crate::beings::made(k) && md < 2.2 && !i.attack => flee = Some((m.x, m.y)),
                (_, Mode::Chase) if gem_matter::anatomy(m.figure()).hard && md < 2.6 && gun.is_none() => flee = Some((m.x, m.y)),
                (MobKind::Warden, Mode::Chase) if md < 6. => { i.sprint = true; if md < 2.8 && w.time < p.kick_at { flee = Some((m.x, m.y)); } }
                (MobKind::Reaper, Mode::Chase) if md < 5. => i.aim = Some((m.y - p.y).arctangent2(m.x - p.x)),
                _ => {}
            }
        }
        for f in w.fires.iter().filter(|f| (f.x as f32 + 0.5 - p.x).hypotenuse(f.y as f32 + 0.5 - p.y) < 0.9) { flee = Some((f.x as f32 + 0.5, f.y as f32 + 0.5)); }
        if let Some(a) = &w.arena { if p.room == a.room { to = Some(self.gap(w, a)); i.sprint = true; } }
        if let Some(f) = flee { to = Some(self.away(w, f)); i.sprint = true; }
        if w.heat > 6. { i.sprint = true; }

        if let Some(t) = to { let (dx, dy) = (t.0 - p.x, t.1 - p.y); let n = dx.hypotenuse(dy).larger(0.01); let k = (n * 6.).smaller(1.); (i.mx, i.my) = (dx / n * k, dy / n * k); }
        // Wedged on something: wriggle.
        if to.is_some() && (p.x - p.px).hypotenuse(p.y - p.py) < 0.01 { self.stuck += DT; } else { self.stuck = (self.stuck - DT).larger(0.); }
        if self.stuck > 0.5 { let a = self.think as f32 * 0.07; (i.mx, i.my) = (a.cosine(), a.sine()); if self.stuck > 1.1 { self.stuck = 0.; } }
        // Eyes on the work, or on the way ahead.
        if i.aim.is_none() {
            if there { i.aim = Some((g.y - p.y).arctangent2(g.x - p.x)); }
            else if i.mx.hypotenuse(i.my) > 0.1 { i.aim = Some(i.my.arctangent2(i.mx)); }
        }
        // At a locked vault, look at the lock.
        if self.stuck > 0.2 && !shot { if let Some(d) = w.floor.doors.iter().find(|d| d.locked && (d.center().0 - p.x).hypotenuse(d.center().1 - p.y) < 1.6) { i.aim = Some((d.center().1 - p.y).arctangent2(d.center().0 - p.x)); } }
        i
    }

    fn straight(&self, w: &World, b: (f32, f32)) -> bool {
        // Over an edge is no short cut.
        if w.floor.tall { return crate::mobs::open_line(&w.floor, (w.player.x, w.player.y, w.player.z), b, PLAYER_R, &self.walk); }
        !crate::doors::leaf_between(&w.floor, (w.player.x, w.player.y), b, PLAYER_R) && (1..=5).all(|k| { let u = k as f32 / 5.; let (x, y) = (w.player.x + (b.0 - w.player.x) * u, w.player.y + (b.1 - w.player.y) * u); !nav::bumps(&w.floor, x, y, PLAYER_R, &self.walk) })
    }

    /// The open direction that leaves `from` furthest behind.
    fn away(&self, w: &World, from: (f32, f32)) -> (f32, f32) {
        let p = &w.player;
        let mut best = (-1e9, (p.x, p.y));
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.;
            let mut t = (p.x, p.y);
            // The way back must be clear too. Running past a plate still sets it off.
            let mut danger = false;
            for s in 1..=6 {
                let q = (p.x + a.cosine() * s as f32 * 0.6, p.y + a.sine() * s as f32 * 0.6);
                if nav::bumps(&w.floor, q.0, q.1, PLAYER_R, &self.walk) { break; }
                danger |= self.soft.get(w.floor.idx(q.0, q.1)) == Some(&true);
                t = q;
            }
            let run = (t.0 - p.x).hypotenuse(t.1 - p.y);
            let score = (t.0 - from.0).hypotenuse(t.1 - from.1) + run * 0.4 - if danger { 2. } else { 0. };
            if score > best.0 { best = (score, t); }
        }
        best.1
    }

    /// Walks round the arena in step with the middle of the nearest gap between the arms.
    pub(crate) fn gap(&self, w: &World, a: &Arena) -> (f32, f32) {
        use std::f32::consts::TAU;
        let p = &w.player;
        let here = (p.y - a.y).arctangent2(p.x - a.x);
        let ahead = if w.time < a.from { 0. } else { ARENA_SPIN * 0.25 };
        let mid = (0..a.arms).map(|k| a.angle + ahead + (k as f32 + 0.5) * TAU / a.arms as f32).min_by(|x, y| crate::sim::angle_gap(*x, here).against(&crate::sim::angle_gap(*y, here))).unwrap_or(0.);
        let mut r = 1.9;
        while r < 4.5 && nav::bumps(&w.floor, a.x + mid.cosine() * r, a.y + mid.sine() * r, PLAYER_R, &self.walk) { r += 0.2; }
        (a.x + mid.cosine() * r, a.y + mid.sine() * r)
    }

    fn duel(&mut self, w: &World, b: &Boss) -> Input {
        let mut i = Input::default();
        self.think += 1;
        if self.walk.is_empty() { self.chart(w); }
        let p = &w.player;
        let (dx, dy) = (p.x - b.x, p.y - b.y);
        let d = dx.hypotenuse(dy).larger(0.01);
        // Out from under a blow, out of the way of a ram, and otherwise as near as a blade needs.
        let ram = b.warning && b.crown.by == crate::minds::Move::Ram || b.crown.running();
        let want = if b.warning && !b.outer && !ram { b.radius + 1.2 } else { 1.6 };
        let mut a = dy.arctangent2(dx);
        if let Some(ar) = &w.arena { let (gx, gy) = self.gap(w, ar); a = (gy - b.y).arctangent2(gx - b.x); }
        if ram { let side = crate::sim::angle_gap(a, b.crown.to - 0.5) < crate::sim::angle_gap(a, b.crown.to + 0.5); a = b.crown.to + if side { -1.7 } else { 1.7 }; }
        // The nearest place to there that is not burning, not under a pillar on its way down, and not inside anything.
        let spot = |a: f32| (b.x + a.cosine() * want, b.y + a.sine() * want);
        let safe = |p: (f32, f32)| [(0., 0.), (0.2, 0.), (-0.2, 0.), (0., 0.2), (0., -0.2)].iter().all(|o| !w.burns(p.0 + o.0, p.1 + o.1)) && !crate::nav::bumps(&w.floor, p.0, p.1, PLAYER_R, &w.sim.walk) && w.building.falls.iter().all(|f| (f.x - p.0).hypotenuse(f.y - p.1) > crate::tuning::frame::BAY_R + 0.55);
        a = (0..24).map(|k| a + (k + 1) as f32 / 2. * 0.13 * if k % 2 == 0 { 0.8 } else { -1. }).find(|a| safe(spot(*a))).unwrap_or(a);
        let (tx, ty) = spot(a);
        let (mx, my) = (tx - p.x, ty - p.y);
        let n = mx.hypotenuse(my).larger(0.01);
        if n > 0.15 { (i.mx, i.my) = (mx / n, my / n); }
        i.sprint = n > 0.8;
        i.aim = Some((-dy).arctangent2(-dx));
        let edge = p.weapon.info().balls == 0;
        if !edge && p.charges == 0 { i.next = true; }
        i.attack = d - 0.9 < p.weapon.info().reach && w.time >= p.ready_at && (edge || !b.warning);
        i
    }
}

impl Bot { pub fn goal_text(&self, w: &World) -> String { self.goal.map_or("none".into(), |g| format!("{:?} {} at {:.1},{:.1} dist {}", g.what, match g.what { /* Whoever lay down when the others took the stairs still has one of the last floor in mind. */ What::Thing(t) => w.floor.things.get(t).map_or("of another floor".into(), |t| format!("{:?}", t.kind)), _ => String::new() }, g.x, g.y, self.to.at(w.player.x, w.player.y))) } }

#[cfg(test)]
mod tests {
    use super::*;

    /// The yard has a bridge, whose decks are places besides its tiles.
    #[test]
    fn a_bot_keeps_its_mind_where_there_are_decks() {
        let mut w = World::above(7, Delver::ALL[0]);
        assert!(!w.floor.decks.is_empty());
        let mut b = Bot::new(false);
        for n in 1..=3 { let i = b.play(&w); w.step(&i); assert_eq!(b.think, n); }
    }

    #[test]
    fn no_short_cut_leads_over_an_edge() {
        let mut w = World::lab_levels(7);
        let mut b = Bot::new(true);
        b.walk = vec![false; w.floor.tiles.len()];
        w.lab_stand(12.5, 3.5);
        assert!(b.straight(&w, (16.5, 3.5)), "along the gallery");
        assert!(!b.straight(&w, (12.5, 7.5)), "down off it");
        w.lab_stand(12.5, 7.5);
        assert!(!b.straight(&w, (12.5, 3.5)), "nor up onto it");
    }
}
