//! Several players in one world: see `party.rs`. What they do together is with whoever writes the rules of it; here is that
//! there are several, that each is dealt with, and that one is still what one was.

use gem_core::bot::Bot;
use gem_core::map::ThingKind;
use gem_core::mate::Mate;
use gem_core::party::PARTY_MAX;
use gem_core::tape::sums;
use gem_core::*;

const REST: Input = Input { mx: 0., my: 0., sprint: false, aim: None, pitch: 0., attack: false, offhand: false, kick: false, use_: false, lamp: false, bar: false, drop_key: false, bag: false, mark: false, next: false, prev: false, slot: 0, toss: false, toss_force: 0, throw_arm: false, power: false, heavy: false, bench: 0, combat: false, offhand_draw: false, jump: false, low: false, use_held: false, loadout: 0 };
/// The lab, with nobody in it but so many players.
fn lab(n: usize) -> World {
    let mut w = World::lab(7);
    w.mobs.clear();
    for k in 1..n { assert_eq!(w.joins(Delver::ALL[k % Delver::ALL.len()]), Some(k)); }
    w
}
fn puts(w: &mut World, k: usize, x: f32, y: f32) { w.by(k, |w| { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.safe_until) = (x, y, x, y, 0.); }); }
fn at(w: &World, k: usize) -> (f32, f32) { let p = w.seat(k); (p.x, p.y) }

#[test]
fn sitting_round_the_table_leaves_the_world_as_it_was() {
    let mut w = lab(PARTY_MAX);
    for _ in 0..30 { w.step_party(&[REST; 4]); w.events.clear(); }
    let was = sums(&w);
    let (time, things, gems) = (w.time, w.floor.things.len(), w.player.gems);
    for k in [1, 3, 0, 2, 2, 1, 0] { w.sit(k); assert_eq!(w.seated(), k); assert_eq!(sums(&w), was, "seat {k}"); assert_eq!(w.player.gems, gems); }
    assert_eq!((w.time, w.floor.things.len(), w.events.len()), (time, things, 0));
}

#[test]
fn a_party_of_one_is_the_game_it_was() {
    let (mut a, mut b) = (World::new(11, Delver::ALL[0]), World::party(11, &[Delver::ALL[0]]));
    let mut bot = Bot::new(true);
    for n in 0..3600 {
        let i = bot.play(&a);
        a.step(&i);
        b.step_party(&[i, Input { mx: 1., ..REST }]);
        a.events.clear();
        b.events.clear();
        if n % 60 == 0 { assert_eq!(sums(&a), sums(&b), "step {n}"); }
    }
    assert_eq!((b.seats(), b.checkpoint().contains("seat")), (1, false));
}

#[test]
fn each_goes_where_their_own_input_says() {
    let mut w = lab(2);
    puts(&mut w, 0, 8.5, 7.5);
    puts(&mut w, 1, 10.5, 7.5);
    for _ in 0..30 { w.step_party(&[Input { mx: -1., ..REST }, Input { mx: 1., ..REST }]); }
    assert!(at(&w, 0).0 < 7.8 && at(&w, 1).0 > 11.2, "{:?} {:?}", at(&w, 0), at(&w, 1));
    let steps: Vec<usize> = (0..w.events.len()).filter(|i| w.events[*i].kind == Ev::Step).map(|i| w.whose(i)).collect();
    assert!(steps.contains(&0) && steps.contains(&1), "{steps:?}");
    for i in 0..w.events.len() { let e = &w.events[i]; if e.kind == Ev::Step { assert_eq!(w.whose(i), (e.x > 9.5) as usize); } }
    assert_eq!(w.seated(), 0);
}

#[test]
fn swings_keep_their_owner_after_the_party_hears_them() {
    let mut w = lab(2);
    puts(&mut w, 0, 9.0, 8.5);
    puts(&mut w, 1, 10.0, 8.5);
    for seat in 0..2 {
        w.by(seat, |w| {
            if !w.player.weapons.contains(&Weapon::Sword) { w.player.weapons.push(Weapon::Sword); }
            assert!(w.equip_in(wield::Hand::Right, Weapon::Sword).is_empty());
        });
    }
    for _ in 0..60 { w.step_party(&[REST; 2]); }
    w.events.clear();
    let swing = Input { attack: true, aim: Some(-std::f32::consts::FRAC_PI_2), ..REST };
    w.step_party(&[swing; 2]);
    for _ in 0..30 { w.step_party(&[REST; 2]); }
    w.hears(0);
    let mut heard: Vec<_> = w.events.iter().filter(|e| e.kind == Ev::Swing).map(|e| {
        assert!(!e.charged_swing() && !e.levered_piece());
        e.swinging_seat().unwrap()
    }).collect();
    heard.sort_unstable();
    assert_eq!(heard, [0, 1]);
}

#[test]
fn a_blast_and_a_fire_hurt_everybody_in_them_and_nobody_else() {
    let mut w = lab(3);
    for (k, x) in [(0, 6.5), (1, 7.5), (2, 15.5)] { puts(&mut w, k, x, 7.5); }
    let had: Vec<i32> = (0..3).map(|k| w.seat(k).lives).collect();
    w.lab_bomb(7., 8.);
    for _ in 0..40 { w.step_party(&[REST; 3]); }
    let lost: Vec<i32> = (0..3).map(|k| had[k] - w.seat(k).lives).collect();
    assert_eq!(lost, [1, 1, 0]);
}

#[test]
fn whoever_falls_lies_there_while_another_stands_and_can_be_raised() {
    let mut w = lab(2);
    puts(&mut w, 0, 6.5, 7.5);
    puts(&mut w, 1, 14.5, 7.5);
    w.by(1, |w| w.player.lives = 1);
    w.lab_bomb(14., 7.5);
    for _ in 0..40 { w.step_party(&[REST; 2]); }
    assert_eq!((w.phase, w.stands(0), w.stands(1)), (Phase::Play, true, false));
    assert!(w.events.iter().any(|e| e.kind == Ev::Die) && !w.events.iter().any(|e| e.kind == Ev::Lose));
    let lay = at(&w, 1);
    for _ in 0..30 { w.step_party(&[REST, Input { mx: 1., attack: true, ..REST }]); }
    assert_eq!(at(&w, 1), lay, "whoever lies there goes nowhere");
    w.raise(1, 1);
    for _ in 0..30 { w.step_party(&[REST, Input { mx: 1., ..REST }]); }
    assert!(w.stands(1) && at(&w, 1).0 > lay.0 + 0.5);
    // With nobody left standing it is over.
    w.by(0, |w| w.player.lives = 1);
    w.by(1, |w| w.player.lives = 1);
    for k in 0..2 { let p = at(&w, k); puts(&mut w, k, p.0, p.1); w.lab_bomb(p.0, p.1); }
    for _ in 0..40 { w.step_party(&[REST; 2]); }
    assert_eq!(w.phase, Phase::Lost);
}

