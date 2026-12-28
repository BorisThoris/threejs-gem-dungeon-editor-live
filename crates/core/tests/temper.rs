//! Heat in the blade, and the bath that decides what it is afterwards.

use gem_core::craft::Work;
use gem_core::data::Weapon;
use gem_core::map::ThingKind;
use gem_core::*;
use gem_matter::{Stuff, bank::{ALIGHT, MEETINGS, SHINES}, temper::TAKES_FROM};

const UP: f32 = -std::f32::consts::FRAC_PI_2;
fn empty() -> World { let mut w = World::lab(5); w.mobs.clear(); at(&mut w, 9.5, 8.5); w }
fn at(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py) = (x, y, x, y); }
fn step(w: &mut World, i: Input) { w.player.lives = 9; w.step(&Input { aim: Some(UP), ..i }); w.audit().unwrap(); }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn dip(w: &mut World) { w.events.clear(); for k in 0..60 { step(w, Input { attack: k == 0, pitch: -((tuning::EYE_H - 0.1) / 1.2).atan(), ..Default::default() }); } }
fn many(w: &World, e: Ev) -> usize { w.events.iter().filter(|x| x.kind == e).count() }
fn heat(w: &World) -> f32 { w.player.gear.irons.heat[w.player.weapon as usize] }
fn temper(w: &World) -> gem_matter::temper::Temper { w.player.gear.temper(w.player.weapon) }
fn coals(w: &mut World) -> usize { let i = w.floor.add_thing(ThingKind::Brazier, 9.5, 7.4, 0).id; (w.floor.things[i].on, w.floor.things[i].state) = (true, map::TENDED); step(w, Input::default()); i }
/// A blade so hot goes into so much of a stuff.
fn bathed(s: Stuff, hot: f32) -> World { let mut w = empty(); for _ in 0..2 { w.lab_pour(s, 9.5, 7.3); } w.lab_heat(hot); dip(&mut w); w }

#[test]
fn it_glows_after_a_while_in_the_coals_and_goes_dark_by_itself() {
    let mut w = empty();
    coals(&mut w);
    assert!(w.bench_asks().is_some(), "to hold it in, or to put them out");
    w.work_bench(Work::Glow).unwrap();
    wait(&mut w, 1.);
    assert!(heat(&w) > 40. && !w.player.gear.glows(Weapon::Sword));
    wait(&mut w, tuning::temper::HEATS);
    assert!(w.player.gear.glows(Weapon::Sword) && many(&w, Ev::BladeLit) == 1, "{}", heat(&w));
    let (mut dark, mut cold) = (0., 0.);
    for k in 0..60 * 60 { step(&mut w, Input::default()); if dark == 0. && !w.player.gear.glows(Weapon::Sword) { dark = k as f32 / 60.; } if cold == 0. && heat(&w) < TAKES_FROM as f32 { cold = k as f32 / 60.; } }
    assert!((5. ..12.).contains(&dark) && cold - dark > 6., "dark after {dark}, too cold after {cold}");
    assert_eq!(heat(&w), 0.);
}

#[test]
fn it_only_heats_while_one_stands_there_and_never_with_an_edge_on() {
    let mut w = empty();
    let i = coals(&mut w);
    w.work_bench(Work::Glow).unwrap();
    wait(&mut w, 0.5);
    let had = heat(&w);
    at(&mut w, 9.5, 10.5);
    wait(&mut w, 0.5);
    assert!(had > 0. && heat(&w) < had);
    at(&mut w, 9.5, 8.5);
    wait(&mut w, 0.5);
    assert!(heat(&w) < had, "and it is not back in them by itself");
    w.lab_edge(Stuff::Bone);
    step(&mut w, Input::default());
    assert!(w.work_bench(Work::Glow).unwrap_err().contains("bone"));
    w.floor.things[i].on = false;
    step(&mut w, Input::default());
    assert!(w.work_bench(Work::Glow).is_err(), "dead coals");
}

