//! The lab's workbench: everything it does is done by the rules, can be undone, and never reaches a run.

use gem_core::bench::{Bench, Page};
use gem_core::map::{MobKind, ThingKind};
use gem_core::past::Past;
use gem_core::scene::Place;
use gem_core::stress::Load;
use gem_core::tries::{Aim, Harm, MOBS, Put, THINGS, listed};
use gem_core::tuning::EYE_H;
use gem_core::*;
use gem_matter::trial::{self, Number};
use gem_matter::{Can, Stuff, V, Zone};

/// The same lines of a world every time the same has happened to it.
fn print(w: &World) -> u64 {
    let mut h = 0u64;
    let mut mix = |v: u32| h = (h.rotate_left(5) ^ v as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    for v in [w.player.x, w.player.y, w.time, w.player.ether] { mix(v.to_bits()); }
    for g in &w.grains { for v in [g.x, g.y, g.h, g.heat, g.worth] { mix(v.to_bits()); } }
    for m in &w.mobs { mix(m.x.to_bits()); mix(m.y.to_bits()); mix(m.hp as u32); mix(m.body.left); mix(m.body.hot); for s in &m.body.skin { mix(s.heat as u32 | (s.stuff as u32) << 8 | (s.held as u32) << 16); } }
    for c in &w.pools.cells { mix(c.at); mix(c.deep.to_bits()); mix(c.warm.to_bits()); }
    for f in &w.fires { mix(f.heat.to_bits()); }
    h
}
/// Looking from where the player stands at a point.
fn aim(w: &World, x: f32, y: f32, h: f32) -> Aim {
    let eye = V(w.player.x, w.player.y, EYE_H);
    Aim { eye, dir: (V(x, y, h) - eye).norm(), spot: (x, y), room: Some((x, y)) }
}
/// Looking at the one that is there, about so high up: a skeleton is mostly gaps, so the eyes go on until they meet it.
fn onto(w: &World, h: f32) -> Aim {
    let m = &w.mobs[0];
    (0..200).map(|k| { let (a, r) = (k as f32 * 2.4, 0.02 * (k as f32).sqrt()); aim(w, m.x + a.cos() * r, m.y, h + a.sin() * r) }).find(|a| w.look(a.eye, a.dir, 12.).is_some_and(|l| matches!(l.what, inspect::What::Mob(_)))).expect("somebody to be seen")
}
/// A guard that has got up, with you before it, and much life in it. They lie in a heap until they are woken.
fn guard(clad: bool, rows: Option<trial::Rows>) -> World {
    let mut w = bare();
    w.lab_rows(rows);
    let at = aim(&w, 9.5, 5., 0.);
    w.lab_do(|w| w.lab_put(Put::Mob(MobKind::Bonehand, clad), true, &at)).unwrap();
    run(&mut w, 90);
    let (x, y) = { let m = &mut w.mobs[0]; (m.hp, m.max_hp) = (90, 90); (m.x, m.y) };
    stand(&mut w, x, y + 1.5);
    w
}
/// The lab with nobody in it.
fn bare() -> World { let mut w = World::lab(5); w.mobs.clear(); w.watch(None); w }
fn stand(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
fn run(w: &mut World, n: usize) { for _ in 0..n { w.player.lives = 9; w.step(&Input::default()); w.audit().unwrap(); } }
fn said(w: &World, what: &str) -> bool { w.why().unwrap().lines.iter().any(|l| l.says.contains(what)) }

#[test]
fn a_crouched_knife_can_open_against_a_guard_that_is_already_standing() {
    use gem_core::wield::Hand;
    use std::f32::consts::PI;
    for (low, rear, hand, sneak) in [(true, true, Hand::Right, true), (true, true, Hand::Left, true), (true, false, Hand::Right, false), (false, true, Hand::Right, false)] {
        let mut w = bare();
        w.phase = Phase::Play;
        stand(&mut w, 11.4, 6.);
        w.player.lamp_up = false;
        w.player.safe_until = 100.;
        let target = w.lab_guard(9.5, 6., false);
        let other = w.lab_guard(5.5, 5., false);
        w.pair = Some([target, other]);
        w.mobs[0].face = if rear { PI } else { 0. };
        w.mobs[0].set(Mode::Idle);
        w.player.weapons.push(Weapon::Knife);
        let equip = w.equip_in(hand, Weapon::Knife);
        assert!(equip.is_empty(), "{equip}");
        let input = Input { aim: Some(PI), pitch: -0.15, ..Default::default() };
        w.step(&Input { low, ..input });
        for _ in 0..28 { w.step(&input); }
        assert_eq!(w.player.motion.low, low);
        for _ in 0..90 {
            if w.player.x <= 10.49 { break; }
            w.step(&Input { mx: -0.55, ..input });
        }
        assert!(w.player.x <= 10.49, "did not draw near: x={}", w.player.x);
        assert_eq!(w.mobs[0].mode == Mode::Idle, sneak, "crouched={low}, behind={rear}, x={}, target={:?}", w.player.x, w.mobs[0].mode);
        let hp = w.mobs[0].hp;
        w.events.clear();
        w.step(&Input { attack: hand == Hand::Right, offhand: hand == Hand::Left, ..input });
        let mut heard = false;
        for _ in 0..45 {
            w.step(&input);
            heard |= w.notice == "Sneak strike.";
        }
        assert!(w.events.iter().any(|e| e.kind == Ev::Swing && e.n == Weapon::Knife as u8 as f32), "{hand:?} hand never struck");
        assert_eq!(heard, sneak, "crouched={low}, behind={rear}, hand={hand:?}, x={}, target={:?}", w.player.x, w.mobs[0].mode);
        if sneak { assert!(w.mobs[0].hp < hp, "the opening hit did no harm"); }
        w.audit().unwrap();
    }
}

#[test]
fn every_stuff_goes_on_the_floor_into_the_air_and_onto_a_body() {
    for s in Stuff::ALL {
        let mut w = bare();
        let at = aim(&w, 9.5, 7., 0.);
        w.lab_do(|w| w.lab_paint(Some(s), 0.5, false, &at)).unwrap();
        let there = |w: &World| w.pools.on(9, 7, |o| o == s) + w.pools.on(9, 6, |o| o == s) + w.growth.on(9, 7, |o| o == s) + w.growth.on(9, 6, |o| o == s) > 0. || w.grains.iter().any(|g| g.stuff == s) || s == Stuff::Ember && !w.fires.is_empty() || smoke::only_air(s) && smoke::kind_of(s).is_some_and(|k| w.smoke.of_kind(k, w.floor.idx(9.5, 7.)) > 0.);
        assert!(there(&w), "{s:?} on the floor");
        run(&mut w, 30);
        w.lab_do(|w| w.lab_paint(None, 1.5, false, &at)).unwrap();
        assert!(!there(&w), "{s:?} rubbed out");
        w.audit().unwrap();

        let mut w = bare();
        w.lab_do(|w| w.lab_paint(Some(s), 0.25, true, &aim(w, 9.5, 5., 1.))).unwrap();
        assert!(!w.grains.is_empty() && w.grains.iter().all(|g| g.stuff == s && g.h > 0.4), "{s:?} in the air");
        run(&mut w, 90);

        let mut w = guard(true, None);
        // Rubbing next to nothing out gives it a body of its own, to compare with.
        w.lab_do(|w| w.lab_paint(None, 0.01, false, &onto(w, 1.))).unwrap();
        let was = { let b = &w.mobs[0].body; (b.left, b.hot, b.warm) };
        w.lab_do(|w| w.lab_paint(Some(s), 0.25, false, &onto(w, 1.))).unwrap();
        let b = &w.mobs[0].body;
        assert!(b.skin.iter().any(|k| k.held && k.stuff == s) || (b.left, b.hot, b.warm) != was, "{s:?} on a body");
        w.audit().unwrap();
        run(&mut w, 60);
    }
}
#[test]
fn paint_does_what_the_bank_says_it_does() {
    // Bile eats the plates it is put on, water makes hot ones brittle, and the log says by which row.
    let mut w = guard(true, None);
    let at = onto(&w, 1.);
    w.lab_do(|w| w.lab_paint(Some(Stuff::Bile), 0.25, false, &at)).unwrap();
    assert!(w.mobs[0].armour() < 1.);
    assert!(said(&w, "Bile eats iron."), "{:?}", w.why().unwrap().lines);
    let at = onto(&w, 0.7);
    w.lab_do(|w| w.lab_harm(Harm::Heat, 12, 0., None, &at)).unwrap();
    assert!(w.mobs[0].body.skin.iter().any(|s| s.heat > 100));
    w.lab_do(|w| w.lab_paint(Some(Stuff::Water), 0.25, false, &at)).unwrap();
    assert!(w.mobs[0].body.skin.iter().any(|s| s.held && s.frail > 0) && said(&w, "goes cold and brittle in water."));
    w.audit().unwrap();
}

#[test]
fn a_support_rubbed_out_lets_go_of_what_hung_on_it() {
    let mut w = guard(false, None);
    w.mobs[0].strip(&[]);
    // All of its trunk but the heart: whatever only hung by that comes down.
    let (n, loose) = (w.mobs[0].body.left, w.grains.len());
    let at = onto(&w, 0.8);
    w.lab_do(|w| w.lab_paint(None, 0.5, false, &at)).unwrap();
    assert!(w.grains.len() > loose && said(&w, "came loose"), "{:?}", w.why().unwrap().lines);
    assert!(w.mobs.is_empty() || w.mobs[0].body.left < n);
    run(&mut w, 60);
    // A pillar with nothing under it brings the roof down.
    let mut w = bare();
    w.lab_put(Put::Thing(ThingKind::Pillar, 0), false, &aim(&w, 9.5, 6.5, 0.)).unwrap();
    for h in [0.4, 0.8, 1.2, 1.6] { let _ = w.lab_do(|w| w.lab_paint(None, 1., false, &aim(w, 9.5, 6.5, h))); }
    assert!(said(&w, "a pillar gives"));
    run(&mut w, 200);
    // And that still stands there among all the stones that came with it.
    assert!(said(&w, "a pillar gives") && said(&w, "the roof came down"), "{:?}", w.why().unwrap().lines);
}

#[test]
fn everything_can_be_set_down_and_lived_with() {
    for (i, k) in MOBS.iter().enumerate() { assert_eq!(listed(*k), i); }
    let all = MOBS.iter().flat_map(|k| [Put::Mob(*k, false), Put::Mob(*k, true)]).filter(|p| !matches!(p, Put::Mob(k, true) if *k != MobKind::Bonehand)).chain(THINGS.iter().map(|t| Put::Thing(t.0, t.1))).chain([Put::Thing(ThingKind::Pillar, 0), Put::Weak]);
    for p in all {
        let mut w = bare();
        let (things, at) = (w.floor.things.len(), aim(&w, 9.5, 4.5, 0.5));
        w.lab_do(|w| w.lab_put(p, true, &at)).unwrap_or_else(|e| panic!("{}: {e}", p.name()));
        assert!(w.mobs.len() == 1 || w.floor.things.len() > things || w.building.weak.len() == 1, "{}", p.name());
        run(&mut w, 240);
        if p == Put::Weak {
            // It is a wall until it is hit hard enough, and then it is not.
            assert!(!w.floor.tile(9.5, 4.5).open());
            let at = aim(&w, 9.5, 5.1, 1.2);
            for _ in 0..40 { if w.building.weak.is_empty() { break; } w.lab_do(|w| w.lab_harm(Harm::Pierce, 6, 0., None, &at)).unwrap(); }
            assert!(w.floor.tile(9.5, 4.5).open() && said(&w, "cracked wall"));
            run(&mut w, 30);
        }
    }
    // Two do not stand in one place.
    let mut w = bare();
    let at = aim(&w, 9.5, 4.5, 0.5);
    w.lab_put(Put::Thing(ThingKind::Crate, 0), false, &at).unwrap();
    assert!(w.lab_put(Put::Thing(ThingKind::Crate, 0), false, &at).is_err() && w.lab_put(Put::Weak, false, &at).is_err());
    w.lab_away(&aim(&w, 9.5, 4.5, 0.4)).unwrap();
    w.lab_put(Put::Thing(ThingKind::Crate, 0), false, &at).unwrap();
}

#[test]
fn a_blow_lands_on_the_part_it_is_aimed_at() {
    for z in [Zone::Head, Zone::LegL, Zone::LegR, Zone::ArmL] {
        let mut w = guard(false, None);
        let at = onto(&w, 0.9);
        for _ in 0..12 { let _ = w.lab_do(|w| w.lab_harm(Harm::Pierce, 9, 0., Some(z), &at)); }
        let b = &w.mobs[0].body;
        assert!(b.share(z) < 0.6, "{z:?} {}", b.share(z));
        let whole = |o: Zone| b.share(o) > b.share(z);
        assert!(whole(Zone::Heart) && whole(Zone::Torso), "{z:?}");
        w.audit().unwrap();
    }
    // What a body can no longer do is in the log, and why.
    let mut w = guard(false, None);
    let at = onto(&w, 0.9);
    for _ in 0..30 { if w.mobs[0].can(Can::Walk) > 0.9 { let _ = w.lab_do(|w| w.lab_harm(Harm::Pierce, 9, 0., Some(Zone::LegL), &at)); } }
    assert!(said(&w, "left leg") && said(&w, "limps"), "{:?}", w.why().unwrap().lines);
    // Iron stops more of the same cut than bone does.
    let lost = |clad| { let mut w = guard(clad, None); let at = onto(&w, 0.9); w.lab_do(|w| w.lab_harm(Harm::Cut, 20, 0., Some(Zone::Head), &at)).unwrap(); (w.mobs[0].body.skin.iter().filter(|s| !s.held).count() as f32 / w.mobs[0].body.skin.len() as f32, said(&w, "armour took")) };
    let (bare_lost, clad_lost) = (lost(false), lost(true));
    assert!(bare_lost.0 > clad_lost.0 && clad_lost.1 && !bare_lost.1, "{bare_lost:?} {clad_lost:?}");
    // A kick takes life and no grains.
    let mut w = guard(false, None);
    let at = onto(&w, 0.9);
    w.lab_do(|w| w.lab_harm(Harm::Blunt, 5, 0., None, &at)).unwrap();
    assert!(w.mobs[0].hp == 85 && w.mobs[0].whole());
    // Cold freezes what lies there, and a charge runs through it once it is water.
    let mut w = bare();
    let at = aim(&w, 9.5, 7., 0.);
    assert!(w.lab_do(|w| w.lab_harm(Harm::Charge, 1, 0., None, &at)).is_err());
    w.lab_paint(Some(Stuff::Water), 0.5, false, &at).unwrap();
    w.lab_do(|w| w.lab_harm(Harm::Charge, 1, 0., None, &at)).unwrap();
    assert!(said(&w, "a charge ran through"));
    for _ in 0..4 { w.lab_do(|w| w.lab_harm(Harm::Cold, 12, 0., None, &at)).unwrap(); }
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Ice));
}

