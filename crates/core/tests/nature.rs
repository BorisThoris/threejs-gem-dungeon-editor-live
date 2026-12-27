//! What the ground of a floor is like, who goes by it, and what that is not allowed to change.
use gem_core::data::Delver;
use gem_core::map::*;
use gem_core::nature::*;
use gem_core::props;
use gem_core::rng::Rng;
use gem_core::tuning::nature::*;
use gem_core::tuning::FLOORS;
use gem_core::World;
use std::collections::BTreeMap;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
/// The same for each of so many floors, on every depth, in the order of the seeds.
fn each<T: Send>(n: u32, of: impl Fn(u32, u32) -> T + Sync) -> Vec<Vec<T>> { (1..=FLOORS).map(|d| many(n, |s| of(s, d))).collect() }
fn many<T: Send>(n: u32, of: impl Fn(u32) -> T + Sync) -> Vec<T> {
    gem_asked::map(0..n, |k| of(seed(k)))
}
/// Reuse the initial checkpoint across depths. Transpose back to depth then seed so
/// floating-point reductions see exactly the original order. Only observations survive.
fn observe<T: Send>(n: u32, of: impl Fn(&World) -> T + Sync) -> Vec<Vec<T>> {
    let rows = many(n, |s| row(&World::new(s, Delver::ALL[0]), &of));
    columns(rows)
}
fn row<T>(first: &World, of: impl Fn(&World) -> T) -> Vec<T> {
    let start = first.checkpoint();
    let mut row = vec![of(first)];
    for d in 2..=FLOORS {
        let text = start.replace(" depth=1 ", &format!(" depth={d} "));
        row.push(of(&World::resume(&text).expect("a save of its own")));
    }
    row
}
fn columns<T>(rows: Vec<Vec<T>>) -> Vec<Vec<T>> {
    let n = rows.len();
    let mut by: Vec<_> = (0..FLOORS).map(|_| Vec::with_capacity(n)).collect();
    for row in rows { for (column, item) in by.iter_mut().zip(row) { column.push(item); } }
    by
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
    for m in &w.mobs {
        add("mobs".into(), 1.);
        add(format!("mob {:?}", m.kind), 1.);
        // The historical placement census counted one spawn per roost. Each roost now
        // has six bodies while the other spawns are still placed at the same rate.
        if m.kind == MobKind::Bats && !m.flag { add("bat roosts".into(), 1.); }
        if m.kind != MobKind::Bats || !m.flag { add("mob placements".into(), 1.); }
    }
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
    let by: Vec<_> = observe(1000, tally).iter().map(|a| mean(a)).collect();
    let names: std::collections::BTreeSet<_> = by.iter().flat_map(|b| b.keys()).collect();
    for k in names { let v: Vec<f64> = by.iter().map(|b| b.get(k).copied().unwrap_or(0.)).collect(); println!("{k:22} {:8.3} {:8.3} {:8.3} | {:8.3}", v[0], v[1], v[2], v.iter().sum::<f64>()); }
}