#[test]
fn water_makes_it_hard_and_oil_makes_it_tough() {
    let (water, oil, tallow) = (bathed(Stuff::Water, 150.), bathed(Stuff::Oil, 80.), bathed(Stuff::Tallow, 80.));
    assert!(temper(&water).hard() && temper(&oil).tough() && temper(&tallow).tough());
    for w in [&water, &oil, &tallow] { assert!(heat(w) == 0. && many(w, Ev::Tempered) == 1, "{}", w.notice); }
    // The handbook has heard of it.
    for (w, s) in [(&water, Stuff::Water), (&oil, Stuff::Oil), (&tallow, Stuff::Tallow)] { let i = MEETINGS.iter().position(|m| (m.0, m.1) == (Stuff::Iron, s)).unwrap(); assert!(w.met >> i & 1 > 0, "{s:?}"); }
    // A bath with no row in the bank does it as well: only how fast it is counts.
    assert!(temper(&bathed(Stuff::Blood, 150.)).hard());
    let g = |w: &World| w.player.gear.bears(Weapon::Sword);
    assert!(g(&water) < tuning::gear::NICKS && g(&oil) > 1000 && g(&empty()) == tuning::gear::NICKS);
}

#[test]
fn what_burns_burns_as_long_as_the_iron_glows() {
    let w = bathed(Stuff::Oil, SHINES as f32 + 40.);
    assert!(!w.fires.is_empty() && !temper(&w).any(), "{}", w.notice);
}

#[test]
fn too_cold_is_said_and_leaves_it_as_it_was() {
    let w = bathed(Stuff::Water, TAKES_FROM as f32 - 15.);
    assert!(!temper(&w).any() && many(&w, Ev::Tempered) == 0 && many(&w, Ev::Nearly) == 1 && w.notice.contains("hardly warm"), "{}", w.notice);
}

/// It bites deeper and is sooner blunt, or lasts; and stays so until it glows again.
#[test]
fn hard_chips_and_tough_holds_until_it_is_heated_again() {
    let gone = |bath: Option<Stuff>| {
        let mut w = empty();
        if let Some(s) = bath { w.player.gear.irons.temper = bathed(s, 80.).player.gear.irons.temper; }
        w.floor.add_thing(ThingKind::Pillar, 9.5, 7.4, 0);
        for _ in 0..4 { w.player.ready_at = 0.; for k in 0..60 { step(&mut w, Input { attack: k == 0, ..Default::default() }); } }
        w.player.gear.dull[0]
    };
    let (iron, hard, tough) = (gone(None), gone(Some(Stuff::Water)), gone(Some(Stuff::Oil)));
    println!("gone after four blows on stone: {iron} as forged, {hard} hard, {tough} tough");
    assert!(iron > 0. && hard > iron * 1.2 && tough < iron * 0.8, "{iron} {hard} {tough}");
    let mut w = bathed(Stuff::Water, 150.);
    coals(&mut w);
    w.work_bench(Work::Glow).unwrap();
    wait(&mut w, tuning::temper::HEATS + 0.1);
    assert!(!temper(&w).any() && heat(&w) > ALIGHT as f32 * 0.8);
}

/// A hot blade goes into a tub by Use, and the tub is as whole as before. What is in the tub decides, so there are two of them.
#[test]
fn a_tub_is_a_bath() {
    for (of, says, hard) in [(0, "Dip the blade in the water", true), (props::OILED, "Dip the blade in the lamp oil", false)] {
        let mut w = empty();
        let i = w.floor.add_thing(ThingKind::Tub, 9.5, 7.4, 0).id;
        w.floor.things[i].n = of;
        step(&mut w, Input::default());
        assert!(w.prompt.is_none(), "cold, there is nothing to dip for");
        // Dark again, but far from cold.
        w.lab_heat(SHINES as f32 - 5.);
        step(&mut w, Input::default());
        assert_eq!(w.prompt.as_ref().map(|p| &*p.text), Some(says));
        step(&mut w, Input { use_: true, ..Default::default() });
        assert!(temper(&w).any() && temper(&w).hard() == hard && !w.floor.things[i].gone, "{says}");
    }
}

