//! What there is one of: that a run has no more than one, that nothing about it is needed, and that each does what it says.

use gem_core::map::*;
use gem_core::secrets::What;
use gem_core::wonders::Wonder;
use gem_core::*;
use gem_matter::Figure;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn on(s: u32, d: u32) -> World { World::lab_on(Floor::generate(seed(s), d, Default::default())) }
fn heard(w: &World, k: Ev) -> usize { w.events.iter().filter(|e| e.kind == k).count() }
fn go(w: &mut World, i: Input, s: f32) {
    let aim = Some(w.player.face);
    for k in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&if k == 0 { Input { aim, ..i } } else { Input { aim, ..Default::default() } }); w.audit().unwrap(); }
}

#[test]
fn a_run_has_one_at_most_and_most_have_one() {
    let (runs, mut have, mut by, mut words, mut odd) = (90u32, 0, [0; 3], 0, 0);
    for s in 0..runs {
        let mut n = 0;
        for d in 1..=tuning::FLOORS {
            let w = on(s, d);
            let Some(m) = &w.wonder else { assert!(!w.floor.things.iter().any(|t| t.kind == ThingKind::Wonder)); continue };
            n += 1;
            by[m.what as usize] += 1;
            assert_eq!(w.floor.rooms[m.room].kind, RoomKind::Normal);
            if m.what == Wonder::Stars { assert!(!m.lights.is_empty() && !w.floor.things.iter().any(|t| !t.gone && t.room == m.room && (t.kind == ThingKind::Torch || t.kind == ThingKind::Brazier && t.on))); }
            // A coffer on that floor tells of it, and no other does.
            let told = w.hoard.iter().flat_map(|c| &c.holds).filter(|h| **h == What::Word).count();
            assert_eq!(told, !w.hoard.is_empty() as usize);
            words += told;
        }
        assert!(n <= 1, "seed {s}: {n}");
        let other = World::new(seed(s), Delver::ALL[0]).odds.draw.what.is_some();
        assert!(!other || n == 0, "seed {s} has both");
        odd += other as u32;
        have += n;
    }
    println!("{have} of {runs} runs have one: {by:?} (bell, giant, stars), and {odd} an odd place; {words} told of in a coffer");
    assert!((have + odd) * 2 > runs && by.iter().all(|k| *k > runs as usize / 20), "{have} {by:?}");
}

#[test]
fn the_bell_says_what_is_hollow_and_the_second_time_only_where_you_are() {
    let (mut w, at) = World::lab_secret(3, "Bell");
    for t in &mut w.floor.things { if t.kind != ThingKind::Wonder && (t.x - at.0).hypot(t.y - at.1) < 3. { t.gone = true; } }
    let hollow: Vec<usize> = w.secrets.hollows.iter().map(|h| h.room).chain(w.hoard.iter().map(|c| w.floor.things[c.thing].room)).collect();
    let p = &mut w.player;
    (p.x, p.y, p.face) = (at.0, at.1 + 1.2, -std::f32::consts::FRAC_PI_2);
    (p.px, p.py) = (p.x, p.y);
    let bell = w.floor.things.iter().position(|t| t.kind == ThingKind::Wonder).unwrap();
    let hit = Input { attack: true, ..Default::default() };
    w.events.clear();
    go(&mut w, hit, 1.);
    assert_eq!((heard(&w, Ev::Toll), heard(&w, Ev::Hollow)), (1, hollow.len()));
    assert!(hollow.iter().all(|r| w.floor.rooms[*r].marked));
    let alarm = w.alarm;
    go(&mut w, Input::default(), 2.);
    w.events.clear();
    go(&mut w, hit, 1.);
    assert_eq!((heard(&w, Ev::Toll), heard(&w, Ev::Hollow)), (1, 0));
    assert!(w.alarm >= alarm + tuning::wonders::AGAIN * 0.9, "{alarm} {}", w.alarm);
    // Nothing takes it down, and nobody is blamed for what falls on it: it is only heard.
    go(&mut w, Input::default(), 2.);
    let alarm = w.alarm;
    w.events.clear();
    w.notice.clear();
    w.lab_break(bell);
    assert_eq!(heard(&w, Ev::Toll), 1);
    assert!(!w.floor.things[bell].gone && w.alarm <= alarm && !w.notice.contains("told"), "{alarm} {} {}", w.alarm, w.notice);
}

