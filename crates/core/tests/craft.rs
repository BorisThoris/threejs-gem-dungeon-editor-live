//! What is gathered, what is made of it, and what ether does to matter when it is paid out.

use gem_core::craft::{Bound, Work};
use gem_core::map::{MobKind, ThingKind, Tile};
use gem_core::powers::Power;
use gem_core::tuning::craft::*;
use gem_core::*;
use gem_matter::{Figure, Stuff, Zone, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
fn step(w: &mut World, i: Input) { (w.player.lives, w.player.max_lives) = (9, 9); w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn look(w: &mut World, s: f32, a: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input { aim: Some(a), ..Default::default() }); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether + w.player.gear.worth() }
fn empty() -> World { let mut w = World::lab(5); w.mobs.clear(); at(&mut w, 9.5, 8.5); w }
fn at(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
fn guard(w: &mut World, y: f32, clad: bool) { w.lab_guard(9.5, y, clad); let m = w.mobs.last_mut().unwrap(); (m.hp, m.max_hp) = (40, 40); m.set(Mode::Stagger); m.timer = 99.; }
/// One swing. The guard stands still for it.
fn swing(w: &mut World, pitch: f32) { for k in 0..80 { for m in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead) { m.set(Mode::Stagger); m.timer = 9.; } step(w, Input { attack: k == 0, pitch, ..Default::default() }); } }
/// A tap on the button. Says whether it did anything.
fn cast(w: &mut World, p: Power, aim: f32, pitch: f32) -> bool {
    w.player.craft.power = p;
    w.player.ether = w.player.ether.max(50.);
    w.events.clear();
    let i = Input { aim: Some(aim), pitch, ..Default::default() };
    for _ in 0..3 { step(w, Input { power: true, ..i }); }
    // What was foreseen is what comes of it, there and then.
    { let mut now = w.clone(); let said = now.foresee(); assert_eq!(now.lab_work(), said.is_ok(), "{p:?}: {said:?}"); }
    step(w, i);
    saw(w, Ev::Worked)
}
/// The pitch that looks at the floor so far off.
fn down(d: f32) -> f32 { -((gem_core::tuning::EYE_H - 0.1) / d).atan() }
fn ice(w: &World) -> usize { w.pools.cells.iter().filter(|c| c.stuff == Stuff::Ice).count() }
/// As near the wall ahead as a blade needs.
fn to_wall(w: &mut World) { let d = nav::ray(&w.floor, 9.5, 8.5, UP, 20.); at(w, 9.5, 8.5 - d + 0.7); }
fn kept(w: &World) -> u32 { w.player.craft.store.all().map(|k| k.1 as u32).sum() }
fn bind(w: &mut World, s: Stuff) { w.lab_edge(s); }

// ---------------------------------------------------------------- gathering
#[test]
fn what_is_broken_loose_is_kept_and_no_more_than_there_is_room_for() {
    let mut w = empty();
    at(&mut w, 6.5, 8.2);
    let before = all(&w);
    // The crate is south of here.
    for _ in 0..4 { for k in 0..60 { step(&mut w, Input { attack: k == 0, aim: Some(-UP), pitch: -0.5, ..Default::default() }); } }
    look(&mut w, 3., -UP);
    let n = w.player.craft.store.of(Stuff::Wood);
    assert!(n > EDGE_TAKES && n <= STORE_HOLDS, "{n} of wood");
    assert_eq!(w.player.ether, 0., "furniture is worth nothing");
    assert!((all(&w) - before).abs() < 0.01);
    w.lab_store(Stuff::Wood, u16::MAX);
    assert_eq!(w.player.craft.store.of(Stuff::Wood), STORE_HOLDS);
    w.lab_store(Stuff::Flesh, 50);
    assert_eq!(w.player.craft.store.of(Stuff::Flesh), 0, "it would make no edge");
}
#[test]
fn a_grain_of_the_dead_is_ether_and_its_husk_is_kept() {
    let mut w = empty();
    guard(&mut w, 7.2, true);
    w.mobs[0].hp = 1;
    let had = all(&w);
    swing(&mut w, 0.);
    look(&mut w, 4., UP);
    assert!(w.player.ether > 1. && w.player.craft.store.of(Stuff::Bone) > 20, "{} {:?}", w.player.ether, w.player.craft.store);
    assert!((all(&w) - had).abs() < 0.05, "{had} then {}", all(&w));
}
#[test]
fn a_vein_sheds_what_its_gem_sat_in() {
    let mut w = empty();
    let i = w.floor.add_thing(ThingKind::Vein, 9.5, 7.6, 0).id;
    w.player.oil = 5.;
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().is_some_and(|p| p.text.contains("gem out of the rock")), "{:?}", w.prompt);
    step(&mut w, Input { use_: true, ..Default::default() });
    assert!(w.floor.things[i].gone);
    wait(&mut w, 3.);
    assert!(w.player.craft.store.of(Stuff::Gem) >= EDGE_TAKES, "{:?}", w.player.craft.store);
}