#[test]
fn a_creature_goes_for_whoever_it_has_noticed_and_keeps_to_them() {
    let mut w = lab(2);
    puts(&mut w, 0, 5.5, 7.5);
    puts(&mut w, 1, 14.5, 7.5);
    let (a, b) = (w.lab_guard(8.5, 7.5, false), w.lab_guard(11.5, 7.5, false));
    for m in &mut w.mobs { m.set(Mode::Chase); m.timer = 6.; }
    let far = |w: &World, id: u32, k: usize| { let m = w.mobs.iter().find(|m| m.id == id).unwrap(); let p = at(w, k); (m.x - p.0).hypot(m.y - p.1) };
    for _ in 0..40 { w.step_party(&[REST; 2]); }
    assert!(far(&w, a, 0) < 1.6 && far(&w, b, 1) < 1.6, "{} {} {:?}", far(&w, a, 0), far(&w, b, 1), w.mobs.iter().map(|m| (m.mode, m.x, m.y)).collect::<Vec<_>>());
    for _ in 0..240 { for k in 0..2 { w.by(k, |w| w.player.lives = 3); } w.step_party(&[REST; 2]); }
    assert!(w.events.iter().enumerate().filter(|(_, e)| e.kind == Ev::Hurt).map(|(i, _)| w.whose(i)).collect::<std::collections::BTreeSet<_>>().len() == 2, "each was struck by the one beside them");
}

#[test]
fn a_creature_leaves_whoever_lies_there_and_turns_to_who_strikes_it() {
    let mut w = lab(2);
    puts(&mut w, 0, 5.5, 7.5);
    puts(&mut w, 1, 11.5, 7.5);
    let id = w.lab_guard(7.5, 7.5, false);
    for m in &mut w.mobs { m.set(Mode::Chase); m.timer = 60.; (m.hp, m.max_hp) = (900, 900); }
    w.by(0, |w| w.player.lives = 1);
    for _ in 0..600 { w.by(1, |w| w.player.lives = 3); w.step_party(&[REST; 2]); }
    let m = w.mobs.iter().find(|m| m.id == id).unwrap();
    assert!(!w.stands(0) && (m.x - 11.5).hypot(m.y - 7.5) < 2.5, "it stands at {:.1},{:.1}", m.x, m.y);
}

#[test]
fn what_falls_apart_goes_to_whoever_looks_at_it() {
    let mut w = lab(2);
    puts(&mut w, 0, 4.5, 4.5);
    puts(&mut w, 1, 13.5, 10.5);
    for k in 0..2 { w.by(k, |w| w.player.ether = 0.); }
    let id = w.lab_guard(12.5, 10.5, false);
    let i = Input { aim: Some(std::f32::consts::PI), attack: true, ..REST };
    for n in 0..900 { w.by(1, |w| w.player.lives = 3); w.step_party(&[REST, Input { attack: n % 40 == 0, ..i }]); }
    assert!(w.mobs.iter().all(|m| m.id != id || m.mode == Mode::Dead));
    assert!(w.seat(1).ether > 0. && w.seat(0).ether == 0., "{} {}", w.seat(0).ether, w.seat(1).ether);
}

#[test]
fn a_seat_keeps_its_number_when_somebody_leaves() {
    let mut w = lab(3);
    w.quits(1);
    assert_eq!((w.seats(), w.stands(1), w.left(1), w.stands(2)), (3, false, true, true));
    for _ in 0..30 { w.step_party(&[REST; 3]); }
    assert!(!w.joins_at(2, Delver::ALL[0]) && !w.joins_at(PARTY_MAX, Delver::ALL[0]));
    assert!(w.joins_at(1, Delver::ALL[1]) && w.stands(1) && w.who(1) == Delver::ALL[1]);
    assert_eq!(w.joins(Delver::ALL[0]), Some(3));
    assert_eq!(w.joins(Delver::ALL[0]), None);
    let all: Vec<_> = (0..4).map(|k| at(&w, k)).collect();
    for a in 0..4 { for b in 0..a { assert!((all[a].0 - all[b].0).hypot(all[a].1 - all[b].1) > 0.4, "{all:?}"); } }
}

#[test]
fn a_courtyard_guest_takes_a_free_stone_while_the_owner_is_elsewhere() {
    use gem_core::courtyard_ward::{COURTYARD_SOCKET, LANDING_PADS};
    let mut w = World::above(7, Delver::ALL[0]);
    let start = at(&w, 0);
    assert!(!w.at_courtyard_socket(), "the crystal is out of reach from the entrance");
    puts(&mut w, 0, COURTYARD_SOCKET.0, COURTYARD_SOCKET.1);
    assert!(w.at_courtyard_socket(), "the courtyard socket can be reached");
    let stones = w.courtyard_arrival().expect("a clear landing stone");
    puts(&mut w, 0, stones.0, stones.1);
    let next = w.courtyard_arrival().expect("a second landing stone");
    assert_ne!(stones, next);
    puts(&mut w, 0, start.0, start.1);
    let gems = w.player.gems;
    assert!(w.joins_courtyard(1, Delver::ALL[1]));
    assert_eq!(at(&w, 1), stones);
    assert_eq!((at(&w, 0), w.player.gems), (start, gems));
    assert_eq!(w.seat(1).z, w.floor.ground_at(stones.0, stones.1));
    assert_eq!(w.courtyard_arrival(), Some(next));
    assert!(LANDING_PADS.contains(&stones) && LANDING_PADS.contains(&next));
    let below = &mut World::new(7, Delver::ALL[0]);
    assert!(!below.joins_courtyard(1, Delver::ALL[1]));
    assert_eq!(below.seats(), 1);
}

#[test]
fn a_new_courtyard_guest_cannot_open_an_earlier_guests_locker() {
    use gem_core::locker::Locker;
    let mut w = World::above(7, Delver::ALL[0]);
    let start = at(&w, 0);
    assert!(w.joins_courtyard(1, Delver::ALL[1]));
    puts(&mut w, 1, start.0, start.1);
    for seat in 0..=1 {
        w.by(seat, |w| {
            (w.player.items, w.player.gaps) = (vec![Item::Bomb], 0);
            let slot = w.player.find(Item::Bomb).expect("a bomb in the bag");
            assert!(w.use_locker(Locker::Supply(slot, Item::Bomb)), "seat {seat} has a locker at the entrance");
        });
    }
    assert!(!w.close_courtyard_party(), "the guest is still here");
    w.quits(1);
    assert!(w.joins_courtyard(1, Delver::ALL[2]));
    assert!(w.by(1, |w| w.locker_contents().is_empty()));
    assert_eq!(w.locker_contents().len(), 1);
    w.quits(1);
    assert!(w.close_courtyard_party());
    let home = World::resume(&w.save_exact()).expect("the owner's solo courtyard can be resumed");
    assert_eq!((home.seats(), home.locker_contents()), (1, w.locker_contents()));
}

