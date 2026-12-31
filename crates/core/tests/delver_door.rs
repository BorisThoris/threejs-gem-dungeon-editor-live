//! The delver and a moving leaf make room for what is really there.

use gem_core::doors::{hang_at, placement};
use gem_core::map::{Biome, OPAQUE, SOLID, Tile};
use gem_core::nav::{FAR, Field};
use gem_core::state::Mode;
use gem_core::tuning::{PLAYER_R, traversal::FOLD};
use gem_core::{Input, World};
use gem_matter::plan;

fn leaf(biome: Biome, open: f32) -> World {
    let mut setup = World::lab(5);
    setup.floor.rooms[0].biome = biome;
    setup.lab_leaf(9., 7.);
    setup.floor.doors[0].barred = false;
    let mut w = World::lab_on(setup.floor);
    w.mobs.clear();
    w.floor.doors[0].open = open;
    if open > 0.5 {
        for (x, y) in w.floor.doors[0].tiles() {
            w.floor.flags[(y * w.floor.w + x) as usize] &= !OPAQUE;
        }
    }
    w
}

fn puts_delver(w: &mut World, x: f32, y: f32) {
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.vx, p.vy, p.stood) = (x, y, x, y, 0., 0., (x, y));
}

fn steps(w: &mut World, input: &Input, ticks: usize) {
    for _ in 0..ticks { w.step(input); }
}

/// With fewer buttons Use bars a door, and only one that is looked at, where Use has nothing else to do.
#[test]
fn use_may_bar_the_door_that_is_looked_at() {
    let mut w = leaf(Biome::Timber, 0.);
    for t in &mut w.floor.things { t.gone = true; }
    let (cx, cy) = w.floor.doors[0].center();
    puts_delver(&mut w, cx + 1.2, cy);
    w.player.kits = 1;
    let west = Input { aim: Some(std::f32::consts::PI), ..Input::default() };
    steps(&mut w, &west, 4);
    assert_eq!(w.bars_ahead().map(|q| (q.x, q.y, q.ok)), Some((cx, cy, true)), "beside {:?}", w.prompt);
    let mut away = w.clone();
    steps(&mut away, &Input { aim: Some(0.), ..Input::default() }, 4);
    assert!(away.bars_ahead().is_none(), "it is behind one's back");
    let mut none = w.clone();
    none.player.kits = 0;
    assert!(none.bars_ahead().is_none(), "there are no planks");
    steps(&mut w, &Input { bar: true, ..west }, 1);
    assert!(w.floor.doors[0].barred, "the planks go across the door that was named");
    steps(&mut w, &west, 1);
    assert!(w.prompt.is_some() && w.bars_ahead().is_none(), "now Use takes them down");
}

/// Somebody has run through a doorway, turns round and presses Bar, once or, in a fright, twice.
#[test]
fn a_door_can_be_barred_from_a_few_steps_off_and_a_second_press_leaves_it_so() {
    for far in [0.9, 1.5, 2.2, 2.9] {
        let mut w = leaf(Biome::Timber, 0.);
        for t in &mut w.floor.things { t.gone = true; }
        let (cx, cy) = w.floor.doors[0].center();
        puts_delver(&mut w, cx + far, cy);
        w.player.kits = 2;
        let bar = Input { aim: Some(std::f32::consts::PI), bar: true, ..Input::default() };
        steps(&mut w, &bar, 1);
        assert!(w.floor.doors[0].barred && w.player.kits == 1, "from {far} tiles: {}", w.notice);
        steps(&mut w, &bar, 1);
        assert!(w.floor.doors[0].barred && w.player.kits == 1, "a second press takes nothing down");
        puts_delver(&mut w, cx + 1.2, cy);
        steps(&mut w, &Input { use_: true, bar: false, ..bar }, 1);
        assert!(!w.floor.doors[0].barred && w.player.kits == 2, "Use does");
    }
}

