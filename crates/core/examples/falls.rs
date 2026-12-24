//! What a fall through thin ground is worth, by sixty runs of the bot each way: one that keeps off it, one that goes down
//! through it whenever it can and owes what it did not pay, and the same when nothing is owed.
//! `cargo run --release -p gem_core --example falls -- [runs]`

use gem_core::bot::Bot;
use gem_core::tuning::*;
use gem_core::*;

struct Went { out: bool, past: bool, falls: u32, paid: i32, gems: i32, seconds: f32, lost_on: Option<u32> }

fn run(seed: u32, falls: bool, free: bool) -> Went {
    let mut w = World::new(seed * 7919 + 5, Delver::ALL[seed as usize % Delver::ALL.len()]);
    if free { w.lab_falls_free(); }
    let mut bot = Bot::new(seed % 2 == 0);
    bot.falls = falls;
    let (mut fell, mut paid) = (0, 0);
    for _ in 0..(25. * 60. / DT) as u32 {
        let input = bot.play(&w);
        let (depth, gems) = (w.depth, w.player.gems);
        w.step(&input);
        let landed = w.events.iter().any(|e| e.kind == Ev::Lands);
        fell += landed as u32;
        if !landed && (w.depth > depth || w.phase == Phase::Crossroads && gems > w.player.gems) { paid += gems - w.player.gems; }
        w.events.clear();
        match w.phase { Phase::Crossroads => w.climb_out(), Phase::Won | Phase::Lost => break, _ => {} }
    }
    let out = w.phase == Phase::Won;
    Went { out, past: out || w.depth > 1, falls: fell, paid, gems: w.player.gems, seconds: w.stats.seconds, lost_on: (!out).then_some(w.depth) }
}

fn main() {
    let runs: u32 = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(60);
    for (name, falls, free) in [("keeps off it", false, false), ("falls, and owes", true, false), ("falls, owes nothing", true, true)] {
        let all: Vec<Went> = std::thread::scope(|s| {
            let of: Vec<_> = (0..4).map(|t| s.spawn(move || (0..runs).filter(|k| k % 4 == t).map(|k| run(k, falls, free)).collect::<Vec<_>>())).collect();
            of.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        let won: Vec<&Went> = all.iter().filter(|w| w.out).collect();
        let mean = |f: &dyn Fn(&Went) -> f32| won.iter().map(|w| f(w)).sum::<f32>() / won.len().max(1) as f32;
        println!("{name:<20} escaped {}/{runs}, past the first floor {}, falls {}, lost on floors {:?}; of those who got out: {:.0} s, {:.1} gems kept, {:.1} paid",
            won.len(), all.iter().filter(|w| w.past).count(), all.iter().map(|w| w.falls).sum::<u32>(), [1, 2, 3].map(|d| all.iter().filter(|w| w.lost_on == Some(d)).count()),
            mean(&|w| w.seconds), mean(&|w| w.gems as f32), mean(&|w| w.paid as f32));
    }
}
