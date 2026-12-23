//! One room, biome, creature or thing by itself, and the shaders and pictures of a checkout. For `capture`; the game has none of it.

use gem_art::Atlas;
use gem_core::{World, green};
use gem_core::map::*;
use gem_core::tries::{Aim, MOBS, Put, THINGS};
use gem_matter::{Stuff, V, trial};
use std::path::Path;

const BIOMES: [Biome; 6] = [Biome::Timber, Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone];

/// Says what is wrong and ends the program, as a failure.
fn wrong(what: String) -> ! { eprintln!("{what}"); std::process::exit(2) }

/// The checkout's shaders from here on. They are all read and checked first.
pub fn shaders(from: &Path) {
    #[cfg(feature = "look")]
    match gem_render::fresh::from(from) {
        Ok(said) if said.is_empty() => println!("shaders: as they were built in"),
        Ok(said) => println!("shaders: from the checkout, changed: {}", said.join(", ")),
        Err(e) => wrong(e),
    }
    #[cfg(not(feature = "look"))]
    wrong(format!("cannot read {}: this was built without `--features look`", from.display()))
}
/// The checkout's pictures; what it has no files for is as it was built in.
pub fn atlas(from: Option<&Path>) -> Atlas {
    let Some(dir) = from.map(|f| f.join("assets")) else { return Atlas::load() };
    let names = ["color.png", "shape.png", "atlas.bin"];
    if !names.iter().any(|f| dir.join(f).exists()) { return Atlas::load(); }
    // The three belong together: some of one bake and some of another would be nobody's.
    let [color, shape, table] = names.map(|f| std::fs::read(dir.join(f)).unwrap_or_else(|e| wrong(format!("{}: {e}", dir.join(f).display()))));
    Atlas::decode(&color, &shape, &table)
}

pub fn list() {
    for p in gem_core::scene::Place::ALL { println!("room {}", p.name()); }
    for b in BIOMES { println!("biome {}", format!("{b:?}").to_lowercase()); }
    for (what, p) in puts() { println!("{} {}", if matches!(p, Put::Mob(..)) { "creature" } else { "thing" }, what.replace(' ', "_")); }
}
fn puts() -> impl Iterator<Item = (String, Put)> { MOBS.into_iter().map(|k| Put::Mob(k, false)).chain(THINGS.into_iter().map(|(k, n)| Put::Thing(k, n))).map(|p| (p.name(), p)) }
pub fn biome(name: &str) -> Biome { BIOMES.into_iter().find(|b| format!("{b:?}").eq_ignore_ascii_case(name)).unwrap_or_else(|| wrong(format!("no biome called {name}"))) }

/// Another world in the lab. The same floor again goes under another number, or the renderer would take it for the one it has drawn.
pub fn enter(w: &mut World, mut new: World) {
    if w.floor.seed == new.floor.seed { new.floor.seed ^= 0x100_0000; }
    *w = new;
}

/// Stands as far from the middle of these tiles as the middle can be seen from, like `World::lab_kind`.
fn stand(w: &mut World, x0: i32, y0: i32, x1: i32, y1: i32, room: Option<usize>) {
    let f = &w.floor;
    let mid = ((x0 + x1 + 1) as f32 / 2., (y0 + y1 + 1) as f32 / 2.);
    let far = |p: &(f32, f32)| (p.0 - mid.0).hypot(p.1 - mid.1) - if gem_core::nav::clear(f, p.0, p.1, mid.0, mid.1, false) { 0. } else { 50. };
    let at = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x as f32 + 0.5, y as f32 + 0.5)))
        .filter(|p| { let i = f.idx(p.0, p.1); f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 && room.is_none_or(|r| f.room_at[i] == r as i16) && !f.things.iter().any(|t| !t.gone && (t.x - p.0).hypot(t.y - p.1) < 0.7) })
        .max_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or_else(|| wrong(format!("nowhere to stand in {x0} {y0} {x1} {y1}")));
    if let Ok(r) = usize::try_from(f.room_of(at.0, at.1)) { w.floor.rooms[r].visited = true; }
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.lives, p.max_lives) = (at.0, at.1, at.0, at.1, 9, 9);
    p.face = (mid.1 - at.1).atan2(mid.0 - at.0);
}

