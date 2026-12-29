//! Ground that gives way, and what is found under it.

use gem_core::ground::{CRACKED, GOING, HOLE, What, open};
use gem_core::map::*;
use gem_core::tuning::FLOORS;
use gem_core::*;

const EACH: u32 = 60;
fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
fn slabs(w: &World) -> Vec<(usize, f32, f32)> { w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).map(|t| (t.id, t.x, t.y)).collect() }
fn floor(seed: u32, depth: u32) -> World { World::resume(&World::new(seed, Delver::ALL[0]).checkpoint().replace(" depth=1 ", &format!(" depth={depth} "))).expect("a save") }
/// The first seed from there on with thin ground, nobody about, and the player well away.
fn thin(seed: u32) -> World {
    static FIRST: std::sync::OnceLock<World> = std::sync::OnceLock::new();
    if seed == 1 { return FIRST.get_or_init(|| find_thin(1)).clone(); }
    find_thin(seed)
}
fn find_thin(seed: u32) -> World {
    let mut w = (seed..seed + 200).map(|s| World::new(s, Delver::ALL[0])).find(|w| w.floor.things.iter().any(|t| t.kind == ThingKind::Slab)).expect("one in two hundred has some");
    w.mobs.clear();
    w.player.lives = 3;
    w
}
fn steps(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.step(&Input::default()); } }
fn state(w: &World, i: usize) -> u8 { w.floor.things[i].state }

#[test]
fn there_is_some_and_nothing_is_ever_behind_it() {
    let (mut some, mut floors) = (0, 0);
    for n in gem_asked::seeds(EACH) { for depth in 1..=FLOORS {
        let w = floor(n * 7919 + 3, depth);
        let all = slabs(&w);
        floors += 1;
        if depth == FLOORS { assert!(all.is_empty(), "nothing lies under the last floor"); continue; }
        if all.is_empty() { continue; }
        some += 1;
        let f = &w.floor;
        for (_, x, y) in &all {
            let i = f.idx(*x, *y);
            assert_eq!(f.rooms[f.room_at[i] as usize].kind, RoomKind::Normal);
            assert!(f.door_at[i] < 0 && f.flags[i] & SOLID == 0 && (f.start.0 - x).hypot(f.start.1 - y) > 4.);
            assert!(w.pools.cells.iter().all(|c| { let p = w.pools.spot(c.at); f.idx(p.0, p.1) != i }), "seed {} floor {depth}: it would go under what lies there, with nobody by", w.seed);
        }
        // With all of it gone, everywhere else is as near as it was.
        let was = f.reachable(false);
        let mut g = f.clone();
        for (_, x, y) in &all { let i = g.idx(*x, *y); g.flags[i] |= SOLID; }
        let now = g.reachable(false);
        for i in 0..was.len() { assert!(!was[i] || now[i] || all.iter().any(|(_, x, y)| f.idx(*x, *y) == i), "seed {} floor {depth}", w.seed); }
    } }
    if !gem_asked::all("share of floors with thin ground") { return; }
    assert!(some * 2 > floors, "{some} of {floors}");
}

#[test]
fn it_is_the_same_ground_every_time() {
    let (a, b) = (thin(40), thin(40));
    assert_eq!(slabs(&a), slabs(&b));
}

#[test]
fn whoever_stands_on_it_is_warned_and_then_falls_hurt_and_alive() {
    let mut w = thin(1);
    let (i, x, y) = slabs(&w)[0];
    (w.player.gems, w.player.lives) = (2, 3);
    put(&mut w, x, y);
    let (mut cracked, mut going, mut at) = (0., 0., 0.);
    while w.depth == 1 && at < 20. {
        w.step(&Input::default());
        at += 1. / 60.;
        if w.depth > 1 { break; }
        if state(&w, i) == CRACKED && cracked == 0. { cracked = at; }
        if state(&w, i) == GOING && going == 0. { going = at; }
    }
    assert_eq!(w.depth, 2);
    assert!(cracked > 0.15 && going > cracked + 0.4 && at > going + 0.5, "cracks {cracked:.2}, goes {going:.2}, falls {at:.2}");
    assert_eq!((w.player.lives, w.player.gems, w.player.owed, w.phase), (2, 2, w.toll - w.floor.toll, Phase::Descend));
    assert!(w.player.wounds.of(gem_core::wounds::Ail::Leg) > 0., "and on their feet");
    assert!(w.player.owed > 0, "the door above was not paid");
    let (p, f) = (&w.player, &w.floor);
    assert!(f.flags[f.idx(p.x, p.y)] & SOLID == 0 && f.reachable(false)[f.idx(p.x, p.y)]);
    // The sound and the dust of it hang on this: said once, and where they are now, not where they fell from.
    let lands: Vec<(f32, f32)> = w.events.iter().filter(|e| e.kind == Ev::Lands).map(|e| (e.x, e.y)).collect();
    assert_eq!(lands, [(p.x, p.y)]);
    w.way_on().unwrap();
}

