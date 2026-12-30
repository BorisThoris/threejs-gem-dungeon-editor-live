//! What comes of one stuff meeting another. The table is `gem_matter::bank`; these are the rules around it.

use gem_core::map::{DoorKind, Tile};
use gem_core::*;
use gem_matter::{Stuff, bank::Pair};

fn room() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn deep(w: &World, s: Stuff) -> f32 { w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| c.deep).sum() }
fn burning(w: &World) -> usize { w.fires.iter().filter(|f| f.heat > 0.2).count() }

#[test]
fn what_is_poured_is_all_there_and_spreads_round() {
    let mut w = room();
    w.lab_pour(Stuff::Water, 9.5, 7.5);
    let got = deep(&w, Stuff::Water);
    assert!((got - 6.).abs() < 0.01, "{got}");
    let far = w.pools.cells.iter().map(|c| { let p = w.pools.spot(c.at); (p.0 - 9.5).hypot(p.1 - 7.5) }).fold(0., f32::max);
    assert!(far < 1.6, "{far}");
    wait(&mut w, 1.);
    assert!(deep(&w, Stuff::Water) < got, "and dries");
}

#[test]
fn it_stays_inside_the_walls() {
    let mut w = room();
    for _ in 0..30 { w.lab_pour(Stuff::Oil, 2.1, 2.1); }
    assert!(w.pools.cells.iter().all(|c| { let p = w.pools.spot(c.at); w.floor.tile(p.0, p.1).open() }));
    assert!(w.pools.cells.len() > 100);
}

#[test]
fn water_puts_out_what_oil_carries() {
    let mut w = room();
    for x in 0..5 { w.lab_pour(Stuff::Oil, 8.5 + x as f32, 7.5); }
    let had = deep(&w, Stuff::Oil);
    w.lab_light(8.5, 7.5);
    wait(&mut w, 3.);
    assert!(burning(&w) >= 4, "fire runs along oil: {}", burning(&w));
    for x in 0..6 { for y in 0..3 { w.lab_pour(Stuff::Water, 7.5 + x as f32, 6.5 + y as f32); w.lab_pour(Stuff::Water, 7.5 + x as f32, 6.5 + y as f32); } }
    let before = burning(&w);
    wait(&mut w, 0.5);
    assert!(saw(&w, Ev::Quench) && burning(&w) < before, "{} of {before} still burn", burning(&w));
    wait(&mut w, 20.);
    assert_eq!(burning(&w), 0);
    assert!(deep(&w, Stuff::Oil) < had, "and what burnt is gone");
}

/// As water does, and without what water does besides: what is hot does not crack in it.
#[test]
fn blood_and_bile_put_out_a_fire_and_crack_nothing() {
    for s in [Stuff::Water, Stuff::Blood, Stuff::Bile] {
        let mut w = room();
        w.lab_light(9.5, 7.5);
        for f in &mut w.fires { f.fuel = 30.; }
        let i = w.lab_rest(map::ThingKind::Crate, 9.5, 7.5);
        w.lab_made_of(i, Stuff::Stone);
        wait(&mut w, 3.);
        assert!(burning(&w) > 0);
        for _ in 0..4 { w.lab_pour(s, 9.5, 7.5); wait(&mut w, 0.5); }
        assert_eq!(burning(&w), 0, "{s:?}");
        assert_eq!(w.met.has(Pair(Stuff::Stone, Stuff::Water)), s == Stuff::Water, "{s:?}");
    }
}

#[test]
fn slag_and_water_make_stone() {
    let mut w = room();
    w.lab_pour(Stuff::Water, 9.5, 7.5);
    let had = deep(&w, Stuff::Water);
    w.lab_pour(Stuff::Slag, 9.5, 7.5);
    assert!(deep(&w, Stuff::Water) < had && w.grains.iter().any(|g| g.stuff == Stuff::Stone) && saw(&w, Ev::Quench));
}

