//! Two places awake at once, one under the other, and what goes through the hole between them.

use gem_core::bot::Bot;
use gem_core::map::MobKind;
use gem_core::places::PlaceId;
use gem_core::tape::{Between, Player as Plays, Recorder, Start, Tape};
use gem_core::tuning::ether::{ETHER_MAX, GRAINS_MAX};
use gem_core::tuning::{DT, links::*};
use gem_core::*;
use gem_matter::Stuff;
use std::collections::BTreeMap;
use std::time::Instant;

/// The two rooms, with nobody about and a player who wants no ether.
fn two(seed: u32) -> (World, [PlaceId; 2]) {
    let mut w = World::lab_two(seed);
    let hole = w.links().holes[0];
    let ids = [hole.over, hole.under];
    for id in ids { w.place_within(id, |w| { w.mobs.clear(); w.grains.clear(); }); }
    w.player.ether = ETHER_MAX;
    (w, ids)
}
/// Every grain of the `rain`, by what it is worth: each has a worth of its own, so that is its name. What a creature loses is worth more by far.
/// A rat takes bone into its mouth and carries it about: there it is whole, and drops out again.
fn named(w: &mut World, id: PlaceId) -> BTreeMap<u32, u32> {
    w.place_within(id, |w| w.grains.iter().chain(w.mobs.iter().flat_map(|m| &m.maw)).filter(|g| (0.9e-4..1.3e-4).contains(&g.worth)).fold(BTreeMap::new(), |mut all, g| { *all.entry(g.worth.to_bits()).or_default() += 1; all })).unwrap()
}
/// So many of them over the hole, each with a name.
fn rain(w: &mut World, from: usize, n: usize) {
    let (x, y, wide, long) = HOLE;
    for k in from..from + n { w.lab_spilt(Stuff::Bone, x as f32 + (k % 31) as f32 / 31. * wide as f32 * 0.98 + 0.01, y as f32 + (k % 37) as f32 / 37. * long as f32 * 0.98 + 0.01, 1e-4 * (1. + k as f32 / 4096.)); }
}

/// Every grain is in one place or in the other, in each step, and once.
#[test]
fn no_grain_is_lost_or_doubled_on_its_way_through() {
    let (mut w, ids) = two(5);
    let (mut all, mut through) = (0, 0);
    for n in 0..600 {
        if n < 200 { rain(&mut w, all, 5); all += 5; }
        w.step(&Input::default());
        let [a, b] = ids.map(|id| named(&mut w, id));
        assert!(a.keys().all(|k| !b.contains_key(k)), "step {n}: one is in both");
        assert!(a.values().chain(b.values()).all(|n| *n == 1), "step {n}: one is there twice");
        assert_eq!(a.len() + b.len(), all, "step {n}: {} above and {} below", a.len(), b.len());
        assert!(b.len() >= through, "step {n}: one has come up again");
        through = b.len();
    }
    assert_eq!(through, all, "all of them are below in the end");
    for id in ids { assert_eq!(w.place_within(id, |w| w.audit()).unwrap(), Ok(())); }
}

/// What is thrown up through the hole comes out of it above, where it was going, and falls in again.
#[test]
fn a_grain_goes_up_through_it_and_down_again() {
    let (mut w, ids) = two(5);
    let (over, under) = (w.links().lie(ids[0]), w.links().lie(ids[1]));
    w.place_within(ids[1], |w| {
        w.lab_spilt(Stuff::Bone, HOLE.0 as f32 + 1., HOLE.1 as f32 + 1., 0.01);
        let g = w.grains.last_mut().unwrap();
        (g.h, g.vx, g.vy, g.vh) = (2., 0.2, 0., 7.);
    });
    let (mut last, mut way) = (None::<[f32; 3]>, vec![1]);
    for n in 0..240 {
        w.step(&Input::default());
        let at: Vec<_> = [(0, over), (1, under)].into_iter().flat_map(|(k, l)| w.place_within(ids[k], |w| w.grains.iter().filter(|g| g.worth > 0.).map(|g| (k, l.world_of([g.x, g.y, w.floor.ground_at(g.x, g.y) + g.h]))).collect::<Vec<_>>()).unwrap()).collect();
        assert_eq!(at.len(), 1, "step {n}: {at:?}");
        let (k, now) = at[0];
        if let Some(l) = last { assert!((0..3).all(|c| (now[c] - l[c]).abs() < 0.3), "step {n}: from {l:?} to {now:?}"); }
        if way.last() != Some(&k) { way.push(k); }
        last = Some(now);
    }
    assert_eq!(way, [1, 0, 1], "it ends at {last:?}");
}

