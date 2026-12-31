//! Attack edges queue a return and a finish. A held button repeats the ordinary blow.
use gem_core::{tuning::DT, World, Input, Act, Mode, Ev, Weapon::{self,*}, make::Make, map::{ThingKind, Biome}};
const UP: f32 = -std::f32::consts::FRAC_PI_2;
fn bay(a: Weapon) -> World {
    let mut w = World::lab(7);
    w.mobs.clear();
    let p = &mut w.player;
    (p.x,p.y,p.px,p.py,p.face,p.weapon,p.lamp_up) = (9.5,8.5,9.5,8.5,UP,a,false);
    if !p.weapons.contains(&a) { p.weapons.push(a); }
    w
}
fn tick(w: &mut World, input: Input) {
    w.events.clear();
    w.step(&Input { aim: Some(UP), ..input });
    w.audit().unwrap();
}
fn tap(w: &mut World) {
    tick(w,Input { attack:true, ..Default::default() });
    tick(w,Input::default());
}
fn wait(w: &mut World, n: usize) { for _ in 0..n { tick(w, Input::default()); } }
fn until(w: &mut World, n: u8) {
    for _ in 0..180 {
        if w.player.arms.beat == n && w.player.act == Act::Attack { return; }
        tick(w,Input::default());
    }
    panic!("{:?} did not reach {n}", w.player.weapon);
}
fn guard(w: &mut World, x: f32, y: f32) {
    w.lab_guard(x,y,false);
    let g = w.mobs.last_mut().unwrap();
    g.set(Mode::Stagger);
    g.timer = 40.;
}
fn land(w: &mut World) -> usize {
    for _ in 0..90 {
        tick(w,Input::default());
        if w.events.iter().any(|e| e.kind == Ev::Swing) { return w.events.iter().filter(|e| e.kind == Ev::Hit).count(); }
    }
    panic!("no stroke");
}
#[test]
fn three_clicks_and_no_fourth_even_after_loading() {
    for a in [Greatsword,Maul,Bill,Flail,Sword,Axe,Spear,Knife,Pick] {
        let mut w = bay(a);
        tap(&mut w); tap(&mut w); tap(&mut w);
        assert_eq!((w.player.arms.beat,w.player.arms.taps),(1,2),"{a:?}");
        let mut r = World::save_unpack(&w.save_pack()).0.unwrap();
        for now in [&mut w,&mut r] {
            until(now,2);
            assert!(now.player.working_arm().arc >= 48.);
            until(now,3);
            assert_eq!(now.player.arms.taps,0);
            let stop = now.player.ready_at;
            wait(now,160);
            assert_eq!(now.player.ready_at,stop);
            assert_eq!(now.player.arms.beat,0);
        }
        assert_eq!(w.save_differs(&r),None);
    }
}
#[test]
fn a_hold_a_pause_a_kick_or_a_change_of_grip_cannot_start_a_spin() {
    let mut w = bay(Greatsword);
    for _ in 0..150 { tick(&mut w,Input {attack:true,..Default::default()}); assert!(w.player.arms.beat < 2); }
    wait(&mut w,120);
    tap(&mut w); wait(&mut w,110); tap(&mut w);
    assert_eq!(w.player.arms.beat,1);
    tap(&mut w); tap(&mut w);
    tick(&mut w,Input {kick:true,..Default::default()});
    assert_eq!(w.player.arms.taps,0);
    wait(&mut w,22);
    assert!(w.equip(Sword).is_empty());
    assert_eq!((w.player.arms.beat,w.player.arms.taps),(0,0));
}
#[test]
fn the_return_sweeps_both_sides_but_the_wheel_reaches_behind() {
    for a in [Greatsword,Maul] {
        let mut w = bay(a);
        tap(&mut w); tap(&mut w); tap(&mut w);
        until(&mut w,2);
        guard(&mut w,8.4,7.9); guard(&mut w,10.6,7.9); guard(&mut w,9.5,9.9);
        assert_eq!(land(&mut w),2,"{a:?} back cut");
        until(&mut w,3);
        w.mobs.clear();
        for (x,y) in [(9.5,7.1),(8.1,8.5),(10.9,8.5),(9.5,9.9)] { guard(&mut w,x,y); }
        assert_eq!(land(&mut w),4,"{a:?} wheel");
        assert_eq!(w.player.face,UP);
        assert!(w.mobs.iter().all(|m| (m.x-9.5).hypot(m.y-8.5) > 1.4));
    }
}
#[test]
fn a_solid_stops_only_its_sector() {
    let mut w = bay(Greatsword);
    tap(&mut w); tap(&mut w); tap(&mut w);
    until(&mut w,3);
    // As high as the blade goes: a turn at this height passes over a crate.
    w.floor.add_thing(ThingKind::Pillar,9.5,7.5,0);
    guard(&mut w,9.5,6.7); guard(&mut w,8.3,8.5); guard(&mut w,10.7,8.5);
    let hp = w.mobs[0].hp;
    land(&mut w);
    assert_eq!(w.mobs[0].hp,hp);
    assert!(w.mobs[1..].iter().all(|m| m.hp < hp));
}
/// Three quick clicks are three blows for a body and one for a wall, which no chain gets through sooner.
#[test]
fn a_wall_ends_the_chain() {
    let blows = |a: Weapon, body: bool| {
        let mut w = World::lab_walls(5,Biome::Stone,1);
        w.mobs.clear();
        w.player.weapon = a;
        (w.player.x,w.player.y) = (6.3,8.25);
        if body { guard(&mut w,5.2,8.25); w.mobs[0].hp = 80; w.mobs[0].max_hp = 80; }
        let aim = Some(if body { std::f32::consts::PI } else { 0. });
        let mut n = 0;
        for k in 0..180 {
            w.events.clear();
            // A blow wakes who is dazed, and one that strikes back ends a chain too.
            for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 40.; }
            w.step(&Input { aim, attack: k < 6 && k % 2 == 0, ..Default::default() });
            n += w.events.iter().filter(|e| e.kind == Ev::Swing).count();
        }
        n
    };
    for a in [Sword,Axe,Greatsword] { assert_eq!((blows(a,true),blows(a,false)),(3,1),"{a:?}"); }
}
#[test]
fn one_inscription_for_the_entire_circle() {
    let mut w = bay(Greatsword);
    // Of iron: gem carries no mark to the edge.
    let mut m = (52..).map(|k| Make::roll(k,1,Greatsword)).find(|m| m.material() == gem_matter::Stuff::Iron).unwrap();
    m.set_enchant(1);
    w.player.loot.put(Greatsword,m);
    w.player.ether = 80.;
    tap(&mut w); tap(&mut w); tap(&mut w);
    until(&mut w,3);
    for (x,y) in [(9.5,7.2),(8.2,8.5),(10.8,8.5),(9.5,9.8)] {
        w.lab_guard(x,y,true);
        let g = w.mobs.last_mut().unwrap();
        g.hp = 80; g.max_hp = 80;
        g.set(Mode::Stagger); g.timer = 40.;
    }
    let before = w.player.ether;
    let mut single = w.clone();
    single.mobs.truncate(1);
    assert_eq!(land(&mut w),4);
    assert_eq!(land(&mut single),1);
    assert!(w.player.ether < before);
    assert_eq!(w.player.ether,single.player.ether);
}
#[test]
fn keep_clicking_through_recovery_to_start_the_next_chain() {
    for a in [Maul, Greatsword, Knife] {
        let mut w = bay(a);
        let mut beats = vec![];
        for k in 0..540 {
            let at = w.player.ready_at;
            tick(&mut w, Input { attack:k % 7 == 0, ..Default::default() });
            if w.player.ready_at > at { beats.push(w.player.arms.beat); }
            if beats.len() == 6 { break; }
        }
        assert_eq!(beats,[1,2,3,1,2,3],"{a:?}");
    }
}
#[test]
fn stagger_breaks_both_returns_and_heavy_keeps_its_own_stroke() {
    for a in [Greatsword, Maul] {
        let mut w = bay(a);
        tap(&mut w); tap(&mut w); tap(&mut w);
        w.player.act = Act::Hurt;
        w.player.act_t = 0.;
        wait(&mut w,1);
        assert_eq!((w.player.arms.beat,w.player.arms.taps),(0,0));
        wait(&mut w,80);
        tick(&mut w, Input { heavy:true, ..Default::default() });
        assert!(w.player.arms.heavy());
        assert_eq!(w.player.arms.beat,0);
        let (start,end,..) = gem_core::tuning::arms::stroke(a);
        assert_eq!(w.player.swing_times(),(start,end));
    }
}

