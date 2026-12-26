//! What hangs over the land by night, and what it does to what stands under it.
use gem_core::map::ThingKind;
use gem_core::nights::Night;
use gem_core::sky::Weather;
use gem_core::*;

const CLEAR: Weather = Weather { hour: 0.5, cloud: 0., rain: 0., snow: 0., mist: 0., wind: 0.5, warm: 12. };
fn run(w: &mut World, secs: f32, mut each: impl FnMut(&World)) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); each(w); } }
fn lights(seed: u32) -> World { let mut w = World::lab_glade(seed, CLEAR); w.mobs.clear(); w.sky.night_fixed = Some(Night::Lights); w }

/// It comes on slowly, is never the same twice, hangs over open ground alone, and is gone when nothing feeds it any more.
#[test]
fn the_aurora_is_charge_that_comes_and_goes() {
    let mut w = lights(3);
    assert_eq!(w.sky.heavens.most(), 0.);
    run(&mut w, 40., |w| w.audit().unwrap());
    let was = w.sky.heavens.high.clone();
    let mean = was.iter().map(|q| *q as f32 / 255.).sum::<f32>() / was.len() as f32;
    println!("the most {:.2}, {mean:.2} on the average", w.sky.heavens.most());
    assert!(w.sky.heavens.most() > 0.5 && mean > 0.08 && mean < 0.6);
    run(&mut w, 5., |_| ());
    assert!(was != w.sky.heavens.high);
    let (out, under) = ((0..w.floor.w).map(|x| w.high_charge(x as f32 + 0.5, 30.5)).fold(0., f32::max), w.high_charge(8.5, 10.5));
    assert!(out > 0.1 && under == 0., "{out} outside, {under} under the roof");
    w.sky.night_fixed = Some(Night::Quiet);
    run(&mut w, 60., |_| ());
    assert!(w.sky.heavens.high.is_empty() && w.sky.heavens.laden.is_empty());
}
/// Iron in the open hums, louder and louder, long before it lets go; the player who stands beside it in the wet is not hurt, whoever else does is.
#[test]
fn iron_hums_long_before_it_lets_go_and_the_player_is_spared() {
    let mut w = lights(3);
    run(&mut w, 30., |_| ());
    // A poured puddle runs down the hillside before the charge builds. Put both feet in
    // the same standing water as the iron, so that a discharge must reach the player.
    let at = glade::POND;
    let i = w.floor.add_thing(ThingKind::Lamppost, at.0, at.1, 0).id;
    w.floor.made_anew();
    w.lab_stand(at.0 + 1., at.1);
    assert!(w.wades(at.0, at.1) && w.wades(w.player.x, w.player.y));
    let (lives, mut hums, mut went) = (w.player.lives, vec![], None);
    for k in 0..90 * 60 {
        // As strong as it gets, for as long as it takes.
        w.sky.heavens.high.fill(230);
        w.events.clear();
        w.step(&Input::default());
        for e in &w.events { if e.kind == Ev::IronHums { hums.push((k, e.n)); } if e.kind == Ev::Arc && went.is_none() { went = Some(k); } }
        if went.is_some() { break; }
    }
    println!("thing {i} at {at:?} under {:.2}: hums {hums:?}, went {went:?}", w.high_charge(at.0, at.1));
    let went = went.expect("it lets go");
    assert!(hums.len() >= 6 && hums.windows(2).all(|h| h[0].1 < h[1].1) && went - hums[0].0 > 5 * 60);
    assert_eq!(w.player.lives, lives);
}
/// There is iron out there for it: otherwise all this would be for nothing.
#[test]
fn some_of_what_stands_on_the_land_is_iron() {
    let w = World::lab_land(7);
    let mut all: Vec<(String, f32, usize)> = vec![];
    for t in w.floor.things.iter().filter(|t| !t.gone && w.sky.over(w.floor.idx(t.x, t.y))) {
        let (kind, iron) = (format!("{:?}", t.kind), heavens::iron_in(t));
        match all.iter_mut().find(|a| a.0 == kind) { Some(a) => (a.1, a.2) = (a.1.max(iron), a.2 + 1), None => all.push((kind, iron, 1)) }
    }
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("{all:?}");
    assert!(all[0].1 > tuning::heavens::IRON);
}
/// One of those that stand up there falls, and stands there no more.
#[test]
fn a_star_that_falls_is_gone_from_its_place() {
    let mut w = lights(5);
    w.sky.fix(None);
    w.sky.night_fixed = Some(Night::Falling);
    w.sky.wait_till(22.);
    run(&mut w, 60., |_| ());
    let gone = &w.sky.heavens.gone;
    println!("{} are gone", gone.len());
    assert!(!gone.is_empty());
    for id in gone { assert!(heavens::star(w.sky.seed, (*id / heavens::ACROSS as u32) as i32, (*id % heavens::ACROSS as u32) as i32).is_some()); }
}
