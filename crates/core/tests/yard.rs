//! Whole runs that begin in the yard, through the same inputs a person has: out of it by each way, down, up again, down a second
//! time, and then the bot plays that dungeon to its end.

use gem_core::bot::Bot;
use gem_core::land::*;
use gem_core::map::*;
use gem_core::tuning::DT;
use gem_core::ways::{DEEP, UP};
use gem_core::*;

#[test]
fn a_blast_cannot_break_the_courtyard_ward_but_the_yard_still_breaks() {
    let mut w = World::lab_land(7);
    assert_eq!(w.joins(Delver::ALL[1]), Some(1));
    for (seat, x, y) in [(0, 57.3, 51.0), (1, 58.5, 51.5)] {
        w.by(seat, |w| { w.lab_stand(x, y); w.player.safe_until = 0.; });
    }
    let first = w.floor.things.len();
    w.floor.add_thing(ThingKind::Crate, 59.5, 52.5, Spot::Yard as usize);
    w.floor.add_thing(ThingKind::Crate, 56.5, 51.5, Spot::Yard as usize);
    let had = [w.seat(0).lives, w.seat(1).lives];
    w.lab_bomb(57.5, 51.5);
    for _ in 0..40 { w.step_party(&[Input::default(); 2]); }
    assert!(w.events.iter().any(|e| e.kind == Ev::Boom), "the bomb outside the ward must go off");
    assert!(w.seat(0).lives < had[0] && w.seat(1).lives == had[1], "the blast left {}, {} of {had:?}", w.seat(0).lives, w.seat(1).lives);
    assert!(!w.floor.things[first].gone && w.prop(first).is_none());
    assert!(w.floor.things[first + 1].gone, "the practice crate beyond the ward still breaks");
}

/// The smith works beside the inn hearth and stands between it and whoever comes from the north: the blade stops in her before it gets to
/// the flame. So it is lit beforehand, and burns with every blow.
#[test]
fn a_burning_blade_harms_nobody_under_the_ward() {
    let mut w = World::above(7, Delver::ALL[0]);
    let smith = |w: &World| w.mobs.iter().find(|m| m.kind == MobKind::Smith).map(|m| (m.x, m.y, m.hp, m.mode, m.burning())).unwrap();
    let was = smith(&w);
    assert!(w.floor.courtyard_ward(was.0, was.1));
    let mut lit = false;
    for k in 0..60 * 20 {
        let (x, y, ..) = smith(&w);
        if k % 120 == 0 { w.lab_stand(x, y - 1.1); w.lab_blade(); }
        let aim = Some((y - w.player.y).atan2(x - w.player.x));
        w.step(&Input { attack: k % 10 == 0, aim, ..Default::default() });
        lit |= w.player.blade_lit_until > w.time && w.events.iter().any(|e| e.kind == Ev::Swing);
        w.events.clear();
        let now = smith(&w);
        assert!(now.2 == was.2 && now.3 != Mode::Dead && !now.4, "after {k} steps: {now:?}");
    }
    assert!(lit, "no blow was struck with a burning blade");
}

#[test]
fn the_courtyard_ward_keeps_out_kicks_fire_spills_and_fumes() {
    use gem_core::courtyard_ward::{COURTYARD_SOCKET, LANDING_PADS};
    use gem_matter::Stuff;

    let mut w = World::lab_land(7);
    assert_eq!(w.joins(Delver::ALL[1]), Some(1));
    let (a, b) = ((57.5, 53.0), (58.5, 53.0));
    w.lab_stand(a.0, a.1);
    w.by(1, |w| w.lab_stand(b.0, b.1));
    for n in 0..40 { w.step_party(&[Input { aim: Some(0.), kick: n == 0, ..Default::default() }, Input::default()]); }
    assert_eq!((w.seat(1).x, w.seat(1).y, w.seat(1).sent_by_friend), (b.0, b.1, false));
    let outside = (57.9, 52.5);
    w.lab_light(outside.0, outside.1);
    w.lab_pour(Stuff::Oil, outside.0, outside.1);
    w.lab_gas(Stuff::Venom, outside.0, outside.1, 6., 0.9);
    w.lab_light(COURTYARD_SOCKET.0, COURTYARD_SOCKET.1);
    w.lab_pour(Stuff::Oil, COURTYARD_SOCKET.0, COURTYARD_SOCKET.1);
    w.lab_gas(Stuff::Venom, COURTYARD_SOCKET.0, COURTYARD_SOCKET.1, 6., 0.9);
    let gas = gem_core::smoke::kind_of(Stuff::Venom).expect("a fume");
    assert!(w.pools.at(outside.0, outside.1).is_some());
    assert!(w.smoke.of_kind(gas, w.floor.idx(outside.0, outside.1)) > 0.);
    assert!(w.fires.iter().any(|f| (f.x, f.y) == (outside.0 as i32, outside.1 as i32)));
    for _ in 0..90 { w.step_party(&[Input::default(); 2]); }
    assert!(w.pools.cells.iter().all(|c| { let p = w.pools.spot(c.at); !w.floor.courtyard_ward(p.0, p.1) }));
    assert!(w.smoke.tiles().iter().all(|&i| w.smoke.of_kind(gas, i as usize) == 0. || !w.floor.courtyard_ward((i % W as u32) as f32, (i / W as u32) as f32)));
    assert!(w.fires.iter().all(|f| !w.floor.courtyard_ward(f.x as f32, f.y as f32)));
    assert!(LANDING_PADS.into_iter().all(|(x, y)| w.floor.courtyard_ward(x, y) && w.floor.tile(x, y).open()));
}