#[test]
fn bile_eats_the_iron_off_a_guard_and_nothing_goes_missing() {
    let mut w = room();
    w.lab_guard(9.5, 7.5, true);
    w.mobs[0].set(Mode::Stagger);
    let worth = |w: &World| w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether;
    let had = worth(&w);
    for _ in 0..16 { w.lab_pour(Stuff::Bile, 9.5, 7.5); w.mobs[0].set(Mode::Stagger); (w.mobs[0].x, w.mobs[0].y) = (9.5, 7.5); wait(&mut w, 0.25); }
    assert!(w.mobs[0].armour() < 0.98 && w.mobs[0].armour() > 0., "{}", w.mobs[0].armour());
    assert!((worth(&w) - had).abs() < 0.5);
}

/// Every grain it takes is paid for, so a drop of it is soon spent, and the rest of his plates stay on him.
#[test]
fn bile_is_gone_when_it_has_eaten_its_fill() {
    use gem_core::{flow::Why, reacts::A_GRAIN};
    let mut w = room();
    w.lab_guard(9.6, 7.6, true);
    // Nothing is written down for one that has never been touched: he is whole.
    let whole = gem_matter::plan(w.mobs[0].figure()).slots.iter().filter(|s| s.stuff == Stuff::Iron).count();
    let lacks = |w: &World| { let skin = &w.mobs[0].body.skin; if skin.is_empty() { 0 } else { whole - skin.iter().filter(|s| s.held && s.stuff == Stuff::Iron).count() } };
    for _ in 0..4 { let mut g = w.grain_for_tools(Stuff::Bile); (g.x, g.y, g.h) = (9.6, 7.6, 0.05); w.grains.push(g); }
    // What came off him climbs back, so it is the most that he lacked at any time.
    let mut lost = 0;
    for _ in 0..40 { w.mobs[0].set(Mode::Stagger); (w.mobs[0].x, w.mobs[0].y) = (9.6, 7.6); wait(&mut w, 0.25); lost = lost.max(lacks(&w)); }
    let (used, poured) = (w.pools.gone(Stuff::Bile, Why::Used), 4. * tuning::wet::DROP);
    println!("{lost} of {whole} grains of iron for {used} cells of bile");
    assert!(lost > 0 && w.mobs[0].armour() > 0., "{lost} of {whole}");
    assert!(used >= lost as f32 * A_GRAIN * 0.99, "{lost} grains, and only {used} was spent on them");
    assert!(used <= poured * 1.01 && deep(&w, Stuff::Bile) < 0.01, "{used} of {poured}, and {} is left", deep(&w, Stuff::Bile));
}

#[test]
fn bile_eats_a_loose_chip_of_iron_and_is_spent_by_it() {
    use gem_core::{flow::Why, reacts::A_GRAIN};
    let mut w = room();
    for _ in 0..2 { w.lab_pour(Stuff::Bile, 9.6, 7.6); }
    // Twelve chips of each, and one grain of iron that has ether in it.
    for k in 0..25 {
        let mut g = w.grain_for_tools(if k % 2 == 0 { Stuff::Iron } else { Stuff::Stone });
        (g.x, g.y, g.h, g.worth) = (9.4 + (k % 5) as f32 * 0.1, 7.4 + (k / 5) as f32 * 0.1, 0.1, if k == 24 { 0.5 } else { -1. });
        w.grains.push(g);
    }
    let of = |w: &World, s: Stuff| w.grains.iter().filter(|g| g.stuff == s && (g.x - 9.6).hypot(g.y - 7.6) < 1.).count();
    assert_eq!((of(&w, Stuff::Iron), of(&w, Stuff::Stone)), (13, 12));
    wait(&mut w, 1.5);
    let used = w.pools.gone(Stuff::Bile, Why::Used);
    assert_eq!((of(&w, Stuff::Iron), of(&w, Stuff::Stone)), (1, 12), "it eats iron and not stone, and never what is worth something");
    assert!((used / A_GRAIN - 12.).abs() < 0.5, "twelve grains for {used}");
}

