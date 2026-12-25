//! What goes on in a room that nobody is in. Looks at the world from outside, one step after another, and writes down what
//! has visibly come of it: who ate, who ran, what grew. It asks nothing of the rules and changes nothing, so it can be held
//! against any version of them. What only comes because a player is there, or stays too long, does not count.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::map::*;
use crate::state::*;
use std::collections::BTreeMap;

/// What can be seen to happen without a word from whoever it happens to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Seen { /// It has taken something in, and let it fall again.
    Eats, Drops, /// It eats what grows, or drinks what lies.
    Grazes, /// It ran for as long as it takes to mean it.
    Runs, /// It went from one room into another.
    Comes, /// It was hurt; and it died of it.
    Hurt, Dies, /// It lay down, and got up.
    Sleeps, Wakes, /// What grows has gained ground here, or lost it.
    Spreads, Withers, /// What lies on the floor has.
    Floods, Dries, Burns, /// Something that stood here does not any more.
    Breaks, /// Somebody is here who was not born on this floor's first day.
    Born }
/// One of them: what, and who, if it was somebody.
pub type Kind = (Seen, Option<MobKind>);
#[derive(Clone, Copy, Debug)]
pub struct Sight { pub at: f32, pub room: usize, pub kind: Kind }

#[derive(Clone)]
struct Was { room: i32, maw: usize, fed: f32, hp: i32, mode: Mode, x: f32, y: f32, runs: f32, born: bool }
/// How much there is of something in a room, when it was last worth a word.
#[derive(Clone, Copy, Default)]
struct Lay { grown: f32, wet: f32, fire: bool }

#[derive(Default)]
pub struct Watch { mobs: BTreeMap<u32, Was>, lay: Vec<Lay>, gone: Vec<bool>, steps: u32, pub sights: Vec<Sight> }

/// Whoever is only there on the player's account.
fn guest(k: MobKind) -> bool { matches!(k, MobKind::Warden | MobKind::Harrier | MobKind::Cutpurse | MobKind::Reaper | MobKind::Crown | MobKind::Keeper | MobKind::Sentry) }

impl Watch {
    pub fn new() -> Watch { Watch::default() }
    /// After every step.
    pub fn look(&mut self, w: &World) {
        let first = self.steps == 0;
        self.steps += 1;
        let at = w.time;
        let mut saw = |room: i32, seen: Seen, who: Option<MobKind>| if !first && room >= 0 && room != w.player.room { self.sights.push(Sight { at, room: room as usize, kind: (seen, who) }) };
        for m in w.mobs.iter().filter(|m| !m.gone && !guest(m.kind)) {
            let k = Some(m.kind);
            let Some(o) = self.mobs.get_mut(&m.id) else {
                saw(m.room, Seen::Born, k);
                self.mobs.insert(m.id, Was { room: m.room, maw: m.maw.len(), fed: m.fed, hp: m.hp, mode: m.mode, x: m.x, y: m.y, runs: 0., born: true });
                continue;
            };
            if m.maw.len() > o.maw { saw(m.room, Seen::Eats, k); }
            if m.maw.len() < o.maw { saw(m.room, Seen::Drops, k); }
            if m.fed > o.fed + 0.01 { saw(m.room, Seen::Grazes, k); }
            if m.hp < o.hp { saw(m.room, if m.mode == Mode::Dead { Seen::Dies } else { Seen::Hurt }, k); }
            if m.mode != o.mode && o.mode != Mode::Dead { match (o.mode, m.mode) { (_, Mode::Sleep) => saw(m.room, Seen::Sleeps, k), (Mode::Sleep, n) if n != Mode::Dead => saw(m.room, Seen::Wakes, k), _ => {} } }
            // A room is come into when it is stood in: passages are nobody's.
            if m.mode != Mode::Dead && m.room >= 0 && o.room != m.room { if o.room >= 0 && !o.born { saw(m.room, Seen::Comes, k); } o.room = m.room; }
            let fast = (m.x - o.x).hypotenuse(m.y - o.y) * 60. > 3.;
            let ran = o.runs;
            o.runs = if fast && m.mode != Mode::Dead { o.runs + 1. / 60. } else { 0. };
            if ran < 0.5 && o.runs >= 0.5 { saw(m.room, Seen::Runs, k); }
            (o.maw, o.fed, o.hp, o.mode, o.x, o.y, o.born) = (m.maw.len(), m.fed, m.hp, m.mode, m.x, m.y, false);
        }
        self.gone.resize(w.floor.things.len(), false);
        for (t, g) in w.floor.things.iter().zip(&mut self.gone) { if t.gone && !*g { saw(t.room as i32, Seen::Breaks, None); } *g = t.gone; }
        if self.steps % 60 != 1 { return; }
        let mut now = vec![Lay::default(); w.floor.rooms.len()];
        for c in &w.growth.cells { let p = w.growth.spot(c.at); if let Some(l) = now.get_mut(w.floor.room_of(p.0, p.1) as usize) { l.grown += c.deep; } }
        for c in &w.pools.cells { let p = w.pools.spot(c.at); if let Some(l) = now.get_mut(w.floor.room_of(p.0, p.1) as usize) { l.wet += c.deep; } }
        for f in &w.fires { if let Some(l) = now.get_mut(w.floor.room_of(f.x as f32 + 0.5, f.y as f32 + 0.5) as usize) { l.fire = true; } }
        self.lay.resize(now.len(), Lay::default());
        for (r, (n, o)) in now.iter().zip(&mut self.lay).enumerate() {
            // Two full cells, and a tenth of what there was: enough for an eye to see.
            for (new, old, more, less) in [(n.grown, &mut o.grown, Seen::Spreads, Seen::Withers), (n.wet, &mut o.wet, Seen::Floods, Seen::Dries)] {
                let step = (*old * 0.1).larger(2.);
                if first { *old = new; } else if new > *old + step { saw(r as i32, more, None); *old = new; } else if new < *old - step { saw(r as i32, less, None); *old = new; }
            }
            if n.fire && !o.fire { saw(r as i32, Seen::Burns, None); }
            o.fire = n.fire;
        }
    }
    /// What has been seen in one room, each kind once.
    pub fn kinds(&self, room: usize) -> Vec<Kind> { let mut k: Vec<Kind> = self.sights.iter().filter(|s| s.room == room).map(|s| s.kind).collect(); k.sort_by_key(|k| (k.0, k.1.map(crate::tries::listed))); k.dedup(); k }
    /// In how many of the stretches of `secs` up to `until` anything was.
    pub fn busy(&self, room: usize, secs: f32, until: f32) -> usize { (0..(until / secs).ceil() as i32).filter(|k| self.sights.iter().any(|s| s.room == room && (s.at / secs) as i32 == *k)).count() }
}

/// A floor of the dungeon as it is drawn, and somebody at the way in who never moves and wants nothing.
pub fn alone(seed: u32, depth: u32) -> World {
    let mut w = World::lab_on(Floor::generate(seed, depth, Options::default()));
    w.mobs.retain(|m| m.kind != MobKind::Warden);
    (w.player.lives, w.player.max_lives) = (9, 9);
    w
}
/// Leaves it alone for so long. Whoever comes for the player is sent away: the player is not there.
pub fn leave(w: &mut World, secs: f32, each: &mut dyn FnMut(&World)) {
    for _ in 0..(secs * 60.) as u32 {
        w.player.lives = 9;
        w.player.safe_until = w.time + 9.;
        w.mobs.retain(|m| !guest(m.kind) || matches!(m.kind, MobKind::Keeper | MobKind::Sentry));
        w.step(&Input::default());
        each(w);
        w.events.clear();
    }
}
