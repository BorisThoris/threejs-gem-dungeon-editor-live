//! The Crown Warden, the last of all. It is a fire in a cage, with five plates on straps over that, and what it does follows
//! from which of them it still has. Its shoulders carry its arms, and with an arm it sweeps the far side of the room; without
//! either it tears itself loose, puts its head down and comes. Under the breast is the fire, and with nothing in front of it
//! that spills. Its eyes are in the crown, and without that it goes by what it hears.
//!
//! Most of its strength is not in it. Slag runs from the forge to its feet, and for as long as that arrives its plates are hot
//! and mend and its blows come quickly; every brazier that burns helps. Hot iron that comes into water is brittle, and a
//! pillar it runs into comes down on it.
//!
//! It is a creature like the others as far as its body goes: blows, heat and water reach it by the same ways (`Mob::wound`,
//! `World::carve`, `heat`). `World::boss` is what is told about it, and the beat it keeps; its health is the creature's.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Deed;
use crate::ether::{Blow, Body, Cut, Grain, Skin};
use crate::lost::Lost;
use crate::map::*;
use crate::minds::Move;
use crate::nav;
use crate::sim::angle_gap;
use crate::state::*;
use crate::tuning::{crown::*, wet::CELLS, *};
use crate::tuning::flow::CRUST;
use gem_matter::{Can, Figure, Part, Stuff, V, Zone, anatomy, bank::{ALIGHT, sears}, plan};
use std::f32::consts::{PI, TAU};

/// What the Crown has in mind.
#[derive(Clone, Debug, Default)]
pub struct Crown {
    /// The blow that is coming: `Blow` at all that is near it, `Rake` at all that is not, `Ram` along `to`.
    pub by: Move, pub to: f32,
    /// How well its fire is fed, 0 to 1.
    pub fed: f32,
    /// How many cells of the channel the slag has come along, and the cell at which it was stopped for good.
    pub runs: usize, pub dam: Option<usize>,
    /// Where its hearth is; how far it has run, while it runs, and whether it has met anybody; slag still to be thrown.
    home: (f32, f32), went: Option<f32>, met: bool, spills: f32,
    /// The plates it is known to have lost.
    lost: [bool; Zone::COUNT],
    /// For how long it has been dead. A negative value means nobody was here to receive the reward.
    down: f32,
}
crate::pack::pack!(Crown { by, to, fed, runs, dam, home, went, met, spills, lost, down });
impl Crown {
    pub(crate) fn sane(&self, on: impl Fn(f32, f32) -> bool) -> bool { on(self.home.0, self.home.1) && self.runs < 1 << 20 }
    pub(crate) fn at(x: f32, y: f32) -> Crown { Crown { home: (x, y), ..Default::default() } }
    /// It is on its way with its head down.
    pub fn running(&self) -> bool { self.went.is_some() }
}
const ARMS: [Zone; 2] = [Zone::ArmL, Zone::ArmR];

/// What comes away with a plate of a `bulky` one that hangs by too little: all of it, and the arm it carried.
pub(crate) fn unhung(f: Figure, b: &Body, off: &mut Vec<(usize, bool)>) {
    let holds = 1. - anatomy(f).straps;
    let gone = Zone::ALL.map(|z| b.cover(z) < holds);
    for (i, k) in plan(f).slots.iter().enumerate() { if b.skin[i].held && gone[k.over as usize] && (k.worn || ARMS.contains(&k.zone)) { off.push((i, false)); } }
}

impl Mob {
    /// How far from its middle it can be touched.
    pub fn girth(&self) -> f32 { if self.kind == MobKind::Crown { GIRTH } else { 0.35 } }
    /// What the Crown is doing, for its blueprint: each of its blows has a pose of its own.
    pub(crate) fn reigns(&self) -> Option<(gem_matter::Act, f32)> {
        use gem_matter::{Act, strike};
        if self.kind != MobKind::Crown { return None; }
        let act = match self.wits.by { Move::Rake => Act::Cast, Move::Ram => Act::Dive, _ => Act::Attack };
        let hit = strike(Figure::Crown);
        match self.mode {
            Mode::Windup => Some((act, (self.t / self.tells()).smaller(1.) * hit * 0.96)),
            Mode::Attack => Some((act, hit + (1. - hit) * (self.t / RECOVERS).smaller(1.))),
            _ => None,
        }
    }
    /// How long the blow it is at is drawn back for: with one arm a sweep is slower to raise.
    pub(crate) fn tells(&self) -> f32 { match self.wits.by { Move::Rake => BOSS_WARNING * (1. + ONE_ARM * (1. - self.can(Can::Claw))), Move::Ram => RAM_TELL, _ => BOSS_WARNING } }
    /// Slag runs to its feet, and is in all of it.
    pub(crate) fn stoked(&self) -> bool { self.kind == MobKind::Crown && self.flag }
}