// ---------------------------------------------------------------- binding
#[test]
fn a_forge_binds_what_there_is_one_after_another_and_gives_back_the_last() {
    let mut w = empty();
    w.floor.add_thing(ThingKind::Anvil, 9.5, 7.4, 0);
    step(&mut w, Input::default());
    assert!(w.prompt.is_none(), "nothing to bind: {:?}", w.prompt);
    w.lab_store(Stuff::Bone, EDGE_TAKES);
    w.lab_store(Stuff::Stone, EDGE_TAKES + 7);
    let had = kept(&w);
    let on = |w: &World| w.player.gear.bound.edges[0].map(|e| e.stuff);
    for want in [Stuff::Bone, Stuff::Stone, Stuff::Bone] {
        step(&mut w, Input::default());
        assert!(w.prompt.as_ref().unwrap().text.contains(want.row().name), "{:?}", w.prompt);
        step(&mut w, Input { use_: true, ..Default::default() });
        assert_eq!(on(&w), Some(want));
        assert_eq!(kept(&w) + EDGE_TAKES as u32, had, "matter is moved, not made");
    }
    w.equip(Weapon::Pistol);
    step(&mut w, Input::default());
    assert!(w.prompt.is_none(), "a gun has no edge");
}
#[test]
fn coals_bind_a_bare_blade_and_can_still_be_put_out() {
    let mut w = empty();
    at(&mut w, 14.5, 7.6);
    w.lab_store(Stuff::Bone, STORE_HOLDS);
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().unwrap().text.starts_with("Bind"));
    step(&mut w, Input { use_: true, ..Default::default() });
    step(&mut w, Input::default());
    assert!(w.prompt.as_ref().unwrap().text.starts_with("Snuff"), "{:?}", w.prompt);
}
/// Grains of plate left on a guard after three blows with an edge of `s`.
fn plate(s: Option<Stuff>) -> (u32, World) {
    let mut w = empty();
    guard(&mut w, 7.2, true);
    if let Some(s) = s { bind(&mut w, s); }
    for _ in 0..3 { swing(&mut w, 0.); if s.is_none_or(|s| w.player.gear.bound.edges[0].is_none_or(|e| e.stuff != s)) && s.is_some() { break; } }
    (w.mobs[0].body.worn, w)
}
#[test]
fn stone_breaks_plate_and_wood_does_not() {
    let (iron, stone, wood) = (plate(None).0, plate(Some(Stuff::Stone)).0, plate(Some(Stuff::Wood)).0);
    assert!(stone < iron && iron < wood, "stone leaves {stone}, iron {iron}, wood {wood}");
}
#[test]
fn an_edge_wears_and_the_iron_under_it_does_not() {
    let (_, w) = plate(Some(Stuff::Bone));
    let left = |w: &World| w.player.gear.bound.edges[0].map_or(0, |e| e.left);
    assert!(left(&w) < EDGE_TAKES, "bone chips");
    assert_eq!(w.player.gear.dull[0], 0.);
    assert!(left(&w) < left(&plate(Some(Stuff::Stone)).1), "sooner than stone");
    let mut w = w;
    w.mobs.clear();
    to_wall(&mut w);
    for _ in 0..40 { swing(&mut w, 0.); }
    assert!(w.player.gear.bound.edges[0].is_none() && saw(&w, Ev::EdgeGoes));
}
#[test]
fn bone_is_light_and_stone_is_heavy() {
    let ready = |s: Option<Stuff>| { let mut w = empty(); if let Some(s) = s { bind(&mut w, s); } step(&mut w, Input { attack: true, ..Default::default() }); w.player.ready_at };
    assert!(ready(Some(Stuff::Bone)) < ready(None) && ready(None) < ready(Some(Stuff::Stone)));
}
/// A walk to a forge is worth it: whatever is bound, the blade is a good deal better at something, on the soft or on plate.
#[test]
fn every_edge_is_plainly_worth_the_stop() {
    for w in [Weapon::Sword, Weapon::Spear, Weapon::Axe] { for s in Stuff::ALL { if let Some(h) = s.hone() {
        let i = w.info();
        let soft = (i.damage + h.cuts) as f32 / i.damage as f32 * (i.windup + i.recovery) / tuning::arms::between(i.windup, i.recovery, tuning::arms::drawn_back(w), h.heft);
        println!("{w:?} {s:?}: {soft:.2} of the harm in the same time, bites {:.2}, {:.0} blows on the soft", h.bite, EDGE_TAKES as f32 / (EDGE_TAKES as f32 * EDGE_WEAR * h.chips * SOFT).ceil());
        assert!(soft >= 1.15 || h.bite >= 1.25 || h.blunt, "{w:?} {s:?}");
        assert!(soft >= 1., "{w:?} {s:?} is slower for nothing");
    } } }
}
#[test]
fn crystal_cuts_deepest_and_goes_to_pieces_on_iron() {
    let hurt = |s: Option<Stuff>| { let mut w = empty(); guard(&mut w, 7.2, false); w.mobs[0].strip(&[Zone::Held, Zone::Head]); if let Some(s) = s { bind(&mut w, s); } swing(&mut w, 0.); (40 - w.mobs[0].hp, w) };
    let (iron, (gem, w)) = (hurt(None).0, hurt(Some(Stuff::Gem)));
    assert!(gem > iron, "{gem} against {iron}");
    assert!(w.player.gear.bound.edges[0].is_some(), "bone does not break it");
    let mut w = empty();
    bind(&mut w, Stuff::Gem);
    to_wall(&mut w);
    swing(&mut w, 0.);
    assert!(w.player.gear.bound.edges[0].is_none() && saw(&w, Ev::EdgeGoes), "stone does");
    assert!(w.player.craft.store.of(Stuff::Gem) < EDGE_TAKES, "and it is not all to be had back");
}
#[test]
fn a_blade_is_dipped_where_oil_lies_and_burns_once() {
    let mut w = empty();
    w.lab_pour(Stuff::Oil, 9.5, 7.3);
    let oil = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Oil).map(|c| c.deep).sum::<f32>();
    let had = oil(&w);
    swing(&mut w, down(1.2));
    assert_eq!(w.player.gear.bound.coats[0].map(|c| c.stuff), Some(Stuff::Oil));
    assert!(oil(&w) < had - DIP_TAKES * 0.5, "it came out of the pool");
    at(&mut w, 5.5, 5.5);
    w.lab_guard(5.5, 4.3, false);
    (w.mobs[0].hp, w.mobs[0].max_hp) = (40, 40);
    // A dry blow keeps it; a burning one spends it.
    w.lab_blade();
    swing(&mut w, 0.);
    assert!(saw(&w, Ev::Ignite), "fire under him");
    assert!(w.player.gear.bound.coats[0].is_none());
}
#[test]
fn an_oiled_blade_lights_on_a_wall() {
    let mut w = empty();
    bind(&mut w, Stuff::Oil);
    to_wall(&mut w);
    swing(&mut w, 0.);
    assert!(saw(&w, Ev::BladeLit));
}
#[test]
fn bile_eats_his_iron_and_then_yours() {
    let mut w = empty();
    guard(&mut w, 7.2, true);
    bind(&mut w, Stuff::Bile);
    let had = all(&w);
    for _ in 0..COAT_LASTS { swing(&mut w, 0.); }
    let (_, dry) = plate(None);
    assert!(w.mobs[0].body.worn < dry.mobs[0].body.worn, "{} against {}", w.mobs[0].body.worn, dry.mobs[0].body.worn);
    assert!(w.player.gear.dull[0] > dry.player.gear.dull[0]);
    assert!(w.player.gear.bound.coats[0].is_none());
    // Nothing is lost by it; and the first time in a run it pays.
    assert!((all(&w) - had - w.fate.tries() as f32 * gem_core::tuning::fate::PAYS).abs() < 0.05);
    // Bound in something it does not eat, the blade is safe from it.
    let mut w = empty();
    guard(&mut w, 7.2, true);
    bind(&mut w, Stuff::Stone);
    bind(&mut w, Stuff::Bile);
    swing(&mut w, 0.);
    assert_eq!(w.player.gear.dull[0], 0.);
}
#[test]
fn a_wooden_edge_burns_long_and_is_gone() {
    let mut w = empty();
    w.lab_blade();
    let iron = w.player.blade_lit_until - w.time;
    let mut w = empty();
    bind(&mut w, Stuff::Wood);
    w.lab_blade();
    assert!(w.player.blade_lit_until - w.time > iron * 2.);
    wait(&mut w, EDGE_TAKES as f32 * EDGE_BURNS_EVERY as f32 / 60. + 1.);
    let e = w.player.gear.bound.edges[0];
    assert!(e.is_none(), "{e:?}");
}
#[test]
fn every_edge_shows_on_the_blade() {
    for (f, a) in [(Figure::ArmSword, Weapon::Sword), (Figure::ArmSpear, Weapon::Spear), (Figure::ArmAxe, Weapon::Axe)] {
        let mut seen = vec![];
        for s in [None, Some(Stuff::Iron), Some(Stuff::Bone), Some(Stuff::Wood), Some(Stuff::Stone), Some(Stuff::Gem), Some(Stuff::Oil), Some(Stuff::Bile)] {
            let mut w = empty();
            w.equip(a);
            w.lab_gear(0.6, false, false);
            if let Some(s) = s { bind(&mut w, s); }
            let g = &w.player.gear;
            let b = gear::hand(f, Some(a), g, 0);
            if let Some(s) = s.filter(|s| s.hone().is_some() && *s != Stuff::Iron) { let n = b.skin.iter().zip(&plan(f).slots).filter(|(b, p)| b.stuff == s && p.stuff == Stuff::Iron).count(); assert!(n > 60, "{a:?}: {n} places of {s:?}"); }
            let look: Vec<_> = b.skin.iter().map(|s| (s.held, s.rgb)).collect();
            assert!(!seen.contains(&(look.clone(), g.nicked(a))) && seen.iter().all(|o: &(Vec<_>, u32)| o.0 != look && o.1 != g.nicked(a)), "{a:?} with {s:?} looks like another");
            seen.push((look, g.nicked(a)));
        }
    }
}

