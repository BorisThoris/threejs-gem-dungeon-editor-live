//! How the floors would lie under the yard in one world, what a place weighs, and what the ground between them costs to work out
//! from the seed: `cargo run --release -p gem_core --example lie -- [how many seeds] [part: lie, weigh, runs, step, sleeps]`.
//! It measures and changes nothing. Built for `wasm32-wasip1` it runs in node, and `sum` lines have to be the same there.
use gem_core::land::{LAND, YARD, YARD_H};
use gem_core::map::*;
use gem_core::{Delver, Input, World};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

/// Counts what is held, so that a copy says how large it is.
struct Counts;
static HELD: AtomicUsize = AtomicUsize::new(0);
// SAFETY: it hands everything on to the system as it came.
unsafe impl GlobalAlloc for Counts {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { HELD.fetch_add(l.size(), Relaxed); unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { HELD.fetch_sub(l.size(), Relaxed); unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static COUNTS: Counts = Counts;
fn held<T: Clone>(t: &T) -> usize { let a = HELD.load(Relaxed); let c = t.clone(); let b = HELD.load(Relaxed); drop(c); b - a + size_of::<T>() }

fn spread(v: &[f32]) -> String {
    if v.is_empty() { return "none".into(); }
    let mut v = v.to_vec(); v.sort_by(f32::total_cmp);
    let at = |k: f32| v[((v.len() - 1) as f32 * k) as usize];
    format!("least {:.2}, a tenth {:.2}, middle {:.2}, nine tenths {:.2}, most {:.2}", at(0.), at(0.1), at(0.5), at(0.9), at(1.))
}
fn best<T>(n: usize, mut f: impl FnMut() -> T) -> f64 { (0..n).map(|_| { let t = Instant::now(); std::hint::black_box(f()); t.elapsed().as_secs_f64() * 1e3 }).fold(f64::MAX, f64::min) }
fn fnv(h: &mut u64, b: u32) { for k in b.to_le_bytes() { *h = (*h ^ k as u64).wrapping_mul(0x100_0000_01b3); } }

/// A floor in the world: which of eight ways it is turned, where the tile it hangs by lies, and how high its nought is, in quarters.
struct Placed<'a> { f: &'a Floor, turn: u8, by: (i32, i32), at: (i32, i32), datum: i32 }
fn turned(t: u8, (x, y): (i32, i32)) -> (i32, i32) { let (x, y) = if t & 4 > 0 { (y, x) } else { (x, y) }; (if t & 1 > 0 { -x } else { x }, if t & 2 > 0 { -y } else { y }) }
fn back(t: u8, (x, y): (i32, i32)) -> (i32, i32) { let (x, y) = (if t & 1 > 0 { -x } else { x }, if t & 2 > 0 { -y } else { y }); if t & 4 > 0 { (y, x) } else { (x, y) } }
impl Placed<'_> {
    fn world(&self, x: i32, y: i32) -> (i32, i32) { let d = turned(self.turn, (x - self.by.0, y - self.by.1)); (self.at.0 + d.0, self.at.1 + d.1) }
    /// Its tile under a tile of the world.
    fn tile(&self, x: i32, y: i32) -> Option<usize> {
        let d = back(self.turn, (x - self.at.0, y - self.at.1));
        let (a, b) = (self.by.0 + d.0, self.by.1 + d.1);
        (a >= 0 && b >= 0 && a < self.f.w && b < self.f.h).then(|| (b * self.f.w + a) as usize)
    }
}
fn q(v: f32) -> i32 { (v * 4.).floor() as i32 }
fn tile(p: (f32, f32)) -> (i32, i32) { (p.0.floor() as i32, p.1.floor() as i32) }
/// The top of what may be dug at a tile, in quarters: the bed of the lake and the sea are nowhere said, so they count as deep as the lake can be.
fn top(land: &Floor, x: i32, y: i32) -> i32 {
    if x < 0 || y < 0 || x >= land.w || y >= land.h { return -14; }
    let i = (y * land.w + x) as usize;
    match land.tiles[i] { Tile::Void => -14, Tile::Water => q(land.ground[i] - 2.6), _ => q(land.ground[i]) }
}
/// Ground left between two places, in quarters.
const COVER: i32 = 8;
/// The highest it may lie: under the land and all that lies above it.
fn hangs(land: &Floor, over: &[Placed], p: &mut Placed) {
    let mut d = i32::MAX;
    for y in 0..p.f.h { for x in 0..p.f.w {
        let i = (y * p.f.w + x) as usize;
        if !p.f.tiles[i].open() { continue; }
        let (a, b) = p.world(x, y);
        let mut low = top(land, a, b);
        for o in over { if let Some(k) = o.tile(a, b).filter(|k| o.f.tiles[*k].open()) { low = low.min(o.datum + q(o.f.ground[k] - if o.f.tiles[k] == Tile::Water { 0.5 } else { 0. })); } }
        d = d.min(low - COVER - (p.f.ceil[i] * 4.).ceil() as i32);
    } }
    p.datum = d;
}
/// Tiles of ordinary rooms one could fall onto: dry, with nothing on them.
fn falls_on(f: &Floor) -> Vec<bool> { (0..f.tiles.len()).map(|i| f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.room_at[i] >= 0 && f.rooms[f.room_at[i] as usize].kind == RoomKind::Normal && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)).collect() }
fn in_yard(x: i32, y: i32) -> bool { x > YARD.0 && y > YARD.1 && x < YARD.0 + YARD.2 - 1 && y < YARD.1 + YARD.3 - 1 }
fn seed(k: u32) -> u32 { k.wrapping_mul(0x9e37_79b1) }

