//! Is a run the same on every machine? `record <dir> <seeds>` has bots of every manner play and writes their tapes;
//! `play <file>...` does them again and says of each whether, where and in what it parts; `steps <file> <from> <to>` prints
//! every sum of a stretch, to be laid beside another machine's; `sums` goes over the functions of the machine's own library
//! and over what else could come out otherwise, one number for each; `floors <seeds>` and `lab` do so for floors as they are drawn
//! and for the lab at its worst, where no bot has to get there first.
//!
//! The same program runs as WebAssembly: `scripts/same.mjs` hands it the words and the files, and reads what it says.

use gem_core::play::Style;
use gem_core::rng::Rng;
use gem_core::tape::{Between, Player, Recorder, Start, Tape, sums};
use gem_core::*;
use gem_matter::same::{Alike, Same};
use std::fmt::Write;
use std::hint::black_box;

/// One tape again.
fn play(name: &str, text: &str) -> String {
    let Some(t) = Tape::from_text(text) else { return format!("{name}: not a tape of this version\n") };
    let Some((mut w, mut p)) = Player::new(&t) else { return format!("{name}: cannot begin\n") };
    let mut deepest = w.depth;
    while p.parted().is_none() && p.step(&mut w) { w.events.clear(); deepest = deepest.max(w.depth); }
    if !p.tells() { return format!("{name}: marked by another count\n"); }
    match p.parted() {
        Some(d) => format!("{name}: PARTS after step {} and by {} of {}: {}\n", d.from, d.to, t.steps(), d.parts.join(", ")),
        None => format!("{name}: the same, {} steps, down to floor {deepest}, {:?}, {:016x} {:016x}\n", p.at(), w.phase, all(&w), whole(&w)),
    }
}
/// Every sum after every step from `from` to `to`.
fn steps(text: &str, from: u32, to: u32) -> String {
    let mut o = String::new();
    let Some((mut w, mut p)) = Tape::from_text(text).as_ref().and_then(Player::new) else { return "no tape\n".into() };
    loop {
        if p.at() >= from { for (n, s) in sums(&w) { let _ = writeln!(o, "{} {n} {s:016x}", p.at()); } }
        if p.at() >= to || !p.step(&mut w) { return o; }
        w.events.clear();
    }
}

