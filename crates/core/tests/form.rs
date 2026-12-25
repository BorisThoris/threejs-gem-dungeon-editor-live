//! Walls stand straight and upright, but where earth has pushed one in or nobody built it; and that is of no concern to the rules.
use gem_core::form::{self, BACK, CHEST, Cause, Form, LOW, OUT, UNIT};
use gem_core::map::{Floor, holds_roof, is_hung};

fn floors(seeds: u32) -> impl Iterator<Item = Floor> { gem_asked::among(1..seeds + 1).flat_map(|s| (1..=gem_core::tuning::FLOORS).map(move |d| Floor::generate(s, d, Default::default()))) }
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
        let [low, _, high] = form.knots(x, y);
        // Out in a room everything lies as it was laid.
        if !shut.contains(&true) && c != Default::default() { return Some(format!("{x},{y} has gone astray: {c:?}")); }
        for (axis, rock) in [(0, shut[0] as i32 + shut[2] as i32 - shut[1] as i32 - shut[3] as i32), (1, shut[0] as i32 + shut[1] as i32 - shut[2] as i32 - shut[3] as i32)] {
            for step in 0..=20 {
                let z = low + (high - low) * step as f32 / 20.;
                let v = form.offset(x, y, z)[axis] as i32;
                if v == 0 || !shut.contains(&true) { continue; }
                let into = -rock.signum() * v;
                let most = if shut.iter().filter(|s| **s).count() == 1 { (0, BACK[1]) } else { (OUT, BACK[0]) };
                let most = (most.0, if z < low + CHEST { most.1.min(LOW) } else { most.1 });
                if rock == 0 || into < -most.0 - 1 || into > most.1 { return Some(format!("{x},{y} at {z}: {v}, {:?}", c.why)); }
            }
        }
        if c.why == Cause::True && (!c.plumb() || c.foot != [0; 2]) { return Some(format!("{x},{y} is crooked for no reason")); }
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

/// Whoever built a room had a line and a plumb bob. A wall is only bent where one sees why: earth has come through it there.
#[test]
fn what_people_built_is_straight() {
    let (mut built, mut bent, mut rooms, mut pushed) = (0, 0, 0, 0);
    for f in floors(60) {
        let form = Form::of(&f);
        rooms += form.rooms.len();
        let torn: Vec<(i32, i32)> = form::torn(&f).iter().map(|t| (t.x, t.y)).collect();
        pushed += form::torn(&f).iter().filter(|t| t.middle).count();
        for y in 0..=f.h { for x in 0..=f.w {
            let c = form.corner(x, y);
            if c.why == Cause::Dug || ROUND.iter().all(|d| !open(&f, x + d.0, y + d.1)) { continue; }
            built += 1;
            if c.plumb() && c.foot == [0; 2] { continue; }
            bent += 1;
            assert_eq!(c.why, Cause::Earth);
            assert!(torn.iter().any(|t| (t.0 - x).abs().max((t.1 - y).abs()) < 5), "seed {} depth {}: {x},{y} is bent, and nothing is to be seen that bent it", f.seed, f.depth);
        } }
    }
    println!("{bent} of {built} corners are bent, and {pushed} walls torn in {rooms} rooms");
    if gem_asked::all("how many there are of all the seeds") { assert!(bent > 0 && bent * 50 < built && pushed * 8 < rooms, "{bent} of {built}, {pushed} in {rooms}"); }
}

#[test]
fn walls_stay_when_one_opens() {
    for seed in gem_asked::among(1..20) {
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
    if gem_asked::all("how many there are of all the seeds") { assert!(tears > 5, "{tears} walls torn"); }
}

/// Worked out once on the way into a floor, so it may take a moment and no more.
#[test]
fn the_deepest_floor_is_soon_worked_out() {
    if !gem_asked::clock() { return; }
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
    assert!(most > 0.05, "no wall had moved: {most}");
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

#[test]
fn the_rules_are_told_where_earth_came_through() {
    let mut all = 0;
    for f in floors(20) {
        let form = Form::of(&f);
        let torn = gem_core::form::torn(&f);
        for t in &torn { assert!(open(&f, t.x, t.y) && form.bite(t.x, t.y, t.side).is_some_and(|b| b.torn), "{t:?}"); }
        all += torn.len();
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(all > 100, "{all}"); }
}
