//! What a step of the rules costs at its worst: `cargo run -p gem_core --release --example cost [-- --slow] [part of a scene's name]`.
//! Built for `wasm32-wasip1` it runs the same in node, and that is the build the budget is for.
//!
//! The lab, filled until nothing more fits, one kind of thing at a time and then all of them. Counted in time this thread
//! has worked where the system says so, since the clock on the wall mostly measures the other programs.
//! Use `--crowd` for the packed guard encounter from the creature contact guide, and `--floors DAY` for a run through real floors.

#[path = "cost/crowd.rs"] mod crowd;
#[path = "cost/floors.rs"] mod floors;

use gem_core::sky::Weather;
use gem_core::{Input, Mode, World, tuning};
use gem_core::stress::{Load, dust, flood, guards};
use gem_matter::Stuff;

/// What the 99th step of a scene may cost, in ms, as wasm on the 9950X3D. A weak machine takes about six times as long: 4.2 of a frame's
/// 16.7, where drawing takes some 12. A slower step now and then is a frame late; one in a hundred of them would be seen.
const BUDGET: f64 = 0.7;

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

const FAIR: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 2., warm: 14. };
fn above(how: Weather) -> World { let mut w = World::lab_land(7); w.sky.fix(Some(how)); w }

/// Struck again and again on the same side until it goes over.
const OAK: &str = "an oak, cut down";

