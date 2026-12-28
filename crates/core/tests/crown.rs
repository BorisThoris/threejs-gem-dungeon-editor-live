//! The last fight follows from what the Crown Warden is made of and what is in the room with it.

use gem_core::bot::Bot;
use gem_core::map::{MobKind, ThingKind};
use gem_core::minds::Move;
use gem_core::*;
use gem_matter::{Stuff, Zone};

fn crown(w: &World) -> &Mob { w.mobs.iter().find(|m| m.kind == MobKind::Crown).unwrap() }

/// What the room is worth to somebody who then only hacks away: the middle one of twelve fights.
#[test]
#[ignore = "a measurement"]
fn what_the_room_is_worth() {
    let tub = |w: &mut World, north: bool| { if (w.time - 7.).abs() < 0.01 && let Some(i) = w.floor.things.iter().position(|t| t.kind == ThingKind::Tub && !t.gone && (t.y < 10.) == north) { w.lab_break(i); } };
    let snuff = |w: &mut World| for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Brazier) { t.on = false; };
    let ways: [(&str, &dyn Fn(&mut World)); 4] = [("nothing", &|_| {}), ("a dam", &|w| tub(w, true)), ("a dam and no braziers", &|w| { tub(w, true); snuff(w); }), ("water on its feet", &|w| tub(w, false))];
    for (name, what) in ways {
        let mut all: Vec<_> = (0..12).map(|seed| fight(seed, 0, Weapon::Sword, &[], what)).collect();
        all.sort_by(|a, b| a.took.total_cmp(&b.took));
        println!("room, {name}: {:.0}s ({:.0} to {:.0}), blows {:.1}, won {}, lives lost {}", all[6].took, all[0].took, all[11].took, all.iter().map(|g| g.blows + g.rams).sum::<u32>() as f32 / 12., all.iter().filter(|g| g.won).count(), all.iter().map(|g| 3 - g.lives).sum::<i32>());
    }
}

/// How a fight goes, as the bot has it.
#[test]
#[ignore = "a measurement"]
fn how_it_goes() {
    for seed in 0..12 {
        let mut w = World::lab_crown(seed, 0);
        if seed % 2 == 0 { w.player.weapon = Weapon::Axe; w.player.weapons.push(Weapon::Axe); }
        let mut bot = Bot::new(true);
        println!("--- {seed} {:?}", w.player.weapon);
        while w.phase != Phase::Won && w.phase != Phase::Lost && w.time < 240. {
            let i = bot.play(&w);
            w.step(&i);
            let evs = std::mem::take(&mut w.events);
            let b = w.boss.as_ref();
            for e in &evs {
                let what = match e.kind { Ev::CrownLoses => format!("loses {:?}", Zone::ALL[e.n as usize]), Ev::CrownReels => format!("ram {}", e.n), Ev::Hurt => format!("HURT at {:.1},{:.1} from {:.1},{:.1} arena {}", w.player.x, w.player.y, e.x, e.y, w.arena.is_some()), Ev::PillarGives => "pillar".into(), Ev::Quench => "quench".into(), _ => continue };
                println!("{:5.1} hp {:?} fed {:?} {what}", w.time, b.map(|b| b.hp), b.map(|b| b.crown.fed));
            }
        }
        println!("{:?} by {} after {:.0}s, lives {}", w.phase, w.ended_by, w.time, w.player.lives);
    }
}

