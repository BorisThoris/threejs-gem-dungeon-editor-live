//! Several bots go down in one world: `mates [--from SEED] [--runs N] [--players N] [--lag STEPS] [--say]`. An input counts so many steps
//! after the world it answers to, as over a line. One player and no lag is what `playthrough` plays. `--say` tells of every life lost, and every
//! twenty seconds where each stands and what for. To try: `--gathers` (all come to the Keeper before the bomb), `--asks` (a bomb on trust),
//! `--kneels` (the Keeper stays down while somebody waits at the stair for the others).

use gem_core::mate::Mate;
use gem_core::*;
use std::collections::{BTreeMap, VecDeque};

/// The last floor: when they came, when they first had the toll and a bomb, how often the Keeper went down and got up again with
/// them still there, and how long somebody stood at the stair before a kneeling Keeper and could not go for want of the others.
#[derive(Default, Debug)]
struct Last { came: Option<f32>, toll: Option<f32>, bomb: Option<f32>, bombs: usize, held: usize, kneels: u32, rises: u32, alone_at_it: f32 }
impl Last {
    fn sees(&mut self, w: &mut World, kneels: bool) {
        if w.depth < 3 || w.phase != Phase::Play { return; }
        let t = w.time;
        self.came.get_or_insert(t);
        if w.player.gems >= w.toll { self.toll.get_or_insert(t); }
        let held: usize = w.everybody().map(|(_, p)| p.items.iter().filter(|i| **i == Item::Bomb).count()).sum();
        if held > 0 { self.bomb.get_or_insert(t); }
        (self.bombs, self.held) = (self.bombs + held.saturating_sub(self.held), held);
        for e in &w.events { match e.kind { Ev::KeeperKneels => self.kneels += 1, Ev::KeeperRises => self.rises += 1, _ => {} } }
        let Some((x, y)) = w.floor.things.iter().find(|t| t.kind == gem_core::map::ThingKind::Stairs).map(|t| (t.x, t.y)) else { return };
        let at = |p: &Player| (p.x - x).hypot(p.y - y) < gem_core::tuning::party::WAITS;
        let (some, all) = (w.everybody().any(|(_, p)| p.stands() && at(p)), w.everybody().all(|(_, p)| !p.stands() || at(p)));
        if let Some(m) = w.mobs.iter_mut().find(|m| m.kind == gem_core::map::MobKind::Keeper && m.mode == gem_core::Mode::Kneel) && some && !all {
            self.alone_at_it += 1. / 60.;
            // As if it stayed down for as long as somebody waits there.
            if kneels { m.t = m.t.min(1.); }
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |key: &str, or: usize| a.iter().position(|w| w == key).map_or(or, |i| a[i + 1].parse().expect("a number"));
    let (from, runs, players, lag, say) = (n("--from", 1), n("--runs", 20), n("--players", 2).clamp(1, 4), n("--lag", 0), a.iter().any(|w| w == "--say"));
    let is = |key: &str| a.iter().any(|w| w == key);
    let (mut out, mut past, mut back, mut shut, mut ends) = (0, 0, 0, 0, BTreeMap::<String, u32>::new());
    for seed in from..from + runs {
        let mut w = World::party(seed as u32, &Delver::ALL[..players]);
        let mut bots: Vec<Mate> = (0..players).map(|k| { let mut m = Mate::new(k % 2 == 0); (m.gathers, m.asks) = (is("--gathers"), is("--asks")); m }).collect();
        let mut last = Last::default();
        let mut late: VecDeque<Vec<Input>> = (0..lag).map(|_| vec![Input::default(); players]).collect();
        let (mut steps, mut deep, mut had) = (0, 1, vec![3; players]);
        while !matches!(w.phase, Phase::Won | Phase::Lost) && steps < 20 * 3600 {
            late.push_back((0..players).map(|k| w.by(k, |w| if w.player.stands() { bots[k].play(w) } else { Input::default() })).collect());
            w.step_party(&late.pop_front().expect("one was just laid there"));
            last.sees(&mut w, is("--kneels"));
            w.events.clear();
            if w.phase == Phase::Crossroads { w.climb_out(); }
            (steps, deep) = (steps + 1, deep.max(w.depth));
            // Whoever stands can always still leave, whatever the party has used up.
            if steps % 600 == 0 { for k in 0..players { w.by(k, |w| if w.player.stands() { if let Err(why) = w.way_on() { println!("  seed {seed}: {k} is shut in: {why}"); shut += 1; } }); } }
            if say && steps % 1200 == 0 { for k in 0..players { w.by(k, |w| {
                let p = &w.player;
                println!("  seed {seed}, {:.0} s, floor {}: {k} at {:.0},{:.0} in room {}, {} lives, {} of {} gems, {:?}, the stair {}, bombs {}, wants {}", steps as f32 / 60., w.depth, p.x, p.y, p.room, p.lives, p.gems, w.toll, w.door_terms(),
                    if w.stair_kept() { "kept" } else { "free" }, p.items.iter().filter(|i| **i == Item::Bomb).count(), bots[k].wants(w));
            }); } }
            for (k, had) in had.iter_mut().enumerate() {
                let p = w.seat(k);
                if p.lives < *had && say { println!("  seed {seed}, {:.1} s, floor {}: {k} loses a life in room {} ({}), {} left{}", steps as f32 / 60., w.depth, p.room, w.ended_by, p.lives, w.arena.as_ref().map_or(String::new(), |a| format!(", the arms turn in {}, {:.1} away", a.room, (p.x - a.x).hypot(p.y - a.y)))); }
                back += (*had == 0 && p.lives > 0) as u32;
                *had = p.lives;
            }
        }
        println!("    {last:?}");
        println!("seed {seed}: {:?} on floor {} after {:.0} s, {had:?} lives, {} gems, {}", w.phase, w.depth, steps as f32 / 60., w.player.gems, w.ended_by);
        out += (w.phase == Phase::Won) as u32;
        past += (deep > 1) as u32;
        if w.phase != Phase::Won { *ends.entry(if w.phase == Phase::Lost { w.ended_by.to_string() } else { "still under way".into() }).or_default() += 1; }
    }
    println!("{out} of {runs} out, {past} past floor 1, {back} brought back, {shut} times somebody was shut in, {players} players, {lag} steps late");
    let mut ends: Vec<_> = ends.into_iter().collect();
    ends.sort_by_key(|e| std::cmp::Reverse(e.1));
    for (by, n) in ends { println!("{n:4} {by}"); }
}