/// How much more of something there is where a thing is than where it might as well have been: the mean over all of them of the
/// one less the other, and how many there were.
#[derive(Default)]
struct More { sum: f64, n: u32 }
impl More {
    fn add(&mut self, here: f32, others: &[f32]) { if !others.is_empty() { self.sum += (here - others.iter().sum::<f32>() / others.len() as f32) as f64; self.n += 1; } }
    fn mean(&self) -> f64 { self.sum / self.n.max(1) as f64 }
}
fn total(all: Vec<Vec<BTreeMap<String, More>>>) -> BTreeMap<String, More> {
    let mut out: BTreeMap<String, More> = BTreeMap::new();
    for (k, m) in all.into_iter().flatten().flatten() { let o = out.entry(k).or_default(); o.sum += m.sum; o.n += m.n; }
    out
}
/// What stands on what, on one floor.
fn leaning(w: &World) -> BTreeMap<String, More> {
    let (f, mut out) = (&w.floor, BTreeMap::<String, More>::new());
    let marks = Bent::ALL.map(|b| (0..f.rooms.len()).map(|r| f.room_has(r, b)).collect::<Vec<_>>());
    let has = |r: usize, b: Bent| marks[b as usize][r];
    // Whatever could have been a made room: plain, far enough in, with two asleep in it.
    let could: Vec<usize> = f.rooms.iter().filter(|r| r.kind == RoomKind::Normal && r.dist >= 2 && f.spawns.iter().filter(|s| s.kind == MobKind::Bonehand && s.room == r.id).count() > 1).map(|r| r.id).collect();
    let eligible = Bent::ALL.map(|b| could.iter().map(|&r| has(r, b)).collect::<Vec<_>>());
    for m in &f.made { for b in Bent::ALL {
        out.entry(format!("{} {}", m.what.name(), b.name())).or_default().add(has(m.room, b), &eligible[b as usize]);
    } }
    for r in &f.rooms { for b in Bent::ALL { out.entry(format!("{:?} {}", r.biome, b.name())).or_default().add(has(r.id, b), &marks[b as usize]); } }
    let open: Vec<(f32, f32)> = (0..f.tiles.len()).filter(|&i| f.tiles[i].open()).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5)).collect();
    let over = |b: Bent| open.iter().map(|p| f.nature.at(p.0, p.1, b)).collect::<Vec<_>>();
    let (wet, hot) = (over(Bent::Wet), over(Bent::Hot));
    // Rooms with a vein in them, beside the rooms that might have had it.
    let rock: Vec<f32> = f.rooms.iter().filter(|r| matches!(r.kind, RoomKind::Normal | RoomKind::Treasure | RoomKind::Memory | RoomKind::Ledger)).map(|r| has(r.id, Bent::Ore)).collect();
    for t in &f.things {
        if t.kind == ThingKind::Vein { out.entry("vein ore".into()).or_default().add(has(t.room, Bent::Ore), &rock); }
        // A seam beside the other walls where that ore might have been.
        if t.kind == ThingKind::Ore {
            let (ore, deepest) = (gem_core::secrets::Ore::of(t), f.rooms.iter().map(|r| r.dist).max().unwrap() as f32);
            let might: Vec<f32> = open.iter().filter(|p| f.room_at[f.idx(p.0, p.1)] >= 0 && [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].iter().any(|d| f.tile(p.0 + d.0, p.1 + d.1) == Tile::Wall))
                .filter(|p| gem_core::secrets::belongs(f, ore, p.0, p.1, f.room_at[f.idx(p.0, p.1)] as usize, deepest)).map(|p| f.nature.at(p.0, p.1, Bent::Ore)).collect();
            out.entry("seam ore".into()).or_default().add(f.nature.at(t.x, t.y, Bent::Ore), &might);
        }
        if matches!(t.kind, ThingKind::Mushroom | ThingKind::Sporecap) { out.entry("mushroom wet".into()).or_default().add(f.nature.at(t.x, t.y, Bent::Wet), &wet); }
        if let Some(s) = props::holds(t).filter(|_| t.kind == ThingKind::Barrel) { for (b, all) in [(Bent::Wet, &wet), (Bent::Hot, &hot)] { out.entry(format!("barrel of {} {}", s.row().name, b.name())).or_default().add(f.nature.at(t.x, t.y, b), all); } }
    }
    for (k, i) in f.tiles.iter().enumerate().filter(|t| *t.1 == Tile::Water) { let _ = i; out.entry("water wet".into()).or_default().add(f.nature.at((k as i32 % f.w) as f32, (k as i32 / f.w) as f32, Bent::Wet), &wet); }
    let wets = wet.iter().sum::<f32>() / wet.len() as f32;
    for c in w.growth.cells.iter().step_by(8) { let p = w.growth.spot(c.at); out.entry(format!("{} wet", c.stuff.row().name)).or_default().add(f.nature.at(p.0, p.1, Bent::Wet), &[wets]); }
    let homes: Vec<usize> = f.rooms.iter().filter(|r| r.kind == RoomKind::Normal).map(|r| r.id).collect();
    let home_marks = Bent::ALL.map(|b| homes.iter().map(|&r| has(r, b)).collect::<Vec<_>>());
    for m in w.mobs.iter().filter(|m| gem_core::beings::made(m.kind)) { for b in Bent::ALL { out.entry(format!("{:?} {}", m.kind, b.name())).or_default().add(has(m.room as usize, b), &home_marks[b as usize]); } }
    let pools: Vec<f32> = w.mobs.iter().filter(|m| matches!(m.kind, MobKind::Toad | MobKind::Wisp)).map(|m| f.nature.at(m.x, m.y, Bent::Ether)).collect();
    if pools.len() > 1 { for m in w.mobs.iter().filter(|m| m.kind == MobKind::Wisp) { out.entry("wisp ether".into()).or_default().add(f.nature.at(m.x, m.y, Bent::Ether), &pools); } }
    out
}