/// Goes for one plate after another, in the order given, and is otherwise the bot.
fn aims(w: &World, i: &mut Input, order: &[Zone]) {
    let m = crown(w);
    let Some(z) = order.iter().find(|z| m.body.cover(**z) > 0.) else { return };
    // The side of it that is turned outward, where nothing else it wears is in the way.
    let at = w.lab_plate(m, *z);
    let at = (at.0 + (at.0 - m.x) * 0.25, at.1 + (at.1 - m.y) * 0.25, at.2 + if *z == Zone::Heart { 0. } else { 0.12 });
    let (dx, dy) = (at.0 - w.player.x, at.1 - w.player.y);
    i.aim = Some(dy.atan2(dx));
    i.pitch = (at.2 - 1.25f32).atan2(dx.hypot(dy).max(0.4));
}
struct Went { won: bool, took: f32, lives: i32, off: Vec<Zone>, rams: u32, blows: u32, hurts: Vec<String> }
fn fight(seed: u32, cycle: u32, weapon: Weapon, order: &[Zone], mut also: impl FnMut(&mut World)) -> Went {
    let mut w = World::lab_crown(seed, cycle);
    if weapon != Weapon::Sword { w.player.weapon = weapon; w.player.weapons.push(weapon); }
    let (mut bot, mut g) = (Bot::new(true), Went { won: false, took: 0., lives: 0, off: vec![], rams: 0, blows: 0, hurts: vec![] });
    while w.phase != Phase::Won && w.phase != Phase::Lost && w.time < 240. {
        also(&mut w);
        let mut i = bot.play(&w);
        if w.boss.is_some() { aims(&w, &mut i, order); }
        w.step(&i);
        for e in std::mem::take(&mut w.events) { match e.kind { Ev::CrownLoses => g.off.push(Zone::ALL[e.n as usize]), Ev::CrownReels if e.n == 0. => g.rams += 1, Ev::BossStrike => g.blows += 1, Ev::Hurt => g.hurts.push(format!("{:.0}s {:.1},{:.1} from {:.1},{:.1} {:?}{}{}", w.time, w.player.x, w.player.y, e.x, e.y, w.boss.as_ref().map(|b| (b.crown.by, b.outer)), if w.arena.is_some() { " blazing" } else { "" }, if w.boss.as_ref().is_some_and(|b| b.crown.running()) { " running" } else { "" })), _ => {} } }
    }
    (g.won, g.took, g.lives) = (w.phase == Phase::Won, w.time, w.player.lives);
    g
}

/// Three ways through it, and the plain one.
#[test]
#[ignore = "a measurement"]
fn the_orders() {
    use Zone::*;
    for (name, order) in [("plain", &[][..]), ("arms", &[ArmL, ArmR, Head, Heart]), ("fire", &[Heart, Head, ArmL, ArmR]), ("crown", &[Head, ArmR, ArmL, Heart])] {
        for weapon in [Weapon::Sword, Weapon::Axe] {
            for seed in 0..6 { let g = fight(seed, 0, weapon, order, |_| {}); println!("{name} {weapon:?} {seed}: won {} in {:.0} lives {} rams {} blows {} off {:?} {:?}", g.won, g.took, g.lives, g.rams, g.blows, g.off, g.hurts); }
        }
    }
}

/// Lets the world go on, with the player kept whole, and hands on each step.
fn wait(w: &mut World, secs: f32, mut see: impl FnMut(&World)) { for _ in 0..(secs * 60.) as u32 { w.player.lives = 3; w.step(&Input::default()); see(w); w.events.clear(); } }
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
/// What it does in so long: slams, sweeps, and rams.
fn moves(w: &mut World, secs: f32) -> [u32; 3] {
    let mut n = [0; 3];
    let mut was = false;
    wait(w, secs, |w| { let b = w.boss.as_ref().unwrap(); if b.warning && !was { n[match b.crown.by { Move::Rake => 1, Move::Ram => 2, _ => 0 }] += 1; } was = b.warning; });
    n
}

#[test]
fn its_shoulders_carry_its_arms_and_its_arms_the_sweep() {
    let mut w = World::lab_crown(3, 0);
    stand(&mut w, 13.5, 15.);
    let whole = moves(&mut w, 40.);
    assert!(whole[0] > 1 && whole[1] > 1 && whole[2] == 0, "whole: {whole:?}");
    w.lab_unhang(Zone::ArmL);
    assert!(crown(&w).body.share(Zone::ArmL) < 0.05, "the arm goes with what it hung from");
    let one = moves(&mut w, 40.);
    assert!(one[1] > 1 && one[2] == 0, "with one arm it still sweeps: {one:?}");
    w.lab_unhang(Zone::ArmR);
    let none = moves(&mut w, 40.);
    assert!(none[1] == 0 && none[2] > 2, "without either: {none:?}");
}

#[test]
fn a_sweep_with_one_arm_is_longer_in_coming() {
    let tell = |off: bool| {
        let mut w = World::lab_crown(3, 0);
        stand(&mut w, 13.5, 15.);
        if off { w.lab_unhang(Zone::ArmL); }
        let (mut now, mut most) = (0., 0f32);
        wait(&mut w, 40., |w| { let b = w.boss.as_ref().unwrap(); now = if b.warning && b.crown.by == Move::Rake { now + 1. / 60. } else { 0. }; most = most.max(now); });
        most
    };
    let (two, one) = (tell(false), tell(true));
    assert!(one > two + 0.25, "{two} with two, {one} with one");
}