#[test]
fn whoever_steps_off_when_it_cracks_is_safe() {
    let mut w = thin(1);
    let (i, x, y) = slabs(&w)[0];
    let from = (w.player.x, w.player.y);
    put(&mut w, x, y);
    for _ in 0..600 { w.step(&Input::default()); if state(&w, i) == GOING { break; } }
    assert_eq!(state(&w, i), GOING);
    put(&mut w, from.0, from.1);
    steps(&mut w, 2.);
    assert_eq!((w.depth, w.player.lives, state(&w, i)), (1, 3, HOLE));
}

#[test]
fn a_fall_never_takes_the_last_heart() {
    let mut w = thin(1);
    let (_, x, y) = slabs(&w)[0];
    w.player.lives = 1;
    put(&mut w, x, y);
    for _ in 0..1200 { if w.depth > 1 { break; } w.step(&Input::default()); }
    assert_eq!((w.depth, w.player.lives, w.phase), (2, 1, Phase::Descend));
}

/// Nobody walks into a hole: it takes a leap, a kick, or the ground going.
#[test]
fn an_open_hole_stops_feet_and_offers_a_way_down() { hole_offers(false); }
/// Once a roof has come down heights count on the whole floor, and the way down is still offered from the edge.
#[test]
fn an_open_hole_offers_a_way_down_where_heights_count() { hole_offers(true); }
fn hole_offers(tall: bool) {
    let mut w = World::lab_ground(1);
    w.floor.tall = tall;
    let (x, y) = (w.player.x, w.player.y);
    let t = slabs(&w).into_iter().min_by(|a, b| (a.1 - x).hypot(a.2 - y).total_cmp(&(b.1 - x).hypot(b.2 - y))).unwrap();
    w.lab_bomb(t.1, t.2);
    w.player.lives = 3;
    steps(&mut w, 1.5);
    assert!(open(&w.floor.things[t.0]), "a bomb on it is more than it takes");
    let a = (t.2 - y).atan2(t.1 - x);
    for _ in 0..180 { w.step(&Input { mx: a.cos(), my: a.sin(), aim: Some(a), ..Default::default() }); }
    assert_eq!(w.depth, 1, "walked in");
    let p = w.prompt.clone().expect("it offers");
    assert!(p.ok && p.text.contains("drop"), "{}", p.text);
    w.step(&Input { use_: true, aim: Some(a), ..Default::default() });
    assert_eq!(w.depth, 2);
}

/// Ground that goes right beside somebody leaves them half over the edge, and they may always step back from it: however far over
/// it they stand, and with the first small step feet take.
#[test]
fn whoever_is_left_on_the_edge_of_a_hole_can_step_back() {
    let w = thin(1);
    let (id, x, y) = slabs(&w)[0];
    let mut asked = 0;
    for (a, b) in [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)] {
        // Two tiles of open floor on that side.
        if (1..3).any(|k| { let i = w.floor.idx(x + a * k as f32, y + b * k as f32); w.floor.flags[i] & SOLID != 0 || w.floor.things.iter().any(|t| !t.gone && w.floor.idx(t.x, t.y) == i) }) { continue; }
        for over in [0.02, 0.1, 0.2, 0.25, 0.28] {
            let mut v = w.clone();
            v.mobs.clear();
            put(&mut v, x + a * (0.5 + 0.3 - over), y + b * (0.5 + 0.3 - over));
            v.floor.things[id].state = gem_core::ground::HOLE;
            v.lab_relaid();
            for _ in 0..60 { v.step(&Input { mx: a, my: b, ..Default::default() }); }
            let far = (v.player.x - x) * a + (v.player.y - y) * b;
            assert!(far > 1.2, "over the edge by {over} to {a},{b}: only {far:.2} from the middle of the hole");
            asked += 1;
        }
    }
    assert!(asked >= 5, "{asked}");
}