#[test]
fn the_roof_is_a_map_for_whoever_puts_the_lamp_down() {
    let (mut w, _) = World::lab_secret(3, "Stars");
    let room = w.wonder.as_ref().unwrap().room;
    let roof = w.wonder.as_ref().unwrap().lights[0];
    let far = w.floor.rooms.iter().filter(|r| r.kind != RoomKind::Secret).map(|r| r.id).collect::<Vec<_>>();
    w.player.lamp_up = true;
    go(&mut w, Input::default(), 5.);
    assert!(w.player.room == room as i32 && !w.mapped && !w.wonder_shines(roof));
    // Something burns in there, and it says so.
    w.player.lamp_up = false;
    let (r, x, y) = (w.floor.rooms[room].clone(), w.player.x, w.player.y);
    // Not beside a door: that would take fire, and it is told first.
    let doors: Vec<_> = w.floor.doors.iter().flat_map(|d| d.tiles()).collect();
    let there = (r.x..r.x + r.w).flat_map(|i| (r.y..r.y + r.h).map(move |j| (i, j))).filter(|c| w.floor.room_of(c.0 as f32 + 0.5, c.1 as f32 + 0.5) == room as i32).filter(|c| doors.iter().all(|d| (d.0 - c.0).abs().max((d.1 - c.1).abs()) > 1)).max_by(|a, b| { let k = |c: &(i32, i32)| (c.0 as f32 - x).hypot(c.1 as f32 - y); k(a).total_cmp(&k(b)) }).unwrap();
    w.fires.push(Fire { x: there.0, y: there.1, heat: 1., fuel: 99. });
    go(&mut w, Input::default(), 4.);
    assert!(!w.mapped && w.notice.contains("dark enough"), "{}", w.notice);
    // What burns in another room is nothing to it.
    w.fires.clear();
    let o = w.floor.rooms.iter().filter(|o| o.id != room).max_by(|a, b| { let k = |o: &Room| (o.x as f32 - x).hypot(o.y as f32 - y); k(a).total_cmp(&k(b)) }).unwrap();
    let o = (o.x + o.w / 2, o.y + o.h / 2);
    w.fires.push(Fire { x: o.0, y: o.1, heat: 1., fuel: 99. });
    go(&mut w, Input::default(), 1.);
    assert!(w.wonder_shines(roof) && !w.mapped);
    go(&mut w, Input::default(), 4.);
    assert!(w.mapped && far.iter().all(|r| w.floor.rooms[*r].charted));
}

#[test]
fn the_giant_is_there_to_be_walked_through() {
    let (mut w, at) = World::lab_secret(3, "Giant");
    let bones: Vec<_> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Wonder).cloned().collect();
    assert_eq!(bones.iter().filter(|t| wonders::part(t) == Figure::Skull).count(), 1);
    assert!(bones.iter().filter(|t| wonders::part(t) == Figure::Rib).count() >= tuning::wonders::RIBS);
    // Down the middle, from the last pair to the teeth.
    let reach = w.floor.reachable(false);
    let skull = bones.iter().find(|t| wonders::part(t) == Figure::Skull).unwrap();
    let o = skull.out();
    assert!(reach[w.floor.idx(at.0 + o.0 * 2., at.1 + o.1 * 2.)]);
    let gems = w.player.gems;
    go(&mut w, Input::default(), 2.);
    assert!(w.wonder.as_ref().unwrap().seen && w.player.gems == gems);
}

#[test]
fn a_letter_says_where() {
    let mut w = (0..200).flat_map(|s| (1..=3).map(move |d| (s, d))).map(|(s, d)| on(s, d)).find(|w| w.hoard.iter().any(|c| c.holds.contains(&What::Word))).expect("somebody wrote");
    let room = w.wonder.as_ref().unwrap().room;
    w.mobs.clear();
    let c = w.hoard.iter().find(|c| c.holds.contains(&What::Word)).unwrap().clone();
    let t = w.floor.things[c.thing].clone();
    let o = t.out();
    (w.player.x, w.player.y) = (t.x + o.0, t.y + o.1);
    (w.player.px, w.player.py, w.player.face, w.player.keys) = (w.player.x, w.player.y, (-o.1).atan2(-o.0), 1);
    w.player.items.clear();
    for _ in 0..6 { go(&mut w, Input { use_: true, ..Default::default() }, 0.4); }
    assert!(w.hoard.iter().find(|h| h.thing == c.thing).unwrap().holds.is_empty());
    assert!(w.floor.rooms[room].marked && w.floor.rooms[room].charted);
}

/// Whoever looks and listens is led there without the letter.
#[test]
fn each_is_heard_or_seen_from_elsewhere() {
    let (mut hints, mut all) = ([0; 3], [0; 3]);
    for s in 0..90 { for d in 1..=tuning::FLOORS {
        let mut w = on(s, d);
        let Some(m) = w.wonder.clone() else { continue };
        let beside = |x: f32, y: f32| w.floor.room_of(x, y) != m.room as i32;
        all[m.what as usize] += 1;
        hints[m.what as usize] += match m.what {
            Wonder::Stars => m.lights.iter().any(|p| beside(p.0, p.1)),
            Wonder::Giant => w.floor.things.iter().any(|t| t.kind == ThingKind::Wonder && beside(t.x, t.y)),
            Wonder::Bell => {
                w.mobs.clear();
                w.events.clear();
                w.lab_bomb(w.floor.start.0, w.floor.start.1 + 0.2);
                w.player.safe_until = 99.;
                go(&mut w, Input::default(), 4.);
                let hum = w.events.iter().filter(|e| e.kind == Ev::Toll).count();
                // Once, however much is loud at the same time, and that is not ringing it.
                assert!(hum <= 1 && w.wonder.as_ref().unwrap().rung == 0);
                hum == 1
            }
        } as i32;
    } }
    println!("led to from elsewhere: {hints:?} of {all:?}");
    assert!((0..3).all(|k| hints[k] * 3 >= all[k] * 2), "{hints:?} of {all:?}");
}
