//! Alcoves behind bars: whatever gets through the stuff gets through them, or weight on the pan lifts them.

use gem_core::cages::{lift, made, stuff};
use gem_core::map::*;
use gem_core::tuning::{FLOORS, PLAYER_R, cages::*, gear::*};
use gem_core::*;
use gem_matter::{Figure, Stuff, plan};
use std::f32::consts::PI;

const BARS: (f32, f32) = (5.5, 7.5);
const FRONT: (f32, f32) = (6.5, 7.5);
const PAN: (f32, f32) = (7.5, 5.5);
const AWAY: (f32, f32) = (14.5, 9.5);

fn step(w: &mut World, i: &Input) { w.player.lives = 9; w.step(i); w.audit().unwrap(); }
fn wait(w: &mut World, secs: f32) { let aim = Some(w.player.face); for _ in 0..(secs * 60.) as u32 { step(w, &Input { aim, ..Default::default() }); } }
/// Waits for something, and says whether it came.
fn until(w: &mut World, secs: f32, is: impl Fn(&World) -> bool) -> bool { for _ in 0..(secs * 10.) as u32 { if is(w) { return true; } wait(w, 0.1); } is(w) }
fn put(w: &mut World, at: (f32, f32), face: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.face) = (at.0, at.1, at.0, at.1, face); }
fn cage(of: Stuff) -> (World, usize, usize) { cage_of(5, of) }
fn cage_of(seed: u32, of: Stuff) -> (World, usize, usize) { let (mut w, b, s) = World::lab_cage(seed, of); assert_eq!(stuff(&w.floor.things[b]), of); put(&mut w, AWAY, PI); wait(&mut w, 0.5); (w, b, s) }
fn shut(w: &World) -> bool { w.floor.flags[w.floor.idx(BARS.0, BARS.1)] & SOLID != 0 }
fn left(w: &World, b: usize) -> f32 { if w.floor.things[b].gone { 0. } else { w.prop(b).map_or(1., |p| p.body.left as f32 / p.body.skin.len() as f32) } }
/// Stands in front of the bars and strikes until they are down, at most so often. Says how many it took.
fn strike(w: &mut World, b: usize, with: Weapon, pitch: f32, most: u32) -> Option<u32> {
    w.player.weapon = with;
    for n in 0..most {
        if w.floor.things[b].gone { return Some(n); }
        put(w, FRONT, PI);
        step(w, &Input { aim: Some(PI), pitch, attack: true, ..Default::default() });
        for _ in 0..80 { step(w, &Input { aim: Some(PI), pitch, ..Default::default() }); }
    }
    w.floor.things[b].gone.then_some(most)
}
/// The bars are gone for good, and what was behind them can be had.
fn is_through(w: &mut World, b: usize) {
    assert!(w.floor.things[b].gone && !shut(w));
    w.fires.clear();
    opens(w);
}
fn opens(w: &mut World) {
    put(w, BARS, PI);
    wait(w, 0.1);
    assert_eq!(w.prompt.as_ref().map(|p| p.text.as_str()), Some("Open the chest"));
    let had = w.player.charges.min(4);
    w.player.charges = had;
    step(w, &Input { aim: Some(PI), use_: true, ..Default::default() });
    assert!(w.floor.things.iter().any(|t| t.kind == ThingKind::Chest && t.on) && w.player.charges > had);
}