/// Numbers from everywhere: tiny, everyday, large and odd ones.
fn numbers() -> Vec<f32> {
    let mut r = Rng::new(20);
    let mut v = vec![0., -0., 1., -1., 0.5, 2., std::f32::consts::PI, -std::f32::consts::PI, 1e-30, 1e30, f32::MIN_POSITIVE, 1e-42];
    for k in 0..200_000 { v.push(match k % 4 { 0 => r.between(-4., 4.), 1 => r.between(-60., 60.), 2 => r.between(-1., 1.), _ => r.between(-1e4, 1e4) }); }
    v
}
fn machine() -> String {
    let v = numbers();
    let mut o = String::new();
    let mut sum = |name: &str, f: &dyn Fn(f32, f32) -> f32| {
        let h = v.iter().zip(v.iter().rev()).fold(0xcbf2_9ce4_8422_2325u64, |h, (a, b)| (h ^ f(black_box(*a), black_box(*b)).to_bits() as u64).wrapping_mul(0x100_0000_01b3).rotate_left(23));
        let _ = writeln!(o, "{name:12} {h:016x}");
    };
    // Ours, and below them the machine's, which may differ.
    sum("sine", &|a, _| a.sine());
    sum("cosine", &|a, _| a.cosine());
    sum("sine_cosine", &|a, _| { let (s, c) = a.sine_cosine(); s + c * 3. });
    sum("tangent", &|a, _| a.tangent());
    sum("arctangent", &|a, _| a.arctangent());
    sum("arctangent2", &|a, b| a.arctangent2(b));
    sum("arcsine", &|a, _| a.clamp(-1., 1.).arcsine());
    sum("arccosine", &|a, _| a.clamp(-1., 1.).arccosine());
    sum("hypotenuse", &|a, b| a.hypotenuse(b));
    sum("exponential", &|a, _| a.exponential());
    sum("logarithm2", &|a, _| a.abs().logarithm2());
    sum("logarithm", &|a, _| a.abs().logarithm());
    sum("power_of", &|a, b| a.abs().power_of(b.clamp(-3., 3.)));
    sum("cube_root", &|a, _| a.cube_root());
    sum("raised", &|a, b| a.clamp(-9., 9.).raised(black_box(b as i32 % 9)));
    sum("sin", &|a, _| a.sin());
    sum("cos", &|a, _| a.cos());
    sum("sin_cos", &|a, _| { let (s, c) = a.sin_cos(); s + c * 3. });
    sum("tan", &|a, _| a.tan());
    sum("atan", &|a, _| a.atan());
    sum("atan2", &|a, b| a.atan2(b));
    sum("asin", &|a, _| a.clamp(-1., 1.).asin());
    sum("hypot", &|a, b| a.hypot(b));
    sum("exp", &|a, _| a.clamp(-50., 50.).exp());
    sum("log2", &|a, _| a.abs().log2());
    sum("powf", &|a, b| a.abs().powf(b.clamp(-3., 3.)));
    sum("cbrt", &|a, _| a.cbrt());
    sum("powi 2", &|a, _| a.powi(2));
    sum("powi 3", &|a, _| a.powi(3));
    sum("powi 5", &|a, _| a.powi(5));
    sum("powi n", &|a, b| a.clamp(-9., 9.).powi(black_box(b as i32 % 9)));
    sum("sqrt", &|a, _| a.abs().sqrt());
    sum("rem_euclid", &|a, _| a.rem_euclid(std::f32::consts::TAU));
    sum("fract", &|a, _| a.fract());
    sum("round", &|a, _| a.round());
    sum("floor", &|a, _| a.floor());
    sum("a * b + a", &|a, b| a * b + a);
    sum("f64 back", &|a, b| (a as f64 * 1.1 / (b as f64 + 0.3)) as f32);
    sum("to i32", &|a, b| ((a * b) as i32 ^ (a as u8) as i32) as f32);
    // Which zero the larger of two zeros is, nobody promises; nor which bits are in what is no number.
    let z = |a: f32| if black_box(a) < 0. { -0. } else { 0f32 };
    sum("larger zero", &|a, b| z(a).larger(z(b)));
    sum("smaller zero", &|a, b| z(a).smaller(z(b)));
    sum("max of zeros", &|a, b| z(a).max(z(b)));
    sum("min of zeros", &|a, b| z(a).min(z(b)));
    sum("max with 0", &|a, _| z(a).max(0.));
    sum("max of 0", &|a, _| 0f32.max(z(a)));
    sum("clamp zeros", &|a, _| z(a).clamp(0., 1.));
    sum("0 / 0", &|a, _| { let n = black_box(a) * 0.; n / n });
    // Among equals an unstable sort leaves what order it likes, and it goes another way about things of another size.
    let ties = |by: fn(&mut Vec<(f32, usize)>)| { let mut r = Rng::new(3); let mut h = 0u64; for n in [5, 18, 30, 60, 200, 900] { let mut l: Vec<(f32, usize)> = (0..n).map(|k| (r.int(0, 6) as f32, k)).collect(); by(&mut l); for e in l { h = (h ^ e.1 as u64).wrapping_mul(0x100_0000_01b3).rotate_left(23); } } h };
    let _ = writeln!(o, "{:12} {:016x}", "stable ties", ties(|l| l.sort_by(|a, b| a.0.against(&b.0))));
    let _ = writeln!(o, "{:12} {:016x}", "sort ties", ties(|l| l.sort_unstable_by(|a, b| a.0.total_cmp(&b.0))));
    let _ = writeln!(o, "{:12} {:016x}", "select ties", ties(|l| { let n = l.len() / 2; l.select_nth_unstable_by(n, |a, b| a.0.total_cmp(&b.0)); }));
    o
}