/// A lab in the middle of everything.
fn busy() -> World {
    let mut w = World::lab(5);
    w.watch(Some(|| 0.));
    stand(&mut w, 9.5, 6.5);
    w.lab_do(|w| { w.lab_load(Load::Guards); w.lab_paint(Some(Stuff::Oil), 1., false, &aim(w, 7.5, 7.5, 0.)).unwrap(); w.lab_light(7.5, 7.5); w.lab_paint(Some(Stuff::Fungus), 1., false, &aim(w, 13.5, 5.5, 0.)).unwrap(); });
    w
}
fn play(w: &mut World, from: usize, n: usize) -> Vec<u64> { (from..from + n).map(|k| { w.player.lives = 9; w.step(&Input { aim: Some(k as f32 * 0.05), attack: k % 25 == 0, ..Default::default() }); print(w) }).collect() }

#[test]
fn what_is_gone_back_to_goes_on_as_it_did() {
    let (mut w, mut past) = (busy(), Past::default());
    let mut all = vec![];
    for k in 0..200 { past.keep(&w); all.extend(play(&mut w, k, 1)); }
    let (pools, building) = (w.pools.rev, w.building.rev);
    assert!(past.back(&mut w));
    let at = (w.time * 60.).round() as usize;
    assert!((100..=155).contains(&at), "{at}");
    assert_eq!(print(&w), all[at - 1]);
    assert_eq!(play(&mut w, at, 200 - at), all[at..], "the same again");
    assert!(w.pools.rev > pools && w.building.rev > building, "or whoever draws them would not look");
    assert!(past.back(&mut w) && past.back(&mut w));
    assert!(w.grains.capacity() >= tuning::ether::GRAINS_MAX);
    w.audit().unwrap();
}