// ------------------------------------------------------------ through them
#[test]
fn wood_gives_to_an_axe_and_sooner_than_to_a_sword() {
    // At the breast of whoever strikes: a blow goes in where one looks.
    const LOW: f32 = -0.1;
    // No two blows slant alike, and a lucky sword is as quick as an axe, in 2.1.11 in 9 of these 24 (axe 81, sword 107 in all). So there are many.
    let (mut axes, mut swords) = (0, 0);
    for seed in 0..24 {
        let (mut w, b, _) = cage_of(seed, Stuff::Wood);
        let axe = strike(&mut w, b, Weapon::Axe, LOW, 12).expect("an axe is for wood");
        is_through(&mut w, b);
        let (mut w, b, _) = cage_of(seed, Stuff::Wood);
        let sword = strike(&mut w, b, Weapon::Sword, LOW, 30).expect("a sword does it in the end");
        println!("wood {seed}: axe {axe}, sword {sword}");
        assert!(axe > 1, "one blow is not enough");
        (axes, swords) = (axes + axe, swords + sword);
    }
    println!("wood, all: axe {axes}, sword {swords}");
    assert!(axes * 10 < swords * 9, "axe {axes}, sword {swords}");
}

#[test]
fn wood_burns_from_a_lit_blade() {
    let (mut w, b, _) = cage(Stuff::Wood);
    w.lab_blade();
    strike(&mut w, b, Weapon::Sword, 0., 1);
    put(&mut w, AWAY, PI);
    assert!(w.fires.iter().any(|f| (f.x, f.y) == (5, 7)), "the bars have caught");
    assert!(until(&mut w, 15., |w| w.floor.things[b].gone));
    is_through(&mut w, b);
}

#[test]
fn iron_laughs_at_a_sword_until_it_has_been_quenched() {
    let (mut w, b, _) = cage(Stuff::Iron);
    assert_eq!(strike(&mut w, b, Weapon::Sword, -0.5, 12), None);
    assert!(left(&w, b) > 0.85, "{}", left(&w, b));
    assert!(w.player.gear.dull[0] > 0., "and the sword is the worse for it");
    let (mut w, b, _) = cage(Stuff::Iron);
    w.lab_pour(Stuff::Oil, BARS.0, BARS.1);
    w.lab_light(BARS.0, BARS.1);
    wait(&mut w, 5.);
    assert!(!w.floor.things[b].gone, "fire alone does nothing to iron");
    assert!(w.prop(b).is_some_and(|p| p.body.warm > 100), "but it is hot");
    w.lab_pour(Stuff::Water, BARS.0, BARS.1);
    w.lab_pour(Stuff::Water, BARS.0, BARS.1);
    wait(&mut w, 1.);
    let n = strike(&mut w, b, Weapon::Sword, -0.5, 10);
    println!("iron, quenched: {n:?}, {} left", left(&w, b));
    assert!(n.is_some(), "{} left", left(&w, b));
    is_through(&mut w, b);
}

#[test]
fn bile_eats_iron_and_leaves_wood_alone() {
    for (of, goes) in [(Stuff::Iron, true), (Stuff::Wood, false)] {
        let (mut w, b, _) = cage(of);
        w.lab_pour(Stuff::Bile, BARS.0, BARS.1);
        let gone = until(&mut w, 40., |w| w.floor.things[b].gone);
        println!("bile on {of:?}: {} left", left(&w, b));
        assert_eq!(gone, goes, "{of:?}");
        if goes { is_through(&mut w, b); } else { assert_eq!(left(&w, b), 1.); }
    }
}

#[test]
fn a_bomb_goes_through_any_of_them() {
    for of in [Stuff::Iron, Stuff::Wood, Stuff::Ice] {
        let (mut w, b, _) = cage(of);
        w.lab_bomb(7.5, 7.5);
        assert!(until(&mut w, 2., |w| w.floor.things[b].gone), "{of:?}");
        is_through(&mut w, b);
    }
}

#[test]
fn ice_melts_beside_a_fire_and_not_without_one() {
    let (mut w, b, _) = cage(Stuff::Ice);
    wait(&mut w, 30.);
    assert_eq!(left(&w, b), 1., "it keeps");
    w.lab_light(FRONT.0, FRONT.1);
    assert!(until(&mut w, 8., |w| w.floor.things[b].gone), "{} left", left(&w, b));
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Water), "and is water");
    is_through(&mut w, b);
}

