//! What grows: where it goes and where it stops, what it lives on and what ends it, what it hides, and the caps.

use gem_core::map::*;
use gem_core::tuning::growth::*;
use gem_core::*;
use gem_matter::Stuff;

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn cells(w: &World, s: Stuff) -> usize { w.growth.cells.iter().filter(|c| c.stuff == s).count() }
fn thick(w: &World) -> f32 { w.growth.cells.iter().map(|c| c.deep).sum() }
fn saw(w: &World, e: Ev) -> bool { w.events.iter().any(|x| x.kind == e) }
fn floors() -> impl Iterator<Item = World> { gem_asked::seeds(60).flat_map(|s| (1..=3).map(move |d| World::lab_on(Floor::generate(s.wrapping_mul(0x9e37_79b1), d, Options::default())))) }

#[test]
fn it_goes_where_it_is_fed_and_no_further() {
    // On dry stone it stays as it is.
    let mut w = lab();
    w.lab_pour(Stuff::Creeper, 9.5, 7.);
    let had = cells(&w, Stuff::Creeper);
    wait(&mut w, 60.);
    assert_eq!(cells(&w, Stuff::Creeper), had);
    // By water it follows the water, drinks it, and is done.
    for _ in 0..4 { w.lab_pour(Stuff::Water, 9.9, 7.); }
    let wet: Vec<u32> = w.pools.cells.iter().map(|c| c.at).chain(w.growth.cells.iter().map(|c| c.at)).collect();
    let mut dry = w.pools.clone();
    wait(&mut w, 20.);
    // The same pool with nothing in it to drink it.
    let mut other = lab();
    for _ in 0..4 { other.lab_pour(Stuff::Water, 9.9, 7.); }
    wait(&mut other, 20.);
    std::mem::swap(&mut dry, &mut other.pools);
    let sum = |p: &wet::Pools| p.cells.iter().map(|c| c.deep).sum::<f32>();
    assert!(sum(&w.pools) < sum(&dry), "it drinks");
    wait(&mut w, 100.);
    let now = cells(&w, Stuff::Creeper);
    assert!(now > had, "{had} then {now}");
    assert!(w.growth.cells.iter().all(|c| wet.contains(&c.at)), "it went where it was dry");
    wait(&mut w, 30.);
    assert_eq!(cells(&w, Stuff::Creeper), now);
}

#[test]
fn fungus_lives_on_the_dead_and_they_lie_still_in_it() {
    let still = |fungus: bool| {
        let mut w = lab();
        for _ in 0..6 { w.lab_pour(Stuff::Bone, 9.5, 7.); }
        if fungus { w.lab_pour(Stuff::Fungus, 9.5, 7.); }
        let (had, worth) = (thick(&w), w.loose().1);
        wait(&mut w, 25.);
        assert!((w.loose().1 - worth).abs() < 1e-3, "nothing is lost by it");
        if fungus { assert!(thick(&w) > had); }
        w.grains.iter().filter(|g| g.worth > 0. && g.mind == ether::Mind::Lie).count()
    };
    assert!(still(true) > still(false));
}

/// Every row of the bank about something that grows comes about, and is noticed, by laying the one on the other.
#[test]
fn what_it_does_with_everything_else_is_learnt_by_seeing_it() {
    let mut n = 0;
    for (i, (a, b, _)) in gem_matter::bank::MEETINGS.into_iter().enumerate().filter(|(_, m)| m.0.row().grows.is_some() || m.1.row().grows.is_some()) {
        let mut w = lab();
        (w.player.x, w.player.y) = (9.5, 9.5);
        w.lab_pour(a, 9.5, 7.);
        wait(&mut w, 0.5);
        assert_eq!(w.met >> i & 1, 0, "{a:?} by itself");
        if b == Stuff::Ember { w.lab_light(9.5, 7.); } else { for _ in 0..3 { w.lab_pour(b, 9.5, 7.); } }
        wait(&mut w, 3.);
        assert_eq!(w.met >> i & 1, 1, "{a:?} and {b:?}");
        n += 1;
    }
    assert!(n >= 9);
}

