//! The lights in the walls that never burn out: every floor has them where they are needed, never two in view at once, and breaking one is for good.

use gem_core::map::ThingKind;
use gem_core::secrets::way_down;
use gem_core::tuning::{FLOORS, secrets as t};
use gem_core::{Delver, Input, LightKind, World};

fn glims(w: &World) -> Vec<usize> { w.floor.things.iter().filter(|t| !t.gone && t.kind == ThingKind::Glim).map(|t| t.id).collect() }

/// Where one comes in or in the next room (where a run begins, by the third), where one goes down or in the room before, and never three dark rooms in a row between.
#[test]
fn no_floor_is_without_them() {
    let (mut floors, mut lit, mut rooms, mut near, mut ends) = (0, 0, 0, 0, 0);
    for seed in gem_asked::among(1..61) { for depth in 1..=FLOORS {
        let w = World::lab_on(gem_core::map::Floor::generate(seed * 0x9e37, depth, Default::default()));
        let all = glims(&w);
        assert!(!all.is_empty(), "seed {seed} floor {depth} has none");
        let way = way_down(&w.floor);
        let has: Vec<bool> = way.iter().map(|r| all.iter().any(|&i| w.floor.things[i].room == *r)).collect();
        floors += 1; lit += all.len(); rooms += way.len();
        // Where a run begins none may be in view, so there it is one room later.
        near += has.iter().take(if depth == 1 { 3 } else { 2 }).any(|h| *h) as u32;
        ends += has.iter().rev().take(2).any(|h| *h) as u32;
        // Never two in view at once, wherever one stands, and none from where a run begins.
        let f = &w.floor;
        let shows = |i: usize, x: f32, y: f32| { let q = &f.things[i]; let o = q.out(); let (a, b) = (q.x + o.0 * 0.48, q.y + o.1 * 0.48); (a - x).abs().max((b - y).abs()) <= t::GLIM_SEEN as f32 && gem_core::nav::clear(f, x, y, a, b, false) };
        for n in (0..f.tiles.len()).filter(|n| f.tiles[*n].open()) {
            let (x, y) = ((n as i32 % f.w) as f32 + 0.5, (n as i32 / f.w) as f32 + 0.5);
            let seen = all.iter().filter(|i| shows(**i, x, y)).count();
            assert!(seen < 2, "seed {seed} floor {depth}: {seen} in view from {x} {y}");
        }
        if depth == 1 { assert!(!all.iter().any(|i| shows(*i, f.start.0, f.start.1)), "seed {seed}: one is in view where the run begins"); }
        // It hangs on a wall, and somebody can stand before it.
        for &i in &all { let q = &w.floor.things[i]; let o = q.out(); assert!(!w.floor.tile(q.x - o.0 * 0.1, q.y - o.1 * 0.1).open() && w.floor.tile(q.x + o.0 * 0.6, q.y + o.1 * 0.6).open(), "seed {seed} floor {depth}"); }
    } }
    println!("{floors} floors, {lit} lights, {rooms} rooms on the way down; near the start on {near}, near the stairs on {ends}");
    if gem_asked::all("how many there are of all the seeds") { assert!(near >= floors * 95 / 100 && ends >= floors * 90 / 100, "{near} and {ends} of {floors}"); }
}

/// Ten minutes on, it shines as it did. Broken, it is dark, stays so, and what fed it is anybody's.
#[test]
fn one_burns_until_it_is_broken() {
    let mut w = World::new(3, Delver::ALL[0]);
    w.mobs.clear();
    let i = glims(&w)[0];
    let (x, y, o) = { let q = &w.floor.things[i]; (q.x, q.y, q.out()) };
    let p = &mut w.player; (p.x, p.y) = (x + o.0 * 1.5, y + o.1 * 1.5); (p.px, p.py) = (p.x, p.y);
    let shines = |w: &World| w.lights.iter().find(|l| l.kind == LightKind::Glim && (l.x - x).hypot(l.y - y) < 1.).map(|l| l.radius);
    let still = Input::default();
    w.step(&still);
    let before = shines(&w).expect("it shines");
    assert!((before - t::GLIM_SHINES).abs() < 0.01);
    for _ in 0..10 * 60 * 60 { w.mobs.clear(); w.player.lives = 9; w.step(&still); }
    assert_eq!(shines(&w), Some(before));
    let had = w.loose().1 + w.player.ether;
    w.lab_bomb(x + o.0 * 0.4, y + o.1 * 0.4);
    for _ in 0..120 { w.player.lives = 9; w.step(&still); }
    assert!(w.floor.things[i].gone, "a bomb leaves it whole");
    assert_eq!(shines(&w), None);
    assert!(w.loose().1 + w.player.ether > had, "nothing came out of it: {had}, {:?}, {}", w.loose(), w.player.ether);
}