#[test]
fn the_inn_shelters_the_tally_and_keeps_the_crossing_clear() {
    use gem_core::barter::BARTER_COUNTER;
    use gem_core::courtyard_ward::{COURTYARD_SOCKET, INN_HEARTH, LANDING_PADS};
    let mut w = World::above(7, Delver::Courier);
    let at = |w: &World, p: (f32, f32)| w.floor.idx(p.0, p.1);
    let clear = |w: &World, p: (f32, f32)| w.floor.flags[at(w, p)] & SOLID == 0;
    let path = w.floor.steps(w.floor.start);
    assert!(w.floor.courtyard_ward(BARTER_COUNTER.0, BARTER_COUNTER.1) && !w.floor.under_sky(BARTER_COUNTER.0, BARTER_COUNTER.1));
    assert_ne!(path[at(&w, BARTER_COUNTER)], u16::MAX, "the way to the tally stone is open");
    for p in std::iter::once(COURTYARD_SOCKET).chain(LANDING_PADS) {
        assert!(clear(&w, p) && w.floor.under_sky(p.0, p.1));
        assert_ne!(path[at(&w, p)], u16::MAX);
    }
    assert!(w.floor.things.iter().filter(|t| t.kind == ThingKind::Bench && w.floor.courtyard_ward(t.x, t.y)).count() == 2);
    assert!(w.joins_courtyard(1, Delver::Courier));
    w.lab_stand(61.5, 50.3);
    w.by(1, |w| w.lab_stand(60.5, 50.5));
    let north = Some(-std::f32::consts::FRAC_PI_2);
    w.step_party(&[Input { aim: north, use_: true, ..Default::default() }, Input::default()]);
    assert!(w.notice.contains("One delver is under this roof with you."), "the lit hearth tells the company where to settle: {}", w.notice);
    assert!(w.lights.iter().any(|l| (l.x, l.y) == INN_HEARTH && l.kind == LightKind::Brazier));
    let roof = w.floor.ceil[at(&w, BARTER_COUNTER)];
    let outside = (57.5, 50.5);
    w.lab_bomb(outside.0, outside.1);
    for _ in 0..50 { w.step_party(&[Input::default(); 2]); }
    assert!(w.events.iter().any(|e| e.kind == Ev::Boom), "a blast goes off beyond the ward");
    assert_eq!(w.floor.ceil[at(&w, BARTER_COUNTER)], roof);
    assert!(w.floor.things.iter().any(|t| t.kind == ThingKind::Brazier && (t.x, t.y) == INN_HEARTH && t.on && !t.gone));
    w.audit().expect("the inn keeps its matter");
}

