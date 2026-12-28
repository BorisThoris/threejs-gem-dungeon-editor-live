//! Several machines, one line that is as bad as it likes, one world.

mod common;
use common::*;
use gem_core::Input;
use gem_core::tape::Between;
use gem_link::packet::{State, Why};
use gem_link::session::Opens;
use gem_link::tuning::KNOCK_FOR;
use gem_link::wire::{Bad, Net};
use gem_link::{Session, Told};

const FAIR: Bad = Bad { delay: 40., uneven: 10., loses: 0.01, doubles: 0. };
const FOUL: Bad = Bad { delay: 75., uneven: 60., loses: 0.1, doubles: 0.1 };

/// Stops the clocks of all until each has taken the same steps, and then holds their worlds against each other, whole.
fn same(r: &mut Rig<Toy>) {
    // What each has done after every step cannot be asked for later, so they are brought to one step: whoever is behind goes on.
    let most = r.all.iter().filter(|m| !m.off && m.s.plays()).map(|m| m.s.at()).max().unwrap();
    for _ in 0..20_000 {
        r.now += 1.;
        let now = r.now;
        let mut left = false;
        for m in r.all.iter_mut().filter(|m| !m.off && m.s.plays()) { if m.s.at() < most { left = true; m.runs(now, &mut fidgets); } else { m.due = m.due.max(now); } }
        if !left { break; }
    }
    let there: Vec<&Machine<Toy>> = r.all.iter().filter(|m| !m.off && m.s.plays()).collect();
    for m in &there[1..] { assert_eq!((m.s.at(), &m.world), (there[0].s.at(), &there[0].world), "{} and {}", m.n, there[0].n); }
}

#[test]
fn two_and_four_stay_in_step_on_any_line() {
    for (bad, guests) in [(Bad::default(), 1), (FAIR, 1), (FOUL, 1), (FAIR, 3), (FOUL, 3)] { for seed in 0..4 {
        let mut r = Rig::new(seed, bad, Toy::new(60_000), guests);
        assert!(r.until(20., &mut fidgets, |r| r.all_play()), "all are in: {:?}", r.all.iter().map(|m| (m.n, m.s.plays(), m.told.clone())).collect::<Vec<_>>());
        r.run(40., &mut fidgets);
        alike(&r);
        for m in &r.all {
            assert!(m.s.plays(), "{} is still in: {:?}", m.n, m.told);
            assert_eq!((0..4).filter(|k| m.s.who(*k).is_some_and(|w| w.2 == State::Plays)).count(), guests as usize + 1, "{} sees all", m.n);
        }
        assert!(r.all[0].s.at() > 38 * 60, "{} steps in 40 s and more", r.all[0].s.at());
        same(&mut r);
    } }
}

#[test]
fn a_choice_and_a_press_are_never_lost_or_doubled() {
    let mut r = Rig::new(3, FOUL, Toy::new(100), 1);
    assert!(r.until(20., &mut fidgets, |r| r.all_play()));
    let mut give = |n: u16, t: u32, w: Option<&Toy>| Input { lamp: n == 1 && t % 50 == 0, ..fidgets(n, t, w) };
    let (mut said, from) = (vec![], r.all[1].turns);
    for k in 0..40 {
        let b = Between::Swap(k, k + 1);
        said.push(b.text());
        assert!(r.all[1].s.does(b));
        r.run(0.3, &mut give);
    }
    let pressed = (from + 1..=r.all[1].turns).filter(|t| t % 50 == 0).count();
    r.run(2., &mut fidgets);
    let w = r.all[0].world.as_ref().unwrap();
    assert_eq!(w.does.iter().map(|d| d.2.clone()).collect::<Vec<_>>(), said);
    assert!(w.does.iter().all(|d| d.0 == r.all[1].s.seat()));
    assert_eq!(w.lamps.len(), pressed);
    same(&mut r);
}

