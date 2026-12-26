//! Runs on tape: `record <file> [--seed N] [--delver N] [--steps N] [--yard] [--stays] [--two]` has the bot play one, from the first floor or from the yard,
//! and there on floors that stay as they are left if asked, or in the lab's two rooms, one under the other, `play <file> [--to STEP] [--lifts]` does it all
//! again and says where it stands and where it parts from the tape, if asked with the place lifted and laid again after every step, `compare <file> <file>` says where two of them part.

use gem_core::bot::Bot;
use gem_core::tape::{Between, Parted, Player, Recorder, Start, Tape};
use gem_core::tuning::DT;
use gem_core::*;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| args.get(i).unwrap_or_else(|| stop("record <file> [--seed N] [--delver N] [--steps N] [--yard] [--stays] [--two] | play <file> [--to STEP] [--lifts] | compare <file> <file>"));
    let number = |name: &str, or: u32| args.iter().position(|a| a == name).map_or(or, |i| args.get(i + 1).and_then(|n| n.parse().ok()).unwrap_or_else(|| stop(&format!("{name} wants a number"))));
    match &word(0)[..] {
        "record" => record(word(1), number("--seed", 7), number("--delver", 0), number("--steps", 5 * 60 * 60), args.iter().any(|a| a == "--yard"), args.iter().any(|a| a == "--stays"), args.iter().any(|a| a == "--two")),
        "play" => play(&load(word(1)), number("--to", u32::MAX), args.iter().any(|a| a == "--lifts")),
        "compare" => compare(&load(word(1)), &load(word(2))),
        what => stop(&format!("no such thing as {what}")),
    }
}
fn stop(why: &str) -> ! { eprintln!("{why}"); std::process::exit(2) }
fn load(file: &str) -> Tape { Tape::from_text(&std::fs::read_to_string(file).unwrap_or_else(|e| stop(&format!("{file}: {e}")))).unwrap_or_else(|| stop(&format!("{file} is damaged, cut short or of another version"))) }
fn stands(w: &World) -> String { let p = &w.player; format!("{:?} on floor {} of cycle {} at {:.3},{:.3}, {:.1}s in, {} gems, {} lives, {} creatures, {} grains", w.phase, w.depth, w.cycle, p.x, p.y, w.time, p.gems, p.lives, w.mobs.len(), w.grains.len()) }
fn parts(p: &Parted) -> String { if p.to == 0 { format!("before the first step: {}", p.parts.join(", ")) } else { format!("between step {} and step {} ({:.1}s to {:.1}s): {}", p.from, p.to, p.from as f32 * DT, p.to as f32 * DT, p.parts.join(", ")) } }

fn record(file: &str, seed: u32, delver: u32, steps: u32, yard: bool, stays: bool, two: bool) {
    let delver = Delver::from_index(delver as usize).unwrap_or_else(|| stop("no such delver"));
    let start = if yard { Start::Above { seed, delver, open: 0 } } else { Start::New { seed, delver } };
    let (mut w, mut bot) = (start.world().expect("a run"), Bot::new(true));
    w.set_stays(stays);
    let mut r = Recorder::new(start, &w).expect("a run");
    if two { Between::Two.on(&mut w); r.between(Between::Two, &w); }
    let mut took = 0.;
    for _ in 0..steps {
        let i = bot.play(&w);
        w.step(&i);
        w.events.clear();
        let t = Instant::now();
        r.step(&i, None, &w);
        took += t.elapsed().as_secs_f64();
        match w.phase {
            Phase::Crossroads => { let b = Between::ClimbOut; b.on(&mut w); r.between(b, &w); }
            Phase::Won | Phase::Lost => break,
            _ => {}
        }
    }
    r.close(&w);
    let text = r.tape().to_text();
    std::fs::write(file, &text).unwrap_or_else(|e| stop(&format!("{file}: {e}")));
    println!("{} steps, {} bytes; recording took {:.1} us a step\n{}", r.tape().steps(), text.len(), took * 1e6 / r.tape().steps().max(1) as f64, stands(&w));
}

fn play(t: &Tape, to: u32, lifts: bool) {
    let Some((mut w, mut p)) = Player::new(t) else { stop("this build cannot begin that run") };
    let at = Instant::now();
    while p.at() < to && p.step(&mut w) { w.events.clear(); if lifts { w.lab_lifts(); } }
    println!("step {} of {}, played in {:.2}s\n{}", p.at(), t.steps(), at.elapsed().as_secs_f64(), stands(&w));
    if !p.tells() { println!("its marks were made by another count: nothing to be said of where it parts"); std::process::exit(1); }
    if let Some(d) = p.parted() { println!("parts {}", parts(d)); std::process::exit(1); }
    println!("the same as on the tape");
}

fn compare(a: &Tape, b: &Tape) {
    let d = a.differs(b);
    if d.start { println!("begun otherwise: {:?} and {:?}", a.start, b.start); }
    match d.input { Some(n) => println!("done otherwise from step {n}, of {} and {}", a.steps(), b.steps()), None => println!("the same was done, in {} steps", a.steps()) }
    if !d.told { println!("marked by another count: nothing to be said of what came of it"); }
    match &d.parted { Some(p) => println!("parts {}", parts(p)), None if d.told => println!("the same came of it, as far as both are marked"), None => {} }
    if d.start || d.input.is_some() || d.parted.is_some() || !d.told { std::process::exit(1); }
}
