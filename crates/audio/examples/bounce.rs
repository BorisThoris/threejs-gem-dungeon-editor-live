//! The same clap and the same voice in five places, into files: a small cell, a big hall, a long passage, round a corner and out in the open.
//! It says what comes back first and how long the rest takes. Nothing is played aloud.
//!     cargo run --release -p gem_audio --example bounce -- <folder>
//!     cargo run --release -p gem_audio --example bounce -- cost

use gem_audio::babble::Words;
use gem_audio::speech::Speech;
use gem_audio::throat::Throat;
use gem_audio::{Ears, Recorder, listen};
use gem_core::bot::Bot;
use gem_core::map::{Floor, OPAQUE, SOLID, Tile};
use gem_core::{Delver, Ev, Event, View, World, tuning::DT};

const SR: u32 = 48_000;
/// What is said, the seconds at which somebody claps, and at which they speak.
const LINE: &str = "Mind the step there, it goes down farther than it looks.";
const CLAPS: [f32; 3] = [1., 3., 9.5];
const SPEAKS: f32 = 5.;
const LONG: f32 = 13.;
/// A clap: a snare that springs is as short and sharp as anything there is.
const CLAP: Ev = Ev::SnareSprung;

fn save(path: &std::path::Path, s: &[f32]) {
    let n = s.len() as u32 * 4;
    let mut b = Vec::with_capacity(44 + n as usize);
    b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes());
    b.extend(3u16.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend(SR.to_le_bytes()); b.extend((SR * 8).to_le_bytes()); b.extend(8u16.to_le_bytes()); b.extend(32u16.to_le_bytes());
    b.extend(b"data"); b.extend(n.to_le_bytes());
    for x in s { b.extend(x.to_le_bytes()); }
    std::fs::write(path, b).expect("the folder is there");
}
/// The lab's stone floor with only those tiles of it open.
fn dug(open: impl Fn(i32, i32) -> bool) -> World {
    let mut f = Floor::lab(5);
    f.things.clear();
    for y in 0..f.h { for x in 0..f.w { let i = (y * f.w + x) as usize; if f.tiles[i].open() && !open(x, y) { (f.tiles[i], f.flags[i], f.room_at[i]) = (Tile::Wall, SOLID | OPAQUE, -1); } } }
    // As large as its walls stand apart.
    let all: Vec<(i32, i32)> = (0..f.tiles.len() as i32).filter(|i| f.tiles[*i as usize].open()).map(|i| (i % f.w, i / f.w)).collect();
    let (left, top) = (all.iter().map(|p| p.0).min().unwrap(), all.iter().map(|p| p.1).min().unwrap());
    let (w, h) = (all.iter().map(|p| p.0).max().unwrap() + 1 - left, all.iter().map(|p| p.1).max().unwrap() + 1 - top);
    let r = &mut f.rooms[0];
    (r.x, r.y, r.w, r.h) = (left, top, w, h);
    World::lab_on(f)
}
fn meadow() -> (World, (f32, f32)) {
    let mut w = World::lab_land(7);
    let f = &mut w.floor;
    for i in 0..f.tiles.len() { (f.tiles[i], f.flags[i], f.door_at[i], f.ground[i], f.ceil[i], f.room_at[i]) = (Tile::Floor, 0, -1, 0., gem_core::land::SKY, 0); }
    f.things.clear();
    let at = (f.w as f32 / 2., f.h as f32 / 2.);
    (w, at)
}
fn db(s: &[f32]) -> f32 { 10. * (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).max(1e-12).log10() }

/// The processor time of this thread alone, in seconds.
fn ticks() -> f64 { std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split(' ').next()?.parse::<f64>().ok()).unwrap_or(0.) / 1e9 }
/// What it all costs while bots play: the listening of the game, and the mixing of the sound, with walls for every noise and without. And what
/// it takes to find those of one noise.
fn cost(walls: bool) {
    let (mut finds, mut found) = (0., 0);
    let mut own = Ears::default();
    let (mut game, mut mix, mut long, mut worst) = (0., 0., 0., 0f64);
    for seed in 1..=4 {
        let (mut w, mut bot, mut ears, mut audio) = (World::new(seed, Delver::ALL[0]), Bot::new(true), gem_audio::Listener::default(), gem_audio::Audio::new(SR as f32, seed));
        let mut b = vec![0.; SR as usize / 60 * 2];
        let mut cmds = Vec::with_capacity(256);
        for _ in 0..60 * 60 {
            let input = bot.play(&w);
            w.step(&input);
            let events = std::mem::take(&mut w.events);
            let t = ticks();
            ears.frame(Some(&w), View { yaw: w.player.face, pitch: 0. }, &events, false, 1., 0., DT, |c| cmds.push(c));
            let t1 = ticks();
            for c in cmds.drain(..) { if walls || !matches!(c, gem_audio::Cmd::Near(_)) { audio.apply(c); } }
            audio.render(&mut b);
            let t2 = ticks();
            (game, mix, long, worst) = (game + t1 - t, mix + t2 - t1, long + DT as f64, worst.max(t2 - t1));
            listen(&w, View { yaw: w.player.face, pitch: 0. }, &mut own, DT);
            for e in &events { let t = ticks(); found += std::hint::black_box(own.echoes(&w.floor, e.x, e.y)).is_some() as u32; finds += ticks() - t; }
        }
    }
    println!("a bot's four minutes without music, {} walls for every noise: {:.1} us to find those of one; the game's end {:.1} us a frame, the mixer {:.3} % of a core, its worst frame {:.2} ms", if walls { "with" } else { "without" }, finds / found.max(1) as f64 * 1e6, game / long * DT as f64 * 1e6, mix / long * 100., worst * 1e3);
}

