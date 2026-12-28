use gem_core::doors::hang_at;
use gem_core::map::{Biome, Floor, OPAQUE};
use gem_core::tuning::wall_pose::SKIN;
use gem_core::{Input, Mode, World};
use gem_matter::{Figure, Part, V, Zone, plan};

fn grains(figure: Figure, parts: &[Part], foot: f32) -> impl Iterator<Item = (usize, V, f32)> + '_ {
    let p = plan(figure);
    p.slots.iter().enumerate().map(move |(i, slot)| {
        let part = &parts[slot.part as usize];
        let scale = part.turn.0.len().max(part.turn.1.len()).max(part.turn.2.len());
        (i, part.put(slot.at) + V(0., 0., foot), p.grain * slot.big * scale * SKIN)
    })
}

fn shield_meets(floor: &Floor, parts: &[Part], low: f32, high: f32, foot: f32) -> bool {
    grains(Figure::Shield, parts, foot).any(|(_, at, r)| {
        at.0 + r > low && at.0 - r < high && floor.body_shut(at, r)
    })
}

#[test]
fn a_sliding_leaf_meets_the_raised_shield_before_the_guard() {
    const FROM: f32 = 0.6;
    const NEXT: f32 = FROM + 6. * gem_core::tuning::DT;
    let mut setup = World::lab(5);
    setup.floor.rooms[0].biome = Biome::Ember;
    setup.lab_leaf(9., 7.);
    setup.floor.doors[0].barred = false;
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    let door = &mut w.floor.doors[0];
    let (cx, cy) = door.center();
    door.open = FROM;
    for (x, y) in door.tiles() {
        w.floor.flags[(y * w.floor.w + x) as usize] &= !OPAQUE;
    }
    (w.player.x, w.player.y, w.player.px, w.player.py) = (cx + 1.1, cy, cx + 1.1, cy);

    let mut parts = vec![];
    let figure = hang_at(&w.floor, &w.floor.doors[0], FROM, &mut parts);
    // The slide preserves this cross-track interval at every angle.
    let (left, right) = grains(figure, &parts, 0.).fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), (_, at, r)| {
        (lo.min(at.0 - r), hi.max(at.0 + r))
    });
    let mut next = w.floor.clone();
    next.doors[0].open = NEXT;

    let (x, y) = (cx - 3., cy + 2.);
    let id = w.lab_guard(x, y, false);
    w.lab_shield(Some(id));
    w.mobs[0].set(Mode::Idle);
    (w.mobs[0].since, w.mobs[0].stuck) = (1., 9.);
    w.mobs[0].strip(&[Zone::Held]);
    let mut spare = Default::default();
    let mut shield = vec![];
    let face_and_position = [-0.5, -0.25, 0., 0.25, 0.5].into_iter().find_map(|face| {
        let guard = &mut w.mobs[0];
        (guard.x, guard.y, guard.px, guard.py, guard.face) = (x, y, x, y, face);
        guard.stand(1., &mut parts, &mut spare);
        let front = grains(guard.figure(), &parts, 0.)
            .filter(|(i, _, _)| guard.body.skin[*i].held)
            .map(|(_, at, r)| at.0 + r)
            .fold(f32::NEG_INFINITY, f32::max);
        // Fit the raised arm and the boards independently. The whole guard stays behind the track.
        let x = x + left - front - 0.025;
        (0..60).find_map(|k| {
            let y = cy + 1.25 + 0.03 * k as f32;
            (w.mobs[0].x, w.mobs[0].y, w.mobs[0].px, w.mobs[0].py) = (x, y, x, y);
            w.mobs[0].stand_shield(&w, 1., &mut shield, &mut spare);
            let foot = w.floor.ground_at(x, y);
            (shield_meets(&next, &shield, left, right, foot) && !shield_meets(&w.floor, &shield, left, right, foot))
                .then_some((x, y))
        })
    });
    let (x, y) = face_and_position.expect("a raised shield reaches the next pose of the leaf with the guard clear");
    assert!((x - cx).hypot(y - cy) > 1.2, "the guard cannot trigger the opener");
    assert!((w.player.x - cx).hypot(w.player.y - cy) < 1.3, "the player triggers the opener independently");
    let guard = &w.mobs[0];
    guard.stand_in(&w, 1., &mut parts, &mut spare);
    assert!(grains(guard.figure(), &parts, 0.).filter(|(i, _, _)| guard.body.skin[*i].held)
        .all(|(_, at, r)| at.0 + r < left), "the raised guard's entire silhouette is outside the slide");

    let mut clear = w.clone();
    clear.mobs[0].shield = None;
    clear.step(&Input::default());
    assert_eq!(clear.floor.doors[0].open, NEXT, "the same guard clears the slide without the shield");
    w.step(&Input::default());
    let stopped = w.floor.doors[0].open;
    assert!((FROM..NEXT).contains(&stopped), "the leaf passed the shield, open {stopped}");
    assert_eq!((w.mobs[0].x, w.mobs[0].y, w.mobs[0].t), (x, y, 0.), "the guard kept its pose");

    w.mobs[0].shield = None;
    for _ in 0..12 { w.step(&Input::default()); }
    assert_eq!(w.floor.doors[0].open, 1., "the leaf finishes opening after the shield moves away");
}
