//! What the ground of a floor is like, who goes by it, and what that is not allowed to change.
use gem_core::data::Delver;
use gem_core::map::*;
use gem_core::props;
use gem_core::tuning::FLOORS;
use gem_core::World;
use std::collections::BTreeMap;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
/// The same for each of so many floors, on every depth, in the order of the seeds.
fn each<T: Send>(n: u32, of: impl Fn(u32, u32) -> T + Sync) -> Vec<Vec<T>> {
    let of = &of;
    (1..=FLOORS).map(|d| std::thread::scope(|s| (0..4).map(|t| s.spawn(move || (n * t / 4..n * (t + 1) / 4).map(|k| of(seed(k), d)).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect())).collect()
}
/// A floor with whoever lives on it, before the first step.
fn opened(seed: u32, depth: u32) -> World {
    let w = World::new(seed, Delver::ALL[0]);
    if depth == 1 { return w; }
    World::resume(&w.checkpoint().replace(" depth=1 ", &format!(" depth={depth} "))).expect("a save of its own")
}
/// How many there are of whatever is worth counting.
fn tally(w: &World) -> BTreeMap<String, f64> {
    let (f, mut n) = (&w.floor, BTreeMap::new());
    let mut add = |k: String, v: f64| *n.entry(k).or_insert(0.) += v;
    for m in &f.made { add("made".into(), 1.); add(format!("made {}", m.what.name()), 1.); }
    for m in &w.mobs { add("mobs".into(), 1.); add(format!("mob {:?}", m.kind), 1.); }
    for t in f.things.iter().filter(|t| !t.gone) {
        add(format!("thing {:?}", t.kind), 1.);
        if t.kind == ThingKind::Barrel { add(format!("barrel {}", props::holds(t).map_or("empty", |s| s.row().name)), 1.); }
    }
    for t in f.tiles.iter().filter(|t| **t == Tile::Water) { let _ = t; add("water tiles".into(), 1.); }
    for r in &f.rooms { add(format!("biome {:?}", r.biome), 1.); }
    for c in &w.growth.cells { add(format!("grown {}", c.stuff.row().name), 1.); }
    n
}
fn mean(all: &[BTreeMap<String, f64>]) -> BTreeMap<String, f64> {
    let mut sum = BTreeMap::new();
    for a in all { for (k, v) in a { *sum.entry(k.clone()).or_insert(0.) += v / all.len() as f64; } }
    sum
}

#[test]
#[ignore = "a report: what a floor holds on average, by depth"]
fn census() {
    let by: Vec<_> = each(1000, |s, d| tally(&opened(s, d))).iter().map(|a| mean(a)).collect();
    let names: std::collections::BTreeSet<_> = by.iter().flat_map(|b| b.keys()).collect();
    for k in names { let v: Vec<f64> = by.iter().map(|b| b.get(k).copied().unwrap_or(0.)).collect(); println!("{k:22} {:8.3} {:8.3} {:8.3} | {:8.3}", v[0], v[1], v[2], v.iter().sum::<f64>()); }
}