// ---------------------------------------------------------------- the button
#[test]
fn a_tap_works_it_and_holding_it_turns() {
    let mut w = empty();
    w.player.ether = 50.;
    let held = |w: &mut World, s: f32| { for _ in 0..(s * 60.) as u32 { step(w, Input { power: true, ..Default::default() }); } step(w, Input::default()); };
    held(&mut w, HELD_TURNS + 0.1);
    assert_eq!((w.player.craft.power, w.player.ether), (Power::Draw, 50.));
    held(&mut w, HELD_TURNS + HELD_AGAIN + 0.1);
    assert_eq!(w.player.craft.power, Power::Set);
    assert!(!cast(&mut w, Power::Mend, UP, 0.), "nothing is broken");
    assert_eq!(w.player.ether, 50., "and nothing is paid for it");
    w.player.ether = 1.;
    w.lab_pour(Stuff::Water, 9.5, 7.);
    w.player.craft.power = Power::Set;
    step(&mut w, Input { power: true, pitch: down(1.5), ..Default::default() });
    step(&mut w, Input { pitch: down(1.5), ..Default::default() });
    assert!(ice(&w) == 0 && saw(&w, Ev::Deny));
}

// ---------------------------------------------------------------- Set
#[test]
fn set_freezes_a_pool_and_makes_a_way_over_water() {
    let mut w = empty();
    w.lab_pour(Stuff::Water, 9.5, 6.5);
    assert!(cast(&mut w, Power::Set, UP, down(2.)) && ice(&w) > 5);
    let mut w = empty();
    for x in 8..11 { for y in 4..7 { let i = w.floor.idx(x as f32, y as f32); w.floor.tiles[i] = Tile::Water; } }
    at(&mut w, 9.5, 7.3);
    assert!(cast(&mut w, Power::Set, UP, down(3.)));
    for y in [6.5, 5.5, 4.5] { assert!(!w.wades(9.5, y), "dry feet at {y}"); }
}
#[test]
fn set_puts_out_fire_and_turns_slag_to_stone() {
    let mut w = empty();
    w.lab_light(9.5, 6.5);
    wait(&mut w, 0.5);
    assert!(!w.fires.is_empty() && cast(&mut w, Power::Set, UP, down(2.)));
    wait(&mut w, 0.2);
    assert!(w.fires.is_empty());
    w.lab_pour(Stuff::Slag, 9.5, 6.5);
    assert!(cast(&mut w, Power::Set, UP, down(2.)));
    assert!(!w.pools.cells.iter().any(|c| c.stuff == Stuff::Slag));
    assert!(w.grains.iter().any(|g| g.stuff == Stuff::Stone), "it is crumbs of stone now");
}
#[test]
fn set_makes_his_iron_brittle_and_draw_has_it_off_him() {
    let mut w = empty();
    guard(&mut w, 6.5, true);
    wait(&mut w, 0.1);
    assert!(cast(&mut w, Power::Set, UP, 0.));
    let had = w.mobs[0].body.worn;
    w.player.ether = 50.;
    let sum = all(&w);
    assert!(w.mobs[0].body.skin.iter().any(|s| s.stuff == Stuff::Iron && s.frail > 0));
    assert!(cast(&mut w, Power::Draw, UP, 0.));
    assert!((w.mobs[0].body.worn as f32) < had as f32 * 0.7, "{had} then {}", w.mobs[0].body.worn);
    assert!((all(&w) - sum + Power::Draw.cost()).abs() < 0.05, "{sum} then {}", all(&w));
}
#[test]
fn set_stops_a_fuse() {
    let mut w = empty();
    w.lab_bomb(9.5, 6.5);
    assert!(cast(&mut w, Power::Set, UP, down(2.)));
    wait(&mut w, 1.);
    assert!(!saw(&w, Ev::Boom));
}
/// Nobody is ever shut in: it thaws, and it breaks.
#[test]
fn set_holds_a_door_for_a_while_and_a_blow_frees_it() {
    for blow in [false, true] {
        let mut w = World::lab_door(1, map::Biome::Timber);
        let a = w.player.face;
        look(&mut w, 0.5, a);
        assert!(cast(&mut w, Power::Set, a, 0.));
        let i = (0..w.floor.doors.len()).find(|i| w.iced(*i)).expect("frozen");
        for _ in 0..120 { step(&mut w, Input { mx: a.cos(), my: a.sin(), aim: Some(a), ..Default::default() }); }
        assert!(w.floor.doors[i].open < 0.1, "it holds");
        let rev = |w: &World| w.building.leaves.iter().find(|l| l.door == i).map_or(0, |l| l.body.rev);
        let was = rev(&w);
        if blow { for k in 0..60 { step(&mut w, Input { attack: k == 0, aim: Some(a), ..Default::default() }); } } else { look(&mut w, DOOR_ICED, a); }
        assert!(!w.iced(i), "blow: {blow}");
        assert!(was > 0 && rev(&w) > was, "whoever draws the frost hears that it is gone");
        look(&mut w, 1., a);
        assert!(w.floor.doors[i].open > 0.9 || w.floor.doors[i].broken);
    }
}

