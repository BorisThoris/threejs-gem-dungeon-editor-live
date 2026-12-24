//! What a fall through thin ground is worth, by sixty runs of the bot each way: one that keeps off it, one that goes down
//! through it whenever it can and owes what it did not pay, and the same when nothing is owed. With `pick` they all have a pick
//! from the first step on, and the last two dig themselves down through every floor (`play::dig`).
//! `cargo run --release -p gem_core --example falls -- [runs] [pick]`

use gem_core::play::dig::Digger;
use gem_core::tuning::*;
use gem_core::*;

struct Went { out: bool, past: bool, falls: u32, paid: i32, gems: i32, seconds: f32, lost_on: Option<u32>, blows: u32, dull: f32, /// On the last floor: when, with how many hearts, what its door asks, how much of that is owed, how many gems lie there; and how loud it is.
    last: Option<[f32; 6]> }

fn run(seed: u32, falls: bool, free: bool, pick: bool) -> Went {
    let mut w = World::new(seed * 7919 + 5, Delver::ALL[seed as usize % Delver::ALL.len()]);
    if free { w.lab_falls_free(); }
    if pick { w.lab_pick(); }
    let digs = pick && falls;
    let mut d = Digger::new(seed % 2 == 0);
    d.bot.falls = falls;
    let (mut fell, mut paid, mut last) = (0, 0, None);
    for _ in 0..(25. * 60. / DT) as u32 {
        let input = if digs { d.play(&w) } else { d.bot.play(&w) };
        let (depth, gems) = (w.depth, w.player.gems);
        w.step(&input);
        let landed = w.events.iter().any(|e| e.kind == Ev::Lands);
        fell += landed as u32;
        if w.depth == FLOORS && last.is_none() { last = Some([w.stats.seconds, w.player.lives as f32, w.toll as f32, w.player.owed as f32, w.floor.free_gems as f32, w.alarm]); }
        if !landed && (w.depth > depth || w.phase == Phase::Crossroads && gems > w.player.gems) { paid += gems - w.player.gems; }
        w.events.clear();
        match w.phase { Phase::Crossroads => w.climb_out(), Phase::Won | Phase::Lost => break, _ => {} }
    }
    let out = w.phase == Phase::Won;
    Went { out, past: out || w.depth > 1, falls: fell, paid, gems: w.player.gems, seconds: w.stats.seconds, lost_on: (!out).then_some(w.depth), blows: d.blows, dull: w.player.gear.dull[Weapon::Found as usize], last }
}

fn main() {
    let runs: u32 = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(60);
    let pick = std::env::args().any(|a| a == "pick");
    for (name, falls, free) in [("keeps off it", false, false), ("falls, and owes", true, false), ("falls, owes nothing", true, true)] {
        let all: Vec<Went> = std::thread::scope(|s| {
            let of: Vec<_> = (0..4).map(|t| s.spawn(move || (0..runs).filter(|k| k % 4 == t).map(|k| run(k, falls, free, pick)).collect::<Vec<_>>())).collect();
            of.into_iter().flat_map(|t| t.join().unwrap()).collect()
        });
        let won: Vec<&Went> = all.iter().filter(|w| w.out).collect();
        let mean = |f: &dyn Fn(&Went) -> f32| won.iter().map(|w| f(w)).sum::<f32>() / won.len().max(1) as f32;
        println!("{name:<20} escaped {}/{runs}, past the first floor {}, falls {}, lost on floors {:?}; of those who got out: {:.0} s, {:.1} gems kept, {:.1} paid",
            won.len(), all.iter().filter(|w| w.past).count(), all.iter().map(|w| w.falls).sum::<u32>(), [1, 2, 3].map(|d| all.iter().filter(|w| w.lost_on == Some(d)).count()),
            mean(&|w| w.seconds), mean(&|w| w.gems as f32), mean(&|w| w.paid as f32));
        let there: Vec<[f32; 6]> = all.iter().filter_map(|w| w.last).collect();
        let on = |k: usize| there.iter().map(|l| l[k]).sum::<f32>() / there.len().max(1) as f32;
        println!("    on the last floor {}: after {:.0} s, {:.1} hearts, its door asks {:.1} ({:.1} of it owed) with {:.1} gems about, alarm {:.1}", there.len(), on(0), on(1), on(2), on(3), on(4), on(5));
        if pick { println!("    {:.0} blows at a floor a run, the point {:.2} dull at the end", all.iter().map(|w| w.blows).sum::<u32>() as f32 / runs as f32, all.iter().map(|w| w.dull).sum::<f32>() / runs as f32); }
        println!("    out: {}", all.iter().map(|w| if w.out { '1' } else { '0' }).collect::<String>());
    }
}