/// Every kind of ground is somewhere on nearly every floor, in part of it; and it is not the same everywhere.
#[test]
fn a_floor_is_wet_here_and_hot_there() {
    if !gem_asked::all("shares of 300 floors") { return; }
    const N: u32 = 300;
    let floors = each(N, |s, d| { let f = Floor::generate(s, d, Options::default()); let n = f.rooms.len() as f32;
        (Bent::ALL.map(|b| (0..f.rooms.len()).filter(|&r| f.room_has(r, b) > MARKED).count() as f32 / n), f.nature.cells.iter().any(|c| c[0] as f32 > MEETS * 255. && c[1] as f32 > MEETS * 255.)) });
    for (d, all) in floors.iter().enumerate() {
        for (k, b) in Bent::ALL.into_iter().enumerate() {
            let share = all.iter().filter(|f| f.0[k] > 0.).count() as f32 / N as f32;
            let much = all.iter().map(|f| f.0[k]).sum::<f32>() / N as f32;
            println!("depth {}: {:5} is on {share:.2} of floors, in {much:.2} of the rooms, at most {:.2}", d + 1, b.name(), all.iter().map(|f| f.0[k]).fold(0., f32::max));
            assert!(share > 0.8, "{b:?} is on {share} of the floors at depth {}", d + 1);
            assert!(all.iter().all(|f| f.0[k] < 0.75), "a floor that is all {b:?}");
        }
        println!("depth {}: water meets heat on {:.2} of floors", d + 1, all.iter().filter(|f| f.1).count() as f32 / N as f32);
    }
}

/// Each number is how much more of it, on a scale of 0 to 1, than where the same thing might have been on the same floor.
#[test]
fn everything_is_where_the_ground_is_for_it() {
    if !gem_asked::all("means over 1600 floors") { return; }
    // Some of these rooms are on one floor in twenty: of fewer floors than this the numbers are half chance.
    let all = total(observe(1600, leaning));
    for (k, m) in &all { println!("{k:28} {:+.3}  ({})", m.mean(), m.n); }
    for (k, least) in [("cistern wet", 0.06), ("smithy hot", 0.05), ("smithy ore", 0.05), ("kitchen hot", 0.1), ("overgrown wet", 0.08), ("rot wet", 0.1), ("nest ether", 0.1), ("Cistern wet", 0.12), ("Moss wet", 0.08), ("Ember hot", 0.15), ("Stone ore", 0.08), ("Bone ether", 0.03),
        ("water wet", 0.15), ("mushroom wet", 0.1), ("creeper wet", 0.15), ("vein ore", 0.15), ("seam ore", 0.05), ("wisp ether", 0.08), ("barrel of water wet", 0.1), ("barrel of lamp oil hot", 0.1)] {
        let m = &all[k];
        assert!(m.n > 40 && m.mean() > least, "{k}: {:+.3} over {}", m.mean(), m.n);
    }
}

