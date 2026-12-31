//! What lies about loose has weight: it falls, rolls, is kicked and thrown, and is there to be taken wherever it ends.

use gem_core::map::*;
use gem_core::*;
use gem_matter::{GRAIN, V, plan};

const KINDS: [(ThingKind, i32); 6] = [(ThingKind::Gem, 0), (ThingKind::Key, 0), (ThingKind::Drop, 0), (ThingKind::Drop, 4), (ThingKind::Drop, 12), (ThingKind::Charges, 2)];
fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.player.charges = 24; w.step(&Input::default()); w.events.clear(); w }
fn run(w: &mut World, s: f32) { for _ in 0..(s * 60.) as usize { w.player.lives = 9; w.step(&Input::default()); } }
fn at(w: &World, i: usize) -> (f32, f32) { (w.floor.things[i].x, w.floor.things[i].y) }
/// Lowest grain of one that lies still, over the ground.
fn low(w: &World, i: usize) -> f32 {
    let (f, at, turn) = w.goods_lie(i).expect("it lies");
    let mut parts = vec![];
    lying::posed(f, at, turn, &mut parts);
    plan(f).slots.iter().map(|s| parts[s.part as usize].put(s.at).2).fold(f32::MAX, f32::min)
}
/// Feet can stand where it is.
fn got_at(w: &World, i: usize) -> bool { let (x, y) = at(w, i); let k = w.floor.idx(x, y); w.floor.tiles[k].open() && w.floor.flags[k] & (SOLID | OPAQUE) == 0 }

#[test]
fn what_is_let_go_falls_and_lies_and_does_not_move_again() {
    for (kind, n) in KINDS {
        let mut w = lab();
        let i = w.lab_goods(kind, 9.5, 5.5, 0., V(0., 0., 0.));
        w.floor.things[i].n = n;
        assert!(low(&w, i).abs() < GRAIN, "{kind:?} {n} lies {} over the floor untouched", low(&w, i));
        let i = w.lab_goods(kind, 9.5, 5.5, 1.2, V(0.5, 0., 0.));
        assert!(w.goes(i), "{kind:?} is let go");
        run(&mut w, 9.);
        assert!(!w.goes(i) && w.lost.is_empty(), "{kind:?} {n} has come to rest");
        assert!(low(&w, i).abs() < GRAIN * 2., "{kind:?} {n} lies {} over the floor", low(&w, i));
        let was = at(&w, i);
        run(&mut w, 3.);
        assert_eq!(was, at(&w, i), "{kind:?} {n}");
    }
}

#[test]
fn a_gem_is_kicked_by_the_feet_that_run_into_it_and_can_be_taken_after() {
    let mut w = lab();
    let i = w.lab_goods(ThingKind::Gem, 9.5, 7., 0., V(0., 0., 0.));
    (w.player.x, w.player.y) = (9.5, 9.);
    let up = -std::f32::consts::FRAC_PI_2;
    for _ in 0..60 { w.step(&Input { aim: Some(up), my: -1., ..Default::default() }); if at(&w, i).1 < 6.9 { break; } }
    let far = 7. - at(&w, i).1;
    assert!(far > 0.05, "it was run into and moved {far}");
    run(&mut w, 8.);
    let (x, y) = at(&w, i);
    (w.player.x, w.player.y) = (x, y + 0.8);
    let had = w.player.gems;
    w.step(&Input { aim: Some(up), ..Default::default() });
    w.step(&Input { aim: Some(up), use_: true, ..Default::default() });
    assert_eq!(w.player.gems, had + 1);
    run(&mut w, 0.2);
    assert!(w.lost.is_empty() && w.lying.iter().all(|l| l.thing != i), "nothing of it is left behind");
}

