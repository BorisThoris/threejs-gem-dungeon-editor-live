//! Gardens: that they are there and can be walked, that what grows in them is matter, and what each of them costs.
use gem_core::garden::*;
use gem_core::land::*;
use gem_core::map::*;
use gem_core::props::stance;
use gem_core::sky::Weather;
use gem_core::state::*;
use gem_core::{World, data::Weapon};

const FAIR: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: 14. };
fn above() -> World { let mut w = World::lab_land(7); w.sky.fix(Some(FAIR)); w }
fn run(w: &mut World, secs: f32, i: Input) { for _ in 0..(secs * 60.) as u32 { w.step(&i); w.audit().unwrap(); } }
fn stand(w: &mut World, at: (f32, f32), face: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.face) = (at.0, at.1, at.0, at.1, face); }
fn nearest(w: &World, kind: ThingKind, to: (f32, f32)) -> usize { (0..w.floor.things.len()).filter(|i| w.floor.things[*i].kind == kind && !w.floor.things[*i].gone).min_by(|a, b| { let d = |i: &usize| { let t = &w.floor.things[*i]; (t.x - to.0).hypot(t.y - to.1) }; d(a).total_cmp(&d(b)) }).unwrap_or_else(|| panic!("no {kind:?}")) }

#[test]
fn the_kitchen_garden_is_whole_and_can_be_walked() {
    let f = Floor::land(LAND);
    let n = |k| f.things.iter().filter(|t| t.kind == k).count();
    println!("{} cabbages, {} herbs, {} sunflowers, {} beans, {} trellises", n(ThingKind::Cabbage), n(ThingKind::Herbs), n(ThingKind::Sunflower), n(ThingKind::Beans), n(ThingKind::Trellis));
    assert!(n(ThingKind::Cabbage) >= 32 && n(ThingKind::Herbs) == 24 && n(ThingKind::Sunflower) >= 15 && n(ThingKind::Trellis) == 4 && n(ThingKind::Well) == gem_core::tuning::garden::WELL_DUG as usize);
    // And nothing else stands inside its walls.
    for t in &f.things { let (a, b) = (t.x as i32 - KITCHEN_AT.0, t.y as i32 - KITCHEN_AT.1); assert!(is_garden(t.kind) || !((1..12).contains(&a) && (1..8).contains(&b)), "{:?} in the garden at {}, {}", t.kind, t.x, t.y); }
    // From outside to the well and to every bed, by the gate alone.
    let mut open = f.clone();
    for p in STACKED { let i = open.idx(p.0, p.1); open.flags[i] = 0; }
    let d = open.steps(open.start);
    let at = |p: (f32, f32)| d[f.idx(p.0, p.1)];
    assert!(at(GATE) < u16::MAX && at((WELL.0, WELL.1 + 1.)) < u16::MAX);
    for i in 0..f.tiles.len() { if f.soil[i] == Soil::Bed && f.flags[i] & SOLID == 0 { assert!(d[i] < u16::MAX, "a bed nobody gets to at {},{}", i as i32 % f.w, i as i32 / f.w); } }
    // The beam over it lies on something at both ends.
    for side in [-1., 1.] { assert!(f.ceil[f.idx(GATE.0 + side, GATE.1)] >= f.over[f.idx(GATE.0, GATE.1)], "the beam hangs in the air"); }
    let roof = f.ceil_at(GATE.0, GATE.1);
    let at = [GATE.0, GATE.1, roof + 0.1];
    let slab = f.stands_at(at).expect("the arch has a physical lintel").0;
    assert_eq!(slab.of, gem_matter::Stuff::Stone, "the arch uses the material of its jambs");
    let mut shut = open.clone();
    let g = shut.idx(GATE.0, GATE.1);
    shut.flags[g] |= SOLID;
    assert_eq!(shut.steps(shut.start)[f.idx(WELL.0, WELL.1 + 1.)], u16::MAX, "there is another way in");
    let mut w = World::above(LAND, gem_core::Delver::ALL[0]);
    assert!(w.roof_shares(GATE.0, GATE.1).iter().any(|&(i, share)| i == g && share <= 1.));
    for dx in [-1, 1] {
        let (x, y) = (GATE.0 as i32 + dx, GATE.1 as i32);
        let i = (y * w.floor.w + x) as usize;
        w.lab_blocks_out(x, y, w.floor.ground[i] - 0.2, w.floor.ceil[i] + 0.2);
    }
    let near = |x: f32, y: f32| (x - GATE.0).abs() < 1. && (y - GATE.1).abs() < 1.;
    let mut fell = false;
    let mut released = Vec::new();
    for _ in 0..360 {
        w.step(&Input::default());
        if released.is_empty() && w.floor.under_sky(GATE.0, GATE.1) {
            released.extend(w.lost.iter().filter(|l| l.figure == gem_matter::Figure::RoofTile
                && near(l.at.0, l.at.1)).map(|l| l.id));
        }
        fell |= !released.is_empty() && w.events.iter().any(|e| e.kind == Ev::PieceDown && near(e.x, e.y));
        w.events.clear();
        if fell { break; }
    }
    assert!(fell && w.floor.under_sky(GATE.0, GATE.1), "the arch falls when its jambs are gone");
    assert!(!released.is_empty(), "the arch releases physical roof bodies");
    assert!(w.floor.stands_at(at).is_none());
    let restored = World::resume(&w.save_exact()).expect("the fallen arch is saved");
    assert!(restored.floor.under_sky(GATE.0, GATE.1));
    let stone = |world: &World| {
        let held = world.lost.iter().filter(|l| l.figure == gem_matter::Figure::RoofTile && near(l.at.0, l.at.1))
            .flat_map(|l| &l.body.skin).filter(|s| s.held && s.stuff == gem_matter::Stuff::Stone).count();
        held + world.grains.iter().filter(|g| g.stays() && g.stuff == gem_matter::Stuff::Stone && near(g.x, g.y)).count()
    };
    assert!(stone(&w) > 0, "stone from the arch remains after impact");
    assert_eq!(stone(&restored), stone(&w));
    // The same garden every time.
    let again = Floor::land(LAND);
    assert!(f.things.iter().zip(&again.things).all(|(a, b)| (a.kind, a.x, a.y, a.face) == (b.kind, b.x, b.y, b.face)));
}