/// Goes from room to room until the water is found, and says how many rooms that took. A visitor sees the doorways of the rooms
/// they have been in and what the ground is like at them, on both sides of the sill, and nothing of what is beyond. `follows`: takes
/// the wettest doorway not yet gone through. Otherwise: any of them.
fn looks_for_water(f: &Floor, goal: &[usize], rng: &mut Rng, follows: bool) -> usize {
    let mut been = vec![0];
    while !goal.iter().any(|g| been.contains(g)) {
        let ways: Vec<(f32, usize)> = f.doors.iter().filter(|d| matches!(d.kind, DoorKind::Door | DoorKind::Arch) && been.contains(&d.room) && !been.contains(&d.other)).map(|d| {
            let ((x, y), (a, b)) = (d.center(), if d.across { (2., 0.) } else { (0., 2.) });
            ((f.nature.at(x + a, y + b, Bent::Wet) + f.nature.at(x - a, y - b, Bent::Wet)) / 2., d.other)
        }).collect();
        if ways.is_empty() { break; }
        let best = if follows { ways.iter().copied().reduce(|a, b| if b.0 > a.0 { b } else { a }).unwrap() } else { *rng.pick(&ways) };
        been.push(best.1);
    }
    been.len()
}
#[test]
fn whoever_goes_where_it_is_wetter_finds_the_water() {
    if !gem_asked::all("a mean over 400 floors") { return; }
    let by = each(400, |s, d| {
        let f = Floor::generate(s, d, Options::default());
        // The most water there is in one room, if that is any distance off.
        let mut wet = vec![0; f.rooms.len()];
        for (i, t) in f.tiles.iter().enumerate() { if *t == Tile::Water && f.room_at[i] >= 0 { wet[f.room_at[i] as usize] += 1; } }
        let most = (0..wet.len()).filter(|&r| f.rooms[r].dist > 1 && !matches!(f.rooms[r].kind, RoomKind::Secret | RoomKind::Vault)).max_by_key(|&r| wet[r])?;
        if wet[most] < 6 { return None; }
        let mut rng = Rng::named(s, "walk");
        let blind = (0..20).map(|_| looks_for_water(&f, &[most], &mut rng, false)).sum::<usize>() as f32 / 20.;
        Some((looks_for_water(&f, &[most], &mut rng, true) as f32, blind))
    });
    for (d, all) in by.iter().enumerate() {
        let all: Vec<(f32, f32)> = all.iter().flatten().copied().collect();
        let n = all.len() as f32;
        let (by_it, blind) = (all.iter().map(|a| a.0).sum::<f32>() / n, all.iter().map(|a| a.1).sum::<f32>() / n);
        println!("depth {}: {by_it:.2} rooms by the ground, {blind:.2} without, over {n} floors; sooner on {:.2}", d + 1, all.iter().filter(|a| a.0 < a.1).count() as f32 / n);
        if n > 100. { assert!(by_it < blind * 0.85, "depth {}: {by_it} against {blind}", d + 1); }
    }
}

/// Opening a floor can remove barrels. Count only those still there, as in tally.
fn barrels(start: World) -> Vec<[u32; 3]> {
    use gem_matter::Stuff;
    start.lab_depths().map(|w| {
        let mut counts = [0; 3];
        for t in w.floor.things.iter().filter(|t| t.kind == ThingKind::Barrel && !t.gone) {
            let i = match props::holds(t) { Some(Stuff::Water) => 0, Some(Stuff::Oil) => 1, None => 2, Some(_) => continue };
            counts[i] += 1;
        }
        counts
    }).collect()
}

fn barrel_means(rows: &[Vec<[u32; 3]>]) -> Vec<[f64; 3]> {
    let n = rows.len();
    // Keep the seed order and divide before addition just as in mean().
    (0..FLOORS as usize).map(|d| [0, 1, 2].map(|i| rows.iter().map(|row| row[d][i] as f64 / n as f64).sum())).collect()
}

#[test]
fn the_shared_lab_start_counts_the_same_live_barrels() {
    gem_asked::map(gem_asked::seeds(24), |k| {
        let counts = barrels(World::new(seed(k), Delver::ALL[0]));
        assert_eq!(counts.len(), FLOORS as usize);
        for depth in 1..=FLOORS {
            let opened = tally(&World::lab_on(Floor::generate(seed(k), depth, Options::default())));
            let original = ["barrel water", "barrel lamp oil", "barrel empty"].map(|key| opened.get(key).copied().unwrap_or(0.) as u32);
            assert_eq!(counts[depth as usize - 1], original, "seed {}, depth {depth}", seed(k));
        }
    });
}