#[test]
fn a_blade_brought_down_on_one_knocks_it_away_and_one_swung_over_it_does_not() {
    for (pitch, goes) in [(-0.7, true), (-0.9, true), (0., false)] {
        let mut w = lab();
        let i = w.lab_goods(ThingKind::Gem, 9.5, 6., 0., V(0., 0., 0.));
        (w.player.x, w.player.y) = (9.5, 6.9);
        let up = -std::f32::consts::FRAC_PI_2;
        w.step(&Input { aim: Some(up), pitch, ..Default::default() });
        w.step(&Input { aim: Some(up), pitch, attack: true, ..Default::default() });
        for _ in 0..300 { w.step(&Input { aim: Some(up), pitch, ..Default::default() }); }
        assert_eq!(6. - at(&w, i).1 > 0.2, goes, "looked down {pitch} it went {}", 6. - at(&w, i).1);
    }
}

#[test]
fn a_ball_that_hits_one_sends_it_off_and_one_shot_over_it_does_not() {
    for (pitch, goes) in [(-0.38, true), (0., false)] {
        let mut w = lab();
        w.equip(gem_core::data::Weapon::Pistol);
        (w.player.x, w.player.y, w.player.charges) = (9.5, 9., 3);
        let up = -std::f32::consts::FRAC_PI_2;
        let look = Input { aim: Some(up), pitch, ..Default::default() };
        for _ in 0..60 { w.step(&look); }
        // Where the line from the eye meets the floor.
        let i = w.lab_goods(ThingKind::Gem, 9.5, 9. - (gem_core::tuning::EYE_H - 0.1) / 0.38f32.tan(), 0., V(0., 0., 0.));
        let from = at(&w, i);
        w.step(&Input { attack: true, ..look });
        for _ in 0..300 { w.step(&look); }
        assert_eq!(w.player.charges, 2, "it was fired");
        assert_eq!(from.1 - at(&w, i).1 > 0.3, goes, "aimed {pitch} it went {}", from.1 - at(&w, i).1);
    }
}

#[test]
fn whoever_runs_over_what_lies_about_kicks_it_away_and_is_not_hurt_by_it() {
    let (mut kicked, mut hurt) = (0, vec![]);
    for who in [MobKind::Rat, MobKind::Stoat, MobKind::Cutpurse, MobKind::Harrier] { for (kind, n) in KINDS {
        let mut w = lab();
        let id = w.lab_beast(who, 9.5, 3.5);
        let all: Vec<usize> = (0..24).map(|k| { let i = w.lab_goods(kind, 9.2 + (k % 3) as f32 * 0.3, 4.4 + (k / 3) as f32 * 0.5, 0., V(0., 0., 0.)); w.floor.things[i].n = n; i }).collect();
        // It comes for whoever is at the other end.
        (w.player.x, w.player.y) = (9.5, 10.);
        let hp = w.mobs[0].hp;
        let mut any = false;
        for _ in 0..480 {
            w.player.lives = 9;
            w.step(&Input::default());
            any |= all.iter().any(|i| w.goes(*i));
        }
        kicked += any as usize;
        let now = w.mobs.iter().find(|m| m.id == id).map_or(0, |m| m.hp);
        if now != hp { hurt.push((who, kind, n, hp - now)); }
    } }
    assert!(kicked > 8, "{kicked} of 24 ran into some");
    assert!(hurt.is_empty(), "{hurt:?}");
}

#[test]
fn what_is_drawn_comes_through_the_air_and_lies_at_the_feet() {
    let mut w = lab();
    let i = w.lab_goods(ThingKind::Gem, 9.5, 4.5, 0., V(0., 0., 0.));
    (w.player.x, w.player.y, w.player.ether) = (9.5, 9., 90.);
    let up = -std::f32::consts::FRAC_PI_2;
    let look = Input { aim: Some(up), pitch: -0.27, ..Default::default() };
    w.player.craft.power = gem_core::powers::Power::Draw;
    w.step(&look);
    for _ in 0..3 { w.step(&Input { power: true, ..look }); }
    let mut high = 0f32;
    for _ in 0..360 { w.step(&look); high = w.lost.iter().filter(|l| l.goods() == Some(i)).map(|l| l.at.2).fold(high, f32::max); }
    let (x, y) = at(&w, i);
    assert!(high > 0.5 && !w.goes(i) && (x - 9.5).hypot(y - 9.) < 1.6, "it came {high} high and lies at {x} {y}");
}

