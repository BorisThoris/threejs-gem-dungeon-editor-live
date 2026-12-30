//! Where one is safe, and what ends it.

use gem_core::map::*;
use gem_core::tuning::{*, haven::*};
use gem_core::*;
use gem_matter::Stuff;

fn step(w: &mut World, i: Input) { w.player.safe_until = f32::MAX; w.step(&i); w.player.oil = 90.; }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { step(w, Input::default()); } }
fn put(w: &mut World, x: f32, y: f32) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.vx, p.vy) = (x, y, x, y, 0., 0.); }
fn wakes(w: &mut World, kind: MobKind, x: f32, y: f32, mode: Mode) -> usize { let id = w.lab_beast(kind, x, y); let i = w.mobs.iter().position(|m| m.id == id).unwrap(); let m = &mut w.mobs[i]; (m.gone, m.timer) = (false, 6.); m.set(mode); i }
fn door(w: &World, room: usize) -> usize { w.floor.doors.iter().position(|d| d.room == room && d.kind == DoorKind::Door).unwrap() }
/// Outside a door, so many tiles from it.
fn outside(w: &World, d: usize, far: f32) -> (f32, f32) {
    let k = &w.floor.doors[d];
    let (x, y) = k.center();
    [1., -1.].into_iter().map(|s| if k.across { (x + s * far, y) } else { (x, y + s * far) }).find(|p| w.floor.room_of(p.0, p.1) != k.room as i32 && w.floor.tile(p.0, p.1).open()).unwrap_or((x, y))
}
/// Real floors with nobody on them, each with the player in a room that is as it should be, far enough from its doors.
fn havens(n: usize) -> Vec<(World, usize)> {
    let all: Vec<_> = (0u32..120).filter_map(|s| {
        let mut w = World::new(s.wrapping_mul(0x9e37_79b1), Delver::ALL[0]);
        w.mobs.clear();
        w.player.max_lives = 99;
        w.player.lives = 99;
        // As if somebody had been round and trimmed them all.
        for t in &mut w.floor.things { if is_hearth(t) { t.state = TENDED; } }
        let ok = |w: &World, r: &Room| r.kind == RoomKind::Normal && w.asks(r.id).all() && w.floor.things.iter().any(|t| t.room == r.id && t.kind == ThingKind::Brazier && t.on)
            && w.floor.doors.iter().filter(|d| d.room == r.id).all(|d| d.kind == DoorKind::Door && w.floor.tile(outside(w, w.floor.door_at[(d.y * w.floor.w + d.x) as usize] as usize, 1.5).0, outside(w, w.floor.door_at[(d.y * w.floor.w + d.x) as usize] as usize, 1.5).1).open());
        let r = w.floor.rooms.iter().find(|r| ok(&w, r))?.id;
        let f = &w.floor;
        // And on a bare floor: where earth lies no fire burns.
        let lies: Vec<usize> = w.pools.cells.iter().map(|c| { let p = w.pools.spot(c.at); f.idx(p.0, p.1) }).collect();
        let (x, y) = (0..f.tiles.len()).filter(|&i| f.room_at[i] == r as i16 && f.flags[i] & SOLID == 0 && !lies.contains(&i)).map(|i| ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5))
            .max_by(|a, b| { let k = |p: &(f32, f32)| f.doors.iter().filter(|d| d.room == r).map(|d| (d.center().0 - p.0).hypot(d.center().1 - p.1)).fold(9e9, f32::min); k(a).total_cmp(&k(b)) })?;
        put(&mut w, x, y);
        Some((w, r))
    }).take(n).collect();
    assert_eq!(all.len(), n, "too few rooms are ever safe");
    all
}
fn held(n: usize) -> Vec<(World, usize)> { havens(n).into_iter().map(|(mut w, r)| { wait(&mut w, TAKES + 0.5); assert!(w.haven.holds && w.haven.room == r as i32, "seed {}: {:?}", w.seed, w.haven); (w, r) }).collect() }

#[test]
fn it_takes_a_while_and_is_said() {
    for (mut w, _) in havens(4) {
        wait(&mut w, TAKES - 0.5);
        assert!(!w.haven.holds && w.haven.level > 0.8);
        w.events.clear();
        wait(&mut w, 1.);
        assert!(w.haven.holds && w.events.iter().filter(|e| e.kind == Ev::HavenHolds).count() == 1);
        assert!(w.notice.contains("Stay too long"), "what comes in the end is said beforehand: {}", w.notice);
    }
}