/// What a sword and a maul take to land is what an arm of measured strength needs for them, and a maul weighs what its own grains do.
#[test]
fn a_cut_lands_as_soon_as_arms_can_bring_it_there() {
    use gem_matter::{Act as Do, Figure, Stuff, V, Zone, hands, plan, pose, sinew::wields::HAFT};
    /// What a sword weighs in kilograms, and how hard it is to turn about the grip. Estimated: see `sinew::wields`.
    const SWORD: (f32, f32) = (1.1, 0.088);
    /// How far a light cut turns, how hard two hands pull it round, and how hard the arms themselves are to turn: in radians, newton metres and
    /// kilogram metres squared. These give the times of a worked-out body for weapons of 0.09 to 2.6 of the last.
    const CUT: (f32, f32, f32) = (1.69, 45.4, 0.62);
    /// What a grain of brass weighs here, where one of iron weighs 3. The fittings of both weapons are drawn with the stuff of gold, and the game
    /// itself still weighs them as gold, 6. Real brass is some 1.08 times as heavy as iron. When brass is a stuff of its own this goes.
    const BRASS: f32 = 3.25;
    let grains = |f: Figure| -> Vec<(V, f32)> {
        let (p, mut parts) = (plan(f), vec![]);
        pose(f, Do::Idle, 0., &mut parts);
        let (at, turn) = hands::grip(f, Do::Idle, 0.);
        p.slots.iter().filter(|s| s.zone == Zone::Held).map(|s| (turn.back(parts[s.part as usize].put(s.at) - at), if s.stuff == Stuff::Gold { BRASS } else { s.stuff.weighs() })).collect()
    };
    let sum = |of: &[(V, f32)]| of.iter().map(|g| g.1).sum::<f32>();
    let maul = grains(Figure::ArmMaul);
    let sword = sum(&grains(Figure::ArmSword));
    let kilos = SWORD.0 / sword;
    let mass = sum(&maul) * kilos;
    // From its butt to the middle of its head it is as long as a real one, and turns about the middle of its grip.
    let butt = maul.iter().map(|g| g.0.2).fold(f32::MAX, f32::min);
    let iron: Vec<_> = maul.iter().copied().filter(|g| g.1 > 1.).collect();
    let head = iron.iter().map(|g| g.0.2 * g.1).sum::<f32>() / sum(&iron);
    let long = HAFT / (head - butt);
    let turns = maul.iter().map(|g| g.1 * kilos * (g.0.dot(g.0)) * long * long).sum::<f32>();
    let lands = |turns: f32| (2. * CUT.0 * (turns + CUT.2) / CUT.1).sqrt();
    println!("the grains of a sword weigh {sword:.0} and those of a maul {:.0}", sum(&maul));
    println!("a maul of {mass:.2} kg and {turns:.2} kg m2 lands after {:.3} s, a sword after {:.3} s", lands(turns), lands(SWORD.1));
    assert!((2.5..3.5).contains(&mass), "a maul of {mass} kg");
    for (a, turns) in [(Sword, SWORD.1), (Maul, turns)] {
        let (is, needs) = (a.info().windup, lands(turns));
        // What is known of arms is no more exact than a tenth.
        assert!((is - needs).abs() < needs * 0.1, "{a:?} lands after {is} s, and arms need {needs}");
    }
}