// ---------------------------------------------------------------- Draw
#[test]
fn draw_brings_a_weapon_that_was_struck_away() {
    let mut w = empty();
    guard(&mut w, 7.2, true);
    w.mobs[0].hp = 1;
    swing(&mut w, 0.);
    at(&mut w, 9.5, 11.);
    w.player.weapon = Weapon::Sword;
    let Some(l) = w.lost.iter().find(|l| l.suit.is_none()) else { panic!("he dropped it") };
    let (id, far, a) = (l.id, (l.at.0 - 9.5).hypot(l.at.1 - 11.), (l.at.1 - 11.).atan2(l.at.0 - 9.5));
    assert!(far > 2.);
    assert!(cast(&mut w, Power::Draw, a, 0.));
    look(&mut w, 0.65, a + 3.);
    let l = w.lost.iter().find(|l| l.id == id).expect("still a weapon");
    assert!((l.at.0 - 9.5).hypot(l.at.1 - 11.) < 1.5, "{:?}", l.at);
}
#[test]
fn draw_gathers_oil_under_a_guard() {
    let mut w = empty();
    guard(&mut w, 5.5, true);
    w.lab_pour(Stuff::Oil, 11.3, 5.5);
    let oil = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Oil).map(|c| c.deep).sum::<f32>();
    let had = oil(&w);
    assert!(w.pools.at(9.5, 5.5).is_none());
    assert!(cast(&mut w, Power::Draw, UP, 0.));
    assert!(w.pools.at(9.5, 5.5).is_some_and(|p| p.0 == Stuff::Oil));
    assert!((oil(&w) - had).abs() < 0.1, "{had} then {}", oil(&w));
}
#[test]
fn draw_brings_what_anybody_may_pick_up() {
    let mut w = empty();
    let i = w.floor.add_thing(ThingKind::Key, 9.5, 5., 0).id;
    assert!(cast(&mut w, Power::Draw, UP, 0.));
    wait(&mut w, 1.);
    assert!(w.floor.things[i].y > 7.5 && !w.floor.things[i].gone, "at your feet, and still for you to take");
}
#[test]
fn draw_finishes_a_pillar_that_was_cut_into() {
    let mut w = empty();
    let i = w.lab_pillar(9.5, 7.3);
    wait(&mut w, 0.1);
    at(&mut w, 9.5, 11.);
    assert!(!cast(&mut w, Power::Draw, UP, 0.), "it is whole");
    at(&mut w, 9.5, 8.6);
    let mut blows = 0;
    while !saw(&w, Ev::PillarGives) && blows < 40 { w.events.clear(); swing(&mut w, 0.); blows += 1; }
    assert!(blows > 2 && blows < 40, "{blows}");
    let mut w = empty();
    let k = w.lab_pillar(9.5, 7.3);
    assert_eq!(i, k);
    wait(&mut w, 0.1);
    for _ in 0..blows - 1 { swing(&mut w, 0.); }
    at(&mut w, 9.5, 11.);
    assert!(cast(&mut w, Power::Draw, UP, 0.) && saw(&w, Ev::PillarGives), "the last of it, from out of the way");
}
#[test]
fn draw_pulls_a_rat_off_its_feet() {
    let mut w = empty();
    w.lab_beast(MobKind::Rat, 9.5, 5.);
    step(&mut w, Input::default());
    let (x, y) = (w.mobs[0].x, w.mobs[0].y);
    let a = (y - w.player.y).atan2(x - w.player.x);
    assert!(cast(&mut w, Power::Draw, a, 0.), "{} grains", plan(Figure::Rat).slots.len());
    assert!((w.mobs[0].x - w.player.x).hypot(w.mobs[0].y - w.player.y) < 1.6);
}

