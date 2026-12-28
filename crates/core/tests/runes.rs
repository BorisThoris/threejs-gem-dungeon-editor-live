//! What one gem buys and what happens between the two strokes of a staff.

use gem_core::map::{Floor, MobKind, OPAQUE, SOLID, Tile};
use gem_core::powers::{Carrier, Facet, Spell, Verb};
use gem_core::tuning::runes::{BITE, CHEW, FOLLOWS, GATHERS};
use gem_core::*;
use gem_matter::{Stuff, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
fn bay() -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py, w.player.face) = (9.5, 8.5, 9.5, 8.5, UP);
    if !w.player.weapons.contains(&Weapon::Staff) { w.player.weapons.push(Weapon::Staff); }
    (w.player.weapon, w.player.ether, w.player.gems, w.player.lamp_up) = (Weapon::Staff, 50., w.toll + 2, false);
    w
}
fn step(w: &mut World, n: u8) {
    w.events.clear();
    w.step(&Input { aim: Some(UP), bench: n, ..Default::default() });
    w.audit().unwrap();
}
fn wait(w: &mut World, n: u8) { for _ in 0..n { step(w, 0); } }
fn guard(w: &mut World) {
    w.lab_guard(9.5, 6.5, true);
    let g = w.mobs.last_mut().unwrap();
    g.body = gem_core::ether::Body::whole(g.figure());
    (g.hp, g.max_hp) = (40, 40);
    g.set(Mode::Stagger);
    g.timer = 40.;
    wait(w, 5);
}
fn use_staff(w: &mut World) {
    w.step(&Input { attack: true, aim: Some(UP), ..Default::default() });
    let mut began = false;
    for _ in 0..90 {
        if began && w.player.gathering().is_none() { return; }
        began |= w.player.gathering().is_some();
        step(w, 0);
    }
    panic!("the staff never let go: {}", w.notice);
}
/// Casts, and waits until the staff has let go of all that it will. Says whether anything worked, and leaves in `events` all that was told.
fn cast(w: &mut World) -> bool {
    let began = w.cast_spell();
    let mut told = std::mem::take(&mut w.events);
    while w.player.gathering().is_some() {
        w.step(&Input { aim: Some(w.player.face), pitch: w.save_look(), ..Default::default() });
        told.append(&mut w.events);
    }
    w.events = told;
    began && w.events.iter().any(|e| e.kind == Ev::Worked)
}
#[test]
fn one_bite_costs_one_whole_gem_and_survives_being_put_away() {
    let mut w = World::new(44, Delver::ALL[0]);
    w.player.gems = w.toll + 2;
    let (had, taken, spent) = (w.player.gems, w.stats.taken, w.stats.spent);
    w.player.ether = 18.;
    step(&mut w, 6);
    assert!(w.biting());
    wait(&mut w, CHEW - 2);
    assert_eq!((w.player.gems, w.player.ether), (had, 18.));
    let mut copy = World::save_unpack(&w.save_pack()).0.expect("a bite can be put away");
    for now in [&mut w, &mut copy] {
        step(now, 0);
        assert_eq!((now.player.gems, now.player.ether, now.stats.taken, now.stats.spent), (had - 1, 18. + BITE, taken, spent + 1));
        wait(now, CHEW);
        assert_eq!(now.player.gems, had - 1);
    }
    assert_eq!(w.save_differs(&copy), None);
}
#[test]
fn the_purse_gives_the_life_before_a_second_spell_can_spend_it() {
    let mut w = bay();
    w.player.lives = w.player.max_lives - 1;
    w.player.ether = 65.;
    assert!(w.bite_line().contains("one life back"));
    step(&mut w, 6);
    wait(&mut w, CHEW);
    assert_eq!((w.player.lives, w.player.ether), (w.player.max_lives, 15.));
}
#[test]
fn spare_ether_and_stair_money_each_ask_before_they_are_lost() {
    for waste in [true, false] {
        let mut w = bay();
        w.toll = 5;
        let gems = if waste { 6 } else { 5 };
        let ether = if waste { 65. } else { 18. };
        (w.player.gems, w.player.ether) = (gems, ether);
        assert!(w.bite_line().contains(if waste { "15 wasted" } else { "Stair wants 5" }));
        step(&mut w, 6);
        wait(&mut w, CHEW);
        assert!(w.bite_pending());
        assert_eq!((w.player.gems, w.player.ether), (gems, ether));
        step(&mut w, 7);
        wait(&mut w, CHEW);
        assert_eq!((w.player.gems, w.player.ether), (gems - 1, (ether + BITE).min(100.)));
        w.way_on().unwrap();
    }
}
#[test]
fn a_shove_a_second_press_or_a_change_of_terms_stops_the_bite() {
    for cancel in 0..4 {
        let mut w = bay();
        let gems = w.player.gems;
        w.player.ether = 9.;
        step(&mut w, 6);
        match cancel {
            0 => step(&mut w, 6),
            1 => w.step(&Input { kick: true, ..Default::default() }),
            2 => w.player.ether = 70.,
            _ => w.player.gems -= 1,
        }
        wait(&mut w, CHEW);
        assert_eq!((w.player.gems, w.player.ether), (gems - i32::from(cancel == 3), if cancel == 2 { 70. } else { 9. }));
        assert!(!w.biting());
    }
}
#[test]
fn loose_gem_is_not_money_and_a_full_purse_refuses_a_bite() {
    let mut w = bay();
    w.lab_store(Stuff::Gem, 400);
    w.player.gems = 0;
    step(&mut w, 6);
    assert!(!w.biting());
    (w.player.gems, w.player.ether) = (10, 100.);
    step(&mut w, 6);
    assert!(!w.biting() && !w.bite_pending());
    assert_eq!(w.player.craft.store.of(Stuff::Gem), 400);
}
#[test]
fn the_second_stroke_finds_the_iron_the_first_made_brittle() {
    let mut w = bay();
    guard(&mut w);
    let mut back = w.clone();
    step(&mut back, 9);
    assert_eq!(back.player.craft.spell.first, Verb::Draw);
    let had = w.mobs[0].body.worn;
    assert!(had > 0);
    use_staff(&mut w);
    assert!(w.mobs[0].body.worn < had);
    assert_eq!(w.player.ether, 24.);
    use_staff(&mut back);
    assert_eq!(back.player.ether, 50., "no loose iron yet");
    assert_eq!(back.mobs[0].body.worn, had);
}
#[test]
fn the_second_stroke_comes_after_the_first_and_finds_what_it_made() {
    let mut w = bay();
    guard(&mut w);
    let had = w.mobs[0].body.worn;
    assert!(w.cast_spell(), "{}", w.notice);
    let mut told = vec![];
    for n in 1..=GATHERS + FOLLOWS {
        step(&mut w, 0);
        told.extend(w.events.iter().filter(|e| e.kind == Ev::Worked).map(|e| (n, e.n)));
        // Between the two the iron is brittle and still on. A run put away there goes on where it was.
        if n == GATHERS {
            assert_eq!((w.player.ether, w.mobs[0].body.worn), (32., had));
            let back = World::save_unpack(&w.save_pack()).0.expect("a staff that gathers can be put away");
            assert_eq!(w.save_differs(&back), None);
            w = back;
        } else if n < GATHERS { assert_eq!(w.player.ether, 50.); }
    }
    assert_eq!(told, [(GATHERS, 0.), (GATHERS + FOLLOWS, 1.)]);
    assert!(w.mobs[0].body.worn < had && w.player.gathering().is_none());
    assert_eq!(w.player.ether, 24.);
}
#[test]
fn a_blow_breaks_off_a_gathering_spell_and_costs_nothing() {
    let mut w = bay();
    (w.player.y, w.player.py, w.player.safe_until) = (8.6, 8.6, 0.);
    w.lab_guard(9.5, 7.35, true);
    let g = w.mobs.last_mut().unwrap();
    g.body = gem_core::ether::Body::whole(g.figure());
    g.face = -UP;
    g.set(Mode::Windup);
    // When the blow lands does not hang on the staff, so the spell can be begun shortly before it.
    let early = GATHERS as usize / 2;
    let mut past = vec![w.clone()];
    while w.player.act != Act::Hurt {
        assert!(past.len() < 240, "the guard does not strike");
        step(&mut w, 0);
        past.push(w.clone());
    }
    let mut cast = past.swap_remove(past.len() - 1 - early);
    assert!(cast.cast_spell(), "{}", cast.notice);
    let mut told = vec![];
    for _ in 0..early + GATHERS as usize {
        let gathered = cast.player.gathering().is_some();
        step(&mut cast, 0);
        told.extend(cast.events.iter().filter(|e| matches!(e.kind, Ev::Worked | Ev::Deny)).map(|e| (e.kind, e.n)));
        if gathered && cast.player.gathering().is_none() {
            assert_eq!((cast.player.act, cast.player.ether), (Act::Hurt, w.player.ether));
        }
    }
    assert_eq!(told, [(Ev::Deny, 0.)]);

    let mut w = bay();
    guard(&mut w);
    assert!(w.cast_spell(), "{}", w.notice);
    step(&mut w, 0);
    w.player.weapon = Weapon::Sword;
    step(&mut w, 0);
    assert!(w.player.gathering().is_none() && w.events.iter().any(|e| e.kind == Ev::Deny));
    assert_eq!(w.player.ether, 50.);
}
#[test]
fn the_full_price_must_be_in_hand_but_a_failed_second_stroke_is_free() {
    let mut w = bay();
    guard(&mut w);
    w.player.craft.spell.then = Some(Verb::Mend);
    assert_eq!(w.player.craft.spell.cost(), 34.);
    w.player.ether = 33.;
    assert!(!cast(&mut w));
    assert_eq!(w.player.ether, 33.);
    w.player.ether = 34.;
    assert!(cast(&mut w));
    assert_eq!(w.player.ether, 16., "the guard was already whole");
}
#[test]
fn a_staff_that_cannot_work_is_refused_aloud() {
    let refused = |w: &mut World| {
        w.events.clear();
        let worked = cast(w);
        // Anything above 0 would teach the power button.
        let denied: Vec<f32> = w.events.iter().filter(|e| e.kind == Ev::Deny).map(|e| e.n).collect();
        (!worked, denied)
    };
    let once = (true, vec![0.]);
    let mut w = bay();
    guard(&mut w);
    let ready = w.clone();
    w.player.ether = 1.;
    assert_eq!(refused(&mut w), once, "too little ether: {}", w.notice);
    let mut w = ready.clone();
    w.player.weapon = Weapon::Sword;
    assert_eq!(refused(&mut w), once, "no staff in hand: {}", w.notice);
    let mut w = ready.clone();
    w.player.craft.spell = Spell { carrier: Carrier::Point, first: Verb::Mend, then: None, facet: Facet::Narrow };
    assert_eq!(refused(&mut w), once, "nothing broken: {}", w.notice);
    let mut w = ready;
    assert_eq!(refused(&mut w), (false, vec![]), "it works: {}", w.notice);
}
#[test]
fn both_strokes_are_told() {
    let told = |then: Verb| {
        let mut w = bay();
        guard(&mut w);
        w.player.craft.spell.then = Some(then);
        w.events.clear();
        assert!(cast(&mut w), "{}", w.notice);
        w.events.iter().filter(|e| e.kind == Ev::Worked).map(|e| (e.n, e.cells)).collect::<Vec<_>>()
    };
    assert_eq!(told(Verb::Draw), [(0., 1), (1., 1)], "Set, and then Draw");
    assert_eq!(told(Verb::Mend), [(0., 1)], "the guard was already whole");
}
#[test]
fn a_remote_mend_cannot_pay_for_the_casters_cracked_lamp() {
    let mut w = bay();
    w.player.gear.cracked = true;
    w.player.craft.spell = Spell { carrier: Carrier::Impact, first: Verb::Mend, then: None, facet: Facet::Narrow };
    step(&mut w, 5);
    assert!(w.rune_armed());
    assert!(!w.rune_hit(9.5, 6.5));
    assert!(w.player.gear.cracked && w.rune_armed());
    assert_eq!(w.player.ether, 50.);
    let shot = w.arm_shot().unwrap().unwrap();
    assert_eq!(w.player.ether, 30.);
    assert!(w.arm_shot().unwrap().is_none());
    w.shot_rune(shot, 9.5, 6.5);
    assert!(w.player.gear.cracked);
    assert_eq!(w.player.ether, 30.);
}
#[test]
fn a_fitting_has_an_undo_and_goes_down_with_the_staff() {
    let mut w = World::new(44, Delver::ALL[0]);
    step(&mut w, 9);
    let reversed = w.player.craft.spell;
    step(&mut w, 3);
    assert_eq!(w.player.craft.spell.carrier, Carrier::Line);
    step(&mut w, 11);
    assert_eq!(w.player.craft.spell, reversed);
    w.lab_checkpoint();
    let back = World::resume(w.checkpoint()).unwrap();
    assert_eq!(back.player.craft.spell, reversed);
}
#[test]
fn only_the_first_contact_spends_an_armed_melee_rune() {
    let mut w = bay();
    w.lab_pour(Stuff::Water, 9.5, 6.5);
    w.player.craft.spell = Spell { carrier: Carrier::Impact, first: Verb::Set, then: None, facet: Facet::Narrow };
    step(&mut w, 5);
    assert!(w.rune_hit(9.5, 6.5));
    assert!(!w.rune_hit(9.5, 6.5));
    assert_eq!(w.player.ether, 32.);
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Ice));
}

