//! What draws whom, when nobody is looking. Every small life down there wants something that lies, runs, grows or walks, and
//! goes to it by the one rule here; what it wants is a row of `APPETITES`, and nothing else says so. What is eaten is still
//! somewhere: a creature keeps the grains it took (`Mob::maw`) until it lets them fall, or is made to.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Cut, Grain, Mind};
use crate::map::*;
use crate::nav::clear;
use crate::state::*;
use crate::tuning::DT;
use crate::tuning::appetite::*;
use gem_matter::Stuff;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Food { /// Loose grains of it.
    Lying(Stuff), /// A pool of it.
    Pooled(Stuff), /// It, where it grows.
    Growing(Stuff), Beast(MobKind) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does { Eats, Hunts, /// To the nest of whoever steals down there, if there is one.
    Carries }
#[derive(Clone, Copy, Debug)]
pub struct Appetite { pub who: MobKind, pub food: Food, pub does: Does, /// From how far off, and how fast it goes there.
    pub sees: f32, pub fast: f32 }
const fn row(who: MobKind, food: Food, does: Does, sees: f32, fast: f32) -> Appetite { Appetite { who, food, does, sees, fast } }

/// Who wants what. Of two things in sight it goes to the nearer.
pub const APPETITES: [Appetite; 15] = {
    use Does::*;
    use Food::*;
    use MobKind::*;
    [
        row(Rat, Lying(Stuff::Flesh), Eats, 7., 2.4),
        row(Rat, Lying(Stuff::Bone), Eats, 5., 2.2),
        row(Rat, Pooled(Stuff::Tallow), Eats, 7., 2.4),
        row(Rat, Pooled(Stuff::Blood), Eats, 5., 2.2),
        row(Rat, Lying(Stuff::Iron), Carries, 4., 2.),
        row(Stoat, Beast(Rat), Hunts, 9., 5.7),
        row(Stoat, Beast(Louse), Hunts, 5., 5.),
        row(Stoat, Lying(Stuff::Flesh), Eats, 3., 2.),
        row(Louse, Growing(Stuff::Fungus), Eats, 8., 1.3),
        row(Louse, Growing(Stuff::Creeper), Eats, 6., 1.1),
        row(Olm, Beast(Rat), Hunts, 8., 4.6),
        row(Olm, Beast(Louse), Hunts, 8., 4.6),
        row(Olm, Beast(Stoat), Hunts, 8., 4.6),
        row(Chiton, Lying(Stuff::Stone), Eats, 5., 0.9),
        row(Chiton, Growing(Stuff::Fungus), Eats, 5., 0.9),
    ]
};
/// Whether one of these is food to the other.
pub fn hunts(who: MobKind, whom: MobKind) -> bool { APPETITES.iter().any(|a| a.who == who && a.food == Food::Beast(whom)) }

/// Whether it is one of those with an appetite, and so too light and too wary to set anything off. A toad only wants its pool.
pub fn small(who: MobKind) -> bool { who == MobKind::Toad || APPETITES.iter().any(|a| a.who == who) }

/// What one of them has set its mind on: a row, where, and who, if it is somebody.
#[derive(Clone, Copy, Debug)]
pub struct Want { pub row: usize, pub x: f32, pub y: f32, pub(crate) id: u32, since: f32 }
crate::pack::pack!(Want { row, x, y, id, since });

/// How each kind of small life takes to being come upon: from how near it runs, how fast, and how fast it goes about.
pub(crate) struct Nerve { near: f32, runs: f32, ambles: f32 }
fn nerve(k: MobKind) -> Nerve {
    match k { MobKind::Louse => Nerve { near: 2.8, runs: 3.4, ambles: 0.7 }, MobKind::Stoat => Nerve { near: 3.2, runs: 6., ambles: 2. },
        MobKind::Olm => Nerve { near: 0., runs: 5.2, ambles: 1.2 }, MobKind::Chiton => Nerve { near: 1.6, runs: 1.2, ambles: 0.5 }, _ => Nerve { near: 2.4, runs: 5.4, ambles: 1.6 } }
}

impl World {
    /// The mind of anything small: it runs from the player and from what would eat it, goes to what it wants, and else potters.
    pub(crate) fn small_life(&mut self, m: &mut Mob) {
        if m.mode == Mode::Stagger { if m.t > m.timer { m.set(Mode::Wander); m.timer = 0.; } return; }
        let n = nerve(m.kind);
        if m.fed > 0. { m.fed = (m.fed - DT / GLOW_LASTS).larger(0.); }
        if !m.maw.is_empty() && self.time > m.wits.full_until { self.appetite_drops(m); }
        let (d, _) = self.to_player(m);
        if m.mode != Mode::Flee && d < n.near && self.player.moving { m.set(Mode::Flee); if m.kind == MobKind::Rat { self.emit(Ev::RatSqueak, m.x, m.y, 0.); } }
        if m.mode == Mode::Flee {
            // Panic runs it over whatever is in the way, which is useful to anyone watching the floor.
            if !self.runs_from_player(m, n.runs) || m.t > 2.5 { m.set(Mode::Wander); m.timer = 0.; m.wits.want = None; }
            return;
        }
        // Somebody with teeth.
        let teeth = self.sim.folk.iter().filter(|f| hunts(f.kind, m.kind)).map(|f| ((f.x - m.x).hypotenuse(f.y - m.y), f.x, f.y)).filter(|f| f.0 < PREY_FEELS).min_by(|a, b| a.0.against(&b.0));
        if let Some((d, x, y)) = teeth.filter(|t| clear(&self.floor, m.x, m.y, t.1, t.2, false)) {
            m.wits.want = None;
            let a = (m.y - y).arctangent2(m.x - x);
            let (px, py) = (m.x, m.y);
            self.go(m, (m.x + a.cosine(), m.y + a.sine()), n.runs, 0.18);
            // Against a wall, along it.
            if (m.x - px).hypotenuse(m.y - py) < n.runs * DT * 0.3 { let side = if m.id.is_multiple_of(2) { 1.4 } else { -1.4 }; self.go(m, (m.x + (a + side).cosine(), m.y + (a + side).sine()), n.runs, 0.18); }
            if d < PREY_FEELS && self.time > m.wits.squeals_at { m.wits.squeals_at = self.time + 2.; self.emit(Ev::RatSqueak, m.x, m.y, 0.); }
            return;
        }
        if !self.appetite(m) { self.amble(m, n.ambles, 0.18); }
    }

    /// The one rule. False when it wants nothing, or nothing it can see.
    fn appetite(&mut self, m: &mut Mob) -> bool {
        // Where nobody has been it is all as it was left.
        if self.kept(m.x, m.y) { return false; }
        let full = m.maw.len() >= MAW;
        if full || !m.maw.is_empty() && m.wits.want.is_none() {
            if m.maw.iter().any(|g| APPETITES.iter().any(|a| a.who == m.kind && a.does == Does::Carries && a.food == Food::Lying(g.stuff))) && self.appetite_hoards(m) { return true; }
            if full { return false; }
        }
        if self.time >= m.wits.hungry_at { m.wits.hungry_at = self.time + LOOKS_EVERY + (m.id % 7) as f32 * 0.05; let was = m.wits.want; m.wits.want = self.appetite_finds(m).map(|w| Want { since: was.filter(|o| o.row == w.row && o.id == w.id).map_or(self.time, |o| o.since), ..w }); }
        let Some(mut w) = m.wits.want else { return false };
        let a = APPETITES[w.row];
        if let Food::Beast(_) = a.food { match self.sim.folk.iter().find(|f| f.id == w.id) { Some(f) => (w.x, w.y) = (f.x, f.y), None => { m.wits.want = None; return false; } } }
        m.wits.want = Some(w);
        // It cannot get there, or has been at it long enough.
        if self.time - w.since > TRIES { (m.wits.want, m.wits.hungry_at) = (None, self.time + RESTS); return false; }
        if (w.x - m.x).hypotenuse(w.y - m.y) > REACH { self.go(m, (w.x, w.y), a.fast, 0.18); return true; }
        m.face = (w.y - m.y).arctangent2(w.x - m.x);
        if self.time < m.wits.bites_at { return true; }
        m.wits.bites_at = self.time + BITES_EVERY;
        if !self.appetite_bites(m, a, w) { m.wits.want = None; }
        self.poison_meal(m, w.x, w.y);
        true
    }

    /// The nearest thing in sight that it wants.
    fn appetite_finds(&self, m: &Mob) -> Option<Want> {
        let mut best: Option<(f32, Want)> = None;
        for (row, a) in APPETITES.iter().enumerate().filter(|(_, a)| a.who == m.kind) {
            if a.does == Does::Hunts && !m.maw.is_empty() { continue; }
            let mut near = (a.sees, None);
            let mut ask = |x: f32, y: f32, id: u32| { let d = (x - m.x).hypotenuse(y - m.y); if d < near.0 && self.floor.room_of(x, y) == m.room { near = (d, Some((x, y, id))); } };
            match a.food {
                Food::Lying(s) => for g in self.grains.iter().filter(|g| edible(g, s)) { ask(g.x, g.y, 0); },
                Food::Pooled(s) => for c in self.pools.cells.iter().filter(|c| c.stuff == s) { let (x, y) = self.pools.spot(c.at); ask(x, y, 0); },
                Food::Growing(s) => for c in self.growth.cells.iter().filter(|c| c.stuff == s && c.deep > LEAVES) { let (x, y) = self.growth.spot(c.at); ask(x, y, 0); },
                Food::Beast(k) => for f in self.sim.folk.iter().filter(|f| f.kind == k) { ask(f.x, f.y, f.id); },
            }
            if let (d, Some((x, y, id))) = near && best.is_none_or(|b| d < b.0) && clear(&self.floor, m.x, m.y, x, y, false) && !self.dreads(m, x, y) { best = Some((d, Want { row, x, y, id, since: 0. })); }
        }
        best.map(|b| b.1)
    }

    /// One mouthful. False when there was nothing there after all.
    fn appetite_bites(&mut self, m: &mut Mob, a: Appetite, w: Want) -> bool {
        match a.food {
            Food::Lying(s) => {
                let had = m.maw.len();
                let mut k = 0;
                while k < self.grains.len() && m.maw.len() < MAW && m.maw.len() - had < MOUTHFUL {
                    let g = self.grains[k];
                    if edible(&g, s) && (g.x - m.x).hypotenuse(g.y - m.y) < REACH + 0.2 { self.grain_out(k); m.maw.push(g); } else { k += 1; }
                }
                if m.maw.len() > had { m.wits.full_until = self.time + KEEPS; }
                if m.maw.len() > had { self.codex_fed(m, w.row); }
                m.maw.len() > had
            }
            Food::Pooled(s) => {
                let Some((_, deep)) = self.pools.at(w.x, w.y).filter(|p| p.0 == s) else { return false };
                self.pools.lift(self.pools.cell(w.x, w.y), LAPS.smaller(deep));
                self.codex_fed(m, w.row);
                true
            }
            Food::Growing(s) => {
                let Some((_, deep)) = self.growth.at(w.x, w.y).filter(|p| p.0 == s) else { return false };
                self.growth.lift(self.growth.cell(w.x, w.y), GRAZES.smaller(deep));
                self.codex_fed(m, w.row);
                // What shone goes on shining, inside it.
                if s.row().grows.is_some_and(|g| g.light > 0) { m.fed = (m.fed + GRAZES * 0.5).smaller(1.); }
                deep > LEAVES + GRAZES
            }
            Food::Beast(_) => { self.codex_fed(m, w.row); self.sim.bitten.push((w.id, m.face, m.id)); m.wits.hungry_at = self.time + 0.4; false }
        }
    }
    /// Goes to the nest with it, if there is a nest and a way there.
    fn appetite_hoards(&mut self, m: &mut Mob) -> bool {
        let Some(t) = self.floor.things.iter().find(|t| t.kind == ThingKind::Nest && !t.gone).map(|t| (t.x, t.y)) else { return false };
        if (t.0 - m.x).hypotenuse(t.1 - m.y) < 0.9 { self.appetite_drops(m); m.wits.hungry_at = self.time + RESTS; return true; }
        m.wits.full_until = self.time + KEEPS;
        self.appetite_to_nest(m, t, 2.6)
    }
    /// Lets fall all it has. Not one grain of it is lost.
    pub(crate) fn appetite_drops(&mut self, m: &mut Mob) {
        for (k, g) in std::mem::take(&mut m.maw).into_iter().enumerate() {
            let a = k as f32 * 2.4;
            self.free(Grain::new(m.x, m.y, m.h + 0.12, (a.cosine() * 0.5, a.sine() * 0.5, 0.7), g.rgb, g.stuff, Mind::Fly).worthy(g.worth));
        }
    }
    /// Those that were caught, once everybody has had their turn. It is nobody's deed.
    pub(crate) fn appetite_ends(&mut self, mobs: &mut [Mob]) {
        for (id, a, by) in std::mem::take(&mut self.sim.bitten) {
            let Some(m) = mobs.iter_mut().find(|m| m.id == id && m.fightable()) else { continue };
            let foul = m.poison_drawn();
            self.sim.wild = true;
            self.emit(Ev::RatSqueak, m.x, m.y, 1.);
            self.wound(m, 1, a, 0.1, Cut::None);
            self.sim.wild = false;
            if let Some(m) = mobs.iter_mut().find(|m| m.id == by) { self.poison_mob(m, foul); }
        }
    }

    /// Those the dungeon keeps besides the ones the floor was drawn with: grazers where it shines, and one that hunts.
    pub(crate) fn appetite_people(&mut self) {
        let start = self.floor.start;
        let far = |x: f32, y: f32| (x - start.0).hypotenuse(y - start.1) > 7.;
        let mut rooms: Vec<i32> = vec![];
        for (x, y, _) in self.sim.glows.clone() {
            let r = self.floor.room_of(x, y);
            if rooms.len() >= LICE || r < 0 || rooms.contains(&r) || !far(x, y) { continue; }
            rooms.push(r);
            let n = if self.floor.made_of(r as usize) == Some(crate::made::Made::Rot) { 2 } else { 1 };
            for k in 0..n { let a = k as f32 * 2.1; let (x, y) = self.free_near(x + a.cosine(), y + a.sine()); self.spawn(MobKind::Louse, x, y); }
        }
        // In the rot they are all at it already.
        let rot = self.floor.made.iter().find(|m| m.what == crate::made::Made::Rot).map(|m| m.lies[0]);
        if let Some(l) = rot {
            for k in 0..60 {
                let (a, d) = (k as f32 * 2.4, 0.1 * (k as f32).sqrt());
                let (x, y) = self.free_near(l.x, l.y);
                let g = Grain::new(x + a.cosine() * d * 0.6, y + a.sine() * d * 0.6, 0.1, (0., 0., 0.), if k % 3 == 0 { [176, 109, 76] } else { [187, 166, 127] }, if k % 3 == 0 { Stuff::Flesh } else { Stuff::Bone }, Mind::Fly);
                self.free(g.worthy(ROT_WORTH / 60.));
            }
            for k in 0..2 { let a = k as f32 * TAU / 3. + 1.; let (x, y) = self.free_near(l.x + a.cosine() * 2., l.y + a.sine() * 2.); self.spawn(MobKind::Rat, x, y); }
        }
        // One hunter to a floor, and only where there is enough for it.
        let prey: Vec<(f32, f32)> = self.mobs.iter().filter(|m| m.kind == MobKind::Rat && far(m.x, m.y)).map(|m| (m.x, m.y)).collect();
        if prey.len() >= PREY_ENOUGH { let at = rot.map_or(prey[prey.len() / 2], |l| (l.x, l.y)); let (x, y) = self.free_near(at.0 + 3., at.1); self.spawn(MobKind::Stoat, x, y); }
    }
}
/// A grain that somebody may carry off: it is of a creature, no more the Warden's than anybody's, and the lamp is not on it.
fn edible(g: &Grain, s: Stuff) -> bool { g.stuff == s && g.worth > 0. && !g.iron && !g.pinned && g.heat < 0.5 && matches!(g.mind, Mind::Lie | Mind::Creep) }