/// The dungeon's own fires make nobody safe. One that is trimmed does, and so does a cold one that is lit.
#[test]
fn a_fire_counts_once_it_is_seen_to() {
    for cold in [false, true] { for (mut w, r) in havens(3) {
        for t in &mut w.floor.things { if t.room == r { t.state = 0; if cold { t.on = false; } } }
        wait(&mut w, TAKES * 2.);
        assert!(!w.haven.holds && !w.asks(r).lit, "nobody has done anything yet");
        let i = w.floor.things.iter().position(|t| t.room == r && t.kind == ThingKind::Brazier && t.on != cold).unwrap();
        let (tx, ty) = (w.floor.things[i].x, w.floor.things[i].y);
        for (dx, dy) in [(1f32, 0f32), (-1., 0.), (0., 1.), (0., -1.)] {
            if !w.floor.tile(tx + dx, ty + dy).open() { continue; }
            put(&mut w, tx + dx, ty + dy);
            w.player.face = (-dy).atan2(-dx);
            step(&mut w, Input::default());
            if w.prompt.as_ref().is_some_and(|p| p.text == if cold { "Light the brazier" } else { "Trim the fire" }) { break; }
        }
        assert_eq!(w.prompt.as_ref().map(|p| &p.text[..]), Some(if cold { "Light the brazier" } else { "Trim the fire" }), "seed {}", w.seed);
        step(&mut w, Input { use_: true, ..Default::default() });
        wait(&mut w, TAKES + 0.5);
        assert!(w.haven.holds, "seed {}: {:?}", w.seed, w.haven);
    } }
}

/// Each of the four by itself, and always with a warning.
#[test]
fn whatever_is_wrong_it_wavers_first() {
    type Spoil = fn(&mut World, usize);
    let ways: [(&str, Spoil); 5] = [
        ("the last fire goes out", |w, r| for t in &mut w.floor.things { if t.room == r && is_hearth(t) { t.on = false; } }),
        ("fire gets loose", |w, _| { let (x, y) = (w.player.x, w.player.y); w.lab_light(x, y); for f in &mut w.fires { f.fuel = 60.; } }),
        ("something is spilt", |w, _| { let (x, y) = (w.player.x, w.player.y); for _ in 0..6 { w.lab_pour(Stuff::Oil, x, y); } }),
        ("a door is broken", |w, r| { let d = door(w, r); w.floor.doors[d].broken = true; }),
        ("somebody is at the door", |w, r| { let d = door(w, r); let (x, y) = outside(w, d, 1.5); wakes(w, MobKind::Bonehand, x, y, Mode::Chase); }),
    ];
    for (what, spoil) in ways { for (mut w, r) in held(3) {
        w.events.clear();
        spoil(&mut w, r);
        let (mut warned, mut over, mut said) = (None, None, false);
        for k in 0..60 * 8 {
            if what == "somebody is at the door" { for m in &mut w.mobs { (m.mode, m.timer) = (Mode::Chase, 6.); } }
            step(&mut w, Input::default());
            if w.haven.wavers() { warned.get_or_insert(k); }
            // Smoke may have the last word, but not the first.
            said |= w.notice.contains("for long");
            if !w.haven.holds { over = Some(k); break; }
            assert!(!w.mobs.iter().any(|m| m.kind == MobKind::Bonehand && w.in_haven(m.x, m.y)), "{what}: somebody came in while it held");
        }
        let (a, b) = (warned.unwrap_or_else(|| panic!("{what}: seed {} never wavered", w.seed)), over.unwrap_or_else(|| panic!("{what}: seed {} never ended, {:?}", w.seed, w.haven)));
        assert!(b - a > (FAILS * 60. * 0.8) as i32, "{what}: over {} steps after the warning", b - a);
        assert!(w.events.iter().any(|e| e.kind == Ev::HavenWavers) && said, "{what}: {}", w.notice);
    } }
}

/// Planks do what a leaf does not: they are shut to somebody who wants in. And what is put right in time goes on.
#[test]
fn planks_hold_it_and_it_can_be_mended() {
    for (mut w, r) in held(4) {
        let d = door(&w, r);
        let (x, y) = outside(&w, d, 1.5);
        wakes(&mut w, MobKind::Bonehand, x, y, Mode::Chase);
        for _ in 0..60 { w.mobs[0].mode = Mode::Chase; w.mobs[0].timer = 6.; step(&mut w, Input::default()); }
        assert!(w.haven.wavers());
        for i in 0..w.floor.doors.len() { if w.floor.doors[i].room == r { w.lab_bar(i, true, 0.); } }
        for _ in 0..60 * 8 { w.mobs[0].mode = Mode::Chase; w.mobs[0].timer = 6.; step(&mut w, Input::default()); }
        assert!(w.haven.holds && w.haven.level == 1., "seed {}: {:?}", w.seed, w.haven);
    }
}

/// He is sent there, and goes by; and he does not come for the smell of somebody he cannot get at.
#[test]
fn the_warden_walks_past() {
    for (mut w, r) in held(6) {
        let d = door(&w, r);
        let (x, y) = outside(&w, d, 1.5);
        let i = wakes(&mut w, MobKind::Warden, x, y, Mode::Seek);
        (w.mobs[i].tx, w.mobs[i].ty) = (w.player.x, w.player.y);
        w.alarm = ALARM_MAX;
        let mut gone_by = false;
        for _ in 0..60 * 40 {
            step(&mut w, Input::default());
            assert!(w.haven.holds, "seed {}: {:?}", w.seed, w.haven);
            let m = w.mobs.iter().find(|m| m.kind == MobKind::Warden).unwrap();
            assert!(!w.in_haven(m.x, m.y), "seed {}", w.seed);
            if w.alarm != ALARM_MAX {
                let r = w.floor.room_of(m.x, m.y);
                let near: Vec<_> = w.floor.things.iter().filter(|t| (t.x - m.x).hypot(t.y - m.y) < 1.6).map(|t| t.kind).collect();
                panic!("seed {} at {}: {:?} at {},{} in {:?}, near {near:?}", w.seed, w.time, m.mode, m.x, m.y, w.floor.rooms.get(r as usize).map(|r| (r.kind, r.name)));
            }
            gone_by |= m.mode == Mode::Wander;
        }
        assert!(gone_by, "seed {}: he stands at the door", w.seed);
        assert_eq!(w.alarm, ALARM_MAX, "nothing is washed off in there");
    }
}