fn lie(many: u32) {
    let land = Floor::land(LAND);
    let gate = tile(land.exit);
    println!("the land: {} by {}, the gate at {gate:?}, the yard {YARD:?} at {YARD_H}", land.w, land.h);
    #[derive(Default)]
    struct Sums { size: [Vec<f32>; 3], open: [Vec<f32>; 3], high: [Vec<f32>; 3], rel: [Vec<f32>; 3], away: [Vec<f32>; 3], ms: [Vec<f32>; 3], under: [Vec<f32>; 8], any: [u32; 4], turns: Vec<f32>, tiles: Vec<f32>, near: Vec<f32>, datum0: Vec<f32>, datum: [Vec<f32>; 4], pitch: [Vec<f32>; 3], thick: Vec<f32>, fall: Vec<f32>, out: Vec<f32>, box_: [Vec<f32>; 2], shifts: u32, need: Vec<f32>, start: Vec<f32>, dry: [u32; 2], plain: [Vec<f32>; 3], what: [f32; 5] }
    let mut s = Sums::default();
    for k in 0..many {
        let fs: Vec<Floor> = (1..=3).map(|d| { let t = Instant::now(); let f = Floor::generate(seed(k), d, Options::default()); s.ms[d as usize - 1].push(t.elapsed().as_secs_f32() * 1e3); f }).chain([Floor::crown_chamber(seed(k))]).collect();
        for d in 0..3 {
            let f = &fs[d];
            let open: Vec<usize> = (0..f.tiles.len()).filter(|i| f.tiles[*i].open()).collect();
            s.size[d].push(f.w.max(f.h) as f32); s.open[d].push(open.len() as f32);
            s.high[d].push(open.iter().map(|i| f.ceil[*i]).fold(0., f32::max));
            s.rel[d].push(open.iter().map(|i| f.ground[*i]).fold(0., f32::min));
            let (a, b) = (tile(f.start), tile(f.exit));
            s.away[d].push((((a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)) as f32).sqrt());
        }
        // The first floor hangs by its way in under the gate. Each way to turn it: how many tiles of ordinary rooms lie under the yard.
        let good = falls_on(&fs[0]);
        let lay = |turn: u8, by: (i32, i32)| Placed { f: &fs[0], turn, by: tile(fs[0].start), at: (gate.0 + by.0, gate.1 + by.1), datum: 0 };
        let count = |p: &Placed| (YARD.1..YARD.1 + YARD.3).flat_map(|y| (YARD.0..YARD.0 + YARD.2).map(move |x| (x, y))).filter(|(x, y)| in_yard(*x, *y) && p.tile(*x, *y).is_some_and(|i| good[i])).count();
        let n: Vec<usize> = (0..8).map(|t| count(&lay(t, (0, 0)))).collect();
        for (v, n) in s.under.iter_mut().zip(&n) { v.push(*n as f32); }
        let plain = lay(0, (0, 0));
        for y in YARD.1 + 1..YARD.1 + YARD.3 - 1 { for x in YARD.0 + 1..YARD.0 + YARD.2 - 1 { s.what[match plain.tile(x, y) { None => 0, Some(i) if !fs[0].tiles[i].open() => 1, Some(i) if fs[0].room_at[i] < 0 => 2, Some(i) if fs[0].rooms[fs[0].room_at[i] as usize].kind == RoomKind::Start => 3, _ => 4 }] += 1.; } }
        let most = *n.iter().max().unwrap();
        for (a, least) in [1, 9, 25].iter().enumerate() { s.any[a] += (most >= *least) as u32; }
        s.any[3] += (n[0] >= 9) as u32;
        s.turns.push(n.iter().filter(|n| **n >= 9).count() as f32); s.tiles.push(most as f32);
        // Never turned, but moved: how far, until nine tiles of an ordinary room lie under the yard. The stair makes up for it.
        let mut moves: Vec<(i32, i32)> = (-24..=24).flat_map(|b| (-24..=24).map(move |a| (a, b))).collect();
        moves.sort_by_key(|m| (m.0 * m.0 + m.1 * m.1, m.1, m.0));
        let moved = moves.iter().find(|m| count(&lay(0, **m)) >= 9).copied();
        if let Some(m) = moved { let far = ((m.0 * m.0 + m.1 * m.1) as f32).sqrt(); s.need.push(far); s.shifts += (far <= 8.) as u32; }
        let first = (0..fs[0].tiles.len()).filter(|i| fs[0].tiles[*i] == Tile::Floor && fs[0].room_at[*i] >= 0 && fs[0].rooms[fs[0].room_at[*i] as usize].kind == RoomKind::Start).filter(|i| { let (x, y) = lay(0, (0, 0)).world(*i as i32 % fs[0].w, *i as i32 / fs[0].w); in_yard(x, y) }).count();
        s.start.push(first as f32);
        let any = |by| { let p = lay(0, by); (YARD.1..YARD.1 + YARD.3).flat_map(|y| (YARD.0..YARD.0 + YARD.2).map(move |x| (x, y))).filter(|(x, y)| in_yard(*x, *y) && p.tile(*x, *y).is_some_and(|i| fs[0].tiles[i] == Tile::Floor && fs[0].flags[i] & SOLID == 0 && fs[0].room_at[i] >= 0)).count() };
        s.dry[0] += (any((0, 0)) >= 9) as u32;
        s.dry[1] += moves.iter().take_while(|m| m.0 * m.0 + m.1 * m.1 <= 16).any(|m| any(*m) >= 9) as u32;
        let mut unturned = lay(0, (0, 0)); hangs(&land, &[], &mut unturned); s.datum0.push(unturned.datum as f32 / 4.);
        let mut one = lay(0, moved.unwrap_or((0, 0))); hangs(&land, &[], &mut one);
        s.datum[0].push(one.datum as f32 / 4.);
        // From the yard onto the best tile of it: how much ground is between, and how far one falls.
        let near = (YARD.1..YARD.1 + YARD.3).flat_map(|y| (YARD.0..YARD.0 + YARD.2).map(move |x| (x, y))).filter(|(x, y)| in_yard(*x, *y)).filter_map(|(x, y)| one.tile(x, y).filter(|i| good[*i]).map(|i| (one.datum + q(fs[0].ground[i]), one.datum + q(fs[0].ceil[i]), (x - gate.0).abs().max((y - gate.1).abs())))).max();
        if let Some((g, c, away)) = near { s.fall.push(YARD_H - g as f32 / 4.); s.thick.push(YARD_H - c as f32 / 4.); s.near.push(away as f32); }
        // And the rest below, each by its way in under the way out of the one above, turned so that it lies nearest the middle of the land.
        // The same with none of them turned, for how far out that goes.
        let mut plain = vec![Placed { f: &fs[0], turn: 0, by: one.by, at: one.at, datum: one.datum }];
        for d in 1..4 { let by = tile(fs[d - 1].exit); let at = plain[d - 1].world(by.0, by.1); let mut p = Placed { f: &fs[d], turn: 0, by: tile(fs[d].start), at, datum: 0 }; hangs(&land, &plain, &mut p); plain.push(p); }
        let round = |all: &[Placed]| { let (mut lo, mut hi) = ((0, 0), (land.w, land.h)); for p in all { for c in [(0, 0), (p.f.w - 1, 0), (0, p.f.h - 1), (p.f.w - 1, p.f.h - 1)] { let c = p.world(c.0, c.1); lo = (lo.0.min(c.0), lo.1.min(c.1)); hi = (hi.0.max(c.0 + 1), hi.1.max(c.1 + 1)); } } ((hi.0 - lo.0) as f32, (hi.1 - lo.1) as f32) };
        let b = round(&plain); s.plain[0].push(b.0); s.plain[1].push(b.1); s.plain[2].push(plain[3].datum as f32 / 4.);
        let mut all = vec![one];
        for d in 1..4 {
            let by = tile(fs[d - 1].exit);
            let at = all[d - 1].world(by.0, by.1);
            let p = (0..8u8).map(|t| { let mut p = Placed { f: &fs[d], turn: t, by: tile(fs[d].start), at, datum: 0 }; hangs(&land, &all, &mut p); let m = p.world(fs[d].w / 2, fs[d].h / 2); let e = if d < 3 { let e = tile(fs[d].exit); p.world(e.0, e.1) } else { m }; (((m.0 - 56).pow(2) + (m.1 - 48).pow(2) + 2 * (e.0 - 56).pow(2) + 2 * (e.1 - 48).pow(2)) as i64 - 400 * p.datum as i64, p) }).min_by_key(|p| p.0).unwrap().1;
            s.pitch[d - 1].push((all[d - 1].datum - p.datum) as f32 / 4.);
            s.datum[d].push(p.datum as f32 / 4.);
            all.push(p);
        }
        let (mut lo, mut hi) = ((0, 0), (land.w, land.h));
        for p in &all { for c in [(0, 0), (p.f.w - 1, 0), (0, p.f.h - 1), (p.f.w - 1, p.f.h - 1)] { let c = p.world(c.0, c.1); lo = (lo.0.min(c.0), lo.1.min(c.1)); hi = (hi.0.max(c.0 + 1), hi.1.max(c.1 + 1)); } }
        s.box_[0].push((hi.0 - lo.0) as f32); s.box_[1].push((hi.1 - lo.1) as f32);
        s.out.push((-lo.0).max(-lo.1).max(hi.0 - land.w).max(hi.1 - land.h) as f32);
    }
    for d in 0..3 {
        println!("floor {}\n  longer side      {}\n  open tiles       {}\n  highest ceiling  {}\n  lowest ground    {}\n  way in to out    {}\n  ms to draw       {}", d + 1, spread(&s.size[d]), spread(&s.open[d]), spread(&s.high[d]), spread(&s.rel[d]), spread(&s.away[d]), spread(&s.ms[d]));
    }
    let of = |n: u32| 100. * n as f32 / many as f32;
    println!("under the yard, way in under the gate, of {many} seeds\n  tiles of ordinary rooms there: 1 or more {:.1} %, 9 or more {:.1} %, 25 or more {:.1} % (the best of 8 turns); 9 or more unturned {:.1} %; 9 or more unturned, but moved by up to 8 tiles {:.1} %", of(s.any[0]), of(s.any[1]), of(s.any[2]), of(s.any[3]), of(s.shifts));
    println!("  tiles, best turn {}\n  turns that do    {}", spread(&s.tiles), spread(&s.turns));
    for (t, v) in s.under.iter().enumerate() { println!("  turn {t}: 9 or more in {:.1} %", 100. * v.iter().filter(|n| **n >= 9.).count() as f32 / many as f32); }
    let all: f32 = s.what.iter().sum();
    println!("  what is there, unturned: off the floor's map {:.0} %, solid {:.0} %, passage {:.0} %, the first room {:.0} %, other rooms {:.0} %", 100. * s.what[0] / all, 100. * s.what[1] / all, 100. * s.what[2] / all, 100. * s.what[3] / all, 100. * s.what[4] / all);
    println!("heights, {} tiles of ground everywhere between\n  floor 1 unturned {}\n  floor 1 as laid  {}\n  floor 2          {}\n  floor 3          {}\n  the Crown        {}", COVER as f32 / 4., spread(&s.datum0), spread(&s.datum[0]), spread(&s.datum[1]), spread(&s.datum[2]), spread(&s.datum[3]));
    for (d, v) in s.pitch.iter().enumerate() { println!("  from {} down to {}   {}", d + 1, d + 2, spread(v)); }
    println!("the hole in the yard\n  ground to dig    {}\n  the fall         {}\n  from the gate    {}", spread(&s.thick), spread(&s.fall), spread(&s.near));
    println!("  tiles to move it by, unturned  {}\n  tiles of the first room under the yard, unmoved  {}", spread(&s.need), spread(&s.start));
    println!("  9 or more dry tiles of any room, the first too: unmoved {:.1} %, moved by up to 4 tiles {:.1} %", of(s.dry[0]), of(s.dry[1]));
    println!("none of them turned\n  east to west     {}\n  north to south   {}\n  the Crown        {}", spread(&s.plain[0]), spread(&s.plain[1]), spread(&s.plain[2]));
    println!("the box round all, those below turned\n  east to west     {}\n  north to south   {}\n  furthest out     {}", spread(&s.box_[0]), spread(&s.box_[1]), spread(&s.out));
}