#[test]
fn the_meadow_lies_in_drifts() {
    let w = above();
    let (mut kinds, mut alike, mut pairs, mut all) = ([0; 4], 0, 0, 0);
    for y in 0..H { for x in 0..W {
        let Some((k, _)) = w.floor.drift(x, y) else { continue };
        if w.tuft(x as f32 + 0.5, y as f32 + 0.5).sort == gem_core::green::Sort::Flowers { kinds[k as usize] += 1; all += 1; }
        if let Some((n, _)) = w.floor.drift(x + 1, y) { pairs += 1; alike += (n == k) as i32; }
    } }
    println!("{all} tiles of flowers, {kinds:?}; {alike} of {pairs} beside their own kind");
    assert!(all > 60 && kinds.iter().filter(|n| **n > 6).count() >= 3 && alike * 10 > pairs * 7);
}

/// Every grain of a garden's plant hangs on its foot, or it would fall at the first touch; and none is dearer than a tree.
#[test]
fn what_is_planted_holds_together() {
    use gem_matter::Figure::*;
    for f in [Cabbage, Herbs, Sunflower, SunflowerLow, Beans, Trellis, Well, Wicket] {
        let p = gem_matter::plan(f);
        let loose = adrift(f);
        println!("{f:?}: {} grains, {loose} loose, {:?}", p.slots.len(), p.size);
        assert!(loose * 50 <= p.slots.len(), "{f:?}: {loose} of {} hang on nothing", p.slots.len());
        assert!(p.slots.len() < 9000, "{f:?}");
    }
}

#[test]
fn it_is_cut_by_a_blade_and_eaten_by_fire() {
    let mut w = above();
    w.player.weapon = Weapon::ALL[0];
    for kind in [ThingKind::Cabbage, ThingKind::Trellis, ThingKind::Sunflower] {
        let i = nearest(&w, kind, WELL);
        let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
        // From whichever side there is room on.
        let (from, face) = if w.floor.tile(x, y + 0.9).open() { (y + 0.9, -std::f32::consts::FRAC_PI_2) } else { (y - 0.9, std::f32::consts::FRAC_PI_2) };
        for _ in 0..40 {
            if w.floor.things[i].gone { break; }
            stand(&mut w, (x, from), face);
            w.step(&Input { attack: true, aim: Some(face), pitch: -0.5, ..Default::default() });
            run(&mut w, 0.7, Input::default());
        }
        let left = w.props.iter().find(|p| p.thing == i).map_or(0, |p| p.body.left as usize);
        let whole = gem_matter::plan(stance(&w.floor.things[i]).unwrap().0).slots.len();
        assert!(w.floor.things[i].gone || left * 3 < whole * 2, "{kind:?} stands: {left} of {whole}");
    }
    let i = nearest(&w, ThingKind::Beans, WELL);
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
    stand(&mut w, (WELL.0, WELL.1 + 2.), 0.);
    w.lab_light(x, y);
    run(&mut w, 40., Input::default());
    assert!(w.floor.things[i].gone, "beans burn");
}