#[test]
fn a_courtyard_owner_copy_keeps_their_yard_and_leaves_the_visit_intact() {
    let mut w = World::above(7, Delver::ALL[0]);
    assert!(w.joins_courtyard(1, Delver::ALL[1]));
    let crate_id = w.floor.things.iter().find(|t| t.kind == ThingKind::Crate).unwrap().id;
    w.floor.things[crate_id].gone = true;
    let bags = [(55.5, 50.5), (57.5, 50.5)].into_iter().enumerate().map(|(seat, (x, y))| {
        let room = w.floor.room_of(x, y) as usize;
        let bag = w.floor.add_thing(ThingKind::Satchel, x, y, room);
        (bag.state, bag.n) = (seat as u8, 8);
        let id = bag.id;
        let (x, y) = w.satchel_spot(id, 0).expect("a place in the bag");
        let item = w.floor.add_thing(ThingKind::Drop, x, y, room);
        item.n = Item::Bomb as i32;
        (id, item.id)
    }).collect::<Vec<_>>();
    for (bag, item) in &bags { assert_eq!(w.satchel_holds(*bag), vec![(*item, 0)]); }
    let home = w.courtyard_owner_copy().expect("the yard can be saved while hosting");
    assert_eq!((home.seats(), home.delver, at(&home, 0)), (1, w.delver, at(&w, 0)));
    assert!(home.floor.things[crate_id].gone);
    assert!(!home.floor.things[bags[0].0].gone && !home.floor.things[bags[0].1].gone);
    assert!(home.floor.things[bags[1].0].gone && home.floor.things[bags[1].1].gone);
    assert!(w.stands(1) && !w.floor.things[bags[1].0].gone && !w.floor.things[bags[1].1].gone);
}

#[test]
fn a_seat_may_be_taken_out_of_order_and_the_first_may_go() {
    let mut w = lab(1);
    let had = w.player.gems;
    let of = |d: Delver| World::new(1, d).player.gems;
    assert!(w.joins_at(2, Delver::ALL[1]));
    assert_eq!((w.seats(), w.left(1), w.stands(2)), (3, true, true));
    assert!(w.joins_at(1, Delver::ALL[2]));
    let all = had + of(Delver::ALL[1]) + of(Delver::ALL[2]);
    assert_eq!(w.player.gems, all);
    w.quits(0);
    puts(&mut w, 1, 8.5, 7.5);
    for _ in 0..30 { w.step_party(&[Input { mx: 1., ..REST }, Input { mx: 1., ..REST }, REST]); }
    assert!(w.phase == Phase::Play && !w.stands(0) && at(&w, 1).0 > 9.);
    let b = World::resume(World::party(3, &[Delver::ALL[0]; 2]).checkpoint()).unwrap();
    assert_eq!(b.seats(), 2);
    assert!(w.joins_at(0, Delver::ALL[0]));
    assert_eq!(w.player.gems, all, "nobody brings their gems twice");
}

#[test]
fn a_save_brings_back_the_party_and_only_one_that_can_go_on() {
    let ds = [Delver::ALL[0], Delver::ALL[1], Delver::ALL[2]];
    let w = World::party(21, &ds);
    let text = w.checkpoint().to_string();
    let mut b = World::resume(&text).expect("a party");
    assert_eq!((0..3).map(|k| b.who(k)).collect::<Vec<_>>(), ds);
    assert_eq!(b.checkpoint(), text);
    assert_eq!((0..3).map(|k| (b.seat(k).items.clone(), b.seat(k).lives)).collect::<Vec<_>>(), (0..3).map(|k| (w.seat(k).items.clone(), w.seat(k).lives)).collect::<Vec<_>>());
    for _ in 0..60 { b.step_party(&[REST; 3]); }
    let lives = |of: [i32; 3]| { let mut parts: Vec<String> = text.split(' ').map(|s| s.to_string()).collect(); let mut k = 0; for p in &mut parts { if p.starts_with("lives=") { *p = format!("lives={}", of[0]); } else if p.starts_with("seat") { k += 1; let was = p.split('~').find(|q| q.starts_with("lives=")).unwrap().to_string(); *p = p.replace(&format!("~{was}~"), &format!("~lives={}~", of[k])); } } parts.join(" ") };
    assert!(World::resume(&lives([0, 1, 0])).is_some_and(|w| !w.stands(0) && w.stands(1) && !w.stands(2)));
    for bad in [[0, 0, 0], [99, 1, 1], [1, 99, 1], [1, -1, 1]] { assert!(World::resume(&lives(bad)).is_none(), "{bad:?}"); }
}

#[test]
fn two_play_a_whole_run_in_one_world() {
    let runs = gem_asked::map(0..3, |k| {
        let (seed, mut back) = ([3, 7, 12][k as usize], 0);
        let mut w = World::party(seed, &[Delver::ALL[0], Delver::ALL[1]]);
        let mut bots = [Mate::new(false), Mate::new(true)];
        let (mut n, mut stood) = (0, [true; 2]);
        while !matches!(w.phase, Phase::Won | Phase::Lost) && n < 40 * 3600 {
            let mut i = [REST; 2];
            for k in 0..2 { w.sit(k); if w.stands(k) { i[k] = bots[k].play(&w); } }
            w.step_party(&i);
            for (_, p) in w.everybody() { assert!(p.x.is_finite() && w.floor.tile(p.x, p.y).open(), "seed {seed}: in a wall at {},{}", p.x, p.y); }
            w.events.clear();
            if w.phase == Phase::Crossroads { w.climb_out(); }
            let now = [w.stands(0), w.stands(1)];
            back += (0..2).filter(|k| now[*k] && !stood[*k]).count();
            stood = now;
            n += 1;
        }
        println!("seed {seed}: {:?} on floor {} after {} steps, {} gems, {:?}, {:?}", w.phase, w.depth, n, w.player.gems, w.ended_by, (0..2).map(|k| w.seat(k).lives).collect::<Vec<_>>());
        (matches!(w.phase, Phase::Won | Phase::Lost), w.depth, back)
    });
    let back: usize = runs.iter().map(|r| r.2).sum();
    println!("{back} brought back");
    assert!(runs.iter().all(|r| r.0), "every run comes to an end");
    assert!(runs.iter().any(|r| r.1 > 1), "they get down a stair together");
}

