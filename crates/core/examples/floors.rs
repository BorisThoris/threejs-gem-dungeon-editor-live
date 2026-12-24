//! Draws floors to look at: `cargo run --release -p gem_core --example floors -- <folder> <first seed> <how many> [depth]`. At depth 0 it is the lab's cavern.
//! Three PNGs per floor: everything that is on it once it is opened, with a legend, lit where something burns; (-h) how high the
//! ceilings are, with a line at every step of the ground; and (-g) what the ground is like. What the drawing measures goes to the terminal, and `floors.txt` has a
//! line for every floor, for a program to read. The rest is asked for behind that:
//!
//! - `--world STEPS`: the bot plays so many steps first (60 to a second), or as many as it stays on that floor.
//! - `--find WORDS`: only the floors that have it, many to a sheet, with it ringed: a thing, creature, made room, stuff, door or
//!   secret by name. Commas between several, and a floor must have them all. `made:nest` says which kind of nest.
//! - `--sheet`: many to a sheet, without looking for anything.
//! - `--most N`: draw no more than so many on sheets (24). All of them are looked at and in the text all the same.
//! - `--check`: draw nothing, and fail if there is anything that has no look of its own in `floors/plan.rs`.
//!
//! Which of seeds 1 to 200 has a smithy on depth 2: `floors <folder> 1 200 2 --find smithy`.
use gem_core::bot::Bot;
use gem_core::delve::{measure, rate};
use gem_core::map::*;
use gem_core::{Delver, Phase, World};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[path = "floors/plan.rs"]
mod plan;
use plan::*;

const S: i32 = 8;
/// Pixels to a tile: a floor by itself, and one of many.
const BIG: i32 = 16;
const LITTLE: i32 = 6;
const ACROSS: usize = 3;
const PAGE: usize = 6;

/// Ceilings from blue (low) to white (high); the ground's steps as lines, warm where it rises and cold where it sinks.
fn heights(f: &Floor) -> Page {
    let mut p = Page::new(f.w * S, f.h * S, [0; 3]);
    for y in 0..f.h { for x in 0..f.w {
        let i = (y * f.w + x) as usize;
        if !f.tiles[i].open() { continue; }
        let c = ((f.ceil[i] - 2.4) / 2.2 * 200.) as i32;
        p.rect(x * S, y * S, S, S, [(c + 10).clamp(0, 255) as u8, (c + 25).clamp(0, 255) as u8, (c / 2 + 90).clamp(0, 255) as u8]);
        let g = f.ground[i];
        if g != 0. { p.rect(x * S + 2, y * S + 2, 4, 4, if g > 0. { [90 + (g * 220.) as u8, 60, 20] } else { [10, 60, 90 + (-g * 200.) as u8] }); }
        if f.ground[i + 1] != g && f.tiles[i + 1].open() { p.rect(x * S + S - 1, y * S, 1, S, [255, 60, 60]); }
        if f.ground[i + f.w as usize] != g && f.tiles[i + f.w as usize].open() { p.rect(x * S, y * S + S - 1, S, 1, [255, 60, 60]); }
    } }
    p
}

/// What the ground is like (`gem_core::nature`): blue where it is wet, red where it is hot, yellow for ore and green for ether, faint
/// through the rock. Water has a light middle, a vein a bright one.
fn ground(f: &Floor) -> Page {
    let mut p = Page::new(f.w * S, f.h * S, [0; 3]);
    for y in 0..f.h { for x in 0..f.w {
        let (i, n) = ((y * f.w + x) as usize, f.nature.has(x as f32, y as f32));
        let lit = if f.tiles[i].open() { 1. } else { 0.4 };
        p.rect(x * S, y * S, S, S, std::array::from_fn(|k| ((40. + [[20., 90., 255.], [255., 50., 20.], [190., 170., 0.], [0., 210., 90.]].iter().zip(n).map(|(c, n)| c[k] * n * n).sum::<f32>()) * lit).min(255.) as u8));
        if f.tiles[i] == Tile::Water { p.rect(x * S + 2, y * S + 2, 4, 4, [230, 240, 255]); }
    } }
    for t in f.things.iter().filter(|t| t.kind == ThingKind::Vein) { let (x, y) = ((t.x * S as f32) as i32, (t.y * S as f32) as i32); p.rect(x - 5, y - 5, 10, 10, [0; 3]); p.rect(x - 3, y - 3, 6, 6, [60, 255, 230]); }
    p
}

