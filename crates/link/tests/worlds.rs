//! Real worlds in step, over memory and over the machine's own network.

mod common;
use common::*;
use gem_core::bot::Bot;
use gem_core::map::MobKind;
use gem_core::{Delver, Input, World};
use gem_link::apart::Apart;
use gem_link::session::Opens;
use gem_link::udp::{self, Udp};
use gem_link::wire::Bad;
use gem_link::{Party, SEATS, Session, Told};

/// Everybody's bot plays in the world its own machine has of them.
fn bots() -> impl FnMut(u16, u32, Option<&Apart>) -> Input {
    let mut all: Vec<Bot> = (0..8).map(|_| Bot::new(true)).collect();
    move |n, _, w| w.and_then(|w| w.world(n as usize)).map_or(Input::default(), |w| all[n as usize].play(w))
}
fn sums(m: &Machine<Apart, impl gem_link::Line>) -> (u32, Vec<(&'static str, u64)>) { (m.s.at(), m.world.as_ref().unwrap().sums()) }
fn parted(told: &[Told]) -> bool { told.iter().any(|t| matches!(t, Told::Parted { .. })) }

#[test]
fn real_worlds_stay_the_same_and_a_late_one_is_made_the_same() {
    let bad = Bad { delay: 40., uneven: 30., loses: 0.03, doubles: 0.02 };
    let mut r = Rig::new(11, bad, Apart::new(4242, Delver::ALL[0]), 1);
    let mut give = bots();
    assert!(r.until(20., &mut give, |r| r.all_play()));
    r.run(30., &mut give);
    // Somebody in the middle of a floor, and then a grain out of place in one machine's world.
    r.joins(2);
    assert!(r.until(20., &mut give, |r| r.all_play()), "{:?}", r.all[2].told);
    assert_eq!(r.all[2].s.seat(), 2);
    r.run(10., &mut give);
    for m in &r.all { assert!(!parted(&m.told), "{} {:?}", m.n, m.told); }
    let w: &mut World = r.all[1].world.as_mut().unwrap().world_mut(0).unwrap();
    w.player.x += 0.01;
    assert!(r.until(10., &mut give, |r| r.all[0].was_told(&Told::Mended(1))), "{:?}", r.all[0].told);
    assert!(r.all[1].told.iter().any(|t| matches!(t, Told::Parted { parts, .. } if parts.contains(&"player"))), "it says what was different: {:?}", r.all[1].told);
    r.run(5., &mut give);
    // To the same step, and then all of it.
    let most = r.all.iter().map(|m| m.s.at()).max().unwrap();
    while r.all.iter().any(|m| m.s.at() < most) { r.now += 1.; for m in &mut r.all { if m.s.at() < most { m.runs(r.now, &mut give); } else { m.due = r.now; } } }
    let host = sums(&r.all[0]);
    for m in &r.all[1..] { assert_eq!(sums(m), host); }
    let w = r.all[0].world.as_ref().unwrap();
    assert!((0..3).all(|k| w.world(k).is_some_and(|w| w.stats.rooms > 0)) && w.world(3).is_none());
    assert!(w.world(0).unwrap().mobs.iter().any(|m| m.kind != MobKind::Rat), "there is something in it that could go wrong");
}

/// Real packets, on this machine only.
#[test]
fn three_over_the_machines_own_network() {
    let line = || Udp::at("127.0.0.1:0").unwrap();
    let door = line();
    let to = Udp::find(&door.me().unwrap().to_string()).unwrap();
    assert_eq!(to, udp::peer(door.me().unwrap()));
    let mut host = Machine::new(0, Session::host(me(0)), Some(Toy::new(200_000)), door);
    host.s.opens = Opens::Always;
    let mut all = vec![host];
    for n in 1..3 { all.push(Machine::new(n, Session::guest(me(n), to), None, line())); }
    let mut now = 0.;
    // Time goes as quickly as the network takes the packets, which here is no time at all.
    for _ in 0..30_000 { now += 1.; for m in &mut all { m.runs(now, &mut fidgets); } }
    for m in &all { assert!(m.s.plays() && !parted(&m.told), "{} {:?}", m.n, m.told); assert!(m.s.at() > 28 * 60, "{} steps", m.s.at()); }
    assert_eq!(all[0].world.as_ref().unwrap().here, [true, true, true, false]);
    let mut gone = all.remove(0);
    gone.s.leave(&mut gone.line);
    for _ in 0..5000 { now += 1.; for m in &mut all { m.runs(now, &mut fidgets); } }
    assert!(all.iter().all(|m| m.s.plays() && m.s.host_seat() == 1) && all.iter().filter(|m| m.s.reigns()).count() == 1, "the others reach each other as well: {:?}", all.iter().map(|m| m.told.clone()).collect::<Vec<_>>());
}

#[test]
fn a_save_of_the_stand_in_goes_on_like_the_one_it_was_taken_from() {
    let mut a = Apart::new(7, Delver::ALL[0]);
    let mut give = bots();
    let mut go = |a: &mut Apart, b: Option<&mut Apart>, n: usize| {
        let mut b = b;
        for _ in 0..n {
            let i: [Input; SEATS] = std::array::from_fn(|k| give(k as u16, 0, Some(a)));
            a.step(&i);
            if let Some(b) = &mut b { b.step(&i); }
        }
    };
    go(&mut a, None, 900);
    a.comes(2, Delver::ALL[1]);
    go(&mut a, None, 900);
    let mut b = Apart::read(&a.save().unwrap()).unwrap();
    assert_eq!(a.sums(), b.sums());
    go(&mut a, Some(&mut b), 900);
    assert_eq!(a.sums(), b.sums());
    assert!(Apart::read("apart1 7").is_none() && Apart::read("").is_none());
}