#[test]
fn the_same_is_given_and_the_same_comes_of_it() {
    let run = |sits: usize| {
        let mut w = World::party(5, &[Delver::ALL[0], Delver::ALL[2]]);
        let mut bots = [Bot::new(true), Bot::new(true)];
        for _ in 0..3000 {
            let mut i = [REST; 2];
            for k in 0..2 { w.sit(k); i[k] = bots[k].play(&w); }
            // Whoever's machine it is stays seated between two steps.
            w.sit(sits);
            w.step_party(&i);
            w.events.clear();
        }
        sums(&w)
    };
    assert_eq!(run(0), run(1));
}


#[test]
fn a_tape_of_a_party_plays_back_to_the_same_run() {
    use gem_core::tape::{Between, party::{Begins, Recorder, Tape, play}};
    let begins = Begins::New { seed: 9, delvers: vec![Delver::ALL[0], Delver::ALL[1]] };
    let mut w = begins.world().unwrap();
    let mut r = Recorder::new(begins, &w);
    let mut bots = [Bot::new(true), Bot::new(false), Bot::new(true)];
    for n in 0..2400 {
        if n == 600 { assert!(w.joins_at(2, Delver::ALL[2])); r.joins(2, Delver::ALL[2]); }
        if n == 900 { let b = Between::UseItem(0); w.by(1, |w| b.on(w)); r.between(1, b); }
        if n == 1500 { w.quits(0); r.leaves(0); }
        let mut i = [REST; 3];
        for k in 0..w.seats() { w.sit(k); if w.stands(k) { i[k] = bots[k].play(&w); } }
        let seats = w.seats();
        w.step_party(&i[..seats]);
        w.events.clear();
        r.step(&i[..seats], &w);
    }
    r.close(&w);
    let text = r.tape().to_text();
    let t = Tape::from_text(&text).expect("what was written can be read");
    assert_eq!(t.steps(), 2400);
    let (b, parted) = play(&t, |_| {}).unwrap();
    assert_eq!(parted, None);
    assert_eq!(sums(&b), sums(&w));
    assert_eq!(Tape::from_text(&text.replacen("leaves 0", "leaves 1", 1)), None);
}

#[test]
fn whoever_falls_through_the_floor_takes_the_others_along_and_alone_pays_for_it() {
    let mut w = (1..200).map(|s| World::party(s, &[Delver::ALL[0]; 2])).find(|w| w.floor.things.iter().any(|t| t.kind == ThingKind::Slab)).expect("one in two hundred has thin ground");
    w.mobs.clear();
    let (x, y) = w.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).unwrap();
    for k in 0..2 { w.by(k, |w| (w.player.lives, w.player.max_lives) = (3, 3)); }
    puts(&mut w, 1, x, y);
    for _ in 0..1200 { if w.depth > 1 { break; } w.step_party(&[REST; 2]); }
    assert_eq!((w.depth, w.seat(0).lives, w.seat(1).lives), (2, 3, 2));
    let fell = w.events.iter().position(|e| e.kind == Ev::Descend).expect("it is told");
    assert_eq!(w.whose(fell), 1, "and by whom");
    let (a, b) = (at(&w, 0), at(&w, 1));
    assert!((a.0 - b.0).hypot(a.1 - b.1) < 6., "they are found together: {a:?} {b:?}");
}

#[test]
fn a_tape_played_to_its_end_can_be_gone_on_with_as_if_nobody_had_stopped() {
    use gem_core::tape::party::{Begins, Recorder, Tape, play};
    let begins = Begins::New { seed: 4, delvers: vec![Delver::ALL[0]; 2] };
    let walks = |n: u32| [Input { mx: 1., ..REST }, if n < 130 { REST } else { Input { my: 1., ..REST } }];
    let go = |w: &mut World, r: &mut Recorder, from: u32, to: u32| for n in from..to { let i = walks(n); w.step_party(&i); w.events.clear(); r.step(&i, w); };
    let mut w = begins.world().unwrap();
    let mut whole = Recorder::new(begins, &w);
    go(&mut w, &mut whole, 0, 150);
    let half = Tape::from_text(&whole.tape().to_text()).unwrap();
    go(&mut w, &mut whole, 150, 300);
    let (mut b, parted) = play(&half, |_| {}).unwrap();
    assert_eq!(parted, None);
    let mut on = Recorder::after(half);
    go(&mut b, &mut on, 150, 300);
    assert_eq!(on.tape().to_text(), whole.tape().to_text());
}

#[test]
fn a_stick_that_says_nothing_sensible_moves_nobody() {
    for k in 0..2 { for n in [f32::NAN, f32::INFINITY] {
        let mut w = lab(2);
        let mut hands = [REST; 2];
        hands[k] = Input { mx: n, my: n, pitch: n, aim: Some(n), ..REST };
        for _ in 0..90 { w.step_party(&hands); }
        for o in 0..2 { w.sit(o); gem_core::play::check::step(&w).unwrap_or_else(|e| panic!("{n} from seat {k}, seat {o}: {e}")); }
    } }
}

#[test]
fn the_floors_spikes_find_everybody_who_stands_on_them() {
    let mut w = lab(3);
    let i = w.floor.add_thing(ThingKind::Spikes, 9.5, 7.5, 0).id;
    for (k, x) in [(0, 9.3), (1, 9.7), (2, 14.5)] { puts(&mut w, k, x, 7.5); }
    let had: Vec<i32> = (0..3).map(|k| w.seat(k).lives).collect();
    for _ in 0..120 { w.step_party(&[REST; 3]); if w.floor.things[i].state == 2 { break; } }
    let lost: Vec<i32> = (0..3).map(|k| had[k] - w.seat(k).lives).collect();
    assert_eq!(lost, [1, 1, 0]);
}

#[test]
fn a_dart_stops_in_whoever_it_meets_first() {
    for first in 0..2 {
        let mut w = lab(2);
        let i = w.floor.add_thing(ThingKind::Dart, 9.5, 7.5, 0).id;
        assert!(w.machine_for(i), "no wall to shoot from");
        // It comes from the east.
        puts(&mut w, first, 12.5, 7.5);
        puts(&mut w, 1 - first, 6.5, 7.5);
        let had = [w.seat(0).lives, w.seat(1).lives];
        let t = &mut w.floor.things[i];
        (t.state, t.t) = (1, 0.);
        for _ in 0..120 { w.step_party(&[REST; 2]); }
        assert_eq!((had[first] - w.seat(first).lives, had[1 - first] - w.seat(1 - first).lives), (1, 0), "seat {first} stands in front");
    }
}