fn weigh() {
    println!("{:<34}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}", "bytes, thousands; ms", "floor", "world", "packed", "letters", "copy ms", "seal ms");
    let say = |what: &str, w: &World| {
        let start = World::new(5, Delver::ALL[0]).checkpoint().to_string();
        let packed = w.save_pack();
        println!("{what:<34}{:>9.0}{:>9.0}{:>9.0}{:>9.0}{:>9.2}{:>9.2}", held(&w.floor) as f32 / 1e3, held(w) as f32 / 1e3, packed.len() as f32 / 1e3, World::save_seal(&packed, &start).chars().count() as f32 / 1e3, best(9, || w.clone()), best(5, || World::save_seal(&w.save_pack(), &start)));
        println!("    {}", w.save_sizes().into_iter().take(6).map(|(n, b)| format!("{n} {}", b / 1000)).collect::<Vec<_>>().join(", "));
    };
    println!("World itself {} bytes, Floor {}", size_of::<World>(), size_of::<Floor>());
    let played = |mut w: World, secs: f32| { let mut b = gem_core::bot::Bot::new(true); let d = w.depth; while w.time < secs && w.depth == d { let i = b.play(&w); w.step(&i); w.events.clear(); w.player.lives = 3; if w.phase != gem_core::Phase::Play { break; } } w };
    say("the land, just begun", &World::above(5, Delver::ALL[0]));
    let mut w = World::above(5, Delver::ALL[0]); for _ in 0..3600 { w.step(&Input::default()); w.events.clear(); } say("the land, a minute later", &w);
    for d in 1..=3 {
        let new = |s: u32| World::lab_on(Floor::generate(seed(s), d, Options::default()));
        say(&format!("floor {d}, just begun"), &new(5));
        for s in 5..8 { let w = played(new(s), 240.); say(&format!("floor {d}, seed {s}, {:.0} s played", w.time), &w); }
    }
}

