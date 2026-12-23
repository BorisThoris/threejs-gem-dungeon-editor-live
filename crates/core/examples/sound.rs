//! The way of sound, measured and drawn: `cargo run --release -p gem_core --example sound -- [folder]`.
//!
//! First a table: what a fan of so many specks costs, and how far its answer is from that of 2048. Then what a noise leaves by the
//! length of the way today's rules go, set beside theirs. Then pictures from above, one for each place: the
//! specks as lines, brighter where they are strong, and beside them how loud it is in every tile. Time is what this thread
//! has worked, natively; a browser and a tablet are not in it.
use gem_core::map::*;
use gem_core::nav::{FAR, Field};
use gem_core::soundway::{Heard, Soundway};
use gem_core::tuning::soundway::{EARSHOT, SPECKS};
use gem_core::{Delver, World};
use gem_matter::Stuff;

#[path = "floors/plan.rs"]
#[allow(dead_code)]
mod plan;
use plan::Page;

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
/// The least of a few goes: the rest is the machine.
fn least(mut go: impl FnMut()) -> f64 { (0..7).map(|_| { let was = worked(); go(); worked() - was }).fold(f64::MAX, f64::min) }
/// The middle one, and the one that so many in a hundred are under.
fn at(v: &mut [f32], hundred: usize) -> f32 { if v.is_empty() { return f32::NAN; } v.sort_by(f32::total_cmp); v[(v.len() - 1) * hundred / 100] }

const MOST: u32 = 2048;
/// Today's ears go this far for a bomb.
const REACH: u16 = 34;

struct Case { w: World, from: Vec<(f32, f32)>, deaf: Vec<bool> }
/// Floors of a run as they are when somebody comes down, and eight places on each where a noise is made.
fn cases() -> Vec<Case> {
    (0..12u32).map(|k| {
        let depth = k % 4 + 1;
        let w = if depth == 1 { World::new(k + 1, Delver::ALL[0]) } else { World::lab_on(Floor::generate(k + 1, depth, Options::default())) };
        let f = &w.floor;
        let open: Vec<usize> = (0..f.tiles.len()).filter(|i| f.tiles[*i].open() && f.flags[*i] & (SOLID | OPAQUE) == 0).collect();
        let from = (0..8).map(|n| { let i = open[(n * 2 + 1) * open.len() / 16] as i32; ((i % f.w) as f32 + 0.5, (i / f.w) as f32 + 0.5) }).collect();
        let deaf = f.flags.iter().map(|g| g & SOLID != 0 && g & OPAQUE != 0).collect();
        Case { from, deaf, w }
    }).collect()
}

