//! Draws a cut through the world from west to east, from the hills down to under the third floor, one for each seed:
//! `cargo run --release -p gem_core --example layers -- <file.png> <first seed> <how many> [row of the country]`. The row that is cut
//! goes through the yard if nothing is said. The rooms are those of the seed's three floors, laid as deep as they are meant to lie,
//! each with its first room under the way down from the one above.
use gem_core::land::{SEA, Soil};
use gem_core::layers::*;
use gem_core::map::*;
use gem_core::tuning::layers::YARD;

#[path = "floors/plan.rs"]
#[allow(dead_code)]
mod plan;
use plan::{Page, Rgb, rgb, wide};

/// Pixels to a quarter of a tile.
const S: i32 = 2;
/// From where to where, in tiles, east and up.
const WEST: i32 = -20;
const EAST: i32 = 132;
const TOP: i32 = 10;
const FOOT: i32 = -42;
/// How high the ground of each floor lies.
const FLOORS: [i32; 3] = [-12, -24, -36];
const LEFT: i32 = 92;
const PAPER: Rgb = [16, 16, 22];
/// A dot of it in every fourth place that is full.
const WATER: Rgb = [36, 120, 220];
const PALE: Rgb = [206, 202, 190];

fn paint(b: Bed) -> Rgb {
    rgb(match b { Bed::Turf => 0x5d8a34, Bed::Earth => 0x5e4430, Bed::Sand => 0xd2b06a, Bed::Gravel => 0x9a8f80, Bed::Clay => 0x9a5f48, Bed::Chalk => 0xe2e0d2, Bed::Flint => 0x33343c,
        Bed::Limestone => 0xa8a894, Bed::Sandstone => 0xbb7f45, Bed::Slate => 0x4c5670, Bed::Coal => 0x141316, Bed::Granite => 0x8a7276 })
}
/// A little lighter here and darker there, by the place.
fn rough(c: Rgb, x: i32, z: i32, much: i32) -> Rgb {
    let h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (z as u32).wrapping_mul(0x85eb_ca6b);
    let d = ((h ^ h >> 15).wrapping_mul(0x2c1b_3c6d) >> 24) as i32 * much / 128 - much;
    c.map(|v| (v as i32 + d).clamp(0, 255) as u8)
}
fn mix(a: Rgb, b: Rgb, k: i32) -> Rgb { std::array::from_fn(|i| ((a[i] as i32 * (100 - k) + b[i] as i32 * k) / 100) as u8) }

fn cut(p: &mut Page, at: i32, seed: u32, row: i32) {
    let (land, l) = (Floor::land(seed), Layers::new(seed));
    let px = |x: i32| LEFT + (x - WEST * 4) * S;
    let py = |z: i32| at + (TOP * 4 - 1 - z) * S;
    let mut last = SEA;
    for x in WEST * 4..EAST * 4 {
        let tile = x.div_euclid(4);
        let (top, soil) = if (0..land.w).contains(&tile) {
            let i = (row * land.w + tile) as usize;
            // A cliff is as high as its top; under a wall that somebody built the ground is as high as beside it.
            (match (land.tiles[i].open(), land.soil[i]) { (false, Soil::Rock) if land.ceil[i] < TOP as f32 => land.ceil[i], (false, Soil::Built) => last, _ => land.ground[i] }, land.soil[i])
        } else { (SEA - 1.5, Soil::Shore) };
        last = top;
        for z in FOOT * 4..TOP * 4 {
            let c = match l.under(x, row * 4 + 2, z, (top * 64.) as i32, soil) {
                Some(g) => {
                    let mut c = rough(paint(g.bed), x, z, if g.bed == Bed::Granite { 22 } else { 8 });
                    if g.wet == 255 && (x + 2 * z).rem_euclid(4) == 0 { c = WATER; }
                    if g.sound < 255 && (x + z) % 2 == 0 { c = mix(c, [0; 3], 45); }
                    if g.ore { c = rough(rgb(0xe8b23a), x, z, 26); }
                    c
                }
                None if (z as f32) < SEA * 4. => [44, 84, 128],
                None => [142, 176, 208],
            };
            p.rect(px(x), py(z), S, S, c);
        }
    }
    let mut under = (56, 41);
    for (k, base) in FLOORS.iter().enumerate() {
        let f = Floor::generate(seed, k as u32 + 1, Options::default());
        let mid = |kind: RoomKind| { let r = f.rooms.iter().find(|r| r.kind == kind).expect("a way in and a way out"); (r.x + r.w / 2, r.y + r.h / 2) };
        let (start, exit) = (mid(RoomKind::Start), mid(RoomKind::Exit));
        let off = (under.0 - start.0, under.1 - start.1);
        under = (exit.0 + off.0, exit.1 + off.1);
        let y = row - off.1;
        if !(0..f.h).contains(&y) { continue; }
        for x in 0..f.w {
            let i = (y * f.w + x) as usize;
            if !f.tiles[i].open() || !(WEST..EAST).contains(&(x + off.0)) { continue; }
            let (low, high) = (base * 4 + (f.ground[i] * 4.) as i32, base * 4 + (f.ceil[i] * 4.) as i32);
            p.rect(px((x + off.0) * 4), py(high - 1), 4 * S, (high - low) * S, [26, 20, 34]);
        }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |k: usize, or: i32| a.get(k).map_or(or, |s| s.parse().expect("a number"));
    let (path, from, many, row) = (a.get(1).expect("a file to draw to"), n(2, 1), n(3, 5), n(4, 50));
    let (high, gap) = ((TOP - FOOT) * 4 * S, 14);
    let mut p = Page::new(LEFT + (EAST - WEST) * 4 * S + 12, 34 + many * (high + gap) + 34, PAPER);
    p.text(LEFT, 10, 2, PALE, "The ground under the country, from west to east through the yard");
    for k in 0..many {
        let (seed, at) = ((from + k) as u32, 34 + k * (high + gap));
        cut(&mut p, at, seed.wrapping_mul(0x9e37_79b1), row);
        p.text(8, at + 4, 2, PALE, &format!("Seed {seed}"));
        for (name, z) in [("the yard", YARD / 64), ("first floor", FLOORS[0] + 2), ("second floor", FLOORS[1] + 2), ("third floor", FLOORS[2] + 2)] { p.text(LEFT - 6 - wide(name, 1), at + (TOP - z) * 4 * S - 4, 1, PALE, name); }
    }
    let (mut x, y) = (LEFT, p.h - 26);
    let mut key = |c: Rgb, name: &str| { p.rect(x, y, 14, 12, c); x = p.text(x + 18, y, 1, PALE, name) + 12; };
    for b in Bed::ALL { key(paint(b), &format!("{b:?}").to_lowercase()); }
    key(rgb(0xe8b23a), "ore");
    key(WATER, "dots of blue: full of water");
    key([26, 20, 34], "rooms");
    p.save(path);
}