#[test]
fn it_burns_to_the_ground() {
    let mut w = lab();
    for x in 0..4 { w.lab_pour(Stuff::Creeper, 6.5 + x as f32, 7.5); }
    let had = w.growth.cells.len();
    w.lab_light(6.5, 7.5);
    wait(&mut w, 15.);
    assert!(w.fires.is_empty() && w.growth.cells.len() * 5 < had, "{} of {had}", w.growth.cells.len());
}

#[test]
fn frost_and_bile_are_the_end_of_it() {
    for s in [Stuff::Creeper, Stuff::Fungus] {
        for by in ["frost", "bile"] {
            let mut w = lab();
            w.lab_pour(s, 9.5, 7.);
            let had = thick(&w);
            if by == "frost" { w.lab_wisp(9.5, 7.); } else { for _ in 0..3 { w.lab_pour(Stuff::Bile, 9.5, 7.); } }
            wait(&mut w, 6.);
            assert!(thick(&w) < had * 0.5, "{s:?} in {by}: {} of {had}", thick(&w));
        }
    }
}

#[test]
fn a_blade_clears_what_is_before_it_and_nothing_behind() {
    let mut w = lab();
    (w.player.x, w.player.y) = (8.5, 7.);
    w.lab_pour(Stuff::Creeper, 9.5, 7.);
    w.lab_pour(Stuff::Creeper, 7., 7.);
    let side = |w: &World, east: bool| w.growth.cells.iter().filter(|c| (w.growth.spot(c.at).0 > 8.7) == east).count();
    let (e, b) = (side(&w, true), side(&w, false));
    w.equip(Weapon::Sword);
    for _ in 0..3 { w.player.ready_at = 0.; for k in 0..40 { w.step(&Input { attack: k == 0, aim: Some(0.), ..Default::default() }); } }
    assert!(saw(&w, Ev::Reap));
    assert!(side(&w, true) * 3 < e && side(&w, false) == b, "{} of {e}, {} of {b}", side(&w, true), side(&w, false));
}

/// Over a few hundred floors: bounded, off the doorsteps, and over some of the cracks, which a blade finds again.
#[test]
fn a_floor_begins_with_so_much_and_a_crack_behind_it_can_be_found() {
    let (mut green, mut hidden, mut found, mut caps) = (0, 0, 0, 0);
    for mut w in floors() {
        assert!(w.growth.cells.len() < SOWN + 400, "{}", w.growth.cells.len());
        w.audit().unwrap();
        green += !w.growth.cells.is_empty() as u32;
        let all: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Sporecap).map(|t| (t.x, t.y)).collect();
        caps += all.len();
        assert!(all.len() <= CAPS_MAX);
        for c in &all { assert!(w.floor.doors.iter().all(|d| (d.center().0 - c.0).hypot(d.center().1 - c.1) > 1.) && (w.floor.start.0 - c.0).hypot(w.floor.start.1 - c.1) > 5.); }
        w.mobs.clear();
        w.equip(Weapon::Sword);
        for i in 0..w.floor.doors.len() {
            let d = w.floor.doors[i].clone();
            if !w.door_overgrown(&d) { continue; }
            hidden += 1;
            let (x, y) = d.center();
            let (a, b) = if d.across { (1., 0.) } else { (0., 1.) };
            for k in [1f32, -1.] {
                let (px, py) = (x + a * k * 1.3, y + b * k * 1.3);
                if w.floor.flags[w.floor.idx(px, py)] & SOLID != 0 || !w.floor.tile(px, py).open() { continue; }
                (w.player.x, w.player.y, w.player.px, w.player.py) = (px, py, px, py);
                for _ in 0..3 { w.player.ready_at = 0.; w.player.lives = 9; for j in 0..30 { w.step(&Input { attack: j == 0, aim: Some((y - py).atan2(x - px)), ..Default::default() }); } }
            }
            found += !w.door_overgrown(&w.floor.doors[i]) as u32;
        }
    }
    println!("{green} floors green, {hidden} cracks hidden and {found} found, {caps} caps");
    assert_eq!(found, hidden);
    if gem_asked::all("how many there are of all the seeds") { assert!(green > 60 && hidden > 8 && found == hidden && caps > 40); }
}

