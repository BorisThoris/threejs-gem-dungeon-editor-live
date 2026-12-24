//! Whatever is carried can be thrown or laid down, lies there with its weight, and is there to be taken up again.

use gem_core::map::*;
use gem_core::*;
use gem_matter::Figure;

/// Where the trap is, and somebody in front of it who looks at it.
const AT: (f32, f32) = (9.5, 7.5);
fn lab(items: &[Item]) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.items, w.player.gaps, w.player.slots) = (items.to_vec(), 0, 16);
    w.player.safe_until = 0.;
    stand(&mut w, 3.5, 7.5);
    w.step(&Input::default());
    w.events.clear();
    w
}
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy, p.face) = (x, y, x, y, 0., 0., 0.); }
/// The eyes on the floor so far off.
fn eyes(far: f32) -> f32 { -(1.35f32 / far).atan() }
fn toss(w: &mut World, slot: u8, far: f32) { w.step(&Input { aim: Some(0.), pitch: eyes(far), slot, toss: true, ..Default::default() }); }
fn run(w: &mut World, s: f32) { for _ in 0..(s * 60.) as usize { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn lies(w: &World) -> Vec<&Thing> { w.floor.things.iter().filter(|t| !t.gone && t.kind == ThingKind::Drop).collect() }

#[test]
fn it_is_thrown_to_where_one_looks_and_is_not_used() {
    let mut wide = 0;
    for &item in Item::ALL.iter() { for far in [2., 3.5, 5.] {
        let mut w = lab(&[item, Item::Gloom]);
        let seen = w.knows(item);
        toss(&mut w, 1, far);
        assert_eq!((w.player.at(0), w.player.at(1)), (None, Some(Item::Gloom)), "{item:?} is out of the satchel and nothing else moved");
        assert!(w.events.iter().any(|e| e.kind == Ev::Thrown));
        run(&mut w, 4.);
        let all = lies(&w);
        assert!(all.len() == 1 && all[0].n == item as i32 && w.knows(item) == seen && w.lost.is_empty(), "{item:?} lies there and nobody has learnt what it is");
        let off = all[0].x - 3.5 - far;
        println!("{item:?} at {far}: {off:.2} further, {:.2} aside", all[0].y - 7.5);
        if off.abs() > 0.5 || (all[0].y - 7.5).abs() > 0.5 { wide += 1; }
        assert!(off.abs() < 1. && (all[0].y - 7.5).abs() < 0.8, "{item:?} thrown {far} ends {off} from there");
    } }
    assert!(wide < 8, "{wide} of 39 are off the tile they were meant for");
}
#[test]
fn close_by_it_is_laid_down_without_a_sound_of_throwing() {
    for far in [0.4, 0.8, 1.2] {
        let mut w = lab(&[Item::Healing]);
        toss(&mut w, 1, far);
        assert!(w.events.iter().all(|e| e.kind != Ev::Thrown));
        run(&mut w, 2.);
        let x = lies(&w)[0].x - 3.5;
        assert!((x - far.max(0.35)).abs() < 0.25, "looked at {far} and laid at {x}");
    }
}
#[test]
fn it_is_taken_up_again_and_the_floor_keeps_no_list_of_it() {
    let mut w = lab(&[Item::Bomb]);
    let many = w.floor.things.len();
    for _ in 0..5 {
        toss(&mut w, 1, 1.);
        run(&mut w, 1.5);
        assert!(w.player.items.is_empty() && lies(&w).len() == 1);
        w.step(&Input { aim: Some(0.), pitch: eyes(1.), ..Default::default() });
        w.step(&Input { aim: Some(0.), pitch: eyes(1.), use_: true, ..Default::default() });
        assert_eq!((w.player.items.clone(), lies(&w).len()), (vec![Item::Bomb], 0));
        run(&mut w, 0.2);
    }
    assert_eq!(w.floor.things.len(), many + 1);
}
#[test]
fn nothing_is_thrown_through_a_wall_or_out_of_an_empty_place() {
    let mut w = lab(&[Item::Bomb]);
    toss(&mut w, 3, 2.);
    assert_eq!((w.player.items.len(), lies(&w).len()), (1, 0));
    // As near to the wall as one gets, looking up and at the floor beyond it.
    for pitch in [0.6, eyes(1.), eyes(4.)] {
        let mut w = lab(&[Item::Bomb]);
        let a = std::f32::consts::PI;
        for _ in 0..200 { w.step(&Input { aim: Some(a), mx: -1., ..Default::default() }); }
        w.step(&Input { aim: Some(a), pitch, slot: 1, toss: true, ..Default::default() });
        run(&mut w, 4.);
        let t = lies(&w)[0];
        let k = w.floor.idx(t.x, t.y);
        assert!(w.floor.tiles[k].open() && w.floor.flags[k] & SOLID == 0, "at {pitch} it ends at {} {}", t.x, t.y);
    }
}
/// Its colour is drawn anew for every run, and a heavy one would hold a plate on some runs and not on others.
#[test]
fn a_flask_weighs_the_same_in_every_colour() {
    let of = [Figure::Potion0, Figure::Potion1, Figure::Potion2, Figure::Potion3].map(gem_core::shards::whole);
    println!("flasks weigh {of:?}");
    assert!(of.iter().all(|w| (w - of[0]).abs() < of[0] * 0.05), "{of:?}");
}
/// What has been thrown on a trap keeps it from going off under whoever comes after. One light thing does not; several do.
#[test]
fn a_thing_thrown_on_a_plate_holds_it_down() {
    let holds = |items: &[Item], far: f32| {
        let mut w = lab(items);
        w.floor.add_thing(ThingKind::Spikes, AT.0, AT.1, 0);
        stand(&mut w, AT.0 - far, AT.1);
        for k in 0..items.len() { toss(&mut w, k as u8 + 1, far); run(&mut w, 0.7); }
        run(&mut w, 3.);
        let there = lies(&w).iter().filter(|t| t.x.floor() == AT.0.floor() && t.y.floor() == AT.1.floor()).count();
        let heavy = w.weight_lying(AT.0 as i32, AT.1 as i32, 0., true);
        w.lab_guard(AT.0, AT.1, false);
        let (mut jams, mut up) = (0, 0);
        for _ in 0..120 {
            for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = AT; }
            w.events.clear();
            run(&mut w, 1. / 60.);
            jams += w.events.iter().filter(|e| e.kind == Ev::TrapJams).count();
            up += w.events.iter().filter(|e| e.kind == Ev::SpikesUp).count();
        }
        println!("{items:?}: {there} on the plate, {heavy} grains of stone, jams {jams}, up {up}");
        (there, jams == 1 && up == 0)
    };
    assert!(holds(&[Item::Bomb], 3.).1, "thrown from three tiles off");
    assert!(holds(&[Item::Bomb], 1.).1, "a bomb is an iron ball and weighs what somebody does who treads on it");
    for one in [Item::Mapping, Item::Rattle, Item::Healing] { assert!(!holds(&[one], 1.).1, "{one:?} is too light"); }
    assert!(holds(&[Item::Rattle; 3], 1.).1, "and three of them are not");
}
#[test]
fn what_lies_loose_weighs_and_what_is_in_the_air_does_not() {
    let mut w = lab(&[Item::Bomb]);
    let on = |w: &World| (0..20).map(|x| w.weight_on(x, 7)).sum::<f32>();
    let was = on(&w);
    toss(&mut w, 1, 4.);
    run(&mut w, 0.1);
    assert_eq!(on(&w), was);
    let mut most: f32 = 0.;
    for _ in 0..300 { run(&mut w, 1. / 60.); most = most.max(on(&w) - was); }
    let now = on(&w) - was;
    println!("a bomb weighs {now}");
    assert!(now > 0. && (most - now).abs() < 1., "never twice at once: {most}");
}
