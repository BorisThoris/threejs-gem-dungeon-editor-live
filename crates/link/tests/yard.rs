//! Everybody puts real wood into the same signs, whichever machine leads the step.

mod common;

use common::*;
use gem_core::{Delver, Input, World, map::ThingKind, props::shutter_angle, tuning::road::WOOD};
use gem_link::wire::{Bad, Net};
use gem_link::world::Together;
use gem_link::session::Opens;
use gem_link::{Party, SEATS, Session, Told};
use gem_matter::Stuff;

fn idle(_: u16, _: u32, _: Option<&Together>) -> Input { Input::default() }

fn at_lamp(w: &mut World, seat: usize, lamp: usize, wood: u16) {
    w.by(seat, |w| {
        let t = w.floor.things.iter().filter(|t| t.kind == ThingKind::Lamppost).nth(lamp).unwrap();
        let (dx, dy) = t.out();
        let (x, y) = (t.x + dx, t.y + dy);
        let p = &mut w.player;
        (p.x, p.y, p.px, p.py, p.face) = (x, y, x, y, (t.y - y).atan2(t.x - x));
        w.lab_store(Stuff::Wood, wood);
    });
}

fn wood(w: &World, seat: usize) -> u16 { w.seat(seat).craft.store.of(Stuff::Wood) }
fn aimed(w: &World, seat: usize) -> Input { Input { use_: true, aim: Some(w.seat(seat).face), ..Input::default() } }
fn points_at_cellar(w: &World, lamp: usize) -> bool {
    let post = w.floor.things.iter().filter(|t| t.kind == ThingKind::Lamppost).nth(lamp).unwrap();
    shutter_angle(post).is_some()
}

#[test]
fn two_deposits_in_one_step_pay_only_the_wood_that_is_missing() {
    let mut t = Together::in_courtyard(7, Delver::ALL[0]);
    t.comes(1, Delver::ALL[1]);
    at_lamp(t.world_mut(), 0, 0, WOOD - 7);
    at_lamp(t.world_mut(), 1, 1, WOOD);
    t.step(&[Input::default(); SEATS]);
    let press = [aimed(t.world(), 0), aimed(t.world(), 1), Input::default(), Input::default()];
    let gems = t.world().player.gems;
    t.step(&press);
    assert!(t.world().home.road, "both presses reached their lamps");
    assert_eq!((wood(t.world(), 0), wood(t.world(), 1)), (0, WOOD - 7));
    assert_eq!(t.world().player.gems, gems);
    assert!(!points_at_cellar(t.world(), 0) && !points_at_cellar(t.world(), 1));
    let mut again = Together::read(&t.save().unwrap()).expect("both debits go with the signs");
    assert_eq!(again.sums(), t.sums());
    again.step(&[Input::default(), press[1], Input::default(), Input::default()]);
    assert_eq!((wood(again.world(), 0), wood(again.world(), 1)), (0, WOOD - 7));
    assert!(!points_at_cellar(again.world(), 1), "a contribution does not hand over the shutter");
    again.step(&[press[0], Input::default(), Input::default(), Input::default()]);
    assert!(points_at_cellar(again.world(), 0), "the original founder still controls the shutter");
    again.world_mut().finish_ahead();
    t.world_mut().finish_ahead();
}

fn press(r: &mut Rig<Together>, player: u16) {
    let m = r.all.iter().find(|m| m.n == player).unwrap();
    let (turn, seat) = (m.turns + 1, m.s.seat());
    r.run(0.8, &mut |n, t, w| if n == player && t == turn { aimed(w.unwrap().world(), seat) } else { Input::default() });
}

