//! What somebody meets again who comes back: `cargo run --release -p gem_core --example varies -- <how many> [first seed]`.
//! For each depth the share of runs that have a thing at all, how far floors differ in their numbers, and what the way through is
//! like; then how much of a run is new to whoever has played so many before, and whether the floors of one run have anything in
//! common that those of another have not. A thing in every floor is the frame of the game, and one in half of them is a surprise.
use gem_core::delve::measure;
use gem_core::map::*;
use std::collections::{BTreeMap, BTreeSet};

/// Least, a quarter up, middle, three quarters, most.
fn spread(v: &[f32]) -> String { let mut v = v.to_vec(); v.sort_by(f32::total_cmp); [0, 1, 2, 3, 4].map(|k| format!("{:.1}", v[(v.len() - 1) * k / 4])).join(" ") }
/// How far two lists rise and fall together, -1 to 1.
fn together(a: &[f32], b: &[f32]) -> f32 {
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    let (ma, mb) = (mean(a), mean(b));
    let (mut ab, mut aa, mut bb) = (0., 0., 0.);
    for (x, y) in a.iter().zip(b) { let (x, y) = (x - ma, y - mb); ab += x * y; aa += x * x; bb += y * y; }
    ab / (aa * bb).sqrt().max(1e-9)
}
struct Seen { has: BTreeSet<String>, names: Vec<&'static str>, n: BTreeMap<&'static str, f32>, way: String, /// Of every plain room, what one would tell of it.
    told: Vec<String> }

/// What somebody would say of a room who has been in it: its shape, what much of it is full of, and whether there is water, or rock standing in
/// the middle. Two rooms of which one says the same are the same room, however the tiles lie.
fn told(f: &Floor, r: &Room) -> String {
    let mut n: BTreeMap<String, u32> = BTreeMap::new();
    for t in f.things.iter().filter(|t| t.room == r.id && !matches!(t.kind, ThingKind::Torch | ThingKind::Banner | ThingKind::Web | ThingKind::Rubble | ThingKind::Vein)) { *n.entry(format!("{:?}", t.kind)).or_default() += 1; }
    let wet = (0..f.tiles.len()).filter(|&i| f.room_at[i] == r.id as i16 && f.tiles[i] == Tile::Water).count();
    // Rock that nobody gets to from outside the room.
    let shut = |x: i32, y: i32| !f.tiles[(y * f.w + x) as usize].open();
    let mut seen: BTreeSet<(i32, i32)> = BTreeSet::new();
    let edge = |x: i32, y: i32| x <= r.x || y <= r.y || x >= r.x + r.w - 1 || y >= r.y + r.h - 1;
    let mut q: Vec<(i32, i32)> = (r.y - 1..=r.y + r.h).flat_map(|y| (r.x - 1..=r.x + r.w).map(move |x| (x, y))).filter(|&(x, y)| edge(x, y) && shut(x, y)).collect();
    seen.extend(&q);
    while let Some((x, y)) = q.pop() { for (a, b) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] { if !edge(a, b) && shut(a, b) && seen.insert((a, b)) { q.push((a, b)); } } }
    let core = (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y))).filter(|&(x, y)| shut(x, y) && !seen.contains(&(x, y))).count();
    format!("{:?}{}{} {}", f.site(r.id).shape, if wet > 8 { " wet" } else { "" }, if core > 3 { " rock" } else { "" }, n.iter().filter(|k| *k.1 > 3).map(|k| k.0.as_str()).collect::<Vec<_>>().join(" "))
}