// ---------------------------------------------------------------- Mend
#[test]
fn mend_makes_an_enemy_whole_and_what_he_is_made_of_was_paid_for() {
    let mut w = empty();
    guard(&mut w, 7.2, false);
    for _ in 0..3 { swing(&mut w, 0.); }
    // Whatever was on its way in has arrived.
    look(&mut w, 2., -UP);
    w.player.ether = w.player.ether.max(50.);
    let (hp, left, sum) = (w.mobs[0].hp, w.mobs[0].body.left, all(&w));
    assert!(hp < 40 && cast(&mut w, Power::Mend, UP, 0.));
    assert!(w.mobs[0].hp == 40 && w.mobs[0].body.left > left);
    assert!((all(&w) - sum).abs() < 0.1, "{sum} then {}", all(&w));
}
#[test]
fn mend_hangs_a_door_again_for_wood() {
    let mut w = World::lab_door(1, map::Biome::Timber);
    let a = w.player.face;
    look(&mut w, 0.3, a);
    let i = (0..w.floor.doors.len()).min_by(|i, j| { let d = |k: usize| { let c = w.floor.doors[k].center(); (c.0 - w.player.x).hypot(c.1 - w.player.y) }; d(*i).total_cmp(&d(*j)) }).unwrap();
    for _ in 0..30 { if w.floor.doors[i].broken { break; } w.player.ready_at = 0.; let c = w.floor.doors[i].center(); let (x, y) = (c.0 - a.cos() * 1.5, c.1 - a.sin() * 1.5); at(&mut w, x, y); for k in 0..60 { step(&mut w, Input { attack: k == 0, aim: Some(a), ..Default::default() }); } }
    assert!(w.floor.doors[i].broken);
    let c = w.floor.doors[i].center();
    at(&mut w, c.0 - a.cos() * 2., c.1 - a.sin() * 2.);
    w.player.craft = Default::default();
    assert!(!cast(&mut w, Power::Mend, a, 0.), "out of nothing");
    for s in [Stuff::Wood, Stuff::Bone, Stuff::Iron] { w.lab_store(s, MEND_TAKES); }
    let had = kept(&w);
    assert!(cast(&mut w, Power::Mend, a, 0.));
    // What the last one was made of lies about, and is still coming in.
    assert!(kept(&w) < had - MEND_TAKES as u32 + 60, "it was paid for");
    look(&mut w, 1.5, a);
    let d = &w.floor.doors[i];
    assert!(!d.broken && d.open < 0.1, "{}", d.open);
    // And it opens like any other.
    at(&mut w, c.0 - a.cos() * 1.1, c.1 - a.sin() * 1.1);
    look(&mut w, 1., a);
    assert!(w.floor.doors[i].open > 0.9);
}
/// Before a cracked wall that is faced with stone.
fn weak_stone() -> World {
    let stone = |w: &World| { let k = &w.building.weak[0]; w.floor.faced((k.y * w.floor.w + k.x) as usize) == Stuff::Stone };
    (1..80).map(World::lab_weak).find(stone).expect("a cracked wall of stone")
}
#[test]
fn mend_closes_a_gap_that_can_be_opened_again() {
    let mut w = weak_stone();
    let a = w.player.face;
    let k = *w.building.weak.iter().min_by(|p, q| { let d = |k: &building::Weak| (k.x as f32 + 0.5 - w.player.x).hypot(k.y as f32 + 0.5 - w.player.y); d(p).total_cmp(&d(q)) }).unwrap();
    let (kx, ky) = (k.x as f32 + 0.5, k.y as f32 + 0.5);
    let open = |w: &World| w.floor.tile(kx, ky).open();
    let break_in = |w: &mut World| { for _ in 0..40 { if open(w) { break; } at(w, kx - a.cos() * 1.1, ky - a.sin() * 1.1); for j in 0..60 { step(w, Input { attack: j == 0, aim: Some(a), ..Default::default() }); } } };
    let reach = w.floor.reachable(false).iter().filter(|r| **r).count();
    break_in(&mut w);
    assert!(open(&w));
    at(&mut w, kx - a.cos() * 1.8, ky - a.sin() * 1.8);
    w.lab_store(Stuff::Stone, STORE_HOLDS);
    let n = w.floor.opened.len();
    assert!(cast(&mut w, Power::Mend, a, 0.), "{}", w.notice);
    assert!(!open(&w) && w.floor.opened.len() > n, "whoever draws it hears of it");
    assert!(w.floor.reachable(false).iter().filter(|r| **r).count() >= reach, "nothing is cut off by it");
    look(&mut w, 0.5, a);
    break_in(&mut w);
    assert!(open(&w), "as cracked as it was");
}
#[test]
fn mend_stops_a_cask_and_holds_up_a_roof() {
    // By hand: a whole swing takes longer than a roof.
    let mut w2 = empty();
    let i = w2.lab_pillar(9.5, 7.3);
    wait(&mut w2, 0.1);
    let asked = |w: &World| w.prop(i).map_or(0., |p| p.strain);
    'cut: for _ in 0..40 { for k in 0..80 { step(&mut w2, Input { attack: k == 0, ..Default::default() }); if asked(&w2) > 0.5 { break 'cut; } } }
    assert!(asked(&w2) > 0.5 && !w2.floor.things[i].gone, "nearly through");
    w2.lab_store(Stuff::Stone, STORE_HOLDS);
    assert!(cast(&mut w2, Power::Mend, UP, 0.), "{}", w2.notice);
    wait(&mut w2, 3.);
    assert!(!w2.floor.things[i].gone && !saw(&w2, Ev::RoofFall) && asked(&w2) < 0.3 && w2.building.frames.iter().all(|f| f.still));

    let mut w = empty();
    at(&mut w, lab::OIL.0, lab::OIL.1 + 1.2);
    let a = Input { attack: true, pitch: -0.3, ..Default::default() };
    step(&mut w, a);
    look(&mut w, 1., UP);
    let holed = |w: &World| w.props.iter().any(|p| p.hole != (0., 0.));
    assert!(holed(&w));
    for s in [Stuff::Wood, Stuff::Iron] { w.lab_store(s, STORE_HOLDS); }
    let left = |w: &World| w.props.iter().find(|p| p.holds.is_some()).unwrap().left;
    let had = left(&w);
    assert!(had > 0. && cast(&mut w, Power::Mend, UP, 0.) && !holed(&w));
    // It ran for as long as the button was down.
    assert!(left(&w) <= had && had - left(&w) < 0.5, "what ran out of it is out: {had} then {}", left(&w));
    let had = left(&w);
    wait(&mut w, 1.);
    assert!((left(&w) - had).abs() < 0.1, "and no more does");
}
#[test]
fn mend_puts_plates_back_on_you_for_iron() {
    let mut w = empty();
    w.lab_gear(0., true, false);
    let whole = w.player.gear.armour();
    assert!(whole > 0.99);
    // His blow, from in front.
    w.lab_guard(9.5, 7.5, false);
    for _ in 0..3 {
        let m = w.mobs.last_mut().unwrap();
        (m.x, m.y, m.face) = (9.5, w.player.y - 1., -UP);
        m.set(Mode::Windup);
        for _ in 0..90 { step(&mut w, Input::default()); if saw(&w, Ev::Plated) { break; } }
    }
    w.mobs.clear();
    // A blow from that side cracks the lantern as well, and Mend sees to that before the plates.
    w.player.gear.cracked = false;
    let left = w.player.gear.armour();
    assert!(left < whole);
    w.player.craft = Default::default();
    w.lab_store(Stuff::Iron, MEND_TAKES);
    let had = w.player.gear.worth();
    assert!(cast(&mut w, Power::Mend, UP, 0.), "{}", w.notice);
    assert!(w.player.gear.armour() > left && (w.player.gear.worth() - had).abs() < 0.01, "iron, and no ether in it");
}