/// Below there is no room for one more: they wait in the hole and are not lost, and go on as soon as there is.
#[test]
fn what_finds_no_room_below_waits_above() {
    let (mut w, ids) = two(5);
    // Dust that lasts a while.
    w.place_within(ids[1], |w| for _ in 0..GRAINS_MAX { w.lab_spilt(Stuff::Bone, 4.5, 4.5, 0.); });
    rain(&mut w, 0, 200);
    let full = |w: &mut World| w.place_within(ids[1], |w| w.grains.len()).unwrap();
    let mut waited = false;
    for n in 0..60 * 60 {
        w.step(&Input::default());
        let [a, b] = ids.map(|id| named(&mut w, id));
        assert_eq!(a.len() + b.len(), 200, "step {n}: {} above and {} below, {} of all there", a.len(), b.len(), full(&mut w));
        assert!(a.keys().all(|k| !b.contains_key(k)));
        waited |= n > 60 && !a.is_empty();
        if a.is_empty() { break; }
    }
    assert!(waited, "there was room for all of them at once");
    assert!(named(&mut w, ids[0]).is_empty(), "they are still up there");
}

/// Somebody falls in: the same body, to the grain, once, as fast as it was going and where it was in the world.
#[test]
fn a_creature_falls_through_and_is_the_same_below() {
    let (mut w, ids) = two(5);
    let (x, y) = (HOLE.0 as f32 + 1., HOLE.1 as f32 + 1.);
    let id = w.lab_beast(MobKind::Bonehand, x, y);
    // One that such a fall does not kill.
    let at = w.mobs.iter().position(|m| m.id == id).unwrap();
    w.mobs[at].hp += 40;
    (w.mobs[at].z, w.mobs[at].pz, w.mobs[at].stood, w.mobs[at].vz) = (0., 0., (x, y), -0.01);
    let who = |w: &mut World, id: PlaceId| { let l = w.links().lie(id); w.place_within(id, |w| w.mobs.iter().filter(|m| !m.gone).map(|m| (l.world_of([m.x, m.y, m.z]), m.vz, m.hp, m.body.left, m.mode)).collect::<Vec<_>>()).unwrap() };
    let (mut last, mut crossed) = (who(&mut w, ids[0])[0], None);
    for n in 0..240 {
        w.step(&Input::default());
        let [a, b] = ids.map(|id| who(&mut w, id));
        assert_eq!(a.len() + b.len(), 1, "step {n}: {a:?} and {b:?}");
        let now = *a.first().or(b.first()).unwrap();
        if crossed.is_none() && !b.is_empty() {
            crossed = Some(n);
            assert!((now.0[0] - last.0[0]).abs() < 0.1 && (now.0[1] - last.0[1]).abs() < 0.1, "from {last:?} to {now:?}");
            assert!((last.0[2] - now.0[2] + now.1 / 60.).abs() < 0.01 && now.1 < last.1, "it goes on as fast as it went: {last:?}, {now:?}");
            assert_eq!((now.2, now.3), (last.2, last.3));
        }
        last = now;
    }
    assert!(crossed.is_some(), "it never fell: {last:?}");
    let floor = w.links().lie(ids[1]).nought as f32 / 4.;
    assert!((last.0[2] - floor).abs() < 0.1 && last.1 == 0. && last.4 != Mode::Dead, "it stands below: {last:?}");
}