#[test]
fn taking_one_that_is_still_rolling_takes_all_of_it() {
    let mut w = lab();
    (w.player.x, w.player.y) = (9.5, 7.);
    let i = w.lab_goods(ThingKind::Gem, 9.5, 6.2, 1., V(0., 0., 0.));
    for _ in 0..90 { w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), use_: true, ..Default::default() }); if w.floor.things[i].gone { break; } }
    assert_eq!(w.player.gems, 1);
    run(&mut w, 0.1);
    assert!(w.lost.is_empty());
}

/// Of what is not glass, that is: flasks break near a blast, and `bags` asks for that.
#[test]
fn a_blast_throws_them_and_none_is_lost() {
    let mut w = lab();
    let all: Vec<(usize, (f32, f32))> = (0..12).map(|k| { let p = (7.5 + (k % 4) as f32, 4.5 + (k / 4) as f32); let i = w.lab_goods(KINDS[k % 6].0, p.0, p.1, 0., V(0., 0., 0.)); if KINDS[k % 6].0 == ThingKind::Drop { w.floor.things[i].n = Item::Rattle as i32; } (i, p) }).collect();
    (w.player.x, w.player.y) = (14.5, 10.5);
    w.lab_bomb(9.2, 5.6);
    run(&mut w, 12.);
    let moved = all.iter().filter(|(i, p)| (at(&w, *i).0 - p.0).hypot(at(&w, *i).1 - p.1) > 0.3).count();
    assert!(moved > 7, "{moved} of 12 moved");
    for (i, _) in &all { assert!(!w.floor.things[*i].gone && got_at(&w, *i) && !w.goes(*i), "{:?} at {:?}", w.floor.things[*i].kind, at(&w, *i)); }
}

/// Steps into a hole and is on the floor below.
fn falls(mut w: World) -> World {
    let depth = w.depth;
    let (x, y) = w.ways_down().next().expect("a hole");
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.);
    for _ in 0..1200 { if w.depth > depth { break; } w.player.lives = 9; w.step(&Input::default()); }
    assert_eq!(w.depth, depth + 1, "seed {}: it goes down", w.seed);
    w
}
/// On real floors, with every gem and key of them blown about and what stands there broken over them. A blast digs through the floor as
/// well: what lay there goes down the hole, one can go after it, and all of it lies below where it can be walked to.
#[test]
fn whatever_is_done_to_a_floor_every_gem_and_key_can_still_be_walked_to() {
    let mut n = 0;
    for seed in gem_asked::among(1..13) {
        let mut w = World::new(seed, data::Delver::ALL[0]);
        w.mobs.clear();
        let want: Vec<usize> = w.floor.things.iter().filter(|t| matches!(t.kind, ThingKind::Gem | ThingKind::Key) && !t.gone).map(|t| t.id).collect();
        let before = w.floor.reachable(true);
        let could: Vec<bool> = want.iter().map(|i| before[w.floor.idx(at(&w, *i).0, at(&w, *i).1)]).collect();
        for i in &want { let (x, y) = at(&w, *i); w.lab_bomb(x + 0.4, y + 0.3); w.lab_bomb(x - 0.8, y + 0.5); }
        run(&mut w, 14.);
        let after = w.floor.reachable(true);
        let mut down = vec![];
        for (i, could) in want.iter().zip(could) {
            let (p, kind) = (at(&w, *i), w.floor.things[*i].kind);
            n += 1;
            if w.floor.things[*i].gone {
                assert!(w.ways_down().any(|(x, y)| w.floor.idx(x, y) == w.floor.idx(p.0, p.1)), "seed {seed}: {kind:?} at {p:?} is gone, and there is no hole");
                down.push(kind);
                continue;
            }
            assert!(!could || got_at(&w, *i) && after[w.floor.idx(p.0, p.1)], "seed {seed}: {kind:?} at {p:?}");
        }
        if down.is_empty() { continue; }
        let fell = |k: ThingKind| w.fallen.iter().filter(|f| f.depth == w.depth + 1 && matches!(f.what, ground::What::Thing(kind, _) if kind == k)).count();
        for k in [ThingKind::Gem, ThingKind::Key] { assert!(fell(k) >= down.iter().filter(|d| **d == k).count(), "seed {seed}: {k:?} went down and is not on its way"); }
        w.way_on().unwrap();
        // Against the same fall with nothing gone before.
        let all = fell(ThingKind::Gem) + fell(ThingKind::Key);
        let mut bare = w.clone();
        bare.fallen.clear();
        let (below, bare) = (falls(w), falls(bare));
        let lie = |w: &World| w.floor.things.iter().filter(|t| matches!(t.kind, ThingKind::Gem | ThingKind::Key) && !t.gone).map(|t| (t.id, t.kind, t.x, t.y)).collect::<Vec<_>>();
        let had = lie(&bare);
        let came: Vec<_> = lie(&below).into_iter().filter(|a| !had.iter().any(|b| (a.1, a.2, a.3) == (b.1, b.2, b.3))).collect();
        assert_eq!(came.len(), all, "seed {seed}: {came:?} of {down:?}");
        let reach = below.floor.reachable(false);
        for (i, kind, x, y) in came { assert!(got_at(&below, i) && reach[below.floor.idx(x, y)], "seed {seed}: {kind:?} at {x}, {y} on the floor below"); }
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 60, "{n}"); }
}