// ---------------------------------------------------------------- no way to get rich, and saves
/// The same for somebody who is cut, made whole and cut again. What Mend grew back is owed before any more of it is kept, so there is never
/// more of a stuff than was out of him at one time. What is gone out of his hands stays gone, and is had once. What chips out of the
/// player's own blade is iron like any other: four grains with each nick, and no more than that comes on top.
#[test]
fn wounding_and_mending_an_enemy_fills_no_store() {
    let mut w = empty();
    guard(&mut w, 7.2, false);
    let out = |w: &World, of: Stuff, hand: bool| {
        let m = &w.mobs[0];
        m.body.skin.iter().zip(&plan(m.figure()).slots).filter(|(s, k)| !s.held && k.stuff == of && (k.zone == Zone::Held) == hand).count() as u32
    };
    let mut most = [0; Stuff::ALL.len()];
    let (mut had, mut chips) = (0, 0);
    for _ in 0..5 {
        // Every blow throws him back a little.
        (w.mobs[0].hp, w.mobs[0].max_hp, w.mobs[0].x, w.mobs[0].y) = (40, 40, 9.5, 7.2);
        swing(&mut w, 0.);
        for _ in 0..150 { w.mobs[0].set(Mode::Stagger); w.mobs[0].timer = 9.; step(&mut w, Input::default()); }
        // `cast` forgets what has been heard, so every nick is counted once.
        chips += 4 * w.events.iter().filter(|e| e.kind == Ev::Nick).count() as u32;
        for s in Stuff::ALL {
            let most = &mut most[s as usize];
            *most = (*most).max(out(&w, s, false));
            let (has, may) = (w.player.craft.store.of(s) as u32, *most + out(&w, s, true) + if s == Stuff::Iron { chips } else { 0 });
            assert!(has <= may, "{s:?}: {has} are kept, and {may} were out of him and off the blade at most");
        }
        had = had.max(kept(&w));
        assert!(cast(&mut w, Power::Mend, UP, 0.), "{} {:?} {}", w.notice, (w.mobs[0].x, w.mobs[0].y, w.mobs[0].hp), w.player.ether);
    }
    assert!(had > 20);
}
/// Over and over, with everything that comes loose taken in: there is less of it each time, in the store and in the purse.
#[test]
fn breaking_and_mending_never_pays() {
    let mut crates = empty();
    at(&mut crates, 6.5, 8.2);
    let mut weak = weak_stone();
    let a = weak.player.face;
    let d = nav::ray(&weak.floor, weak.player.x, weak.player.y, a, 9.);
    let (x, y) = (weak.player.x + a.cos() * (d - 0.8), weak.player.y + a.sin() * (d - 0.8));
    at(&mut weak, x, y);
    // Only the wall is broken here. A wide cut opens a barrel beside it as well: what runs out may pay for a first meeting, and
    // what is left of the barrel lies where the wall has to go up again.
    for t in weak.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Barrel && (t.x - x).hypot(t.y - y) < 3.) { t.gone = true; }
    for (mut w, a, pitch, s) in [(crates, -UP, -0.5, Stuff::Wood), (weak, a, 0., Stuff::Stone)] {
        w.lab_store(s, 400);
        w.player.ether = 90.;
        let (mut had, mut sum, mut mended) = (400, all(&w), 0);
        let mut ledger = w.lab_ledger(s);
        for _ in 0..6 {
            for _ in 0..if s == Stuff::Wood { 1 } else { 12 } { for k in 0..60 { step(&mut w, Input { attack: k == 0, aim: Some(a), pitch, ..Default::default() }); } }
            // From a little way off, or it is in the way of itself.
            if s == Stuff::Stone { let (x, y) = (w.player.x, w.player.y); at(&mut w, x - a.cos(), y - a.sin()); look(&mut w, 3., a); }
            look(&mut w, 3., a);
            let before = w.player.craft.store.of(s);
            assert!(mended == 0 || before <= had, "{s:?}: {had} then {before}");
            // Enough for the next one, or it is refused, and what is broken after that was never mended.
            let more = 200u16.saturating_sub(before);
            w.lab_store(s, more);
            (ledger, sum) = (ledger + more as i64, sum + 90. - w.player.ether);
            w.player.ether = 90.;
            w.player.craft.power = Power::Mend;
            for power in [true, true, false] { step(&mut w, Input { power, aim: Some(a), pitch, ..Default::default() }); }
            if saw(&w, Ev::Worked) { mended += 1; }
            if s == Stuff::Stone { at(&mut w, x, y); }
            w.events.clear();
            had = before + more;
            // What is gone from a wall is not in the ledger.
            assert!(s == Stuff::Stone || w.lab_ledger(s) <= ledger, "{s:?}: {ledger} then {}, made of nothing", w.lab_ledger(s));
            ledger = w.lab_ledger(s);
            assert!(all(&w) <= sum + 0.01, "{sum} then {}", all(&w));
            sum = all(&w);
        }
        assert_eq!(mended, 6, "{s:?}");
    }
}
#[test]
fn a_save_keeps_the_store_and_the_edge_and_an_old_one_still_loads() {
    let mut w = World::new(11, Delver::Vagrant);
    w.lab_store(Stuff::Bone, 321);
    w.lab_store(Stuff::Gem, 12);
    w.lab_edge(Stuff::Stone);
    w.lab_edge(Stuff::Oil);
    w.player.craft.power = Power::Mend;
    // The next floor writes the next save.
    w.player.gems = 99;
    let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs).unwrap().clone();
    let o = s.out();
    at(&mut w, s.x + o.0 * 0.8, s.y + o.1 * 0.8);
    w.mobs.clear();
    let a = (-o.1).atan2(-o.0);
    for _ in 0..5 { step(&mut w, Input { aim: Some(a), ..Default::default() }); }
    step(&mut w, Input { use_: true, aim: Some(a), ..Default::default() });
    assert_eq!(w.depth, 2, "{:?}", w.prompt);
    let r = World::resume(w.checkpoint()).expect("a save");
    assert_eq!((&r.player.craft.store, r.player.craft.power, &r.player.gear.bound), (&w.player.craft.store, Power::Mend, &w.player.gear.bound));
    let old: String = w.checkpoint().split(' ').filter(|p| !["edges=", "coats=", "store=", "power="].iter().any(|k| p.starts_with(k))).collect::<Vec<_>>().join(" ");
    let r = World::resume(&old).expect("an old save");
    assert_eq!((r.player.craft.store.all().count(), &r.player.gear.bound), (0, &Bound::default()));
    let odd = w.checkpoint().replace("store=", "store=Bone:99999,Cheese:4,Flesh:9,").replace("edges=", "edges=0:Cheese:3,9:Bone:4,3:Bone:9,");
    let r = World::resume(&odd).expect("a strange one");
    assert!(r.player.craft.store.all().all(|k| k.1 <= STORE_HOLDS && k.0.hone().is_some()));
}
/// What hunts you is held up by a frozen door, and not for as long as the ice would last.
#[test]
fn the_warden_breaks_the_ice() {
    let mut w = World::lab_door(1, map::Biome::Timber);
    let a = w.player.face;
    look(&mut w, 0.5, a);
    // Every other way is barred: he goes round if he can.
    let c = (w.player.x + a.cos() * 2., w.player.y + a.sin() * 2.);
    for d in &mut w.floor.doors { let e = d.center(); d.barred = d.kind == map::DoorKind::Door && (e.0 - c.0).hypot(e.1 - c.1) > 1.5; }
    assert!(cast(&mut w, Power::Set, a, 0.));
    let i = (0..w.floor.doors.len()).find(|i| w.iced(*i)).expect("frozen");
    let c = w.floor.doors[i].center();
    w.lab_beast(MobKind::Warden, c.0 + a.cos() * 1.6, c.1 + a.sin() * 1.6);
    let from = w.time;
    while w.iced(i) && w.time - from < DOOR_ICED { for m in &mut w.mobs { if m.mode != Mode::Chase { m.set(Mode::Chase); } (m.timer, m.tx, m.ty) = (60., w.player.x, w.player.y); } step(&mut w, Input { aim: Some(a), ..Default::default() }); }
    let held = w.time - from;
    assert!((1.0..DOOR_ICED - 3.).contains(&held), "{held}");
}
#[test]
fn draw_calls_in_what_lies_about_and_mend_rights_what_you_carry() {
    let mut w = empty();
    guard(&mut w, 7.2, false);
    w.mobs[0].hp = 1;
    swing(&mut w, 0.);
    // Turned away, nothing comes by itself.
    look(&mut w, 1.5, -UP);
    let had = w.player.ether;
    w.player.ether = 50. + had;
    assert!(cast(&mut w, Power::Draw, UP, down(3.8)));
    look(&mut w, 2., -UP);
    assert!(w.player.ether > 50. + had - Power::Draw.cost() + 1., "{had} then {}", w.player.ether);

    let mut w = empty();
    w.lab_gear(0.8, false, true);
    assert!(cast(&mut w, Power::Mend, UP, 0.) && !w.player.gear.cracked);
    assert!(!cast(&mut w, Power::Mend, UP, 0.), "an edge is iron, and there is none");
    w.lab_store(Stuff::Iron, EDGE_TAKES);
    assert!(cast(&mut w, Power::Mend, UP, 0.) && w.player.gear.dull[0] == 0.);
}

