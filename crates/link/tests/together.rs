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

/// All of them go to the same step, and there every sum of their worlds is the same.
fn alike(r: &mut Rig<Together>, bots: &mut [Mate]) {
    let most = r.all.iter().map(|m| m.s.at()).max().unwrap();
    for _ in 0..5000 { r.now += 1.; for m in &mut r.all { if m.s.at() < most { turn(m, &mut bots[m.n as usize], r.now); } else { m.due = r.now; } } }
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
    // All of it takes a while to get there. If that is longer than the rest wait, they go on, and the one it is for comes back to them.
    assert!(r.all[1].told.iter().any(|t| matches!(t, Told::Parted { .. })), "it was not seen: {:?}", r.all[1].told);
    assert!([Told::Mended(1), Told::Back(1)].iter().any(|t| r.all[0].was_told(t)), "{:?}", r.all[0].told);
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
