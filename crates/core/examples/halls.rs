//! What floors are like to walk about in, over many seeds: `cargo run --release -p gem_core --example halls -- <how many> [first seed]`.
//! A line for each depth: how big, how much of it is what, how long it takes to cross, and what is met on the way. Run it on two
//! checkouts and put the lines side by side.
use gem_core::delve::measure;
use gem_core::map::*;
use std::collections::BTreeMap;

/// Quarters of a sorted list: least, a quarter up, middle, three quarters, most.
fn spread(v: &mut [f32]) -> String { v.sort_by(f32::total_cmp); if v.is_empty() { return "none".into(); } [0, 1, 2, 3, 4].map(|k| format!("{:.1}", v[(v.len() - 1) * k / 4])).join(" ") }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (many, from) = (a.get(1).map_or(300, |s| s.parse::<u32>().unwrap()), a.get(2).map_or(0, |s| s.parse::<u32>().unwrap()));
    for depth in 1..=3 {
        let mut n: BTreeMap<&str, Vec<f32>> = BTreeMap::new();
        for seed in from..from + many {
            let f = Floor::generate(seed.wrapping_mul(0x9e37_79b1), depth, Options::default());
            let m = measure(&f);
            let mut put = |k: &'static str, v: f32| n.entry(k).or_default().push(v);
            let open = |i: usize| f.tiles[i].open();
            let all = (0..f.tiles.len()).filter(|&i| open(i)).count() as f32;
            let way = (0..f.tiles.len()).filter(|&i| open(i) && f.room_at[i] < 0).count() as f32;
            put("floor w", f.w as f32); put("floor h", f.h as f32); put("open tiles", all); put("share of passage", way / all);
            for r in f.rooms.iter().filter(|r| r.kind == RoomKind::Normal) {
                let area = f.room_at.iter().filter(|x| **x == r.id as i16).count() as f32;
                put("room area", area); put("room short side", r.w.min(r.h) as f32); put("room long side", r.w.max(r.h) as f32); put("long by short", r.w.max(r.h) as f32 / r.w.min(r.h) as f32); put("filled of its box", area / (r.w * r.h) as f32);
            }
            put("walk", m.walk as f32); put("loops", m.loops as f32); put("rooms", m.rooms as f32); put("drag", m.drag as f32); put("gems on short way", m.sweep as f32); put("free gems", f.free_gems as f32); put("lit", m.lit); put("cover", m.cover);
            // Steps from the way in to each free gem, and to the last one of the toll going nearest first.
            let gems: Vec<&Thing> = f.things.iter().filter(|t| t.kind == ThingKind::Gem && !matches!(f.rooms[t.room].kind, RoomKind::Vault | RoomKind::Secret)).collect();
            let (mut left, mut at, mut trip) = (gems.clone(), f.start, 0.);
            for _ in 0..f.toll { let s = f.steps(at); if let Some((k, d)) = left.iter().enumerate().map(|(k, t)| (k, s[f.idx(t.x, t.y)])).min_by_key(|x| x.1) { trip += d as f32; at = (left[k].x, left[k].y); left.remove(k); } }
            trip += f.steps(at)[f.idx(f.exit.0, f.exit.1)] as f32;
            put("toll and out, steps", trip);
            // How far one sees, standing anywhere: the longest of 32 looks, from every eleventh tile.
            let mut far = vec![];
            for i in (0..f.tiles.len()).step_by(11).filter(|&i| open(i)) { let (x, y) = ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5); far.push((0..32).map(|k| { let a = k as f32 * std::f32::consts::TAU / 32.; let mut d = 0.; while d < 60. && { let j = f.idx(x + a.cos() * d, y + a.sin() * d); open(j) && (f.door_at[j] < 0 || f.doors[f.door_at[j] as usize].broken) } { d += 0.5; } d }).fold(0., f32::max)); }
            put("longest look", far.iter().sum::<f32>() / far.len().max(1) as f32);
            put("people", f.spawns.len() as f32); put("solids", f.things.iter().filter(|t| t.solid).count() as f32);
        }
        println!("depth {depth}, {many} seeds: least, quarter, middle, three quarters, most");
        for (k, mut v) in n { println!("  {k:<22} {}   mean {:.2}", spread(&mut v), v.iter().sum::<f32>() / v.len() as f32); }
    }
}
