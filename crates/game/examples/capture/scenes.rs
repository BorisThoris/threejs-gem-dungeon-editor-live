//! Many pictures on one device, for `scripts/eyes.mjs`: every scene begins as if the program had just been started for it, so its
//! pictures are the same to the byte whatever came before. And a run off a tape, as a film.
//!
//! A scene is a line `== NAME KIND WORDS..`: KIND `lab`, and the lines under it are the lab's script (its `shot`s name the
//! pictures), or `shot`, which makes the one picture NAME; the words are those of these commands. `#` begins a remark.
//! Beside every picture goes a `.txt` with a sum for each part of the world as it was then, to tell a rule that went another way from
//! a thing that is only drawn otherwise. A scene that cannot be done says so, and the rest go on.

use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// One of each there is, `kind name` to a line; for a creature also how tall and how wide it is, to stand back from it, and for a stuff its name in the lab.
pub fn names() {
    for k in gem_core::tries::MOBS { let (wide, tall) = gem_matter::plan(gem_core::ether::figure(k)).size; println!("creature {k:?} {tall:.2} {wide:.2}"); }
    for k in gem_matter::Stuff::ALL { println!("stuff {k:?} {}", k.row().name.replace(' ', "_")); }
    for k in gem_core::scene::Place::ALL { println!("room {}", k.name()); }
}

fn read(text: &str) -> Vec<(String, Args, String)> {
    let mut out: Vec<(String, Args, String)> = vec![];
    for l in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        if let Some(head) = l.strip_prefix("== ") {
            let mut w = head.split_whitespace().map(String::from);
            out.push((w.next().expect("a name"), Args(w.collect()), String::new()));
        } else { let s = &mut out.last_mut().expect("a scene before its script").2; s.push_str(l); s.push('\n'); }
    }
    out
}

pub fn all(a: &Args) {
    let dir = &a.0[1];
    std::fs::create_dir_all(dir).unwrap();
    let mut list = read(&std::fs::read_to_string(a.get("--script").expect("--script FILE")).unwrap());
    if let Some(w) = a.get("--only") { list.retain(|s| s.0.contains(w)); }
    // Any figure is worked out when it is first wanted, which must not be in the middle of somebody's scene.
    while !gem_matter::warm(std::time::Duration::MAX) {}
    let first = Studio::new(&Args(["shot", "--screen", "title", "--size", "640x360"].map(String::from).to_vec()));
    let (card, mut gfx, mut bad, start) = (first.gfx.info(), Some(first.gfx), 0, std::time::Instant::now());
    for (name, words, script) in &list {
        let done = catch_unwind(AssertUnwindSafe(|| opened(words))).and_then(|game| {
            let (w, h) = words.size();
            let mut s = Studio { gfx: gfx.take().expect("put back below").afresh(w, h), game, hud: !words.has("--no-hud"), device: Device::Keyboard, longest: 0., sums: true, with: vec![] };
            s.game.tools.timed = false;
            let done = catch_unwind(AssertUnwindSafe(|| match words.0[0].as_str() {
                "lab" => lab(&mut s, dir, script),
                "shot" => { s.wait(words); s.save(&format!("{dir}/{name}.png")); }
                k => panic!("no such kind of scene: {k}"),
            }));
            gfx = Some(s.gfx);
            done
        });
        // What went wrong has been printed by then, just above.
        if done.is_err() { bad += 1; println!("NOT DONE {name}"); }
    }
    println!("{} scenes in {:.1} s, {bad} could not be done | {card}", list.len(), start.elapsed().as_secs_f32());
}

/// What `save` puts beside a picture.
pub fn sums(w: &World) -> String { gem_core::tape::sums(w).iter().map(|(k, n)| format!("{} {n:016x}\n", k.replace(' ', "_"))).collect() }