// The population, ore and live-barrel checks start with identical worlds.
// Keep their different opening rules, but generate that starting world only once.
fn population(common: u32, rare: u32) -> (Vec<BTreeMap<String, f64>>, Vec<[f64; 3]>) {
    assert!(common > 0 && common <= rare);
    let observe_seed = |k| {
        let first = World::new(seed(k), Delver::ALL[0]);
        let sample = if k < common { row(&first, tally) } else { vec![tally(&first)] };
        let ore = sample[0].get("thing Ore").copied().unwrap_or(0.);
        ((k < common).then_some(sample), ore, barrels(first))
    };
    // Balance the more expensive three-depth observations across the same workers.
    let mut observations = gem_asked::map(0..common, observe_seed);
    observations.extend(gem_asked::map(common..rare, observe_seed));
    let mut samples = Vec::new();
    let mut counts = Vec::new();
    let mut ore = 0.;
    for (sample, n, live) in observations {
        if let Some(sample) = sample { samples.push(sample); }
        ore += n;
        counts.push(live);
    }
    let mut by: Vec<_> = columns(samples).iter().map(|a| mean(a)).collect();
    by[0].insert("thing Ore".into(), ore / rare as f64);
    (by, barrel_means(&counts))
}

#[test]
fn the_combined_census_matches_independent_starts() {
    let mut expected: Vec<_> = observe(2, tally).iter().map(|a| mean(a)).collect();
    let ore: f64 = many(5, |s| tally(&opened(s, 1)).get("thing Ore").copied().unwrap_or(0.)).into_iter().sum();
    expected[0].insert("thing Ore".into(), ore / 5.);
    let live = many(5, |s| barrels(World::new(s, Delver::ALL[0])));
    assert_eq!(population(2, 5), (expected, barrel_means(&live)));
}

/// Where things are has changed, and how many there are has not. The numbers are those of `ether-engine` at
/// 1c97161b, which has no map of the ground: the mean of a thousand floors at each depth, by the census above run in a copy of that commit.
/// Whoever changes them counts again without the ground, never with it. Only the ore of the first floor is counted with it, over 2000
/// floors at 716f4d656: the stream and the forges had moved it since, before a floor had more than three ways to lie.
#[test]
fn there_is_as_much_of_everything_as_there_was() {
    if !gem_asked::all("means over 2000 floors") { return; }
    const WERE: [(&str, [f64; 3], f64); 9] = [
        ("made", [0.502, 1.322, 1.938], 0.12), ("mob placements", [14.98, 26.96, 28.39], 0.04), ("mob Bonehand", [4.98, 7.96, 10.68], 0.01), ("thing Vein", [2., 3., 4.], 0.01), ("thing Ore", [0.473, 2.341, 3.556], 0.15),
        ("mob Rat", [3.05, 4.46, 5.32], 0.08), ("mob Louse", [1.93, 3.13, 1.15], 0.25), ("thing Gem", [8.95, 11.04, 13.00], 0.03), ("thing Barrel", [14.44, 17.44, 18.48], 0.08),
    ];
    // Ore is rare on the first floor. Retain all 2000 seeds for it and barrel contents.
    let (by, live) = population(400, 2000);
    let mut drift = vec![];
    for (k, were, within) in WERE { for (d, was) in were.into_iter().enumerate() {
        let is = by[d].get(k).copied().unwrap_or(0.);
        println!("{k:14} depth {}: {is:.3}, and was {was:.3}", d + 1);
        if !((is / was - 1.).abs() < within) { drift.push(format!("{k} at depth {}: {is:.3}, and was {was}", d + 1)); }
    } }
    assert!(drift.is_empty(), "{}", drift.join("\n"));
    for (depth, floor) in by.iter().enumerate() {
        let n = |k| floor.get(k).copied().unwrap_or_default();
        let (bats, roosts, mobs) = (n("mob Bats"), n("bat roosts"), n("mobs"));
        println!("bodies at depth {}: {mobs:.3}, including {bats:.3} bats in {roosts:.3} roosts", depth + 1);
        assert!(roosts > 0. && (bats - roosts * gem_core::tuning::roost::IN_ONE as f64).abs() < 1e-8);
    }
    // Over all three there are enough of them to be stricter.
    let made: f64 = by.iter().map(|b| b["made"]).sum();
    assert!((made / 3.762 - 1.).abs() < 0.04, "{made:.3} rooms made of something to a run, and there were 3.762");
    // As many of each in the barrels. They stand together, so it takes as many floors to tell.
    for [water, oil, empty] in live {
        assert!((water / empty - 1.).abs() < 0.08 && (oil / empty - 1.).abs() < 0.08);
    }
}