impl World {
    // ------------------------------------------------------------ its body
    /// Plates that have come away whole stay what they were, each on its own way to the floor.
    pub(crate) fn crown_sheds(&mut self, f: Figure, b: &Body, owner: u32, off: &mut Vec<(usize, bool)>, spots: &[V], blow: &Blow) {
        let p = plan(f);
        for z in Zone::ALL {
            let mine = |i: usize, hit: bool| !hit && p.slots[i].over == z && (p.slots[i].worn || ARMS.contains(&p.slots[i].zone));
            let (sum, n) = off.iter().filter(|(i, a)| mine(*i, *a)).fold((V::default(), 0), |s, (i, _)| (s.0 + spots[*i], s.1 + 1));
            if n < WHOLE { continue; }
            let mut body = Body::of(f, false, 0);
            off.retain(|(i, a)| { let mine = mine(*i, *a); if mine { body.put(p, *i, b.skin[*i]); body.inherits(b, *i); } !mine });
            let mid = sum * (1. / n as f32);
            let to = self.within(blow.at.0, blow.at.1);
            let at = self.home(mid.0, mid.1, mid.2, to);
            let shift = V(at.0 - mid.0, at.1 - mid.1, 0.);
            let parts = self.sim.pose.iter().map(|p| Part { at: p.at + shift, turn: p.turn }).collect();
            let id = self.sim.next_id;
            self.sim.next_id += 1;
            // Away from its middle, whatever struck it.
            let (dx, dy) = (mid.0 - blow.at.0, mid.1 - blow.at.1);
            let k = 1. / dx.hypotenuse(dy).larger(0.3);
            let rng = self.rng();
            let (v, spin) = (V(dx * k * rng.between(1.4, 2.4), dy * k * rng.between(1.4, 2.4), rng.between(1., 2.2)), V(rng.between(-3., 3.), rng.between(-3., 3.), rng.between(-2., 2.)));
            self.lost.push(Lost { id, figure: f, body, parts, at: mid + shift, v, spin, rests: false, t: 0., owner, suit: None, shard: None, wear: None, limp: None });
        }
    }
    /// Its feet are in something, as `is` has it: they reach further out than its middle.
    fn crown_stands(&self, m: &Mob, is: impl Fn(f32, f32) -> bool) -> bool { (0..16).any(|k| { let (s, c) = (k as f32 / 16. * TAU).sine_cosine(); [FOOT, FOOT - 0.3].iter().any(|r| is(m.x + c * r, m.y + s * r)) }) }
    pub(crate) fn crown_wet(&self, m: &Mob) -> bool { m.kind == MobKind::Crown && !self.pools.cells.is_empty() && self.crown_stands(m, |x, y| self.soaked_at(x, y)) }
    /// A bomb at its feet.
    pub(crate) fn crown_blasted(&mut self, x: f32, y: f32, reach: f32) {
        self.crown_struck(|m| (m.x - x).hypotenuse(m.y - y) < reach + 0.8, BLASTED, |m| { let d = V(m.x - x, m.y - y, 1.8); Cut::Ball { eye: V(x, y, 0.1), dir: d * (1. / d.len()) } });
    }
    /// The roof on its head.
    pub(crate) fn crown_buried(&mut self, m: &mut Mob) { let a = m.face; self.wound(m, BURIED, a, 0., Cut::Ball { eye: V(m.x, m.y, 6.), dir: V(0., 0., -1.) }); }
    fn crown_struck(&mut self, near: impl Fn(&Mob) -> bool, damage: i32, cut: impl Fn(&Mob) -> Cut) {
        let mut mobs = std::mem::take(&mut self.mobs);
        for m in mobs.iter_mut().filter(|m| m.kind == MobKind::Crown && m.mode != Mode::Dead && near(m)) { let (a, c) = (m.face, cut(m)); self.wound(m, damage, a, 0., c); }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
    }
    /// It is down, and that was the last of them.
    pub(crate) fn crown_falls(&mut self, x: f32, y: f32) {
        self.arena = None;
        self.emit(Ev::BossDead, x, y, 0.);
        if self.sim.nobody {
            if let Some(b) = &mut self.boss { (b.hp, b.warning, b.progress, b.crown.down) = (0, false, 0., -DT); }
        } else {
            self.crown_reward();
        }
    }