#[test]
fn the_book_records_only_completed_patterns_and_reads_old_records() {
    let mut w = bay();
    let mut book = Records::default();
    let old = book.to_text();
    assert!(!old.contains("patterns="));
    assert!(Records::from_text(&old).patterns().is_empty());
    guard(&mut w);
    w.player.ether = 1.;
    assert!(!cast(&mut w));
    book.learnt.watch(&w);
    assert!(book.patterns().is_empty());
    w.player.ether = 50.;
    assert!(cast(&mut w));
    assert!(book.learnt.watch(&w));
    let back = Records::from_text(&book.to_text());
    assert_eq!(back.patterns(), book.patterns());
    assert_eq!(back.patterns()[0].0, "Unbutton");
    book.learnt = gem_core::learn::Learnt::everything();
    assert_eq!(book.patterns().len(), 16);
}
#[test]
fn a_planted_staff_keeps_its_direction_and_waits_to_be_lifted() {
    let mut w = bay();
    w.player.craft.spell = Spell { carrier: Carrier::Foot, first: Verb::Thrust, then: None, facet: Facet::Narrow };
    assert!(w.cast_spell());
    assert_eq!(w.player.ether, 36.);
    wait(&mut w, 2);
    (w.player.x, w.player.px) = (10.7, 10.7);
    step(&mut w, 0);
    let mut w = World::save_unpack(&w.save_pack()).0.unwrap();
    w.lab_guard(9.5, 8.5, false);
    let m = w.mobs.last_mut().unwrap();
    m.set(Mode::Stagger);
    m.timer = 40.;
    w.step(&Input { aim: Some(0.), ..Default::default() });
    assert!(w.mobs[0].y < 8.5);
    assert!(w.events.iter().any(|e| e.kind == Ev::Worked));
    assert!(w.planted_staff().is_some());
    assert!(!w.cast_spell());
    step(&mut w, 8);
    assert!(w.planted_staff().is_none());
    assert_eq!(w.player.ether, 36.);
}

