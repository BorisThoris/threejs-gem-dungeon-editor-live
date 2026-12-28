//! Where one kind of place turns into the next: that no floor is one thing, that nothing changes from one step to the next, and
//! that a stair is like both of its ends.
use gem_core::delve::{beyond, palette};
use gem_core::map::*;
use gem_core::place::ragged;
use gem_core::tuning::FLOORS;

const N: u32 = 200;
fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
/// The same for each of so many floors, on every depth.
fn each<T: Send>(of: impl Fn(&Floor) -> T + Sync) -> Vec<Vec<T>> {
    (1..=FLOORS).map(|d| gem_asked::map(gem_asked::seeds(N), |k| of(&Floor::generate(seed(k), d, Options::default())))).collect()
}
fn open(f: &Floor) -> impl Iterator<Item = usize> + '_ { (0..f.tiles.len()).filter(|i| f.tiles[*i].open()) }

#[test]
fn no_floor_is_one_thing() {
    // Of all of them nine in ten; of a few, one may have two.
    let share = if gem_asked::all("a share of 200 floors") { 0.9 } else { 0. };
    for (d, all) in each(|f| {
        let mut n = [0f32; 6];
        for i in open(f) { n[f.built_at(i) as usize] += 1.; }
        let sum: f32 = n.iter().sum();
        let mixed = open(f).filter(|i| { let b = f.mix_at(*i); b.share(b.main()) < 0.75 }).count() as f32 / sum;
        (n.map(|v| v / sum), mixed)
    }).into_iter().enumerate() {
        let most: Vec<f32> = all.iter().map(|a| a.0.iter().copied().fold(0., f32::max)).collect();
        let kinds: Vec<usize> = all.iter().map(|a| a.0.iter().filter(|s| **s > 0.05).count()).collect();
        println!("depth {}: the most of one thing {:.2} on average and {:.2} at worst; {:.2} kinds, {} at least; {:.2} of it is between two", d + 1, most.iter().sum::<f32>() / all.len() as f32, most.iter().copied().fold(0., f32::max),
            kinds.iter().sum::<usize>() as f32 / all.len() as f32, kinds.iter().min().unwrap(), all.iter().map(|a| a.1).sum::<f32>() / all.len() as f32);
        assert!(most.iter().all(|m| *m < 0.7), "depth {}: nearly all one thing", d + 1);
        assert!(kinds.iter().all(|k| *k >= 2) && kinds.iter().filter(|k| **k >= 3).count() as f32 > kinds.len() as f32 * share, "depth {}: {kinds:?}", d + 1);
    }
}

#[test]
fn a_border_is_crossed_and_not_stepped_over() {
    let all = each(|f| {
        let (mut worst, mut hard) = (0f32, 0);
        for i in open(f) { for j in [i + 1, i + f.w as usize] {
            if !f.tiles[j].open() { continue; }
            let shut = |i: usize| usize::try_from(f.door_at[i]).is_ok_and(|d| matches!(f.doors[d].kind, DoorKind::Vault | DoorKind::Crack));
            let by = Biome::ALL.iter().map(|b| (f.mix_at(i).share(*b) - f.mix_at(j).share(*b)).abs()).fold(0., f32::max);
            if shut(i) != shut(j) { hard += (by > 0.4) as usize; } else { worst = worst.max(by); }
        } }
        (worst, hard)
    });
    for (d, all) in all.iter().enumerate() {
        println!("depth {}: at most {:.2} in one step; {} hard borders, at a vault's door or behind a cracked wall", d + 1, all.iter().map(|a| a.0).fold(0., f32::max), all.iter().map(|a| a.1).sum::<usize>());
        assert!(all.iter().all(|a| a.0 < 0.45), "depth {}", d + 1);
    }
    if gem_asked::all("one in 200 floors") { assert!(all.iter().flatten().any(|a| a.1 > 0), "what is shut in stays what it is"); }
}

#[test]
fn a_stair_is_like_both_its_ends() {
    for k in gem_asked::seeds(N) { for d in 1..FLOORS {
        let b = beyond(seed(k), d, d + 1).expect("there is something new on every floor");
        assert!(palette(seed(k), d + 1).contains(&b) && !palette(seed(k), d).contains(&b));
        let (up, down) = (Floor::generate(seed(k), d, Options::default()), Floor::generate(seed(k), d + 1, Options::default()));
        let foot = |f: &Floor, at: (f32, f32)| f.mix_at(f.idx(at.0, at.1));
        assert!(foot(&up, up.exit).share(b) > 0.3, "{k}: {b:?} does not show at the stair down from {d}: {:?}", foot(&up, up.exit));
        assert!(foot(&down, down.start).share(b) > 0.3, "{k}: {b:?} was seen from above and is not there: {:?}", foot(&down, down.start));
        let was = beyond(seed(k), d + 1, d).unwrap();
        assert!(up.rooms.iter().any(|r| r.biome == was), "{k}: left behind on {}, and never was on {d}", d + 1);
        assert!(foot(&down, down.start).share(was) > 0.3, "{k}: nothing of {was:?} came down");
        // It does not go on: the floor is still its own.
        let much = open(&up).map(|i| up.mix_at(i).share(b)).sum::<f32>() / open(&up).count() as f32;
        assert!(much < 0.12, "{k}: {much:.2} of floor {d} is {b:?} already");
    } }
}