    fn crown_reward(&mut self) {
        // Nothing takes back what has been won while it comes down.
        self.each(|w| { w.player.safe_until = w.player.safe_until.larger(w.time + FALLS + GAPES + 1.); });
        self.player.gems += BOSS_REWARD;
        self.stats.taken += BOSS_REWARD;
        self.deed(Deed::Crowned);
    }

    // ------------------------------------------------------------ what it lives on
    /// The channel from the forge to its hearth, a cell at a time.
    fn crown_course(&self, home: (f32, f32)) -> Option<(usize, impl Fn(usize) -> (f32, f32) + use<>)> {
        let i = self.floor.things.iter().position(|t| t.kind == ThingKind::Forge && !t.gone)?;
        let t = &self.floor.things[i];
        let (dx, dy) = (home.0 - t.x, home.1 - t.y);
        let d = dx.hypotenuse(dy);
        let (ux, uy, x, y) = (dx / d, dy / d, t.x + dx / d * MOUTH, t.y + dy / d * MOUTH);
        let n = ((d - MOUTH - FOOT + 0.4) * CELLS as f32).larger(1.) as usize;
        Some((n, move |k| { let far = (k as f32 + 0.5) / CELLS as f32; (x + ux * far, y + uy * far) }))
    }
    /// Slag goes along the channel, each cell from the one before. Where that meets water it sets, and nothing gets past it.
    fn crown_channel(&mut self, c: &mut Crown) {
        let Some((n, at)) = self.crown_course(c.home) else { return };
        let wet = |w: &World, (x, y): (f32, f32)| [(0., 0.), (0.25, 0.), (-0.25, 0.), (0., 0.25), (0., -0.25)].iter().any(|o| w.pools.at(x + o.0, y + o.1).is_some_and(|(s, d)| crate::wet::douses(s) && d > 0.1));
        c.runs = (c.runs + 1).smaller(c.dam.unwrap_or(n));
        for k in 0..c.runs {
            let (x, y) = at(k);
            // Water that is all spent on it leaves the crust, and that is as good a dam.
            if wet(self, (x, y)) || self.pools.at(x, y).is_some_and(|(s, d)| s == CRUST && d > 0.1) {
                (c.dam, c.runs) = (Some(k), k);
                self.steam(x, y);
                self.floor.add_thing(ThingKind::Rubble, x, y, 0);
                return self.say("The channel sets hard. Nothing more is coming down it.");
            }
            let deep = self.pools.at(x, y).filter(|(s, _)| sears(*s)).map_or(0., |p| p.1);
            if deep < 0.8 { self.pour(Stuff::Slag, x, y, 1. - deep); }
        }
    }
    /// What reaches its fire: the slag first of all, and what burns about the room.
    fn crown_draws(&mut self, c: &mut Crown, m: &mut Mob) {
        let runs = self.crown_course(c.home).is_some_and(|(n, _)| c.dam.is_none() && c.runs >= n);
        m.flag = runs && self.crown_stands(m, |x, y| self.pools.at(x, y).is_some_and(|(s, _)| sears(s)));
        let lit = self.floor.things.iter().filter(|t| t.kind == ThingKind::Brazier && t.on && !t.gone).count();
        c.fed = (m.flag as u8 as f32 * FROM_FORGE + lit as f32 * FROM_BRAZIER).smaller(1.);
    }
    /// Iron from its feet up closes the holes in what it still wears. A plate that is off is off.
    fn crown_mends(&mut self, m: &mut Mob) {
        if m.body.worn == m.body.clad { return; }
        let p = plan(m.figure());
        let n = p.slots.len();
        let start = self.rng().int(0, n as i32 - 1) as usize;
        let holes: Vec<usize> = (0..n.min(1200)).map(|k| (start + k * 7919) % n).filter(|&i| { let s = &p.slots[i]; s.worn && !m.body.skin[i].held && m.body.cover(s.over) > 0. && p.near[i].iter().any(|j| m.body.skin.get(*j as usize).is_some_and(|o| o.held)) }).take(MENDS).collect();
        for i in holes { let s = &p.slots[i]; m.body.put(p, i, Skin { rgb: s.rgb, stuff: s.stuff, held: true, heat: ALIGHT - 10, glow: s.glow, frail: 0, worth: 0. }); }
    }