/// A tape over a hole is the same run every time, and its marks know of the place where nobody is.
#[test]
fn a_run_in_two_places_is_the_same_every_time() {
    let start = Start::New { seed: 9, delver: Delver::ALL[0] };
    let mut w = start.world().unwrap();
    let mut r = Recorder::new(start, &w).unwrap();
    Between::Two.on(&mut w);
    r.between(Between::Two, &w);
    let mut bot = Bot::new(true);
    for _ in 0..60 * 40 { let i = bot.play(&w); w.step(&i); w.events.clear(); r.step(&i, None, &w); }
    r.close(&w);
    let t = Tape::from_text(&r.tape().to_text()).expect("it reads back");
    let run = |below: bool| {
        let (mut w, mut p) = Plays::new(&t).unwrap();
        let mut n = 0;
        while p.step(&mut w) {
            w.events.clear();
            n += 1;
            if below && n == 600 { let id = w.links().holes[0].under; w.place_within(id, |w| w.lab_spilt(Stuff::Bone, 4.5, 4.5, 0.)); }
        }
        p.parted().cloned()
    };
    assert_eq!(run(false), None);
    let parted = run(true).expect("a grain more below, and the marks say so");
    assert!(parted.from >= 540 && parted.to <= 660, "{parted:?}");
}

/// The yard and the first floor, in turns with the floor alone.
#[test]
fn two_places_cost_less_than_twice_one() {
    if !gem_asked::clock() { return; }
    let mut one = World::above(3, Delver::ALL[0]);
    one.set_stays(true);
    one.lab_under();
    one.phase = Phase::Play;
    let mut both = one.clone();
    one.lab_alone();
    both.lab_wakes();
    assert!(both.links().on());
    let (mut bots, mut took) = ([Bot::new(true), Bot::new(true)], [vec![], vec![]]);
    for _ in 0..60 * 60 {
        for (k, w) in [&mut one, &mut both].into_iter().enumerate() {
            let i = bots[k].play(w);
            let at = Instant::now();
            w.step(&i);
            took[k].push(at.elapsed().as_secs_f64() * 1e6);
            w.events.clear();
        }
    }
    assert_eq!((one.player.x, one.player.y, one.time), (both.player.x, both.player.y, both.time), "it is the same run");
    let mid = took.map(|mut t| { t.sort_by(f64::total_cmp); (t[t.len() / 2], t.iter().sum::<f64>() / t.len() as f64) });
    println!("one: {:.0} us in the middle, {:.0} on average; two: {:.0} and {:.0}", mid[0].0, mid[0].1, mid[1].0, mid[1].1);
    assert!(mid[1].0 < 2. * mid[0].0, "one {:.0} us, two {:.0}", mid[0].0, mid[1].0);
}

