//! Takes the player out of the dungeon and looks at what goes on without: `cargo run -p gem_core --release --example watch
//! [-- FLOORS] [--seen] [--room SEED DEPTH ROOM]`. `--seen` marks every room as one that somebody has been in and left.

use gem_core::map::RoomKind;
use gem_core::watch::{Watch, alone, leave};
use std::collections::BTreeMap;

const SECS: f32 = 300.;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let floors: u32 = a.first().and_then(|n| n.parse().ok()).unwrap_or(24);
    let been = a.iter().any(|s| s == "--seen");
    if let Some(k) = a.iter().position(|s| s == "--room") {
        let n: Vec<u32> = a[k + 1..k + 4].iter().map(|s| s.parse().unwrap()).collect();
        let mut w = alone(n[0], n[1]);
        if been { for r in &mut w.floor.rooms { r.visited = true; } }
        let mut v = Watch::new();
        leave(&mut w, SECS, &mut |w| v.look(w));
        for s in v.sights.iter().filter(|s| s.room == n[2] as usize) { println!("{:6.1} {:?} {:?}", s.at, s.kind.0, s.kind.1); }
        return;
    }
    let work: Vec<(u32, u32)> = (0..floors).map(|s| (s * 131 + 7, s % 3 + 1)).collect();
    let rows: Vec<_> = std::thread::scope(|t| (0..4).map(|k| { let work = &work; t.spawn(move || work.iter().skip(k).step_by(4).flat_map(|&(seed, depth)| {
        let mut w = alone(seed, depth);
        if been { for r in &mut w.floor.rooms { r.visited = true; } }
        let mut v = Watch::new();
        leave(&mut w, SECS, &mut |w| v.look(w));
        w.floor.rooms.iter().filter(|r| r.dist >= 2 && !matches!(r.kind, RoomKind::Shop | RoomKind::Vault | RoomKind::Secret)).map(|r| (seed, depth, r.id, r.kind, w.floor.made_of(r.id), v.kinds(r.id), v.busy(r.id, 30., SECS), v.sights.iter().filter(|s| s.room == r.id).count())).collect::<Vec<_>>()
    }).collect::<Vec<_>>()) }).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect());
    let n = rows.len() as f32;
    let share = |f: &dyn Fn(&(u32, u32, usize, RoomKind, Option<gem_core::made::Made>, Vec<gem_core::watch::Kind>, usize, usize)) -> bool| 100. * rows.iter().filter(|r| f(r)).count() as f32 / n;
    println!("{floors} floors, {n} rooms, {SECS} s each, nobody there{}", if been { "; all of them visited before" } else { "" });
    println!("distinct happenings to a room: mean {:.2}; none in {:.0}%, 3 or more in {:.0}%, 6 or more in {:.0}%", rows.iter().map(|r| r.5.len()).sum::<usize>() as f32 / n, share(&|r| r.5.is_empty()), share(&|r| r.5.len() >= 3), share(&|r| r.5.len() >= 6));
    println!("stretches of 30 s with anything in them: mean {:.2} of 10; half or more in {:.0}% of rooms", rows.iter().map(|r| r.6).sum::<usize>() as f32 / n, share(&|r| r.6 >= 5));
    let mut of: BTreeMap<String, usize> = BTreeMap::new();
    for r in &rows { for k in &r.5 { *of.entry(format!("{:?}{}", k.0, k.1.map_or(String::new(), |m| format!(" {m:?}")))).or_default() += 1; } }
    let mut of: Vec<_> = of.into_iter().collect();
    of.sort_by_key(|o| std::cmp::Reverse(o.1));
    println!("{} kinds in all, and in how many rooms: {}", of.len(), of.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
    let mut best: Vec<_> = rows.iter().collect();
    best.sort_by_key(|r| std::cmp::Reverse((r.5.len(), r.6)));
    for r in best.iter().take(6) { println!("  seed {} depth {} room {} {:?} {:?}: {} kinds, {} of 10, {} in all", r.0, r.1, r.2, r.3, r.4, r.5.len(), r.6, r.7); }
}