#[test]
fn standing_in_water_puts_a_burning_body_out() {
    let burnt = |wet: bool| {
        let mut w = room();
        w.lab_guard(9.5, 7.5, false);
        w.lab_light(9.5, 7.5);
        for k in 0..120 { w.mobs[0].set(Mode::Stagger); (w.mobs[0].x, w.mobs[0].y) = (9.5, 7.5); if wet && k == 60 { for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 7.5); } } w.step(&Input::default()); }
        w.mobs[0].body.hot
    };
    assert!(burnt(false) > 0, "it burns");
    assert_eq!(burnt(true), 0);
}

#[test]
fn a_shot_of_ether_runs_through_the_wet_and_no_further() {
    let mut w = room();
    let (a, b) = (w.lab_guard(9.5, 7.5, true), w.lab_guard(9.5, 4., true));
    for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; }
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 7.5); }
    // From the dry, at the edge of it, with no powder.
    (w.player.x, w.player.y, w.player.charges, w.player.ether) = (13.5, 7.5, 0, 90.);
    w.equip(Weapon::Pistol);
    let hp = |w: &World, id| w.mobs.iter().find(|m| m.id == id).map_or(0, |m| m.hp);
    let (ha, hb, lives) = (hp(&w, a), hp(&w, b), w.player.lives);
    // The hammer takes a moment.
    for _ in 0..60 { w.step(&Input { aim: Some(std::f32::consts::PI), ..Default::default() }); }
    let west = Some(std::f32::consts::PI);
    for k in 0..40 { w.step(&Input { aim: west, pitch: -0.42, attack: k == 0, ..Default::default() }); w.audit().unwrap(); }
    assert!(saw(&w, Ev::Arc), "{:?}", w.events.iter().map(|e| e.kind).collect::<Vec<_>>());
    assert!(hp(&w, a) < ha && hp(&w, b) == hb, "the one in it and not the other");
    assert_eq!(w.player.lives, lives, "nor whoever is on dry floor");
}

#[test]
fn a_foot_slides_on_oil() {
    let far = |oil: bool| {
        let mut w = room();
        (w.player.x, w.player.y) = (6.5, 7.5);
        if oil { for x in 0..7 { for _ in 0..3 { w.lab_pour(Stuff::Oil, 6.5 + x as f32, 7.5); } } }
        for _ in 0..90 { w.step(&Input { mx: 1., ..Default::default() }); if w.player.x > 9.5 { break; } }
        let from = w.player.x;
        for _ in 0..60 { w.step(&Input::default()); }
        w.player.x - from
    };
    assert!(far(true) > far(false) * 2., "{} and {}", far(true), far(false));
}

#[test]
fn a_table_comes_down_when_its_legs_have_burnt() {
    let mut w = room();
    let i = w.floor.things.iter().position(|t| t.kind == map::ThingKind::Table).unwrap();
    w.lab_light(lab::TABLE.0, lab::TABLE.1);
    let slots = &gem_matter::plan(gem_matter::Figure::Table).slots;
    let mut parts = vec![];
    let mut most = 0f32;
    while w.time < 30. {
        wait(&mut w, 0.5);
        let Some(p) = w.prop(i) else { break };
        most = most.max(p.sunk);
        props::stand(&w.floor.things[i], p.sunk, &mut parts);
        // How far the underside of all but a splinter or two is off the floor.
        let mut at: Vec<f32> = p.body.skin.iter().zip(slots).filter(|(s, _)| s.held).map(|(_, s)| parts[s.part as usize].put(s.at).2).collect();
        at.sort_unstable_by(f32::total_cmp);
        assert!(at[30.min(at.len() - 1)] < 0.3, "it hangs {:.2} up", at[30.min(at.len() - 1)]);
    }
    assert!(most > 0.2 && w.floor.things[i].gone, "it came down by {most}");
}