// --- the ground between, from the seed: whole numbers alone.
/// As much of one stuff as lies on each other, up to `top` in quarters. What is under the first is under all.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(C)]
struct Run { top: i16, stuff: u8, of: u8 }
const FROM: i32 = -240;
fn dice(seed: u32, x: i32, y: i32) -> i32 { let mut h = seed ^ (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77); h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); h = (h ^ h >> 12).wrapping_mul(0x297a_2d39); ((h ^ h >> 15) & 1023) as i32 }
/// 0 to 1023, even between points `1 << n` tiles apart.
fn lumps(seed: u32, x: i32, y: i32, n: u32) -> i32 {
    let (i, j, m) = (x >> n, y >> n, (1 << n) - 1);
    let s = |v: i32| { let v = (v << 8) >> n; (v * v * (768 - 2 * v)) >> 16 };
    let (u, v) = (s(x & m), s(y & m));
    let (a, b) = (dice(seed, i, j) * (256 - u) + dice(seed, i + 1, j) * u, dice(seed, i, j + 1) * (256 - u) + dice(seed, i + 1, j + 1) * u);
    ((a >> 4) * (256 - v) + (b >> 4) * v) >> 12
}
/// Turf, earth, clay, gravel, soft rock, hard rock and two lenses of something else, with the places cut out of them.
fn runs(seed: u32, land: &Floor, places: &[Placed], x: i32, y: i32, to: &mut Vec<Run>) {
    let from = to.len();
    let high = top(land, x, y);
    // From the top down: what, and how thick at least and at most.
    let mut lies = [(0u8, 0i32); 8];
    let mut z = high;
    for (k, (stuff, least, more)) in [(1u8, 1, 0), (2, 2, 6), (3, 0, 10), (4, -4, 8), (5, 8, 24)].into_iter().enumerate() { lies[k] = (stuff, z); z -= (least + ((lumps(seed ^ (k as u32 + 11), x, y, 3 + (k as u32 & 1)) * more) >> 10)).max(0); }
    lies[5] = (6, z);
    let mut push = |top: i32, stuff: u8, of: u8| { if to.len() > from && to.last().unwrap().top as i32 >= top { return; } if to.len() > from && to.last().unwrap().stuff == stuff && to.last().unwrap().of == of { to.last_mut().unwrap().top = top as i16; return; } to.push(Run { top: top as i16, stuff, of }); };
    // Cuts: what is not the ground's to say, lowest first.
    let mut cuts = [(0i32, 0i32, 0u8, 0u8); 8];
    let mut n = 0;
    for k in 0..2 { let v = lumps(seed ^ (k as u32 + 31), x, y, 4); if v > 640 { let mid = -80 - 60 * k + (lumps(seed ^ (k as u32 + 41), x, y, 5) >> 5); let half = (v - 640) >> 5; cuts[n] = (mid - half, mid + half, 7 + k as u8, 0); n += 1; } }
    for (k, p) in places.iter().enumerate() { if let Some(i) = p.tile(x, y).filter(|i| p.f.tiles[*i].open()) { cuts[n] = (p.datum + q(p.f.ground[i]), p.datum + q(p.f.ceil[i]), 0, k as u8 + 1); n += 1; } }
    let rock = |a: i32, b: i32, push: &mut dyn FnMut(i32, u8, u8)| for k in (0..6).rev() { let top = lies[k].1.min(b); if top > a && (k == 5 || lies[k + 1].1 < b) { push(top, lies[k].0, 0); } };
    let cuts = &mut cuts[..n];
    // Air goes before a lens.
    cuts.sort_unstable_by_key(|c| (c.0, c.2 != 0));
    let mut z = FROM;
    for c in cuts.iter() { let (a, b) = (c.0.max(z), c.1.min(high)); if b <= a { continue; } rock(z, a, &mut push); push(b, c.2, c.3); z = b; }
    rock(z, high, &mut push);
}