/// What the lab does beside a run, on the same thread, the run does not feel; nor does it matter to a world whether it is watched.
#[test]
fn nothing_of_it_reaches_a_run() {
    let game = |lab: bool| {
        let mut w = World::new(7, Delver::ALL[0]);
        let mut b = bot::Bot::new(true);
        let mut l = busy();
        l.lab_rows(trial::with(trial::with(None, Stuff::Iron, Number::Edge, 20.), Stuff::Oil, Number::Stands, 0.1));
        let mut past = Past::default();
        (0..3000).map(|k| { if lab && k % 3 == 0 { past.keep(&l); play(&mut l, k, 1); } let i = b.play(&w); w.step(&i); print(&w) }).fold(0u64, |a, h| a.rotate_left(7) ^ h)
    };
    assert_eq!(game(true), game(false));
    let (mut a, mut b) = (busy(), busy());
    b.watch(Some(|| 1.));
    a.watch(None);
    assert_eq!(play(&mut a, 0, 300), play(&mut b, 0, 300));
    let w = World::new(7, Delver::ALL[0]);
    assert!(w.why().is_none() && w.trial().is_none());
}

#[test]
fn a_changed_row_changes_what_happens_there() {
    // How much of a cut the plates stop, by what their iron costs an edge.
    let left = |edge: f32| {
        let mut w = guard(true, trial::with(None, Stuff::Iron, Number::Edge, edge));
        w.lab_do(|w| w.lab_harm(Harm::Cut, 20, 0., None, &onto(w, 1.))).unwrap();
        w.mobs[0].body.left
    };
    assert!(left(20.) > left(4.) && left(4.) > left(1.));
    // Shallower than it lies: the rest is gone, and the books are right.
    let mut w = bare();
    w.lab_paint(Some(Stuff::Oil), 1., false, &aim(&w, 9.5, 7., 0.)).unwrap();
    w.lab_rows(trial::with(None, Stuff::Oil, Number::Stands, 0.1));
    { let _r = trial::read(w.trial()); w.audit().unwrap(); }
    for _ in 0..60 { w.step(&Input::default()); }
    let _r = trial::read(w.trial());
    w.audit().unwrap();
}