fn table(cases: &[Case]) {
    println!("{} floors, 8 noises on each, against {MOST} specks. Ears: every open tile that a bomb reaches with those ({REACH} tiles).", cases.len());
    println!("{:>7} {:>13} {:>13} {:>13} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9}", "specks", "8 bombs, ms", "worst floor", "8 blows, ms", "off by", "9 in 10", "99th", "nothing", "other at", "other at");
    println!("{:>7} {:>13} {:>13} {:>13} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9}", "", "reach 34", "ms", "reach 10", "tiles", "tiles", "tiles", "%", "7, %", "11, %");
    let ears: Vec<Vec<(f32, f32)>> = cases.iter().map(|c| { let f = &c.w.floor; (0..f.tiles.len()).filter(|i| f.tiles[*i].open()).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).collect() }).collect();
    let (mut s, mut s2) = (Soundway::default(), Soundway::default());
    let mut all = |n: u32| -> Vec<Vec<Vec<Heard>>> { cases.iter().zip(&ears).map(|(c, e)| c.from.iter().map(|p| { s.sends(&c.w, p.0, p.1, REACH as f32, n); e.iter().map(|q| s.heard(&c.w.floor, q.0, q.1)).collect() }).collect()).collect() };
    let truth = all(MOST);
    for n in [16, 32, 64, 128, 256] {
        let ours = all(n);
        let (mut off, mut none, mut other, mut many) = (vec![], 0, [0, 0], [0, 0, 0]);
        for (t, o) in truth.iter().flatten().flatten().zip(ours.iter().flatten().flatten()) {
            if t.far > REACH as f32 { continue; }
            many[2] += 1;
            if o.far.is_infinite() { none += 1; } else { off.push((o.far - t.far).abs()); }
            // Of those who hear it with either, the share who hear it with one only.
            for (k, r) in [7., 11.].into_iter().enumerate() { if t.far <= r || o.far <= r { many[k] += 1; } if (t.far <= r) != (o.far <= r) { other[k] += 1; } }
        }
        let ms = |reach: f32| -> Vec<f64> { cases.iter().map(|c| { let mut s = Soundway::default(); s.looks(&c.w); least(|| for p in &c.from { s.sends(&c.w, p.0, p.1, reach, n); }) }).collect() };
        let (mean, most) = (|v: &[f64]| v.iter().sum::<f64>() / v.len() as f64, |v: &[f64]| v.iter().fold(0., |a: f64, b| a.max(*b)));
        let (bombs, blows) = (ms(REACH as f32), ms(10.));
        let hundred = |k: i32, of: i32| k as f32 * 100. / of as f32;
        println!("{n:>7} {:>13.3} {:>13.3} {:>13.3} {:>9.2} {:>9.2} {:>9.2} {:>9.1} {:>9.1} {:>9.1}", mean(&bombs), most(&bombs), mean(&blows), at(&mut off, 50), at(&mut off, 90), at(&mut off, 99), hundred(none, many[2]), hundred(other[0], many[0]), hundred(other[1], many[1]));
    }
    // Who of those the most specks reach are missed by the few, by how near they are to the end of a bomb's reach.
    let ours = all(SPECKS);
    let mut by = [[0; 3]; 7];
    for (t, o) in truth.iter().flatten().flatten().zip(ours.iter().flatten().flatten()).filter(|p| p.0.far <= REACH as f32) {
        let b = &mut by[(t.far / 5.) as usize];
        *b = [b[0] + 1, b[1] + o.far.is_infinite() as i32, b[2] + (o.far > t.far + 5.) as i32];
    }
    println!("\nas far as (tiles, {MOST} specks): ears, missed by {SPECKS}, more than 5 tiles farther off for them");
    for (k, b) in by.iter().enumerate() { println!("{:>3} to {:<3} {:>7} {:>6} {:>6}", k * 5, k * 5 + 5, b[0], b[1], b[2]); }
    // For noises of every reach, up to how far the player's ears ask: nobody within half of it may be left out. Half by the most
    // specks, and half by today's walk with every shut door in the way of it.
    println!("\nwho misses a noise within half of its reach: by {MOST} specks, and by the walk through open ways only; and the share of all open places not reached");
    for reach in [7., 10., 14., 22., REACH as f32, EARSHOT] { for n in [SPECKS / 2, SPECKS] {
        let (mut near, mut miss, mut none, mut every) = ([0, 0], [0, 0], 0, 0);
        for ((c, e), t) in cases.iter().zip(&ears).zip(&truth) {
            let shut: Vec<bool> = c.w.floor.flags.iter().map(|g| g & OPAQUE != 0).collect();
            let mut walk = Field::new(&c.w.floor);
            for (p, t) in c.from.iter().zip(t) {
                s2.sends(&c.w, p.0, p.1, reach, n);
                walk.flood(p.0, p.1, &shut, reach as u16);
                for (q, t) in e.iter().zip(t) {
                    let far = s2.heard(&c.w.floor, q.0, q.1).far;
                    every += 1;
                    none += far.is_infinite() as i32;
                    let d = walk.at(q.0, q.1);
                    for (k, is) in [t.far <= reach * 0.5, d != FAR && d as f32 <= reach * 0.5].into_iter().enumerate() { if is { near[k] += 1; miss[k] += (far > reach) as i32; } }
                }
            }
        }
        let ms = cases.iter().map(|c| { let p = c.from[3]; least(|| s2.sends(&c.w, p.0, p.1, reach, n)) }).fold(0., f64::max);
        println!("reach {reach:>4}, {n} specks: {} of {}, {} of {}; {:.1} % not reached; one takes {ms:.3} ms on the worst floor", miss[0], near[0], miss[1], near[1], none as f32 * 100. / every as f32);
    } }
    let flood = cases.iter().map(|c| { let mut walk = Field::new(&c.w.floor); least(|| for p in &c.from { walk.flood(p.0, p.1, &c.deaf, REACH); }) }).sum::<f64>() / cases.len() as f64;
    let new = cases.iter().map(|c| least(|| Soundway::default().looks(&c.w))).fold(0., f64::max);
    let again = cases.iter().map(|c| { let mut w = World::lab_on(c.w.floor.clone()); let mut s = Soundway::default(); s.looks(&w); let mut k = 0; for p in c.from.iter().cycle().take(400) { k += 1; w.lab_pour(Stuff::Water, p.0 + (k % 7) as f32 * 0.25, p.1 + (k % 5) as f32 * 0.25); } least(|| { w.pools.rev += 1; s.looks(&w); }) }).fold(0., f64::max);
    println!("today's way for the same 8 bombs: {flood:.3} ms. A new floor, once: {new:.3} ms. Something spilt since the last noise: {again:.3} ms. An answer for the ears of the player: {:.3} ms.", { let c = &cases[0]; let mut s = Soundway::default(); s.looks(&c.w); least(|| { s.answers(&c.w, c.from[0].0, c.from[0].1, SPECKS); }) });

    println!("\nsteps of today's way, and as far as so many tiles for {SPECKS} specks (one in ten under, middle, one in ten over), and the share that hears nothing, %");
    let mut by: Vec<Vec<f32>> = vec![vec![]; REACH as usize + 1];
    for ((c, e), t) in cases.iter().zip(&ears).zip(&ours) { for (p, t) in c.from.iter().zip(t) {
        let mut walk = Field::new(&c.w.floor);
        walk.flood(p.0, p.1, &c.deaf, REACH);
        for (q, h) in e.iter().zip(t) { let d = walk.at(q.0, q.1); if d != FAR { by[d as usize].push(h.far); } }
    } }
    for d in [1, 2, 3, 4, 5, 7, 9, 11, 14, 18, 22, 28, 34] {
        let l = &mut by[d];
        let none = l.iter().filter(|v| v.is_infinite()).count() as f32 * 100. / l.len() as f32;
        println!("{d:>4} {:>8.1} {:>8.1} {:>8.1} {none:>8.1}   of {}", at(l, 10), at(l, 50), at(l, 90), l.len());
    }
}