/// Who runs through one doorway with another close ahead bars the one they have just left, and not their own way out.
#[test]
fn planks_go_up_behind_whoever_runs_on_and_not_ahead_of_them() {
    let mut floor = leaf(Biome::Timber, 0.).floor;
    let mut ahead = floor.doors[0].clone();
    ahead.x += 2;
    floor.doors.push(ahead);
    let mut w = World::lab_on(floor);
    w.mobs.clear();
    for t in &mut w.floor.things { t.gone = true; }
    let (cx, cy) = w.floor.doors[0].center();
    puts_delver(&mut w, cx + 0.8, cy);
    w.player.kits = 2;
    steps(&mut w, &Input { aim: Some(0.), bar: true, ..Input::default() }, 1);
    assert!(w.floor.doors[0].barred && !w.floor.doors.last().unwrap().barred, "{}", w.notice);
}

/// From further off it is the door that is looked at, and none behind a wall or behind one's back.
#[test]
fn a_door_that_is_far_off_and_not_looked_at_is_not_barred() {
    let mut w = leaf(Biome::Timber, 0.);
    for t in &mut w.floor.things { t.gone = true; }
    let (cx, cy) = w.floor.doors[0].center();
    puts_delver(&mut w, cx + 2.5, cy);
    w.player.kits = 1;
    steps(&mut w, &Input { aim: Some(0.), bar: true, ..Input::default() }, 1);
    assert!(!w.floor.doors[0].barred && w.player.kits == 1);
}

#[test]
fn the_open_leaf_blocks_a_lane_outside_its_doorway_tiles() {
    let mut w = leaf(Biome::Timber, 1.);
    w.floor.doors[0].locked = true;
    let (panel, _) = placement(&w.floor, &w.floor.doors[0], 1.);
    assert!(w.floor.door_at[w.floor.idx(panel.0, panel.1)] < 0, "this lane crosses the leaf outside the doorway");
    puts_delver(&mut w, panel.0, panel.1 + 0.9);
    let north = Input { my: -1., ..Input::default() };

    let mut clear = w.clone();
    clear.floor.doors[0].open = 0.;
    steps(&mut clear, &north, 30);
    assert!(clear.player.y < panel.1 - 0.55, "the clear lane crosses the panel's path, at {}", clear.player.y);

    steps(&mut w, &north, 30);
    assert!((panel.1 + 0.15..panel.1 + 0.65).contains(&w.player.y), "the delver walks up to the open leaf, at {}", w.player.y);
}

#[test]
fn a_leaf_opens_the_rest_of_the_way_when_the_delver_steps_clear() {
    let mut w = leaf(Biome::Timber, 0.1);
    let (panel, _) = placement(&w.floor, &w.floor.doors[0], 0.52);
    let (cx, cy) = w.floor.doors[0].center();
    assert!((panel.0 - cx).hypot(panel.1 - cy) < 1.3, "the delver still asks the leaf to open");
    puts_delver(&mut w, panel.0, panel.1);

    steps(&mut w, &Input::default(), 24);
    let held = w.floor.doors[0].open;
    assert!((0.11..0.52).contains(&held), "the leaf moves toward the delver and holds, open {held}");

    puts_delver(&mut w, cx + 1., cy);
    steps(&mut w, &Input::default(), 24);
    assert_eq!(w.floor.doors[0].open, 1., "the leaf continues opening after the delver clears its path");
}

#[test]
fn the_delver_can_crouch_under_a_lifting_leaf_that_stops_them_standing() {
    let mut w = leaf(Biome::Cistern, 0.);
    let (cx, cy) = w.floor.doors[0].center();
    let lift = placement(&w.floor, &w.floor.doors[0], 1.).0.2;
    let head = w.player.headroom();
    let aperture = (head - FOLD * 0.5) / lift;
    puts_delver(&mut w, cx - 1., cy);

    let mut parts = vec![];
    let figure = hang_at(&w.floor, &w.floor.doors[0], aperture, &mut parts);
    let face = plan(figure).slots.iter().map(|s| parts[s.part as usize].put(s.at))
        .filter(|s| (s.1 - cy).abs() < 0.12 && s.2 < head).map(|s| s.0).fold(f32::MAX, f32::min);
    assert!(face.is_finite(), "the leaf has grains in this standing lane");

    let crosses = |w: &mut World, low| {
        // Present the same aperture to each movement step. Locking a door also blocks its tiles.
        for n in 0..50 {
            w.floor.doors[0].open = aperture;
            w.step(&Input { mx: 1., low: low && n == 0, ..Input::default() });
        }
    };
    let mut standing = w.clone();
    crosses(&mut standing, false);
    let contact = face - PLAYER_R;
    assert!((standing.player.x - contact).abs() < 0.12, "the standing delver stopped at {}, contact near {contact}", standing.player.x);

    crosses(&mut w, true);
    assert!(w.player.x > cx + 0.5, "the lowered delver gets all the way through, at {}", w.player.x);
}