/// Out of the yard into the first floor: no card, no other clock, the same delver, who lives, and is where they were in the world.
#[test]
fn whoever_steps_into_the_shaft_is_on_the_first_floor() {
    for seed in gem_asked::seeds(8) {
        let mut w = World::lab_shaft(seed);
        let (yard, hole) = (w.floor.place, w.links().holes[0]);
        let (gems, lives, has) = (w.player.gems, w.player.lives, w.player.weapons.clone());
        let world = |w: &World| { let p = &w.player; w.links().lie(w.floor.place).world_of([p.x, p.y, p.z]) };
        let (mut last, mut crossed, mut time) = (world(&w), None, w.time);
        // With care, from ledge to ledge: whoever runs falls past the next.
        for n in 0..60 * 20 {
            let to = if crossed.is_none() { (hole.x as f32 + 0.5, hole.y as f32 + 0.5) } else {
                let deep = (0..4).map(|k| [(0, 0), (1, 0), (1, 1), (0, 1)][k]).map(|(a, b)| (hole.x as f32 + a as f32 + 0.5, hole.y as f32 + b as f32 + 0.5));
                let at = deep.clone().position(|c| c.0.floor() == last[0].floor() && c.1.floor() == last[1].floor());
                at.and_then(|k| deep.clone().nth(k + 1)).unwrap_or((last[0], last[1]))
            };
            let d = (to.0 - last[0], to.1 - last[1]);
            let far = d.0.hypot(d.1);
            let i = if far > 0.1 { Input { mx: d.0 / far * 0.3, my: d.1 / far * 0.3, ..Default::default() } } else { Input::default() };
            w.step(&i);
            let now = world(&w);
            assert_eq!(w.phase, Phase::Play, "seed {seed}, step {n}: a card, or worse");
            assert!((w.time - time - DT).abs() < 1e-4);
            assert!((0..3).all(|k| (now[k] - last[k]).abs() < 0.4), "seed {seed}, step {n}: from {last:?} to {now:?}");
            if w.floor.place != yard && crossed.is_none() { crossed = Some(n); assert_eq!(w.depth, 1); assert!(w.links().awake().eq([yard])); }
            (last, time) = (now, w.time);
        }
        assert!(crossed.is_some(), "seed {seed}: still up there, at {last:?}, and the hole is {hole:?}");
        assert_eq!((w.player.gems, w.player.lives, &w.player.weapons), (gems, lives, &has), "seed {seed}");
        let floor = w.floor.ground_at(w.player.x, w.player.y);
        assert!((w.player.z - floor).abs() < 0.01, "seed {seed}: it stands");
        assert_eq!(w.audit(), Ok(()));
    }
}
/// Dry level ground in the yard over a room that one can walk round it in: that is most of them, not all.
#[test]
fn most_yards_have_a_room_under_them() {
    if !gem_asked::all("a share of forty yards") { return; }
    let none: Vec<u32> = (0..40).filter(|s| World::with_shaft(*s).is_none()).collect();
    println!("nowhere for a shaft: {none:?}");
    assert!(none.len() <= 20, "{none:?}");
}