/// From above: what the specks do, and how loud it is.
fn picture(path: &str, title: &str, w: &World, at: (f32, f32), ear: (f32, f32)) {
    const S: i32 = 22;
    let f = &w.floor;
    let mut s = Soundway::default();
    s.drawn = Some(vec![]);
    s.sends(w, at.0, at.1, REACH as f32, SPECKS);
    let legs = s.drawn.take().unwrap();
    // As much of the floor as is within ten tiles.
    let (x0, y0) = (((at.0 + ear.0) / 2.) as i32 - 13, ((at.1 + ear.1) / 2.) as i32 - 10);
    let (wide, high) = (26, 20);
    let (head, gap) = (84, 16);
    let mut p = Page::new(wide * S * 2 + gap, high * S + head, [8, 8, 12]);
    let ground = |p: &mut Page, ox: i32, i: usize, x: i32, y: i32, loud: Option<f32>| {
        let (px, py) = (ox + (x - x0) * S, head + (y - y0) * S);
        let shut = f.tiles[i].open() && f.flags[i] & OPAQUE != 0;
        let c = if shut { [150, 96, 40] } else if !f.tiles[i].open() { [70, 70, 84] } else if let Some(d) = loud {
            // As far as a bomb is heard, dark, to right here, bright; with an edge every five tiles.
            if d > REACH as f32 { return p.rect(px, py, S, S, [16, 16, 24]); }
            let k = 1. - (d / 5.).floor() * 5. / REACH as f32;
            [(255. * (k * 1.6).min(1.)) as u8, (235. * (k * k)) as u8, (70. + 120. * (1. - (k * 2. - 1.).abs())) as u8]
        } else { [24, 24, 32] };
        p.rect(px, py, S, S, c);
        let n = w.growth.on(x, y, |_| true).min(16.) as i32;
        if loud.is_none() { for k in 0..n { p.rect(px + 2 + k % 4 * 5, py + 2 + k / 4 * 5, 2, 2, [60, 130, 50]); } }
    };
    for y in y0..y0 + high { for x in x0..x0 + wide {
        if x < 0 || y < 0 || x >= f.w || y >= f.h || f.tiles[(y * f.w + x) as usize] == Tile::Void { continue; }
        let i = (y * f.w + x) as usize;
        ground(&mut p, 0, i, x, y, None);
        let h = s.heard(f, x as f32 + 0.5, y as f32 + 0.5);
        ground(&mut p, wide * S + gap, i, x, y, Some(h.far));
    } }
    let put = |x: f32, y: f32| ((x - x0 as f32) * S as f32, (y - y0 as f32) * S as f32 + head as f32);
    for l in &legs {
        let (a, b) = (put(l.a.0, l.a.1), put(l.b.0, l.b.1));
        let n = (a.0 - b.0).abs().max((a.1 - b.1).abs()).ceil().max(1.);
        let k = l.left.clamp(0.1, 1.);
        // Straight from the noise it is white; thrown back, the colour of a lamp, then red.
        let c: [f32; 3] = match l.hits { 0 => [255., 255., 255.], 1 => [255., 214., 90.], 2 => [255., 150., 50.], _ => [220., 70., 50.] };
        for t in 0..=n as i32 {
            let t = t as f32 / n;
            let (x, y) = ((a.0 + (b.0 - a.0) * t) as i32, (a.1 + (b.1 - a.1) * t) as i32);
            if x < 0 || x >= wide * S || y < head || y >= p.h { continue; }
            let i = ((y * p.w + x) * 3) as usize;
            let was = [p.px[i], p.px[i + 1], p.px[i + 2]];
            p.dot(x, y, std::array::from_fn(|q| (was[q] as f32 + (c[q] - was[q] as f32).max(0.) * k * 0.7) as u8));
        }
    }
    for ox in [0, wide * S + gap] {
        for (q, c) in [(at, [255, 255, 255]), (ear, [80, 220, 255])] { let (x, y) = put(q.0, q.1); p.rect(ox + x as i32 - 6, y as i32 - 6, 12, 12, [0; 3]); p.rect(ox + x as i32 - 4, y as i32 - 4, 8, 8, c); }
    }
    let h = s.heard(f, ear.0, ear.1);
    let a = Soundway::default().answers(w, at.0, at.1, SPECKS);
    let steps = { let mut walk = Field::new(f); walk.flood(at.0, at.1, &f.flags.iter().map(|g| g & SOLID != 0 && g & OPAQUE != 0).collect::<Vec<_>>(), 60); walk.at(ear.0, ear.1) };
    let share = |v: f32| (v * 100.).round();
    let said = format!("At the blue ear as if {:.0} tiles off ({steps} steps by today's rules). Left of it: low {}, middle {}, high {} in a hundred.\nThe place dies away in {:.1}, {:.1}, {:.1} s. Right: how loud, an edge every five tiles; black is out of earshot of a bomb.", h.far, share(h.left[0]), share(h.left[1]), share(h.left[2]), a.dies[0], a.dies[1], a.dies[2]);
    p.text(8, 8, 2, [255, 255, 255], title);
    for (k, l) in said.lines().enumerate() { p.text(8, 32 + 22 * k as i32, 2, [150, 190, 210], l); }
    p.save(path);
    println!("{path}\n  {title}\n  {said}\n  {a:?}");
}

