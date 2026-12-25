//! Three on the slab: what lies there, what one takes, and what a handful does to it.

use gem_core::limbs::Place;
use gem_core::map::ThingKind;
use gem_core::slab::lives;
use gem_core::tuning::limbs::*;
use gem_core::tuning::*;
use gem_core::*;
use gem_matter::{Figure, Meet, Stuff, meet, plan};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
/// The lab with a slab in the middle and the player below it, looking at it.
fn at_slab(what: &[Stuff]) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 7.5, 9.5, 7.5);
    w.lab_slab(9.5, 6.4, what);
    for _ in 0..100 { step(&mut w, Input::default()); }
    w
}
fn step(w: &mut World, i: Input) { w.step(&Input { aim: Some(i.aim.unwrap_or(UP)), ..i }); if let Err(e) = w.audit() { panic!("{e}"); } }
fn aim(w: &World, k: usize) -> f32 { let s = w.slab_spot(k).unwrap(); (s.1 - w.player.y).atan2(s.0 - w.player.x) }
fn take(w: &mut World, k: usize, pitch: f32) { let a = Some(aim(w, k)); for use_ in [false, true, false] { step(w, Input { aim: a, pitch, use_, ..Default::default() }); } }

#[test]
fn one_is_taken_where_one_looks_and_the_others_crumble() {
    for (k, pitch, place) in [(0, -0.4, Place::Hands), (1, -1., Place::Legs), (2, 0.3, Place::Skin)] {
        let mut w = at_slab(&[Stuff::Iron, Stuff::Bone, Stuff::Stone]);
        // Whoever takes nothing, and walks the same way.
        let mut other = w.clone();
        take(&mut w, k, pitch);
        assert_eq!(w.player.limbs.all().map(|(p, l)| (p, l.stuff, l.left)).collect::<Vec<_>>(), [(place, [Stuff::Iron, Stuff::Bone, Stuff::Stone][k], TAKES)]);
        assert!(!w.slab_open() && w.prompt.as_ref().is_none_or(|p| !p.text.starts_with("Take")));
        // The dust of the others is nobody's gain.
        for _ in 0..(6. / DT) as u32 { step(&mut w, Input { mx: 0.2, ..Default::default() }); step(&mut other, Input { mx: 0.2, ..Default::default() }); }
        for s in Stuff::ALL { assert_eq!(w.player.craft.store.of(s), other.player.craft.store.of(s), "{s:?}"); }
    }
}
#[test]
fn what_runs_goes_in_the_blood_and_comes_out_again() {
    let mut w = at_slab(&[Stuff::Oil]);
    take(&mut w, 0, 0.);
    assert_eq!(w.player.limbs.bleeds(), Stuff::Oil);
    let id = w.lab_guard(w.player.x + 1., w.player.y, false);
    { let (m, x) = (w.mobs.iter_mut().find(|m| m.id == id).unwrap(), std::f32::consts::PI); m.face = x; m.set(Mode::Windup); }
    for _ in 0..90 { step(&mut w, Input::default()); if w.player.lives < 9 { break; } }
    assert!(w.player.lives < 9);
    step(&mut w, Input::default());
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Oil), "a blow spills it");
    assert!(w.player.limbs.of(Place::Blood).unwrap().left < TAKES);
}
#[test]
fn a_handful_changes_what_lies_there() {
    let mut w = at_slab(&[Stuff::Iron, Stuff::Bone, Stuff::Stone]);
    w.lab_store(Stuff::Wood, HANDFUL + 20);
    let had = w.player.craft.store.of(Stuff::Wood);
    let a = Some(aim(&w, 1));
    step(&mut w, Input { aim: a, shove: true, ..Default::default() });
    for _ in 0..(SHOVE_WINDUP / DT) as u32 + 5 { step(&mut w, Input { aim: a, ..Default::default() }); }
    assert_eq!(w.slab.heaps, [Some((Stuff::Iron, TAKES)), Some((Stuff::Wood, HANDFUL)), Some((Stuff::Stone, TAKES))]);
    assert_eq!(w.player.craft.store.of(Stuff::Wood), had - HANDFUL);
}
#[test]
fn leaving_it_is_allowed_and_asks_nothing() {
    let mut w = at_slab(&[]);
    for _ in 0..600 { step(&mut w, Input::default()); }
    assert!(w.slab_open() && w.player.limbs == Default::default() && w.phase == Phase::Play);
}
#[test]
fn one_of_them_answers_what_is_carried_and_the_seed_says_the_rest() {
    let mut kinds = std::collections::HashSet::new();
    for seed in gem_asked::seeds(60) {
        let lay = |edge: Stuff| { let mut w = World::lab(seed); w.lab_edge(edge); w.lab_slab(9.5, 6.5, &[]); w.slab.heaps };
        let all = lay(Stuff::Iron);
        assert_eq!(all, lay(Stuff::Iron));
        let what: Vec<Stuff> = all.iter().flatten().map(|h| h.0).collect();
        assert!(what.len() == 3 && what[0] != what[1] && what[1] != what[2] && what[0] != what[2]);
        assert!(what.iter().all(|s| !lives(*s).is_empty()));
        assert!(what.iter().any(|s| meet(*s, Stuff::Iron).is_some()), "{what:?}");
        kinds.extend(what);
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(kinds.len() >= 6, "{kinds:?}"); }
    // What burns by itself, or melts in a warm hand, is never there, nor what flesh sickens of or uses up.
    assert!([Stuff::Ember, Stuff::Slag, Stuff::Ice, Stuff::Flesh, Stuff::Blood, Stuff::Venom, Stuff::Balm].into_iter().all(|s| lives(s).is_empty()));
    assert_eq!(meet(Stuff::Bile, Stuff::Iron), Some((Meet::Eat, true)));
}
#[test]
fn the_heaps_are_seen_where_they_are_aimed_at() {
    let w = at_slab(&[Stuff::Iron, Stuff::Bone, Stuff::Wood]);
    let i = w.slab.thing.unwrap();
    let (p, t) = (w.prop(i).unwrap(), &w.floor.things[i]);
    assert_eq!(t.kind, ThingKind::Bench);
    let mut parts = vec![];
    gem_core::props::stand(t, 0., &mut parts).unwrap();
    for (k, s) in [Stuff::Iron, Stuff::Bone, Stuff::Wood].into_iter().enumerate() {
        let at: Vec<_> = p.body.skin.iter().zip(&plan(Figure::Bench).slots).filter(|(b, _)| b.held && b.stuff == s).map(|(_, q)| parts[q.part as usize].put(q.at)).collect();
        assert!(at.len() > 30, "{s:?}: {}", at.len());
        let n = at.len() as f32;
        let (x, y) = (at.iter().map(|a| a.0).sum::<f32>() / n, at.iter().map(|a| a.1).sum::<f32>() / n);
        let spot = w.slab_spot(k).unwrap();
        assert!((x - spot.0).hypot(y - spot.1) < 0.1, "{s:?} lies at {x} {y} and is aimed at {spot:?}");
    }
}
/// What is taken looks the same before and after, and its grains lie there as big as loose ones.
#[test]
fn a_heap_has_the_colour_it_will_have_in_an_arm() {
    let light = |all: Vec<[u8; 3]>| all.iter().flatten().map(|c| *c as f32).sum::<f32>() / (all.len() * 3) as f32;
    for s in [Stuff::Iron, Stuff::Bone] {
        let mut w = at_slab(&[s, Stuff::Wood, Stuff::Stone]);
        let heap = light(w.prop(w.slab.thing.unwrap()).unwrap().body.skin.iter().filter(|g| g.held && g.stuff == s).map(|g| g.rgb).collect());
        w.lab_limb(Place::Hands, s, 1.);
        let f = Figure::ArmLantern;
        let mut b = gem_core::gear::hand(f, None, &w.player.gear, 0);
        let was: Vec<bool> = b.skin.iter().map(|g| g.stuff == s).collect();
        gem_core::limbs::dress(&mut b, f, &w.player.limbs);
        let arm = light(b.skin.iter().zip(was).filter(|(g, was)| g.held && g.stuff == s && !was).map(|(g, _)| g.rgb).collect());
        println!("{s:?}: {heap} on the slab, {arm} in the arm");
        assert!((heap / arm - 1.).abs() < 0.12, "{s:?}: {heap} on the slab, {arm} in the arm");
    }
    assert!((plan(Figure::Bench).grain * gem_matter::COVER / gem_matter::GRAIN - 1.).abs() < 1e-3);
}
#[test]
fn a_bot_that_lets_stuffs_in_takes_one() {
    let mut w = at_slab(&[Stuff::Iron, Stuff::Bone, Stuff::Stone]);
    let mut bot = play::Style::Tinkerer.player();
    for _ in 0..(60. / DT) as u32 { let i = bot.play(&w); w.step(&i); if !w.slab_open() { break; } }
    assert_eq!(w.player.limbs.all().count(), 1);
}