#[test]
fn what_is_shut_over_lies_beside_it() {
    let mut w = lab();
    let i = w.lab_goods(ThingKind::Gem, 9.5, 5.5, 0., V(0., 0., 0.));
    w.lab_rest(ThingKind::Statue, 9.5, 5.5);
    run(&mut w, 2.);
    assert!(got_at(&w, i), "{:?}", at(&w, i));
}

#[test]
fn one_under_a_fallen_piece_is_still_taken() {
    let mut w = lab();
    let p = w.lab_pillar(9.5, 4.5);
    let i = w.lab_goods(ThingKind::Gem, 9.5, 5.8, 0., V(0., 0., 0.));
    (w.player.x, w.player.y) = (9.5, 2.6);
    w.step(&Input::default());
    w.lab_give(p);
    run(&mut w, 12.);
    let (x, y) = at(&w, i);
    // From some side of it.
    let took = (0..8).any(|k| {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        (w.player.x, w.player.y) = (x - a.cos() * 0.9, y - a.sin() * 0.9);
        w.step(&Input { aim: Some(a), ..Default::default() });
        w.step(&Input { aim: Some(a), use_: true, ..Default::default() });
        w.floor.things[i].gone
    });
    assert!(took, "at {x} {y}");
}

#[test]
fn what_falls_into_a_hole_is_found_once_on_the_floor_below() {
    use gem_core::ground::{GOING, What};
    let mut w = World::lab_ground(1);
    let (i, x, y) = w.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| (t.id, t.x, t.y)).unwrap();
    // One lies there, and one is still coming down when the ground goes from under it.
    let (gem, key) = (w.lab_goods(ThingKind::Gem, x, y, 0., V(0., 0., 0.)), w.lab_goods(ThingKind::Key, x, y, 1.4, V(0., 0., 0.)));
    let slip = w.lab_goods(ThingKind::Slip, x + 0.2, y, 0., V(0., 0., 0.));
    (w.floor.things[i].state, w.floor.things[i].t) = (GOING, 5.);
    run(&mut w, 4.);
    assert!(w.floor.things[gem].gone && w.floor.things[key].gone && w.floor.things[slip].gone && !w.goes(gem) && !w.goes(key));
    let down = |k: ThingKind| w.fallen.iter().filter(|f| matches!(f.what, What::Thing(o, _) if o == k)).count();
    assert_eq!((down(ThingKind::Gem), down(ThingKind::Key), down(ThingKind::Slip)), (1, 1, 1));
    assert!(!w.fallen.iter().any(|f| matches!(&f.what, What::Piece(l) if l.goods().is_some())), "and neither is a splinter as well");
    let count = |w: &World, k: ThingKind| w.floor.things.iter().filter(|t| !t.gone && t.kind == k).count();
    let depth = w.depth;
    // The same floor with nothing sent down to it, to count by.
    let mut bare = w.clone();
    bare.fallen.clear();
    for w in [&mut w, &mut bare] { (w.player.x, w.player.y, w.player.px, w.player.py) = (x, y, x, y); }
    for w in [&mut w, &mut bare] { for _ in 0..600 { w.player.lives = 9; w.step(&Input::default()); if w.depth > depth { break; } } assert_eq!(w.depth, depth + 1); }
    for k in [ThingKind::Gem, ThingKind::Key, ThingKind::Slip] { assert_eq!(count(&w, k), count(&bare, k) + 1, "{k:?}"); }
    let reach = w.floor.reachable(false);
    assert!(w.floor.things.iter().filter(|t| !t.gone && matches!(t.kind, ThingKind::Gem | ThingKind::Key)).any(|t| reach[w.floor.idx(t.x, t.y)]));
}