const THRUST_Y: f32 = 7.5;

fn planted_thrust(x: f32, blocked: bool) -> World {
    let mut floor = Floor::lab(5);
    floor.spawns.clear();
    floor.things.clear();
    if blocked {
        let wall = floor.idx(7.5, THRUST_Y);
        (floor.tiles[wall], floor.flags[wall]) = (Tile::Wall, OPAQUE | SOLID);
        floor.walls.plots = gem_core::bond::plots(&floor);
    }
    let mut w = World::lab_on(floor);
    if !w.player.weapons.contains(&Weapon::Staff) { w.player.weapons.push(Weapon::Staff); }
    (w.player.weapon, w.player.ether, w.player.lamp_up) = (Weapon::Staff, 50., false);
    let west = std::f32::consts::PI;
    (w.player.x, w.player.y, w.player.px, w.player.py, w.player.stood) = (x, THRUST_Y, x, THRUST_Y, (x, THRUST_Y));
    w.player.face = west;
    w.player.craft.spell = Spell { carrier: Carrier::Foot, first: Verb::Thrust, then: None, facet: Facet::Narrow };
    assert!(w.cast_spell());
    assert_eq!(w.planted_staff(), Some((x, THRUST_Y, west)));
    (w.player.x, w.player.y, w.player.px, w.player.py, w.player.stood) = (11.5, 9.5, 11.5, 9.5, (11.5, 9.5));
    w.step(&Input::default());
    w.events.clear();
    w
}

