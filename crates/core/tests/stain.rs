//! What stays on a body after it was done, and that nothing is kept where nothing was.

use gem_core::map::MobKind;
use gem_core::*;
use gem_core::powers::Power;
use gem_core::scene::Place;
use gem_matter::Stuff;
use gem_matter::looks::Stain;

fn room() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn pin(w: &mut World, s: f32) {
    let at: Vec<_> = w.mobs.iter().map(|m| (m.id, m.x, m.y)).collect();
    for _ in 0..(s * 60.) as u32 {
        for m in &mut w.mobs { if m.mode != Mode::Dead { m.set(Mode::Stagger); m.timer = 9.; if let Some(p) = at.iter().find(|p| p.0 == m.id) { (m.x, m.y) = (p.1, p.2); } } }
        w.player.lives = 9;
        w.step(&Input { aim: Some(w.player.face), ..Default::default() });
        w.audit().unwrap();
    }
}
/// How many of the grains it holds are like that.
fn count(w: &World, is: impl Fn(Stuff, Stain) -> bool) -> usize { let b = &w.mobs[0].body; (0..b.skin.len()).filter(|i| b.skin[*i].held && is(b.skin[*i].stuff, b.stain(*i))).count() }

#[test]
fn nothing_is_kept_for_what_nothing_was_done_to() {
    let mut w = room();
    w.lab_guard(9.5, 7.5, true);
    pin(&mut w, 3.);
    assert!(w.mobs[0].body.skin.is_empty());
    w.mobs[0].strip(&[gem_matter::Zone::ArmL]);
    pin(&mut w, 3.);
    assert!(!w.mobs[0].body.stained(), "a blow is no stain");
}

#[test]
fn bile_marks_the_iron_it_has_begun_on() {
    let mut w = room();
    w.lab_guard(9.5, 7.5, true);
    w.lab_pour(Stuff::Bile, 9.5, 7.5);
    pin(&mut w, 2.);
    let n = count(&w, |s, k| s == Stuff::Iron && k.eaten > 60);
    assert!(n > 60, "{n}");
    assert_eq!(count(&w, |s, k| s != Stuff::Iron && k.eaten > 0), 0);
}

#[test]
fn iron_that_was_wet_rusts_as_it_dries() {
    let mut w = room();
    w.lab_guard(9.5, 7.5, true);
    w.lab_pour(Stuff::Water, 9.5, 7.5);
    pin(&mut w, 1.);
    assert_eq!(count(&w, |_, k| k.rust > 0), 0, "not while it is wet");
    (w.mobs[0].x, w.mobs[0].y) = (5.5, 5.5);
    pin(&mut w, 6.);
    let some = count(&w, |_, k| k.rust > 0);
    // What drips from one that stands still wets it again now and then.
    pin(&mut w, 40.);
    let deep: Vec<_> = [0, 60, 120, 150].iter().map(|n| count(&w, |_, k| k.rust > *n)).collect();
    assert!(some > 500 && deep[3] == some, "{some}, then {deep:?}, water under it {:?}, wet {}", w.pools.at(5.5, 5.5), w.tread.wet(w.mobs[0].id));
    assert_eq!(count(&w, |s, k| s != Stuff::Iron && k.rust > 0), 0);
    // It is only to look at.
    assert_eq!(w.mobs[0].body.left as usize, w.mobs[0].body.skin.len());
}

#[test]
fn frost_goes_by_itself_and_char_stays() {
    let mut w = room();
    w.lab_guard(6.5, 10.5, false);
    w.lab_stain("Char", 0.6, (0., 0.));
    let burnt = count(&w, |_, k| k.char > 100);
    w.player.face = 0.;
    (w.player.craft.power, w.player.ether) = (Power::Set, 90.);
    w.player.lives = 9;
    for _ in 0..3 { w.step(&Input { aim: Some(0.), power: true, ..Default::default() }); }
    for _ in 0..30 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
    // All but its eyes.
    let all = w.mobs[0].body.skin.iter().filter(|s| s.held && s.glow == 0).count();
    assert!(all < w.mobs[0].body.left as usize);
    assert!(count(&w, |_, k| k.rime > 200) == all, "bone freezes over as iron does: {} of {all}", count(&w, |_, k| k.rime > 0));
    pin(&mut w, 22.);
    assert_eq!((count(&w, |_, k| k.rime > 0), count(&w, |_, k| k.char > 100)), (0, burnt));
    assert!(burnt > 500 && w.mobs[0].body.skin.iter().all(|s| s.frail == 0));
}

#[test]
fn a_scene_keeps_what_is_on_a_body() {
    let mut w = World::lab_at(5, Place::Own);
    w.mobs.clear();
    w.lab_beast(MobKind::Bonehand, 9.5, 7.5);
    w.mobs[0].clad = true;
    for (what, much) in [("Char", 0.5), ("Rust", 0.8), ("Frost", 0.3), ("Eaten", 0.4), ("Brittle", 1.)] { assert!(w.lab_stain(what, much, (0., 0.))); }
    let text = w.lab_text(5, Place::Own);
    let (new, seed, at) = World::lab_read(&text).expect("it reads what it wrote");
    let all = |w: &World| { let b = &w.mobs[0].body; (0..b.skin.len()).map(|i| { let k = b.stain(i); ([k.char, k.eaten, k.rust, k.rime].map(|v| v / 16), b.skin[i].frail) }).collect::<Vec<_>>() };
    assert_eq!(all(&w), all(&new));
    assert_eq!(new.lab_text(seed, at), text);
    assert!(World::lab_read(&text.replace('~', "~z")).is_none());
}
