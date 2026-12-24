//! How the same noise reaches the player from the same place, into files: down a hall of stone, the same hall mossed, and from
//! the next room with the door shut and open; then one take in which the player walks up to the door and it swings. Then how steady the bearings are while a bot plays.
//!     cargo run --release -p gem_audio --example through -- <folder>
//! It asks only what every version of the ears has had, so that two versions can be set side by side.

use gem_audio::{Ears, Recorder, listen};
use gem_core::bot::Bot;
use gem_core::map::*;
use gem_core::{Delver, Ev, Event, Input, Phase, View, World, tuning::DT};
use gem_matter::Stuff;

const SR: u32 = 48_000;

fn save(path: &str, s: &[f32]) {
    let n = s.len() as u32 * 4;
    let mut b = Vec::with_capacity(44 + n as usize);
    b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes());
    b.extend(3u16.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend(SR.to_le_bytes()); b.extend((SR * 8).to_le_bytes()); b.extend(8u16.to_le_bytes()); b.extend(32u16.to_le_bytes());
    b.extend(b"data"); b.extend(n.to_le_bytes());
    for x in s { b.extend(x.to_le_bytes()); }
    std::fs::write(path, b).expect("the folder is there");
}
/// Decibels of the whole, and of what is above 2 kHz, where a wall takes first.
fn loud(s: &[f32]) -> (f32, f32) {
    let k = 1. - (-std::f32::consts::TAU * 2000. / SR as f32).exp();
    let (mut all, mut high, mut low) = (0f64, 0f64, [0f32; 2]);
    for (i, x) in s.iter().enumerate() { let l = &mut low[i % 2]; *l += (x - *l) * k; all += (*x as f64).powi(2); high += ((x - *l) as f64).powi(2); }
    let db = |v: f64| (10. * (v / s.len() as f64).max(1e-12).log10()) as f32;
    (db(all), db(high))
}

/// Milliseconds something took.
fn took(go: impl FnOnce()) -> f64 { let t = std::time::Instant::now(); go(); t.elapsed().as_secs_f64() * 1e3 }

/// The player stands, then walks at a shut door until it has swung, with a blow in the next room every half second.
fn walks_up(dir: &str, mut w: World, k: usize, at: (f32, f32), from: (f32, f32)) {
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (at.0, at.1, at.0, at.1);
    let c = w.floor.doors[k].center();
    let (mut rec, mut out, mut ears) = (Recorder::new(SR, 5), vec![], Ears::default());
    for i in 0..360 {
        let (dx, dy) = (c.0 - w.player.x, c.1 - w.player.y);
        let go = if i > 120 && dx.hypot(dy) > 0.8 { 1. / dx.hypot(dy) } else { 0. };
        w.step(&Input { mx: dx * go, my: dy * go, ..Default::default() });
        w.events.clear();
        let view = View { yaw: w.player.face, pitch: 0. };
        let hit = Event { kind: Ev::Clang, x: from.0, y: from.1, n: 1., ..Default::default() };
        let blow = i % 30 == 0;
        rec.frame(Some(&w), view, if blow { std::slice::from_ref(&hit) } else { &[] }, false, 1., 0., DT, &mut out);
        let t = took(|| { listen(&w, view, &mut ears, DT); });
        if blow { let p = ears.hear(&w.floor, from.0, from.1, 7.); println!("  {:.1} s: door open {:.2}, {:.1} tiles off, gain {:.3}  pan {:+.2}  corner {:>6.0} Hz, listening took {t:.3} ms", i as f32 * DT, w.floor.doors[k].open, (from.0 - w.player.x).hypot(from.1 - w.player.y), p.gain, p.pan, p.cut); }
    }
    save(&format!("{dir}/5-door-swings.wav"), &out);
}