/// The world's place with this name: what of a stuff lies in it, or is falling there as drops.
fn holds(w: &mut World, id: PlaceId, s: Stuff) -> f32 {
    w.place_within(id, |w| w.pools.all_of(s) + w.grains.iter().filter(|g| g.stuff == s && g.worth <= 0.).count() as f32 * gem_core::tuning::wet::DROP).unwrap()
}
#[test]
fn water_runs_over_the_brink_and_lies_below() {
    let mut w = World::lab_two(5);
    let h = w.links().holes[0];
    for k in 0..12 { w.lab_pour(Stuff::Water, h.x as f32 - 0.4, h.y as f32 + 0.3 + k as f32 * 0.1); }
    let all = holds(&mut w, h.over, Stuff::Water);
    assert!(all > 3. && holds(&mut w, h.under, Stuff::Water) == 0.);
    let (mut most, mut fell) = (0f32, 0f32);
    for n in 0..60 * 8 {
        w.step(&Input::default());
        let (a, b) = (holds(&mut w, h.over, Stuff::Water), holds(&mut w, h.under, Stuff::Water));
        fell = fell.max(w.place_within(h.under, |w| w.grains.iter().filter(|g| g.stuff == Stuff::Water).map(|g| g.h).fold(0., f32::max)).unwrap());
        most = most.max(a + b);
        assert!(a + b <= all * 1.001, "step {n}: {a} and {b} of {all}");
        for id in [h.over, h.under] { assert_eq!(w.place_within(id, |w| w.audit()), Some(Ok(())), "step {n}"); }
    }
    let below = holds(&mut w, h.under, Stuff::Water);
    assert!(fell > 1. && below > all * 0.4, "{below} of {all} is below, {fell}");
}
/// One falls with everything about one: a creature that burns, a stone's worth of grains, blood, and what was thrown. Each is in one of the two
/// places in every step, and what the body has lost it has burnt.
#[test]
fn whoever_falls_with_all_of_it_loses_nothing() {
    use gem_core::map::ThingKind;
    use gem_core::tries::{Aim, Harm};
    use gem_matter::V;
    let (mut w, ids) = two(5);
    let (x, y) = (HOLE.0 as f32 + 1., HOLE.1 as f32 + 1.);
    w.lab_stand(x - 0.5, y);
    (w.player.z, w.player.pz, w.player.lives) = (0., 0., 9);
    // It takes fire on firm ground and is over the hole then.
    let id = w.lab_beast(MobKind::Rat, x - 3.5, y);
    let i = w.mobs.iter().position(|m| m.id == id).unwrap();
    // What it dies of here is not asked.
    w.mobs[i].hp += 400;
    let m = (w.mobs[i].x, w.mobs[i].y);
    let aim = Aim { eye: V(m.0 + 0.9, m.1, 0.9), dir: V(-0.9, 0., -0.7).norm(), spot: m, room: None };
    w.lab_do(|w| w.lab_harm(Harm::Heat, 12, 0., None, &aim)).unwrap();
    let r = &mut w.mobs[i];
    (r.x, r.px, r.y, r.py, r.z, r.pz, r.stood, r.vz) = (x + 0.5, x + 0.5, y, y, 0.2, 0.2, (x + 0.5, y), -0.01);
    assert!(w.mobs[i].burning(), "it burns before it falls");
    let gem = w.lab_goods(ThingKind::Gem, x, y + 0.5, 0.6, V(0., 0., 1.));
    assert!(!w.floor.things[gem].gone);
    let gems = |w: &mut World, id: PlaceId| w.place_within(id, |w| w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem && !t.gone).count()).unwrap();
    let below = gems(&mut w, ids[1]);
    let had: usize = below + gems(&mut w, ids[0]);
    let grains = 200;
    rain(&mut w, 0, grains);
    for k in 0..6 { w.lab_pour(Stuff::Blood, x - 0.3 + k as f32 * 0.1, y - 0.4); }
    let blood = ids.map(|id| holds(&mut w, id, Stuff::Blood)).iter().sum::<f32>();
    assert!(blood > 0.);
    let (up, took) = (w.floor.place, w.player.gems);
    let (mut left, mut crossed, mut burnt_below, mut bled) = (u32::MAX, [None; 3], false, blood);
    for n in 0..300 {
        w.player.lives = 9;
        w.step(&Input::default());
        w.events.clear();
        let mobs = ids.map(|p| w.place_within(p, |w| w.mobs.iter().filter(|m| m.id == id && !m.gone).map(|m| (m.body.left, m.burning())).collect::<Vec<_>>()).unwrap());
        assert_eq!(mobs[0].len() + mobs[1].len(), 1, "step {n}: {mobs:?}");
        let now = mobs.iter().flatten().next().unwrap();
        assert!(now.0 <= left, "step {n}: it has grown from {left} to {}", now.0);
        // A burning thing loses a few grains in a step, and where it comes down as many as such a fall costs. In the step in which it changes places it
        // loses no more than in any other.
        assert!(crossed[1].is_some() || mobs[1].is_empty() || left - now.0 < 40, "step {n}: {left} and then {}", now.0);
        left = now.0;
        if crossed[1].is_none() && mobs[1].len() == 1 { crossed[1] = Some(n); burnt_below = now.1; }
        let g = ids.map(|p| gems(&mut w, p));
        assert_eq!(g[0] + g[1] + (w.player.gems - took) as usize, had, "step {n}: {g:?}");
        if crossed[2].is_none() && g[1] > below { crossed[2] = Some(n); }
        let [a, b] = ids.map(|p| named(&mut w, p));
        assert!(a.keys().all(|k| !b.contains_key(k)) && a.values().chain(b.values()).all(|n| *n == 1) && a.len() + b.len() == grains, "step {n}: {} above and {} below", a.len(), b.len());
        // Two may bleed; what they lose is more of it, never less than there was but for what dries.
        let is = ids.map(|p| holds(&mut w, p, Stuff::Blood)).iter().sum::<f32>();
        assert!((is - bled).abs() < blood * 0.1, "step {n}: {bled} of blood and then {is}");
        bled = is;
        if crossed[0].is_none() && w.floor.place != up { crossed[0] = Some(n); }
        for p in ids { assert_eq!(w.place_within(p, |w| w.audit()), Some(Ok(())), "step {n}"); }
    }
    println!("oneself, the creature and the gem were through in steps {crossed:?}; {blood} of blood, {bled} in the end");
    assert!(crossed.iter().all(Option::is_some) && burnt_below, "{crossed:?}, burning below: {burnt_below}");
}
#[test]
fn smoke_rises_through_it_and_none_is_lost() {
    let mut w = World::lab_two(5);
    let h = w.links().holes[0];
    let lie = w.links().lie(h.under);
    let (x, y) = lie.under(h.x, h.y);
    w.place_within(h.under, |w| for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] { w.air_add(Stuff::Ash, (x + a) as f32 + 0.5, (y + b) as f32 + 0.5, 0.9); });
    let mut most = 0f32;
    for n in 0..60 * 4 {
        w.step(&Input::default());
        let up: f32 = h.tiles().map(|(x, y)| w.air_of(Stuff::Ash, x as f32 + 0.5, y as f32 + 0.5)).sum();
        most = most.max(up);
        for id in [h.over, h.under] { assert_eq!(w.place_within(id, |w| w.audit()), Some(Ok(())), "step {n}"); }
    }
    assert!(most > 0.3, "{most} came up");
}
/// Falls in, with care, until it is on the first floor.
fn falls(w: &mut World) {
    let h = w.links().holes[0];
    for _ in 0..60 * 10 {
        if w.depth == 1 { return; }
        let d = (h.x as f32 + 0.5 - w.player.x, h.y as f32 + 0.5 - w.player.y);
        let far = d.0.hypot(d.1).max(0.1);
        w.step(&Input { mx: d.0 / far * 0.3, my: d.1 / far * 0.3, ..Default::default() });
    }
    panic!("still up there");
}
#[test]
fn the_hole_begins_the_run_the_stair_begins() {
    for seed in gem_asked::seeds(6) {
        let mut a = World::lab_shaft(seed);
        let mut b = World::above(a.seed, gem_core::data::Delver::ALL[0]);
        falls(&mut a);
        b.lab_under();
        let is = |w: &World| (w.seed, w.depth, w.floor.which(), w.toll, w.player.gems, w.player.lives, w.player.keys, w.player.kits, w.player.items.clone(), w.ways.dives, w.ways.by, w.odds.on);
        assert_eq!(is(&a), is(&b), "seed {seed}");
        assert_eq!(a.floor.things.len(), b.floor.things.len(), "seed {seed}");
        assert_eq!(a.audit(), Ok(()));
    }
}
#[test]
fn by_the_stair_it_is_the_same_two_places() {
    let mut w = World::lab_shaft(3);
    w.lab_under();
    assert_eq!((w.depth, w.links().on(), w.phase), (1, true, Phase::Descend));
    for _ in 0..60 * 5 { w.step(&Input::default()); }
    let seed = w.seed;
    w.lab_up();
    assert_eq!((w.depth, w.links().on(), w.seed), (0, true, seed));
    for _ in 0..60 * 5 { w.step(&Input::default()); }
    w.lab_under();
    assert_eq!((w.depth, w.links().on(), w.seed, w.ways.dives), (1, true, seed, 2));
    assert_eq!(w.audit(), Ok(()));
}
#[test]
fn a_run_with_a_hole_goes_on_after_it_was_saved() {
    for below in [false, true] {
        let mut w = World::lab_shaft(3);
        if below { falls(&mut w); }
        for _ in 0..90 { w.step(&Input::default()); }
        let mut back = World::resume(&w.save_exact()).expect("it is one of ours");
        assert!(back.links().on() && back.links().holes == w.links().holes, "below: {below}");
        for n in 0..240 {
            let i = Input { mx: if n % 90 < 45 { 0.4 } else { -0.4 }, ..Default::default() };
            for w in [&mut w, &mut back] { w.events.clear(); w.step(&i); }
        }
        assert_eq!(back.save_differs(&w), None, "below: {below}");
        let there = w.links().awake().next().unwrap();
        let [a, b] = [&mut w, &mut back].map(|w| w.place_within(there, |w| w.save_pack()).unwrap());
        assert!(a == b, "below: {below}, the other place");
    }
}