#[test]
fn ice_gives_to_a_sword() {
    let (mut w, b, _) = cage(Stuff::Ice);
    let n = strike(&mut w, b, Weapon::Sword, 0., 20);
    println!("ice: sword {n:?}");
    assert!(n.is_some_and(|n| n > 1));
    is_through(&mut w, b);
}

#[test]
fn it_is_said_once_when_bars_are_down_for_good() {
    let (mut w, b, _) = cage(Stuff::Ice);
    w.lab_bomb(7.5, 7.5);
    let mut said = vec![];
    for _ in 0..120 { w.events.clear(); wait(&mut w, 0.02); said.extend(w.events.iter().filter(|e| e.kind == Ev::BarsGive).map(|e| e.n as usize)); }
    assert!(w.floor.things[b].gone);
    assert_eq!(said, [Stuff::Ice as usize]);
}

// ------------------------------------------------------------ over them
/// The bars are up and stay up, and the chest can be had; everything else is as it was.
fn is_lifted(w: &mut World, b: usize, by: &str) {
    assert!(until(w, 3., |w| !shut(w)), "{by}: {} of {LIFTS}", w.weight_on(7, 5));
    assert!(!w.floor.things[b].gone && until(w, 1., |w| lift(&w.floor.things[b]) > HIGH * 0.9), "{by}");
    opens(w);
}

#[test]
fn the_player_is_not_enough_and_the_player_in_plates_is() {
    let (mut w, b, s) = cage(Stuff::Iron);
    put(&mut w, PAN, PI);
    wait(&mut w, 2.);
    assert!(shut(&w) && w.floor.things[s].state == 2 && lift(&w.floor.things[b]) > 0., "it sinks, and they stir");
    assert!(w.notice.contains("more than you weigh"), "{}", w.notice);
    let (mut w, b, _) = cage(Stuff::Iron);
    w.lab_gear(0., true, false);
    put(&mut w, PAN, PI);
    wait(&mut w, 2.);
    assert!(!shut(&w) && w.notice.contains("bars go up"), "{}", w.notice);
    // And down again behind whoever steps off.
    put(&mut w, AWAY, PI);
    assert!(until(&mut w, 3., shut) && !w.floor.things[b].gone);
}

#[test]
fn plates_laid_down_hold_them_up() {
    let (mut w, b, _) = cage(Stuff::Iron);
    w.lab_gear(0., true, false);
    put(&mut w, (8.1, 5.5), PI);
    // The key button, with no key to throw: out of them.
    step(&mut w, &Input { aim: Some(PI), drop_key: true, ..Default::default() });
    wait(&mut w, 1.5);
    assert!(w.player.gear.armour() == 0. && SUIT_LASTS > 5.);
    put(&mut w, AWAY, PI);
    is_lifted(&mut w, b, "plates");
}

#[test]
fn water_out_of_the_barrel_holds_them_up_until_it_dries() {
    let (mut w, b, _) = cage(Stuff::Iron);
    put(&mut w, (7.6, 4.5), PI);
    for _ in 0..6 {
        if w.pools.cells.iter().any(|c| c.stuff == Stuff::Water) { break; }
        step(&mut w, &Input { aim: Some(PI), pitch: -0.5, attack: true, ..Default::default() });
        for _ in 0..50 { step(&mut w, &Input { aim: Some(PI), pitch: -0.5, ..Default::default() }); }
    }
    put(&mut w, AWAY, PI);
    assert!(until(&mut w, 8., |w| !shut(w)), "{} of {LIFTS}", w.weight_on(7, 5));
    is_lifted(&mut w, b, "water");
    put(&mut w, AWAY, PI);
    assert!(until(&mut w, 60., shut), "and then it is dry");
}

#[test]
fn a_guard_on_the_pan_holds_them_up() {
    let (mut w, b, _) = cage(Stuff::Iron);
    w.lab_guard(PAN.0, PAN.1, false);
    is_lifted(&mut w, b, "a guard");
}