#[test]
fn the_delver_can_walk_straight_through_a_door_from_either_side() {
    for approach in [-1., 1.] {
        let mut w = leaf(Biome::Timber, 0.);
        let (cx, cy) = w.floor.doors[0].center();
        puts_delver(&mut w, cx - approach * 2.4, cy);
        let walks = Input { mx: approach, ..Input::default() };
        let mut widest = 0f32;
        for _ in 0..72 {
            w.step(&walks);
            widest = widest.max(w.floor.doors[0].open);
            if (w.player.x - cx) * approach > 0.75 { break; }
        }
        assert!(widest > 0.5, "approach {approach}: the leaf only opened {widest}");
        assert!((w.player.x - cx) * approach > 0.75, "approach {approach}: the delver stopped at {}, opening {widest}", w.player.x);
    }
}

/// A door out of a room, and beyond it a passage two tiles wide that turns south right away: it has just the room that the leaf takes.
fn bend(goes: f32) -> gem_core::map::Floor {
    let mut floor = leaf(Biome::Timber, 0.).floor;
    let (cx, cy) = floor.doors[0].center();
    floor.things.clear();
    for y in 2..12 { for x in 2..17 {
        let (out, south) = ((x as f32 + 0.5 - cx) * goes, y as f32 + 0.5 - cy);
        let open = out < -0.5 || out < 0.5 && south.abs() < 1. || out > 0.5 && out < 2.5 && south > -1.;
        let i = (y * floor.w + x) as usize;
        (floor.tiles[i], floor.room_at[i], floor.flags[i]) = if open { (Tile::Floor, 0, 0) } else { (Tile::Wall, -1, SOLID | OPAQUE) };
    } }
    floor
}
/// Through the doorway, and south as soon as they are behind it. Tells whether they got there.
fn goes_round(w: &mut World, goes: f32) -> bool {
    let (cx, cy) = w.floor.doors[0].center();
    for _ in 0..240 {
        let through = (w.player.x - cx) * goes > 1.5;
        w.step(&if through { Input { my: 1., ..Input::default() } } else { Input { mx: goes, ..Input::default() } });
    }
    w.player.y > cy + 1.6 && (w.player.x - cx) * goes > 0.5
}
fn told(w: &World) -> String { format!("they are at {}, {}, the leaf {} open", w.player.x, w.player.y, w.floor.doors[0].open) }
#[test]
fn a_door_leaves_the_way_round_the_corner_behind_it_open() {
    for goes in [-1., 1.] {
        let mut w = World::lab_on(bend(goes));
        let (cx, cy) = w.floor.doors[0].center();
        w.mobs.clear();
        puts_delver(&mut w, cx - goes * 2.4, cy);
        assert!(goes_round(&mut w, goes), "towards {goes}: {}", told(&w));
    }
}
/// A crate at the end of the leaf is no wall: in an open room they walk round both, and the leaf stands open like any other.
#[test]
fn a_leaf_with_a_crate_at_its_end_stands_open_in_a_room() {
    for goes in [-1., 1.] {
        let mut floor = leaf(Biome::Timber, 0.).floor;
        let (cx, cy) = floor.doors[0].center();
        for x in [cx - 3., cx + 3.] { let i = floor.idx(x, cy + 1.5); floor.flags[i] |= SOLID; }
        let mut w = World::lab_on(floor);
        w.mobs.clear();
        puts_delver(&mut w, cx - goes * 0.8, cy);
        steps(&mut w, &Input::default(), 40);
        assert_eq!(w.floor.doors[0].open, 1., "towards {goes}");
    }
}
/// With something right behind them they cannot step back from a leaf that opens towards them, and it would hold them there.
#[test]
fn a_door_opens_away_from_whoever_cannot_step_back() {
    for goes in [-1., 1.] {
        let mut floor = bend(goes);
        let (cx, cy) = floor.doors[0].center();
        let i = floor.idx(cx - goes * 3., cy + 0.5);
        (floor.tiles[i], floor.room_at[i], floor.flags[i]) = (Tile::Wall, -1, SOLID | OPAQUE);
        let mut w = World::lab_on(floor);
        w.mobs.clear();
        puts_delver(&mut w, cx - goes * 1.6, cy + 0.5);
        assert!(goes_round(&mut w, goes), "towards {goes}: {}", told(&w));
    }
}
/// Both hands of it would shut off a corner. Whoever stops behind it for a while is not shut in when it closes either.
#[test]
fn a_door_between_two_corners_lets_them_round_both() {
    for goes in [-1., 1.] {
        let (mut floor, other) = (bend(goes), bend(-goes));
        let (cx, cy) = floor.doors[0].center();
        for y in 2..12 { for x in 2..17 { if (x as f32 + 0.5 - cx) * goes < -0.5 {
            let i = (y * floor.w + x) as usize;
            (floor.tiles[i], floor.room_at[i], floor.flags[i]) = (other.tiles[i], other.room_at[i], other.flags[i]);
        } } }
        let mut w = World::lab_on(floor);
        w.mobs.clear();
        puts_delver(&mut w, cx - goes * 1.6, cy + 2.);
        steps(&mut w, &Input { my: -1., ..Input::default() }, 40);
        for _ in 0..240 {
            if (w.player.x - cx) * goes > 1.9 { break; }
            w.step(&Input { mx: goes, ..Input::default() });
        }
        steps(&mut w, &Input::default(), 120);
        assert!(goes_round(&mut w, goes), "towards {goes}: {}", told(&w));
    }
}
/// The latch of a kicked leaf is gone and it never shuts again, so it has to lie where it is in nobody's way.
#[test]
fn a_kicked_leaf_leaves_the_corner_behind_it_open() {
    for goes in [-1f32, 1.] {
        let mut w = World::lab_on(bend(goes));
        let (cx, cy) = w.floor.doors[0].center();
        let aim = Some(if goes > 0. { 0. } else { std::f32::consts::PI });
        w.mobs.clear();
        puts_delver(&mut w, cx - goes * 2., cy - 0.5);
        for n in 0..60 { w.step(&Input { aim, kick: n == 0, ..Input::default() }); }
        assert!(w.floor.doors[0].broken && w.building.leaves.iter().any(|l| l.door == 0), "towards {goes}: the kick has not opened it on its hinges");
        let d = &w.floor.doors[0];
        assert!((placement(&w.floor, d, 0.5).0.0 - cx) * goes > 0., "towards {goes}: the leaf comes back at the kicker");
        assert!(goes_round(&mut w, goes), "towards {goes}: {}", told(&w));
    }
}

