//! Two in one dungeon, on two machines, over a bad line.

mod common;
use common::*;
use gem_core::mate::Mate;
use gem_core::{Delver, Input};
use gem_link::wire::Bad;
use gem_link::world::Together;
use gem_link::{Party, SEATS, Told};

/// So many seconds, with a bot at every seat that plays in the world its own machine has.
fn run(r: &mut Rig<Together>, bots: &mut [Mate], seconds: f64) {
    let end = r.now + seconds * 1000.;
    while r.now < end { r.now += 1.; for m in &mut r.all { turn(m, &mut bots[m.n as usize], r.now); } }
}
fn turn(m: &mut Machine<Together>, bot: &mut Mate, now: f64) {
    if m.due > now { return; }
    let seat = m.s.seat();
    let mut i = Input::default();
    if let Some(t) = &mut m.world && let Some(w) = t.lend(seat) { if w.stands(seat) { i = bot.play(&w); } t.back(w); }
    m.runs(now, &mut |_, _, _| i.clone());
}
fn whole(r: &Rig<Together>) { for m in &r.all { assert!(!m.told.iter().any(|t| matches!(t, Told::Parted { .. } | Told::Out(_))), "{} {:?}", m.n, m.told); } }

/// All of them go to the same step, and there every sum of their worlds is the same. The clock stops there: were they all silent for
/// some seconds, each would take the others for gone.
fn alike(r: &mut Rig<Together>, bots: &mut [Mate]) {
    let most = r.all.iter().map(|m| m.s.at()).max().unwrap();
    for _ in 0..5000 { if r.all.iter().all(|m| m.s.at() >= most) { break; } r.now += 1.; for m in &mut r.all { if m.s.at() < most { turn(m, &mut bots[m.n as usize], r.now); } else { m.due = r.now; } } }
    let all: Vec<_> = r.all.iter().map(|m| (m.s.at(), m.world.as_ref().unwrap().sums())).collect();
    assert!(all.iter().all(|a| *a == all[0]), "{all:?}");
}

#[test]
fn two_machines_have_one_dungeon_and_a_third_comes_into_it() {
    let mut r = Rig::new(5, Bad { delay: 40., uneven: 30., loses: 0.03, doubles: 0.02 }, Together::new(77, Delver::ALL[0]), 1);
    let mut bots: Vec<Mate> = (0..3).map(|_| Mate::new(true)).collect();
    run(&mut r, &mut bots, 40.);
    assert!(r.all_play(), "{:?}", r.all[1].told);
    r.joins(2);
    run(&mut r, &mut bots, 40.);
    assert!(r.all_play(), "{:?}", r.all[2].told);
    whole(&r);
    alike(&mut r, &mut bots);
    assert_eq!(r.all[2].world.as_ref().unwrap().world().seats(), 3);
    // A grain out of place in one of them is found and mended.
    r.all[1].world.as_mut().unwrap().world_mut().player.x += 0.01;
    let was = r.all[0].waited;
    run(&mut r, &mut bots, 12.);
    println!("the others stood still for {} of {} steps, {:?}", r.all[0].waited - was, 12 * 60, r.all[0].told);
    assert!(r.all[1].told.iter().any(|t| matches!(t, Told::Parted { .. })), "it was not seen: {:?}", r.all[1].told);
    assert!(r.all[0].was_told(&Told::Mended(1)), "{:?}", r.all[0].told);
    assert!(r.all_play());
    alike(&mut r, &mut bots);
}

#[test]
fn a_guest_from_the_ether_lands_in_the_courtyard_already_being_played() {
    let mut w = gem_core::World::above(77, Delver::ALL[0]);
    w.player.lives = 2;
    let pad = w.courtyard_arrival().expect("a clear landing stone");
    let mut r = Rig::new(3, Bad { delay: 20., uneven: 10., ..Default::default() }, Together::from_courtyard(w), 1);
    r.all[0].s.opens = gem_link::session::Opens::Courtyard;
    let mut give = |_, _, _: Option<&Together>| Input::default();
    assert!(r.until(12., &mut give, |r| r.all.iter().all(|m| m.world.as_ref().is_some_and(|w| w.has_seat(1)))));
    whole(&r);
    for m in r.all {
        let w = m.world.as_ref().unwrap().world();
        let p = w.seat(1);
        assert!(w.is_above());
        assert_eq!((p.x, p.y), pad, "machine {}", m.n);
        assert_eq!(w.seat(0).lives, 2, "machine {}", m.n);
    }
}

