//! What a player would hear of Nine and Four, in runs by a bot: `cargo run -p gem_talk --release --example overheard -- 10 [first seed] [style]`.
//! What has been said is carried from run to run, as the records do.

use gem_core::Phase;
use gem_core::World;
use gem_core::data::Delver;
use gem_talk::{Ears, Said};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (runs, first) = (args.first().map_or(10, |a| a.parse().expect("how many runs")), args.get(1).map_or(1, |a| a.parse().expect("a seed")));
    // One who stands and listens for a while wherever they are heard, as a player would, and one who does not.
    let listens = args.get(2).is_some_and(|a| a == "listens");
    let (mut said, mut heard) = (Said::default(), 0);
    for run in 0..runs {
        let seed = first + run;
        let (mut w, mut bot, mut ears) = (World::new(seed, Delver::ALL[run as usize % Delver::ALL.len()]), gem_core::bot::Bot::new(true), Ears::new(seed, run + 1, said));
        println!("\n== run {} (seed {seed})", run + 1);
        let (mut told, mut floor, mut stood) = (0, 0, 0.);
        for _ in 0..60 * 60 * 25 {
            let mut i = bot.play(&w);
            if listens && stood < 60. && ears.now(&w).is_some() && w.mobs.iter().filter(|m| w.paired(m)).all(|m| m.mode == gem_core::Mode::Idle) { (i, stood) = (Default::default(), stood + gem_core::tuning::DT); }
            w.step(&i);
            ears.step(&w);
            if w.depth != floor { floor = w.depth; println!("-- floor {floor}{}", if w.pair.is_some() { ", and they are on it" } else { "" }); }
            for l in &ears.talk.done[told..] { println!("{:>4}:{:02}  {:<5} {}   [{} {} {:?}]", l.at as u32 / 60, l.at as u32 % 60, l.who.name(), l.text, l.id(), l.reading.name(), l.mood); }
            told = ears.talk.done.len();
            w.events.clear();
            if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
        }
        println!("== {:?} after {:.0} s; {told} lines", w.phase, w.time);
        heard += (told > 0) as u32;
        said = ears.talk.said;
    }
    println!("\nsomething was heard in {heard} of {runs} runs");
}