    // ------------------------------------------------------------ what it does
    /// It strikes on a beat, and the floor says first where.
    pub(crate) fn boss(&mut self) {
        // Drawn at every step, boss or none: the rest of a run is dealt from the same stream.
        let even = self.rng().chance(0.5);
        let Some(mut b) = self.boss.take() else { return };
        if self.sim.nobody {
            if let Some(m) = self.mobs.iter().find(|m| m.kind == MobKind::Crown) {
                (b.hp, b.max, b.x, b.y) = (m.hp, m.max_hp, m.x, m.y);
            }
            self.boss = Some(b);
            return;
        }
        let mut mobs = std::mem::take(&mut self.mobs);
        if let Some(m) = mobs.iter_mut().find(|m| m.kind == MobKind::Crown && m.mode != Mode::Dead) {
            self.turns_to_quarry(m);
            let beat = self.sim.beat;
            if beat.is_multiple_of(RUNS_EVERY) { self.crown_channel(&mut b.crown); }
            self.crown_draws(&mut b.crown, m);
            if m.stoked() && beat.is_multiple_of(MENDS_EVERY) && !m.body.skin.is_empty() { self.crown_mends(m); }
            self.crown_misses(&mut b, m);
            self.crown_blazes(m);
            self.crown_spills(&mut b.crown, m);
            self.crown_acts(&mut b, m, even);
            m.wits.by = b.crown.by;
            (b.hp, b.max, b.x, b.y) = (m.hp, m.max_hp, m.x, m.y);
            // There is somebody standing there: walk round them.
            self.each(|w| {
                let (dx, dy) = (w.player.x - m.x, w.player.y - m.y);
                let d = dx.hypotenuse(dy);
                if d < STANDS && d > 0.01 {
                    // What runs throws them to the side.
                    let k = (STANDS - d) / d;
                    let (mut px, mut py) = (dx * k, dy * k);
                    if b.crown.running() { let (s, c) = b.crown.to.sine_cosine(); let side = if dy * c - dx * s < 0. { -1. } else { 1. }; (px, py) = (-s * side * THROWN * DT, c * side * THROWN * DT); }
                    (w.player.x, w.player.y, _) = nav::slide(&w.floor, w.player.x, w.player.y, px, py, PLAYER_R, &w.sim.walk);
                }
            });
        } else {
            if b.crown.down < 0. {
                if !self.sim.wild { self.stats.kills += 1; }
                self.crown_reward();
                b.crown.down = 0.;
            }
            // It comes down, and that is seen, and then it is won.
            (b.hp, b.warning, b.crown.down) = (0, false, b.crown.down + DT);
        }
        mobs.append(&mut self.mobs);
        self.mobs = mobs;
        // Once it lies, what it stood on goes.
        if b.crown.down > FALLS && b.crown.down - DT <= FALLS { self.gap_opens(b.x, b.y); }
        if b.crown.down > FALLS + GAPES { self.win(); } else { self.boss = Some(b); }
    }

    /// A plate has gone since it was last looked at. It feels that, and so does the player.
    fn crown_misses(&mut self, b: &mut Boss, m: &mut Mob) {
        if m.body.skin.is_empty() { return; }
        for z in Zone::ALL {
            if b.crown.lost[z as usize] || m.body.cover(z) > 0. { continue; }
            b.crown.lost[z as usize] = true;
            self.emit(Ev::CrownLoses, m.x, m.y, z as usize as f32);
            self.say(match z {
                Zone::ArmL | Zone::ArmR if m.can(Can::Claw) > 0. => "The shoulder goes, and the arm with it. It has another.",
                Zone::ArmL | Zone::ArmR => "Both arms are off. It tears itself loose from the floor.",
                Zone::Heart => "The breastplate is off. That is a fire in there, and it is running out.",
                Zone::Head => "The crown is off, and its eyes were in it. It comes feeling for you: keep moving.",
                _ => "The plates come off its back.",
            });
            self.crown_reels(b, m, FLINCHES);
        }
    }
    /// Whatever it was at, it is not at it any more.
    fn crown_reels(&mut self, b: &mut Boss, m: &mut Mob, long: f32) {
        (b.warning, b.progress, b.crown.went, self.sim.beat_t) = (false, 0., None, 0.);
        m.reel(long);
    }
    /// Its fire has nothing in front of it, and is fed: it stands out of it in two arms, and goes round.
    fn crown_blazes(&mut self, m: &Mob) {
        let want = m.stoked() && m.body.cover(Zone::Heart) <= 0. && !m.body.skin.is_empty();
        let time = self.time;
        match &mut self.arena {
            None if want => { self.arena = Some(Arena { x: m.x, y: m.y, from: time + ARENA_WINDUP, until: f32::MAX, angle: m.face + PI / 2., arms: 2, inner: 1.2, outer: BLAZES, room: self.player.room }); self.emit(Ev::ArenaStart, m.x, m.y, 1.); }
            Some(a) if want => (a.x, a.y) = (m.x, m.y),
            Some(a) if a.until == f32::MAX => { a.until = time; self.emit(Ev::ArenaEnd, m.x, m.y, 0.); }
            _ => {}
        }
    }
    /// Slag slops out of it, in front.
    fn crown_spills(&mut self, c: &mut Crown, m: &Mob) {
        if c.spills <= 0. { return; }
        c.spills -= THROWS as f32;
        let (rgb, to) = (Stuff::Slag.row().flow.map_or([0; 3], |f| f.rgb), self.within(m.x, m.y));
        for _ in 0..THROWS {
            let (a, v, up) = { let r = self.rng(); (m.face + r.between(-0.3, 0.3), r.between(2.4, 3.8), r.between(0.6, 1.4)) };
            let (x, y) = self.home(m.x + a.cosine() * 0.5, m.y + a.sine() * 0.5, 1.6, to);
            self.free(Grain::dust(x, y, 1.6, (a.cosine() * v, a.sine() * v, up), Stuff::Slag, rgb));
        }
    }