#[test]
fn a_courtyard_guest_takes_the_stairs_both_ways_with_the_same_company() {
    use gem_core::{Phase, World, heights::Go, map::ThingKind, ways::UP};

    let w = World::above(77, Delver::ALL[0]);
    let pad = w.courtyard_arrival().expect("a clear landing stone");
    let mut r = Rig::new(3, Bad { delay: 20., uneven: 10., ..Default::default() }, Together::from_courtyard(w), 1);
    r.all[0].s.opens = gem_link::session::Opens::Courtyard;
    let mut rest = |_, _, _: Option<&Together>| Input::default();
    assert!(r.until(12., &mut rest, |r| r.all_play() && r.all.iter().all(|m| m.world.as_ref().is_some_and(|t| t.has_seat(1)))));
    let signs: Vec<_> = r.all.iter_mut().map(|m| {
        let w = m.world.as_ref().unwrap().world();
        assert_eq!((w.seat(1).x, w.seat(1).y), pad);
        let heard: Vec<_> = m.s.events().into_iter().filter_map(|e| e.crossing().map(|(step, seat)| (step, seat, e.x, e.y))).collect();
        assert_eq!(heard.len(), 1, "machine {} heard {heard:?}", m.n);
        heard[0]
    }).collect();
    assert_eq!(signs[0], signs[1]);
    assert_eq!((signs[0].1, signs[0].2, signs[0].3), (1, pad.0, pad.1));

    for (from, stair, to) in [(0, 0, 1), (1, UP, 0)] {
        let mut routes: [Option<Vec<u16>>; 2] = [None, None];
        let mut give = |seat: u16, turn: u32, table: Option<&Together>| {
            let w = table.expect("every seated delver has a world").world();
            if w.depth != from || w.phase != Phase::Play { return Input::default(); }
            let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == stair && !t.gone).expect("a stair back to the other place");
            let (dx, dy) = t.out();
            let distance = if seat == 0 { 1.2 } else { 1.85 };
            let goal = (t.x + dx * distance, t.y + dy * distance);
            let p = w.seat(seat as usize);
            let far = (p.x - goal.0).hypot(p.y - goal.1);
            if far < 0.3 {
                let mate = w.seat(1);
                let together = (p.x - mate.x).hypot(p.y - mate.y) < 3.5;
                let aim = (t.y - p.y).atan2(t.x - p.x);
                return Input { aim: Some(aim), use_: seat == 0 && together && turn % 6 == 3, ..Default::default() };
            }
            let steps = routes[seat as usize].get_or_insert_with(|| w.floor.steps(goal));
            let at = w.floor.idx(p.x, p.y);
            let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
            let next = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(a, b)| (x + a, y + b)).into_iter()
                .filter(|&(x, y)| {
                    let i = (y * w.floor.w + x) as usize;
                    steps[i] < steps[at] && (!w.floor.tall || w.floor.feet(at, i) == Go::Walk)
                })
                .min_by_key(|&(x, y)| steps[(y * w.floor.w + x) as usize]);
            let goal = next.map_or(goal, |(x, y)| (x as f32 + 0.5, y as f32 + 0.5));
            let aim = (goal.1 - p.y).atan2(goal.0 - p.x);
            Input { mx: aim.cos(), my: aim.sin(), aim: Some(aim), ..Default::default() }
        };
        let arrived = r.until(18., &mut give, |r| r.all.iter().all(|m| m.world.as_ref().is_some_and(|t| {
            let w = t.world();
            w.depth == to && w.phase == Phase::Play
        })));
        assert!(arrived, "stair {stair} from {from}: {:?}", r.all.iter().map(|m| {
            let w = m.world.as_ref().unwrap().world();
            (m.n, w.depth, w.phase, [0, 1].map(|k| { let p = w.seat(k); (p.x, p.y) }), &w.prompt, &m.told)
        }).collect::<Vec<_>>());
        whole(&r);
        for (seat, m) in r.all.iter_mut().enumerate() {
            let w = m.world.as_ref().unwrap().world();
            assert_eq!((m.s.seat(), m.s.host_seat(), w.seats()), (seat, 0, 2));
            assert!(w.stands(0) && w.stands(1));
            assert_eq!(w.ways.dives, 1);
            assert!(m.s.events().into_iter().all(|e| e.crossing().is_none()), "a stair cannot replay the crossing");
        }
    }
    alike(&mut r, &mut [Mate::new(true), Mate::new(true)]);
}

#[test]
fn who_reads_a_party_goes_on_as_the_one_who_wrote_it() {
    let mut a = Together::new(12, Delver::ALL[0]);
    a.comes(1, Delver::ALL[1]);
    let mut bots = [Mate::new(true), Mate::new(false)];
    let mut go = |a: &mut Together, mut b: Option<&mut Together>, n: usize| for _ in 0..n {
        let mut given: [Input; SEATS] = Default::default();
        for k in 0..2 { if let Some(w) = a.lend(k) { if w.stands(k) { given[k] = bots[k].play(&w); } a.back(w); } }
        // Each machine shows it to another seat, which may not make a difference.
        a.step(&given);
        a.heard(0, &mut vec![]);
        if let Some(b) = &mut b { b.step(&given); b.heard(1, &mut vec![]); if let Some(w) = b.lend(1) { b.back(w); } }
    };
    go(&mut a, None, 1800);
    let text = a.save().unwrap();
    println!("{} bytes", text.len());
    assert!(text.len() < gem_link::tuning::SAVE_MOST);
    let mut b = Together::read(&text).unwrap();
    assert_eq!(a.sums(), b.sums());
    go(&mut a, Some(&mut b), 1200);
    assert_eq!(a.sums(), b.sums());
}