fn main() {
    let dir = std::env::args().nth(1).expect("a folder");
    if dir == "cost" { for walls in [false, true, false, true, false, true] { cost(walls); } return; }
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let (field, m) = meadow();
    let places: [(&str, World, (f32, f32), (f32, f32)); 5] = [
        ("1-small-cell", dug(|x, y| (8..=10).contains(&x) && (6..=8).contains(&y)), (8.6, 7.5), (10.4, 7.2)),
        ("2-big-hall", dug(|_, _| true), (6.5, 7.5), (10.5, 6.5)),
        ("3-long-passage", dug(|_, y| y == 7), (4.5, 7.5), (8.5, 7.5)),
        ("4-round-a-corner", dug(|x, y| y == 3 && x <= 14 || x == 14 && y >= 3), (10.5, 3.5), (14.5, 6.5)),
        ("5-in-the-open", field, m, (m.0 + 4., m.1 + 0.5)),
    ];
    for (name, mut w, me, there) in places {
        w.mobs.clear();
        w.sky.fix(None);
        (w.player.x, w.player.y, w.player.px, w.player.py) = (me.0, me.1, me.0, me.1);
        // A quarter turned away, so that it has a side.
        let view = View { yaw: (there.1 - me.1).atan2(there.0 - me.0) - 0.6, pitch: 0. };
        let e = Event { kind: CLAP, x: there.0, y: there.1, h: 1.2, ..Default::default() };
        let mut own = 0;
        gem_audio::Listener::default().frame(Some(&w), view, std::slice::from_ref(&e), false, 1., 0., DT, |c| own += matches!(c, gem_audio::Cmd::Near(_)) as u32);
        // Once with and once without what is heard: the difference is theirs alone, and not the place's own murmur.
        let take = |heard: bool| {
            let (mut rec, mut out) = (Recorder::new(SR, 5), vec![]);
            for i in 0..(LONG / DT) as usize {
                let t = i as f32 * DT;
                let clap = CLAPS.iter().any(|c| (c / DT) as usize == i);
                if heard && t >= SPEAKS { rec.speech(Some(Speech { words: Words::new(LINE), throat: Throat::MAN, within: f32::MAX, starts: f64::from(SPEAKS), elapsed: f64::from(t - SPEAKS), x: there.0, y: there.1, over_menu: false })); }
                rec.frame(Some(&w), view, if heard && clap { std::slice::from_ref(&e) } else { &[] }, false, 1., 0., DT, &mut out);
            }
            out
        };
        let (all, still) = (take(true), take(false));
        let only: Vec<f32> = all.iter().zip(&still).map(|(a, b)| a - b).collect();
        let mut ears = Ears::default();
        let s = listen(&w, view, &mut ears, DT);
        let p = ears.hear(&w.floor, there.0, there.1, 7.);
        let echoes: Vec<String> = ears.echoes(&w.floor, there.0, there.1).iter().flatten().filter(|t| t.gain > 0.).map(|t| format!("{:.0} ms {:.2} {:+.1}", t.late * 1e3, t.gain, t.pan)).collect();
        let from = |t: f32| (t * SR as f32) as usize * 2;
        let loud = |a: f32, b: f32| db(&only[from(CLAPS[1] + a)..from(CLAPS[1] + b)]);
        println!("{name}: the mixer is sent {own} set of faces for the clap; gain {:.2} pan {:+.2} corner {:.0} Hz | tail {:.2} s, wet {:.2} | echoes (after, how much, side) {} | the clap {:.1} dB in its first 50 ms, {:.1} to 200, {:.1} to 500, {:.1} to 1000; peak {:.2}", p.gain, p.pan, p.cut, s.room.t60, s.room.wet, echoes.join(", "), loud(0., 0.05), loud(0.05, 0.2), loud(0.2, 0.5), loud(0.5, 1.), all.iter().fold(0f32, |a, x| a.max(x.abs())));
        assert!(all.iter().all(|x| x.is_finite()));
        save(&dir.join(format!("{name}.wav")), &all);
    }
}