/// A floor as it is when somebody first comes down to it.
fn open(seed: u32, depth: u32) -> World {
    match depth {
        0 => World::lab_on(Floor::cavern(seed)),
        1 => World::new(seed, Delver::ALL[0]),
        d if d > gem_core::tuning::FLOORS => World::lab_on(Floor::crown_chamber(seed)),
        // Below the first, a floor opened by itself is the lab's: the heat of a run stays at nothing there.
        d => World::lab_on(Floor::generate(seed, d, Options::default())),
    }
}
/// The same after the bot has played on it. When it takes the stair, the floor is gone: it is played again up to there.
fn plan(seed: u32, depth: u32, steps: usize) -> Plan {
    let play = |steps: usize| {
        let (mut w, mut bot, mut trail, mut n) = (open(seed, depth), Bot::new(true), vec![], 0);
        while n < steps && w.phase == Phase::Play {
            if n % 6 == 0 { trail.push((w.player.x, w.player.y)); }
            let i = bot.play(&w);
            w.step(&i);
            w.events.clear();
            n += 1;
        }
        trail.push((w.player.x, w.player.y));
        (n, w, trail)
    };
    let mut done = play(steps);
    if !matches!(done.1.phase, Phase::Play | Phase::Lost) { done = play(done.0 - 1); }
    Plan::of(&done.1, done.2, (done.0, steps))
}

