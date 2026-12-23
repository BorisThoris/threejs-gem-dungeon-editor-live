//! How often each room made of something turns up, and what lies in it: `cargo run --release -p gem_core --example made -- <seeds>`.
//! With a second number, the bot plays that many runs instead, and says how they ended.
use gem_core::bot::Bot;
use gem_core::made::Made;
use gem_core::map::{Floor, Options};
use gem_core::*;

fn main() {
    let a: Vec<u32> = std::env::args().skip(1).filter_map(|s| s.parse().ok()).collect();
    if let Some(&runs) = a.get(1) { return play(runs); }
    let n = a.first().copied().unwrap_or(300);
    for depth in 1..=tuning::FLOORS {
        let floors: Vec<Floor> = (0..n).map(|s| Floor::generate(s.wrapping_mul(0x9e37_79b1), depth, Options::default())).collect();
        let of = |m: Made| floors.iter().filter(|f| f.made.iter().any(|o| o.what == m)).count();
        println!("depth {depth}: {} of {n} have one, {} two | {}", floors.iter().filter(|f| !f.made.is_empty()).count(), floors.iter().filter(|f| f.made.len() > 1).count(), Made::ALL.map(|m| format!("{} {}", m.name(), of(m))).join(", "));
    }
}
fn play(runs: u32) {
    let ends = std::thread::scope(|s| (0..4).map(|t| s.spawn(move || (0..runs).filter(|n| n % 4 == t).map(|n| {
        let mut w = World::new(n * 7919 + 5, Delver::ALL[n as usize % Delver::ALL.len()]);
        let mut bot = Bot::new(n % 2 == 0);
        for _ in 0..25 * 60 * 60 {
            let i = bot.play(&w);
            w.step(&i);
            w.events.clear();
            if w.phase == Phase::Crossroads { w.climb_out(); }
            if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
        }
        let made = w.floor.made_of(w.floor.room_of(w.player.x, w.player.y).max(0) as usize).map_or("", |m| m.name());
        (w.phase == Phase::Won, format!("{} {}", w.ended_by, made))
    }).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect::<Vec<_>>());
    println!("escaped {} of {runs}", ends.iter().filter(|e| e.0).count());
    let mut why = std::collections::BTreeMap::new();
    for e in ends.iter().filter(|e| !e.0) { *why.entry(&e.1).or_insert(0) += 1; }
    for (e, n) in why { println!("{n:4} {e}"); }
}