    fn crown_acts(&mut self, b: &mut Boss, m: &mut Mob, even: bool) {
        if m.mode == Mode::Stagger { if m.t > m.timer { m.set(Mode::Idle); } return; }
        if b.crown.running() { return self.crown_runs(b, m); }
        self.sim.beat_t += DT;
        let t = self.sim.beat_t;
        if m.mode == Mode::Attack && m.t > RECOVERS { m.set(Mode::Idle); }
        // Whoever cannot see goes by the last thing it heard, and if it hears nothing it leaves its hearth and searches.
        if !m.blind() { m.wits.gropes.knew = Some((self.player.x, self.player.y)); }
        else if m.mode == Mode::Idle && !b.warning && m.wits.heard.is_none() { self.searches(m, DRAGS, RAM_WIDE); }
        let at = if m.blind() { m.wits.heard } else { Some((self.player.x, self.player.y)) };
        let turns = |m: &mut Mob, k: f32| if let Some(at) = at { let gap = ((at.1 - m.y).arctangent2(at.0 - m.x) - m.face + PI).rem_euclid(TAU) - PI; m.face += gap * k; };
        if !b.warning {
            if m.mode == Mode::Idle { turns(m, 0.15); if !m.blind() { self.crown_goes_home(b, m); } }
            let period = SLOWEST + (QUICKEST - SLOWEST) * b.crown.fed;
            let Some(at) = at.filter(|_| t > period - BOSS_WARNING) else { return };
            self.crown_chooses(b, m, at, even);
            return;
        }
        // It holds on to whoever it is after for the first half, and then it is settled where it goes.
        if b.crown.by == Move::Ram && b.progress < 0.5 { turns(m, 0.2); b.crown.to = m.face; }
        b.progress = (t / m.tells()).smaller(1.);
        if b.progress < 1. { return; }
        (b.warning, b.progress) = (false, 0.);
        b.beat += 1;
        self.sim.beat_t = 0.;
        m.set(Mode::Attack);
        if m.body.cover(Zone::Heart) <= 0. && !m.body.skin.is_empty() { b.crown.spills = SPILLS; }
        if b.crown.by == Move::Ram { (b.crown.went, b.crown.met) = (Some(0.), false); self.emit(Ev::CrownReels, m.x, m.y, 0.); return; }
        self.emit(Ev::BossStrike, m.x, m.y, b.outer as u8 as f32);
        self.each(|w| { if ((w.player.x - m.x).hypotenuse(w.player.y - m.y) > b.radius) == b.outer { w.struck("the Crown Warden", m.x, m.y, if b.crown.by == Move::Rake { m.strikes() } else { crate::wounds::Strike::QUAKE }); } });
    }
    /// Which blow comes next, against somebody at a place.
    fn crown_chooses(&mut self, b: &mut Boss, m: &mut Mob, at: (f32, f32), even: bool) {
        let (d, armed) = ((at.0 - m.x).hypotenuse(at.1 - m.y), m.can(Can::Claw) > 0.);
        let seldom = self.rng().chance(RAMS_NEAR);
        let far = if m.blind() { d > if armed { b.radius } else { RAM_FROM } } else if armed {
            // Never the same side three times running.
            let far = if self.sim.same_side >= 2 { !b.outer } else { even };
            self.sim.same_side = if far == b.outer { self.sim.same_side + 1 } else { 1 };
            far
        } else { d > RAM_FROM || seldom };
        b.crown.by = match (far, armed) { (false, _) => Move::Blow, (_, true) => Move::Rake, _ => Move::Ram };
        (b.warning, b.progress, b.outer, b.crown.to) = (true, 0., b.crown.by == Move::Rake, m.face);
        self.gropes_anew(m);
        (m.wits.by, self.sim.beat_t) = (b.crown.by, 0.);
        m.set(Mode::Windup);
        if m.blind() { let a = (at.1 - m.y).arctangent2(at.0 - m.x); (m.face, b.crown.to) = (a, a); }
        if b.crown.by == Move::Ram { self.emit(Ev::Gather, m.x, m.y, 1.); }
        self.emit(Ev::BossBeat, m.x, m.y, b.outer as u8 as f32);
    }
    /// Loose from the floor, it goes back to where the slag comes, if any does.
    fn crown_goes_home(&mut self, b: &Boss, m: &mut Mob) {
        let (dx, dy) = (b.crown.home.0 - m.x, b.crown.home.1 - m.y);
        let d = dx.hypotenuse(dy);
        if d < 0.05 || b.crown.dam.is_some() { return; }
        let step = (DRAGS * DT).smaller(d) / d;
        (m.x, m.y, _) = nav::slide(&self.floor, m.x, m.y, dx * step, dy * step, RAM_WIDE, &self.sim.walk);
    }
    /// Head down, through whatever is not as heavy as it is, until something is.
    fn crown_runs(&mut self, b: &mut Boss, m: &mut Mob) {
        let (s, c) = b.crown.to.sine_cosine();
        m.face = b.crown.to;
        self.sim.beat_t = 0.;
        // What it holds its pose by stands still while it runs.
        m.t = 0.;
        let ahead = |w: &World, m: &Mob, i: usize| { let t = &w.floor.things[i]; let (dx, dy) = (t.x - m.x, t.y - m.y); let along = dx * c + dy * s; !t.gone && t.solid && along > 0. && along < RAM_WIDE + 0.6 && (dy * c - dx * s).abs() < RAM_WIDE + 0.25 };
        for i in 0..self.floor.things.len() {
            if !ahead(self, m, i) { continue; }
            if is_alight(&self.floor.things[i]) { self.spill(i, b.crown.to); }
            if is_breakable(self.floor.things[i].kind) { self.smash(i); self.rebuild(); }
        }
        let step = RAM_SPEED * DT;
        let post = (0..self.floor.things.len()).find(|i| self.floor.things[*i].kind == ThingKind::Pillar && ahead(self, m, *i));
        if post.is_some() || nav::bumps(&self.floor, m.x + c * step, m.y + s * step, RAM_WIDE, &self.sim.walk) {
            self.noise(m.x, m.y, noise::BAR, false);
            self.emit(Ev::CrownReels, m.x, m.y, 1.);
            match post {
                Some(i) => { self.undermined(i, Some((m.x, m.y))); self.give_way(i); let t = &self.floor.things[i]; let (x, y) = (t.x, t.y); self.frame_shaken(x, y, crate::tuning::frame::BLAST_FAR, crate::tuning::frame::BLAST_SHAKES) }
                None => if let Some(at) = crate::building::meets(&self.floor, m.x, m.y, b.crown.to, RAM_WIDE + 1.) { self.mar(at, 1.4, WALL_MARRED); self.rain(m.x + c * RAM_WIDE, m.y + s * RAM_WIDE, 0.6, 3., 60); },
            }
            return self.crown_reels(b, m, if post.is_some() { STUNNED } else { DAZED });
        }
        (m.x, m.y) = (m.x + c * step, m.y + s * step);
        let went = b.crown.went.unwrap_or(0.) + step;
        b.crown.went = (went < RAM_GOES).then_some(went);
        self.each(|w| {
            let (dx, dy) = (w.player.x - m.x, w.player.y - m.y);
            if !b.crown.met && dx.hypotenuse(dy) < RAM_TOUCHES && angle_gap(dy.arctangent2(dx), b.crown.to) < 1.9 { b.crown.met = true; w.struck("the Crown Warden", m.x, m.y, m.strikes()); }
        });
    }
}
