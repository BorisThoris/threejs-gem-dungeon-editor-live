//! Stone that falls upwards: loose, in a piece, in the bag, and on a chain.

use gem_core::ether::Mind;
use gem_core::lost::Lost;
use gem_core::*;
use gem_matter::{Figure, Stuff};

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); w.step(&Input::default()); w.events.clear(); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); } }
/// Waits, and says how many light pieces there were meanwhile. No more may be on their way at once than there is room for: the smallest
/// crumble first, and those are light.
fn goes_up(w: &mut World, s: f32) -> usize {
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..(s * 60.) as u32 { wait(w, 1.01 / 60.); seen.extend(w.lost.iter().filter(|l| l.shard.as_ref().is_some_and(|s| s.falls < 0.)).map(|l| l.id)); }
    seen.len()
}
fn piece(w: &World, id: u32) -> Option<&Lost> { w.lost.iter().find(|l| l.id == id) }
fn chains(w: &World) -> usize { w.lost.iter().filter(|l| l.figure == Figure::Mooring).count() }

#[test]
fn loose_grains_of_it_lie_under_the_roof() {
    let mut w = lab();
    let (x, y) = (8.5, 7.5);
    // Too far off to be gathered in.
    (w.player.x, w.player.y) = (3.5, 3.5);
    let roof = w.floor.ceil_at(x, y) - w.floor.ground_at(x, y);
    for k in 0..40 { w.lab_mote(Stuff::Lightstone, x + (k % 8) as f32 * 0.05, y, 0.4); w.lab_mote(Stuff::Stone, x, y + (k % 8) as f32 * 0.05, 0.4); }
    wait(&mut w, 3.);
    let of = |s: Stuff| w.grains.iter().filter(move |g| g.stuff == s && g.mind == Mind::Lie).map(|g| g.h).collect::<Vec<_>>();
    let (up, down) = (of(Stuff::Lightstone), of(Stuff::Stone));
    assert_eq!((up.len(), down.len()), (40, 40));
    assert!(up.iter().all(|h| *h > roof - 0.1 && *h < roof), "{up:?} under {roof}");
    assert!(down.iter().all(|h| *h < 0.4), "{down:?}");
    // And they make no heap on the floor.
    w.audit().unwrap();
}

#[test]
fn whoever_stands_by_gathers_it_like_anything_else() {
    let mut w = lab();
    for k in 0..40 { w.lab_mote(Stuff::Lightstone, 8.5 + (k % 8) as f32 * 0.05, 7.5, 0.4); }
    wait(&mut w, 4.);
    assert!(w.player.craft.store.of(Stuff::Lightstone) > 20, "{}", w.player.craft.store.of(Stuff::Lightstone));
}

#[test]
fn a_boulder_of_it_hangs_upwards_on_its_chains() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    let l = piece(&w, id).unwrap();
    println!("{} grains, falls {:.2}, mass {:.0}", l.body.left, l.shard.as_ref().unwrap().falls, l.shard.as_ref().unwrap().mass);
    assert!(l.shard.as_ref().unwrap().falls < -0.1);
    let was = l.at;
    wait(&mut w, 12.);
    let l = piece(&w, id).expect("it is there yet");
    println!("from {was:?} to {:?}, asked {:?}", l.at, w.chains_asked());
    assert!(l.rests && (l.at - was).len() < 0.25 && chains(&w) == 2);
    assert!(w.chains_asked().iter().all(|a| *a > 0.01 && *a < 0.6), "{:?}", w.chains_asked());
    w.audit().unwrap();
}

#[test]
fn let_loose_it_goes_up_and_lies_under_the_roof() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    wait(&mut w, 8.);
    let low = piece(&w, id).unwrap().at.2;
    // One chain holds it yet, further up on that side; without the other it is off.
    w.lab_unchain(0);
    wait(&mut w, 4.);
    assert!(piece(&w, id).unwrap().at.2 > low + 0.05 && chains(&w) >= 1);
    w.lab_unchain(0);
    wait(&mut w, 8.);
    let l = piece(&w, id).expect("whole, under the roof");
    let roof = w.floor.ceil_at(l.at.0, l.at.1) - w.floor.ground_at(l.at.0, l.at.1);
    println!("{low} to {} of {roof}", l.at.2);
    assert!(l.rests && l.at.2 > roof - 0.9);
    // There is nothing under it, and it does not want anything under it.
    for _ in 0..60 { wait(&mut w, 1. / 60.); assert!(piece(&w, id).unwrap().rests, "it finds no rest up there"); }
}