#[test]
fn a_set_up_comes_back_out_of_its_line() {
    let mut w = busy();
    w.lab_rows(trial::with(None, Stuff::Iron, Number::Edge, 6.5));
    w.lab_do(|w| { let at = aim(w, 5.5, 5.5, 0.); w.lab_put(Put::Weak, false, &at).unwrap(); w.lab_put(Put::Thing(ThingKind::Cask, 0), false, &aim(w, 13.5, 8.5, 0.)).unwrap(); });
    play(&mut w, 0, 100);
    let t = w.lab_text(5, Place::Own);
    let (mut v, seed, at) = World::lab_read(&t).expect("it can be read");
    assert_eq!((seed, at), (5, Place::Own));
    { let _r = trial::read(v.trial()); v.audit().unwrap(); }
    let living = |w: &World| w.mobs.iter().filter(|m| m.mode != Mode::Dead).map(|m| (m.kind, m.hp, m.clad, if m.body.skin.is_empty() { 0 } else { m.body.left })).collect::<Vec<_>>();
    assert_eq!(living(&w), living(&v));
    assert!(!w.growth.cells.is_empty() && w.growth.cells.len() == v.growth.cells.len());
    assert_eq!((w.pools.cells.len(), w.fires.len(), w.building.weak.len(), w.floor.things.len()), (v.pools.cells.len(), v.fires.len(), v.building.weak.len(), v.floor.things.len()));
    assert_eq!(t, v.lab_text(5, Place::Own), "and is the same line again");
    play(&mut v, 0, 100);
    for bad in ["", "lab1", "gem1 seed=4", "lab1 at=own seed=5", "lab1 at=assay seed=5 you=900,900,0", "lab1 at=assay seed=5 mob=Rat,1", "lab1 at=assay seed=5 pool=4294967295,9,water,1,1", "lab1 at=assay seed=5 gone=99999", "lab1 at=assay seed=5 prop=0,1,0,0,9999999+1:-"] { assert!(World::lab_read(bad).is_none(), "{bad}"); }
}