/// While it glows it lights what it touches, and a tub of oil is no exception. The water does not mind.
#[test]
fn a_glowing_blade_sets_the_oil_alight() {
    for (of, burns) in [(0, false), (props::OILED, true)] {
        let mut w = empty();
        let i = w.floor.add_thing(ThingKind::Tub, 9.5, 7.4, 0).id;
        w.floor.things[i].n = of;
        w.lab_heat(ALIGHT as f32);
        step(&mut w, Input::default());
        step(&mut w, Input { use_: true, ..Default::default() });
        assert_eq!((many(&w, Ev::Ignite) > 0, temper(&w).any()), (burns, !burns));
    }
}

#[test]
fn it_is_kept_with_the_run_and_a_nonsense_word_is_plain_iron() {
    let w = World::new(11, Delver::ALL[0]);
    assert!(!w.checkpoint().contains("temper="), "nothing to say of plain iron");
    let t = temper(&bathed(Stuff::Oil, 80.));
    let of = |s: String| World::resume(&format!("{} temper={s}", w.checkpoint())).expect("a save");
    let back = of(format!("{},0,0,0,0", t.word()));
    assert!(back.player.gear.temper(Weapon::Sword) == t && !back.player.gear.temper(Weapon::Spear).any(), "each iron has its own");
    assert!(back.checkpoint().contains(&format!("temper={},0,0,0,0", t.word())));
    assert!(!of("999,cheese".into()).player.gear.temper(Weapon::Sword).any());
}

/// An edge goes on dark iron, and whoever binds one has the blade out of the fire.
#[test]
fn an_edge_goes_on_dark_iron() {
    let mut w = empty();
    coals(&mut w);
    w.lab_store(Stuff::Wood, 400);
    w.lab_heat(ALIGHT as f32);
    step(&mut w, Input::default());
    assert!(w.work_bench(Work::Bind(Stuff::Wood)).unwrap_err().contains("glows"));
    w.lab_heat(0.);
    w.work_bench(Work::Glow).unwrap();
    wait(&mut w, 0.5);
    let was = heat(&w);
    w.work_bench(Work::Bind(Stuff::Wood)).unwrap();
    wait(&mut w, 0.5);
    assert!(was > 0. && heat(&w) < was);
}

/// A fire nobody has seen to is trimmed first, and asks after that. Whoever holds a blade in it has seen to it.
#[test]
fn a_low_fire_is_trimmed_before_it_takes_a_blade() {
    let mut w = empty();
    let i = coals(&mut w);
    w.floor.things[i].state = 0;
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_none() && w.prompt.as_ref().is_some_and(|p| p.text == "Trim the fire"));
    step(&mut w, Input { use_: true, ..Default::default() });
    step(&mut w, Input::default());
    assert!(w.bench_asks().is_some() && w.floor.things[i].on);
    w.floor.things[i].state = 0;
    w.work_bench(Work::Glow).unwrap();
    assert!(map::is_kept_fire(&w.floor.things[i]));
}

/// It does so without a flame on it, and says so in time.
#[test]
fn a_glowing_blade_sets_off_air_that_burns() {
    for (hot, goes) in [(ALIGHT as f32, true), (SHINES as f32 - 5., false)] {
        let mut w = empty();
        for t in w.floor.things.iter_mut().filter(|t| map::is_alight(t)) { if t.kind == ThingKind::Torch { t.gone = true; } else { t.on = false; } }
        w.lab_heat(hot);
        let (mut told, mut went) = (None, None);
        for k in 0..240 {
            if k % 60 == 0 && went.is_none() { w.lab_gas(Stuff::Damp, 9.5, 8.5, 8., 0.8); }
            step(&mut w, Input::default());
            if told.is_none() && w.notice.contains("your blade glows") { told = Some(k); }
            if went.is_none() && many(&w, Ev::Flash) > 0 { went = Some(k); }
        }
        assert_eq!((told.is_some(), went.is_some()), (goes, goes), "{hot}: told {told:?}, went {went:?}");
        if let (Some(t), Some(f)) = (told, went) { assert!(f - t >= (tuning::gas::WARNED * 60.) as i32, "told at {t}, and off at {f}"); }
    }
}