#[test]
fn what_lies_on_it_weighs_it_down() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    wait(&mut w, 8.);
    let high = piece(&w, id).unwrap().at.2;
    let before: f32 = w.chains_asked().iter().sum();
    // One lump of iron and stone after another is laid on it, each a finger over what is there.
    let mut lay = vec![];
    for k in 0..2 {
        let top = piece(&w, id).unwrap().at.2 + 0.5;
        let l = w.lab_piece(Figure::Fallen, 8.5, 7.5 + (k % 2) as f32 * 0.1, top + 0.05 + 0.36 * (k / 2) as f32);
        lay.push(l);
        wait(&mut w, 3.);
        println!("{k}: weighs {:.0}, lies at {:?}; the boulder at {:?}, chains {:?}", piece(&w, l).map_or(0., |l| l.shard.as_ref().unwrap().mass), piece(&w, l).map(|l| l.at), piece(&w, id).map(|l| l.at), w.chains_asked());
    }
    let l = piece(&w, id).expect("whole yet");
    for k in &lay { assert!(piece(&w, *k).is_some_and(|q| q.at.2 > l.at.2 + 0.3), "it lies on it yet"); }
    let now: f32 = w.chains_asked().iter().sum();
    assert!(now < before * 0.8 || l.at.2 < high - 0.1, "{before} to {now}, {high} to {}", l.at.2);
}

#[test]
fn chipped_lighter_it_pulls_less() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    // How hard all of it pulls upwards, in grains of stone.
    let pull = |w: &World| piece(w, id).unwrap().shard.as_ref().map(|s| -s.falls * s.mass).unwrap();
    let was = pull(&w);
    (w.player.x, w.player.y) = (8.5, 8.75);
    for t in 0..60 * 14 { w.player.lives = 9; w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch: 0.1, attack: t % 60 == 0, ..Default::default() }); if piece(&w, id).is_none() { break; } }
    let l = piece(&w, id).expect("still held");
    println!("pulls {was:.0} to {:.0}, {} grains left", pull(&w), l.body.left);
    assert!(pull(&w) < was * 0.95 && chains(&w) == 2);
}

#[test]
fn it_takes_weight_off_whoever_carries_it() {
    let mut w = lab();
    assert_eq!(w.step_weighs(), 1.);
    w.lab_store(Stuff::Iron, 300);
    assert_eq!(w.step_weighs(), 1., "iron alone is what one is used to");
    w.lab_store(Stuff::Lightstone, 600);
    assert_eq!(w.step_weighs(), 1., "and here one takes off what the other weighs");
    let mut w = lab();
    w.lab_store(Stuff::Lightstone, 600);
    let k = w.step_weighs();
    assert!((gem_core::tuning::aloft::LEAST_STEP..0.75).contains(&k), "{k}");
}

#[test]
fn chains_are_kept_with_the_scene() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.6);
    wait(&mut w, 6.);
    let at = piece(&w, id).unwrap().at;
    let mut w = World::lab_read(&w.lab_text(5, gem_core::scene::Place::Own)).expect("reads back").0;
    wait(&mut w, 3.);
    let l = w.lost.iter().find(|l| l.figure == Figure::Boulder).unwrap();
    assert!((l.at - at).len() < 0.2 && w.chains_asked().len() == 2, "{at:?} {:?}", l.at);
}

#[test]
fn enough_on_it_takes_it_down() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    wait(&mut w, 8.);
    let (high, lift) = { let l = piece(&w, id).unwrap(); let s = l.shard.as_ref().unwrap(); (l.at.2, -s.falls * s.mass) };
    // The lightest thing in the game that is heavier than it pulls, and low enough to lie on it.
    let mut all: Vec<(f32, Figure)> = Figure::ALL.iter().copied().filter(|f| { let p = gem_matter::plan(*f); !p.slots.is_empty() && p.size.1 < 1.1 && p.size.0 < 1.6 && !matches!(f, Figure::Boulder) })
        .map(|f| (World::lab_weighs(f), f)).filter(|f| f.0 > lift * 1.3).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("it pulls {lift:.0}; heavier: {:?}", &all[..all.len().min(8)]);
    let (_, f) = all[0];
    let load = w.lab_piece(f, 8.5, 7.5, high + 0.52);
    let mut low = high;
    for _ in 0..60 * 6 { w.player.lives = 9; w.step(&Input::default()); if let Some(l) = piece(&w, id) { low = low.min(l.at.2); } }
    println!("{f:?}: {high} to {low}, now {:?}, the load at {:?}", piece(&w, id).map(|l| l.at.2), piece(&w, load).map(|l| l.at));
    assert!(low < high - 0.25);
}

#[test]
fn a_chain_in_the_fire_gives() {
    let mut w = lab();
    let id = w.moor(8.5, 7.5, 0.);
    wait(&mut w, 6.);
    let foot = w.lost.iter().find(|l| l.figure == Figure::Mooring).unwrap().at;
    let cold = w.chains_asked()[0];
    for _ in 0..12 { w.lab_light(foot.0, foot.1); wait(&mut w, 3.); }
    println!("asked {cold} cold and {:?} hot, {} chains, the boulder at {:?}", w.chains_asked(), chains(&w), piece(&w, id).map(|l| l.at));
    assert!(w.chains_asked().iter().any(|a| *a > cold * 1.5) || w.chains_asked().len() < 2, "hot iron bears less");
}