#[test]
fn every_kind_of_room_can_be_the_lab() {
    for at in Place::ALL {
        assert_eq!(Place::named(&at.name()), Some(at));
        let mut w = World::lab_at(5, at);
        let (x, y) = (w.player.x, w.player.y);
        assert!(w.player.face.is_finite(), "{at:?}: looks nowhere");
        let r = w.floor.room_of(x, y);
        assert!(w.floor.tile(x, y).open() && w.floor.flags[w.floor.idx(x, y)] & map::SOLID == 0, "{at:?}");
        if let Place::Kind(k) = at { assert_eq!(w.floor.rooms[r as usize].kind, k); }
        run(&mut w, 120);
        let line = w.lab_text(5, at);
        assert!(World::lab_read(&line).is_some(), "{at:?}: {line}");
    }
}

/// The mind page says what the rules know: who is blind and who is not, and that what lost its arms strikes with what is left.
#[test]
fn the_mind_page_answers_for_the_rules() {
    let mut w = bare();
    w.lab_guard(9.5, 7.5, false);
    let mut b = Bench::on(Page::Mind);
    let said = |b: &Bench, w: &World, t: &str| b.sheet(w).text.iter().any(|l| l == t);
    assert!(said(&b, &w, "would blow"), "{:?}", b.sheet(&w).text);
    assert!(b.set(&mut w, Page::Mind, "show", "what it senses") && said(&b, &w, "blind: no") && said(&b, &w, "could see you: yes"));
    w.mobs[0].strip(&[Zone::Head, Zone::Held]);
    assert!(said(&b, &w, "blind: yes"));
    assert!(b.set(&mut w, Page::Mind, "show", "its body") && said(&b, &w, "see 0%, walk 100%"), "{:?}", b.sheet(&w).text);
    assert!(b.set(&mut w, Page::Mind, "show", "what it is about") && said(&b, &w, "would rake"), "{:?}", b.sheet(&w).text);
}