#[test]
fn who_is_not_heard_is_waited_for_and_then_stands_still_until_they_are_back() {
    let mut r = Rig::new(5, FAIR, Toy::new(60_000), 2);
    assert!(r.until(20., &mut fidgets, |r| r.all_play()));
    r.net.cut(0, 2, true);
    r.run(1., &mut fidgets);
    let seat = r.all[2].s.seat();
    assert!(r.all[0].s.waits().is_some_and(|w| w.0 == 1 << seat), "everybody waits, and sees for whom: {:?}", r.all[0].s.waits());
    let at = r.all[0].s.at();
    r.run(2.5, &mut fidgets);
    assert!(r.all[0].was_told(&Told::Away(seat)) && r.all[1].was_told(&Told::Away(seat)));
    assert!(r.all[0].s.at() > at + 20, "and then the others go on");
    r.net.cut(0, 2, false);
    assert!(r.until(10., &mut fidgets, |r| r.all[0].was_told(&Told::Back(seat)) && r.all_play()), "{:?} {:?}", r.all[0].told, r.all[2].told);
    r.run(5., &mut fidgets);
    alike(&r);
    assert!(!r.all[0].was_told(&Told::Went(seat)));
    same(&mut r);
}

#[test]
fn whoever_begins_the_program_again_gets_their_own_seat() {
    let mut r = Rig::new(6, FAIR, Toy::new(1000), 2);
    assert!(r.until(20., &mut fidgets, |r| r.all_play()));
    let seat = r.all[1].s.seat();
    r.all.remove(1);
    r.run(4., &mut fidgets);
    let k = r.joins(1);
    assert!(r.until(10., &mut fidgets, |r| r.all_play()));
    assert_eq!(r.all[k].s.seat(), seat);
    assert!(r.all[0].was_told(&Told::Back(seat)) && !r.all[0].was_told(&Told::Went(seat)));
    r.run(3., &mut fidgets);
    alike(&r);
    same(&mut r);
}

#[test]
fn who_leaves_is_gone_for_good_and_makes_room() {
    let mut r = Rig::new(7, FAIR, Toy::new(1000), 3);
    assert!(r.until(20., &mut fidgets, |r| r.all_play()));
    let k = r.joins(4);
    r.run(2., &mut fidgets);
    assert!(r.all[k].was_told(&Told::Out(Why::Full)), "a fifth does not fit: {:?}", r.all[k].told);
    r.all.remove(k);
    let mut m = r.all.remove(2);
    let seat = m.s.seat();
    m.s.leave(&mut m.line);
    r.run(1., &mut fidgets);
    for m in &r.all { assert!(m.was_told(&Told::Went(seat)), "{:?}", m.told); assert!(!m.world.as_ref().unwrap().here[seat]); }
    let k = r.joins(5);
    assert!(r.until(10., &mut fidgets, |r| r.all_play()));
    assert_eq!(r.all[k].s.seat(), seat);
    r.run(3., &mut fidgets);
    alike(&r);
    same(&mut r);
}

#[test]
fn two_worlds_that_part_are_mended_by_the_hosts() {
    let mut r = Rig::new(8, FAIR, Toy::new(300_000), 2);
    assert!(r.until(20., &mut fidgets, |r| r.all_play()));
    let seat = r.all[2].s.seat();
    r.all[2].world.as_mut().unwrap().all ^= 1;
    let at = r.all[2].s.at();
    assert!(r.until(10., &mut fidgets, |r| r.all[0].was_told(&Told::Mended(seat))), "{:?}", r.all[0].told);
    let Some(Told::Parted { from, to, .. }) = r.all[0].told.iter().find(|t| matches!(t, Told::Parted { .. })) else { panic!() };
    assert!(*from <= at && at < *to && to - from == 60, "after {at}, seen between {from} and {to}");
    // The one it happened to knows what was different. Its world has gone on as long as the save took, and nobody has waited.
    assert!(r.all[2].told.iter().any(|t| matches!(t, Told::Parted { parts, .. } if parts == &["all"])), "{:?}", r.all[2].told);
    assert!(!r.all[0].was_told(&Told::Away(seat)));
    let (wrong, right) = (r.all[2].s.went_wrong().expect("it is kept to be looked at"), r.all[2].world.as_ref().unwrap());
    assert!(wrong.all != right.all && wrong.steps > at);
    r.run(5., &mut fidgets);
    assert_eq!(r.all[0].told.iter().filter(|t| matches!(t, Told::Parted { .. })).count(), 1);
    same(&mut r);
}