#[test]
fn a_crate_burns_from_the_feet_up() {
    let mut w = room();
    let (x, y) = lab::CRATE;
    let i = w.floor.things.iter().position(|t| t.kind == map::ThingKind::Crate).unwrap();
    w.lab_light(x, y);
    wait(&mut w, 2.5);
    let p = w.prop(i).expect("it is a body now");
    let slots = &gem_matter::plan(gem_matter::Figure::Crate).slots;
    let high = |hot: bool| { let (s, n) = p.body.skin.iter().zip(slots).filter(|(s, _)| if hot { !s.held || s.heat > 200 } else { s.held && s.heat <= 200 }).fold((0., 0.), |a, (_, s)| (a.0 + s.at.2, a.1 + 1.)); s / n };
    assert!(p.body.hot > 0 && high(true) < high(false), "burnt {} whole {}", high(true), high(false));
    let left = p.body.left as f32 / p.body.skin.len() as f32;
    assert!(left > 0.3 && left < 0.98, "{left} of it left");
    wait(&mut w, 8.);
    assert!(w.floor.things[i].gone && w.prop(i).is_none());
}

/// What is poured outside a wall nobody has broken, or a vault nobody has opened, stays outside.
#[test]
fn nothing_runs_through_what_is_shut() {
    let mut through = vec![];
    for seed in gem_asked::seeds(60) {
        let mut w = World::new(seed, Delver::ALL[0]);
        for d in w.floor.doors.clone().into_iter().filter(|d| d.kind != DoorKind::Door && d.open == 0.) {
            let t: Vec<_> = d.tiles().collect();
            let beside = t.iter().flat_map(|(x, y)| [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, b)| (x + a, y + b))).find(|&(x, y)| {
                let i = (y * w.floor.w + x) as usize;
                w.floor.tiles[i] == Tile::Floor && w.floor.room_at[i] as i32 != d.room as i32 && !t.contains(&(x, y))
            });
            let Some((x, y)) = beside else { continue };
            // Some rooms have something lying in them from the start.
            let within = |w: &World| w.pools.cells.iter().filter(|c| { let p = w.pools.spot(c.at); w.floor.room_of(p.0, p.1) == d.room as i32 }).count();
            let had = within(&w);
            for _ in 0..6 { w.lab_pour(Stuff::Oil, x as f32 + 0.5, y as f32 + 0.5); }
            let beyond = within(&w) - had;
            if beyond > 0 { through.push((seed, d.kind, d.x, d.y, beyond)); }
        }
    }
    assert!(through.is_empty(), "{} let it through, such as {:?}", through.len(), &through[..through.len().min(3)]);
}

/// The legs are wet from a puddle, and the arms are not. What falls on somebody is on all of them.
#[test]
fn a_delver_is_wet_to_the_knee_from_a_puddle_and_all_over_from_rain_and_dries() {
    use gem_core::{sky::Weather, soaked::on_arms};
    let mut w = room();
    wait(&mut w, 0.2);
    assert_eq!(w.wet_on(0), 0.);
    let (x, y) = (w.player.x, w.player.y);
    for _ in 0..3 { w.lab_pour(Stuff::Water, x, y); }
    wait(&mut w, 0.2);
    assert!(w.wet_on(0) > 0.2 && on_arms(w.wet_on(0)) == 0, "{}", w.wet_on(0));

    let fair = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: 14. };
    let mut w = World::lab_glade(3, Weather { cloud: 1., rain: 0.65, ..fair });
    wait(&mut w, 25.);
    assert!(on_arms(w.wet_on(0)) == 8, "{}", w.wet_on(0));
    let kept = World::save_unpack(&w.save_pack()).0.expect("it opens");
    assert_eq!(kept.wet_on(0), w.wet_on(0), "a save keeps it");
    w.sky.fix(Some(fair));
    wait(&mut w, 30.);
    assert_eq!(w.wet_on(0), 0.);
}