#[test]
fn the_arms_of_an_arena_do_not_reach_through_its_wall() {
    // Every arena on the first floor of so many seeds.
    let mut swept = [0; 2];
    for seed in 1..40 {
        let mut w = World::party(seed, &[Delver::ALL[0], Delver::ALL[1]]);
        let Some(t) = w.floor.things.iter().find(|t| t.kind == ThingKind::Plinth).cloned() else { continue };
        // The nearest place that is not in there.
        let out = (0..w.floor.tiles.len()).filter(|i| w.floor.tiles[*i].open() && w.floor.room_at[*i] as usize != t.room).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).min_by(|a, b| (a.0 - t.x).hypot(a.1 - t.y).total_cmp(&(b.0 - t.x).hypot(b.1 - t.y))).unwrap();
        w.mobs.clear();
        puts(&mut w, 0, t.x + 1.5, t.y);
        puts(&mut w, 1, out.0, out.1);
        w.step_party(&[REST; 2]);
        w.arena = Some(gem_core::Arena { x: t.x, y: t.y, from: w.time, until: w.time + 8., angle: 0., arms: 3, inner: 0.9, outer: 9., room: t.room as i32 });
        for _ in 0..400 { w.step_party(&[REST; 2]); }
        for k in 0..2 { swept[k] += (w.seat(k).lives < 3) as u32; }
    }
    assert!(swept[0] > 0 && swept[1] == 0, "{swept:?}");
}

/// Over a line what one presses counts late. Nobody may have to pay for that among the arms: whoever starts them has the first of them far
/// away, but the other may stand anywhere, and here it is where one of them begins.
#[test]
fn two_get_through_an_arena_a_quarter_of_a_second_late() {
    use gem_core::tuning::{ARENA_ARMS, ARENA_S, ARENA_WINDUP};
    let (mut rooms, mut hit) = (0, vec![]);
    for seed in 1..40 {
        let mut w = World::party(seed, &[Delver::ALL[0], Delver::ALL[1]]);
        let Some(t) = w.floor.things.iter().find(|t| t.kind == ThingKind::Plinth).cloned() else { continue };
        w.mobs.clear();
        let shut: Vec<bool> = w.floor.flags.iter().map(|g| g & gem_core::map::SOLID != 0).collect();
        let free = |a: f32| (15..30).map(|d| (t.x + a.cos() * d as f32 / 10., t.y + a.sin() * d as f32 / 10.)).find(|p| !gem_core::nav::bumps(&w.floor, p.0, p.1, 0.3, &shut));
        let Some((one, other)) = (0..24).map(|k| k as f32 * 0.26).find_map(|a| Some((free(a)?, free(a + 2.1)?))) else { continue };
        puts(&mut w, 0, one.0, one.1);
        puts(&mut w, 1, other.0, other.1);
        w.step_party(&[REST; 2]);
        let r = &w.floor.rooms[t.room];
        let outer = ((r.w.min(r.h) + 2) as f32 / 2.).max(5.);
        w.arena = Some(gem_core::Arena { x: t.x, y: t.y, from: w.time + ARENA_WINDUP, until: w.time + ARENA_WINDUP + ARENA_S, angle: (other.1 - t.y).atan2(other.0 - t.x), arms: ARENA_ARMS, inner: 0.9, outer, room: t.room as i32 });
        let (mut bots, mut late) = ([Mate::new(true), Mate::new(false)], std::collections::VecDeque::from(vec![[REST; 2]; 15]));
        // With nobody left the arms stand still.
        while w.arena.is_some() && w.phase == Phase::Play {
            late.push_back([0, 1].map(|k| w.by(k, |w| bots[k].play(w))));
            w.step_party(&late.pop_front().unwrap());
        }
        rooms += 1;
        hit.extend((0..2).filter(|k| w.seat(*k).lives < 3).map(|k| (seed, k)));
    }
    assert!(rooms > 5 && hit.is_empty(), "{rooms} rooms, hit in {hit:?}");
}

#[test]
fn each_flame_tells_of_the_air_about_whoever_carries_it() {
    let burns = *gem_matter::Stuff::ALL.iter().find(|s| s.row().airs.as_ref().is_some_and(|a| a.fuel > 0.)).unwrap();
    let at = [8.5, 16.5];
    let set = |n: usize, xs: &[f32]| {
        let mut w = lab(n);
        for (k, x) in xs.iter().enumerate() { puts(&mut w, k, *x, 7.5); w.by(k, |w| (w.player.lamp_up, w.player.oil) = (true, 100.)); }
        w.lab_gas(burns, 9.5, 7.5, 3., 0.4);
        w
    };
    let (mut both, mut alone) = (set(2, &at), at.map(|x| set(1, &[x])));
    let mut differ = 0;
    for n in 0..8 {
        both.step_party(&[REST; 2]);
        for w in &mut alone { w.step(&REST); }
        let told = [0, 1].map(|k| both.by(k, |w| w.air_tells()));
        assert_eq!(told, [0, 1].map(|k: usize| alone[k].air_tells()), "step {n}: as if each stood there alone");
        differ += (told[0] > told[1]) as u32;
    }
    assert!(differ > 0, "the one beside it is told more than the one far off");
}

/// Whoever comes late, or has gone astray, is handed the party as it stands.
#[test]
fn a_party_that_is_read_goes_on_to_the_bit_with_somebody_lying_there() {
    for (seed, falls) in [(3, None), (7, Some(0)), (12, Some(1))] {
        let mut a = World::party(seed, &[Delver::ALL[0], Delver::ALL[3], Delver::ALL[4]]);
        let mut bots = [Mate::new(true), Mate::new(false), Mate::new(true)];
        let mut go = |a: &mut World, mut b: Option<&mut World>, n: usize| for _ in 0..n {
            let mut i = [REST; 3];
            for k in 0..3 { a.sit(k); if a.stands(k) { i[k] = bots[k].play(a); } }
            a.sit(0);
            a.step_party(&i);
            a.events.clear();
            if let Some(b) = &mut b { b.step_party(&i); b.events.clear(); }
        };
        go(&mut a, None, 1500);
        if let Some(k) = falls { a.by(k, |w| (w.player.lives, w.player.act) = (0, Act::Dead)); }
        go(&mut a, None, 10);
        let text = a.party_whole();
        let mut b = World::party_again(&text).unwrap_or_else(|| panic!("seed {seed} does not read"));
        assert_eq!(b.party_whole(), text, "seed {seed}");
        assert_eq!(gem_core::tape::sums(&a), gem_core::tape::sums(&b), "seed {seed}");
        for n in 0..12 { go(&mut a, Some(&mut b), 120); assert_eq!(gem_core::tape::sums(&a), gem_core::tape::sums(&b), "seed {seed}, {n}"); }
        assert!(World::party_again(&text[..text.len() - 3]).is_none() && World::party_again("").is_none());
    }
}