/// Two places, and what comes of them in so many seconds.
fn both(a: (Place, Stuff), b: (Place, Stuff), heat: f32) -> World {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 7.5, 9.5, 7.5);
    for p in [a, b] { w.lab_limb(p.0, p.1, 0.8); }
    w.lab_limb_is(a.0, heat, 0.);
    w
}
#[test]
fn two_stuffs_in_one_body_meet_after_a_warning() {
    // Bile and iron: nothing for some seconds but steam, and then the iron goes.
    let mut w = both((Place::Hands, Stuff::Iron), (Place::Blood, Stuff::Bile), 0.);
    let had = w.player.limbs.of(Place::Hands).unwrap().left;
    for _ in 0..((WARNS - 0.5) / DT) as u32 { step(&mut w, Input::default()); }
    assert_eq!(w.player.limbs.of(Place::Hands).unwrap().left, had);
    assert!(w.events.iter().filter(|e| e.kind == Ev::Quench).count() >= 3, "it is seen before it is felt");
    for _ in 0..(3. / DT) as u32 { step(&mut w, Input::default()); }
    assert!(w.player.limbs.of(Place::Hands).unwrap().left < had);
    // Those that have nothing to say to each other live together.
    let mut w = both((Place::Hands, Stuff::Bone), (Place::Blood, Stuff::Oil), 0.);
    let had = w.player.limbs.clone();
    for _ in 0..(12. / DT) as u32 { step(&mut w, Input::default()); }
    assert_eq!(w.player.limbs, had);
}
#[test]
fn a_hot_arm_lights_oil_and_is_quenched_by_water() {
    let mut w = both((Place::Hands, Stuff::Iron), (Place::Blood, Stuff::Oil), 200.);
    let lives = w.player.lives;
    for _ in 0..((WARNS + 2.) / DT) as u32 { w.lab_limb_is(Place::Hands, 200., 0.); step(&mut w, Input::default()); }
    assert!(w.player.lives < lives);
    let mut w = both((Place::Hands, Stuff::Iron), (Place::Blood, Stuff::Water), 200.);
    let lives = w.player.lives;
    for _ in 0..((WARNS + 1.5) / DT) as u32 { let hot = w.player.limbs.of(Place::Hands).unwrap().frail == 0.; if hot { w.lab_limb_is(Place::Hands, 200., 0.); } step(&mut w, Input::default()); }
    assert!(w.player.lives == lives && w.player.limbs.of(Place::Hands).unwrap().frail > 0.);
}
#[test]
fn a_slab_has_its_back_to_the_wall_it_stands_at_however_long_that_is() {
    // The room goes from 2 to 17 across and from 2 to 12 down.
    for (x, y, wall) in [(16.5, 7.5, (1., 0.)), (2.5, 7.5, (-1., 0.)), (9.5, 2.5, (0., -1.)), (9.5, 11.5, (0., 1.))] {
        let mut w = World::lab(5);
        w.lab_slab(x, y, &[]);
        let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Bench).unwrap();
        assert!(!w.floor.tiles[w.floor.idx(x + wall.0, y + wall.1)].open(), "no wall at {wall:?} of {x} {y}");
        assert!(t.face.cos() * wall.0 + t.face.sin() * wall.1 < -0.99, "at {x} {y} it looks along {}", t.face);
    }
}