/// What a party's tape says is all that was done to it, with somebody who comes later and one who goes, and what is chosen in a menu.
#[test]
fn a_party_that_is_played_once_more_is_the_same_party() {
    use gem_core::tape::Between;
    use gem_link::{Party, SEATS, item::Held, world::Again};
    let mut t = Together::taped(12, Delver::ALL[0]);
    let mut bots = [Mate::new(true), Mate::new(false)];
    for n in 0..60 * 40 {
        match n { 300 => t.comes(1, Delver::ALL[1]), 900 => t.does(1, &Between::UseItem(0)), 2000 => t.goes(1), _ => {} }
        let mut given = [Input::default(); SEATS];
        for (k, i) in given.iter_mut().enumerate().take(t.world().seats().min(2)) { let w = t.lend(k).unwrap(); *i = Held::from(&bots[k].play(&w)).input(); t.back(w); }
        t.step(&given);
    }
    let tape = t.tape.clone().unwrap();
    let (mut again, mut n) = (Again::new(&tape).unwrap(), 0);
    while again.step().is_some() { n += 1; }
    assert_eq!((n, &again.party.marks, again.party.sums()), (60 * 40, &t.marks, t.sums()));
    assert!(t.marks.len() == 4, "there is something to hold against each other");
    assert!(Again::new("party 12").is_none() && Again::new("party 12 0\n1,2,3").unwrap().step().is_none(), "what cannot be read is the end of it");
}

#[test]
fn the_guest_jumps_and_crouches_once_over_a_bad_line() {
    let held = gem_link::item::Held::from(&Input { bench: 255, offhand: true, jump: true, low: true, ..Input::default() });
    let text = held.text();
    let input = gem_link::item::Held::from_text(&text).unwrap().input();
    assert_eq!((input.bench, input.offhand, input.jump, input.low), (255, true, true, true));

    let bad = Bad { delay: 46., uneven: 24., loses: 0.05, doubles: 0.05 };
    let mut r = Rig::new(9, bad, Together::taped(77, Delver::Vagrant), 1);
    let idle = |_: u16, _: u32, _: Option<&Together>| Input::default();
    assert!(r.until(12., &mut { idle }, |r| r.all_play() && r.all[0].s.at() > 200));
    let up = r.all[1].turns + 1;
    let mut seen = [false; 2];
    r.run(2.5, &mut |n, turn, world| {
        if let Some(w) = world {
            seen[n as usize] |= w.world().seat(1).vz > 0.;
        }
        Input { jump: n == 1 && turn == up, low: n == 1 && turn == up + 54, ..Input::default() }
    });
    assert_eq!(seen, [true; 2]);
    whole(&r);
    for m in &r.all {
        let w = m.world.as_ref().unwrap().world();
        assert_eq!(w.seat(1).motion.bend, 1.);
        assert!(!w.seat(0).motion.low);
    }
    let mut bots = [Mate::new(true), Mate::new(true)];
    alike(&mut r, &mut bots);
    let host = r.all[0].world.as_ref().unwrap();
    let mut again = gem_link::world::Again::new(host.tape.as_ref().unwrap()).unwrap();
    while again.step().is_some() {}
    assert_eq!(again.party.sums(), host.sums());
}

#[test]
fn the_guest_can_sheath_and_redraw_the_same_weapon_on_both_machines() {
    use gem_core::{Weapon, wield::Hand};

    let bad = Bad { delay: 46., uneven: 24., loses: 0.05, doubles: 0.05 };
    let mut r = Rig::new(9, bad, Together::taped(77, Delver::Vagrant), 1);
    let mut idle = |_: u16, _: u32, _: Option<&Together>| Input::default();
    assert!(r.until(12., &mut idle, |r| r.all_play() && r.all[0].s.at() > 200));
    let sheathe = r.all[1].turns + 1;
    r.run(2., &mut |n, turn, _| Input { loadout: if n == 1 && turn == sheathe { 4 } else { 0 }, ..Input::default() });
    for m in &r.all {
        let w = m.world.as_ref().unwrap().world();
        assert!(w.seat(1).unarmed(), "guest sheath on machine {}", m.n);
        assert_eq!(w.seat(0).weapon_in(Hand::Right), Some(Weapon::Sword));
    }

    let draw = r.all[1].turns + 1;
    r.run(2., &mut |n, turn, _| Input { loadout: if n == 1 && turn == draw { 3 } else { 0 }, ..Input::default() });
    whole(&r);
    for m in &r.all {
        let w = m.world.as_ref().unwrap().world();
        assert_eq!(w.seat(1).weapon_in(Hand::Right), Some(Weapon::Sword), "guest draw on machine {}", m.n);
    }

    let host = r.all[0].world.as_ref().unwrap();
    let mut again = gem_link::world::Again::new(host.tape.as_ref().unwrap()).unwrap();
    while again.step().is_some() {}
    assert_eq!(again.party.sums(), host.sums());
}