fn ground() {
    let land = Floor::land(LAND);
    let fs: Vec<Floor> = (1..=3).map(|d| Floor::generate(seed(5), d, Options::default())).chain([Floor::crown_chamber(seed(5))]).collect();
    let mut all: Vec<Placed> = vec![];
    for d in 0..4 { let at = if d == 0 { tile(land.exit) } else { let e = tile(fs[d - 1].exit); all[d - 1].world(e.0, e.1) }; let mut p = Placed { f: &fs[d], turn: 0, by: tile(fs[d].start), at, datum: 0 }; hangs(&land, &all, &mut p); all.push(p); }
    let (mut a, mut b) = ((0, 0), (land.w, land.h));
    for p in &all { for c in [(0, 0), (p.f.w - 1, 0), (0, p.f.h - 1), (p.f.w - 1, p.f.h - 1)] { let c = p.world(c.0, c.1); a = (a.0.min(c.0), a.1.min(c.1)); b = (b.0.max(c.0 + 1), b.1.max(c.1 + 1)); } }
    let mut o: Vec<Run> = vec![];
    let whole = |o: &mut Vec<Run>| { o.clear(); for y in a.1..b.1 { for x in a.0..b.0 { runs(5, &land, &all, x, y, o); } } };
    let ms = best(7, || whole(&mut o));
    let n = ((b.0 - a.0) * (b.1 - a.1)) as usize;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for r in &o { fnv(&mut h, r.top as u16 as u32 | (r.stuff as u32) << 16 | (r.of as u32) << 24); }
    let mut most = 0; let mut one = vec![];
    for y in a.1..b.1 { for x in a.0..b.0 { one.clear(); runs(5, &land, &all, x, y, &mut one); most = most.max(one.len()); assert!(one.windows(2).all(|r| r[0].top < r[1].top)); } }
    println!("runs from the seed: {} by {} columns, {} runs, {:.2} a column, most {most}", b.0 - a.0, b.1 - a.1, o.len(), o.len() as f32 / n as f32);
    println!("  all of them {ms:.2} ms, {:.0} ns a column; kept: {:.0} thousand bytes, and {:.0} for where each begins", ms * 1e6 / n as f64, o.len() as f32 * 4e-3, n as f32 * 4e-3);
    // Asked one by one, here and there, as a blow or a root does.
    let at: Vec<(i32, i32, i32)> = (0..100_000).map(|k| (a.0 + dice(1, k, 0) * (b.0 - a.0) / 1024, a.1 + dice(2, k, 0) * (b.1 - a.1) / 1024, FROM + dice(3, k, 0) * (12 - FROM) / 1024)).collect();
    let mut air = 0;
    let t = best(5, || { air = 0; for (x, y, z) in &at { one.clear(); runs(5, &land, &all, *x, *y, &mut one); air += one.iter().find(|r| r.top as i32 > *z).is_none_or(|r| r.stuff == 0) as u32; } });
    println!("  one point, nothing kept: {:.0} ns ({air} of {} in the air)", t * 1e6 / at.len() as f64, at.len());
    let starts: Vec<u32> = { let mut v = vec![]; let mut o = vec![]; for y in a.1..b.1 { for x in a.0..b.0 { v.push(o.len() as u32); runs(5, &land, &all, x, y, &mut o); } } v.push(o.len() as u32); v };
    let t = best(5, || { let mut n = 0; for (x, y, z) in &at { let c = ((y - a.1) * (b.0 - a.0) + x - a.0) as usize; n += o[starts[c] as usize..starts[c + 1] as usize].iter().find(|r| r.top as i32 > *z).is_none_or(|r| r.stuff == 0) as u32; } n });
    println!("  one point, out of the kept ones: {:.0} ns", t * 1e6 / at.len() as f64);
    // A brick is 4 tiles a side, 16 cells each way, two bytes a cell.
    let mut brick = vec![[0u8; 2]; 4096];
    let t = best(9, || for k in 0..1000 { let (x, y, z) = (at[k].0 & !3, at[k].1 & !3, at[k].2 & !15); for c in 0..16 { one.clear(); runs(5, &land, &all, x + (c & 3), y + (c >> 2), &mut one); let mut r = 0; for h in 0..16 { while r < one.len() && one[r].top as i32 <= z + h { r += 1; } let what = [one.get(r).map_or(0, |r| r.stuff), 255]; for j in 0..4 { for i in 0..4 { brick[(h * 256 + ((c >> 2) * 4 + j) * 16 + (c & 3) * 4 + i) as usize] = what; } } } } std::hint::black_box(&brick); });
    println!("  a brick filled for the first time: {:.1} us, {} bytes", t, brick.len() * 2);
    println!("sum of the runs {h:016x}");
    for f in &fs { let mut h = 0xcbf2_9ce4_8422_2325u64; for i in 0..f.tiles.len() { fnv(&mut h, f.tiles[i] as u32 | (f.flags[i] as u32) << 8); fnv(&mut h, f.ground[i].to_bits()); fnv(&mut h, f.ceil[i].to_bits()); } let all = h; for t in &f.things { fnv(&mut h, t.x.to_bits()); fnv(&mut h, t.y.to_bits()); fnv(&mut h, t.kind as u32); } println!("sum of floor {}: tiles and heights {all:016x}, with things {h:016x}", f.depth); }
    let mut h = 0xcbf2_9ce4_8422_2325u64; for i in 0..land.tiles.len() { fnv(&mut h, land.tiles[i] as u32); fnv(&mut h, land.ground[i].to_bits()); } println!("sum of the land {h:016x}");
}