#[test]
fn the_wall_can_be_broken_through() {
    let mut w = above();
    let (x, y) = (KITCHEN_AT.0 + 12, KITCHEN_AT.1 + 5);
    let i = (y * w.floor.w + x) as usize;
    assert!(w.floor.flags[i] & SOLID != 0);
    for k in 0..60 * 60 { if w.floor.flags[i] & SOLID == 0 { println!("open after {:.1} s", k as f32 / 60.); return; } stand(&mut w, (x as f32 - 0.5, y as f32 + 0.5), 0.); w.step(&Input { attack: k % 10 == 0, aim: Some(0.), ..Default::default() }); }
    panic!("it holds");
}

#[test]
fn the_seed_rotates_the_beds_and_keeps_a_path_to_water() {
    let (mut planted, mut arches) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for seed in 1..=16 {
        let mut f = Floor::land(seed);
        for p in STACKED { let i = f.idx(p.0, p.1); f.flags[i] = 0; }
        let tile = f.idx(GATE.0, GATE.1);
        assert_eq!(f.room_at[tile], Spot::GardenGate as i16, "seed {seed}: the arch has its own structure");
        assert_eq!(f.faced(tile), gem_matter::Stuff::Stone);
        arches.insert(f.ceil[tile].to_bits());
        let d = f.steps(GATE);
        assert_ne!(d[f.idx(WELL.0, WELL.1 + 1.)], u16::MAX, "seed {seed}");
        planted.insert(f.things.iter().filter(|t| is_garden(t.kind)).map(|t| (t.kind as usize, t.x as i32, t.y as i32)).collect::<Vec<_>>());
    }
    assert_eq!(planted.len(), 16);
    assert!(arches.len() > 1, "the seeds choose different roof heights");
}

#[test]
fn sunflowers_keep_one_lantern_refill_through_a_trip_below() {
    use gem_core::home::Home;
    use gem_core::tuning::{OIL_MAX, garden_work::*};
    use gem_core::Delver;
    use gem_matter::Stuff;

    let mut w = World::above_as(7, Delver::ALL[0], 2, Home::from_text("above1 road=1"), Default::default());
    let i = w.floor.things.iter().find(|t| t.kind == ThingKind::Trellis).unwrap().id;
    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y + 0.9);
    let face = -std::f32::consts::FRAC_PI_2;
    let act = |w: &mut World, use_, low| {
        w.step(&Input { aim: Some(face), use_, low, ..Default::default() });
        w.events.clear();
    };
    let say = |w: &World, phrase: &str, can| {
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok == can && p.text.contains(phrase)), "expected {phrase:?}, got {:?}", w.prompt);
    };
    let wood = |w: &World| w.player.craft.store.of(Stuff::Wood);
    w.lab_stand(x, y);
    w.sky.fix(Some(FAIR));
    act(&mut w, false, true);
    for _ in 0..30 { act(&mut w, false, false); }
    say(&w, "Sow sunflowers for lamp oil", false);
    act(&mut w, true, false);
    assert_eq!(w.floor.things[i].t, 0.);
    w.lab_store(Stuff::Wood, SUNFLOWER_WOOD + WOOD);
    w.sky.fix(Some(Weather { warm: -1., ..FAIR }));
    act(&mut w, false, false);
    say(&w, "Sunflowers need warm soil", false);
    act(&mut w, true, false);
    assert_eq!(wood(&w), SUNFLOWER_WOOD + WOOD);
    w.sky.fix(Some(FAIR));
    act(&mut w, false, false);
    say(&w, "Sow sunflowers for lamp oil", true);
    act(&mut w, true, false);
    let paid = w.floor.things[i].t;
    assert!(paid > SUNFLOWER_EARLY - 1. && paid <= SUNFLOWER_EARLY);
    assert_eq!(wood(&w), WOOD);
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    assert_eq!((w.floor.things[i].t, wood(&w)), (paid, WOOD));

    w.lab_under();
    w.phase = Phase::Play;
    for _ in 0..60 { w.step(&Input::default()); }
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    w.lab_up();
    w.phase = Phase::Play;
    assert_eq!(w.floor.things[i].t, paid);
    w.lab_stand(x, y);
    w.sky.fix(Some(Weather { warm: -1., ..FAIR }));
    for _ in 0..60 { act(&mut w, false, false); }
    say(&w, "Sunflowers need warm soil", false);
    assert_eq!(w.floor.things[i].t, paid);
    w.sky.fix(Some(FAIR));
    for _ in 0..(SUNFLOWER_EARLY * 60.) as u32 + 3 { act(&mut w, false, false); }
    say(&w, "Tend the sunflowers", true);
    let things = w.floor.things.len();
    act(&mut w, true, false);
    for _ in 0..(SUNFLOWER_LATE * 60.) as u32 + 3 { act(&mut w, false, false); }
    let flower = w.floor.things[things..].iter().find(|t| t.kind == ThingKind::Sunflower && !t.gone).unwrap().id;
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    assert!(!w.floor.things[flower].gone);
    w.sky.fix(Some(FAIR));
    w.lab_stand(x, y);

    let mut smashed = w.clone();
    smashed.smash_for_tools(flower);
    smashed.player.oil = 0.;
    act(&mut smashed, true, false);
    assert_eq!(smashed.player.oil, 0., "destroyed sunflowers cannot give oil");
    smashed.finish_ahead();

    w.player.gear.fuel = Stuff::Tallow;
    w.player.oil = 1.;
    act(&mut w, true, false);
    say(&w, "empty reservoir", false);
    assert!(!w.floor.things[flower].gone);
    w.player.gear.fuel = Stuff::Oil;
    w.player.oil = OIL_MAX - SUNFLOWER_OIL + 1.;
    act(&mut w, false, false);
    act(&mut w, true, false);
    say(&w, "Leave room", false);
    assert!(!w.floor.things[flower].gone);

    w.player.oil = OIL_MAX - SUNFLOWER_OIL;
    act(&mut w, false, false);
    say(&w, "Press sunflower seeds", true);
    act(&mut w, true, false);
    assert_eq!(w.player.oil, OIL_MAX);
    assert!(w.floor.things[flower].gone);
    let mut diving = w.clone();
    diving.lab_under();
    assert_eq!((diving.player.gear.fuel, diving.player.oil), (Stuff::Oil, OIL_MAX));
    diving.finish_ahead();
    w.finish_ahead();
    let mut w = World::resume(&w.save_exact()).unwrap();
    w.sky.fix(Some(FAIR));
    w.lab_stand(x, y);
    w.player.oil = 0.;
    w.lab_store(Stuff::Wood, WOOD);
    if w.player.motion.low {
        act(&mut w, false, true);
        for _ in 0..30 { act(&mut w, false, false); }
    }
    act(&mut w, false, false);
    say(&w, "Mulch and sow the herb bed", true);
    act(&mut w, true, false);
    assert_eq!((w.player.oil, wood(&w)), (0., 0));
    assert!(w.floor.things[flower].gone);
    w.audit().unwrap();
    w.finish_ahead();
}

