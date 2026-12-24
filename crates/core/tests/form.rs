//! Walls that are not straight: within their bounds, for a reason, and of no concern to the rules.
use gem_core::form::{ASTRAY, BACK, CHEST, Cause, Form, LOW, OUT, OVER, ROOM, SAG, TOE, UNIT};
use gem_core::map::{Floor, holds_roof, is_hung};

fn floors(seeds: u32) -> impl Iterator<Item = Floor> { (1..=seeds).flat_map(|s| (1..=gem_core::tuning::FLOORS).map(move |d| Floor::generate(s, d, Default::default()))) }
fn open(f: &Floor, x: i32, y: i32) -> bool { x >= 0 && y >= 0 && x < f.w && y < f.h && f.tiles[(y * f.w + x) as usize].open() }
/// In 254ths of a tile: under a third of one.
const LIP_OUT: i8 = 76;
const ROUND: [(i32, i32); 4] = [(-1, -1), (0, -1), (-1, 0), (0, 0)];

/// How far a corner stands out over open ground at most, below heads and above them, and how far back.
fn wrong(f: &Floor, form: &Form) -> Option<String> {
    for y in 0..=f.h { for x in 0..=f.w {
        let c = form.corner(x, y);
        let shut = ROUND.map(|d| { let (a, b) = (x + d.0, y + d.1); !open(f, a, b) || { let i = (b * f.w + a) as usize; f.door_at[i] >= 0 && f.doors[f.door_at[i] as usize].kind == gem_core::map::DoorKind::Crack } });
        // No wall, but the lip where the ground of a cave breaks off: feet go by the tile, so it is never far from the grid.
        if c.why == Cause::Dug && !shut.contains(&true) {
            if c.foot.iter().any(|v| v.abs() > LIP_OUT) || c.belly != [0; 2] || c.head != [0; 2] { return Some(format!("the lip at {x},{y} is off: {c:?}")); }
            continue;
        }
        let [low, mid, high] = form.knots(x, y);
        // Out in a room it is only joints in the paving and beams overhead.
        if !shut.contains(&true) {
            if c.belly != c.foot || c.foot.iter().any(|v| v.unsigned_abs() as i32 > ASTRAY[0]) || c.head.iter().any(|v| v.unsigned_abs() as i32 > ASTRAY[1]) { return Some(format!("{x},{y} is too far astray: {c:?}")); }
        }
        for (axis, rock) in [(0, shut[0] as i32 + shut[2] as i32 - shut[1] as i32 - shut[3] as i32), (1, shut[0] as i32 + shut[1] as i32 - shut[2] as i32 - shut[3] as i32)] {
            for step in 0..=20 {
                let z = low + (high - low) * step as f32 / 20.;
                let v = form.offset(x, y, z)[axis] as i32;
                if v == 0 || !shut.contains(&true) { continue; }
                let into = -rock.signum() * v;
                let most = if shut.iter().filter(|s| **s).count() == 1 { (0, BACK[1]) } else { let (a, b, t) = if z < mid { (TOE, OUT, (z - low) / (mid - low)) } else { (OUT, OVER, (z - mid) / (high - mid)) }; (a + ((b - a) as f32 * t).ceil() as i32, BACK[0]) };
                let most = (most.0, if z < low + CHEST { most.1.min(LOW) } else { most.1 });
                if rock == 0 || into < -most.0 - 1 || into > most.1 { return Some(format!("{x},{y} at {z}: {v}, {:?}", c.why)); }
            }
        }
        if c.sag as i32 > SAG { return Some(format!("{x},{y} sags {}", c.sag)); }
        for d in ROUND { if c.sag > 0 && open(f, x + d.0, y + d.1) { let i = ((y + d.1) * f.w + x + d.0) as usize; if f.ceil[i] - c.sag as f32 / UNIT - f.ground[i] < ROOM - 0.001 { return Some(format!("no room for a head at {x},{y}")); } } }
        if c.why == Cause::True && (c.sag > 0 || !c.plumb() || c.foot != [0; 2]) { return Some(format!("{x},{y} is crooked for no reason")); }
    } }
    None
}

#[test]
fn no_face_comes_closer_than_it_may() {
    for f in floors(120) { assert_eq!(wrong(&f, &Form::of(&f)), None, "seed {} depth {}", f.seed, f.depth); }
    let f = Floor::generate(1, 2, Default::default());
    assert!(wrong(&f, &Form::of(&f).scaled(1.4)).is_some(), "too much of it would be seen");
}