#[test]
fn a_guard_killed_there_holds_them_up_too() {
    let (mut w, b, _) = cage(Stuff::Iron);
    let id = w.lab_guard(PAN.0, PAN.1, false);
    let dead = |w: &World| w.mobs.iter().any(|m| m.id == id && m.mode == Mode::Dead);
    w.player.weapon = Weapon::Sword;
    for _ in 0..40 {
        if dead(&w) { break; }
        if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) { (m.x, m.y) = PAN; }
        put(&mut w, (8.6, PAN.1), PI);
        step(&mut w, &Input { aim: Some(PI), attack: true, ..Default::default() });
        // He would step aside from a blow he sees coming, and this is about one who dies on the pan.
        for _ in 0..40 {
            if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id && m.mode != Mode::Dead) { (m.x, m.y) = PAN; }
            step(&mut w, &Input { aim: Some(PI), ..Default::default() });
        }
    }
    assert!(dead(&w));
    put(&mut w, AWAY, PI);
    // A body rolls before it lies, and weighs on the pan from then on.
    let up = until(&mut w, 8., |w| !shut(w));
    println!("a dead guard: {} of {LIFTS}", w.weight_on(7, 5));
    assert!(up && !w.floor.things[b].gone);
    wait(&mut w, 3.);
    assert!(!shut(&w), "the bars stay up over a body that lies still: {} of {LIFTS}", w.weight_on(7, 5));
}

#[test]
fn the_last_floor_has_none() {
    for seed in gem_asked::seeds(60) { assert!(World::lab_on(Floor::generate(seed, FLOORS + 1, Options::default())).floor.things.iter().all(|t| t.kind != ThingKind::Bars)); }
}

#[test]
fn a_rat_is_only_noticed() {
    let (mut w, _, s) = cage(Stuff::Iron);
    w.lab_beast(MobKind::Rat, PAN.0, PAN.1);
    let mut most = 0;
    for _ in 0..60 { if let Some(m) = w.mobs.first_mut() { (m.x, m.y) = PAN; } wait(&mut w, 0.02); most = most.max(w.floor.things[s].state); }
    assert!(most == 1 && shut(&w), "{most}");
}

#[test]
fn the_rubble_of_a_pillar_holds_them_up() {
    let (mut w, b, _) = cage(Stuff::Iron);
    // Undermined, and not blown up: a bomb as near as that takes the chain with it.
    let pillar = w.lab_pillar(8.5, 5.5);
    w.lab_give(pillar);
    // It comes down in pieces, with what it held up, and only what lies on the pan counts.
    assert_eq!(w.weight_on(7, 5), 0.);
    until(&mut w, 6., |w| w.weight_on(7, 5) >= LIFTS);
    println!("a pillar and its roof: {} of {LIFTS} on the pan", w.weight_on(7, 5));
    assert!(w.weight_on(7, 5) >= LIFTS, "it falls on the pan like anywhere else: {}", w.weight_on(7, 5));
    is_lifted(&mut w, b, "rubble");
    // Stone does not dry.
    put(&mut w, AWAY, PI);
    wait(&mut w, 40.);
    assert!(!shut(&w));
}