#[test]
fn when_the_host_goes_the_next_one_goes_on() {
    for says in [true, false] { for seed in 0..6 {
        let mut r = Rig::new(seed, FOUL, Toy::new(60_000), 3);
        assert!(r.until(20., &mut fidgets, |r| r.all_play()));
        r.run(3., &mut fidgets);
        let mut m = r.all.remove(0);
        if says { m.s.leave(&mut m.line); }
        let at = r.all.iter().map(|m| m.s.at()).max().unwrap();
        assert!(r.until(20., &mut fidgets, |r| r.all.iter().all(|m| m.s.plays() && m.s.host_seat() == 1 && m.s.at() > at + 600)), "{says} {seed}: {:?}", r.all.iter().map(|m| (m.s.host_seat(), m.s.at(), m.s.plays(), m.told.clone())).collect::<Vec<_>>());
        assert_eq!(r.all.iter().filter(|m| m.s.reigns()).count(), 1);
        assert_eq!(r.all[0].world.as_ref().unwrap().here[0], !says, "who has said goodbye is gone, who has only fallen silent may come back");
        r.run(3., &mut fidgets);
        same(&mut r);
        // And there is room, at the new host's door.
        if says {
            let new = r.all.iter().find(|m| m.s.reigns()).unwrap().n;
            r.all.iter_mut().for_each(|m| m.s.opens = Opens::Always);
            let mut m = Machine::new(9, Session::guest(me(9), Net::peer(new)), None, r.net.end(9));
            m.due += r.now;
            r.all.push(m);
            assert!(r.until(15., &mut fidgets, |r| r.all_play()), "{:?}", r.all.last().unwrap().told);
            assert_eq!(r.all.last().unwrap().s.seat(), 0);
            r.run(2., &mut fidgets);
            same(&mut r);
        }
    } }
}

#[test]
fn a_host_that_was_cut_off_comes_back_as_a_guest() {
    let mut r = Rig::new(4, FAIR, Toy::new(1000), 2);
    assert!(r.until(20., &mut fidgets, |r| r.all_play()));
    r.run(2., &mut fidgets);
    for k in [1, 2] { r.net.cut(0, k, true); }
    r.run(12., &mut fidgets);
    assert!(r.all[0].s.reigns() && r.all[1].s.reigns(), "each side goes on by itself");
    for k in [1, 2] { r.net.cut(0, k, false); }
    assert!(r.until(15., &mut fidgets, |r| r.all.iter().all(|m| m.s.plays() && m.s.host_seat() == 1)), "{:?}", r.all.iter().map(|m| (m.s.host_seat(), m.s.plays(), m.told.clone())).collect::<Vec<_>>());
    r.run(3., &mut fidgets);
    same(&mut r);
}

#[test]
fn another_build_does_not_get_in() {
    let mut r = Rig::new(1, FAIR, Toy::new(0), 0);
    let mut m = Machine::new(1, Session::guest(gem_link::session::Me { rules: 8, ..me(1) }, Net::peer(0)), None, r.net.end(1));
    m.due = 0.;
    r.all.push(m);
    r.run(2., &mut fidgets);
    assert_eq!(r.all[1].told, [Told::Out(Why::Rules)]);
    assert!(r.all[0].s.alone());
    // Nor does anybody while the door is shut; and where nobody is, one is told so after a while.
    r.all.truncate(1);
    r.all[0].s.opens = Opens::Never;
    r.joins(1);
    r.run(2., &mut fidgets);
    assert_eq!(r.all[1].told, [Told::Out(Why::Shut)]);
    r.all.truncate(1);
    r.all[0].off = true;
    r.joins(1);
    r.run(KNOCK_FOR as f64 / 1000. + 2., &mut fidgets);
    assert_eq!(r.all[1].told, [Told::Out(Why::Silence)]);
}

#[test]
fn at_a_stair_and_not_before() {
    let mut r = Rig::new(2, FAIR, Toy::new(1000), 0);
    r.all[0].s.opens = Opens::Stairs;
    r.run(5., &mut fidgets);
    r.joins(1);
    r.run(10., &mut fidgets);
    assert!(!r.all[1].s.plays() && r.all[1].world.is_none() && !r.all[1].s.is_out(), "they wait at the door");
    assert!(r.until(10., &mut fidgets, |r| r.all_play()));
    let at = r.all[0].s.at();
    assert!((1200..1400).contains(&at), "in at step {at}");
    r.run(2., &mut fidgets);
    same(&mut r);
}