#[test]
fn what_hangs_hangs_on_something_and_ways_through_are_straight() {
    for f in floors(60) {
        let form = Form::of(&f);
        let still = |x: i32, y: i32, what: String| for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let c = form.corner(x + a, y + b); assert!(c.plumb() && c.foot == [0; 2], "{what} at {x},{y}: {c:?}"); };
        for t in f.things.iter().filter(|t| is_hung(t.kind) || holds_roof(t.kind)) { still(t.x as i32, t.y as i32, format!("{:?}", t.kind)); }
        for d in f.doors.iter().filter(|d| d.kind != gem_core::map::DoorKind::Crack) { for (x, y) in d.tiles() { still(x, y, format!("{:?}", d.kind)); } }
    }
}

#[test]
fn true_rooms_are_true_and_there_are_few_of_them() {
    let mut count = std::collections::BTreeMap::new();
    let mut all = 0;
    for f in floors(60) {
        let form = Form::of(&f);
        for (r, why) in form.rooms.iter().enumerate() {
            *count.entry(format!("{why:?}")).or_insert(0) += 1;
            all += 1;
            if *why != Cause::True { continue; }
            let m = &f.rooms[r];
            for y in m.y + 1..m.y + m.h { for x in m.x + 1..m.x + m.w { if ROUND.iter().all(|d| open(&f, x + d.0, y + d.1) && f.room_at[((y + d.1) * f.w + x + d.0) as usize] == r as i16) { assert_eq!(form.corner(x, y).sag, 0); } } }
        }
    }
    println!("of {all} rooms: {count:?}");
    let good = count["True"] * 100 / all;
    assert!((1..=5).contains(&good), "{good} in a hundred are true");
}

#[test]
fn walls_stay_when_one_opens() {
    for seed in 1..20 {
        let mut f = Floor::generate(seed, 2, Default::default());
        let before = Form::of(&f);
        let i = (0..f.tiles.len()).filter(|&i| { let (x, y) = (i as i32 % f.w, i as i32 / f.w); !open(&f, x, y) && x > 1 && open(&f, x - 1, y) }).nth(seed as usize * 3).unwrap();
        (f.tiles[i], f.flags[i], f.ground[i], f.ceil[i]) = (gem_core::map::Tile::Floor, 0, 0., 2.6);
        f.opened.push(i);
        for t in &mut f.things { if holds_roof(t.kind) { t.gone = true; } }
        let after = Form::of(&f);
        for y in 0..=f.h { for x in 0..=f.w { assert_eq!((before.corner(x, y), before.knots(x, y)), (after.corner(x, y), after.knots(x, y))); } }
    }
}