#[test]
fn the_herb_bed_waits_while_the_yard_sleeps_and_brews_one_potion() {
    use gem_core::garden::KITCHEN_AT;
    use gem_core::home::Home;
    use gem_core::tuning::garden_work::{EARLY, LATE, WOOD};
    use gem_core::{Delver, Item};
    use gem_matter::Stuff;
    let seed = 7;
    let mut w = World::above_as(seed, Delver::ALL[0], 2, Home::from_text("above1 road=1"), Default::default());
    assert!(!w.ways.stays, "the funded yard is kept in an ordinary run");
    w.sky.fix(Some(FAIR));
    let bed = |w: &World| w.floor.things.iter().find(|t| t.kind == ThingKind::Trellis).unwrap().id;
    let i = bed(&w);
    let at = (w.floor.things[i].x, w.floor.things[i].y);
    assert_eq!(at.1 as i32, KITCHEN_AT.1 + 1);
    let face = -std::f32::consts::FRAC_PI_2;
    let here = |w: &mut World| { w.lab_stand(at.0, at.1 + 0.9); };
    let act = |w: &mut World, use_| w.step(&Input { aim: Some(face), use_, ..Default::default() });
    let say = |w: &World, phrase: &str, can| {
        assert!(w.prompt.as_ref().is_some_and(|p| p.ok == can && p.text.contains(phrase)), "expected {phrase:?}, got {:?}", w.prompt);
    };
    let waits = |w: &World| w.floor.things[bed(w)].t;
    let count = |w: &World| w.player.items.iter().filter(|i| **i == Item::Healing).count();
    let herbs = |w: &World| w.floor.things.iter().filter(|t| t.kind == ThingKind::Herbs && !t.gone).count();

    here(&mut w);
    act(&mut w, false);
    say(&w, &format!("0/{WOOD} wood"), false);
    act(&mut w, true);
    assert_eq!(waits(&w), 0.);
    let crate_at = (59.5, 56.5);
    assert!(w.floor.things.iter().any(|t| t.kind == ThingKind::Crate && !t.gone && (t.x, t.y) == crate_at));
    w.lab_stand(crate_at.0, crate_at.1 - 1.1);
    for n in 0..420 {
        w.step(&Input { aim: Some(std::f32::consts::FRAC_PI_2), pitch: -0.5, attack: n < 240 && n % 60 == 0, ..Default::default() });
        w.events.clear();
        if w.player.craft.store.of(Stuff::Wood) >= WOOD { break; }
    }
    let stock = w.player.craft.store.of(Stuff::Wood);
    assert!(stock >= WOOD, "the intact yard crate gave {stock} wood");
    here(&mut w);
    act(&mut w, true);
    assert_eq!(w.player.craft.store.of(Stuff::Wood), stock - WOOD);
    say(&w, "Cuttings are taking root", false);

    let warm = waits(&w);
    assert!(warm > EARLY - 1. && warm <= EARLY, "{warm}");
    w.sky.fix(Some(Weather { warm: -5., ..FAIR }));
    for _ in 0..60 { act(&mut w, false); }
    say(&w, "Wait for a thaw", false);
    assert_eq!(waits(&w), warm);
    w.sky.fix(Some(FAIR));
    for _ in 0..60 { act(&mut w, false); }
    let elapsed = waits(&w);
    assert!(elapsed > 0. && elapsed < warm);
    let left = w.player.craft.store.of(Stuff::Wood);
    w.finish_ahead();
    w = World::resume(&w.save_exact()).unwrap();
    assert_eq!(waits(&w), elapsed);
    assert_eq!(w.player.craft.store.of(Stuff::Wood), left);

    w.lab_under();
    w.phase = Phase::Play;
    for _ in 0..120 { w.step(&Input::default()); }
    w.finish_ahead();
    w = World::resume(&w.save_exact()).unwrap();
    w.lab_up();
    w.phase = Phase::Play;
    assert_eq!(w.depth, 0);
    assert_eq!(waits(&w), elapsed, "time passed below but the bed slept");
    here(&mut w);
    w.sky.fix(Some(FAIR));
    for _ in 0..=(EARLY * 60.) as u32 { act(&mut w, false); }
    say(&w, "Tend the herb bed", true);
    let old = herbs(&w);
    let things_before = w.floor.things.len();
    act(&mut w, true);
    say(&w, "Herbs are growing", false);
    for _ in 0..(LATE * 60.) as u32 + 3 { act(&mut w, false); }
    say(&w, "Brew a Potion of Healing", true);
    assert_eq!(herbs(&w), old + 1);
    w.finish_ahead();

    let crop = w.floor.things.iter().find(|t| t.id >= things_before && t.kind == ThingKind::Herbs && !t.gone).unwrap().id;
    let mut smashed = w.clone();
    smashed.smash_for_tools(crop);
    let had = count(&smashed);
    act(&mut smashed, true);
    assert_eq!(herbs(&smashed), old);
    assert_eq!(count(&smashed), had, "destroyed herbs cannot be picked");
    smashed.finish_ahead();

    let mut w = World::resume(&w.save_exact()).unwrap();
    w.sky.fix(Some(FAIR));
    here(&mut w);
    w.player.items.resize(w.player.slots, Item::Bomb);
    act(&mut w, true);
    say(&w, "Make room for a Potion of Healing", false);
    assert_eq!(herbs(&w), old + 1);
    w.player.items.pop().expect("a full bag");
    let had = count(&w);
    act(&mut w, true);
    assert_eq!((herbs(&w), count(&w)), (old, had + 1));
    act(&mut w, true);
    assert_eq!(count(&w), had + 1);
    assert!(w.knows(Item::Healing));
    w.audit().unwrap();
    w.finish_ahead();
    let mut back = World::resume(&w.save_exact()).unwrap();
    back.sky.fix(Some(FAIR));
    here(&mut back);
    act(&mut back, true);
    assert_eq!((herbs(&back), count(&back)), (old, had + 1));
    let place = back.player.find(Item::Healing).unwrap();
    back.lab_under();
    assert_eq!(back.player.at(place), Some(Item::Healing), "brewed in the garden and still in the satchel below");
    back.phase = Phase::Play;
    back.player.lives = back.player.max_lives - 1;
    back.step(&Input { slot: place as u8 + 1, ..Default::default() });
    for _ in 0..gem_core::tuning::item_use::DRINK.1 { back.step(&Input::default()); }
    assert_eq!(back.player.lives, back.player.max_lives);
    assert_eq!(count(&back), had);
    assert!(back.player.at(place).is_none());
    back.audit().unwrap();
    back.finish_ahead();
}