#[test]
fn friends_do_not_stay_in_one_place_and_cannot_shut_each_other_in() {
    let mut w = lab(2);
    let (x, y) = at(&w, 0);
    puts(&mut w, 1, x, y);
    for _ in 0..90 { w.step_party(&[Input::default(); 2]); }
    let ((ax, ay), (bx, by)) = (at(&w, 0), at(&w, 1));
    assert!((ax - bx).hypot(ay - by) > 0.75, "{ax} {ay}, {bx} {by}");
    // One goes straight at the other, who stands still, and comes out behind them.
    let (dx, dy) = (bx - ax, by - ay);
    let d = dx.hypot(dy);
    let go = Input { mx: dx / d, my: dy / d, aim: Some(dy.atan2(dx)), ..Input::default() };
    for _ in 0..60 { w.step_party(&[go, Input::default()]); }
    let (a, b) = (at(&w, 0), at(&w, 1));
    assert!((a.0 - b.0) * dx + (a.1 - b.1) * dy > 0., "{a:?} did not get past {b:?}");
}

/// Whoever asks a moment later than another does not take the new run away again, and nobody can end a run that is under way.
#[test]
fn another_run_begins_only_when_the_last_is_over_and_with_whoever_is_still_here() {
    let mut w = World::party(3, &Delver::ALL[..3]);
    let sums = |w: &World| gem_core::tape::sums(w);
    let was = sums(&w);
    w.party_anew(8);
    assert_eq!(sums(&w), was);
    w.quits(1);
    w.phase = Phase::Lost;
    w.party_anew(8);
    assert_eq!((w.seed, w.phase, w.seats(), w.seated()), (8, Phase::Play, 3, 0));
    assert_eq!([0, 1, 2].map(|k| (w.left(k), w.who(k))).map(|s| (s.0, if s.0 { Delver::ALL[0] } else { s.1 })), [(false, Delver::ALL[0]), (true, Delver::ALL[0]), (false, Delver::ALL[2])]);
    let was = sums(&w);
    w.party_anew(9);
    assert_eq!(sums(&w), was);
    // And without the first, whose seat stays where it is.
    w.quits(0);
    w.phase = Phase::Won;
    w.party_anew(9);
    assert!(w.left(0) && w.left(1) && w.stands(2) && w.seed == 9);
    for _ in 0..120 { w.step_party(&[Input::default(); 3]); }
    assert_eq!(w.phase, Phase::Play);
}

/// Everybody's satchel is their own: whoever goes down without it finds it by the next stair, and nobody else has lost anything by it.
#[test]
fn whoever_leaves_their_satchel_above_takes_it_from_nobody_else() {
    use gem_core::data::Item;
    let all: Vec<Item> = Item::ALL.iter().copied().take(9).collect();
    let has = |w: &World, k: usize| (w.seat(k).wears_satchel(), w.seat(k).items.clone());
    for off in [vec![0], vec![1], vec![0, 1]] {
        let mut w = World::party(8, &[Delver::Vagrant; 2]);
        w.mobs.clear();
        let (x, y) = w.floor.start;
        for k in 0..2 { w.by(k, |w| (w.player.items, w.player.gaps) = (all.clone(), 0)); }
        for k in &off {
            // Whoever is not at it is out of the way.
            for turn in 0..16 { if w.seat(*k).wears_satchel() {
                puts(&mut w, *k, x, y);
                let mut i = [REST; 2];
                i[*k] = Input { aim: Some(turn as f32 * 0.4 + *k as f32 * 3.), bag: true, ..REST };
                w.step_party(&i);
            } }
            assert!(!w.seat(*k).wears_satchel(), "{off:?}: {k} still has it");
        }
        let was = [has(&w, 0), has(&w, 1)];
        let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < 8 && !t.gone).expect("a stair").clone();
        w.mobs.clear();
        w.player.gems = w.toll;
        let d = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().find(|d| { let i = w.floor.idx(s.x + d.0, s.y + d.1); w.floor.tiles[i] == gem_core::map::Tile::Floor && w.floor.flags[i] & gem_core::map::SOLID == 0 }).expect("room before it");
        for k in 0..2 { puts(&mut w, k, s.x + d.0, s.y + d.1); w.by(k, |w| w.player.room = w.floor.room_of(s.x + d.0, s.y + d.1)); }
        for n in 0..240 { if w.depth == 1 { let i = Input { aim: Some((-d.1).atan2(-d.0)), pitch: -0.4, use_: n % 12 == 11, ..REST }; w.step_party(&[i; 2]); } }
        assert_eq!(w.depth, 2, "{off:?}: {:?} {}", w.prompt, w.notice);
        for (what, w) in [("begun again", World::resume(w.checkpoint()).expect("begun again")), ("a save", World::party_again(&w.party_whole()).expect("a save")), ("below", w)] {
            assert_eq!([has(&w, 0), has(&w, 1)], was, "{off:?}, {what}");
            let stand: Vec<usize> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Satchel && !t.gone).map(|t| w.satchel_holds(t.id).len()).collect();
            assert_eq!(stand, vec![5; off.len()], "{off:?}, {what}: each with what was in it");
            w.audit().unwrap();
        }
    }
}