#[test]
fn a_roof_sags_most_where_the_lens_for_loads_says_it_bears_most() {
    let mut rooms = 0;
    for seed in 1..40 {
        let w = gem_core::World::new(seed, Default::default());
        let (f, form) = (&w.floor, Form::of(&w.floor));
        for (r, why) in form.rooms.iter().enumerate() {
            if !matches!(why, Cause::Load | Cause::Thrust) || f.things.iter().any(|t| t.room == r && holds_roof(t.kind)) { continue; }
            let Some(i) = (0..f.tiles.len()).find(|&i| f.room_at[i] == r as i16 && f.tiles[i].open()) else { continue };
            let shares = w.roof_shares((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5);
            let sag = |i: usize| { let (x, y) = (i as i32 % f.w, i as i32 / f.w); [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|c| form.corner(x + c.0, y + c.1).sag as f32).sum::<f32>() / 4. };
            let most = shares.iter().map(|s| sag(s.0)).fold(0., f32::max);
            if most < 20. { continue; }
            let (worst, _) = shares.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            assert!(sag(worst) > most * 0.8, "seed {seed} room {r}: {} of {most} where it bears most", sag(worst));
            rooms += 1;
        }
    }
    println!("{rooms} roofs sag where they bear most");
    assert!(rooms > 20, "only {rooms} roofs sagged");
}

#[test]
fn earth_shows_in_the_tear_and_not_over_or_under_it() {
    let mut tears = 0;
    for f in floors(12) {
        let form = Form::of(&f);
        for y in 0..f.h { for x in 0..f.w { for k in 0..4 {
            let torn = form.bite(x, y, k).is_some_and(|b| b.torn);
            let ends = [[(0, 0), (0, 1)], [(0, 0), (1, 0)], [(1, 0), (1, 1)], [(0, 1), (1, 1)]][k];
            let low = ends.iter().map(|e| form.knots(x + e.0, y + e.1)[0]).fold(f32::MIN, f32::max);
            assert_eq!(form.earth(x, y, k, low + 1.7), torn, "{x},{y} side {k}");
            assert!(!form.earth(x, y, k, low + 1.) && !form.earth(x, y, k, low + 2.4));
            tears += torn as i32;
        } } }
    }
    assert!(tears > 5, "{tears} walls torn");
}

/// Worked out once on the way into a floor, so it may take a moment and no more.
#[test]
fn the_deepest_floor_is_soon_worked_out() {
    let all: Vec<Floor> = (1..=20).map(|s| Floor::generate(s, gem_core::tuning::FLOORS, Default::default())).collect();
    let from = std::time::Instant::now();
    let corners: usize = all.iter().map(|f| Form::of(f).rooms.len()).sum();
    let took = from.elapsed().as_secs_f32() * 1000. / all.len() as f32;
    println!("{took:.2} ms a floor, {corners} rooms");
    assert!(took < 50., "{took} ms");
}

#[test]
fn what_is_on_a_wall_goes_with_it() {
    let mut most = 0f32;
    for f in floors(6) {
        let form = Form::of(&f);
        for y in 1..f.h - 1 { for x in 1..f.w - 1 {
            // The face between a tile and the one west of it.
            if open(&f, x, y) == open(&f, x - 1, y) { continue; }
            let z = form.knots(x, y)[1];
            let (a, b) = (form.offset(x, y, z), form.offset(x, y + 1, z));
            let [px, py] = form.moved([x as f32 + 0.02, y as f32 + 0.5, z]);
            let half = |k: usize| (a[k] as f32 + b[k] as f32) / 2. / UNIT;
            assert!((px - x as f32 - 0.02 - half(0)).abs() < 1e-3 && (py - y as f32 - 0.5 - half(1)).abs() < 1e-3, "{x},{y}: {px},{py} for {a:?} and {b:?}");
            assert_eq!(form.moved([x as f32 + 0.5, y as f32 + 0.5, z]), [x as f32 + 0.5, y as f32 + 0.5], "nothing but what is on a wall moves");
            most = most.max(half(0).abs());
        } }
    }
    assert!(most > 0.1, "no wall had moved: {most}");
}

/// Whoever walks, sees or shoots does it on the grid. The day a rule asks how a wall leans, two pictures of one floor play differently.
#[test]
fn no_rule_asks_how_a_wall_leans() {
    fn look(dir: &std::path::Path, seen: &mut usize) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.file_stem().unwrap() == "form" { continue; }
            if p.is_dir() { look(&p, seen); continue; }
            // Where earth came through is no secret to them.
            let text = std::fs::read_to_string(&p).unwrap().replace("form::torn(", "");
            assert!(!text.contains("form::") && !text.contains("Form::of"), "{} reads the form of the walls", p.display());
            *seen += 1;
        }
    }
    let mut seen = 0;
    look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut seen);
    assert!(seen > 20, "only {seen} files were read");
}