/// The nth plain room of a biome that the dungeon really has, no drawing twice, with nobody on the floor but who belongs there.
pub fn ground(b: Biome, nth: usize) -> World {
    let mut seen: Vec<&str> = vec![];
    for k in 0..600u32 {
        let f = Floor::generate(11 + k / FLOORS, k % FLOORS + 1, Options::default());
        for r in 0..f.rooms.len() {
            let q = &f.rooms[r];
            if q.biome != b || q.kind != RoomKind::Normal || f.made_of(r).is_some() || seen.contains(&q.name) { continue; }
            seen.push(q.name);
            if seen.len() <= nth { continue; }
            let (x, y, w, h) = (q.x, q.y, q.w, q.h);
            println!("{b:?}: {:?}, room {r} of seed {} depth {}", q.name, f.seed, f.depth);
            let mut world = World::lab_on(f);
            world.mobs.retain(|m| m.room == r as i32 && m.kind != MobKind::Warden);
            stand(&mut world, x, y, x + w - 1, y + h - 1, Some(r));
            return world;
        }
    }
    wrong(format!("no more than {} different plain rooms of {b:?}", seen.len()))
}
const FLOORS: u32 = gem_core::tuning::FLOORS;

/// A piece of a real floor: a room by its number, or from one tile to another. All round it is rock, and nobody is there.
pub fn chunk(seed: u32, depth: u32, what: &[i32]) -> World {
    let mut f = Floor::generate(seed, depth, Options::default());
    let [x0, y0, x1, y1] = match *what {
        [r] => { let q = f.rooms.get(r as usize).unwrap_or_else(|| wrong(format!("that floor has {} rooms", f.rooms.len()))); [q.x, q.y, q.x + q.w - 1, q.y + q.h - 1] }
        [a, b, c, d] if (0..=c).contains(&a) && (0..=d).contains(&b) && c < f.w && d < f.h => [a, b, c, d],
        _ => wrong(format!("a chunk is SEED DEPTH ROOM or SEED DEPTH X0 Y0 X1 Y1, within {} x {}", f.w, f.h)),
    };
    let inside = |x: i32, y: i32| (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
    for i in 0..f.tiles.len() { if f.tiles[i].open() && !inside(i as i32 % f.w, i as i32 / f.w) { f.tiles[i] = Tile::Wall; f.flags[i] = SOLID | OPAQUE; } }
    for t in &mut f.things { if !inside(t.x.floor() as i32, t.y.floor() as i32) { t.gone = true; } }
    f.spawns.retain(|m| m.kind != MobKind::Warden && inside(m.x.floor() as i32, m.y.floor() as i32));
    let mut w = World::lab_on(f);
    stand(&mut w, x0, y0, x1, y1, None);
    w
}

/// A creature, awake, or a thing, a few steps off in the Assay Room and nobody else there; what grew stands in a clearing. And how
/// far up or down to look at it.
pub fn show(name: &str) -> (World, f32) {
    let put = puts().find(|p| p.0.eq_ignore_ascii_case(name)).unwrap_or_else(|| wrong(format!("nothing called {name}"))).1;
    let (mut w, far, pitch) = match put {
        Put::Thing(k, _) if green::is_wood(k) => (World::lab_glade(5, gem_core::sky::Weather { hour: 11., cloud: 0.2, wind: 1., warm: 14., ..Default::default() }), if green::is_tree(k) { 6.5 } else { 3.5 }, if green::is_tree(k) { 0.2 } else { -0.2 }),
        Put::Mob(..) => (World::lab(5), 4., 0.),
        _ => (World::lab(5), 3., -0.2),
    };
    w.mobs.clear();
    if !w.floor.is_land() { (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 10.5, 9.5, 10.5); }
    let (x, y) = (w.player.x, w.player.y);
    let to = Aim { eye: V(x, y, gem_core::tuning::EYE_H), dir: V(0., -1., 0.), spot: (x, y - far), room: Some((x, y - far)) };
    if let Err(e) = w.lab_do(|w| w.lab_put(put, true, &to)) { wrong(format!("{name}: {e}")); }
    (w, pitch)
}

/// One number of one stuff, for this lab alone: its world carries the rows it goes by.
pub fn bank(w: &mut World, s: Stuff, number: &str, to: f32) {
    let n = trial::Number::named(number).unwrap_or_else(|| wrong(format!("no number called {number}: {}", trial::Number::ALL.map(|n| n.name()).join(" "))));
    let rows = trial::with(w.trial(), s, n, to).unwrap_or_else(|| wrong(format!("{s:?} has no {number} that can be turned")));
    let now = n.of(trial::seen(Some(rows), s)).unwrap_or(to);
    println!("bank: {s:?} {number} is {now}, was {}{}", n.of(s.written()).unwrap_or(0.), if now == to { "" } else { " (as far as it goes)" });
    w.lab_rows(Some(rows));
}
