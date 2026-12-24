//! How often the Warden finds the bot, floor by floor, and how often the bot was safe: `cargo run --release -p gem_core --example meets -- <runs>`.
use gem_core::{bot::Bot, *};

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(120);
    let (mut met, mut floors, mut held, mut time, mut won) = ([0u32; 5], [0u32; 5], [0u32; 5], [0f32; 5], 0);
    for s in 0..n {
        let mut w = World::new(s * 7919 + 5, Delver::ALL[s as usize % 5]);
        let mut b = Bot::new(s % 2 == 0);
        let mut last = 0;
        for _ in 0..60 * 60 * 12 {
            let i = b.play(&w);
            w.step(&i);
            let d = (w.depth as usize).min(4);
            if d != last { floors[d] += 1; last = d; }
            time[d] += tuning::DT;
            for e in w.events.drain(..) { match e.kind { Ev::WardenSpots => met[d] += 1, Ev::HavenHolds => held[d] += 1, _ => {} } }
            if matches!(w.phase, Phase::Crossroads | Phase::Won | Phase::Lost) { won += (w.phase != Phase::Lost) as u32; break; }
        }
    }
    println!("{won} of {n} got out");
    for d in 1..5 { if floors[d] > 0 { println!("floor {d}: {} played, {:.0} s each, met {:.2} a floor, safe {:.2} a floor", floors[d], time[d] / floors[d] as f32, met[d] as f32 / floors[d] as f32, held[d] as f32 / floors[d] as f32); } }
}