#[test]
fn an_old_courtyard_gains_the_inn_after_its_own_things() {
    use gem_core::courtyard_ward::{INN_BOUNDS, INN_HEARTH};
    let mut w = World::above(7, Delver::Courier);
    assert!(w.joins_courtyard(1, Delver::Courier));
    let first = w.floor.things.iter().position(|t| t.kind == ThingKind::Brazier && (t.x, t.y) == INN_HEARTH).expect("a new courtyard has its inn");
    let last = w.floor.things.len();
    assert_eq!(last - first, 9, "the inn is the last thing added to a fresh courtyard");
    w.floor.things.truncate(first);
    let ((west, north), (east, south)) = INN_BOUNDS;
    for y in north..south { for x in west..east {
        let at = w.floor.idx(x as f32, y as f32);
        w.floor.ceil[at] = SKY;
        w.floor.over[at] = 0.;
    } }
    // The snow and leaves in the old save have only seen the things that stood there at the time.
    w.lab_land_again();
    w.lab_year(0.);
    w.lab_snow(0., 0.15, 0.15);
    let snowfall = w.snow.all;
    // A previous save could have had a player standing where a table has since been put.
    w.lab_stand(61.5, 50.5);
    let old = w.floor.things.iter().map(|t| (t.id, t.kind, t.x, t.y)).collect::<Vec<_>>();
    let mut w = World::party_unpack(&w.party_pack()).unwrap_or_else(|| panic!("the old courtyard must still open: {}", w.save_why_not()));
    for (t, id) in w.floor.things.iter().zip(old) { assert_eq!((t.id, t.kind, t.x, t.y), id); }
    assert_eq!(w.floor.things.len(), last);
    assert_eq!((w.player.x, w.player.y), (61.5, 50.5));
    let feet = w.floor.idx(w.player.x, w.player.y);
    assert_eq!(w.floor.flags[feet] & SOLID, 0);
    assert!(!w.floor.under_sky(61.5, 50.5) && !w.sky.over(feet));
    assert_eq!(w.snow.all, snowfall, "putting up a roof keeps the snow already on the ground");
    w.step_party(&[Input::default(); 2]);
    let again = World::party_unpack(&w.party_pack()).expect("read it a second time");
    assert_eq!(again.floor.things.len(), last, "the inn is only put up once");
}

/// Two delvers with different handfuls, on the stones within the ward.
fn at_barter() -> World {
    let mut w = World::above(7, Delver::Courier);
    assert!(w.joins_courtyard(1, Delver::Courier));
    w.lab_stand(59.5, 51.5);
    w.by(1, |w| w.lab_stand(60.5, 52.5));
    w.lab_store(gem_matter::Stuff::Wood, 30);
    w.by(1, |w| w.lab_store(gem_matter::Stuff::Bone, 23));
    w
}
fn barter_terms(to: usize, grains: u16) -> gem_core::barter::Barter {
    use gem_core::barter::{Barter, Stack};
    use gem_matter::Stuff::{Bone, Wood};
    Barter::Offer(to, Stack { stuff: Wood, grains }, Stack { stuff: Bone, grains: 7 })
}
fn barter_grains(w: &World) -> [[u16; 2]; 2] {
    use gem_matter::Stuff::{Bone, Wood};
    [0, 1].map(|seat| [Wood, Bone].map(|s| w.seat(seat).craft.store.of(s)))
}

#[test]
fn the_two_handfuls_move_once_in_the_trade_the_recipient_reads() {
    use gem_core::{barter::Barter, share::Share, tape::Between};
    let mut w = at_barter();
    let command = Between::Share(Share::Barter(barter_terms(1, 11)));
    Between::from_text(&command.text()).expect("the proposal goes over the line").on(&mut w);
    let first = w.barter_offer().expect("offered").id;
    assert!(!w.barter(Barter::Answer(first, true)), "the proposer cannot answer their own offer");
    assert!(w.barter(barter_terms(1, 13)));
    let second = w.barter_offer().expect("replaced").id;
    assert_eq!(barter_grains(&w), [[30, 0], [0, 23]], "both keep what they brought until agreement");
    assert_ne!(first, second);

    let mut resumed = World::party_unpack(&w.party_pack()).expect("both players and their offer come back");
    assert!(!resumed.by(1, |w| w.barter(Barter::Answer(first, true))), "old terms no longer stand");
    let accept = Between::Share(Share::Barter(Barter::Answer(second, true)));
    for world in [&mut w, &mut resumed] {
        world.by(1, |w| Between::from_text(&accept.text()).expect("the answer goes over the line").on(w));
        assert_eq!(barter_grains(world), [[17, 7], [13, 16]]);
        assert!(!world.by(1, |w| w.barter(Barter::Answer(second, true))), "a repeated answer cannot move the goods twice");
        let kept = World::resume(world.checkpoint()).expect("both sides were written together");
        assert_eq!(barter_grains(&kept), [[17, 7], [13, 16]]);
        assert!(kept.barter_offer().is_none(), "a saved visit is not a standing offer in a new one");
        world.audit().expect("the trade keeps all the grains");
    }
}