// ---------------------------------------------------------------- foreseen
/// Everything a power may touch, as far as anybody outside can see it: rime on somebody too, and how long they still reel.
fn state(w: &World) -> String {
    let bodies = |b: &ether::Body| (b.rev, b.left, b.worn, b.hot, b.skin.iter().map(|s| s.frail as u32).sum::<u32>());
    format!("{:?}", (
        w.growth.cells.iter().map(|c| (c.at, c.deep)).collect::<Vec<_>>(),
        (w.pools.rev, w.building.rev, w.grains.iter().filter(|g| g.mind == ether::Mind::Reel).count()),
        w.fires.iter().map(|f| f.fuel).collect::<Vec<_>>(), w.floor.things.iter().map(|t| (t.on, t.gone)).collect::<Vec<_>>(), w.floor.doors.iter().map(|d| (d.broken, d.open > 0.)).collect::<Vec<_>>(),
        w.lost.iter().map(|l| (l.at.0, l.v.0, l.v.2)).collect::<Vec<_>>(), w.mobs.iter().map(|m| (m.x, m.y, m.hp, m.mode as u8, m.timer, bodies(&m.body))).collect::<Vec<_>>(), w.props.iter().map(|p| bodies(&p.body)).collect::<Vec<_>>(),
        (0..w.floor.doors.len()).map(|i| w.iced(i)).collect::<Vec<_>>(), w.player.gear.cracked, w.player.gear.dull, w.player.gear.plates.as_ref().map(|p| p.1.worn),
    ))
}
/// Whatever stands on a floor and wherever the player looks: a power that was foreseen does something and is paid for, and one
/// that was not changes nothing and costs nothing.
#[test]
fn what_is_foreseen_and_what_is_done_cannot_disagree() {
    let (mut yes, mut no, mut drawn) = ([0; 3], [0; 3], 0);
    for seed in gem_asked::seeds(40) {
        let mut w = World::new(seed, Delver::ALL[0]);
        for _ in 0..240 { step(&mut w, Input::default()); }
        w.phase = Phase::Play;
        w.lab_gear(if seed % 3 == 0 { 0.5 } else { 0. }, seed % 4 == 1, seed % 5 == 0);
        if seed % 2 == 0 { for s in Stuff::ALL { w.lab_store(s, 300); } }
        let mut rng = rng::Rng::named(seed, "foresight");
        let places: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| !t.gone).map(|t| (t.x, t.y)).chain(w.mobs.iter().map(|m| (m.x, m.y))).chain(w.floor.doors.iter().map(|d| d.center())).collect();
        for _ in 0..12 {
            let (x, y) = places[rng.int(0, places.len() as i32 - 1) as usize];
            let (a, d) = (rng.between(0., std::f32::consts::TAU), rng.between(1.2, 4.));
            let (px, py) = (x + a.cos() * d, y + a.sin() * d);
            if !w.floor.tile(px, py).open() || !nav::clear(&w.floor, px, py, x, y, false) { continue; }
            let mut w = w.clone();
            at(&mut w, px, py);
            if rng.chance(0.3) { w.lab_pour([Stuff::Oil, Stuff::Water, Stuff::Slag][rng.int(0, 2) as usize], x, y); }
            if rng.chance(0.2) { w.lab_light(x, y); }
            let i = Input { aim: Some((y - py).atan2(x - px)), pitch: if rng.chance(0.5) { down(d) } else { 0. }, attack: rng.chance(0.4), ..Default::default() };
            for k in 0..30 { step(&mut w, Input { attack: i.attack && k == 0, ..i }); }
            for p in Power::ALL {
                let mut w = w.clone();
                (w.player.craft.power, w.player.ether) = (p, 60.);
                let (was, said) = (state(&w), w.foresee());
                assert_eq!(state(&w), was);
                let done = w.lab_work();
                assert_eq!((done, w.player.ether < 60.), (said.is_ok(), said.is_ok()), "seed {seed} {p:?}: {said:?}");
                // What Draw calls of small things only sets out in the steps after.
                let same = state(&w) == was;
                if same && done && p == Power::Draw { for _ in 0..10 { step(&mut w, i); } assert_ne!(state(&w), was); drawn += 1; } else { assert_eq!(same, !done, "seed {seed} {p:?}: {said:?}"); }
                if done { yes[p as usize] += 1; } else { no[p as usize] += 1; }
            }
        }
    }
    println!("found {yes:?}, found nothing {no:?}, small things drawn {drawn}");
    if gem_asked::all("how many there are of all the seeds") { assert!(yes.iter().chain(&no).all(|n| *n > 5), "{yes:?} {no:?}"); }
}
/// It is asked five times a second on whatever the player has made of the floor.
#[test]
fn foresight_is_cheap() {
    if !gem_asked::clock() { return; }
    let mut w = empty();
    for k in 0..6 { w.lab_pour(Stuff::Water, 6.5 + k as f32, 6.5); }
    guard(&mut w, 5., true);
    look(&mut w, 0.5, UP);
    // And with far more lying about than anybody leaves: the most cells there may be, and thousands of grains nobody can take.
    let mut full = w.clone();
    for k in 0..240 { full.lab_pour(Stuff::Water, 2.5 + (k % 16) as f32, 2.5 + (k / 16 % 10) as f32); }
    let mut g = full.grain_for_tools(Stuff::Ash);
    for k in 0..6000 { (g.x, g.y, g.h) = (3. + (k % 13) as f32, 3. + (k % 7) as f32, 0.02); full.grains.push(g); }
    for mut w in [w, full] { for p in Power::ALL { for pitch in [0., down(2.)] {
        w.player.craft.power = p;
        step(&mut w, Input { pitch, ..Default::default() });
        // The quickest of many, so a busy machine does not count against it.
        let us = (0..200).map(|_| { let t = std::time::Instant::now(); std::hint::black_box(w.foresee().is_ok()); t.elapsed().as_secs_f32() * 1e6 }).fold(f32::MAX, f32::min);
        println!("{p:?} at {pitch:.2}: {us:.1} us over {} cells, {} grains: {:?}", w.pools.cells.len(), w.grains.len(), w.foresee());
        assert!(us < 1000., "{p:?} takes {us} us");
    } } }
}