/// The builders go by the ground before there is a floor, and everybody after them by what lies under it: the same thing.
#[test]
fn what_the_builders_saw_is_what_is_under_the_floor() {
    let (mut off, mut n) = (0., 0.);
    for k in gem_asked::seeds(60) { for d in 1..=FLOORS {
        let (f, g) = (Floor::generate(seed(k), d, Options::default()), Ground::of(seed(k), d));
        assert_eq!(f.nature, Floor::generate(seed(k), d, Options::default()).nature);
        for r in &f.rooms {
            let was = g.cell(r.cx, r.cy);
            for b in Bent::ALL { off += (f.room_has(r.id, b) - was[b as usize]).abs(); n += 1.; }
            // What the map does not show nobody may ask about.
            if r.kind == RoomKind::Secret { assert_eq!(f.room_bent(r.id), None); }
        }
    } }
    // A square of the map is not where the middle of a room is, to the tile.
    println!("off by {:.3} on average", off / n);
    if gem_asked::all("a mean over 60 seeds") { assert!(off / n < 0.06); }
}
#[test]
fn a_stuff_nobody_has_told_the_ground_about_has_its_place_all_the_same() {
    use gem_matter::Stuff;
    let most = |w: Wants| Bent::ALL.into_iter().max_by(|a, b| w[*a as usize].total_cmp(&w[*b as usize])).unwrap();
    for (s, b) in [(Stuff::Water, Bent::Wet), (Stuff::Ice, Bent::Wet), (Stuff::Creeper, Bent::Wet), (Stuff::Fungus, Bent::Wet), (Stuff::Slag, Bent::Hot), (Stuff::Ember, Bent::Hot), (Stuff::Iron, Bent::Ore), (Stuff::Gold, Bent::Ore), (Stuff::Gem, Bent::Ore), (Stuff::Ether, Bent::Ether)] {
        assert_eq!(most(stuff_wants(s)), b, "{s:?}");
    }
    for m in gem_core::made::Made::ALL { assert!(made_wants(m).iter().any(|w| *w > 0.1), "{m:?} goes anywhere"); }
    // The best of some places, and with a roll that outweighs the ground any of them.
    let n = Nature { w: 3, h: 1, cells: vec![[0, 9, 0, 0], [200, 0, 0, 0], [90, 0, 255, 0]] };
    let at = [(1., 1.), (5., 1.), (9., 1.)];
    let mut rng = Rng::new(3);
    assert_eq!(n.pick(&mut rng, at, stuff_wants(Stuff::Water), 0.1), Some(1));
    assert!((0..60).map(|_| n.pick(&mut rng, at, [0.1, 0., 0., 0.], 9.).unwrap()).collect::<std::collections::BTreeSet<_>>().len() == 3);
    assert_eq!(n.pick(&mut rng, [], [1.; 4], 0.), None);
}