/// The floor after a rest has one place that asks for what was taken there, off the way down; and it is the same after loading.
#[test]
fn the_floor_after_a_rest_asks_for_what_was_taken() {
    use gem_core::asks::{Ask, asks_for};
    use gem_core::cages::stuff;
    const FLOORS_TRIED: u32 = 20;
    let below = |seed: u32, took: Option<(Place, Stuff)>| { let mut w = World::new(seed, Delver::ALL[0]); w.lab_asks(2, took); w };
    let of = |w: &World, k: ThingKind| w.floor.things.iter().filter(|t| t.kind == k && !t.gone).count();
    let (mut asked, mut not) = (vec![], vec![]);
    for s in Stuff::ALL { for p in lives(s) {
        let Some(ask) = asks_for(*p, s) else { not.push((*p, s)); continue };
        let mut laid = 0;
        for seed in gem_asked::among(1..FLOORS_TRIED + 1) {
            let (w, plain) = (below(seed, Some((*p, s))), below(seed, None));
            let there = match ask {
                Ask::Weight => of(&w, ThingKind::Scale) == 1,
                Ask::Bars(b) => w.floor.things.iter().any(|t| t.kind == ThingKind::Bars && stuff(t) == b),
                Ask::Stillness => of(&w, ThingKind::Drop) == of(&plain, ThingKind::Drop) + 1,
            };
            laid += there as u32;
            let again = World::resume(w.checkpoint()).expect("a floor that has just begun");
            assert_eq!((again.slab.took, of(&again, ThingKind::Scale), of(&again, ThingKind::Drop)), (Some((*p, s)), of(&w, ThingKind::Scale), of(&w, ThingKind::Drop)));
            // Everybody can still go down, whoever they are.
            assert!(w.floor.reachable(false)[w.floor.idx(w.floor.exit.0, w.floor.exit.1)]);
        }
        if gem_asked::all("nine floors in ten ask, of twenty for each stuff") { assert!(laid * 10 >= FLOORS_TRIED * 9, "{s:?} in the {}: {laid} of {FLOORS_TRIED} floors ask", p.name()); }
        asked.push((*p, s, laid));
    } }
    println!("asked for: {asked:?}\nnot: {not:?}");
    assert!(asked.len() > not.len());
}