/// The largest plain room of its kind on a few floors, and two places in it.
fn hall(b: Biome) -> (World, usize) {
    let (seed, depth, r) = (1..12).flat_map(|s| (1..=4).map(move |d| (s, d))).flat_map(|(s, d)| Floor::generate(s, d, Options::default()).rooms.into_iter().filter(|r| r.biome == b && r.kind == RoomKind::Normal).map(move |r| (s, d, r)).collect::<Vec<_>>()).max_by_key(|r| (r.2.w * r.2.h, std::cmp::Reverse((r.2.id, r.0)))).map(|r| (r.0, r.1, r.2.id)).expect("some floor has one");
    (World::lab_on(Floor::generate(seed, depth, Options::default())), r)
}

fn main() {
    let to = std::env::args().nth(1);
    table(&cases());
    // With no folder it only measures, which is all a program without files can do.
    let Some(to) = to else { return };
    std::fs::create_dir_all(&to).unwrap();
    println!();
    let free = |f: &Floor, x: f32, y: f32| { let mut all: Vec<usize> = (0..f.tiles.len()).filter(|i| f.tiles[*i].open() && f.flags[*i] & (SOLID | OPAQUE) == 0).collect(); let far = |i: &usize| ((*i as i32 % f.w) as f32 + 0.5 - x).hypot((*i as i32 / f.w) as f32 + 0.5 - y); all.sort_by(|a, b| far(a).total_cmp(&far(b))); let i = all[0] as i32; ((i % f.w) as f32 + 0.5, (i / f.w) as f32 + 0.5) };
    let (mut w, r) = hall(Biome::Stone);
    let q = w.floor.rooms[r].clone();
    let (a, b) = (free(&w.floor, q.x as f32 + 1.5, q.y as f32 + 1.5), free(&w.floor, q.x as f32 + q.w as f32 * 0.6, q.y as f32 + q.h as f32 / 2.));
    picture(&format!("{to}/1-stone-hall.png"), "Stone hall", &w, a, b);
    // The same hall, so that only the stuff differs.
    w.floor.rooms[r].biome = Biome::Moss;
    for y in 0..q.h * 4 { for x in (y % 2..q.w * 4).step_by(2) { w.lab_pour(Stuff::Creeper, q.x as f32 + 0.125 + x as f32 * 0.25, q.y as f32 + 0.125 + y as f32 * 0.25); } }
    picture(&format!("{to}/2-mossed-hall.png"), "The same hall, floor of moss with creeper on it", &w, a, b);
    let mut w = World::lab_door(3, Biome::Timber);
    let me = (w.player.x, w.player.y);
    let far = |d: &Door| { let c = d.center(); (c.0 - me.0).hypot(c.1 - me.1) };
    let k = (0..w.floor.doors.len()).min_by(|a, b| far(&w.floor.doors[*a]).total_cmp(&far(&w.floor.doors[*b]))).unwrap();
    let (d, c) = (w.floor.doors[k].clone(), w.floor.doors[k].center());
    let side = |k: f32| if d.across { (c.0 + k, c.1 - 0.5) } else { (c.0 - 0.5, c.1 + k) };
    let (a, b) = (free(&w.floor, side(3.5).0, side(3.5).1), free(&w.floor, side(-3.5).0, side(-3.5).1));
    picture(&format!("{to}/3-door-shut.png"), "Two rooms, the door shut", &w, a, b);
    for (x, y) in d.tiles() { let i = (y * w.floor.w + x) as usize; w.floor.flags[i] &= !OPAQUE; }
    w.floor.doors[k].open = 1.;
    picture(&format!("{to}/4-door-open.png"), "Two rooms, the door open", &w, a, b);
}