/// What a second place costs a step, and what it costs to put one down and take the other up.
fn step() {
    let spread = |v: &mut Vec<f64>| { v.sort_by(f64::total_cmp); let n = v.len(); format!("mean {:.0}, middle {:.0}, 99th {:.0}, worst {:.0}", v.iter().sum::<f64>() / n as f64, v[n / 2], v[n * 99 / 100], v[n - 1]) };
    let one = |up: bool, down: bool| {
        let (mut a, mut b) = (World::above(5, Delver::ALL[0]), World::new(5, Delver::ALL[0]));
        let mut bot = gem_core::bot::Bot::new(true);
        let mut v = vec![];
        for _ in 0..7200 {
            let i = bot.play(&b); b.player.lives = 3;
            if b.depth != 1 || b.phase != gem_core::Phase::Play { break; }
            let t = Instant::now();
            // As it would be done: always the same one is the world, and the other is put in its place and taken out again.
            if down { b.step(&i); }
            if up { std::mem::swap(&mut a, &mut b); b.step(&Input::default()); std::mem::swap(&mut a, &mut b); }
            v.push(t.elapsed().as_secs_f64() * 1e6);
            if !down { b.step(&i); }
            a.events.clear(); b.events.clear();
        }
        println!("  {:<30} {} steps, us: {}", match (up, down) { (true, true) => "both", (true, _) => "the land alone", _ => "floor 1 with a bot alone" }, v.len(), spread(&mut v));
    };
    println!("a step");
    one(false, true); one(true, false); one(true, true);
    let (mut a, mut b) = (World::above(5, Delver::ALL[0]), World::new(5, Delver::ALL[0]));
    println!("  one swap: {:.2} us", best(9, || for _ in 0..1000 { std::mem::swap(&mut a, &mut b); std::hint::black_box(&mut a); }));
}