/// Half a tile from the pin the shoulder brushes the open leaf by a hair. It holds nobody.
#[test]
fn a_delver_walks_past_an_open_leaf_on_the_side_of_its_pin() {
    for approach in [-1., 1.] {
        let mut w = leaf(Biome::Timber, 1.);
        let (cx, cy) = w.floor.doors[0].center();
        puts_delver(&mut w, cx - approach * 2.4, cy + 0.5);
        steps(&mut w, &Input { mx: approach, ..Input::default() }, 90);
        assert!((w.player.x - cx) * approach > 0.75, "approach {approach}: the delver stopped at {}, {}", w.player.x, w.player.y);
    }
}

/// An open leaf ends in the middle of a tile, and what leads anybody about the floor knows only of tiles. Nobody hangs on its end.
#[test]
fn a_delver_who_comes_up_against_the_end_of_an_open_leaf_gets_round_it() {
    let w = leaf(Biome::Timber, 1.);
    let (panel, _) = placement(&w.floor, &w.floor.doors[0], 1.);
    let cx = w.floor.doors[0].center().0;
    let (out, end) = ((panel.0 - cx).signum(), 2. * panel.0 - cx);
    // Straight at it a little inside its end, and slantwise with the corner in the way of both axes.
    for (inside, off, mx, my) in [(0., 0.6, 0., -1.), (0.06, 0.41, 0.76, -0.65)] {
        let mut w = w.clone();
        puts_delver(&mut w, end - out * inside, panel.1 + off);
        steps(&mut w, &Input { mx: out * mx, my, ..Input::default() }, 90);
        assert!(w.player.y < panel.1 - 0.4, "towards {mx}, {my}: the delver hangs at {}, {}, and the leaf ends at {end}, {}", w.player.x, w.player.y, panel.1);
    }
}