fn look(f: &Floor) -> Seen {
    let m = measure(f);
    let (mut has, mut n) = (BTreeSet::new(), BTreeMap::new());
    let open: Vec<usize> = (0..f.tiles.len()).filter(|&i| f.tiles[i].open()).collect();
    let share = |k: usize| k as f32 / open.len() as f32;
    for r in &f.rooms {
        let s = f.site(r.id);
        has.insert(format!("kind    {:?}", r.kind));
        has.insert(format!("biome   {:?}", r.biome));
        has.insert(format!("shape   {:?}", s.shape));
        has.insert(format!("purpose {:?}", s.purpose));
        if let Some(m) = f.made_of(r.id) { has.insert(format!("made    {}", m.name())); }
    }
    has.insert(format!("house   {:?}", f.plan.house));
    has.insert(format!("way in  {:?}", f.rooms[0].biome));
    for t in &f.things { has.insert(format!("thing   {:?}", t.kind)); }
    for s in &f.spawns { has.insert(format!("being   {:?}", s.kind)); }
    if !f.springs.is_empty() { has.insert("ground  brook".into()); }
    if f.tall { has.insert("ground  tall".into()); }
    // From the way in to the stair by the nearest rooms.
    let mut from = vec![usize::MAX; f.rooms.len()];
    let mut q = vec![f.exit_room];
    from[f.exit_room] = f.exit_room;
    let mut k = 0;
    while k < q.len() { for &o in &f.rooms[q[k]].links { if from[o] == usize::MAX { from[o] = q[k]; q.push(o); } } k += 1; }
    let (mut at, mut way) = (0, vec![]);
    while at != f.exit_room { at = from[at]; way.push(format!("{:?}", f.rooms[at].kind)); }
    let one = |r: usize| f.rooms[r].links.len();
    if (1..f.rooms.len()).any(|r| r != f.exit_room && from[r] != usize::MAX && {
        // A room that everybody goes through.
        let mut seen = vec![false; f.rooms.len()];
        (seen[0], seen[r]) = (true, true);
        let mut q = vec![0];
        while let Some(a) = q.pop() { for &o in &f.rooms[a].links { if !seen[o] { seen[o] = true; q.push(o); } } }
        !seen[f.exit_room]
    }) { has.insert("way     through one room".into()); }
    has.insert(format!("way     {} doors in, {} at the stair", one(0), one(f.exit_room)));
    let area = |r: &Room| f.room_at.iter().filter(|x| **x == r.id as i16).count();
    let big = f.rooms.iter().map(&area).max().unwrap_or(0);
    let cave = open.iter().filter(|&&i| usize::try_from(f.room_at[i]).is_ok_and(|r| f.site(r).shape == gem_core::place::Shape::Cave)).count();
    for (k, v) in [("across", f.w as f32), ("down", f.h as f32), ("open tiles", open.len() as f32), ("rooms", m.rooms as f32), ("loops", m.loops as f32), ("rooms, short way", m.short as f32),
        ("steps to the stair", m.walk as f32), ("biggest room", big as f32), ("biggest, share", share(big)), ("cave, share", share(cave)),
        ("water, share", share(open.iter().filter(|&&i| f.tiles[i] == Tile::Water).count())), ("passage, share", share(open.iter().filter(|&&i| f.room_at[i] < 0).count())),
        ("highest roof", open.iter().map(|&i| f.ceil[i] - f.ground[i]).fold(0., f32::max)), ("lowest ground", open.iter().map(|&i| f.ground[i]).fold(0., f32::min)),
        ("beings", f.spawns.len() as f32), ("kinds of beings", f.spawns.iter().map(|s| s.kind as u8).collect::<BTreeSet<_>>().len() as f32),
        ("things", f.things.len() as f32), ("made rooms", f.made.len() as f32)] { n.insert(k, v); }
    Seen { has, names: f.rooms.iter().map(|r| r.name).collect(), n, way: way.join(" "), told: f.rooms.iter().filter(|r| r.kind == RoomKind::Normal).map(|r| told(f, r)).collect() }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (many, from) = (a.get(1).map_or(300, |s| s.parse::<u32>().unwrap()), a.get(2).map_or(0, |s| s.parse::<u32>().unwrap()));
    let threads = std::thread::available_parallelism().map_or(4, usize::from).min(6) as u32;
    let mut runs: Vec<(u32, [Seen; 3])> = std::thread::scope(|s| {
        let all: Vec<_> = (0..threads).map(|t| s.spawn(move || (from..from + many).filter(|n| n % threads == t)
            .map(|n| (n, [1, 2, 3].map(|d| look(&Floor::generate(n.wrapping_mul(0x9e37_79b1), d, Options::default()))))).collect::<Vec<_>>())).collect();
        all.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    runs.sort_by_key(|r| r.0);
    for d in 0..3 {
        println!("\n== depth {}, {many} runs: in how many of a hundred", d + 1);
        let mut of: BTreeMap<&str, u32> = BTreeMap::new();
        for r in &runs { for h in &r.1[d].has { *of.entry(h).or_default() += 1; } }
        let mut by: BTreeMap<&str, Vec<(u32, &str)>> = BTreeMap::new();
        for (h, c) in &of { let (k, v) = h.split_at(8); by.entry(k).or_default().push((c * 100 / many, v)); }
        for (k, mut v) in by { v.sort_by(|a, b| b.cmp(a)); println!("{k}{}", v.iter().map(|(c, v)| format!("{v} {c}")).collect::<Vec<_>>().join(", ")); }
        println!("-- least, quarter, middle, three quarters, most");
        for k in runs[0].1[d].n.keys() { println!("{k:<20} {}", spread(&runs.iter().map(|r| r.1[d].n[k]).collect::<Vec<_>>())); }
        let mut ways: BTreeMap<&str, u32> = BTreeMap::new();
        for r in &runs { *ways.entry(&r.1[d].way).or_default() += 1; }
        let mut ways: Vec<_> = ways.into_iter().collect();
        ways.sort_by_key(|w| std::cmp::Reverse(w.1));
        println!("-- {} short ways in all; the commonest: {}", ways.len(), ways.iter().take(6).map(|w| format!("[{}] {}", w.0, w.1)).collect::<Vec<_>>().join(", "));
    }
    println!("\n== different short ways in ten runs, on the average, and in all of them");
    for d in 0..3 {
        let of = |r: &[(u32, [Seen; 3])]| r.iter().map(|r| r.1[d].way.as_str()).collect::<BTreeSet<_>>().len();
        let tens: Vec<usize> = runs.chunks_exact(10).map(of).collect();
        println!("depth {}: {:.1} of 10, {} of {many}", d + 1, tens.iter().sum::<usize>() as f32 / tens.len().max(1) as f32, of(&runs));
    }
    println!("\n== plain rooms of which one would say something else, in ten runs, on the average, and in all of them");
    for d in 0..3 {
        let of = |r: &[(u32, [Seen; 3])]| r.iter().flat_map(|r| &r.1[d].told).collect::<BTreeSet<_>>().len();
        let tens: Vec<usize> = runs.chunks_exact(10).map(of).collect();
        let all = runs.iter().map(|r| r.1[d].told.len()).sum::<usize>();
        println!("depth {}: {:.1} of {:.1}, {} of {all}", d + 1, tens.iter().sum::<usize>() as f32 / tens.len().max(1) as f32, all as f32 * 10. / many as f32, of(&runs));
    }
    // Everybody plays the runs in another order, so any stretch of them will do.
    println!("\n== how many of a hundred rooms, and of all that is there, are new in the nth run");
    for nth in [1, 2, 3, 5, 10, 20, 40] {
        let (mut fresh, mut all, mut new, mut tot) = (0, 0, 0, 0);
        for s in (0..runs.len().saturating_sub(nth)).step_by(7) {
            let before = &runs[s..s + nth - 1];
            let names: BTreeSet<&str> = before.iter().flat_map(|r| r.1.iter().flat_map(|f| f.names.iter().copied())).collect();
            let has: BTreeSet<&String> = before.iter().flat_map(|r| r.1.iter().flat_map(|f| &f.has)).collect();
            for f in &runs[s + nth - 1].1 { for n in &f.names { all += 1; fresh += !names.contains(n) as u32; } for h in &f.has { tot += 1; new += !has.contains(h) as u32; } }
        }
        println!("run {nth:>2}: rooms {:>3}, all else {:>3}", fresh * 100 / all.max(1), new * 100 / tot.max(1));
    }
    println!("\n== has a run a character: does what the first floor has much of say anything of the next? 1 always, 0 never");
    for k in ["open tiles", "rooms", "cave, share", "water, share", "passage, share", "biggest room", "beings", "things", "made rooms"] {
        let col = |d: usize| runs.iter().map(|r| r.1[d].n[k]).collect::<Vec<_>>();
        println!("{k:<16} first and second {:+.2}, second and third {:+.2}", together(&col(0), &col(1)), together(&col(1), &col(2)));
    }
    let same = runs.iter().filter(|r| { let h = |d: usize| r.1[d].has.iter().find(|h| h.starts_with("house")).unwrap(); h(0) == h(1) }).count();
    println!("the same house on the first two floors: {same} of {many}");
}