fn all(w: &World) -> u64 { sums(w).iter().fold(0, |h: u64, s| h.rotate_left(7) ^ s.1) }
/// Everything a save keeps, to the last bit: what `sums` leaves out as well.
fn whole(w: &World) -> u64 { w.save_pack().iter().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3)) }
/// The first floors of so many seeds and the yards above them, as they are drawn, one number for ten seeds.
fn floors(n: u32) -> String {
    let mut o = String::new();
    for ten in 0..n.div_ceil(10) {
        let h = (ten * 10..ten * 10 + 10).fold(0u64, |h, seed| {
            let below = (1..=gem_core::tuning::FLOORS).fold(h, |h, depth| { let f = gem_core::map::Floor::generate(seed, depth, Default::default()); h.rotate_left(9) ^ rng::hash(&format!("{:?}{:?}{:?}{:?}", f.tiles, f.doors, f.things.iter().map(|t| (t.kind, t.x.to_bits(), t.y.to_bits(), t.face.to_bits(), t.n)).collect::<Vec<_>>(), f.rooms.iter().map(|r| (r.cx, r.cy)).collect::<Vec<_>>())) as u64 });
            below.rotate_left(9) ^ all(&World::above_with(seed, Delver::ALL[0], 7))
        });
        let _ = writeln!(o, "seeds {}0 to {}9 {h:016x}", ten, ten);
    }
    o
}
/// The lab at its worst: loads of everything, four pillars blown up under their roof, every made room with all let go, and the land in
/// each season and weather, twelve seconds each.
fn lab() -> String {
    let mut o = String::new();
    let mut go = |name: &str, mut w: World| {
        let _ = write!(o, "{name:14}");
        for k in 1..=720u32 {
            w.player.lives = 9;
            w.step(&Input { aim: Some(k as f32 * 0.02), attack: k % 40 == 0, shove: k % 170 == 0, mx: if k % 200 < 60 { 0.5 } else { 0. }, ..Default::default() });
            w.events.clear();
            if k % 180 == 0 { let _ = write!(o, " {:016x}", all(&w)); }
        }
        let _ = writeln!(o, " {:016x}  {} grains, {} pools, {} fires, {} fallen", whole(&w), w.grains.len(), w.pools.cells.len(), w.fires.len(), w.fallen.len());
    };
    for l in stress::Load::ALL { let mut w = World::lab(5); w.lab_load(l); go(l.name(), w); }
    let mut w = World::lab(5);
    w.mobs.clear();
    for (x, y) in [(6.5, 5.5), (12.5, 5.5), (6.5, 9.5), (12.5, 9.5)] { w.lab_pillar(x, y); w.lab_bomb(x + 1., y); }
    go("a roof falls", w);
    for m in made::Made::ALL {
        let mut w = World::lab_room(5, m);
        if let Some(s) = w.stores.first().map(|s| s.gate) { w.lab_open(s); }
        w.lab_light(9.5, 6.5);
        w.lab_bomb(8.5, 6.5);
        go(m.name(), w);
    }
    for (k, name) in ["spring rain", "summer storm", "autumn mist", "winter snow"].into_iter().enumerate() {
        let mut w = World::above_with(20 + k as u32, Delver::ALL[k % Delver::ALL.len()], 7);
        w.lab_year(k as f32 + 0.5);
        let (wet, wind) = ([0.7, 1., 0.2, 0.][k], [1., 6., 0.5, 3.][k]);
        w.sky.fix(Some(sky::Weather { hour: [7., 14., 18., 23.][k], cloud: 0.9, rain: wet, snow: (k == 3) as u32 as f32, mist: 0.3, wind, warm: [9., 24., 8., -6.][k], ..Default::default() }));
        go(name, w);
    }
    o
}