#[test]
fn creatures_go_down_with_it_and_are_there_below() {
    let mut w = thin(1);
    let (i, x, y) = slabs(&w)[0];
    w.lab_beast(MobKind::Bonehand, x, y);
    for _ in 0..1200 { let m = &mut w.mobs[0]; if !m.gone { (m.x, m.y, m.mode) = (x, y, Mode::Stagger); m.timer = 99.; } w.step(&Input::default()); if state(&w, i) == HOLE { break; } }
    steps(&mut w, 0.2);
    assert!(w.mobs[0].gone);
    assert!(w.fallen.iter().any(|f| f.depth == 2 && matches!(f.what, What::Mob { kind: MobKind::Bonehand, .. })), "{:?}", w.fallen);
    // Down by the stair, some while after it.
    w.player.gems = w.toll;
    let (x, y, o) = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).map(|t| (t.x, t.y, t.out())).unwrap();
    put(&mut w, x + o.0 * 0.6, y + o.1 * 0.6);
    let a = (-o.1).atan2(-o.0);
    w.step(&Input { aim: Some(a), ..Default::default() });
    w.step(&Input { use_: true, aim: Some(a), ..Default::default() });
    assert_eq!(w.depth, 2);
    assert!(w.fallen.is_empty());
    let m = w.mobs.iter().find(|m| m.kind == MobKind::Bonehand && m.mode == Mode::Stagger).expect("it lies below");
    assert!(m.hp >= 1 && w.floor.reachable(false)[w.floor.idx(m.x, m.y)]);
    w.audit().unwrap();
}

#[test]
fn the_warden_climbs_back() {
    let mut w = thin(1);
    let (i, x, y) = slabs(&w)[0];
    w.lab_beast(MobKind::Warden, x, y);
    // One that has been hurt has a body to lose.
    w.mobs[0].strip(&[gem_matter::Zone::ArmL]);
    assert!(!w.mobs[0].body.skin.is_empty());
    for _ in 0..1200 { if state(&w, i) == HOLE { break; } let m = &mut w.mobs[0]; (m.x, m.y) = (x, y); w.step(&Input::default()); }
    steps(&mut w, 0.2);
    assert!(w.mobs[0].gone && w.fallen.iter().all(|f| !matches!(f.what, What::Mob { .. })));
    w.audit().unwrap();
    steps(&mut w, gem_core::tuning::WARDEN_RETURNS + 1.);
    assert!(!w.mobs[0].gone && w.mobs[0].mode != Mode::Dead, "gone {}, {:?} at {:?}, player at {:?}, {:?}, {}, holes {}", w.mobs[0].gone, w.mobs[0].mode, (w.mobs[0].x, w.mobs[0].y), (w.player.x, w.player.y), w.phase, w.notice, slabs(&w).iter().filter(|s| state(&w, s.0) == HOLE).count());
}

/// What lay on it is found below, near where one lands; and a save says so.
#[test]
fn what_fell_is_found_and_a_save_remembers_it() {
    let mut w = thin(1);
    let (i, x, y) = slabs(&w)[0];
    let room = w.floor.room_of(x, y) as usize;
    w.floor.add_thing(ThingKind::Gem, x + 0.2, y, room);
    put(&mut w, x, y);
    for _ in 0..1200 { if w.depth > 1 { break; } w.step(&Input::default()); }
    let _ = i;
    let (px, py) = (w.player.x, w.player.y);
    assert!(w.floor.things.iter().any(|t| t.kind == ThingKind::Gem && !t.gone && (t.x - px).hypot(t.y - py) < 3.), "the gem lies near");
    let again = World::resume(w.checkpoint()).expect("it can be read");
    assert_eq!((again.player.x, again.player.y, again.player.lives), (px, py, w.player.lives));
    let all = |w: &World| w.floor.things.iter().map(|t| (t.kind, t.x, t.y, t.n)).collect::<Vec<_>>();
    assert_eq!(all(&w), all(&again));
    let who = |w: &World| w.mobs.iter().map(|m| (m.kind, m.x, m.y, m.hp)).collect::<Vec<_>>();
    assert_eq!(who(&w), who(&again));
}