#[test]
fn what_is_enough_and_what_is_not() {
    use gem_core::map::MobKind::*;
    let of = |lay: &dyn Fn(&mut World)| { let (mut w, ..) = cage(Stuff::Iron); lay(&mut w); w.weight_on(7, 5) };
    for (kind, enough) in [(Rat, false), (Bonehand, true), (Slime, true), (Golem, true)] {
        let n = of(&|w| { w.lab_beast(kind, PAN.0, PAN.1); });
        println!("{kind:?} {n} of {LIFTS}");
        assert_eq!(n >= LIFTS, enough, "{kind:?}");
    }
    for (kind, enough) in [(ThingKind::Crate, false), (ThingKind::Barrel, true), (ThingKind::Rubble, true), (ThingKind::Bones, false)] {
        let n = of(&|w| { w.floor.add_thing(kind, PAN.0, PAN.1, 0); });
        println!("{kind:?} {n} of {LIFTS}");
        assert_eq!(n >= LIFTS, enough, "{kind:?}");
    }
    // The same scales say what thin ground bears.
    let thin = Stuff::Stone.slab(gem_core::tuning::ground::THICK, 1., 0, 0);
    let warden = of(&|w| { w.lab_beast(Warden, PAN.0, PAN.1); });
    let (rat, guard) = (of(&|w| { w.lab_beast(Rat, PAN.0, PAN.1); }), of(&|w| { w.lab_beast(Bonehand, PAN.0, PAN.1); }));
    println!("thin ground bears {thin}: a rat {rat}, the player {YOU}, a guard {guard}, the Warden {warden}");
    assert!(rat < thin && [YOU, guard, warden].iter().all(|w| *w > thin * 1.5));
    const { assert!(YOU < LIFTS * KEEPS, "nor does the player keep them up alone") };
}

// ------------------------------------------------------------ nobody is caught
#[test]
fn they_never_come_down_on_anybody() {
    let (mut w, b, _) = cage(Stuff::Iron);
    w.lab_gear(0., true, false);
    put(&mut w, PAN, PI);
    wait(&mut w, 2.);
    assert!(!shut(&w));
    for x in [BARS.0, BARS.0 + 0.5, BARS.0 + 0.5 + PLAYER_R * 0.8] {
        put(&mut w, (x, BARS.1), PI);
        wait(&mut w, 4.);
        assert!(!shut(&w) && lift(&w.floor.things[b]) > HIGH * 0.9, "at {x}");
    }
    put(&mut w, AWAY, PI);
    assert!(until(&mut w, 3., shut));
}

#[test]
fn whoever_is_behind_them_can_heave_them_up_and_walk_out() {
    for of in [Stuff::Iron, Stuff::Wood, Stuff::Ice] {
        let (mut w, _, _) = cage(of);
        // The chest is what keeps everybody out of there. Without it:
        for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Chest) { t.gone = true; }
        let i = w.floor.idx(4.5, 7.5);
        w.floor.flags[i] = 0;
        w.lab_pillar(14.5, 4.5);
        put(&mut w, (4.5, 7.5), 0.);
        wait(&mut w, 0.2);
        assert!(shut(&w));
        assert_eq!(w.prompt.as_ref().map(|p| (p.text.as_str(), p.ok)), Some(("Heave the bars up", true)));
        step(&mut w, &Input { aim: Some(0.), use_: true, ..Default::default() });
        assert!(!shut(&w));
        wait(&mut w, 5.);
        assert!(!shut(&w), "they wait for whoever is in there");
        for _ in 0..240 { step(&mut w, &Input { aim: Some(0.), mx: 1., ..Default::default() }); if w.player.x > 7. { break; } }
        assert!(w.player.x > 7., "{of:?}: {}", w.player.x);
    }
}

#[test]
fn nothing_is_had_through_them() {
    let (mut w, ..) = cage(Stuff::Iron);
    // As near as a body gets, by walking into them.
    put(&mut w, FRONT, PI);
    for k in -10..=10 {
        let a = PI + k as f32 * 0.06;
        for _ in 0..30 { step(&mut w, &Input { aim: Some(a), mx: -0.9, my: k as f32 * 0.04, use_: k % 2 == 0, ..Default::default() }); }
        assert!(w.player.x > BARS.0 + 0.5, "{}", w.player.x);
        assert!(w.prompt.as_ref().is_none_or(|p| !p.text.contains("chest") && !p.text.contains("Heave")));
    }
    assert!(w.floor.things.iter().all(|t| t.kind != ThingKind::Chest || !t.on));
}