fn waits_for_thrust(w: &mut World, kind: MobKind, x: f32, face: f32) {
    w.lab_beast(kind, x, THRUST_Y);
    let m = w.mobs.last_mut().unwrap();
    m.reel(40.);
    m.face = face;
}

#[test]
fn a_planted_thrust_pushes_a_peer_until_the_wall_takes_its_weight() {
    let (struck, peer) = (9.45, 8.53);
    let [(open_driver, open_peer), (pinned_driver, pinned_peer)] = [false, true].map(|wall| {
        let mut w = planted_thrust(struck, wall);
        waits_for_thrust(&mut w, MobKind::Rat, struck, std::f32::consts::PI);
        waits_for_thrust(&mut w, MobKind::Rat, peer, 0.);
        let mut still = w.clone();
        (still.mobs[0].y, still.mobs[0].py) = (THRUST_Y + 1., THRUST_Y + 1.);
        still.step(&Input::default());
        assert_eq!(still.mobs[1].x, peer, "seed 5, untriggered staff: the follower is still");
        assert!(!still.events.iter().any(|e| e.kind == Ev::Worked));
        w.step(&Input::default());
        assert!(w.events.iter().any(|e| e.kind == Ev::Worked), "seed 5, trigger tick: the staff works with wall={wall}");
        let (driver, receiver) = (&w.mobs[0], &w.mobs[1]);
        assert!(driver.x < struck - 0.02 && driver.x > receiver.x + 0.3,
            "seed 5, trigger tick: they reach contact without crossing, wall={wall}, x={}/{}", driver.x, receiver.x);
        assert!((receiver.y - THRUST_Y).abs() < 0.01, "seed 5, trigger tick: the receiver moves along the lane");
        assert_eq!((driver.hp, receiver.hp), (still.mobs[0].hp, still.mobs[1].hp));
        (driver.x, receiver.x)
    });
    assert!(open_peer < peer - 0.1, "seed 5, trigger tick: the off-target rat receives pressure, x={open_peer}");
    assert!(pinned_peer >= peer - 0.075, "seed 5, trigger tick: the wall holds the follower, x={pinned_peer}");
    assert!(pinned_driver > open_driver + 0.07, "seed 5, trigger tick: the loaded wall also limits the driver, x={pinned_driver}/{open_driver}");
}

