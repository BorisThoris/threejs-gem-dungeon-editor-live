//! What soaking, drying and freezing do to whatever stands about, with no question asked of what it is.

use gem_core::map::{MobKind, ThingKind};
use gem_core::soaking::Deed;
use gem_core::*;
use gem_matter::Stuff;

const AT: (f32, f32) = (9.5, 7.5);
fn room(k: ThingKind) -> World { let mut w = World::lab(5); w.mobs.clear(); w.floor.add_thing(k, AT.0, AT.1, 0); (w.player.x, w.player.y) = (AT.0 - 1.2, AT.1); w.player.face = 0.; w }
fn go(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn does(w: &mut World, deeds: &[Deed]) { for d in deeds { assert!(w.lab_damp(*d, AT.0, AT.1, 0.7, 9.) == 1); } }
fn body(w: &World) -> &ether::Body { &w.props.iter().find(|p| (w.floor.things[p.thing].x, w.floor.things[p.thing].y) == AT).expect("it stands").body }
/// The share of it that one blow of the sword takes.
fn blow(k: ThingKind, deeds: &[Deed]) -> f32 {
    let mut w = room(k);
    does(&mut w, deeds);
    let was = w.props.first().map_or(0, |p| p.body.left);
    let i = w.floor.things.len() - 1;
    w.step(&Input { aim: Some(0.), attack: true, ..Default::default() });
    go(&mut w, 0.6);
    let b = &w.props.iter().find(|p| p.thing == i);
    b.map_or(1., |p| { let n = p.body.skin.len() as f32; ((if was == 0 { n } else { was as f32 }) - p.body.left as f32) / n })
}

#[test]
fn wet_wood_takes_a_blow_better_and_dry_wood_worse_and_frozen_stone_splits() {
    let soak = Deed::Soak(Stuff::Water);
    let table = |k| [blow(k, &[]), blow(k, &[soak]), blow(k, &[Deed::Dry]), blow(k, &[Deed::Freeze]), blow(k, &[soak, Deed::Freeze])];
    let (barrel, statue) = (table(ThingKind::Barrel), table(ThingKind::Statue));
    println!("share a blow takes, as it is, soaked, dry, frozen, frozen wet: barrel {barrel:.3?} statue {statue:.3?}");
    assert!(barrel[1] < barrel[0] && barrel[2] > barrel[0] * 1.2 && barrel[4] > barrel[3], "{barrel:?}");
    assert!(statue[4] > statue[0] * 2. && statue[4] > statue[3] * 2., "{statue:?}");
}
#[test]
fn a_wet_barrel_does_not_take_fire_and_one_full_of_oil_does() {
    // The seconds until half of it is gone, 20 at the most.
    let half = |deeds: &[Deed]| {
        let mut w = room(ThingKind::Crate);
        does(&mut w, deeds);
        w.lab_light(AT.0, AT.1);
        let i = w.floor.things.len() - 1;
        // Nothing is kept for one that nobody has touched: it is whole until it burns.
        (0..200).find(|_| { go(&mut w, 0.1); w.floor.things[i].gone || w.props.iter().any(|p| p.thing == i && p.body.left * 2 < p.body.skin.len() as u32) }).map_or(20., |n| n as f32 * 0.1)
    };
    let (dry, plain, wet, oil) = (half(&[Deed::Dry]), half(&[]), half(&[Deed::Soak(Stuff::Water)]), half(&[Deed::Soak(Stuff::Oil)]));
    println!("burnt away by half after: dry {dry:.1} s, plain {plain:.1} s, wet {wet:.1} s, oil {oil:.1} s");
    assert!(wet > plain * 2. && dry < plain && oil < plain, "dry {dry} plain {plain} wet {wet} oil {oil}");
}
#[test]
fn it_dries_from_where_it_is_wet_and_then_nothing_is_kept() {
    let mut w = room(ThingKind::Crate);
    w.lab_damp(Deed::Soak(Stuff::Water), AT.0, AT.1, 0.7, 0.3);
    let wet = body(&w).dampness()[0];
    assert!(wet > 0.1 && wet < 0.7, "only its foot stood in it: {wet}");
    go(&mut w, 5.);
    assert!(body(&w).dampens());
    go(&mut w, 90.);
    assert!(!body(&w).damped(), "{:?}", body(&w).dampness());
}
#[test]
fn a_door_is_struck_by_the_same_law() {
    let left = |deeds: &[Deed]| {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_leaf(AT.0, AT.1);
        (w.player.x, w.player.y) = (AT.0 - 1.2, AT.1);
        for d in deeds { assert!(w.lab_damp(*d, AT.0, AT.1 + 0.5, 0.7, 9.) == 1); }
        for _ in 0..2 { w.step(&Input { aim: Some(0.), attack: true, ..Default::default() }); go(&mut w, 0.9); }
        w.building.leaves.first().map_or(0., |l| l.body.left as f32 / l.body.skin.len() as f32)
    };
    let soak = Deed::Soak(Stuff::Water);
    let (plain, wet, dry, both) = (left(&[]), left(&[soak]), left(&[Deed::Dry]), left(&[soak, Deed::Freeze]));
    println!("left of a door after two blows: plain {plain:.3} wet {wet:.3} dry {dry:.3} frozen wet {both:.3}");
    assert!(plain < 1. && wet > plain && dry < plain && both < plain, "plain {plain} wet {wet} dry {dry} frozen wet {both}");
}
#[test]
fn a_piece_of_a_wet_thing_is_wet() {
    let mut w = room(ThingKind::Statue);
    does(&mut w, &[Deed::Soak(Stuff::Water), Deed::Freeze]);
    for _ in 0..12 { w.step(&Input { aim: Some(0.), attack: true, ..Default::default() }); go(&mut w, 0.6); }
    let damp = w.lost.iter().filter(|l| l.shard.is_some()).map(|l| l.body.damped()).collect::<Vec<_>>();
    assert!(!damp.is_empty() && damp.iter().all(|d| *d), "{damp:?}");
}
#[test]
fn what_nobody_touched_keeps_nothing() {
    let mut w = room(ThingKind::Crate);
    w.lab_guard(6.5, 10.5, true);
    go(&mut w, 3.);
    assert!(w.mobs.iter().all(|m| !m.body.damped()) && w.props.iter().all(|p| !p.body.damped()));
}
#[test]
fn a_scene_keeps_how_damp_things_are() {
    let mut w = World::lab_at(5, scene::Place::Own);
    w.mobs.clear();
    w.lab_beast(map::MobKind::Bonehand, AT.0, AT.1);
    does(&mut w, &[Deed::Soak(Stuff::Blood), Deed::Freeze]);
    let text = w.lab_text(5, scene::Place::Own);
    let (new, seed, at) = World::lab_read(&text).expect("it reads what it wrote");
    assert_eq!(new.lab_text(seed, at), text);
    assert!(new.mobs[0].body.dampness()[0] > 0.5);
}
/// One drawn on a sheet is made of the same stuffs, and nobody had to say so.
#[test]
fn a_creature_from_a_sheet_is_soaked_and_split_like_any_other() {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(MobKind::Wick, AT.0, AT.1);
    for d in [Deed::Soak(Stuff::Water), Deed::Freeze] { assert!(w.lab_damp(d, AT.0, AT.1, 0.7, 9.) == 1); }
    let [wet, _, cold] = w.dampness_at(AT.0, AT.1);
    assert!(wet > 0.2 && cold > 0.4, "wet {wet} cold {cold}");
    go(&mut w, 1.);
}