/// `--nocapture` and `ROOMS=seed,depth ..`: where each room is most crooked, and from where one sees it, as words for the lab.
#[test]
fn which_rooms() {
    let Ok(v) = std::env::var("ROOMS") else { return };
    for part in v.split(' ') {
        let v: Vec<u32> = part.split(',').map(|n| n.parse().unwrap()).collect();
        let f = Floor::generate(v[0], v[1], Default::default());
        let form = Form::of(&f);
        for (r, why) in f.rooms.iter().zip(&form.rooms) {
            let mine = |x: i32, y: i32| open(&f, x, y) && f.room_at[(y * f.w + x) as usize] == r.id as i16;
            let free = |x: i32, y: i32| mine(x, y) && f.flags[(y * f.w + x) as usize] == 0;
            // How far from plumb, or from the line, a wall is along seven tiles; and one stands a tile and a half before it.
            let mut best = (0, String::new());
            for y in r.y..r.y + r.h { for x in r.x..r.x + r.w { for (along, wall) in [((1, 0), (0, -1)), ((1, 0), (0, 1)), ((-1, 0), (0, -1)), ((-1, 0), (0, 1)), ((0, 1), (-1, 0)), ((0, 1), (1, 0)), ((0, -1), (-1, 0)), ((0, -1), (1, 0))] {
                if !free(x - wall.0, y - wall.1) || !(0..8).all(|k| { let (a, b) = (x + along.0 * k, y + along.1 * k); mine(a, b) && !open(&f, a + wall.0, b + wall.1) }) || !(1..6).all(|k| free(x - wall.0 + along.0 * k, y - wall.1 + along.1 * k)) { continue; }
                let axis = (wall.1 != 0) as usize;
                let bend = |k: i32| { let c = form.corner(x + along.0 * k + (wall.0 == 1 || along.0 < 0) as i32, y + along.1 * k + (wall.1 == 1 || along.1 < 0) as i32); let (a, b, d) = (c.foot[axis] as i32, c.belly[axis] as i32, c.head[axis] as i32); (a - b).abs() + (b - d).abs() + a.abs() / 2 };
                let much: i32 = (2..8).map(bend).sum();
                if much > best.0 { best = (much, format!("at {} {}; to {} {}", x as f32 + 0.5 - wall.0 as f32, y as f32 + 0.5 - wall.1 as f32, x as f32 + 0.5 + along.0 as f32 * 7., y as f32 + 0.5 + along.1 as f32 * 7.)); }
            } } }
            println!("seed {} depth {} room {} {why:?} {:?} {:?} {}x{} | {} | {}", v[0], v[1], r.id, r.kind, r.biome, r.w, r.h, best.0, best.1);
        }
    }
}

#[test]
fn hardly_a_long_wall_is_straight() {
    let (mut top, mut eye) = (Vec::new(), Vec::new());
    for seed in 1..40 {
        let f = Floor::generate(seed, 2 + seed % 5, Default::default());
        let form = Form::of(&f);
        for (r, m) in f.rooms.iter().enumerate().filter(|(r, _)| !matches!(form.rooms[*r], Cause::True | Cause::Dug)) {
            for (down, line, side) in [(true, m.x, -1), (true, m.x + m.w, 0), (false, m.y, -1), (false, m.y + m.h, 0)] {
                let (from, long) = if down { (m.y, m.h) } else { (m.x, m.w) };
                if long < 8 { continue; }
                // Only a side that is wall from end to end.
                let whole = (from..from + long).all(|s| { let (a, b) = (line + side, line - 1 - side); let at = |l: i32| if down { (l, s) } else { (s, l) }; let (o, i) = (at(a), at(b)); !f.tiles[(o.1 * f.w + o.0) as usize].open() && f.room_at[(i.1 * f.w + i.0) as usize] == r as i16 });
                if !whole { continue; }
                let swing = |z: f32| { let v: Vec<i32> = (from + 1..from + long).map(|s| { let (x, y) = if down { (line, s) } else { (s, line) }; form.offset(x, y, form.knots(x, y)[0] + z)[!down as usize] as i32 }).collect(); (v.iter().max().unwrap() - v.iter().min().unwrap()) as f32 / UNIT };
                top.push(swing(2.4));
                eye.push(swing(1.35));
            }
        }
    }
    for v in [&mut top, &mut eye] { v.sort_by(|a, b| a.total_cmp(b)); }
    let at = |v: &[f32], k: usize| v[v.len() * k / 100];
    println!("{} long walls: out of line at the top {:.2} {:.2} {:.2}, at the eye {:.2} {:.2} {:.2} (tenth, half, nine tenths)", top.len(), at(&top, 10), at(&top, 50), at(&top, 90), at(&eye, 10), at(&eye, 50), at(&eye, 90));
    assert!(at(&top, 50) > 0.3 && at(&eye, 50) > 0.15);
}

#[test]
fn the_rules_are_told_where_earth_came_through() {
    let mut all = 0;
    for f in floors(20) {
        let form = Form::of(&f);
        let torn = gem_core::form::torn(&f);
        for t in &torn { assert!(open(&f, t.x, t.y) && form.bite(t.x, t.y, t.side).is_some_and(|b| b.torn), "{t:?}"); }
        all += torn.len();
    }
    assert!(all > 100, "{all}");
}