/// A save from before, or one that somebody has written nonsense in, is read all the same.
#[test]
fn nonsense_in_a_save_does_no_harm() {
    let w = World::new(5, Delver::ALL[0]);
    for bad in ["", "you", "you;a;b", "mob;1;1;99;1;0;whole", "thing;3;3;9;9", "mob;5;5;1;-4;0;7+x:zz", "you;1e30;NaN", ";;;,,,"] {
        let w = World::resume(&format!("{} fell={bad}", w.checkpoint())).expect("still a save");
        assert!(w.floor.flags[w.floor.idx(w.player.x, w.player.y)] & SOLID == 0);
    }
}

/// Falling through both floors that can be fallen through, over many seeds: every time one can go on from there.
#[test]
fn there_is_a_way_on_from_wherever_one_lands() {
    let mut fell = 0;
    for n in gem_asked::seeds(EACH) {
        let mut w = World::new(n * 104_729 + 11, Delver::ALL[0]);
        while w.depth < FLOORS {
            let Some((_, x, y)) = slabs(&w).first().copied() else { break };
            let depth = w.depth;
            w.mobs.clear();
            w.player.lives = 3;
            put(&mut w, x, y);
            for _ in 0..1200 { if w.depth > depth || w.phase == Phase::Lost { break; } w.step(&Input::default()); }
            assert_eq!(w.depth, depth + 1, "seed {}", w.seed);
            fell += 1;
            let (px, py) = (w.player.x, w.player.y);
            assert!(w.mobs.iter().all(|m| m.kind != MobKind::Warden || (m.x - px).hypot(m.y - py) > 10.), "seed {}: at the Warden's feet", w.seed);
            while w.phase == Phase::Descend { w.step(&Input { use_: true, ..Default::default() }); }
            w.way_on().unwrap();
            w.audit().unwrap();
        }
    }
    if !gem_asked::all("number of falls across sixty runs") { return; }
    assert!(fell > EACH, "{fell} falls");
}

/// A fall is no way round the door: what it asked is asked below, as far as the floor there and the purse have it.
#[test]
fn what_was_not_paid_is_owed_below_and_can_be_paid() {
    let mut capped = 0;
    for n in gem_asked::seeds(EACH) {
        let start = floor(n * 6151 + 5, 1);
        let Some((_, x, y)) = slabs(&start).first().copied() else { continue };
        for gems in [0, 3, 12] {
        let mut w = start.clone();
        let asked = w.toll;
        w.mobs.clear();
        (w.player.gems, w.player.lives) = (gems, 3);
        put(&mut w, x, y);
        for _ in 0..1200 { if w.depth > 1 { break; } w.step(&Input::default()); }
        let (f, p) = (&w.floor, &w.player);
        assert_eq!((w.depth, p.gems, w.toll), (2, gems, f.toll + p.owed));
        assert!(p.owed <= asked && w.toll <= f.free_gems + gems, "seed {}: {} asked, {} there", w.seed, w.toll, f.free_gems);
        assert!(p.owed == asked || w.toll == f.free_gems + gems, "seed {}: let off", w.seed);
        capped += (p.owed < asked) as u32;
        let again = World::resume(w.checkpoint()).unwrap();
        assert_eq!((again.toll, again.player.owed), (w.toll, w.player.owed));
        w.way_on().unwrap();
    } }
    println!("{capped} were let off some of it");
}