#[test]
fn what_comes_off_it_lies_there_whole_and_flat() {
    let mut up = vec![];
    // Off all at once, and one by one after it has moved about for a while.
    for k in 0..12 {
        let mut w = World::lab_crown(k, 0);
        wait(&mut w, k as f32 * 0.7, |_| {});
        let all = [Zone::ArmL, Zone::ArmR, Zone::Heart, Zone::Head];
        for z in all {
            if k > 0 { wait(&mut w, 0.4, |_| {}); }
            w.lab_unhang(z);
        }
        assert!(w.lost.len() >= 4, "{}", w.lost.len());
        let mut long = 0;
        while w.lost.iter().any(|l| !l.rests) && long < 600 { wait(&mut w, 1. / 30., |_| {}); long += 2; }
        assert!(long < 420, "{:?}", w.lost.iter().map(|l| (l.rests, l.at, l.t)).collect::<Vec<_>>());
        for l in &w.lost { up.push(l.at.2); }
    }
    up.sort_by(f32::total_cmp);
    println!("middles: {:.2} to {:.2}, {} over 0.7 of {}: {:.2?}", up[0], up[up.len() - 1], up.iter().filter(|u| **u > 0.7).count(), up.len(), &up[up.len() - 12..]);
    assert!(up[up.len() - 1] < 0.7);
}

#[test]
fn with_its_breast_open_slag_runs_out_of_it() {
    let before = |open: bool| {
        let mut w = World::lab_crown(3, 0);
        // No channel, so that all there is of it is its own.
        w.floor.things.iter_mut().find(|t| t.kind == ThingKind::Forge).unwrap().gone = true;
        stand(&mut w, 13.5, 15.);
        if open { w.lab_unhang(Zone::Heart); }
        let mut most = 0f32;
        wait(&mut w, 12., |w| { let deep = (0..60).flat_map(|x| (0..60).map(move |y| (6. + x as f32 / 4., 7. + y as f32 / 4.))).filter_map(|(x, y)| w.pools.at(x, y)).filter(|p| p.0 == Stuff::Slag).map(|p| p.1).sum(); most = most.max(deep); });
        most
    };
    let (shut, open) = (before(false), before(true));
    assert!(shut < 0.01 && open > 2., "{shut} shut, {open} open");
}

#[test]
fn without_its_crown_it_goes_by_what_it_hears() {
    let struck = |loud: bool| {
        let mut w = World::lab_crown(3, 0);
        stand(&mut w, 13.5, 15.);
        w.lab_unhang(Zone::Head);
        assert!(crown(&w).blind());
        wait(&mut w, 3., |_| {});
        let mut n = 0;
        for k in 0..20 {
            // Whoever is quiet does not stay where they were last known to be.
            if !loud { let (x, y) = if crown(&w).x > 13.5 { (7.5, 9.5 + (k % 2) as f32 * 8.) } else { (19.5, 9.5 + (k % 2) as f32 * 8.) }; stand(&mut w, x, y); }
            if loud { let i = Input { attack: true, aim: Some(1.6), ..Default::default() }; w.player.lives = 3; w.step(&i); }
            wait(&mut w, 1., |w| n += w.events.iter().filter(|e| e.kind == Ev::BossStrike).count());
        }
        n
    };
    // One at where it last knew somebody to be, and then it has to find them.
    let (quiet, loud) = (struck(false), struck(true));
    assert!(quiet <= 1 && loud > quiet + 1, "{quiet} quiet, {loud} loud");
}

/// Behind a pillar, and it comes.
fn rammed(pillar: bool) -> (i32, bool, bool) {
    let mut w = World::lab_crown(3, 0);
    for z in [Zone::ArmL, Zone::ArmR] { w.lab_unhang(z); }
    // Nor any roof that rested on them.
    if !pillar { for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Pillar) { t.gone = true; } w.building.rests.clear(); }
    // The pillar at 16.5, 16.5 is between them.
    let hp = crown(&w).hp;
    let (mut fell, mut hit) = (false, false);
    for _ in 0..60 * 40 {
        stand(&mut w, 17.4, 17.7);
        w.player.lives = 3;
        w.step(&Input::default());
        fell |= w.events.iter().any(|e| e.kind == Ev::RoofFall);
        w.events.clear();
        hit |= w.mobs.iter().any(|m| m.kind == MobKind::Crown && m.hp < hp);
        if w.boss.is_none() || fell { break; }
    }
    (hp - w.boss.as_ref().map_or(0, |b| b.hp), fell, hit)
}
#[test]
fn a_pillar_it_runs_into_comes_down_on_it() {
    let (hurt, fell, _) = rammed(true);
    assert!(fell && hurt >= 5, "{hurt} of its health, and the roof {fell}");
    let (hurt, fell, _) = rammed(false);
    assert!(!fell && hurt == 0, "without one: {hurt}, {fell}");
}