#[test]
fn closing_the_crystal_turns_away_a_guest_still_on_the_way() {
    let mut r = Rig::new(1, FAIR, Toy::new(8000), 1);
    r.all[0].s.opens = Opens::Courtyard;
    let mut give = |_, _, _: Option<&Toy>| Input::default();
    assert!(r.until(5., &mut give, |r| r.all[0].was_told(&Told::Knocked(1))));
    r.all[0].s.opens = Opens::Never;
    assert!(r.until(5., &mut give, |r| r.all[1].s.is_out()));
    assert!(r.all[1].was_told(&Told::Out(Why::Shut)), "{:?}", r.all[1].told);
    assert!(r.all[0].s.alone());
    assert!(!r.all[0].world.as_ref().unwrap().here[1]);
}

#[test]
fn the_courtyard_must_still_be_safe_when_the_guest_takes_shape() {
    let mut r = Rig::new(2, FAIR, Toy::new(8000), 1);
    r.all[0].s.opens = Opens::Courtyard;
    let mut give = |_, _, _: Option<&Toy>| Input::default();
    assert!(r.until(10., &mut give, |r| r.all[0].s.who(1).is_some_and(|who| who.2 == State::Plays)));
    assert!(!r.all[0].world.as_ref().unwrap().here[1], "the crossing was agreed for a later step");
    let mut closes = |n, _, _: Option<&Toy>| Input { lamp: n == 0, ..Default::default() };
    assert!(r.until(5., &mut closes, |r| r.all[1].s.is_out()));
    assert!(r.all[1].was_told(&Told::Out(Why::Courtyard)), "{:?}", r.all[1].told);
    assert!(r.all[0].s.alone());
    assert!(!r.all[0].world.as_ref().unwrap().here[1] && !r.all[0].was_told(&Told::Came(1)));
    let was = r.all[0].s.at();
    r.run(0.5, &mut give);
    assert!(r.all[0].s.at() > was, "the party can carry on");
}

fn knock(r: &mut Rig<Toy>, n: u16, dice: u64) -> usize {
    let mut m = Machine::new(n, Session::courtyard_guest(gem_link::session::Me { dice, ..me(n) }, Net::peer(0)), None, r.net.end(n));
    m.due += r.now;
    r.all.push(m);
    r.all.len() - 1
}

fn quiet(_: u16, _: u32, _: Option<&Toy>) -> Input { Input::default() }

#[test]
fn a_public_knock_needs_the_owners_word_before_any_world_is_shared() {
    let mut r = Rig::new(1, FAIR, Toy::new(8000), 0);
    r.all[0].s.opens = Opens::CourtyardKnock;
    let guest = knock(&mut r, 1, 200);
    assert!(r.until(5., &mut quiet, |r| r.all[guest].was_told(&Told::WaitingForHost)));
    let request = r.all[0].s.courtyard_knocks().next().unwrap().clone();
    assert_eq!(request.peer, Net::peer(1));
    r.run(0.8, &mut quiet);
    assert_eq!(r.all[0].s.courtyard_knocks().collect::<Vec<_>>(), [&request]);
    assert_eq!(r.all[guest].told.iter().filter(|t| **t == Told::WaitingForHost).count(), 1);
    assert!(r.all[0].s.alone() && r.all[guest].world.is_none());
    assert!(!r.all[0].s.answer_courtyard(request.id + 1, true));
    assert!(r.all[0].s.answer_courtyard(request.id, true));
    assert!(!r.all[0].s.answer_courtyard(request.id, true));
    assert!(r.until(10., &mut quiet, |r| r.all[0].world.as_ref().unwrap().here[1]));
    assert!(r.until(10., &mut quiet, |r| r.all[guest].world.as_ref().is_some_and(|w| w.here[1])));
    like_after_public_knock(&mut r, guest);
}

fn like_after_public_knock(r: &mut Rig<Toy>, guest: usize) {
    let seat = r.all[guest].s.seat();
    r.all[0].s.opens = Opens::Never;
    r.all.remove(guest);
    r.run(4., &mut quiet);
    let again = knock(r, 1, 299);
    assert!(r.until(10., &mut quiet, |r| r.all[again].s.plays() && r.all[0].was_told(&Told::Back(seat))));
    assert_eq!(r.all[again].s.seat(), seat);
    assert!(!r.all[again].was_told(&Told::WaitingForHost));
    assert_eq!(r.all[0].s.courtyard_knocks().count(), 0);
    same(r);
}

