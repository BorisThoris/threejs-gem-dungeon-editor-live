//! What a standing fire stands on is a thing of pieces: it is cut, it goes over, and what burnt in it burns where it lies.

use gem_core::map::*;
use gem_core::perches::bed_left;
use gem_core::*;
use gem_matter::Figure;

/// The lab with one of these before the player, who has a sword and looks at it so far up or down.
fn before(kind: ThingKind, on: bool, pitch: f32) -> (World, usize) {
    let mut w = World::lab(5);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone = true; }
    w.player.weapons = vec![Weapon::Sword, Weapon::Pistol];
    let i = w.floor.add_thing(kind, 9.5, 7.5, 0).id;
    (w.floor.things[i].on, w.floor.things[i].face) = (on, std::f32::consts::FRAC_PI_2);
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.face) = (9.5, 8.6, 9.5, 8.6, -std::f32::consts::FRAC_PI_2);
    go(&mut w, pitch, false, false, 0.2);
    w.events.clear();
    (w, i)
}
/// So long, and what was seen: whether there was ever fire on the floor, or a piece with fire on it.
fn go(w: &mut World, pitch: f32, attack: bool, shove: bool, secs: f32) -> (bool, bool) {
    let (mut floor, mut piece) = (false, false);
    for n in 0..(secs * 60.) as u32 {
        w.player.lives = 9;
        w.step(&Input { aim: Some(-std::f32::consts::FRAC_PI_2), pitch, attack: attack && n % 40 < 2, shove: shove && n == 0, ..Input::default() });
        floor |= !w.fires.is_empty();
        piece |= w.lost.iter().any(|l| l.body.skin.iter().any(|s| s.held && s.heat > gem_matter::bank::ALIGHT));
    }
    w.audit().unwrap();
    (floor, piece)
}

#[test]
fn a_blow_goes_through_the_flame_or_cuts_what_bears_it() {
    // At the height of the eyes there is only fire over a brazier.
    let (mut w, i) = before(ThingKind::Brazier, true, 0.);
    go(&mut w, 0., true, false, 3.);
    assert!(w.prop(i).is_none() && w.floor.things[i].on && !w.floor.things[i].gone, "it stands and burns");
    // So do blows past a torch, which hangs as high as they go.
    let (mut w, i) = before(ThingKind::Torch, true, 0.);
    go(&mut w, 0., true, false, 6.);
    assert!(w.prop(i).is_none() && !w.floor.things[i].gone, "it hangs and burns");
    let (mut w, i) = before(ThingKind::Torch, true, -0.12);
    go(&mut w, -0.12, true, false, 30.);
    assert!(w.prop(i).is_some() || w.floor.things[i].gone, "it is cut where it is meant");
    // Whoever looks down at its legs cuts them, and it goes over with its coals.
    let (mut w, i) = before(ThingKind::Brazier, true, -0.65);
    let (floor, _) = go(&mut w, -0.65, true, false, 1.);
    assert!(!floor && w.prop(i).is_some_and(|p| p.body.left < p.body.skin.len() as u32), "it has lost some of it at the first blow, and stands");
    let (floor, piece) = go(&mut w, -0.65, true, false, 30.);
    assert!(floor && piece && w.floor.things[i].gone, "floor {floor}, a burning piece {piece}, gone {}", w.floor.things[i].gone);
}

#[test]
fn what_is_knocked_off_or_over_lies_there_and_burns_out() {
    for kind in [ThingKind::Brazier, ThingKind::Torch] {
        let (mut w, i) = before(kind, true, 0.);
        let (floor, piece) = go(&mut w, 0., false, true, 2.);
        assert!(w.floor.things[i].gone && floor && piece, "{kind:?}: floor {floor}, a burning piece {piece}");
        let f = if kind == ThingKind::Torch { Figure::Torch } else { Figure::Brazier };
        assert!(w.lost.iter().any(|l| l.figure == f), "{kind:?}: it is there to be seen");
        go(&mut w, 0., false, false, 40.);
        assert!(w.fires.is_empty() && !w.lost.iter().any(|l| l.body.hot > 0), "{kind:?}: it has burnt out");
    }
}

#[test]
fn one_that_is_cold_breaks_like_anything_else_and_sets_nothing_alight() {
    let (mut w, i) = before(ThingKind::Brazier, false, -0.65);
    let (floor, piece) = go(&mut w, -0.65, true, false, 4.);
    let p = w.prop(i).expect("it was struck");
    assert!(!floor && !piece && bed_left(Figure::Brazier, &p.body) > 0.5 && !p.body.skin.iter().any(|s| s.held && s.stuff == gem_matter::Stuff::Ember && s.glow > 0), "its coals are black");
}