/// Feeds it, then does something, and says what it was fed before and after.
fn fed(what: impl Fn(&mut World)) -> (f32, f32, World) {
    let mut w = World::lab_crown(3, 0);
    stand(&mut w, 7.5, 13.);
    wait(&mut w, 6., |_| {});
    let was = w.boss.as_ref().unwrap().crown.fed;
    what(&mut w);
    wait(&mut w, 1., |_| {});
    let now = w.boss.as_ref().unwrap().crown.fed;
    (was, now, w)
}
#[test]
fn what_feeds_it_can_be_cut_off() {
    let (was, now, _) = fed(|_| {});
    assert!(was > 0.95 && now > 0.95, "{was} {now}");
    let tub = |w: &World| w.floor.things.iter().position(|t| t.kind == ThingKind::Tub && t.y < 10.).unwrap();
    // The tub by the channel is there for the breaking.
    let (_, now, mut w) = fed(|w| {
        let i = tub(w);
        let (x, y) = { let t = &w.floor.things[i]; (t.x, t.y) };
        // Whoever strikes at it goes on looking at it until the blow is there.
        for _ in 0..8 {
            stand(w, x + 0.9, y);
            let (aim, pitch) = w.lab_sight(i);
            for k in 0..51 { w.step(&Input { attack: k == 0, aim: Some(aim), pitch, ..Default::default() }); }
        }
    });
    assert!(w.floor.things[tub(&World::lab_crown(3, 0))].gone, "the tub broke");
    assert!(now < 0.45 && w.boss.as_ref().unwrap().crown.dam.is_some(), "the channel has set: {now}");
    wait(&mut w, 20., |_| {});
    assert!(w.boss.as_ref().unwrap().crown.fed < 0.45, "and stays so");
}
/// It keeps to its channel for as long as the fight may last, and a little water thrown on it is a dam and not a delta.
#[test]
fn the_channel_keeps_its_course() {
    let slag = |w: &World| w.pools.all_of(Stuff::Slag);
    let wide = |w: &World| {
        let (f, c) = (w.floor.things.iter().find(|t| t.kind == ThingKind::Forge).unwrap(), crown(w));
        let (dx, dy) = (c.x - f.x, c.y - f.y);
        w.pools.cells.iter().filter(|c| c.stuff == Stuff::Slag).map(|c| { let p = w.pools.spot(c.at); ((p.0 - f.x) * dy - (p.1 - f.y) * dx).abs() / dx.hypot(dy) }).fold(0., f32::max)
    };
    let (_, now, mut w) = fed(|_| {});
    let (had, was) = (slag(&w), wide(&w));
    assert!(now > 0.95 && had > 4. && was < 1.2, "{now} {had} {was}");
    w.mobs.retain(|m| m.kind == MobKind::Crown);
    wait(&mut w, 40., |_| {});
    println!("slag {had} then {}, {was} wide then {}", slag(&w), wide(&w));
    assert!(slag(&w) < had * 1.5 + 4.);
    let (x, y) = { let (f, b) = (w.floor.things.iter().find(|t| t.kind == ThingKind::Forge).unwrap(), w.boss.as_ref().unwrap()); (f.x + (b.x - f.x) * 0.5, f.y + (b.y - f.y) * 0.5) };
    let before = slag(&w);
    w.lab_pour(Stuff::Water, x, y);
    wait(&mut w, 1., |_| {});
    assert!(w.boss.as_ref().unwrap().crown.dam.is_some(), "a dam");
    wait(&mut w, 15., |_| {});
    assert!(slag(&w) <= before + 1., "{before} then {}", slag(&w));
    w.audit().unwrap();
}
#[test]
fn a_brazier_put_out_feeds_it_no_more() {
    let (was, now, _) = fed(|w| { for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Brazier) { t.on = false; } });
    assert!((was - now - 0.4).abs() < 0.01, "{was} {now}");
}
#[test]
fn starved_it_is_slower_and_what_is_struck_off_stays_off() {
    let run = |dry: bool| {
        let mut w = World::lab_crown(3, 0);
        if dry { for t in w.floor.things.iter_mut().filter(|t| matches!(t.kind, ThingKind::Brazier | ThingKind::Forge)) { (t.on, t.gone) = (false, t.kind == ThingKind::Forge); } }
        stand(&mut w, 7.5, 13.);
        wait(&mut w, 6., |_| {});
        // One ball at its back.
        w.lab_shoot_crown(Zone::Torso, 2);
        let worn = crown(&w).body.worn;
        let blows = moves(&mut w, 60.).iter().sum::<u32>();
        (blows, crown(&w).body.worn as i32 - worn as i32)
    };
    let (fed, dry) = (run(false), run(true));
    assert!(fed.0 >= dry.0 + 3, "{fed:?} fed, {dry:?} dry");
    assert!(fed.1 > 50 && dry.1 == 0, "{fed:?} fed, {dry:?} dry");
}

