//! A bot goes down through the dungeon of a day: real floors, with their doors, their furniture and the Warden.
//! `cost -- --floors DAY`. The number at the end is of the whole world as it is saved: the same before and after, or the rules have changed.

use gem_core::{Phase, bot::Bot, rng::Rng, tape::Start};

const STEPS: usize = 13_500;
/// How long a picture is there at sixty in a second.
const FRAME: f64 = 1000. / 60.;

pub fn run(day: u32) {
    while !gem_matter::warm(std::time::Duration::MAX) {}
    let mut dice = Rng::named(day, "the dungeon of the day");
    let (seed, delver) = (dice.next() % 1_000_000, *dice.pick(gem_core::Delver::ALL));
    let mut w = Start::New { seed, delver }.world().expect("a floor");
    let mut bot = Bot::new(true);
    let mut all: Vec<Vec<f64>> = vec![];
    let mut sum = 0xcbf2_9ce4_8422_2325_u64;
    for n in 0..STEPS {
        if w.phase == Phase::Crossroads { w.climb_out(); }
        if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
        let input = bot.play(&w);
        let depth = w.depth as usize;
        let was = super::worked();
        w.step(&input);
        let took = super::worked() - was;
        w.events.clear();
        if all.len() <= depth { all.resize_with(depth + 1, Vec::new); }
        all[depth].push(took);
        if n % 250 == 0 { for b in w.save_exact().bytes() { sum = (sum ^ u64::from(b)).wrapping_mul(0x100_0000_01b3); } }
    }
    println!("{:<10}{:>9}{:>9}{:>9}{:>9}{:>9}   too long for a picture", "depth, ms", "steps", "mean", "median", "99th", "worst");
    for (depth, mut t) in all.into_iter().enumerate().filter(|(_, t)| !t.is_empty()) {
        t.sort_by(f64::total_cmp);
        let k = t.len();
        println!("{depth:<10}{k:>9}{:>9.2}{:>9.2}{:>9.2}{:>9.1}   {:.1} %", t.iter().sum::<f64>() / k as f64, t[k / 2], t[k * 99 / 100], t[k - 1],
            t.iter().filter(|e| **e > FRAME).count() as f64 * 100. / k as f64);
    }
    println!("day {day}, seed {seed}, {:?}: {sum:016x}", w.phase);
}