/// Whatever is in the lists can be turned to and done without a hitch.
#[test]
fn every_page_can_be_turned_and_done() {
    let mut w = bare();
    let mut b = Bench::on(Page::Paint);
    for to in ["2 tile", "0.06 tile", "0.25 tile"] { assert!(b.set(&mut w, Page::Paint, "brush", to), "{to}"); }
    assert!(!b.set(&mut w, Page::Paint, "brush", "9 tile") && !b.set(&mut w, Page::Paint, "colour", "red"));
    for page in Page::ALL {
        let mut b = Bench::on(page);
        for row in 0..b.sheet(&w).rows.len() {
            for k in 0..60 {
                b.turn(&mut w, 1);
                let s = b.sheet(&w);
                assert!(s.at == row && s.rows.iter().all(|r| !r.1.is_empty()));
                if k % 7 == 0 { let at = aim(&w, 9.5 + (k % 3) as f32, 5.5, 0.3); b.act(&mut w, &at); if k % 21 == 0 { for _ in 0..3 { w.player.lives = 9; w.step(&Input::default()); } } let _r = trial::read(w.trial()); w.audit().unwrap(); }
            }
            b.next_row(&w);
        }
    }
}

/// The page of tools, with one of them in hand.
fn tools(w: &mut World, tool: &str, size: &str) -> Bench {
    let mut b = Bench::on(Page::Might);
    assert!(b.set(w, Page::Might, "tool", tool), "{tool}");
    if !size.is_empty() { assert!(b.set(w, Page::Might, "size", size), "{size}"); }
    b
}

/// The same blast as a bomb's, only wider, and a bomb is what it always was.
#[test]
fn a_big_bomb_reaches_who_a_bomb_does_not() {
    let hit = |size: &str| {
        let mut w = guard(false, None);
        let (x, y) = (w.mobs[0].x, w.mobs[0].y);
        let far = if x > 9. { x - 5. } else { x + 5. };
        let at = aim(&w, far, y, 0.);
        w.lab_unharmed(true);
        if size.is_empty() { w.lab_do(|w| w.lab_bomb(far, y)); } else { tools(&mut w, "big bomb", size).act(&mut w, &at); }
        let mut wide = 0.;
        for _ in 0..60 {
            w.step(&Input::default());
            w.audit().unwrap();
            for e in &w.events { if e.kind == Ev::Boom { wide = e.n; } }
            w.events.clear();
        }
        (wide, w.mobs[0].hp)
    };
    assert_eq!(hit(""), (gem_core::tuning::BOMB_RADIUS, 90));
    let (wide, left) = hit("8 tiles");
    assert!(wide == 8. && left < 90, "{wide} {left}");
}

/// The widest there is, on real floors, and it may take a moment, but not a long one.
#[test]
fn the_biggest_bomb_leaves_a_floor_that_holds_together() {
    for seed in [3, 7, 11] {
        let mut w = World::new(seed, Delver::ALL[0]);
        w.lab_unharmed(true);
        let at = aim(&w, w.player.x, w.player.y, 0.);
        let mut b = tools(&mut w, "big bomb", "18 tiles");
        let mut longest = 0f64;
        for _ in 0..3 {
            b.act(&mut w, &at);
            for _ in 0..60 { let t = std::time::Instant::now(); w.step(&Input::default()); longest = longest.max(t.elapsed().as_secs_f64()); w.audit().unwrap(); gem_core::play::check::room(&w).unwrap_or_else(|e| panic!("{seed}: {e}")); }
        }
        println!("{seed}: {:.1} ms at most", longest * 1e3);
        assert!(longest < 2., "{seed}: {longest} s");
    }
}

/// In the walls of a run, whatever is in them, from room to room. What is laid to stay does, as the edge of the lab is.
#[test]
fn a_dig_goes_through_walls() {
    let open = |w: &World| w.floor.tiles.iter().filter(|t| t.open()).count();
    let mut w = bare();
    let (at, was) = (aim(&w, w.player.x, 0.5, 1.), open(&w));
    tools(&mut w, "dig", "5 across").act(&mut w, &at);
    assert_eq!(open(&w), was);
    for (size, most) in [("1 across", 1), ("3 across", 9), ("5 across", 25)] {
        for seed in [3, 7, 11] {
            let mut w = World::new(seed, Delver::ALL[0]);
            let mut b = tools(&mut w, "dig", size);
            let mut dug = 0;
            for k in 0..32 {
                let a = k as f32 * 0.7;
                let at = aim(&w, w.player.x + a.cos() * 3., w.player.y + a.sin() * 3., 1.);
                let was = open(&w);
                b.act(&mut w, &at);
                let went = open(&w) - was;
                assert!(went <= most, "{size} {seed}: {went}");
                dug += (went > 0) as i32;
                run(&mut w, 1);
            }
            assert!(dug > 2, "{size} {seed}: {dug}");
        }
    }
}