#[test]
fn water_on_its_hot_iron_makes_it_brittle() {
    let run = |hot: bool, wet: bool| {
        let mut w = World::lab_crown(3, 0);
        if !hot { for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Forge) { t.gone = true; } }
        stand(&mut w, 7.5, 13.);
        w.lab_shoot_crown(Zone::Torso, 1);
        wait(&mut w, 14., |_| {});
        if wet { let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Tub && t.x > 15. && t.y > 12.).unwrap(); w.lab_break(i); }
        wait(&mut w, 1.5, |_| {});
        let brittle = crown(&w).body.skin.iter().filter(|s| s.held && s.frail > 0).count();
        let had = crown(&w).body.worn;
        w.lab_shoot_crown(Zone::Torso, 2);
        (brittle, had - crown(&w).body.worn)
    };
    let (dry, wet, cold) = (run(true, false), run(true, true), run(false, true));
    assert!(dry.0 == 0 && cold.0 == 0, "{dry:?} dry, {cold:?} cold");
    assert!(wet.0 > 500, "{wet:?}");
    println!("two balls: {} dry, {} wet", dry.1, wet.1);
    assert!(wet.1 as f32 > dry.1 as f32 * 1.3, "two balls take {} dry and {} wet", dry.1, wet.1);
}

/// No order is the right one, and none is needed.
#[test]
fn it_falls_in_any_order() {
    use Zone::*;
    for order in [&[][..], &[ArmL, ArmR, Head, Heart], &[Heart, Head, ArmL, ArmR], &[Head, ArmR, ArmL, Heart]] {
        let went: Vec<_> = (0..6).map(|seed| fight(seed, 0, Weapon::Sword, order, |_| {})).collect();
        let won = went.iter().filter(|g| g.won).count();
        assert!(won >= 5, "{order:?}: {won} of 6");
        // It was the order that was meant.
        if let Some(z) = order.first() { assert!(went.iter().filter(|g| g.off.first() == Some(z)).count() >= 4, "{:?}", went.iter().map(|g| &g.off).collect::<Vec<_>>()); }
    }
}
/// On a later round it has as much more health as everything else has, and even the worst way through it ends: an edge that is
/// all but gone, nobody who does anything clever, and all of its fire.
#[test]
fn it_ends_on_later_rounds_too() {
    // Water is the clever way through, and a wide cut opens a tub that merely stands near: here there is none.
    let dry = |w: &mut World| for t in w.floor.things.iter_mut().filter(|t| t.kind == ThingKind::Tub) { t.gone = true; };
    let took = |cycle: u32, dull: f32| { let g = fight(4, cycle, Weapon::Sword, &[], |w| { w.player.lives = 99; dry(w); if dull > 0. && w.time < 0.02 { w.lab_gear(dull, false, false); } }); assert!(g.won, "cycle {cycle}, {dull}: not in {}", g.took); g.took };
    let (first, second, third, worst) = (took(0, 0.), took(1, 0.), took(2, 0.), took(2, 1.));
    println!("cycles: {first:.0} {second:.0} {third:.0}, and dull {worst:.0}");
    assert!(second > first * 1.4 && third > second * 1.4 && worst < 220.);
}
/// A run left in front of it is taken up in front of it.
#[test]
fn a_save_at_its_door_loads() {
    let w = World::lab_crown(9, 0);
    let mut on = World::resume(w.checkpoint()).expect("it loads");
    assert!(on.boss.is_some() && on.mobs.iter().any(|m| m.kind == MobKind::Crown));
    wait(&mut on, 5., |_| {});
    assert!(on.boss.as_ref().unwrap().crown.fed > 0.9);
}