#[test]
fn a_denied_knock_or_a_closed_crystal_gives_no_guest_a_seat() {
    for (deny, why) in [(true, Why::Declined), (false, Why::Shut)] {
        let mut r = Rig::new(4, FAIR, Toy::new(8000), 0);
        r.all[0].s.opens = Opens::CourtyardKnock;
        let guest = knock(&mut r, 1, 200);
        assert!(r.until(5., &mut quiet, |r| r.all[guest].was_told(&Told::WaitingForHost)));
        let id = r.all[0].s.courtyard_knocks().next().unwrap().id;
        if deny { assert!(r.all[0].s.answer_courtyard(id, false)); }
        else { r.all[0].s.opens = Opens::Never; }
        assert!(r.until(5., &mut quiet, |r| r.all[guest].was_told(&Told::Out(why))));
        assert!(r.all[0].s.alone() && r.all[guest].world.is_none());
        r.all[0].s.opens = Opens::CourtyardKnock;
        assert!(!r.all[0].s.answer_courtyard(id, true));
    }
}

#[test]
fn a_new_knock_from_the_same_player_cannot_spend_an_older_answer() {
    let mut r = Rig::new(5, FAIR, Toy::new(8000), 0);
    r.all[0].s.opens = Opens::CourtyardKnock;
    let guest = knock(&mut r, 1, 200);
    assert!(r.until(5., &mut quiet, |r| r.all[guest].was_told(&Told::WaitingForHost)));
    let id = r.all[0].s.courtyard_knocks().next().unwrap().id;
    r.all.remove(guest);
    let again = knock(&mut r, 1, 201);
    assert!(r.until(5., &mut quiet, |r| r.all[again].was_told(&Told::Out(Why::KnockBusy))));
    assert_eq!(r.all[0].s.courtyard_knocks().map(|r| r.id).collect::<Vec<_>>(), [id]);
    r.all.remove(again);
    r.run(4., &mut quiet);
    assert!(!r.all[0].s.answer_courtyard(id, true));
    let fresh = knock(&mut r, 1, 202);
    assert!(r.until(5., &mut quiet, |r| r.all[fresh].was_told(&Told::WaitingForHost)));
    let new = r.all[0].s.courtyard_knocks().next().unwrap().id;
    assert_ne!(id, new);
    assert!(r.all[0].s.alone() && r.all[fresh].world.is_none());
}

#[test]
fn a_slow_machine_does_not_hold_the_rest_for_ever_and_a_quick_clock_does_not_run_away() {
    let mut r = Rig::new(2, FAIR, Toy::new(1000), 1);
    r.all[1].slow = 0.99;
    assert!(r.until(20., &mut fidgets, |r| r.all_play()));
    r.run(20., &mut fidgets);
    let waited: Vec<u32> = r.all.iter().map(|m| m.waited).collect();
    r.run(30., &mut fidgets);
    for (m, was) in r.all.iter().zip(waited) { assert!(m.waited - was < 40, "{} waited {} turns in 30 s, though their clocks are only a hundredth apart", m.n, m.waited - was); }
    same(&mut r);
    // Half as quick as it should be: the other one may lose a little, but not half.
    r.all[1].slow = 2.;
    let at = r.all[0].s.at();
    r.run(60., &mut fidgets);
    assert!(r.all[0].s.at() - at > 45 * 60, "{} steps in 60 s beside a machine that does 30 a second", r.all[0].s.at() - at);
}

#[test]
fn they_gather_and_begin_when_the_host_says_so() {
    use gem_core::Delver;
    let mut r = Rig::new(2, FAIR, Toy::new(1000), 2);
    r.all[0].world = None;
    r.run(1., &mut fidgets);
    r.all[1].s.ready(Delver::ALL[2], true);
    r.all[0].s.ready(Delver::ALL[1], false);
    r.run(1., &mut fidgets);
    for m in &r.all {
        let (one, two) = (r.all[1].s.seat(), r.all[2].s.seat());
        assert_eq!((m.s.is_ready(0), m.s.is_ready(one), m.s.is_ready(two)), (false, true, false), "{}", m.n);
        assert_eq!((m.s.who(0).unwrap().1, m.s.who(one).unwrap().1, m.s.who(two).unwrap().0), (Delver::ALL[1], Delver::ALL[2], "Player 2"));
        assert_eq!(m.s.at(), 0);
    }
    r.all[0].s.opens = Opens::Stairs;
    r.all[0].world = Some(Toy::new(1000));
    assert!(r.until(3., &mut fidgets, |r| r.all_play()));
    r.run(2., &mut fidgets);
    alike(&r);
    same(&mut r);
}