/// The line opens what was dug before it looks where the player stands, and it only ever tells of the one floor.
#[test]
fn a_set_up_is_kept_from_inside_a_dug_way_and_not_from_another_floor() {
    // The edge of the lab's own room is laid to stay, and other rooms have walls between them.
    let (mut w, place, x, y) = Place::ALL.into_iter().find_map(|place| {
        let w = World::lab_at(5, place);
        (0..w.floor.tiles.len()).filter(|&i| !w.floor.tiles[i].open()).find_map(|i| {
            let (x, y) = ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5);
            [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().find_map(|d| {
                let from = (x + d.0 * 1.5, y + d.1 * 1.5);
                if from.0 < 1. || from.1 < 1. || !w.floor.tile(from.0, from.1).open() || !w.floor.tile(x + d.0, y + d.1).open() { return None; }
                let mut v = w.clone();
                stand(&mut v, from.0, from.1);
                let at = aim(&v, x, y, EYE_H);
                v.lab_do(|v| v.lab_dig(1, &at)).ok()?;
                v.floor.tile(x, y).open().then_some((v, place, x, y))
            })
        })
    }).expect("a wall of some room that can be dug");
    assert!(w.lab_stands(5, place), "a dug wall makes it no other floor");
    stand(&mut w, x, y);
    let (back, ..) = World::lab_read(&w.lab_text(5, place)).expect("the line of whoever stands in the dug way");
    assert!(back.floor.tile(x, y).open() && (back.player.x, back.player.y) == (x, y));
    w.lab_do(World::lab_down).unwrap();
    run(&mut w, 240);
    assert!(!w.lab_stands(5, place), "one floor down is another floor");
}

/// Where floors break a pit is a way down, and whoever stands in it takes it.
#[test]
fn a_dig_goes_through_the_floor() {
    let mut w = World::lab_breaks(0);
    let depth = w.depth;
    w.lab_unharmed(true);
    let mut b = tools(&mut w, "dig", "2 across");
    for _ in 0..40 {
        let at = aim(&w, w.player.x + 0.02, w.player.y, 0.);
        b.act(&mut w, &at);
        for _ in 0..20 { w.step(&Input::default()); w.audit().unwrap(); }
        if w.depth > depth { break; }
    }
    assert!(w.depth > depth);
}

/// Neither a blast, nor a blow, nor another floor.
#[test]
fn nothing_harms_whoever_has_god_mode() {
    let hurt = |on: bool| {
        let mut w = World::new(7, Delver::ALL[0]);
        w.lab_unharmed(on);
        let blast = |w: &mut World| {
            // Whoever has just come is let be for a while.
            while w.time < w.player.safe_until { w.step(&Input::default()); }
            let (x, y, lives) = (w.player.x, w.player.y, w.player.lives);
            w.lab_bomb(x + 0.5, y);
            for _ in 0..90 { w.step(&Input::default()); w.audit().unwrap(); }
            w.player.lives < lives
        };
        let first = blast(&mut w);
        w.lab_down().unwrap();
        (first, blast(&mut w), w.depth)
    };
    assert_eq!(hurt(true), (false, false, 2));
    assert_eq!(hurt(false), (true, true, 2));
}

/// The errands: one more floor, all of its map, nobody on it, and as much as one can hold.
#[test]
fn the_errands_do_what_they_say() {
    let mut w = World::new(7, Delver::ALL[0]);
    let at = aim(&w, w.player.x + 1., w.player.y, 0.);
    tools(&mut w, "floor down", "").act(&mut w, &at);
    assert_eq!(w.depth, 2);
    tools(&mut w, "show map", "").act(&mut w, &at);
    assert!(w.mapped);
    w.player.lives = 1;
    tools(&mut w, "fill up", "").act(&mut w, &at);
    assert_eq!(w.player.lives, w.player.max_lives);
    tools(&mut w, "clear floor", "").act(&mut w, &at);
    assert!(w.mobs.iter().all(|m| m.kind == MobKind::Warden || !m.fightable()));
    let (x, y) = (w.player.x + 0.5, w.player.y);
    let there = aim(&w, x, y, 0.);
    tools(&mut w, "go there", "").act(&mut w, &there);
    assert!((w.player.x - x).abs() < 0.01);
    for _ in 0..60 { w.step(&Input::default()); w.audit().unwrap(); }
}