/// What a run holds whose places stay: after the yard and three floors, bots having played on each.
fn sleeps() {
    for seed in 1..=4 {
        let start = HELD.load(Relaxed);
        let mut w = World::above(seed, Delver::ALL[0]);
        w.set_stays(true);
        let (mut bot, mut said, mut last) = (gem_core::bot::Bot::new(true), String::new(), w.floor.place);
        for _ in 0..60 * 60 * 8 {
            let i = bot.play(&w);
            // How long it is as text, squeezed little, more and most, on the last step before somebody goes.
            let packed = matches!(w.phase, gem_core::Phase::Play).then(|| w.clone());
            w.step(&i);
            w.events.clear();
            if let Some(p) = packed.filter(|p| p.floor.place != w.floor.place) {
                let p = p.save_pack();
                for l in [1, 6, 9] { let t = Instant::now(); let n = miniz_oxide::deflate::compress_to_vec(&p, l).len(); println!("  {:?}: {} bytes, squeezed at {l} {} letters in {:.0} ms", last, p.len(), n * 8 / 15, t.elapsed().as_secs_f64() * 1e3); }
            }
            if w.floor.place != last { last = w.floor.place; said += &format!(" {:.1}", (HELD.load(Relaxed) - start) as f64 / 1e6); }
            if w.asleep.places().count() == 4 || matches!(w.phase, gem_core::Phase::Won | gem_core::Phase::Lost) { break; }
        }
        println!("sleeps: seed {seed}, {} places asleep and floor {} awake; MB held at each arrival:{said}; saved it is {} letters", w.asleep.places().count(), w.depth, w.save_exact().chars().count());
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let many = a.get(1).map_or(200, |s| s.parse().unwrap());
    let part = a.get(2).map_or("", String::as_str);
    let on = |p: &str| part.is_empty() || part == p;
    if on("lie") { lie(many); }
    if on("weigh") { weigh(); }
    if on("runs") { ground(); }
    if on("step") { step(); }
    if on("sleeps") { sleeps(); }
}