#[test]
fn a_planted_thrust_stops_at_the_stoats_nose() {
    let start = 9.;
    let mut w = planted_thrust(start, true);
    waits_for_thrust(&mut w, MobKind::Stoat, start, std::f32::consts::PI);
    let stoat = &w.mobs[0];
    let shape = plan(stoat.figure());
    let mut parts = vec![];
    stoat.stand_in(&w, 1., &mut parts, &mut Default::default());
    let nose = shape.slots.iter().filter(|s| !s.thin).map(|s| parts[s.part as usize].put(s.at).0)
        .fold(f32::INFINITY, f32::min);
    let blocked: Vec<_> = w.floor.tiles.iter().map(|t| !t.open()).collect();
    let old = gem_core::nav::slide(&w.floor, start, THRUST_Y, -gem_core::tuning::runes::SWEEP, 0., stoat.girth(), &blocked).0;
    assert!(nose + old - start < 7.99, "seed 5, trigger tick: the old grid route crosses the wall, nose={nose}, old={old}");
    w.step(&Input::default());
    assert!(w.events.iter().any(|e| e.kind == Ev::Worked));
    let stop = w.mobs[0].x;
    assert!(stop > old + 0.01 && stop < start - 0.05,
        "seed 5, trigger tick: the stoat slides and its nose meets the wall before its root would, x={stop}/{old}");
    assert!(nose + stop - start >= 7.999, "seed 5, trigger tick: the wall limits the body at x={stop}, initial nose={nose}");
}