/// `(name, text)` of every tape: six manners of playing, four delvers, below and from the yard, and what a menu does on the way.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn record(seeds: u32, mut each: impl FnMut(String, String)) {
    for seed in 0..seeds {
        let (style, delver) = (Style::ALL[seed as usize % 6], Delver::ALL[(seed as usize / 6 + seed as usize) % Delver::ALL.len()]);
        let start = if seed % 5 == 4 { Start::Above { seed, delver, open: 7 } } else { Start::New { seed, delver } };
        let mut w = start.world().expect("a run");
        let mut r = Recorder::new(start, &w).expect("a run");
        let mut bot = style.player();
        for n in 1..60 * 60 * 25u32 {
            let does = match n { _ if w.phase == Phase::Crossroads => Some(if seed % 2 == 0 { Between::FaceCrown } else { Between::ClimbOut }), _ if n % 4001 == 0 => Some(Between::UseItem(0)), _ if n % 5003 == 0 => Some(Between::Swap(0, 1)), _ => None };
            if let Some(b) = does { b.on(&mut w); r.between(b, &w); }
            let i = bot.play(&w);
            w.step(&i);
            w.events.clear();
            r.step(&i, None, &w);
            if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
        }
        r.close(&w);
        each(format!("{seed:02}-{style:?}.tape"), r.tape().to_text());
    }
}

/// `words` as on a command line, with `files` read already.
fn run(words: &[&str], files: &[(&str, &str)]) -> String {
    match words {
        ["play", ..] => files.iter().map(|f| play(f.0, f.1)).collect(),
        ["steps", _, from, to] => steps(files[0].1, from.parse().expect("a step"), to.parse().expect("a step")),
        ["sums"] => machine(),
        ["floors", n] => floors(n.parse().expect("how many")),
        ["lab"] => lab(),
        _ => "record <dir> <seeds> | play <file>... | steps <file> <from> <to> | sums | floors <seeds> | lab\n".into(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|a| &a[..]).collect();
    if let ["record", dir, seeds] = words[..] { return record(seeds.parse().expect("how many"), |name, text| { println!("{name}: {} bytes", text.len()); std::fs::write(format!("{dir}/{name}"), text).expect("written") }); }
    let named = match words[..] { ["play", ..] => &args[1..], ["steps", ..] => &args[1..2], _ => &[] };
    let short = |f: &str| f.rsplit(['/', '\\']).next().unwrap_or("").to_string();
    // One at a time, so that something is said on the way.
    for (k, f) in named.iter().enumerate() {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{f}: {e}"));
        if k == 0 || words[0] == "play" { print!("{}", run(&words, &[(&short(f), &text)])); }
    }
    if named.is_empty() { print!("{}", run(&words, &[])); }
}

#[cfg(target_arch = "wasm32")]
fn main() {}
/// Room for `n` bytes, which `asked` takes back.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn room(n: usize) -> *mut u8 { Box::into_raw(vec![0u8; n].into_boxed_slice()).cast() }
/// The words, one to a line; after an empty line the name of a file, and after that its text. Answers with where the answer is; its first four bytes are how long.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub extern "C" fn asked(at: *mut u8, n: usize) -> *mut u8 {
    // Safety: `room` gave out just this.
    let text = String::from_utf8(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, n)) }.into_vec()).unwrap_or_default();
    let (words, rest) = text.split_once("\n\n").unwrap_or((&text, ""));
    let words: Vec<&str> = words.lines().collect();
    let said = run(&words, &rest.split_once('\n').into_iter().collect::<Vec<_>>());
    let mut out = (said.len() as u32).to_le_bytes().to_vec();
    out.extend(said.bytes());
    Box::into_raw(out.into_boxed_slice()).cast()
}
