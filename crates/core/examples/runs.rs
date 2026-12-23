//! What a floor asks of somebody who plays it: whole runs by the bot, `cargo run --release -p gem_core --example runs -- <how many>`.
//! For each depth: how long it was played, how far was walked, and how often and how long the Warden was in sight and near.
use gem_core::bot::Bot;
use gem_core::map::MobKind;
use gem_core::nav::clear;
use gem_core::tuning::DT;
use gem_core::*;

/// On one depth: floors begun and left by the stair, minutes, tiles walked, meetings, minutes within sight of the Warden.
type Tally = [f64; 6];

fn main() {
    let many = std::env::args().nth(1).map_or(60, |s| s.parse::<u32>().unwrap());
    let threads: Vec<_> = (0..2).map(|t| std::thread::spawn(move || {
        let mut all = [Tally::default(); 3];
        let mut out = 0;
        for seed in (0..many).filter(|s| s % 2 == t) {
            let mut w = World::new(seed * 7919 + 5, Delver::ALL[seed as usize % Delver::ALL.len()]);
            let mut bot = Bot::new(seed % 2 == 0);
            // Not counted as gone until out of sight for a while.
            let (mut unseen, mut depth) = (99., 0);
            for _ in 0..(25. * 60. / DT) as u32 {
                let was = (w.player.x, w.player.y, w.depth);
                let i = bot.play(&w);
                w.step(&i);
                w.events.clear();
                let on = &mut all[was.2.clamp(1, 3) as usize - 1];
                if was.2 != depth { depth = was.2; unseen = 99.; on[0] += 1.; }
                on[2] += DT as f64 / 60.;
                if w.depth == was.2 { on[3] += (w.player.x - was.0).hypot(w.player.y - was.1).min(1.) as f64; }
                let p = (w.player.x, w.player.y);
                let near = w.mobs.iter().any(|m| m.kind == MobKind::Warden && (m.x - p.0).hypot(m.y - p.1) < 14. && clear(&w.floor, m.x, m.y, p.0, p.1, true));
                if near { if unseen > 8. { on[4] += 1.; } unseen = 0.; on[5] += DT as f64 / 60.; } else { unseen += DT; }
                if w.depth != was.2 || w.phase == Phase::Crossroads { all[was.2.clamp(1, 3) as usize - 1][1] += 1.; }
                match w.phase { Phase::Crossroads => { w.climb_out(); out += 1; break; } Phase::Won | Phase::Lost => break, _ => {} }
            }
        }
        (all, out)
    })).collect();
    let (mut all, mut out) = ([Tally::default(); 3], 0);
    for t in threads { let (a, o) = t.join().unwrap(); out += o; for d in 0..3 { for k in 0..6 { all[d][k] += a[d][k]; } } }
    println!("{out} of {many} got out");
    for (d, a) in all.iter().enumerate() {
        let n = a[0].max(1.);
        println!("depth {}: {} floors, {} left by the stair; each {:.2} min and {:.0} tiles, {:.2} meetings with the Warden, {:.2} min in its sight ({:.2} meetings a minute)", d + 1, a[0], a[1], a[2] / n, a[3] / n, a[4] / n, a[5] / n, a[4] / a[2].max(0.01));
    }
}