#[test]
fn a_spark_needs_both_a_source_and_something_that_burns() {
    let mut w = bay();
    w.fires.clear();
    w.player.craft.spell = Spell { carrier: Carrier::Impact, first: Verb::Stoke, then: None, facet: Facet::Narrow };
    assert!(w.cast_spell());
    w.lab_pour(Stuff::Oil, 9.5, 6.5);
    assert!(!w.rune_hit(9.5, 6.5));
    assert_eq!(w.player.ether, 50.);
    (w.player.lamp_up, w.player.oil) = (true, 20.);
    assert!(w.rune_hit(9.5, 6.5));
    assert_eq!(w.player.ether, 36.);
    assert_eq!(w.player.oil, 19.);
    assert_eq!(w.fires.len(), 1);
}
#[test]
fn the_sieve_moves_water_and_leaves_the_other_spill_where_it_was() {
    let mut w = bay();
    w.player.craft.spell = Spell { carrier: Carrier::Impact, first: Verb::Draw, then: None, facet: Facet::Sieve(Stuff::Water) };
    w.lab_pour(Stuff::Blood, 8.5, 6.5);
    w.lab_pour(Stuff::Water, 10.5, 6.5);
    let cells = |w: &World, s| w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| (c.at, c.deep)).collect::<Vec<_>>();
    let blood = cells(&w, Stuff::Blood);
    let water = cells(&w, Stuff::Water);
    assert!(w.cast_spell());
    assert!(w.rune_hit(9.5, 6.5));
    assert_eq!(cells(&w, Stuff::Blood), blood);
    assert_ne!(cells(&w, Stuff::Water), water);
}
#[test]
fn loose_cuts_the_pillar_and_leaves_the_gem() {
    let mut w = bay();
    let pillar = w.lab_pillar(9.5, 6.5);
    let gem = w.floor.add_thing(gem_core::map::ThingKind::Gem, 9.4, 6.5, 0).id;
    w.player.craft.spell = Spell { carrier: Carrier::Impact, first: Verb::Loose, then: None, facet: Facet::Broad };
    assert!(w.cast_spell());
    assert!(w.rune_hit(9.5, 6.5));
    assert_eq!(w.player.ether, 26.);
    assert!(!w.floor.things[gem].gone);
    assert!(w.floor.things[pillar].gone || w.props.iter().any(|p| p.thing == pillar && p.body.left < p.body.skin.len() as u32));
}