#[test]
fn what_is_drawn_is_what_a_foot_comes_down_on() {
    let f = Floor::generate(7, 2, Options::default());
    let mut n = [0; 2];
    for i in open(&f) {
        let ((a, b), ends) = f.border(i);
        let (x, y) = ((i as i32 % f.w) as f32, (i as i32 / f.w) as f32);
        for k in 0..64 {
            let at = f.laid_at(x + (k % 8) as f32 / 8. + 0.03, y + (k / 8) as f32 / 8. + 0.03);
            assert!(at == a || at == b);
            if ends.iter().all(|e| *e < 20) { assert_eq!(at, a); }
            if ends.iter().all(|e| *e > 235) { assert_eq!(at, b); }
            if ends.iter().all(|e| (90..165).contains(e)) { n[(at == b) as usize] += 1; }
        }
    }
    println!("half way: {n:?}");
    assert!(n[0] > 50 && n[1] > 50 && n[0] < n[1] * 3 && n[1] < n[0] * 3, "both of them lie half way: {n:?}");
    assert!((0..4000).all(|k| (0.0..1.0).contains(&ragged(k as f32 * 7., k as f32 * 3.))));
}

/// A wall is what the ground at its foot is, as far as one of them goes, and both where they run into one another.
#[test]
fn a_wall_is_faced_with_what_lies_before_it() {
    let f = Floor::generate(7, 2, Options::default());
    let (mut both, mut walls) = (0, 0);
    for i in open(&f) { for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
        let (x, y) = (i as i32 % f.w, i as i32 / f.w);
        if f.tiles[((y - dy) * f.w + x - dx) as usize].open() { continue; }
        let ((a, b), c) = f.border(i);
        let foot = match (dx, dy) { (1, _) => [c[0], c[2]], (_, 1) => [c[0], c[1]], (-1, _) => [c[1], c[3]], _ => [c[2], c[3]] };
        let at: Vec<Biome> = (0..64).map(|k| {
            let u = (k % 8) as f32 / 8. + 0.03;
            let (px, py) = match (dx, dy) { (1, _) => (x as f32, y as f32 + u), (_, 1) => (x as f32 + u, y as f32), (-1, _) => (x as f32 + 1., y as f32 + u), _ => (x as f32 + u, y as f32 + 1.) };
            f.faced_at(px, py, f.ground[i] + (k / 8) as f32 / 3., (dx, dy))
        }).collect();
        walls += 1;
        assert!(at.iter().all(|w| *w == a || *w == b));
        if foot.iter().all(|e| *e < 20) { assert!(at.iter().all(|w| *w == a)); }
        if foot.iter().all(|e| *e > 235) { assert!(at.iter().all(|w| *w == b)); }
        both += (at.contains(&a) && at.contains(&b)) as i32;
    } }
    println!("{both} of {walls} faces are of two kinds");
    assert!(both > 20);
}

/// The picture draws a border by the same sums as a foot and a pick go by.
#[test]
fn the_shader_has_the_same_ragged_line() {
    let (ours, theirs) = (include_str!("../src/place.rs"), include_str!("../../render/src/shaders/level.wgsl"));
    let told = |s: &str| { let l = s.lines().find(|l| l.contains("fn ragged")).unwrap(); let l = &l[l.find('{').unwrap()..]; l.replace("x * ", "p * ").replace(", y * 0.06", "").replace(", y * 0.227", "").replace("(x, y)", "(p)").replace("return ", "").replace(';', "") };
    assert_eq!(told(ours), told(theirs));
    assert!(theirs.contains("const GRAINS: f32 = 24.0;"));
    assert_eq!(gem_core::place::FINE.round(), 24.);
}