#[test]
fn a_full_pouch_a_closed_visit_or_a_late_answer_leaves_both_handfuls_where_they_were() {
    use gem_core::barter::Barter;
    use gem_core::tuning::{craft::STORE_HOLDS, party::BARTER_FOR};
    use gem_matter::Stuff::Wood;
    let mut w = at_barter();
    assert!(w.barter(barter_terms(1, 11)));
    let id = w.barter_offer().unwrap().id;
    w.by(1, |w| w.lab_store(Wood, STORE_HOLDS));
    let before = barter_grains(&w);
    assert!(!w.by(1, |w| w.barter(Barter::Answer(id, true))));
    assert_eq!(barter_grains(&w), before, "a full pouch must stop both sides");

    let mut w = at_barter();
    assert!(w.barter(barter_terms(1, 11)));
    let id = w.barter_offer().unwrap().id;
    w.quits(1);
    assert!(w.joins_courtyard(1, Delver::Courier));
    w.by(1, |w| w.lab_stand(60.5, 52.5));
    assert!(!w.by(1, |w| w.barter(Barter::Answer(id, true))), "a new guest cannot accept an offer to the old one");
    assert_eq!(w.player.craft.store.of(Wood), 30);

    let mut w = at_barter();
    assert!(w.barter(barter_terms(1, 11)));
    let id = w.barter_offer().unwrap().id;
    w.time += BARTER_FOR;
    assert!(!w.by(1, |w| w.barter(Barter::Answer(id, true))));
    assert_eq!(barter_grains(&w), [[30, 0], [0, 23]]);
}

fn step(w: &mut World, i: &Input) {
    w.step(i);
    w.events.clear();
    let p = &w.player;
    assert!(w.floor.tile(p.x, p.y).open(), "seed {} floor {}: inside a wall at {},{}", w.seed, w.depth, p.x, p.y);
    if (w.time / DT) as u32 % 200 == 0 { if let Err(e) = w.audit() { panic!("seed {} floor {}: {e}", w.seed, w.depth); } }
}
/// Walks there, tile by tile. False if it takes too long, or something puts an end to it.
fn walk(w: &mut World, to: (f32, f32), near: f32) -> bool {
    let (depth, mut far) = (w.depth, w.floor.steps(to));
    for n in 0..(120. / DT) as u32 {
        let (x, y) = (w.player.x, w.player.y);
        if (x - to.0).hypot(y - to.1) < near { return true; }
        if w.depth != depth || matches!(w.phase, Phase::Won | Phase::Lost) { return false; }
        if n % 60 == 59 { far = w.floor.steps(to); }
        let (tx, ty) = (x as i32, y as i32);
        let at = |x: i32, y: i32| far[(y * w.floor.w + x) as usize];
        let next = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|d| (tx + d.0, ty + d.1)).into_iter()
            // As near as the other one, and up a bank that nobody climbs, is no way.
            .filter(|t| !w.floor.tall || w.floor.feet(w.floor.idx(x, y), (t.1 * w.floor.w + t.0) as usize) == heights::Go::Walk)
            .min_by_key(|t| at(t.0, t.1)).filter(|t| at(t.0, t.1) < at(tx, ty));
        let aim = next.map_or(to, |t| (t.0 as f32 + 0.5, t.1 as f32 + 0.5));
        let a = (aim.1 - y).atan2(aim.0 - x);
        step(w, &Input { mx: a.cos(), my: a.sin(), aim: Some(a), ..Default::default() });
    }
    false
}
/// To the stair with this number, and by it.
fn take(w: &mut World, n: i32) -> Result<(), String> {
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == n).ok_or(format!("no stair {n}"))?.clone();
    let (o, depth) = (t.out(), w.depth);
    if !walk(w, (t.x + o.0 * 1.2, t.y + o.1 * 1.2), 0.4) { return Err(format!("cannot walk to stair {n} on {depth}, stands at {:.1},{:.1} {:?} {}", w.player.x, w.player.y, w.phase, w.ended_by)); }
    let aim = Some((t.y - w.player.y).atan2(t.x - w.player.x));
    for k in 0..240 { step(w, &Input { aim, use_: k % 6 == 3, ..Default::default() }); if w.depth != depth { return Ok(()); } }
    Err(format!("stair {n} on {depth} does nothing: {:?}", w.prompt))
}
/// Breaks out of the yard with the blade one starts with.
fn out(w: &mut World, way: usize) -> Result<(), String> {
    let (from, at) = [((48.5, 49.5), (CRACKED[0].0 as f32 + 0.5, CRACKED[0].1 as f32 + 0.5)), ((60.5, 56.4), STACKED[0]), ((63.4, 52.5), STATUE)][way];
    if !walk(w, from, 0.3) { return Err(format!("cannot walk to way out {way}")); }
    let (aim, i) = (Some((at.1 - w.player.y).atan2(at.0 - w.player.x)), w.floor.idx(at.0, at.1));
    for k in 0..60 * 60 {
        if w.floor.flags[i] & SOLID == 0 { return Ok(()); }
        // A light cut stops at the first thing it touches, so it is aimed low, at what is still standing of it.
        step(w, &Input { attack: k % 10 == 0, aim, pitch: -0.6, ..Default::default() });
    }
    Err(format!("way out {way} holds"))
}

