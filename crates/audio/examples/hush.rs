//! What an empty place sounds like, into files: nobody is about, no music, and whoever listens stands still, then walks up and
//! down. Says what it cost and how many voices it took; loudness is measured from the files.
//!     cargo run --release -p gem_audio --example hush -- <folder> [timber|stone|moss|cistern|ember|bone]...

use gem_audio::Recorder;
use gem_core::map::{Biome, Floor, Options, RoomKind, SOLID, Tile};
use gem_core::{Input, View, World, tuning::DT};

const SR: u32 = 48_000;
/// Seconds of it, and the seed it is all made from.
const LONG: f32 = 40.;
const SEED: u32 = 7;
const ALL: [(&str, Biome); 6] = [("timber", Biome::Timber), ("stone", Biome::Stone), ("moss", Biome::Moss), ("cistern", Biome::Cistern), ("ember", Biome::Ember), ("bone", Biome::Bone)];

fn ticks() -> f64 { std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split(' ').next()?.parse().ok()).unwrap_or(0.) }

/// The largest plain room of a biome that these seeds have, wet if the biome ever is, and where in it to stand.
fn find(b: Biome) -> (World, (f32, f32)) {
    let mut best: Option<(i32, Floor, usize)> = None;
    for s in 0..12 { for depth in 1..=3 {
        let f = Floor::generate(SEED + s, depth, Options::default());
        for (r, room) in f.rooms.iter().enumerate().filter(|r| r.1.biome == b && r.1.kind == RoomKind::Normal) {
            let of = |t: Tile| (0..f.tiles.len()).filter(|&i| f.room_at[i] == r as i16 && f.tiles[i] == t).count() as i32;
            let score = of(Tile::Floor) + if b == Biome::Cistern { 4 * of(Tile::Water) } else { 0 };
            if best.as_ref().is_none_or(|k| score > k.0) { best = Some((score, f.clone(), r)); }
            let _ = room;
        }
    } }
    let (_, f, r) = best.expect("some floor has one");
    let (mx, my) = (f.rooms[r].x as f32 + f.rooms[r].w as f32 * 0.5, f.rooms[r].y as f32 + f.rooms[r].h as f32 * 0.5);
    let at = (0..f.tiles.len()).filter(|&i| f.room_at[i] == r as i16 && f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0)
        .map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5))
        .min_by(|a, b| (a.0 - mx).hypot(a.1 - my).total_cmp(&(b.0 - mx).hypot(b.1 - my))).expect("somewhere to stand");
    let mut w = World::lab_on(f);
    w.mobs.clear();
    w.floor.rooms[r].visited = true;
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.lives, p.max_lives) = (at.0, at.1, at.0, at.1, 9, 9);
    (w, at)
}

fn save(path: &std::path::Path, s: &[f32]) {
    let n = s.len() as u32 * 4;
    let mut b = Vec::with_capacity(44 + n as usize);
    b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes());
    b.extend(3u16.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend(SR.to_le_bytes()); b.extend((SR * 8).to_le_bytes()); b.extend(8u16.to_le_bytes()); b.extend(32u16.to_le_bytes());
    b.extend(b"data"); b.extend(n.to_le_bytes());
    for x in s { b.extend(x.to_le_bytes()); }
    std::fs::write(path, b).expect("the folder is there");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(args.first().expect("a folder"));
    // As behind the game's loading screen, so that building what stands about is not counted as sound.
    while !gem_matter::warm(std::time::Duration::from_secs(1)) {}
    std::fs::create_dir_all(&dir).expect("a folder");
    for (name, b) in ALL.into_iter().filter(|a| args.len() < 2 || args[1..].iter().any(|n| n == a.0)) {
        let (mut w, at) = find(b);
        let (mut rec, mut out, mut log, mut cost, mut most, mut sum) = (Recorder::new(SR, 5), vec![], String::new(), 0., 0, 0);
        let frames = (LONG / DT) as usize;
        for i in 0..frames {
            // Still for the first half; then to and fro, whoever is walking being heard as well.
            let t = i as f32 * DT;
            let input = if t < LONG * 0.5 { Input::default() } else { Input { mx: 0., my: if (t * 0.4) as i32 % 2 == 0 { 0.6 } else { -0.6 }, ..Input::default() } };
            w.step(&input);
            w.mobs.clear();
            let events = std::mem::take(&mut w.events);
            for e in &events { log += &format!("{t:.2} {:?} n {:.2} cells {} at {:.2} {:.2} h {:.2}\n", e.kind, e.n, e.cells, e.x - at.0, e.y - at.1, e.h); }
            let s = ticks();
            rec.frame(Some(&w), View { yaw: w.player.face, pitch: 0. }, &events, false, 1., 0., DT, &mut out);
            cost += ticks() - s;
            let v = rec.audio().sounding().0;
            most = most.max(v);
            sum += v;
        }
        save(&dir.join(format!("{name}.wav")), &out);
        std::fs::write(dir.join(format!("{name}.log")), log).expect("the folder is there");
        println!("{name}: {:.2} % of a core, voices {:.1} on the whole and {most} at the most, {} pools", cost / 1e9 / LONG as f64 * 100., sum as f32 / frames as f32, w.pools.cells.len());
    }
}