#[test]
fn bars_are_worth_nothing_and_make_no_clubs() {
    for of in [Stuff::Iron, Stuff::Wood, Stuff::Ice] {
        let (mut w, b, _) = cage(of);
        let f = made(&w.floor.things[b]);
        assert!(gem_core::salvage::clubs(f).is_empty(), "{f:?}");
        assert!(plan(f).slots.iter().all(|s| s.stuff == of), "{f:?} is all of one stuff");
        assert!(plan(f).size.0 < 1.05 && plan(f).size.1 < DOOR_H, "{f:?} fits: {:?}", plan(f).size);
        w.lab_bomb(7.5, 7.5);
        wait(&mut w, 1.);
        assert_eq!(w.loose().1, 0.);
    }
    assert!(plan(Figure::Pan).slots.len() > 100 && plan(Figure::Chain).slots.len() > 20);
}

// ------------------------------------------------------------ on real floors
#[test]
fn half_the_floors_have_one_and_none_is_the_worse_for_it() {
    let (mut floors, mut cages, mut of) = (0, 0, [0; 3]);
    for n in gem_asked::seeds(200) { for depth in 1..=FLOORS.min(3) {
        let seed = n.wrapping_mul(0x9e37_79b1);
        let was = Floor::generate(seed, depth, Options::default());
        let w = World::lab_on(was.clone());
        let (f, at) = (&w.floor, format!("seed {seed} depth {depth}"));
        floors += 1;
        assert!(f.opened.is_empty(), "nothing has been opened yet; {at}");
        let bars: Vec<&Thing> = f.things.iter().filter(|t| t.kind == ThingKind::Bars).collect();
        assert!(bars.len() < 2, "{at}");
        let Some(b) = bars.first() else { assert!((0..f.tiles.len()).all(|k| f.tiles[k].open() == was.tiles[k].open())); continue };
        cages += 1;
        of[b.n as usize] += 1;
        let (o, i) = (b.out(), f.idx(b.x, b.y));
        let (chest, pan) = (f.things.iter().find(|t| t.kind == ThingKind::Chest && (t.x, t.y) == (b.x - o.0, b.y - o.1)).expect("a chest behind them"), f.things.iter().find(|t| t.kind == ThingKind::Scale).expect("a pan"));
        assert!(w.pull_ends(pan.id) == Some(b.id) && pan.room == b.room && f.room_of(pan.x, pan.y) == b.room as i32, "{at}");
        assert!(f.rooms[b.room].kind == RoomKind::Normal && f.made_of(b.room).is_none(), "{at}");
        assert_eq!(f.things.iter().filter(|t| t.kind == ThingKind::Chest).count(), was.things.iter().filter(|t| t.kind == ThingKind::Chest).count() + 1);
        // Two tiles are not wall any more, and those two only; the bars stop feet and not eyes.
        let j = f.idx(chest.x, chest.y);
        assert!((0..f.tiles.len()).all(|k| f.tiles[k].open() == (was.tiles[k].open() || k == i || k == j)), "{at}");
        assert!(f.flags[i] & (SOLID | OPAQUE) == SOLID, "{at}");
        assert!(nav::clear(f, b.x + o.0, b.y + o.1, chest.x, chest.y, false), "the prize is in plain sight; {at}");
        assert!(nav::clear(f, pan.x, pan.y, b.x + o.0 * 0.6, b.y + o.1 * 0.6, false), "and so are they from the pan; {at}");
        // Whoever could get anywhere still can, and the bars let nobody into anything but the alcove.
        let mut without = f.clone();
        for k in [i, j] { (without.tiles[k], without.flags[k]) = (Tile::Wall, SOLID | OPAQUE); }
        let (a, now) = (without.reachable(false), f.reachable(false));
        assert!((0..a.len()).all(|k| a[k] == now[k]), "{at}");
        // Every wall that can come down, down: the alcove is still shut on all sides but one.
        let mut g = f.clone();
        for w in &w.building.weak { let k = (w.y * g.w + w.x) as usize; (g.tiles[k], g.flags[k]) = (Tile::Floor, 0); }
        for (x, y) in [(b.x, b.y), (chest.x, chest.y)] { for d in building::SIDES {
            let (px, py) = (x + d.0 as f32, y + d.1 as f32);
            assert!(!g.tile(px, py).open() || g.idx(px, py) == i || g.idx(px, py) == j || (px, py) == (b.x + o.0, b.y + o.1), "{at}");
        } }
        // It keeps every promise a floor makes: with the bars up, all of them; with them down, all but the one about that chest.
        // A floor is asked as it was drawn, with the alcove and nothing else that a world puts on it.
        let mut drawn = was.clone();
        for y in -1..=1 { for x in -1..=1 { for (cx, cy) in [(b.x, b.y), (chest.x, chest.y)] {
            let k = f.idx(cx + x as f32, cy + y as f32);
            if f.door_at[k] < 0 { (drawn.tiles[k], drawn.flags[k], drawn.ground[k], drawn.ceil[k], drawn.room_at[k]) = (f.tiles[k], f.flags[k], f.ground[k], f.ceil[k], f.room_at[k]); }
        } } }
        let first = drawn.things.len();
        for t in [chest, b, pan] { let id = drawn.things.len(); drawn.things.push(Thing { id, ..t.clone() }); }
        let mut up = drawn.clone();
        up.flags[i] = 0;
        up.things[first + 1].solid = false;
        up.audit().unwrap_or_else(|e| panic!("bars up: {e}; {at}"));
        let mut down = drawn;
        down.things.remove(first);
        down.audit().unwrap_or_else(|e| panic!("bars down: {e}; {at}"));
        assert_eq!(format!("{:?}", World::lab_on(was).floor.things), format!("{:?}", f.things), "the same every time; {at}");
    } }
    println!("{cages} of {floors} floors, {of:?} of iron, wood and ice");
    if gem_asked::all("how many there are of all the seeds") { assert!((floors * 2 / 5..=floors * 3 / 5).contains(&cages), "{cages} of {floors}"); }
    if gem_asked::all("how many there are of all the seeds") { assert!(of.iter().all(|n| *n > cages / 10), "{of:?}"); }
}