#[test]
fn the_gate_stair_opens_into_the_same_world_for_players_and_matter() {
    use gem_core::map::ThingKind;
    use gem_matter::Stuff;
    for seed in [0, 1, 2, 3, 5, 7, 11, 24, 40, 61] {
        let mut w = World::above(seed, Delver::ALL[0]);
        let stair = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 0).unwrap();
        let (x, y) = (stair.x + 0.5, stair.y.floor());
        w.set_breaks(true);
        let h = w.links().holes.iter().find(|h| h.x == x as i32 - 1 && h.y == y as i32).copied()
            .unwrap_or_else(|| panic!("seed {seed}: no shaft at the gate"));
        let hgt = h.at as f32 / gem_core::tuning::lie::CELLS as f32;
        assert!(w.floor.stands_at([x, y + 1.5, hgt - 0.3]).is_none());
        let under = w.links().lie(h.under);
        let [a, b, z] = under.local_of([x, y + 1.5, hgt]);
        assert_eq!(w.place_within(h.under, |w| w.floor.stands_at([a, b, z + 0.1]).is_none()), Some(true));
        assert_eq!(w.place_within(h.under, |w| gate_egress(&w.floor, a, b)), Some(true),
            "seed {seed}: the ledges give a walkable route into the chamber");
        let wet = holds(&mut w, h.under, Stuff::Water);
        w.lab_pour(Stuff::Water, x, y + 1.5);
        let stone = gem_matter::Figure::Roundstone;
        let pieces = |w: &mut World| w.lost.iter().filter(|l| l.figure == stone).count();
        let before = w.place_within(h.under, pieces).unwrap();
        let lip = hgt - w.floor.ground_at(x, y + 1.5);
        w.lab_piece(stone, x, y + 1.5, lip + 0.4);
        w.lab_stand(x, y + 2.7);
        let lives = w.player.lives;
        let mut last = [w.player.x, w.player.y, w.player.z];
        let mut went = false;
        for _ in 0..180 {
            let input = if went { Input::default() } else { Input { my: -0.5, ..Default::default() } };
            w.step(&input);
            assert_eq!(w.phase, Phase::Play, "seed {seed}: the entrance uses a physical crossing");
            let at = w.links().lie(w.floor.place).world_of([w.player.x, w.player.y, w.player.z]);
            assert!((0..3).all(|k| (at[k] - last[k]).abs() < 0.4), "seed {seed}: jumped from {last:?} to {at:?}");
            last = at;
            went |= w.floor.place == h.under;
        }
        assert!(went, "seed {seed}: never crossed the gate shaft");
        assert_eq!(w.player.lives, lives, "seed {seed}: the main approach lands safely");
        assert_eq!(w.ways.dives, 1);
        assert!(holds(&mut w, h.under, Stuff::Water) > wet, "seed {seed}: water traverses the opening");
        assert_eq!(pieces(&mut w), before + 1, "seed {seed}: the loose stone is below");
        assert_eq!(w.place_within(h.over, pieces), Some(0), "seed {seed}: the stone left the yard");
        let back = World::resume(&w.save_exact()).expect("the linked gate survives reload");
        assert_eq!(back.links().holes, w.links().holes);
    }
}