/// What somebody is looking for, and which sorts of thing go by that name.
struct Want { word: String, sort: Option<String>, whole: bool }
impl Want {
    /// `known`: every name there could be. One of them is meant exactly; anything else may be part of what is said of a thing.
    fn read(s: &str, known: &[(&str, String)]) -> Want {
        let s = s.trim().to_lowercase();
        let (sort, word) = match s.split_once(':') { Some((a, b)) => (Some(a.to_string()), b.to_string()), None => (None, s) };
        let as_stuff = gem_matter::Stuff::ALL.into_iter().find(|k| format!("{k:?}").to_lowercase() == word && known.contains(&("stuff", k.row().name.into())));
        let fits = |k: &&(&str, String)| k.1 == word && sort.as_ref().is_none_or(|s| s == k.0);
        let meant: Vec<_> = known.iter().filter(fits).map(|k| format!("{}:{}", k.0, k.1)).collect();
        if meant.len() > 1 { eprintln!("\"{word}\" is any of {}: put one of these for one only", meant.join(", ")); }
        match as_stuff { Some(k) if meant.is_empty() => Want { word: k.row().name.into(), sort: Some("stuff".into()), whole: true }, _ => Want { word, sort, whole: !meant.is_empty() } }
    }
    fn is(&self, s: &Seen) -> bool {
        let part = |t: &str| format!(" {} ", t.to_lowercase().replace(',', "")).contains(&format!(" {} ", self.word));
        !s.away && self.sort.as_ref().is_none_or(|k| k == s.sort) && if self.whole { s.name == self.word } else { part(&s.name) || part(&s.more) }
    }
}

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |name: &str, takes: bool| { let i = a.iter().position(|s| s == name)?; a.remove(i); if takes { if i < a.len() { Some(a.remove(i)) } else { stop(&format!("{name} wants something behind it")) } } else { Some(String::new()) } };
    let number = |s: String| s.parse::<usize>().unwrap_or_else(|_| stop(&format!("{s} is no number")));
    let steps = flag("--world", true).map_or(0, number);
    let (find, check, sheet) = (flag("--find", true), flag("--check", false).is_some(), flag("--sheet", false).is_some());
    let most = flag("--most", true).map_or(24, number);
    if let Some(s) = a.iter().find(|s| s.starts_with("--")) { stop(&format!("{s} is nothing this knows")); }
    if !(3..=4).contains(&a.len()) { stop("floors <folder> <first seed> <how many> [depth] [--world STEPS] [--find WORDS] [--sheet] [--most N] [--check]"); }
    let (dir, from, many) = (&a[0], number(a[1].clone()) as u32, number(a[2].clone()) as u32);
    let depths = a.get(3).map_or(vec![1, 2, 3], |d| vec![number(d.clone()) as u32]);
    if depths.iter().any(|d| !(0..=gem_core::tuning::FLOORS + 1).contains(d)) { stop("there are floors 1 to 3, 4 is the Crown Chamber, and 0 the lab's cavern"); }
    let known = names();
    let wants: Vec<Want> = find.iter().flat_map(|f| f.split(',')).map(|w| Want::read(w, &known)).collect();
    let one_by_one = !sheet && wants.is_empty() && !check;
    std::fs::create_dir_all(dir).unwrap_or_else(|e| stop(&format!("{dir}: {e}")));

    let began = std::time::Instant::now();
    let jobs: Vec<(u32, u32)> = (0..many).flat_map(|k| depths.iter().map(move |d| (from.wrapping_add(k), *d))).collect();
    let next = AtomicUsize::new(0);
    let job = |k: usize| {
        let (seed, depth) = jobs[k];
        let p = plan(seed, depth, steps);
        let found: Vec<&Seen> = p.seen.iter().filter(|s| wants.iter().any(|w| w.is(s))).collect();
        if !wants.iter().all(|w| found.iter().any(|s| w.is(s))) { return None; }
        let mut say = String::new();
        if one_by_one {
            let f = &p.floor;
            p.page(BIG, &[]).save(&format!("{dir}/{seed}-{depth}.png"));
            heights(f).save(&format!("{dir}/{seed}-{depth}-h.png"));
            ground(f).save(&format!("{dir}/{seed}-{depth}-g.png"));
            if p.rate.is_some() { let m = measure(f); say = format!("{seed}-{depth} {}x{} score {:.1} {m:?}\n", f.w, f.h, rate(f, &m)); }
            say += &format!("   a {:?}, its wings {:?}", f.plan.house, f.plan.wings.iter().skip(1).map(|w| w.purpose).collect::<Vec<_>>());
            for r in &f.rooms { let s = f.site(r.id); say += &format!("\n   {:>2} {:<26} {:?} {:?} {:?} wing {} {:?} {} at {},{} {}x{}, to {:?}", r.id, r.name, r.kind, s.shape, s.purpose, s.wing, r.biome, f.room_bent(r.id).map_or("-", |b| b.name()), r.x + r.w / 2, r.y + r.h / 2, r.w, r.h, r.links); }
        }
        Some((k, p.line(&found), p.strangers(), say, (sheet && k < most || !wants.is_empty()).then_some(p)))
    };
    // Four at a time, and in order again at the end.
    let mut all: Vec<_> = std::thread::scope(|s| (0..4).map(|_| s.spawn(|| { let mut out = vec![]; loop { let k = next.fetch_add(1, Relaxed); if k >= jobs.len() { return out; } out.extend(job(k)); } })).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().expect("a floor could not be drawn")).collect());
    all.sort_by_key(|a| a.0);
    let text: String = all.iter().map(|a| a.1.clone() + "\n").collect();
    if !check { std::fs::write(format!("{dir}/floors.txt"), &text).unwrap_or_else(|e| stop(&format!("{dir}/floors.txt: {e}"))); }
    if one_by_one { for a in &all { println!("{}", a.3); } } else if !check { print!("{text}"); }

    if !one_by_one && !check {
        let plans: Vec<&Plan> = all.iter().filter_map(|a| a.4.as_ref()).take(most).collect();
        for (n, some) in plans.chunks(PAGE).enumerate() { let path = format!("{dir}/sheet-{}.png", n + 1); page_of(some, &wants).save(&path); println!("{path}"); }
        if all.len() > plans.len() { println!("{} more are in the text and not on a sheet: --most draws more", all.len() - plans.len()); }
    }
    let took = began.elapsed().as_secs_f32();
    if let Some(f) = &find {
        println!("{} of {} floors looked at have {f} (seeds {from} to {}, depth {}): {took:.1} s", all.len(), jobs.len(), from.wrapping_add(many).wrapping_sub(1), depths.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(", "));
        let odd: Vec<&str> = wants.iter().filter(|w| !w.whole).map(|w| &w.word[..]).collect();
        if all.is_empty() && !odd.is_empty() { stop(&format!("and there may be no such name as {}. These there are: {}", odd.join(", "), known.iter().map(|k| format!("{}:{}", k.0, k.1)).collect::<Vec<_>>().join(", "))); }
    } else { println!("{} floors: {took:.1} s", jobs.len()); }
    let mut odd: Vec<&String> = all.iter().flat_map(|a| &a.2).collect();
    odd.sort();
    odd.dedup();
    if !odd.is_empty() { eprintln!("no look of their own in examples/floors/plan.rs: {}", odd.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")); if check { std::process::exit(1); } }
}
fn stop(s: &str) -> ! { eprintln!("{s}"); std::process::exit(2) }

/// Several floors, each with what it is under it, and at the foot what their marks mean.
fn page_of(plans: &[&Plan], wants: &[Want]) -> Page {
    let found = |p: &Plan| p.seen.iter().filter(|s| wants.iter().any(|w| w.is(s))).cloned().collect::<Vec<Seen>>();
    let across = ACROSS.min(plans.len());
    let (gap, under) = (16, 74);
    let wide_ = plans.iter().map(|p| p.bounds().2 * LITTLE).max().unwrap_or(0).max(440) + gap;
    let rows: Vec<i32> = plans.chunks(across).map(|r| r.iter().map(|p| p.bounds().3 * LITTLE).max().unwrap_or(0)).collect();
    let w = wide_ * across as i32 + gap;
    let (key, tall) = key(plans, w - gap * 2);
    let mut p = Page::new(w, rows.iter().map(|r| r + under).sum::<i32>() + tall + gap, [8, 8, 12]);
    let mut y = gap / 2;
    for (r, some) in plans.chunks(across).enumerate() {
        for (c, plan) in some.iter().enumerate() {
            let x = gap + c as i32 * wide_;
            let has = found(plan);
            plan.draw(&mut p, x, y, LITTLE, true, &has.iter().collect::<Vec<_>>());
            let to = p.text(x, y + rows[r] + 2, 2, [255; 3], &plan.title());
            if !has.is_empty() { p.text(to + 16, y + rows[r] + 2, 2, [255, 240, 60], &format!("{} ringed", has.len())); }
            for (n, l) in wrap(&kinds(&plan.floor), wide_ - gap * 2, 2).iter().take(2).enumerate() { p.text(x, y + rows[r] + 24 + n as i32 * 20, 2, [170, 166, 180], l); }
        }
        y += rows[r] + under;
    }
    for (x, dy, l, name) in key { p.sign(&l, gap + x, y + dy, &name); }
    p
}
/// The kinds of room on a floor, how many of each, and the made ones by name.
fn kinds(f: &Floor) -> String {
    let mut out: Vec<(String, usize)> = vec![];
    for r in &f.rooms { let k = f.made_of(r.id).map_or(format!("{:?}", r.kind).to_lowercase(), |m| m.name().to_uppercase()); match out.iter_mut().find(|o| o.0 == k) { Some(o) => o.1 += 1, None => out.push((k, 1)) } }
    out.iter().map(|(k, n)| if *n > 1 { format!("{n} {k}") } else { k.clone() }).collect::<Vec<_>>().join(", ")
}
fn wrap(s: &str, w: i32, k: i32) -> Vec<String> {
    let mut out = vec![String::new()];
    for q in s.split(' ') { let l = out.last_mut().expect("there is one"); if !l.is_empty() && wide(l, k) + wide(q, k) + 8 > w { out.push(q.into()); } else { if !l.is_empty() { l.push(' '); } l.push_str(q); } }
    out
}
type Sign = (i32, i32, Seen, String);
/// Every mark that is on any of them, once, in rows as wide as the page.
fn key(plans: &[&Plan], w: i32) -> (Vec<Sign>, i32) {
    let mut of: Vec<&Seen> = vec![];
    for s in plans.iter().flat_map(|p| &p.seen).filter(|s| !s.away && !matches!(s.sort, "room" | "made")) { if !of.iter().any(|o| (o.sort, &o.name, o.look) == (s.sort, &s.name, s.look)) { of.push(s); } }
    of.sort_by_key(|s| (!s.strange, s.sort, s.name.clone()));
    let (mut x, mut y, mut out) = (0, 0, vec![]);
    for s in &of {
        let twice = of.iter().any(|o| (o.sort, &o.name) == (s.sort, &s.name) && o.look != s.look);
        let name = if s.sort == "door" && s.name != "door" { format!("{} door", s.name) } else if twice && !s.more.is_empty() { format!("{} ({})", s.name, s.more) } else { s.name.clone() };
        let need = 24 + wide(&name, 2) + 18;
        if x + need > w { (x, y) = (0, y + 21); }
        out.push((x, y, (*s).clone(), name));
        x += need;
    }
    (out, y + 21)
}