/// Three blasts three seconds apart at `from`, heard from `at` with the face to the north.
fn blasts(dir: &str, name: &str, mut w: World, at: (f32, f32), from: (f32, f32)) {
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (at.0, at.1, at.0, at.1);
    w.player.room = w.floor.room_of(at.0, at.1);
    let view = View { yaw: -std::f32::consts::FRAC_PI_2, pitch: 0. };
    // The same twice, once without the blasts: what is over is theirs alone, and not the place's own murmur.
    let take = |loud: bool| {
        let (mut rec, mut out) = (Recorder::new(SR, 5), vec![]);
        for _ in 0..60 { rec.frame(Some(&w), view, &[], false, 1., 0., DT, &mut out); }
        out.clear();
        let hit = Event { kind: Ev::Boom, x: from.0, y: from.1, n: 1., ..Default::default() };
        for i in 0..600 { rec.frame(Some(&w), view, if loud && i % 180 == 0 && i < 540 { std::slice::from_ref(&hit) } else { &[] }, false, 1., 0., DT, &mut out); }
        out
    };
    let (out, still) = (take(true), take(false));
    let alone: Vec<f32> = out.iter().zip(&still).map(|(a, b)| a - b).collect();
    let mut ears = Ears::default();
    listen(&w, view, &mut ears, DT);
    let (p, (all, high)) = (ears.hear(&w.floor, from.0, from.1, 14.), loud(&alone));
    println!("{name:<14} gain {:.3}  pan {:+.2}  corner {:>6.0} Hz  room {:.2} | the blasts alone {all:>6.1} dB, above 2 kHz {high:>6.1} dB; the place by itself {:>6.1} dB", p.gain, p.pan, p.cut, p.wet, loud(&still).0);
    save(&format!("{dir}/{name}.wav"), &out);
}