// ---------------------------------------------------------------- the bench
fn can(w: &World, k: Work) -> Option<Result<(), String>> { w.bench()?.jobs.into_iter().find(|j| j.work == k).map(|j| j.can) }
#[test]
fn a_named_stuff_is_bound_and_only_where_and_when_it_can_be() {
    let mut w = empty();
    (w.player.weapon, w.player.weapons) = (Weapon::Sword, vec![Weapon::Sword, Weapon::Pistol]);
    for s in [Stuff::Bone, Stuff::Stone, Stuff::Gem] { w.lab_store(s, 250); }
    w.lab_store(Stuff::Wood, 120);
    step(&mut w, Input::default());
    assert!(w.bench().is_none() && w.work_bench(Work::Bind(Stuff::Gem)).is_err(), "there is no place for it here");
    w.floor.add_thing(ThingKind::Anvil, 9.5, 7.4, 0);
    step(&mut w, Input::default());
    // Everything an edge can be made of is on the list, and what is missing is said.
    let b = w.bench_asks().expect("three to choose from");
    assert_eq!(b.jobs.len(), Stuff::ALL.iter().filter(|s| s.hone().is_some()).count());
    assert!(can(&w, Work::Bind(Stuff::Wood)).unwrap().unwrap_err().contains("80 short"));
    let before = w.player.craft.store.clone();
    assert!(w.work_bench(Work::Bind(Stuff::Wood)).is_err() && w.player.craft.store == before);
    assert!(w.work_bench(Work::Snuff).is_err(), "an anvil has no coals");
    w.events.clear();
    w.work_bench(Work::Bind(Stuff::Gem)).unwrap();
    let on = |w: &World| w.player.gear.bound.edges[0].map(|e| (e.stuff, e.left));
    assert!(saw(&w, Ev::Bound) && on(&w) == Some((Stuff::Gem, EDGE_TAKES)) && w.player.craft.store.of(Stuff::Gem) == 50);
    assert!(can(&w, Work::Bind(Stuff::Gem)).unwrap().is_err(), "it is on already");
    // The old one comes back whole.
    w.work_bench(Work::Bind(Stuff::Stone)).unwrap();
    assert_eq!((on(&w), w.player.craft.store.of(Stuff::Gem), w.player.craft.store.of(Stuff::Stone)), (Some((Stuff::Stone, EDGE_TAKES)), 250, 50));
    w.equip(Weapon::Pistol);
    assert!(w.bench_asks().is_none() && w.work_bench(Work::Bind(Stuff::Bone)).is_err(), "a gun has no edge");
    w.audit().unwrap();
}
#[test]
fn use_asks_only_when_there_is_something_to_choose() {
    let mut w = empty();
    let i = w.floor.add_thing(ThingKind::Anvil, 9.5, 7.4, 0).id;
    step(&mut w, Input::default());
    assert!(w.prompt.is_none() && w.bench().is_none(), "nothing has been gathered");
    // Not enough yet: it says so, and the list says what is missing.
    w.lab_store(Stuff::Wood, 20);
    step(&mut w, Input::default());
    assert!(w.prompt.is_some() && w.bench_asks().is_some());
    step(&mut w, Input { use_: true, ..Default::default() });
    assert!(w.player.gear.bound.edges[0].is_none() && w.notice.contains("200"), "{}", w.notice);
    // One thing, on a bare blade: Use does it.
    w.lab_store(Stuff::Bone, 200);
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_none());
    step(&mut w, Input { use_: true, ..Default::default() });
    assert_eq!(w.player.gear.bound.edges[0].map(|e| e.stuff), Some(Stuff::Bone));
    // The same over another edge would lose that, so it asks.
    w.lab_store(Stuff::Stone, 200);
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_some());
    // Coals: a gone edge and a bare blade are two things to do.
    w.floor.things[i].gone = true;
    let c = w.floor.add_thing(ThingKind::Brazier, 9.5, 7.4, 0).id;
    w.floor.things[c].on = true;
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_none(), "with an edge on, coals are put out as ever");
    w.lab_gear(0.8, false, false);
    w.player.ether = 90.;
    step(&mut w, Input::default());
    let b = w.bench_asks().expect("mend, or bind");
    let mend = b.jobs[0].work;
    assert!(matches!(mend, Work::Mend { takes, .. } if takes > 0));
    w.work_bench(mend).unwrap();
    assert!(w.player.gear.dull[0] == 0. && w.player.ether < 90. && can(&w, mend).is_none());
    // A bare blade can be held in them, so there are two things to do: Use asks, and does not put them out.
    let b = w.bench_asks().expect("hold it in, or put them out");
    assert!(can(&w, Work::Glow) == Some(Ok(())) && b.jobs.last().is_some_and(|j| j.work == Work::Snuff && j.can.is_ok()));
    w.lab_edge(Stuff::Bone);
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_none() && can(&w, Work::Glow).unwrap().is_err() && w.prompt.as_ref().unwrap().text.starts_with("Snuff"), "with an edge on Use does it");
    w.player.gear.bound.edges[0] = None;
    step(&mut w, Input::default());
    w.work_bench(Work::Snuff).unwrap();
    assert!(!w.floor.things[c].on && w.bench().is_none());
}

/// Where walls are of brick there is as much to work with as where they are of stone, and what there is of both goes together.
#[test]
fn brick_is_gathered_and_serves_where_stone_does() {
    let got = |b: map::Biome| {
        let mut w = World::lab_walls(5, b, 1);
        (w.player.craft, w.mobs) = (Default::default(), vec![]);
        w.equip(Weapon::Axe);
        let a = w.player.face;
        // What falls out pushes whoever hews back, past where an axe still reaches the wall: they step up to it again.
        for k in 0..2400 { let mx = if w.player.x < 5.5 { 1. } else { 0. }; step(&mut w, Input { attack: k % 60 == 0, aim: Some(a), mx, my: if k % 60 == 30 { -1. } else { 0. }, ..Default::default() }); }
        w.audit().unwrap();
        (w.player.craft.store.of(Stuff::Brick), w.player.craft.store.of(Stuff::Stone))
    };
    let (brick, stone) = (got(map::Biome::Cistern), got(map::Biome::Stone));
    println!("brick wall {brick:?}, stone wall {stone:?}");
    assert!(brick.0 + brick.1 >= stone.0 + stone.1 && brick.0 > 100, "{brick:?} {stone:?}");

    let mut w = empty();
    (w.player.weapon, w.player.weapons) = (Weapon::Sword, vec![Weapon::Sword]);
    w.floor.add_thing(ThingKind::Anvil, 9.5, 7.4, 0);
    w.lab_store(Stuff::Stone, 150);
    step(&mut w, Input::default());
    assert!(w.work_bench(Work::Bind(Stuff::Brick)).is_err(), "there is no brick in it");
    w.lab_store(Stuff::Brick, 60);
    assert!(w.work_bench(Work::Bind(Stuff::Stone)).is_err(), "brick is not as good as stone");
    w.work_bench(Work::Bind(Stuff::Brick)).unwrap();
    let on = |w: &World| w.player.gear.bound.edges[0].map(|e| (e.stuff, e.left));
    assert_eq!((on(&w), w.player.craft.store.of(Stuff::Brick), w.player.craft.store.of(Stuff::Stone)), (Some((Stuff::Brick, EDGE_TAKES)), 0, 10));
    let (b, s) = (Stuff::Brick.hone().unwrap(), Stuff::Stone.hone().unwrap());
    assert!(b.blunt && b.cuts == s.cuts && b.chips > s.chips && b.heft < s.heft);
    w.audit().unwrap();
}