/// The plan of the floor says of what a room is made, and it says that by the ground: its own kind above all, and of the others as much
/// as the ground is for them.
#[test]
fn what_a_room_is_made_of_is_in_the_plan_and_goes_by_the_ground() {
    let (mut wet, mut dry) = ((0., 0), (0., 0));
    for k in gem_asked::seeds(60) { for d in 1..=FLOORS {
        let f = Floor::generate(seed(k), d, Options::default());
        for r in &f.rooms {
            let of = f.site(r.id).blend;
            assert!(Biome::Timber as usize == 0 && (0..6).all(|b| of.0[b] <= of.0[r.biome as usize]), "seed {k} depth {d} room {}: {of:?} and built as {:?}", r.id, r.biome);
            // Of the two that want water, whichever this one is not.
            let damp = of.0[Biome::Moss as usize].max(of.0[Biome::Cistern as usize]) as f32 / 255.;
            if matches!(r.biome, Biome::Moss | Biome::Cistern) || d == 3 { continue; }
            let to = if f.room_has(r.id, Bent::Wet) > MARKED { &mut wet } else { &mut dry };
            to.0 += damp; to.1 += 1;
        }
    } }
    let (wet, dry) = (wet.0 / wet.1 as f32, dry.0 / dry.1 as f32);
    println!("a wet room that is not built for it is {wet:.2} so, and a dry one {dry:.2}");
    if gem_asked::all("means over 60 seeds") { assert!(wet > dry + 0.2); }
}

/// `made_of` is told by hand which stuffs a kind of room has in it. This looks into the rooms: each of them must really be there, lying,
/// standing, held in something or in the grains of what stands there.
#[test]
fn a_made_room_has_in_it_what_the_ground_was_asked_for() {
    if !gem_asked::all("a share of the rooms of 200 floors") { return; }
    use gem_matter::{Figure, Stuff};
    let mut seen: BTreeMap<&str, (u32, BTreeMap<String, u32>)> = BTreeMap::new();
    for f in each(200, |s, d| Floor::generate(s, d, Options::default())).into_iter().flatten() { for m in &f.made {
        let mut has: Vec<Stuff> = m.lies.iter().map(|l| l.stuff).collect();
        for t in f.things.iter().filter(|t| t.room == m.room) {
            has.extend(gem_core::store::behind(t)); has.extend(props::holds(t));
            let name = format!("{:?}", t.kind);
            if let Some(g) = Figure::ALL.iter().find(|g| format!("{g:?}") == name) { has.extend(gem_matter::plan(*g).slots.iter().map(|s| s.stuff)); }
        }
        if (0..f.tiles.len()).any(|i| f.tiles[i] == Tile::Water && f.room_at[i] == m.room as i16) { has.push(Stuff::Water); }
        let e = seen.entry(m.what.name()).or_default();
        e.0 += 1;
        for s in made_of(m.what).iter().filter(|s| has.contains(s)) { *e.1.entry(format!("{s:?}")).or_default() += 1; }
    } }
    println!("{seen:?}");
    for m in gem_core::made::Made::ALL { if let Some((n, of)) = seen.get(m.name()) { for s in made_of(m) {
        let k = of.get(&format!("{s:?}")).copied().unwrap_or(0);
        assert!(k * 2 > *n, "{s:?} is in {k} of {n} rooms that are a {}: say in `made_of` (nature.rs) what really is in it", m.name());
    } } }
}

/// Above there is no rock to have anything in it: nobody who asks there is told anything, and nobody falls over the question.
#[test]
fn the_ground_has_nothing_to_say_under_the_sky() {
    let mut w = World::above(7, Delver::ALL[0]);
    assert_eq!(w.floor.nature, Nature::default());
    for (x, y) in [(1., 1.), (w.floor.start.0, w.floor.start.1), (w.floor.w as f32 - 1., w.floor.h as f32 - 1.)] { assert!(w.floor.nature.has(x, y) == [0.; 4] && !w.floor.nature.steams(x, y)); }
    for r in 0..w.floor.rooms.len() { assert_eq!(w.floor.room_bent(r), None); }
    for _ in 0..120 { w.step(&Default::default()); }
}


#[test]
fn the_shared_start_opens_the_same_floors_in_the_same_order() {
    let fingerprint = |w: &World| (w.seed, w.depth, gem_core::tape::sums(w), tally(w));
    assert_eq!(observe(2, fingerprint), each(2, |s, d| fingerprint(&opened(s, d))));
}