#[test]
fn the_road_survives_reconnect_and_the_founder_is_distinct_from_the_leader() {
    let bad = Bad { delay: 32., uneven: 20., loses: 0.02, doubles: 0.08 };
    let mut r = Rig::new(4, bad, Together::in_courtyard(7, Delver::ALL[0]), 2);
    assert!(r.until(20., &mut idle, |r| r.all_play() && r.all.iter().all(|m| m.world.as_ref().is_some_and(|t| t.world().seats() == 3))));
    r.level(&mut idle);
    for m in &mut r.all {
        m.s.opens = Opens::Always;
        let w = m.world.as_mut().unwrap().world_mut();
        at_lamp(w, 0, 0, WOOD);
        at_lamp(w, 1, 1, 7);
    }
    r.run(0.4, &mut idle);
    press(&mut r, 1);
    r.all.remove(1);
    r.run(4., &mut idle);
    let restored = r.joins(1);
    r.all[restored].s.opens = Opens::Always;
    assert!(r.until(15., &mut idle, |r| r.all_play()));
    r.run(1., &mut idle);
    assert_eq!(r.all[restored].s.seat(), 1);
    assert!(r.all[0].was_told(&Told::Back(1)));
    for m in &r.all {
        let w = m.world.as_ref().unwrap().world();
        assert!(!w.home.road);
        assert_eq!(wood(w, 1), 0);
    }
    press(&mut r, 0);
    for m in &r.all {
        let w = m.world.as_ref().unwrap().world();
        assert!(w.home.road);
        assert_eq!(wood(w, 0), 7, "the reconnect preserved the seven already paid");
    }

    // The founder returns to the same body while somebody else orders the steps.
    for k in [1, 2] { r.net.cut(0, k, true); }
    assert!(r.until(20., &mut idle, |r| r.all.iter().filter(|m| m.n != 0).all(|m| m.s.plays() && m.s.host_seat() == 1)));
    for k in [1, 2] { r.net.cut(0, k, false); }
    assert!(r.until(20., &mut idle, |r| r.all.iter().all(|m| m.s.plays() && m.s.host_seat() == 1)));
    r.run(2., &mut idle);
    press(&mut r, 1);
    press(&mut r, 0);
    for m in &r.all {
        let w = m.world.as_ref().unwrap().world();
        assert!(w.home.road && points_at_cellar(w, 0) && !points_at_cellar(w, 1));
        assert_eq!((wood(w, 0), wood(w, 1)), (7, 0));
    }

    let mut founder = r.all.remove(0);
    founder.s.leave(&mut founder.line);
    assert!(r.until(5., &mut idle, |r| r.all.iter().all(|m| m.world.as_ref().unwrap().world().quit(0))));
    let leader = r.all.iter().find(|m| m.s.reigns()).expect("the session still has a leader");
    let t = leader.world.as_ref().unwrap();
    let text = t.save().unwrap();
    assert!(Together::read(&text).is_some(), "the open yard can be offered after the founder leaves");
    let (leader, size) = (leader.n, text.len());
    let mut visitor = Machine::new(3, Session::guest(me(3), Net::peer(leader)), None, r.net.end(3));
    visitor.due += r.now;
    r.all.push(visitor);
    let sent = r.net.sent(leader).1;
    assert!(r.until(20., &mut idle, |r| r.all_play()), "{size} bytes snapshot, {} bytes sent by leader: {:?}", r.net.sent(leader).1 - sent,
        r.all.iter().map(|m| (m.n, m.s.at(), m.s.loads(), &m.told)).collect::<Vec<_>>());
    r.run(1., &mut idle);
    assert_eq!(r.all.last().unwrap().s.seat(), 0);
    for m in &mut r.all { at_lamp(m.world.as_mut().unwrap().world_mut(), 0, 0, 0); }
    press(&mut r, 3);
    for m in &mut r.all {
        let w = m.world.as_mut().unwrap().world_mut();
        assert!(w.home.road && points_at_cellar(w, 0), "a new body in seat zero cannot take over the shutter");
        w.finish_ahead();
    }
    founder.world.as_mut().unwrap().world_mut().finish_ahead();
}