/// A cut is as slow as its weapon is heavy, and a thrust, which only pushes a weapon along itself, is not. Every blow answers: the weapon begins to
/// move at once, and as soon as the hand is free again a ward is up.
#[test]
fn a_heavier_weapon_lands_later_and_every_one_answers_at_once() {
    let mut last = 0;
    // A greatsword opens with a thrust, and its first cut is the second blow of a row.
    for (a, beat, cuts) in [(Sword, 1, true), (Greatsword, 1, false), (Greatsword, 2, true), (Maul, 1, true)] {
        let mut w = bay(a);
        // The tick a blow begins in is the first. One that opens a row begins in the tick it is asked for.
        if beat == 1 { tick(&mut w, Input { attack: true, ..Default::default() }); } else { tap(&mut w); tap(&mut w); until(&mut w, beat); }
        assert!(w.player.act == Act::Attack && w.player.act_t < DT * 1.5, "{a:?}, blow {beat}: {:?} for {} s", w.player.act, w.player.act_t);
        let (mut lands, mut free, mut up) = (None, None, None);
        for k in 2..150 {
            // The ward is asked for again and again from the blow on.
            tick(&mut w, Input { combat: k > 6 && k % 2 == 0, ..Default::default() });
            let p = &w.player;
            if lands.is_none() && w.events.iter().any(|e| e.kind == Ev::Swing) { lands = Some(k); }
            if free.is_none() && lands.is_some() && w.time >= p.ready_at { free = Some(k); }
            if p.act == Act::Parry && p.act_t >= gem_core::tuning::guard::OPENS { up = Some(k); break; }
        }
        let [lands, free, up] = [lands, free, up].map(|k| k.unwrap_or_else(|| panic!("{a:?}, blow {beat}: {lands:?} {free:?} {up:?}")));
        println!("{a:?}, blow {beat}: it lands in {lands}, the hand is free in {free} and a ward is up in {up}, after {:.3} s", up as f32 * DT);
        assert!(up as f32 * DT <= free as f32 * DT + gem_core::tuning::guard::OPENS + 3. * DT, "{a:?}, blow {beat}: free in {free}, warded in {up}");
        if cuts {
            assert!(lands > last, "{a:?} lands in {lands}, after {last}");
            last = lands;
        }
    }
}