/// `cargo test -p gem_core --release --test lab -- --ignored --nocapture`: what a copy costs.
#[test]
#[ignore]
fn what_a_copy_costs() {
    for (name, l) in [("the lab", None), ("guards", Some(Load::Guards)), ("all of it", Some(Load::All))] {
        let mut w = World::lab(5);
        if let Some(l) = l { w.lab_load(l); }
        for _ in 0..60 { w.player.lives = 9; w.step(&Input::default()); }
        let mut best = f64::MAX;
        for _ in 0..200 { let t = std::time::Instant::now(); let c = w.clone(); best = best.min(t.elapsed().as_secs_f64() * 1e3); std::hint::black_box(&c); }
        println!("{name}: {best:.3} ms, {} grains", w.grains.len());
    }
    // And of a run, which is copied as often once the tools are in it.
    for (name, mut w) in [("a floor", World::new(7, Delver::ALL[0])), ("the yard", World::above(7, Delver::ALL[0]))] {
        for _ in 0..60 { w.step(&Input::default()); }
        let mut best = f64::MAX;
        for _ in 0..50 { let t = std::time::Instant::now(); let c = w.clone(); best = best.min(t.elapsed().as_secs_f64() * 1e3); std::hint::black_box(&c); }
        println!("{name}: {best:.3} ms");
    }
}

#[test]
fn a_living_body_needs_its_head_and_torso_to_go_on() {
    for (kind, zone, down) in [
        (MobKind::Smith, Zone::Head, true), (MobKind::Smith, Zone::Torso, false),
        (MobKind::Outfitter, Zone::Torso, true), (MobKind::Cutpurse, Zone::Head, false),
    ] {
        let mut w = bare();
        w.lab_beast(kind, 9.5, 5.);
        let m = &mut w.mobs[0];
        m.gone = false;
        m.set(if down { Mode::Down } else { Mode::Rise });
        m.strip(&[zone]);
        assert!(m.hp > 0 && m.body.share(Zone::Heart) == 1.);
        w.step(&Input::default());
        assert_eq!((w.mobs[0].mode, w.mobs[0].hp), (Mode::Dead, 0), "{kind:?} without its {zone:?}");
    }
}

#[test]
fn a_living_body_limps_on_one_leg_and_stays_down_without_both() {
    let mut w = bare();
    w.lab_beast(MobKind::Cutpurse, 9.5, 5.);
    let m = &mut w.mobs[0];
    m.gone = false;
    m.set(Mode::Seek);
    m.strip(&[Zone::LegL]);
    assert_eq!(m.can(Can::Walk), 0.5);
    assert!(m.legs() < 1.);
    w.step(&Input::default());
    assert!(!matches!(w.mobs[0].mode, Mode::Dead | Mode::Down));
    w.mobs[0].strip(&[Zone::LegR]);
    w.mobs[0].set(Mode::Carry);
    w.mobs[0].flag = true;
    let gems = w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem).count();
    w.step(&Input::default());
    let m = &w.mobs[0];
    assert_eq!(m.mode, Mode::Down);
    assert!(m.hp > 0 && !m.flag);
    assert_eq!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem).count(), gems + 1);
    let at = (m.x, m.y);
    for k in 0..120 {
        w.step(&Input::default());
        let m = &w.mobs[0];
        assert_eq!((m.mode, (m.x, m.y)), (Mode::Down, at), "step {k}, life {}, wounds {}, drops {}, events {:?}", m.hp, m.body.leak, m.body.spent, w.events);
    }
}

#[test]
fn a_knockdown_leaves_one_alive_but_bleeding_can_end_it() {
    let mut w = bare();
    w.lab_beast(MobKind::Smith, 9.5, 5.);
    stand(&mut w, 9.5, 6.5);
    w.mobs[0].hp = 1;
    let at = onto(&w, 0.95);
    w.lab_do(|w| w.lab_harm(Harm::Blunt, 2, 0., None, &at)).unwrap();
    assert_eq!((w.mobs[0].mode, w.mobs[0].hp), (Mode::Down, 1));
    assert!(w.mobs[0].whole());
    w.mobs[0].strip(&[Zone::ArmL]);
    w.mobs[0].body.leak = 12.;
    w.mobs[0].body.spent = tuning::able::LIVING_BLOOD - 1.;
    for _ in 0..16 {
        w.step(&Input::default());
        if w.mobs[0].mode == Mode::Dead { break; }
    }
    assert!(w.mobs[0].body.spent >= tuning::able::LIVING_BLOOD);
    assert_eq!((w.mobs[0].mode, w.mobs[0].hp), (Mode::Dead, 0));
}
