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