/// From the landing below the east tread, round the lower ledges and into the room.
fn gate_egress(f: &gem_core::map::Floor, a: f32, b: f32) -> bool {
    let ledges = [(a, b), (a, b - 1.), (a - 1., b - 1.), (a - 1., b), (a - 2., b)];
    ledges.windows(2).all(|p| {
        let (i, j) = (f.idx(p[0].0, p[0].1), f.idx(p[1].0, p[1].1));
        match f.feet(i, j) {
            gem_core::heights::Go::Walk => true,
            gem_core::heights::Go::Drop(h) => h <= LEDGES.1 + 0.01,
            _ => false,
        }
    })
}

#[test]
fn the_generated_gate_has_a_landing_across_seeds() {
    if !gem_asked::all("the gate fits across 64 generated yards") { return; }
    use gem_core::map::ThingKind;
    let missing: Vec<_> = (0..64).filter(|&seed| {
        let mut w = World::above(seed, Delver::ALL[0]);
        let stair = w.floor.things.iter().find(|t| t.kind == ThingKind::Stairs && t.n == 0).unwrap();
        let mouth = (stair.x.floor() as i32 - 1, stair.y.floor() as i32);
        w.set_breaks(true);
        let Some(h) = w.links().holes.iter().find(|h| (h.x, h.y) == mouth).copied() else { return true };
        let (x, y) = (h.x as f32 + 1.5, h.y as f32 + 1.5);
        let lip = w.floor.bare_at(x, y + 1.);
        let lie = w.links().lie(h.under);
        let [a, b, _] = lie.local_of([x, y, 0.]);
        w.place_within(h.under, |w| {
            let landing = lie.world_of([a, b, w.floor.bare_at(a, b)])[2];
            !(0. ..=4.).contains(&(lip - landing)) || !gate_egress(&w.floor, a, b)
        }).unwrap_or(true)
    }).collect();
    assert!(missing.is_empty(), "gate shaft has no safe landing and egress for seeds {missing:?}");
}

