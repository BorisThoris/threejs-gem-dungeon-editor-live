//! What one player did with one run, for whoever wants to know what is used, what kills and what is worth it. It only looks.

use gem_matter::same::Same;
use super::{Piece, Style};
use crate::bot::Bot;
use crate::data::Delver;
use crate::state::*;
use crate::tuning::{DT, FLOORS};
use std::collections::BTreeMap;

/// Something the player may do with matter: how often it was done, and in how many seconds of the run it could have been.
#[derive(Clone, Copy, Debug, Default)]
pub struct Use { pub done: u32, pub could: f32 }

#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub seed: u32, pub delver: Delver, pub phase: Phase, pub ended_by: &'static str, pub depth: u32,
    pub gems: i32, pub ether: f32, pub kills: i32, pub lost: i32,
    /// Seconds on each floor.
    pub floors: [f32; FLOORS as usize + 1],
    pub uses: BTreeMap<&'static str, Use>,
    /// What took lives off it, by whoever stood where the blow came from, and how often what flies came down.
    pub hurts: BTreeMap<String, u32>,
    /// Where it stood and what it was at, if time ran out on it.
    pub stuck: String,
}
impl Tally {
    fn did(&mut self, what: &'static str, n: u32) { self.uses.entry(what).or_default().done += n; }
    fn could(&mut self, what: &'static str, is: bool) { let u = self.uses.entry(what).or_default(); if is { u.could += 0.5; } }
    /// Before the events of a step are drained.
    fn hears(&mut self, w: &World) {
        for e in &w.events {
            if e.kind == Ev::Hurt {
                let who = w.mobs.iter().filter(|m| (m.x - e.x).hypotenuse(m.y - e.y) < 0.05).map(|m| if m.kind == crate::map::MobKind::Harrier { format!("Harrier {:?}", m.mode) } else { format!("{:?}", m.kind) }).next();
                *self.hurts.entry(who.unwrap_or_else(|| "the floor".into())).or_default() += 1;
            }
            if e.kind == Ev::HarrierDive { *self.hurts.entry("dives".into()).or_default() += 1; }
            let what = match e.kind {
                Ev::Bound if crate::craft::coats(gem_matter::Stuff::ALL[e.n as usize]) => "dip",
                Ev::Bound => "bind",
                Ev::Worked => match ["set", "draw", "mend", "stoke", "thrust", "loose"].get(e.n as usize) { Some(what) => *what, None => continue },
                Ev::LimbSets => "limb", Ev::LimbChips => "limb pays", Ev::LimbGoes => if e.n == 1. { "limb struck off" } else { "limb worn out" },
                Ev::Whet => "whet", Ev::Rearm if e.mob.is_none() && e.n == 1. => "suit", Ev::BladeLit => "torch", Ev::Plated => "plates turn a blow",
                Ev::Quench => "quench", Ev::Arc => "charge", Ev::WallFall => "wall", Ev::RoofFall => "roof", Ev::DoorFall => "door", Ev::EtherShot => "ether shot",
                Ev::Bar => "bar", Ev::Drink => "drink", Ev::Read => "read", Ev::SnareSet => "snare", Ev::WardSet => "ward", Ev::Rattle => "rattle", Ev::BombLit => "bomb",
                Ev::Buy => "buy", Ev::Kill => "kill", Ev::Mend => "a life of ether", Ev::Heal => "heal",
                _ => continue,
            };
            self.did(what, 1);
        }
    }
    /// Twice a second: what could be done on this floor as things are.
    fn looks(&mut self, w: &World) {
        use crate::map::ThingKind::*;
        let p = &w.player;
        let bare = p.gear.bound.edges[p.weapon as usize].is_none();
        let hot = w.floor.things.iter().any(|t| !t.gone && (t.kind == Anvil || t.kind == Forge && t.on || t.kind == Brazier && t.on && bare));
        self.could("bind", hot && w.bindable().is_some());
        self.could("dip", w.pools.cells.iter().any(|c| crate::craft::coats(c.stuff)));
        for (name, k) in [("set", crate::powers::Power::Set), ("draw", crate::powers::Power::Draw), ("mend", crate::powers::Power::Mend)] { self.could(name, p.ether >= k.cost()); }
        self.could("whet", w.mending().is_some_and(|m| p.ether >= m.1 as f32) && w.floor.things.iter().any(|t| !t.gone && t.kind == Brazier && t.on));
        self.could("suit", w.lost.iter().any(|l| l.suit.is_some() && l.rests));
        self.could("limb", w.slab_open() || w.moulds().is_some_and(|m| m.3) && w.floor.things.iter().any(|t| !t.gone && t.kind == Forge && t.on));
        self.could("wall", !w.building.weak.is_empty());
    }
}

/// Plays one run to its end, or for so many minutes of the game's own time. A run ends at the crossroads.
pub fn run(seed: u32, delver: Delver, mut bot: Bot, minutes: f32, mut each: impl FnMut(&World, &Bot) -> Result<(), String>) -> Result<Tally, String> {
    let mut w = World::new(seed, delver);
    let mut t = Tally { seed, delver, ..Default::default() };
    for n in 0..(minutes * 60. / DT) as u32 {
        let i = bot.play(&w);
        w.step(&i);
        each(&w, &bot).map_err(|e| format!("seed {seed} {delver:?} floor {} at {:.2}: {e}", w.depth, w.time))?;
        t.floors[w.depth as usize - 1] += DT;
        t.hears(&w);
        w.events.clear();
        if n % 30 == 0 { t.looks(&w); }
        // Fires of the player's own lighting, each once.
        if n % 30 == 0 && w.fires.iter().any(|f| w.lit_by(f.x, f.y) == crate::blame::Spark::You) { t.did("half seconds of own fire", 1); }
        match w.phase { Phase::Crossroads => w.climb_out(), Phase::Won | Phase::Lost => break, _ => {} }
    }
    (t.phase, t.ended_by, t.depth, t.gems, t.ether, t.kills, t.lost) = (w.phase, w.ended_by, w.depth, w.player.gems, w.player.ether, w.stats.kills, w.stats.lives_lost);
    if !matches!(w.phase, Phase::Won | Phase::Lost) { t.stuck = format!("at {:.1},{:.1} room {} gems {}/{} {}", w.player.x, w.player.y, w.player.room, w.player.gems, w.toll, bot.goal_text(&w)); }
    Ok(t)
}

/// A style, with some of its pieces taken away and others given to it.
pub fn player(s: Style, without: &[Piece], with: &[Piece]) -> Bot {
    let mut has: Vec<Piece> = s.pieces().iter().copied().filter(|p| !without.contains(p)).collect();
    has.extend(with.iter().filter(|p| !s.pieces().contains(p)));
    Bot::with(s.greedy(), &has)
}
