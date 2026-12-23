//! What a step of the rules costs at its worst: `cargo run -p gem_core --release --example cost [-- --slow]`.
//!
//! The lab, filled until nothing more fits, one kind of thing at a time and then all of them. Counted in time this thread
//! has worked where the system says so, since the clock on the wall mostly measures the other programs.

use gem_core::{Input, Mode, World, tuning};
use gem_matter::Stuff;

/// Milliseconds this thread has worked.
#[cfg(target_os = "linux")]
fn worked() -> f64 {
    unsafe extern "C" { fn clock_gettime(which: i32, to: *mut [i64; 2]) -> i32; }
    let mut t = [0i64; 2];
    // SAFETY: 3 is this thread's own clock, and there is room for the answer: seconds and nanoseconds.
    unsafe { clock_gettime(3, &mut t) };
    t[0] as f64 * 1e3 + t[1] as f64 * 1e-6
}
#[cfg(not(target_os = "linux"))]
fn worked() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1e3
}

fn main() {
    println!("{:<34}{:>9}{:>9}{:>9}   grains pools fires bodies", "one step, ms", "median", "99th", "worst");
    let scenes: [(&str, fn(&mut World)); 10] = [
        ("an empty room", |w| w.mobs.clear()),
        ("eight guards in armour, cut", guards),
        ("eight guards who stand in fire", |w| { guards(w); for m in &mut w.mobs { (m.hp, m.max_hp) = (900, 900); m.set(Mode::Stagger); m.timer = 99.; } for x in 0..15 { for _ in 0..4 { w.lab_pour(Stuff::Oil, 2.5 + x as f32, 7.5); } } w.lab_light(9.5, 7.5); }),
        ("a flooded floor", flood),
        ("a floor of ice", |w| { flood(w); for c in &mut w.pools.cells { c.stuff = Stuff::Ice; c.warm = -30.; } }),
        ("a floor of burning oil", |w| { oil(w); w.lab_light(9.5, 6.5); }),
        ("sixteen thousand grains", dust),
        ("overgrown, and all at their meal", grown),
        ("four pillars and their roof", |w| { w.mobs.clear(); for (x, y) in [(6.5, 5.5), (12.5, 5.5), (6.5, 9.5), (12.5, 9.5)] { w.lab_pillar(x, y); w.lab_bomb(x + 1., y); } }),
        ("all of it", |w| { guards(w); oil(w); dust(w); w.lab_light(9.5, 6.5); }),
    ];
    // The game does this behind its title.
    while !gem_matter::warm(std::time::Duration::MAX) {}
    let rooms = gem_core::made::Made::ALL.map(|m| (m.name(), (|_| {}) as fn(&mut World), Some(m)));
    for (name, set, made) in scenes.into_iter().map(|(n, s)| (n, s, None)).chain(rooms) {
        // The same world does the same work every time, so the least of a few goes is the work, and the rest is the machine.
        let mut slow: Vec<(f64, usize, String)> = vec![];
        let mut end = String::new();
        for go in 0..4 {
            let mut w = made.map_or_else(|| World::lab(5), |m| World::lab_room(5, m));
            set(&mut w);
            for k in 0..600 {
                w.player.lives = 9;
                let was = worked();
                w.step(&Input { aim: Some(k as f32 * 0.02), attack: k % 40 == 0, ..Default::default() });
                let took = worked() - was;
                let mut what: Vec<String> = w.events.drain(..).map(|e| format!("{:?}", e.kind)).collect();
                what.dedup();
                if go == 0 { slow.push((took, k, what.join(" "))); } else { slow[k].0 = slow[k].0.min(took); }
            }
            end = format!("{:>6} {:>5} {:>5} {:>6}", w.grains.len(), w.pools.cells.len(), w.fires.len(), w.mobs.len() + w.props.len() + w.lost.len());
        }
        slow.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{name:<34}{:>9.3}{:>9.3}{:>9.3}   {end}", slow[300].0, slow[6].0, slow[0].0);
        if std::env::args().any(|a| a == "--slow") { for (ms, k, what) in &slow[..8] { println!("    {ms:>7.2} at step {k}: {what}"); } }
    }
    println!("a step has {:.1} ms at most, and shares them with the picture", tuning::DT * 1000.);
}

fn guards(w: &mut World) {
    for k in 0..7 { w.lab_guard(4.5 + k as f32 * 1.4, 7.5, true); }
    for m in &mut w.mobs { m.strip(&[gem_matter::Zone::ArmL]); m.set(Mode::Chase); m.timer = 9.; }
}
fn flood(w: &mut World) { for y in 0..10 { for x in 0..15 { for _ in 0..3 { w.lab_pour(Stuff::Water, 2.5 + x as f32, 2.5 + y as f32); } } } }
fn grown(w: &mut World) {
    w.mobs.clear();
    for y in 0..10 { for x in 0..15 { w.lab_pour([Stuff::Creeper, Stuff::Fungus][(x + y) % 2], 2.5 + x as f32, 2.5 + y as f32); w.lab_pour(Stuff::Water, 2.5 + x as f32, 2.5 + y as f32); for _ in 0..4 { w.lab_pour(Stuff::Bone, 2.5 + x as f32, 2.5 + y as f32); } } }
    use gem_core::map::MobKind::*;
    for k in 0..12 { w.lab_beast([Rat, Rat, Louse, Stoat][k % 4], 3.5 + k as f32, 4.5); }
}
fn oil(w: &mut World) { for y in 0..10 { for x in 0..15 { for _ in 0..2 { w.lab_pour(Stuff::Oil, 2.5 + x as f32, 2.5 + y as f32); } } } }
fn dust(w: &mut World) {
    for k in 0..tuning::ether::GRAINS_MAX { let a = k as f32 * 2.4; let r = 4.5 * (k as f32 / tuning::ether::GRAINS_MAX as f32).sqrt(); let mut g = w.grain_for_tools(Stuff::Bone); (g.x, g.y, g.h, g.worth) = (9.5 + a.cos() * r, 7. + a.sin() * r * 0.9, 0.5 + (k % 7) as f32 * 0.1, 1.); w.grains.push(g); }
}