/// What there is loose at the borders of a floor nobody has set foot on, and how much of it.
#[test]
fn borders_have_a_life_of_their_own_and_keep_it_to_themselves() {
    use gem_core::{World, data::Delver, hems::{comes_of, sheds}};
    use gem_matter::{Meet, Stuff};
    assert_eq!(comes_of(Biome::Moss, Biome::Bone), Some((Meet::Feed, Stuff::Fungus, Stuff::Bone)));
    assert_eq!(comes_of(Biome::Cistern, Biome::Moss), comes_of(Biome::Moss, Biome::Cistern));
    assert!(matches!(comes_of(Biome::Cistern, Biome::Ember), Some((Meet::Set(_), Stuff::Slag, Stuff::Water))));
    assert!(Biome::ALL.iter().all(|b| !sheds(*b).is_empty() && comes_of(*b, *b).is_none_or(|m| m.0 != Meet::Light)));
    let (mut with, mut floors, mut most) = (0, 0, 0);
    // The second floor of the sixth seed once fed a whole room from a single border.
    for k in std::iter::once(6).chain(gem_asked::seeds(20).filter(|k| *k != 6)) { for d in 1..=FLOORS {
        let new = || { let w = World::new(seed(k), Delver::ALL[0]); if d == 1 { w } else { World::resume(&w.checkpoint().replace(" depth=1 ", &format!(" depth={d} "))).unwrap() } };
        let mut w = new();
        floors += 1;
        with += (!w.hems.seeps.is_empty() || !w.hems.steams.is_empty()) as u32;
        let f = &w.floor;
        for (i, ..) in &w.hems.seeps {
            let b = f.mix_at(*i as usize);
            let (p, q) = b.pair();
            assert!(comes_of(p, q).is_some() && b.share(p).min(b.share(q)) > 0.25);
        }
        let water = |w: &World| w.hems.seeps.iter().filter(|s| s.1 == Stuff::Water).map(|s| w.hems_on(s.0, s.1)).sum::<f32>();
        let had = water(&w);
        // The same floor, where what dries stays dry: things grow by standing water there too.
        let mut dry = w.clone();
        dry.hems.seeps.clear();
        // Two minutes on, with nobody about but who lives there.
        w.player.lives = 99;
        for _ in 0..7200 { for w in [&mut w, &mut dry] { w.step(&Default::default()); w.player.lives = 99; } }
        let (grown, without) = (w.growth.cells.len(), dry.growth.cells.len());
        most = most.max(grown as i32 - without as i32);
        println!("seed {k} depth {d}: grown to {grown}, and to {without} without what comes up");
        if had > 3. { assert!(water(&w) > had * 0.3, "seed {k} depth {d}: {had} dried to {}", water(&w)); }
        assert!(grown <= without + 250 && water(&w) <= had * 2. + 6., "seed {k} depth {d}: it spreads: {grown} and {without}, {had} to {}", water(&w));
    } }
    println!("{with} of {floors} floors have a border that seeps; at most {most} cells more grow for it");
}

/// Only what comes up there comes up again: blood that was spilt on a seep dries as it does anywhere.
#[test]
fn a_seep_makes_up_for_nothing_but_its_own() {
    use gem_core::World;
    use gem_matter::Stuff;
    // Something comes up at one border in a few.
    let mut w = (1..40).map(|k| World::lab_hem(k, 2, Biome::Moss, Biome::Cistern)).find(|w| !w.hems.seeps.is_empty()).expect("some of them seep");
    // Nothing dries in a room that nobody has seen yet.
    for r in &mut w.floor.rooms { r.visited = true; }
    let (i, s, _) = w.hems.seeps[0];
    assert_eq!(s, Stuff::Water);
    let (tx, ty) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
    let on = |w: &World, s: Stuff| w.hems_on(i, s);
    let all = |w: &World| w.pools.cells.iter().map(|c| c.deep * (c.stuff == Stuff::Water) as u8 as f32 + c.under.map_or(0., |u| u.1 * (u.0 == Stuff::Water) as u8 as f32)).sum::<f32>();
    let water = all(&w);
    w.lab_pour(Stuff::Oil, tx as f32 + 0.5, ty as f32 + 0.5);
    assert!(on(&w, Stuff::Oil) > 0.);
    let had = on(&w, Stuff::Oil);
    for _ in 0..60 * 60 * 8 { w.step(&Default::default()); w.player.lives = 99; }
    assert!(on(&w, Stuff::Oil) < had * 0.25, "{had} to {}", on(&w, Stuff::Oil));
    assert!(on(&w, Stuff::Water) > 0.1, "and the water is still there");
    assert!(all(&w) < water * 1.5 + 2., "and no more of it than there was, whatever lay on it: {water} and {}", all(&w));
}

/// Cloth keeps on a wall by what lies about there, and a new way for two stuffs to meet does not move it: the dice of a floor hang on it.
#[test]
fn cloth_hangs_where_it_always_hung() {
    use gem_core::hems::hangs;
    assert_eq!([Biome::Timber, Biome::Stone, Biome::Moss, Biome::Cistern, Biome::Ember, Biome::Bone].map(hangs), [1., 1., 0.4, 0.4, 0., 1.]);
}