#[test]
fn whole_runs_from_the_yard() { whole_runs(54, false); }

/// The same on floors that stay as they are left: whoever goes up and down again is on the same run, and on the same floor if it is as deep.
#[test]
fn whole_runs_on_floors_that_stay() { whole_runs(54, true); }

fn whole_runs(runs: u32, stays: bool) {
    let all = gem_asked::map(gem_asked::seeds(runs), |s| {
        let (way, first, second) = (s as usize % 3, s as usize / 3 % 3, s as usize / 9 % 3);
        let mut w = World::above(s * 7919 + 5, Delver::ALL[s as usize % Delver::ALL.len()]);
        let mut go = || -> Result<f32, String> {
            out(&mut w, way)?;
            w.set_stays(stays);
            take(&mut w, first as i32)?;
            let seed = w.seed;
            if w.depth != DEEP[first] { return Err("came out on another floor".into()); }
            take(&mut w, UP + first as i32)?;
            if !w.is_above() { return Err("went up and is not above".into()); }
            take(&mut w, second as i32)?;
            assert_eq!(w.seed == seed, stays, "seed {seed}");
            Ok(w.time)
        };
        let above = go().unwrap_or_else(|e| panic!("run {s}, out by {way}, down by {first} and then {second}: {e}"));
        assert!(w.ways.open >> way & 1 == 1 && w.ways.dives == 2);
        let mut bot = Bot::new(s % 2 == 0);
        for _ in 0..(25. * 60. / DT) as u32 {
            match w.phase { Phase::Crossroads => w.climb_out(), Phase::Won | Phase::Lost => break, _ => {} }
            let i = bot.play(&w);
            step(&mut w, &i);
        }
        println!("{s:>2} out by {way}, down by {first} and {second}, {above:.0} s before that: {:?} depth {} gems {}/{} {:.0} s {}", w.phase, w.depth, w.player.gems, w.toll, w.stats.seconds, w.ended_by);
        (second, w.phase == Phase::Won, w.phase == Phase::Lost)
    });
    for by in 0..WAYS.len() { println!("down by {by}: {} of {} got out", all.iter().filter(|r| r.0 == by && r.1).count(), all.iter().filter(|r| r.0 == by).count()); }
    assert!(all.iter().all(|r| r.1 || r.2), "a run neither won nor lost");
    if gem_asked::all("the escape rate over every route") { assert!(all.iter().filter(|r| r.1).count() * 10 >= all.len() * 3, "too few got out"); }
}

/// What the yard costs somebody who does not care for it: from the first moment until floor one can be played.
#[test]
fn the_yard_costs_a_few_seconds() {
    let until = |mut w: World| { let mut k = 0; while w.depth != 1 || w.phase != Phase::Play {
        let ok = w.prompt.as_ref().is_some_and(|p| p.ok);
        step(&mut w, &Input { my: -1., aim: Some(-std::f32::consts::FRAC_PI_2), use_: ok && k % 6 == 0, ..Default::default() });
        k += 1;
        assert!(k < 60 * 60, "never got down");
    } k as f32 * DT };
    let (with, without) = (until(World::above(7, Delver::ALL[0])), until(World::new(7, Delver::ALL[0])));
    println!("floor one can be played after {with:.1} s from the yard, {without:.1} s without it");
    assert!(with - without < 6.);
}