fn main() {
    let dir = std::env::args().nth(1).expect("a folder");
    std::fs::create_dir_all(&dir).expect("a folder");
    let free = |f: &Floor, x: f32, y: f32| { let far = |i: &usize| ((*i as i32 % f.w) as f32 + 0.5 - x).hypot((*i as i32 / f.w) as f32 + 0.5 - y); let i = (0..f.tiles.len()).filter(|i| f.tiles[*i].open() && f.flags[*i] & (SOLID | OPAQUE) == 0).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap() as i32; ((i % f.w) as f32 + 0.5, (i / f.w) as f32 + 0.5) };
    let hall = || {
        let (s, d, r) = (1..12u32).flat_map(|s| (1..=4u32).map(move |d| (s, d))).flat_map(|(s, d)| Floor::generate(s, d, Options::default()).rooms.into_iter().filter(|r| r.biome == Biome::Stone && r.kind == RoomKind::Normal).map(move |r| (s, d, r)).collect::<Vec<_>>()).max_by_key(|r| (r.2.w * r.2.h, std::cmp::Reverse((r.2.id, r.0)))).expect("some floor has one");
        (World::lab_on(Floor::generate(s, d, Options::default())), r)
    };
    let (w, q) = hall();
    let (a, b) = (free(&w.floor, q.x as f32 + 1.5, q.y as f32 + 1.5), free(&w.floor, q.x as f32 + q.w as f32 * 0.6, q.y as f32 + q.h as f32 / 2.));
    blasts(&dir, "1-stone-hall", w, b, a);
    let (mut w, q) = hall();
    w.floor.rooms[q.id].biome = Biome::Moss;
    for y in 0..q.h * 4 { for x in (y % 2..q.w * 4).step_by(2) { w.lab_pour(Stuff::Creeper, q.x as f32 + 0.125 + x as f32 * 0.25, q.y as f32 + 0.125 + y as f32 * 0.25); } }
    blasts(&dir, "2-mossed-hall", w, b, a);
    for open in [false, true] {
        let mut w = World::lab_door(3, Biome::Timber);
        let me = (w.player.x, w.player.y);
        let far = |d: &Door| { let c = d.center(); (c.0 - me.0).hypot(c.1 - me.1) };
        let k = (0..w.floor.doors.len()).min_by(|a, b| far(&w.floor.doors[*a]).total_cmp(&far(&w.floor.doors[*b]))).unwrap();
        let (d, c) = (w.floor.doors[k].clone(), w.floor.doors[k].center());
        let side = |k: f32| if d.across { (c.0 + k, c.1 - 0.5) } else { (c.0 - 0.5, c.1 + k) };
        let (a, b) = (free(&w.floor, side(3.5).0, side(3.5).1), free(&w.floor, side(-3.5).0, side(-3.5).1));
        // Off to one side in the next room, where the doorway and the noise do not lie the same way.
        let b = free(&w.floor, if d.across { b.0 } else { b.0 + 3. }, if d.across { b.1 + 3. } else { b.1 });
        if open { for (x, y) in d.tiles() { let i = (y * w.floor.w + x) as usize; w.floor.flags[i] &= !OPAQUE; } w.floor.doors[k].open = 1.; }
        if !open { let w = World::lab_door(3, Biome::Timber); println!("walking up to the door:"); walks_up(&dir, w, k, b, a); }
        blasts(&dir, if open { "4-door-open" } else { "3-door-shut" }, w, b, a);
    }
    // What is heard all along must not leap from one ear to the other.
    let (mut leaps, mut jumps, mut all, mut silent, mut took_each) = (0, 0, 0, 0, vec![]);
    for seed in 1..=6 {
        let (mut w, mut bot, mut ears) = (World::new(seed, Delver::ALL[0]), Bot::new(true), Ears::default());
        let mut was: Option<(gem_audio::Scene, f32, u32)> = None;
        for i in 0..60 * 90 {
            let input = bot.play(&w);
            w.step(&input);
            for e in std::mem::take(&mut w.events) { if (e.x - w.player.x).hypot(e.y - w.player.y) < 10. { silent += (ears.hear(&w.floor, e.x, e.y, 6.).gain < 0.004) as u32; } }
            let mut s = gem_audio::Scene::empty();
            took_each.push(took(|| s = listen(&w, View { yaw: w.player.face, pitch: 0. }, &mut ears, DT)));
            if i % 6 == 0 {
                if let Some((o, face, depth)) = &was && *depth == w.depth && (w.player.face - face).cos() > 0.98 {
                    for (a, b) in s.held.iter().zip(&o.held) { if a.gain > 0.05 && b.gain > 0.05 { all += 1; leaps += ((a.pan - b.pan).abs() > 0.5) as u32; jumps += (a.gain.max(b.gain) > 2. * a.gain.min(b.gain)) as u32; } }
                }
                was = Some((s, w.player.face, w.depth));
            }
            if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
        }
    }
    println!("held sounds, a tenth of a second apart, without a turn of the head: {leaps} leaps of over half the way from ear to ear and {jumps} to over twice or under half as loud, in {all}; events within 10 tiles that are not heard at all: {silent}");
    took_each.sort_by(f64::total_cmp);
    let q = |f: f64| took_each[((took_each.len() - 1) as f64 * f) as usize];
    println!("listening, ms a frame: middle {:.4}, 19 in 20 under {:.4}, 99 in 100 under {:.4}, worst {:.4}", q(0.5), q(0.95), q(0.99), q(1.));
    let (mut faintest, mut which) = (f32::MAX, (0, 0));
    for seed in 1..=6 {
        let w = World::new(seed, Delver::ALL[0]);
        let mut ears = Ears::default();
        listen(&w, View::default(), &mut ears, DT);
        for r in &w.floor.rooms { let p = ears.hear(&w.floor, r.x as f32 + r.w as f32 / 2., r.y as f32 + r.h as f32 / 2., 24.); if p.gain < faintest { (faintest, which) = (p.gain, (seed, r.id)); } }
    }
    println!("what halves at 24 tiles, from the middle of any room of six floors: at the faintest {faintest:.4}, seed and room {which:?}");
}