// ------------------------------------------------------------ by their chain
/// The tile of chain next to the pan.
fn link(w: &World, s: usize) -> usize { w.floor.things[s].n as usize - 2 }
/// Beside it, looking down at it, and hauls.
fn hauls(w: &mut World, k: usize) -> Option<String> {
    let (x, y) = (w.floor.things[k].x, w.floor.things[k].y);
    put(w, (x + 0.8, y), PI);
    let look = Input { aim: Some(PI), pitch: -1.05, ..Default::default() };
    step(w, &look);
    let said = w.prompt.as_ref().map(|p| p.text.clone());
    step(w, &Input { use_: true, ..look });
    said
}
#[test]
fn they_fall_when_their_chain_is_cut_whatever_lies_on_the_pan() {
    let (mut w, b, s) = cage(Stuff::Iron);
    w.lab_guard(PAN.0, PAN.1, true);
    for _ in 0..120 { if let Some(m) = w.mobs.first_mut() { (m.x, m.y) = PAN; m.set(Mode::Stagger); m.timer = 9.; } wait(&mut w, 0.02); }
    assert!(w.floor.things[b].on, "a guard in armour lifts them");
    let k = link(&w, s);
    w.floor.things[k].state = traps::DEAD;
    for _ in 0..60 { if let Some(m) = w.mobs.first_mut() { (m.x, m.y) = PAN; m.set(Mode::Stagger); m.timer = 9.; } wait(&mut w, 0.02); }
    assert!(shut(&w) && w.floor.things[b].t == 0. && w.floor.things[s].state == 3, "the pan is down, and they are too");
}
#[test]
fn hands_on_the_chain_lift_them_for_long_enough_to_get_in() {
    let (mut w, b, s) = cage(Stuff::Iron);
    let k = link(&w, s);
    assert_eq!(hauls(&mut w, k).as_deref(), Some("Haul on the chain"));
    wait(&mut w, 2.);
    assert!(shut(&w), "it takes a while");
    wait(&mut w, 2.);
    assert!(!shut(&w) && w.floor.things[b].t == 1.);
    wait(&mut w, 3.);
    assert_eq!(w.floor.things[b].t, 1., "for as long as somebody holds it");
    put(&mut w, AWAY, PI);
    wait(&mut w, 2.);
    assert!(!shut(&w), "it runs back slowly");
    wait(&mut w, 2.);
    assert!(shut(&w));
    wait(&mut w, 14.);
    assert_eq!((w.floor.things[b].t, w.floor.things[b].v), (0., 0));
}
#[test]
fn a_chain_that_is_cut_does_not_run_back_slowly() {
    let (mut w, b, s) = cage(Stuff::Iron);
    let k = link(&w, s);
    hauls(&mut w, k);
    wait(&mut w, 4.);
    assert!(!shut(&w));
    for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Line) { t.state = traps::DEAD; }
    wait(&mut w, 0.8);
    assert!(shut(&w) && w.floor.things[b].t == 0.);
    assert_ne!(hauls(&mut w, k).as_deref(), Some("Haul on the chain"));
}
/// Somebody made of enough stone or iron treads the pan down for good, and can go and fetch what is behind the bars.
#[test]
fn whoever_is_heavy_by_themselves_treads_the_pan_down_for_good() {
    use gem_core::limbs::Place;
    for (s, enough) in [(Stuff::Iron, true), (Stuff::Stone, true), (Stuff::Bone, false)] {
        let (mut w, b, _) = cage(Stuff::Iron);
        w.lab_limb(Place::Legs, s, 1.);
        put(&mut w, PAN, PI);
        wait(&mut w, 2.);
        assert_eq!(!shut(&w), enough, "{s:?}");
        put(&mut w, AWAY, PI);
        wait(&mut w, 4.);
        assert_eq!(!shut(&w), enough, "{s:?}, and then away from it");
        if enough { assert!(w.floor.things[b].on && w.notice.contains("for good")); opens(&mut w); }
    }
}
/// What runs in somebody gets through what it eats, for a heart, and never for the last.
#[test]
fn bile_in_the_veins_opens_bars_of_iron_for_a_heart() {
    use gem_core::limbs::Place;
    let (mut w, b, _) = cage(Stuff::Iron);
    put(&mut w, FRONT, PI);
    wait(&mut w, 0.2);
    assert!(w.prompt.is_none(), "{:?}", w.prompt);
    w.lab_limb(Place::Blood, Stuff::Bile, 1.);
    w.player.lives = 1;
    w.step(&Input { aim: Some(PI), ..Default::default() });
    assert!(w.prompt.as_ref().is_some_and(|p| !p.ok), "{:?}", w.prompt);
    let mut arms = 0;
    for _ in 0..8 {
        if w.floor.things[b].gone { break; }
        w.player.lives = 9;
        w.step(&Input { aim: Some(PI), ..Default::default() });
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok && p.text.contains("bile eats iron") || p.text.contains("Bile eats iron")), "{:?}", w.prompt);
        w.step(&Input { aim: Some(PI), use_: true, ..Default::default() });
        assert_eq!(w.player.lives, 8);
        arms += 1;
        // Nobody pays twice for the same: it is not offered while it is at work.
        w.step(&Input { aim: Some(PI), ..Default::default() });
        w.step(&Input { aim: Some(PI), use_: true, ..Default::default() });
        assert_eq!(w.player.lives, 8);
        put(&mut w, AWAY, PI);
        until(&mut w, 30., |w| w.floor.things[b].gone);
        if !w.floor.things[b].gone { put(&mut w, FRONT, PI); wait(&mut w, 0.2); }
    }
    println!("{arms} hearts for bars of iron");
    assert!(arms <= 2, "{arms}");
    is_through(&mut w, b);
}