/// Films a run off its tape, to the step, as its player saw it. The moments for which a blow holds the world still are not on a
/// tape, so it runs a little quicker than it was played.
/// A run of several, as `two` of `gem_link` writes it down, through the eyes of whoever sits at `--seat`. The sums at every so many steps
/// go to `--sums`, to be held against those of the machines that played it, and `--say` tells where in it there is something to see.
pub fn party(s: &mut Studio, a: &Args) {
    let text = std::fs::read_to_string(a.get("--party").unwrap()).expect("the run of a party");
    let mut run = gem_link::world::Again::new(&text).expect("the run of a party");
    let (seat, from, secs, mut n, mut reel) = (a.num("--seat", 0.) as usize, (a.num("--from", 0.) * 60.) as u32, a.num("--seconds", 60.), 0, None);
    s.game.bot = None;
    // Whoever came later has nothing to show from before: two takes of one run may begin at different steps.
    let (mut shown, mut first) = (false, from);
    while n < from + (secs * 60.) as u32 && let Some(given) = run.step() {
        n += 1;
        let mut heard = vec![];
        gem_link::party::Party::heard(&mut run.party, seat, &mut heard);
        if a.has("--say") && n % 300 == 0 {
            let w = run.party.world();
            let (p, q) = (w.seat(0), w.seat(w.seats() - 1));
            let foes = w.mobs.iter().filter(|m| !m.gone && !matches!(m.mode, gem_core::Mode::Dead | gem_core::Mode::Sleep) && (m.x - p.x).hypot(m.y - p.y) < 6.).count();
            println!("{:4} s, floor {}: {:3.0} apart, {foes} about the first, {} and {} lives{}", n / 60, w.depth, (p.x - q.x).hypot(p.y - q.y), p.lives, q.lives, if w.arena.is_some() { ", the arms turn" } else { "" });
        }
        // A little before it is wanted, so that the doors, fires and shades are as they would be.
        if n + 180 < from { continue; }
        let Some(mut w) = run.party.lend(seat) else { continue };
        w.events = heard;
        if shown { s.game.world = Some(w); } else { s.game.watch(w); shown = true; }
        let p = &s.game.world.as_ref().unwrap().player;
        let (yaw, i) = (given[seat].aim.unwrap_or(p.face), &given[seat]);
        // A bot looks where it strikes from one step to the next. Eyes take a moment.
        let turn = (yaw - s.game.view.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        s.game.view.yaw += turn * if n + 180 == from { 1. } else { 0.12 };
        s.game.view.pitch += (i.pitch - s.game.view.pitch) * 0.12;
        s.frame(1. / 60., Press::default());
        if n > from { if reel.is_none() { first = n; } reel.get_or_insert_with(|| Reel::new(s, &a.0[1], 60.)).take(s); }
        run.party.back(s.game.world.take().unwrap());
    }
    if let Some(r) = reel { r.cut(); }
    if let Some(f) = a.get("--sums") { std::fs::write(f, run.party.marks.iter().map(|(at, sum)| format!("{at} {sum:016x}\n")).collect::<String>()).unwrap(); }
    println!("steps {first} to {n} | {}", s.gfx.info());
}
pub fn tape(s: &mut Studio, a: &Args) {
    let file = a.get("--tape").unwrap();
    let tape = gem_core::tape::Tape::from_text(&std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"))).unwrap_or_else(|| panic!("{file} is not a whole tape"));
    let (w, mut run) = gem_core::tape::Player::new(&tape).expect("this build cannot begin that run");
    s.game.bot = None;
    s.game.watch(w);
    let (from, secs) = ((a.num("--from", 0.) * 60.) as u32, a.num("--seconds", f32::MAX));
    let to = if secs == f32::MAX { u32::MAX } else { from + (secs * 60.) as u32 };
    let mut reel = None;
    while run.at() < to && run.step(s.game.world.as_mut().unwrap()) {
        s.game.view = run.view();
        s.frame(1. / 60., Press::default());
        if run.at() > from { reel.get_or_insert_with(|| Reel::new(s, &a.0[1], 60.)).take(s); }
    }
    if let Some(r) = reel { r.cut(); }
    println!("steps {from} to {} of {} | {}", run.at(), tape.steps(), s.gfx.info());
    if !run.tells() { println!("its marks were made by another count: whether it is still the same run cannot be said"); }
    if let Some(p) = run.parted() { println!("NOT THE SAME RUN: it parts from the tape between step {} and step {}", p.from, p.to); }
}