#[test]
fn a_cap_gives_warning_and_then_does_not() {
    // Whoever walks on is out of it.
    for (stays, chokes) in [(true, true), (false, false)] {
        let mut w = lab();
        w.lab_cap(9.5, 7.);
        (w.player.x, w.player.y) = (9.5, 8.4);
        let mut swells = 0.;
        for k in 0..150 {
            let my = if !saw(&w, Ev::Swell) { -1. } else if stays { 0. } else { 1. };
            w.step(&Input { my, sprint: !stays, aim: Some(0.), ..Default::default() });
            if saw(&w, Ev::Swell) && !saw(&w, Ev::Burst) { swells = k as f32; }
        }
        assert!(swells > 0. && saw(&w, Ev::Burst));
        assert_eq!(w.player.mire_until > 0., chokes);
        assert_eq!(w.player.lives, 9, "it does no harm by itself");
        assert!(cells(&w, Stuff::Fungus) > 0, "and sows more");
    }
}

#[test]
fn a_cap_can_be_shot_and_takes_the_swing_out_of_a_guard() {
    let mut w = World::lab(5);
    w.floor.things.retain(|t| t.kind != ThingKind::Brazier);
    for (i, t) in w.floor.things.iter_mut().enumerate() { t.id = i; }
    w.mobs.clear();
    let id = w.lab_guard(9.5, 5., false);
    w.mobs[0].set(Mode::Chase);
    let cap = w.lab_cap(9.5, 5.6);
    (w.player.x, w.player.y) = (9.5, 10.);
    w.equip(Weapon::Pistol);
    let mut reeled = false;
    for k in 0..400 { if k % 80 == 0 { w.player.charges = 6; w.player.ready_at = 0.; } let m = w.mobs.iter_mut().find(|m| m.id == id); if let Some(m) = m { reeled |= m.mode == Mode::Stagger && w.floor.things[cap].gone; if !w.floor.things[cap].gone { (m.x, m.y) = (10.4, 5.); } } w.step(&Input { attack: k % 80 == 0, aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -0.12, ..Default::default() }); }
    assert!(w.floor.things[cap].gone && saw(&w, Ev::Burst) && reeled);
    assert_eq!(w.player.mire_until, 0., "from here it is not yours");
}

#[test]
fn one_blow_lets_it_out() {
    let mut w = lab();
    w.lab_cap(9.5, 7.);
    (w.player.x, w.player.y) = (9.5, 8.2);
    w.equip(Weapon::Sword);
    w.player.ready_at = 0.;
    // It has not been walked by: standing still, only the blade is there.
    for k in 0..40 { w.step(&Input { attack: k == 0, aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -0.3, ..Default::default() }); }
    assert!(saw(&w, Ev::Burst) && !saw(&w, Ev::Swell));
}

#[test]
fn a_cap_taken_off_the_floor_is_no_cap() {
    let mut w = lab();
    w.lab_cap(9.5, 7.);
    (w.floor.things, w.floor.made) = Default::default();
    wait(&mut w, 1.);
    assert!(!saw(&w, Ev::Burst));
}

#[test]
fn spores_near_a_flame_are_fire() {
    let mut w = lab();
    let cap = w.lab_cap(9.5, 7.);
    w.lab_light(10.5, 7.);
    w.floor.things[cap].gone = true;
    wait(&mut w, 0.1);
    assert!(w.fires.len() > 2, "{:?}", w.fires);
}

#[test]
fn the_same_floor_lives_the_same_life() {
    let life = || {
        let (mut w, mut bot) = (World::new(77, Delver::Vagrant), bot::Bot::new(true));
        for _ in 0..60 * 60 { let i = bot.play(&w); w.step(&i); w.events.clear(); }
        (w.growth.cells.clone(), w.mobs.iter().map(|m| (m.id, m.x, m.y, m.maw.len())).collect::<Vec<_>>())
    };
    assert_eq!(life(), life());
}