/// A way goes round the end of a leaf, and through its place only where nothing else leads on: whoever goes by it is not led flat
/// against the boards.
#[test]
fn a_way_leads_round_an_open_leaf_and_not_through_it() {
    let mut w = leaf(Biome::Timber, 1.);
    w.floor.doors[0].locked = true;
    let (panel, _) = placement(&w.floor, &w.floor.doors[0], 1.);
    let (cx, out) = (w.floor.doors[0].center().0, (panel.0 - w.floor.doors[0].center().0).signum());
    let (from, to) = ((panel.0, panel.1 - 0.5), (panel.0, panel.1 + 0.5));
    let mut shut: Vec<bool> = w.floor.flags.iter().map(|f| f & SOLID != 0).collect();
    // The wall that the leaf hangs on.
    shut[w.floor.idx(cx, to.1)] = true;
    let mut way = Field::new(&w.floor);
    way.flood(to.0, to.1, &shut, FAR - 1);
    puts_delver(&mut w, from.0, from.1);
    for _ in 0..240 {
        let at = way.step(w.player.x, w.player.y, false).unwrap_or(to);
        let (dx, dy) = (at.0 - w.player.x, at.1 - w.player.y);
        let far = dx.hypot(dy).max(0.01);
        w.step(&Input { mx: dx / far, my: dy / far, ..Input::default() });
    }
    assert!((w.player.x - to.0).hypot(w.player.y - to.1) < 0.3, "the delver is at {}, {} and not at {to:?}", w.player.x, w.player.y);

    // Shut in on every other side the way still leads on, for the leaf does not stand open for ever.
    for (x, y) in [(panel.0 + out, from.1), (cx, from.1), (from.0, from.1 - 1.)] { shut[w.floor.idx(x, y)] = true; }
    way.flood(to.0, to.1, &shut, FAR - 1);
    assert_eq!(way.step(from.0, from.1, false), Some(to), "the way ends at the leaf");
}

#[test]
fn a_delver_left_inside_an_open_leaf_can_step_out_but_cannot_walk_back_in() {
    let mut w = leaf(Biome::Timber, 1.);
    w.floor.doors[0].locked = true;
    let (panel, _) = placement(&w.floor, &w.floor.doors[0], 1.);
    // A delver placed by the older movement rules can already be in the wood.
    puts_delver(&mut w, panel.0, panel.1 + 0.04);

    steps(&mut w, &Input { my: 1., ..Input::default() }, 15);
    assert!(w.player.y > panel.1 + 0.7, "the delver can leave the overlap, at {}", w.player.y);

    steps(&mut w, &Input { my: -1., ..Input::default() }, 30);
    assert!((panel.1 + 0.15..panel.1 + 0.65).contains(&w.player.y), "the leaf stops the delver from reentering it, at {}", w.player.y);
}

#[test]
fn the_delver_cannot_stand_up_into_a_raised_leaf() {
    let mut w = leaf(Biome::Cistern, 0.);
    let (cx, cy) = w.floor.doors[0].center();
    let lift = placement(&w.floor, &w.floor.doors[0], 1.).0.2;
    let standing = w.player.headroom();
    let aperture = (standing - FOLD * 0.5) / lift;
    w.player.motion.low = true;
    w.player.motion.bend = 1.;
    puts_delver(&mut w, cx, cy);
    for n in 0..15 {
        w.floor.doors[0].open = aperture;
        w.step(&Input { low: n == 0, ..Input::default() });
    }
    assert!(!w.player.motion.low, "the delver asked to stand");
    assert!(w.player.headroom() < standing - FOLD * 0.5, "the leaf keeps the delver low, headroom {}", w.player.headroom());

    for _ in 0..30 {
        w.floor.doors[0].open = aperture;
        w.step(&Input { mx: 1., ..Input::default() });
    }
    assert!(w.player.x > cx + 0.7 && w.player.headroom() > standing - 0.02, "the delver stands after walking clear");
}