fn main() {
    if std::env::args().skip(1).any(|a| a == "--crowd") { crowd::run(); return; }
    if let Some(day) = std::env::args().skip_while(|a| a != "--floors").nth(1) { floors::run(day.parse().expect("the number of a day")); return; }
    let players = std::env::args().skip_while(|a| a != "--players").nth(1).map_or(1, |n| n.parse::<usize>().expect("one to four").clamp(1, 4));
    println!("{:<34}{:>9}{:>9}{:>9}   grains pools fires bodies", "one step, ms", "median", "99th", "worst");
    let scenes: [(&str, fn(&mut World)); 32] = [
        ("an empty room", |w| w.mobs.clear()),
        ("eight guards in armour, cut", guards),
        ("eight guards who stand in fire", |w| { guards(w); for m in &mut w.mobs { (m.hp, m.max_hp) = (900, 900); m.set(Mode::Stagger); m.timer = 99.; } for x in 0..15 { for _ in 0..4 { w.lab_pour(Stuff::Oil, 2.5 + x as f32, 7.5); } } w.lab_light(9.5, 7.5); }),
        ("a flooded floor", flood),
        ("the same, and it is poison", |w| { flood(w); for c in &mut w.pools.cells { c.stuff = Stuff::Venom; } w.pools.rev += 1; }),
        ("poison, and eight who stand in it", |w| { guards(w); for y in 0..10 { for x in 0..15 { w.lab_pour(Stuff::Venom, 2.5 + x as f32, 2.5 + y as f32); } } }),
        ("a flood on its way down", |w| { w.lab_hollow(9.5, 7., 4); for y in 0..10 { for x in 0..15 { w.lab_pour(if x % 3 == 0 { Stuff::Oil } else { Stuff::Water }, 2.5 + x as f32, 2.5 + y as f32); } } }),
        ("a room full of sand", |w| { w.mobs.clear(); sand(w); }),
        ("a floor of ice", |w| w.lab_load(Load::Ice)),
        ("a floor of burning oil", |w| w.lab_load(Load::BurningOil)),
        ("sixteen thousand grains", dust),
        ("overgrown, and all at their meal", grown),
        ("four pillars and their roof", |w| { w.mobs.clear(); for (x, y) in [(6.5, 5.5), (12.5, 5.5), (6.5, 9.5), (12.5, 9.5)] { w.lab_pillar(x, y); w.lab_bomb(x + 1., y); } }),
        ("a room full of every gas", |w| { w.mobs.clear(); for t in &mut w.floor.things { t.on = false; } gem_core::stress::air(w); }),
        ("bad air, creatures, and a flame", |w| w.lab_load(Load::Air)),
        ("all of it", |w| w.lab_load(Load::All)),
        ("six plates with a guard on each", |w| {
            w.mobs.clear();
            for k in 0..6 { let (x, y) = (5.5 + k as f32, 3.5 + k as f32); let i = w.floor.add_thing(gem_core::map::ThingKind::Dart, x, y, 0).id; w.machine_for(i); w.lab_guard(x, y, true); }
            for m in &mut w.mobs { (m.hp, m.max_hp) = (900, 900); m.set(Mode::Stagger); m.timer = 99.; }
        }),
        ("the land above, a fair day", |w| *w = above(FAIR)),
        ("the same, its stream dried up", |w| { *w = above(FAIR); w.floor.springs.clear(); w.streams = Default::default(); }),
        ("the land above, in heavy rain", |w| *w = above(Weather { rain: 1., cloud: 1., wind: 6., ..FAIR })),
        ("the land above, in snow", |w| *w = above(Weather { snow: 1., cloud: 1., warm: -6., ..FAIR })),
        ("the land above, snow at rest", |w| { *w = above(Weather { cloud: 0.2, warm: -6., ..FAIR }); w.lab_snow(0., 0.8, 0.8); }),
        ("the land above, a thaw", |w| { *w = above(Weather { cloud: 0.8, warm: 5., ..FAIR }); w.lab_snow(0.6, 0.6, 0.9); }),
        ("the land above, its lake freezing", |w| *w = above(Weather { cloud: 0.2, warm: -12., ..FAIR })),
        ("the land above, its lake thawing", |w| { *w = above(Weather { warm: 14., ..FAIR }); w.lab_ice(0.07); }),
        ("the land above, leaves at rest", |w| { *w = above(FAIR); w.lab_year(2.5); }),
        ("the land above, leaves in the wind", |w| { *w = above(Weather { wind: 9., ..FAIR }); w.lab_year(2.4); }),
        ("dry grass on fire in the wind", |w| { *w = World::lab_glade(3, Weather { wind: 6., ..FAIR }); for k in 0..6 { w.lab_light(10.5 + 4. * k as f32, 26.5); } }),
        (OAK, |w| { *w = World::lab_glade(1, FAIR); w.floor.add_thing(gem_core::map::ThingKind::Oak, 22.5, 26.5, 0).solid = true; (w.player.x, w.player.y) = (22.5, 27.7); }),
        ("an elder tree at dusk", |w| *w = World::lab_elder(3)),
        ("an elder, struck by lightning", |w| { *w = World::lab_elder(3); w.lab_bolt(gem_core::elder::TREE.0, gem_core::elder::TREE.1); }),
        ("four trees going over", |w| { *w = World::lab_grove(2, FAIR); let all: Vec<usize> = (0..w.floor.things.len()).filter(|i| gem_core::green::is_tree(w.floor.things[*i].kind)).take(4).collect(); for i in all { w.lab_fell(i, 0.5); } }),
    ];
    // The game does this behind its title.
    while !gem_matter::warm(std::time::Duration::MAX) {}
    let rooms = gem_core::made::Made::ALL.map(|m| (m.name(), (|_| {}) as fn(&mut World), Some(m)));
    let only: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--") && a.parse::<usize>().is_err()).collect();
    let mut over = vec![];
    for (name, set, made) in scenes.into_iter().map(|(n, s)| (n, s, None)).chain(rooms) {
        if !only.is_empty() && !only.iter().any(|o| name.contains(o.as_str())) { continue; }
        // The same world does the same work every time, so the least of a few goes is the work, and the rest is the machine.
        let mut slow: Vec<(f64, usize, String)> = vec![];
        let mut end = String::new();
        for go in 0..4 {
            let mut w = made.map_or_else(|| World::lab(5), |m| World::lab_room(5, m));
            set(&mut w);
            for _ in 1..players { w.joins(gem_core::Delver::ALL[0]); }
            // Whatever is held back in there is let go.
            if let Some(g) = w.floor.things.iter().position(|t| t.kind == gem_core::map::ThingKind::Sluice && t.room == w.player.room.max(0) as usize).or(w.stores.first().map(|s| s.gate)) { w.lab_open(g); }
            for k in 0..600 {
                for s in 0..players { w.by(s, |w| w.player.lives = 9); }
                let was = worked();
                w.step_party(&[Input { aim: Some(if name == OAK { -std::f32::consts::FRAC_PI_2 } else { k as f32 * 0.02 }), attack: k % 40 == 0, ..Default::default() }; 4][..players]);
                let took = worked() - was;
                let mut what: Vec<String> = w.events.drain(..).map(|e| format!("{:?}", e.kind)).collect();
                what.dedup();
                if go == 0 { slow.push((took, k, what.join(" "))); } else { slow[k].0 = slow[k].0.min(took); }
            }
            end = format!("{:>6} {:>5} {:>5} {:>6}", w.grains.len(), w.pools.cells.len(), w.fires.len(), w.mobs.len() + w.props.len() + w.lost.len());
        }
        slow.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("{name:<34}{:>9.3}{:>9.3}{:>9.3}   {end}", slow[300].0, slow[6].0, slow[0].0);
        if slow[6].0 > BUDGET { over.push(format!("{name} ({:.2})", slow[6].0)); }
        if std::env::args().any(|a| a == "--slow") { for (ms, k, what) in &slow[..8] { println!("    {ms:>7.2} at step {k}: {what}"); } }
    }
    // The sky by itself: it hangs over every step out of doors.
    use gem_core::clouds::{Asks, Clouds};
    let rains = Asks { clock: 0., wind: (2., 1.), cover: 1., falls: 1. };
    let mut sky = Clouds::new(rains, vec![0.; 38 * 32], 38);
    let mut took: Vec<f64> = (0..6000).map(|k| { let was = worked(); sky.step(Asks { clock: k as f64 / 60., ..rains }); worked() - was }).collect();
    took.sort_by(f64::total_cmp);
    println!("{:<34}{:>9.4}{:>9.4}{:>9.4}   on average {:.4}", "the clouds of a storm", took[3000], took[5940], took[5999], took.iter().sum::<f64>() / 6000.);
    println!("{}", if over.is_empty() { format!("all within the budget: {BUDGET} ms for the 99th step") } else { format!("OVER the budget of {BUDGET} ms for the 99th step: {}", over.join(", ")) });
    println!("a step has {:.1} ms at most, and shares them with the picture", tuning::DT * 1000.);
}

/// Up to the roof.
fn sand(w: &mut World) { for _ in 0..8 { for y in 0..10 { for x in 0..15 { w.lab_pour(Stuff::Sand, 2.5 + x as f32, 2.5 + y as f32); } } } }

fn grown(w: &mut World) {
    w.mobs.clear();
    for y in 0..10 { for x in 0..15 { w.lab_pour([Stuff::Creeper, Stuff::Fungus][(x + y) % 2], 2.5 + x as f32, 2.5 + y as f32); w.lab_pour(Stuff::Water, 2.5 + x as f32, 2.5 + y as f32); for _ in 0..4 { w.lab_pour(Stuff::Bone, 2.5 + x as f32, 2.5 + y as f32); } } }
    use gem_core::map::MobKind::*;
    for k in 0..12 { w.lab_beast([Rat, Rat, Louse, Stoat][k % 4], 3.5 + k as f32, 4.5); }
}