// ------------------------------------------------------------ two at once
/// Whoever comes first by number has no advantage that anybody could see, and nothing is there twice.
#[test]
fn both_strike_the_same_creature_in_the_same_step_and_both_blows_count() {
    let strikes = |who: [bool; 2]| {
        let mut w = lab(2);
        puts(&mut w, 0, 7.4, 7.5);
        puts(&mut w, 1, 9.6, 7.5);
        let id = w.lab_guard(8.5, 7.5, false);
        for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; m.reel(9.); (m.hp, m.max_hp) = (90, 90); }
        let aims = [0., std::f32::consts::PI];
        for n in 0..40 { w.step_party(&[0, 1].map(|k| Input { aim: Some(aims[k]), attack: who[k] && n == 0, ..REST })); w.audit().unwrap(); }
        90 - w.mobs.iter().find(|m| m.id == id).unwrap().hp
    };
    let (a, b, both) = (strikes([true, false]), strikes([false, true]), strikes([true, true]));
    assert!(a > 0 && b > 0 && both == a + b, "one {a}, the other {b}, both {both}");
}
#[test]
fn both_reach_for_the_same_thing_and_one_of_them_has_it() {
    use gem_core::data::Item;
    for (kind, n) in [(ThingKind::Drop, Item::Healing as i32), (ThingKind::Gem, 0)] {
        let mut w = lab(2);
        for k in 0..2 { w.by(k, |w| (w.player.items, w.player.gaps) = (vec![], 0)); }
        puts(&mut w, 0, 7.7, 7.5);
        puts(&mut w, 1, 9.3, 7.5);
        let room = w.floor.room_of(8.5, 7.5).max(0) as usize;
        let gems = w.player.gems;
        w.floor.add_thing(kind, 8.5, 7.5, room).n = n;
        let i = w.floor.things.len() - 1;
        let aims = [0., std::f32::consts::PI];
        for n in 0..30 { w.step_party(&[0, 1].map(|k| Input { aim: Some(aims[k]), pitch: -0.9, use_: n == 5, ..REST })); w.audit().unwrap(); }
        assert!(w.floor.things[i].gone, "{kind:?} still lies there: {:?}", w.prompt);
        let has: usize = (0..2).map(|k| w.seat(k).items.len()).sum::<usize>() + (w.player.gems - gems) as usize;
        assert_eq!(has, 1, "{kind:?}");
    }
}
#[test]
fn two_who_kick_one_stone_from_both_sides_hold_it_and_from_one_side_send_it_further() {
    let goes = |who: &[f32]| {
        let mut w = lab(2);
        for k in 0..2 { puts(&mut w, k, if who.get(k).is_some_and(|a| *a > 1.) { 9.3 } else { 7.7 }, if k == 0 { 7.4 } else { 7.6 }); }
        let id = w.lab_piece(gem_matter::Figure::Rubble0, 8.5, 7.5, 0.1);
        for _ in 0..30 { w.step_party(&[REST; 2]); }
        let from = w.lost.iter().find(|l| l.id == id).expect("a stone").at;
        for k in 0..2 { puts(&mut w, k, if who.get(k).is_some_and(|a| *a > 1.) { from.0 + 0.8 } else { from.0 - 0.8 }, from.1); }
        w.step_party(&[0, 1].map(|k| Input { aim: who.get(k).copied().or(Some(0.)), kick: k < who.len(), ..REST }));
        // Where it is after a moment, before it has rolled into anything. A foot takes some steps to get there.
        for _ in 0..24 { w.step_party(&[0, 1].map(|k| Input { aim: who.get(k).copied().or(Some(0.)), ..REST })); w.audit().unwrap(); }
        w.lost.iter().find(|l| l.id == id).map(|l| l.at.0 - from.0).expect("the stone")
    };
    let pi = std::f32::consts::PI;
    let (one, both, against) = (goes(&[0.]), goes(&[0., 0.]), goes(&[0., pi]));
    assert!(one > 0.2 && both > one * 1.3 && against.abs() < one * 0.4, "one {one:.2}, both {both:.2}, against each other {against:.2}");
}
#[test]
fn each_picks_a_kit_and_the_works_of_a_floor_are_hung_once() {
    let mut w = World::party(4, &[Delver::ALL[0], Delver::ALL[1]]);
    let hung = |w: &World| (w.floor.things.len(), w.lost.len());
    let kit = |w: &mut World, k: usize, n: u8| {
        let i = [0, 1].map(|s| Input { bench: if s == k { n } else { 0 }, ..REST });
        w.step_party(&i);
        w.audit().unwrap();
    };
    kit(&mut w, 0, 21);
    let once = hung(&w);
    kit(&mut w, 1, 24);
    assert_eq!([w.seat(0).arms.kit, w.seat(1).arms.kit], [21, 24], "{:?}", w.notice);
    assert_eq!(hung(&w), once);
    // Whoever goes along is seen with what they hold.
    for k in 0..2 { let p = w.seat(k); assert_eq!(gem_core::seen::blade(p, 0).0, p.weapon.figure()); }
}

/// With the toll in hand and gems left that both would rather fetch, each is at the stair only because the other is. It was four minutes
/// before a stair that stood open.
#[test]
fn two_at_an_open_stair_do_not_let_each_other_go_first_for_ever() {
    for (seed, lag) in [(5, 10), (5, 0), (7, 10), (11, 10), (12, 14)] {
        let mut w = World::party(seed, &[Delver::ALL[0], Delver::ALL[1]]);
        w.mobs.clear();
        w.player.gems = w.toll;
        let s = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n < gem_core::ways::UP).cloned().expect("a stair");
        let shut: Vec<bool> = w.floor.flags.iter().map(|g| g & gem_core::map::SOLID != 0).collect();
        let free: Vec<(f32, f32)> = (0..48).map(|k| (k as f32 * 0.131, 1.6 + k as f32 % 3. * 0.6)).map(|(a, d)| (s.x + a.cos() * d, s.y + a.sin() * d)).filter(|p| !gem_core::nav::bumps(&w.floor, p.0, p.1, 0.3, &shut) && gem_core::nav::clear(&w.floor, p.0, p.1, s.x, s.y, false)).collect();
        puts(&mut w, 0, free[0].0, free[0].1);
        puts(&mut w, 1, free[free.len() - 1].0, free[free.len() - 1].1);
        let (mut bots, mut late) = ([Mate::new(true), Mate::new(true)], std::collections::VecDeque::from(vec![[REST; 2]; lag]));
        let mut n = 0;
        while w.depth == 1 {
            n += 1;
            assert!(n < 60 * 20, "seed {seed}, {lag} steps late: still up here, {:?}, the stair at {:?}, {:?}", [at(&w, 0), at(&w, 1)], (s.x, s.y), w.door_terms());
            late.push_back([0, 1].map(|k| w.by(k, |w| bots[k].play(w))));
            w.step_party(&late.pop_front().unwrap());
        }
    }
}
/// From both sides at the same stones, in the same step each time. Neither blow is lost, no stone falls twice, and it is through sooner.
#[test]
fn both_break_one_wall_from_its_two_sides() {
    use gem_core::{map::Biome, paving::TILE, tuning::EYE_H};
    // What stands there, in grains. Nobody has counted a wall that was never struck.
    let stands = |w: &World| w.floor.walls.at(7, 8).map_or(0, |b| w.floor.walls.left(b).map(|q| (0..3).map(|k| (q.to[k] - q.from[k]) as i64).product::<i64>()).sum::<i64>());
    let blows = |seed: u32, who: [bool; 2]| {
        let mut w = World::lab_walls(seed, Biome::Stone, 1);
        assert_eq!(w.joins(Delver::ALL[1]), Some(1));
        for k in 0..2 { w.by(k, |w| w.lab_pick()); }
        let mut first = 0;
        for n in 0..60 {
            if w.floor.tile(7.5, 8.5).open() { return (n, first); }
            let t = TILE as f32;
            // Where there is something left, both at the same place.
            let at = w.floor.walls.at(7, 8).and_then(|b| w.floor.walls.left(b).filter(|q| q.to[2] as f32 / t > 0.4 && (q.from[2] as f32) < 1.75 * t).max_by_key(|q| (q.from[2], -q.from[1])).map(|q| ((q.from[1] + q.to[1]) as f32 / 2. / t, (q.from[2] + q.to[2]) as f32 / 2. / t, [q.from[0] as f32 / t, q.to[0] as f32 / t])));
            let (y, z) = at.map_or((8.25, 1.7), |q| (q.0.clamp(8.1, 8.9), q.1.clamp(0.3, 1.7)));
            // Aimed as if it were 0.6 off. What is low and stands further back is aimed at where it is, or the blow goes into the floor.
            let far = at.map_or([0.6; 2], |q| [q.2[0] - 6.4, 8.6 - q.2[1]].map(|d| if (EYE_H - z) / 0.6 * d > EYE_H { d } else { 0.6 }));
            for (k, x) in [(0, 6.4), (1, 8.6)] { puts(&mut w, k, x, y); w.by(k, |w| w.player.ready_at = 0.); }
            let i = [(0., far[0]), (std::f32::consts::PI, far[1])].map(|(aim, far)| Input { aim: Some(aim), pitch: ((z - EYE_H) / far).atan(), ..REST });
            for step in 0..54 {
                w.step_party(&[0, 1].map(|k| Input { attack: step == 0 && who[k], ..i[k] }));
                let mut ids: Vec<u32> = w.lost.iter().map(|l| l.id).collect();
                ids.sort_unstable();
                assert!(ids.windows(2).all(|p| p[0] != p[1]), "one stone lies there twice");
            }
            w.audit().unwrap();
            if n == 0 { first = stands(&w); }
        }
        panic!("seed {seed}: {who:?} never got through");
    };
    let mut all = (0, 0, 0);
    for seed in 5..13 {
        let (a, b, both) = (blows(seed, [true, false]), blows(seed, [false, true]), blows(seed, [true, true]));
        assert!(both.1 > 0 && both.1 < a.1.min(b.1), "seed {seed}, left after the first blow: one {a:?}, the other {b:?}, both {both:?}");
        all = (all.0 + a.0, all.1 + b.0, all.2 + both.0);
    }
    // Which stones are left to aim at differs from wall to wall, and one alone may be lucky with one.
    assert!(all.2 < all.0.min(all.1), "blows: one {}, the other {}, both {}", all.0, all.1, all.2);
}