#[test]
fn a_guest_can_hold_a_leaf_the_host_is_opening() {
    let mut w = leaf(Biome::Timber, 0.1);
    let (panel, _) = placement(&w.floor, &w.floor.doors[0], 0.52);
    let (cx, cy) = w.floor.doors[0].center();
    assert_eq!(w.joins(gem_core::Delver::ALL[1]), Some(1));
    puts_delver(&mut w, cx + 0.5, cy);
    w.by(1, |w| puts_delver(w, panel.0, panel.1));
    for _ in 0..24 { w.step_party(&[Input::default(); 2]); }
    let held = w.floor.doors[0].open;
    assert!((0.11..0.52).contains(&held), "the guest holds the leaf, open {held}");

    w.by(1, |w| puts_delver(w, cx - 3., cy + 2.));
    for _ in 0..24 { w.step_party(&[Input::default(); 2]); }
    assert_eq!(w.floor.doors[0].open, 1., "the host can open the door once the guest is clear");
}

#[test]
fn the_drawn_delver_finishes_the_step_before_a_nearby_leaf_moves() {
    let mut w = leaf(Biome::Timber, 0.3);
    let (cx, cy) = w.floor.doors[0].center();
    let start = (cx + 0.95, cy);
    puts_delver(&mut w, start.0, start.1);
    let before = w.floor.doors[0].open;
    w.step(&Input { my: 1., ..Input::default() });
    let end = (w.player.x, w.player.y);
    let after = w.floor.doors[0].open;
    assert!(end.1 > start.1 && after > before);

    let quarter = w.drawn_delver_xy(0, 0.25);
    assert!(start.1 < quarter.1 && quarter.1 < end.1);
    assert_eq!(w.drawn_door_open(0, 0.25), before);
    assert_eq!(w.drawn_delver_xy(0, 0.75), end);
    let opening = w.drawn_door_open(0, 0.75);
    assert!(before < opening && opening < after);
}

/// A leaf that opened onto whoever pushed it would stop against them, and they would be shut in.
#[test]
fn a_leaf_opens_away_from_a_delver_who_stands_against_it() {
    for side in [-1., 1.] {
        let mut w = leaf(Biome::Timber, 0.);
        let (cx, cy) = w.floor.doors[0].center();
        puts_delver(&mut w, cx + side * 0.8, cy);
        for _ in 0..90 { w.step(&Input { mx: -side, ..Input::default() }); }
        assert!((w.player.x - cx) * side < -0.7, "from side {side} they stop at {} by the doorway at {cx}, open {}", w.player.x, w.floor.doors[0].open);
    }
}

#[test]
fn a_door_that_a_creature_opens_goes_into_its_room() {
    for side in [-1f32, 1.] {
        let mut floor = leaf(Biome::Timber, 0.).floor;
        let (cx, cy) = floor.doors[0].center();
        // The doorway is in the wall of a room that is only on that side of it.
        (floor.rooms[0].x, floor.rooms[0].w) = if side < 0. { (2, 7) } else { (10, 7) };
        let mut w = World::lab_on(floor);
        w.mobs.clear();
        puts_delver(&mut w, cx - side * 5., cy + 3.);
        let id = w.lab_guard(cx - side, cy, false);
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        m.set(Mode::Stagger);
        m.timer = 0.4;
        steps(&mut w, &Input::default(), 3);
        let d = &w.floor.doors[0];
        assert!(d.open > 0. && (placement(&w.floor, d, 1.).0.0 - cx) * side > 0., "side {side}: the leaf goes out of the room, open {}", d.open);
    }
}

/// What stands out from the face of a leaf that slides or lifts away catches on whoever leans on it, and they lean on it for ever.
#[test]
fn whoever_leans_on_a_leaf_that_slides_away_does_not_hold_it() {
    for biome in [Biome::Bone, Biome::Ember, Biome::Cistern] { for side in [-1., 1.] { for lane in [-0.484, 0., 0.516] {
        let mut w = leaf(biome, 0.6);
        let (cx, cy) = w.floor.doors[0].center();
        // As near as somebody stood who leant on one of bone until the run was over.
        puts_delver(&mut w, cx + side * 0.472, cy + lane);
        let mut widest = 0f32;
        for _ in 0..120 {
            w.step(&Input { mx: -side, ..Input::default() });
            widest = widest.max(w.floor.doors[0].open);
        }
        let told = format!("{biome:?}, side {side}, lane {lane}: they are at {} by the doorway at {cx}, the leaf went to {widest}", w.player.x);
        assert!(widest == 1. && (cx - w.player.x) * side > 0.75, "{told}");
    } } }
}