#[test]
fn the_generated_yard_and_the_stair_share_the_same_floor() {
    // Begin a normal run, without the lab moving the player to the lip or changing the seed.
    let mut w = (0..64).find_map(|seed| {
        let mut w = World::above(seed, Delver::ALL[0]);
        w.set_breaks(true);
        assert!(w.breaks() && w.ways.stays && w.seed == seed);
        w.links().on().then_some(w)
    }).expect("a room under the yard");
    let hole = w.links().holes[0];
    let lie = w.links().lie(hole.under);
    w.set_breaks(true);
    assert_eq!(w.links().holes, [hole]);
    w.lab_under();
    assert_eq!(w.lie_here(), Some(lie));
    assert_eq!(w.floor.place, hole.under);
    assert!(hole.tiles().all(|(x, y)| {
        let (a, b) = lie.under(x, y);
        w.floor.inside(a, b) && w.roof_holes().contains(&((b * w.floor.w + a) as usize))
    }));
    w.lab_up();
    assert_eq!(w.floor.place, hole.over);
    assert_eq!(w.links().holes, [hole]);
}

#[test]
fn the_live_shaft_has_a_bounded_simulation_cost() {
    if !gem_asked::clock() { return; }
    let mut both = World::lab_shaft(3);
    let mut one = both.clone();
    one.lab_alone();
    let mut took = [vec![], vec![]];
    for n in 0..660 {
        for (k, w) in [&mut one, &mut both].into_iter().enumerate() {
            let at = Instant::now();
            w.step(&Input::default());
            if n >= 60 { took[k].push(at.elapsed().as_secs_f64() * 1e6); }
            w.events.clear();
        }
    }
    assert!(both.links().on() && both.depth == 0);
    let times = took.map(|mut t| { t.sort_by(f64::total_cmp); (t[t.len() / 2], t[t.len() * 95 / 100]) });
    println!("at the lip (us, median/p95), alone and linked: {times:?}");
    assert!(times[1].1 < 1e6 * DT as f64, "the linked simulation ran out of time");
}