#[test]
fn the_sixteen_patterns_each_quote_the_price_before_casting() {
    let mut w = bay();
    let rows = w.bench_choices();
    for (i, price) in [26, 26, 34, 26, 12, 16, 26, 14, 12, 12, 12, 18, 14, 16, 20, 22].into_iter().enumerate() {
        let code = 80 + i as u8;
        let row = rows.iter().find(|r| r.0 == code).unwrap();
        assert!(row.3.contains(&format!("{price} ether")));
        step(&mut w, code);
        assert_eq!(w.player.craft.spell.cost(), price as f32);
        assert_eq!(w.player.ether, 50.);
    }
}
#[test]
fn a_head_costs_grains_once_and_a_coal_costs_fuel_even_on_a_miss() {
    let mut w = bay();
    w.fires.clear();
    w.lab_store(Stuff::Iron, 80);
    w.spell_command(75);
    assert_eq!(w.staff_fit(), 3);
    w.spell_command(74);
    w.spell_command(75);
    assert_eq!(w.player.craft.store.of(Stuff::Iron), 0);
    (w.player.lamp_up, w.player.oil) = (true, 20.);
    w.spell_command(77);
    assert_eq!(w.player.oil, 17.);
    w.player.lamp_up = false;
    w.spell_command(92);
    for _ in 0..3 {
        assert!(w.cast_spell());
        let paid = w.arm_shot().unwrap().unwrap();
        w.shot_rune(paid, 9.5, 6.5);
    }
    assert_eq!(w.player.ether, 8.);
    w.player.ether = 20.;
    assert!(w.cast_spell());
    assert!(w.arm_shot().is_err());
    assert_eq!(w.player.ether, 20.);
}
#[test]
fn a_line_can_put_out_a_fire_halfway_to_the_mark() {
    let mut w = bay();
    w.lab_light(9.5, 7.5);
    w.spell_command(91);
    assert!(cast(&mut w));
    assert!(w.fires.iter().all(|f| f.fuel == 0.));
    assert_eq!(w.player.ether, 32.);
}
#[test]
fn the_white_kettle_works_by_moving_real_water_into_quicklime() {
    let mut w = bay();
    w.lab_pour(Stuff::Quicklime, 9.5, 6.5);
    w.step(&Input { aim: Some(UP), pitch: -((gem_core::tuning::EYE_H - 0.1) / 2.).atan(), ..Default::default() });
    w.spell_command(90);
    assert!(!cast(&mut w));
    w.lab_pour(Stuff::Water, 11., 6.5);
    assert!(cast(&mut w));
    assert_eq!(w.player.ether, 38.);
    let mut book = Records::default();
    book.learnt.watch(&w);
    assert_eq!(book.patterns()[0].0, "White Kettle");
    wait(&mut w, 180);
    assert!(w.pools.all_of(Stuff::Lime) > 0.);
}
#[test]
fn the_house_can_be_shut_only_when_the_doorway_is_empty() {
    let mut w = World::lab_door(1, map::Biome::Timber);
    let i = (0..w.floor.doors.len()).min_by(|a, b| {
        let d = |i: usize| { let (x, y) = w.floor.doors[i].center(); (x - w.player.x).hypot(y - w.player.y) };
        d(*a).total_cmp(&d(*b))
    }).unwrap();
    w.lab_off_hinges(i);
    assert!(w.floor.doors[i].broken);
    let (x, y) = w.floor.doors[i].center();
    w.player.weapon = Weapon::Staff;
    w.player.ether = 50.;
    w.spell_command(82);
    assert!(!cast(&mut w));
    for s in [Stuff::Wood, Stuff::Bone, Stuff::Iron] { w.lab_store(s, 200); }
    w.lab_guard(x, y, true);
    assert!(!cast(&mut w));
    assert_eq!(w.player.ether, 50.);
    w.mobs.clear();
    assert!(cast(&mut w));
    assert!(w.iced(i) && !w.floor.doors[i].broken && w.floor.doors[i].open == 0.);
    assert_eq!(w.player.ether, 16.);
}
#[test]
fn rehearsal_sees_the_guard_and_leaves_every_plate_and_grain_in_place() {
    let mut w = bay();
    guard(&mut w);
    let was = w.clone();
    w.spell_command(78);
    assert!(w.notice.contains("26 ether") && w.notice.contains("Strips armour"), "{}", w.notice);
    w.notice = was.notice.clone();
    w.notice_at = was.notice_at;
    w.events = was.events.clone();
    assert_eq!(w.save_differs(&was), None);
}