/// Nothing in the dungeon asks whether it is this stuff: a crate, a table and a pillar made of it break, are blown about and
/// come to lie, all under the roof.
#[test]
fn whatever_is_made_of_it_breaks_and_lies_under_the_roof() {
    use gem_core::map::ThingKind;
    for (kind, bombs) in [(ThingKind::Crate, 1), (ThingKind::Table, 1), (ThingKind::Pillar, 0), (ThingKind::Pillar, 4)] {
        let mut w = lab();
        (w.player.x, w.player.y) = (3.5, 3.5);
        let i = if kind == ThingKind::Pillar { w.lab_pillar(9.5, 6.5); w.floor.things.iter().rposition(|t| t.kind == kind).unwrap() } else { w.lab_rest(kind, 9.5, 6.5) };
        w.lab_made_of(i, Stuff::Lightstone);
        w.step(&Input::default());
        let mut came = 0;
        if bombs == 0 { w.lab_give(i); }
        for k in 0..bombs { w.lab_bomb(8.7 + 1.6 * (k % 2) as f32, 6.5); came += goes_up(&mut w, 1.5); }
        came += goes_up(&mut w, 25.);
        let roof = |x: f32, y: f32| w.floor.ceil_at(x, y) - w.floor.ground_at(x, y);
        let of: Vec<_> = w.lost.iter().filter(|l| l.shard.as_ref().is_some_and(|s| s.falls < 0.)).collect();
        let loose: Vec<_> = w.grains.iter().filter(|g| g.stuff == Stuff::Lightstone).collect();
        println!("{kind:?}, {bombs} bombs: gone {}, {} pieces {:?}, {} loose, {came} came off", w.floor.things[i].gone, of.len(), of.iter().map(|l| (l.at.2, l.rests)).collect::<Vec<_>>(), loose.len());
        assert!(came > 0, "something came off it");
        for l in &of { let up = l.at.2; assert!(l.rests && up.is_finite() && up < roof(l.at.0, l.at.1) && up > 1., "{kind:?} {:?} up to {up}", l.at); }
        for g in &loose { assert!(g.h.is_finite() && g.h <= roof(g.x, g.y) + 0.05 && (g.mind != Mind::Lie || g.h > 1.), "{kind:?} at {}", g.h); }
        w.audit().unwrap();
    }
}

/// The pieces of a pillar and the stones it held up get into each other as they go opposite ways: each still gets where it goes, and
/// is quiet there.
#[test]
fn what_goes_up_and_what_comes_down_get_past_each_other() {
    use gem_core::map::ThingKind;
    let (mut light, mut heavy, mut rose) = (0, 0, 0);
    for (kind, bombs, x, y) in [(ThingKind::Pillar, 0, 9.5, 6.5), (ThingKind::Pillar, 0, 10.5, 6.5), (ThingKind::Pillar, 0, 8.5, 6.5), (ThingKind::Pillar, 0, 9.5, 5.5), (ThingKind::Pillar, 0, 8.5, 7.5), (ThingKind::Pillar, 0, 10.5, 7.5), (ThingKind::Pillar, 4, 9.5, 5.5), (ThingKind::Pillar, 4, 8.5, 7.5), (ThingKind::Crate, 1, 8.5, 7.5), (ThingKind::Table, 1, 10.5, 6.5)] {
        let mut w = lab();
        (w.player.x, w.player.y) = (3.5, 3.5);
        let i = if kind == ThingKind::Pillar { w.lab_pillar(x, y); w.floor.things.iter().rposition(|t| t.kind == kind).unwrap() } else { w.lab_rest(kind, x, y) };
        w.lab_made_of(i, Stuff::Lightstone);
        w.step(&Input::default());
        if bombs == 0 { w.lab_give(i); }
        for k in 0..bombs { w.lab_bomb(x - 0.8 + 1.6 * (k % 2) as f32, y); wait(&mut w, 1.5); }
        let seen = goes_up(&mut w, 25.);
        // A stone may stay up only on light pieces that pull harder than all that lies on them.
        let borne = |id: u32| w.lost.iter().any(|l| l.shard.as_ref().is_some_and(|s| s.carries(id)));
        for l in &w.lost {
            let Some(s) = &l.shard else { continue };
            let half = (w.floor.ceil_at(l.at.0, l.at.1) - w.floor.ground_at(l.at.0, l.at.1)) * 0.5;
            if s.falls < 0. { light += 1; assert!(l.at.2 > half, "{kind:?} at {x},{y}: a light piece stays at {:?}", l.at); } else { heavy += 1; assert!(l.at.2 < half || borne(l.id), "{kind:?} at {x},{y}: a stone hangs at {:?}", l.at); }
        }
        rose += seen;
        for _ in 0..180 { w.step(&Input::default()); assert!(w.lost.iter().all(|l| l.shard.is_none() || l.rests), "{kind:?} at {x},{y}: something twitches"); }
    }
    assert!(rose > 30 && light > 10 && heavy > 10, "{light} stay up of {rose}, {heavy} down");
}