/// Whoever goes along sees the leg come up, in the step in which it does, and whoever was in front of it go: there is one world.
#[test]
fn a_kick_by_the_one_is_seen_by_the_other_and_sends_the_same_guard() {
    use gem_matter::moves::Does;
    let mut w = lab(2);
    puts(&mut w, 0, 5.5, 9.5);
    puts(&mut w, 1, 8.3, 7.5);
    w.lab_guard(9.5, 7.5, false);
    // A level kick reaches the standing guard. Asleep, it is folded into a heap.
    w.mobs[0].set(Mode::Idle);
    let from = w.mobs[0].x;
    let (mut seen, mut lands) = (vec![], false);
    for n in 0..60 {
        w.step_party(&[REST, Input { aim: Some(0.), kick: n == 0, ..REST }]);
        let p = w.seat(1);
        let (does, u) = gem_core::seen::does(p, 9.);
        if does == Does::Kick { seen.push(u); }
        lands |= w.mobs.first().is_some_and(|m| m.x > from + 0.5);
        assert!(gem_core::seen::does(w.seat(0), 9.).0 != Does::Kick, "only one of them kicks");
        w.audit().unwrap();
    }
    assert!(seen.len() > 20 && seen.windows(2).all(|s| s[1] >= s[0]) && seen.iter().any(|u| (0.45..0.6).contains(u)), "{seen:?}");
    assert!(lands, "the guard is where he was");
}

#[test]
fn a_friend_takes_only_the_kicks_closing_speed() {
    let mut w = lab(2);
    let from = (8.3, 7.5);
    let at = (9.5, 7.5);
    puts(&mut w, 0, from.0, from.1);
    puts(&mut w, 1, at.0, at.1);
    let kick = |vx: f32| {
        let mut w = w.clone();
        (w.player.face, w.player.vz) = (0., 0.1);
        w.by(1, |w| w.player.vx = vx);
        assert_eq!(w.kick_meets(), gem_core::kick::Meets::Friend(1));
        w.lab_strikes(from, at, 0., true);
        (w.seat(0).vx, w.seat(1).vx - vx, w.seat(1).sent_by_friend)
    };
    let (toward, away) = (kick(-2.), kick(2.));
    assert!(toward.0 < away.0 - 0.5 && toward.1 > away.1 + 0.5 && toward.2 && away.2,
        "same contact, approaching={toward:?}, retreating={away:?}");
    let separates = kick(2. * gem_core::tuning::kick::LEG);
    assert_eq!(separates, (0., 0., false));
}

#[test]
fn a_friend_can_kick_you_off_the_gallery_but_the_fall_leaves_one_heart() {
    use gem_core::heights::STOREY;
    for lives in [1, 3] {
        let mut w = World::lab_levels(7);
        w.mobs.clear();
        w.joins(Delver::ALL[1]).unwrap();
        w.floor.ceil.fill(STOREY * 4.);
        for y in 2..5 { for x in 14..19 {
            let i = w.floor.idx(x as f32 + 0.5, y as f32 + 0.5);
            w.floor.ground[i] = STOREY * 3.;
        }}
        w.lab_stand(16.5, 3.6);
        w.by(1, |w| {
            w.lab_stand(16.5, 4.95);
            w.player.lives = lives;
            w.player.safe_until = 0.;
        });
        for n in 0..120 {
            w.step_party(&[Input { aim: Some(std::f32::consts::FRAC_PI_2), kick: n == 0, ..REST }, REST]);
            if w.seat(1).z > 0. { assert_eq!(w.seat(1).lives, lives); }
        }
        let p = w.seat(1);
        assert!(p.y > 5. && p.z == w.floor.ground_at(p.x, p.y) && p.z <= 0. && p.vz == 0., "still at {} on {}", p.y, p.z);
        assert_eq!(p.lives, 1);
        assert!(!p.sent_by_friend);
    }
}

#[test]
fn the_picture_follows_each_seats_share_of_a_crowd_correction() {
    let mut w = lab(2);
    let from = [(8., 7.5), (8.2, 7.5)];
    for (seat, &(x, y)) in from.iter().enumerate() { puts(&mut w, seat, x, y); }

    w.step_party(&[REST, REST]);
    assert!(at(&w, 0).0 < from[0].0 && at(&w, 1).0 > from[1].0, "the seats make room for each other");
    for (seat, &start) in from.iter().enumerate() {
        let end = at(&w, seat);
        assert_eq!(w.drawn_delver_xy(seat, 0.), start);
        assert_eq!(w.drawn_delver_xy(seat, 1.), end);
        let middle = w.drawn_delver_xy(seat, 0.5);
        assert!((middle.0 - (start.0 + end.0) * 0.5).abs() < 1e-6 && middle.1 == start.1);
    }
}