/// What is done in there is not heard of, but for a gem that is taken.
#[test]
fn the_alarm_holds_still() {
    let (mut w, r) = held(1).remove(0);
    w.alarm = 3.;
    w.player.items = vec![Item::Rattle];
    assert!(w.use_item(0).is_empty());
    for _ in 0..tuning::item_use::SET.1 { step(&mut w, Input::default()); }
    assert_eq!(w.alarm, 3.);
    let d = door(&w, r);
    let (x, y) = outside(&w, d, 1.5);
    put(&mut w, x, y);
    w.player.items = vec![Item::Rattle];
    assert!(w.use_item(0).is_empty());
    for _ in 0..tuning::item_use::SET.1 { step(&mut w, Input::default()); }
    assert!(w.alarm > 3.);
}

/// What walks through walls does not come in either, from the corner of the room or from its door. A leaf is no more to it than to anybody
/// who hunts, so it takes planks. The player never turns to it.
#[test]
fn what_comes_through_the_wall_is_kept_out() {
    for (w, r) in held(4) {
        let of = &w.floor.rooms[r];
        for (x, y) in [((of.x as f32 - 3.).max(1.5), (of.y as f32 - 3.).max(1.5)), outside(&w, door(&w, r), 2.5)] {
            let mut w = w.clone();
            for i in 0..w.floor.doors.len() { if w.floor.doors[i].room == r { w.lab_bar(i, true, 0.); } }
            wakes(&mut w, MobKind::Reaper, x, y, Mode::Chase);
            let mut near = f32::MAX;
            for k in 0..60 * 60 {
                let m = &w.mobs[0];
                near = near.min((w.player.y - m.y).hypot(w.player.x - m.x));
                let away = (w.player.y - m.y).atan2(w.player.x - m.x);
                step(&mut w, Input { aim: Some(away), ..Default::default() });
                let at = (w.mobs[0].x, w.mobs[0].y, w.mobs[0].mode);
                assert!(w.haven.holds && !w.in_haven(at.0, at.1), "seed {} from {x},{y} after {} s: {:?}, it is at {at:?}", w.seed, k / 60, w.haven);
                assert!(!w.events.iter().any(|e| e.kind == Ev::ReaperStrikes), "seed {}: it struck", w.seed);
                w.events.clear();
            }
            println!("seed {} from {x},{y}: it came as near as {near}", w.seed);
        }
    }
}

/// What lies in heaps is only floor, and what runs is not.
#[test]
fn a_room_with_earth_in_it_is_dry_and_one_with_water_is_not() {
    for (s, dry) in [(Stuff::Earth, true), (Stuff::Gravel, true), (Stuff::Water, false)] {
        let (mut w, r) = havens(1).remove(0);
        let (x, y) = (w.player.x, w.player.y);
        for _ in 0..8 { w.lab_pour(s, x, y); }
        assert!(w.pools.cells.iter().any(|c| c.stuff == s && c.deep > 0.2), "{s:?} lies there");
        assert_eq!(w.asks(r).dry, dry, "{s:?}");
    }
}

/// The stone is the same rule by another way: it stands in for a door, a fire and a dry floor, but not for an empty room.
#[test]
fn a_ward_stone_answers_for_three_of_four() {
    let (mut w, r) = havens(1).remove(0);
    // A large room has more than one fire.
    for t in w.floor.things.iter_mut().filter(|t| t.room == r && is_kept_fire(t)) { t.on = false; }
    let d = door(&w, r);
    w.floor.doors[d].broken = true;
    wait(&mut w, 1.);
    assert!(!w.asks(r).shut && !w.asks(r).lit);
    w.player.items = vec![Item::Wardstone];
    assert!(w.use_item(0).is_empty());
    for _ in 0..tuning::item_use::SET.1 { step(&mut w, Input::default()); }
    assert!(w.asks(r).all());
    let (x, y) = (w.player.x, w.player.y);
    wakes(&mut w, MobKind::Bonehand, x, y, Mode::Sleep);
    assert!(!w.asks(r).empty && !w.asks(r).all());
}

/// Neither the Assay Room nor the Crown's has a door to shut.
#[test]
fn no_way_in_is_no_refuge() {
    let mut w = World::lab(5);
    w.mobs.clear();
    wait(&mut w, TAKES * 2.);
    assert!(!w.haven.holds && !w.asks(0).shut);
}