/// Stands so far south of it and looks at it, or that much past it.
fn looks(w: &mut World, i: usize, far: f32, past: f32) -> Option<String> {
    let (x, y) = at(w, i);
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y + far, x, y + far, 0., 0.);
    for _ in 0..2 { w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: past - ((tuning::EYE_H - 0.1) / far).atan(), ..Default::default() }); }
    w.prompt.as_ref().filter(|p| p.ok).map(|p| p.text.clone())
}

#[test]
fn what_lies_under_the_sight_is_what_use_takes() {
    let mut w = lab();
    for t in &mut w.floor.things { t.gone = true; }
    let i = w.lab_goods(ThingKind::Gem, 9.5, 5.5, 0., V(0., 0., 0.));
    for far in [0.6, 0.9, 1.2, 1.5, 1.8, 2.] { assert_eq!(looks(&mut w, i, far, 0.).as_deref(), Some("Take the gem"), "{far} tiles off, with the sight on it"); }
    assert_eq!(looks(&mut w, i, 1.8, 0.6), None, "it is out of the sight");
    assert_eq!(looks(&mut w, i, 2.8, 0.), None, "no arm is that long");
    // What stands nearer and is not looked at does not come first.
    w.lab_goods(ThingKind::Key, 9.9, 6.4, 0., V(0., 0., 0.));
    assert_eq!(looks(&mut w, i, 1.7, 0.).as_deref(), Some("Take the gem"));
    let had = w.player.gems;
    let aim = Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -((tuning::EYE_H - 0.1) / 1.7f32).atan(), use_: true, ..Default::default() };
    w.step(&aim);
    assert_eq!(w.player.gems, had + 1);
}

#[test]
fn a_longer_arm_does_not_go_through_what_is_shut() {
    let mut w = lab();
    for t in &mut w.floor.things { t.gone = true; }
    let i = w.lab_goods(ThingKind::Gem, 9.5, 5.4, 0., V(0., 0., 0.));
    assert!(looks(&mut w, i, 1.9, 0.).is_some());
    let k = w.floor.idx(9.5, 6.5);
    w.lab_rest(ThingKind::Crate, 9.5, 6.5);
    assert!(w.floor.flags[k] & SOLID != 0);
    assert_eq!(looks(&mut w, i, 1.9, 0.), None, "a crate stands between");
}