/// One blow of a sword, from close by and from further off, takes most from the plate it is meant for.
#[test]
fn a_blow_lands_where_one_looks() {
    for z in [Zone::Head, Zone::ArmL, Zone::ArmR, Zone::Heart] {
        for back in [1.6, 2.] {
            let mut w = World::lab_crown(3, 0);
            wait(&mut w, 4., |_| {});
            stand(&mut w, 13.5, 12.5 + back);
            for m in &mut w.mobs { m.face = std::f32::consts::FRAC_PI_2; m.set(Mode::Stagger); m.timer = 9.; }
            let mut i = Input { attack: true, ..Default::default() };
            aims(&w, &mut i, &[z]);
            for _ in 0..50 { w.step(&i); i.attack = false; }
            let p = gem_matter::plan(gem_matter::Figure::Crown);
            let off = |z: Zone| crown(&w).body.skin.iter().zip(&p.slots).filter(|(k, s)| !k.held && s.over == z && s.worn).count();
            let all: usize = Zone::ALL.into_iter().map(off).sum();
            assert!(off(z) > 60 && off(z) * 3 > all * 2, "{z:?} from {back}: {} of {all}", off(z));
        }
    }
}

/// Nothing it wears is what keeps it up.
#[test]
fn bare_it_still_stands() {
    let mut w = World::lab_crown(3, 0);
    for z in [Zone::Head, Zone::ArmL, Zone::ArmR, Zone::Heart, Zone::Torso] {
        w.lab_unhang(z);
        let m = w.mobs.iter().find(|m| m.kind == MobKind::Crown).unwrap();
        assert!(m.mode != Mode::Dead, "it fell with {z:?}");
    }
}

/// Its end is there to be looked at, and nothing that is still burning takes it back.
#[test]
fn it_is_seen_to_fall() {
    let mut w = World::lab_crown(3, 0);
    wait(&mut w, 4., |_| {});
    w.player.lives = 1;
    let at = (w.boss.as_ref().unwrap().x, w.boss.as_ref().unwrap().y);
    stand(&mut w, at.0, at.1 + 2.);
    for _ in 0..8 { w.lab_bomb(at.0, at.1 - 1.); }
    for m in &mut w.mobs { m.hp = 1; }
    let mut down = 0;
    for _ in 0..600 {
        w.step(&Input::default());
        if w.mobs.iter().all(|m| m.kind != MobKind::Crown || m.mode == Mode::Dead) && w.phase == Phase::Play { down += 1; w.lab_light(w.player.x, w.player.y); }
        if matches!(w.phase, Phase::Won | Phase::Lost) { break; }
    }
    assert!(w.phase == Phase::Won && w.player.lives > 0 && w.boss.is_none() && down > 90, "{:?} after {down}", w.phase);
    // And what it stood on is gone by then: one looks down, from the edge, and there is no way to fall.
    let gone: Vec<(f32, f32)> = w.gap().collect();
    assert!(gone.len() >= 4 && w.depth == tuning::FLOORS + 1, "{gone:?}");
    assert!(gone.iter().all(|g| (g.0 - w.player.x).abs().max((g.1 - w.player.y).abs()) > 1.), "{gone:?} under {:?}", (w.player.x, w.player.y));
}

/// Whoever walks at it all the while it is there, thrown on by a blast or not, is still on that floor when it is over.
#[test]
fn nobody_falls_into_the_gap() {
    for turn in 0..8 {
        let mut w = World::lab_crown(3 + turn, 0);
        wait(&mut w, 4., |_| {});
        let at = (w.boss.as_ref().unwrap().x, w.boss.as_ref().unwrap().y);
        let a = turn as f32 * std::f32::consts::FRAC_PI_4;
        stand(&mut w, at.0 + a.cos() * 2.4, at.1 + a.sin() * 2.4);
        for m in &mut w.mobs { m.hp = 1; }
        for _ in 0..8 { w.lab_bomb(at.0, at.1); }
        for n in 0..900 {
            w.player.lives = 9;
            let aim = Some((at.1 - w.player.y).atan2(at.0 - w.player.x));
            w.step(&Input { aim, mx: (at.0 - w.player.x) / 3., my: (at.1 - w.player.y) / 3., ..Default::default() });
            if n == 500 { w.lab_bomb(w.player.x * 1.4 - at.0 * 0.4, w.player.y * 1.4 - at.1 * 0.4); }
            assert_eq!(w.depth, tuning::FLOORS + 1);
            assert!(w.fallen.is_empty());
            if w.phase == Phase::Won { break; }
        }
        assert!(w.phase == Phase::Won && w.gap().count() > 0, "{turn}: {:?}", w.phase);
    }
}