/// What it carries is asked of the stone, and what stands on it of what that is made of.
#[test]
fn it_carries_a_rat_for_good_and_nobody_on_two_legs() {
    let bears = gem_matter::Stuff::Stone.slab(gem_core::tuning::ground::THICK, 1., 0, 0);
    let mut w = thin(1);
    let (_, x, y) = slabs(&w)[0];
    let (tx, ty) = (x as i32, y as i32);
    let bare = w.weight_on(tx, ty);
    let mut of = |lay: &dyn Fn(&mut World)| { let was = w.clone(); lay(&mut w); let n = w.weight_on(tx, ty) - bare; w = was; n };
    let you = of(&|w| put(w, x, y));
    let all: Vec<(MobKind, f32)> = [MobKind::Rat, MobKind::Bonehand, MobKind::Golem, MobKind::Warden].into_iter().map(|k| (k, of(&|w| { w.lab_beast(k, x, y); }))).collect();
    println!("a slab bears {bears:.0}; you {you:.0}, {all:.0?}");
    assert!(all[0].1 > 0. && all[0].1 < bears, "a rat");
    assert!(you > bears && all[1..].iter().all(|(_, n)| *n > bears), "the rest");
}

/// Whoever comes down has room to get up in: nobody of the floor below stands over them, the Warden least of all.
#[test]
fn nobody_stands_where_one_lands() {
    use gem_core::tuning::ground::{FROM_FOES, FROM_WARDEN};
    for seed in gem_asked::seeds(16) {
        let mut w = thin(seed * 97 + 1);
        let (_, x, y) = slabs(&w)[0];
        for _ in 0..1200 { if w.depth > 1 { break; } put(&mut w, x, y); w.step(&Input::default()); }
        assert_eq!((w.depth, w.phase), (2, Phase::Descend), "seed {}", w.seed);
        for _ in 0..600 { if w.phase == Phase::Play { break; } w.step(&Input::default()); }
        let near = |warden: bool| w.mobs.iter().filter(|m| !m.gone && (m.kind == MobKind::Warden) == warden).map(|m| (m.x - w.player.x).hypot(m.y - w.player.y)).fold(f32::MAX, f32::min);
        println!("seed {}: the Warden {:.1} away, the next {:.1}", w.seed, near(true), near(false));
        assert!(near(true) > FROM_WARDEN - 0.5 && near(false) > FROM_FOES - 0.5, "seed {}: {:.1}, {:.1}", w.seed, near(true), near(false));
    }
}

/// Nobody is near, so what lies on it lies there until somebody comes. Not everything would.
#[test]
fn it_bears_what_was_laid_on_it() {
    let mut w = thin(1);
    let at: Vec<(usize, f32, f32)> = slabs(&w);
    let heavy: Vec<Item> = Item::ALL.iter().copied().filter(|item| {
        let (i, x, y) = at[0];
        for t in &mut w.floor.things { if t.kind == ThingKind::Slab { (t.state, t.t) = (0, 0.); } }
        let room = w.floor.things[i].room as usize;
        w.floor.add_thing(ThingKind::Drop, x, y, room).n = *item as i32;
        steps(&mut w, 1.);
        let goes = w.floor.things[i].t > 0.;
        w.floor.things.last_mut().unwrap().gone = true;
        goes
    }).collect();
    let mut laid = vec![];
    for n in gem_asked::seeds(EACH * 2) { for depth in 1..FLOORS {
        let mut w = floor(n * 7919 + 3, depth);
        let all = slabs(&w);
        let f = &w.floor;
        let on: Vec<Item> = f.things.iter().filter(|t| t.kind == ThingKind::Drop && !t.gone && all.iter().any(|s| f.idx(s.1, s.2) == f.idx(t.x, t.y))).map(|t| Item::ALL[t.n as usize]).collect();
        if on.is_empty() { continue; }
        w.mobs.clear();
        steps(&mut w, 1.);
        for s in &all { assert!(state(&w, s.0) == 0 && w.floor.things[s.0].t == 0., "seed {} floor {depth}: it goes by itself under {on:?}", w.seed); }
        laid.extend(on);
    } }
    println!("too heavy for it: {heavy:?}; laid on it: {laid:?}");
    assert!(!heavy.is_empty() && !laid.iter().any(|i| heavy.contains(i)), "{heavy:?} {laid:?}");
    if gem_asked::all("items laid on 120 runs of thin ground") { assert!(laid.len() > 10, "{laid:?}"); }
}
