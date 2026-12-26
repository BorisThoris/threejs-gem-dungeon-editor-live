//! Ground that is broken through opens onto what truly lies under it, and whoever is over it falls there and nowhere else.

use gem_core::map::*;
use gem_core::places::PlaceId;
use gem_core::*;

/// Walks at the thin ground in front of it until it has gone, or for so many seconds. Says where the eyes were when they went through, and where after.
fn walks_on(w: &mut World, secs: usize) -> Option<([f32; 3], [f32; 3], [f32; 3], [f32; 3])> { (0..secs * 60).find_map(|_| goes_at_it(w)) }
fn goes_at_it(w: &mut World) -> Option<([f32; 3], [f32; 3], [f32; 3], [f32; 3])> {
    w.events.clear();
    let (a, v, d) = ([w.player.x, w.player.y, w.player.z], [w.player.vx, w.player.vy, w.player.vz], w.depth);
    let from = w.links().lies.iter().find(|l| l.0 == w.floor.place).map(|l| l.1);
    let on = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab && !t.gone).min_by(|a, b| (a.x - w.player.x).hypot(a.y - w.player.y).total_cmp(&(b.x - w.player.x).hypot(b.y - w.player.y))).map(|t| (t.x, t.y));
    let hole = w.links().holes.first().map(|h| (h.x as f32 + 0.5, h.y as f32 + 0.5));
    let to = match (hole, from) { (Some(h), Some(l)) => { let p = l.local_of([h.0, h.1, 0.]); Some((p[0], p[1])) } _ => on };
    let way = to.map_or((0., 0.), |t| { let d = (t.0 - w.player.x, t.1 - w.player.y); let far = d.0.hypot(d.1); if far < 0.15 { (0., 0.) } else { (d.0 / far * 0.3, d.1 / far * 0.3) } });
    w.step(&Input { mx: way.0, my: way.1, ..Default::default() });
    assert_eq!(w.phase, Phase::Play, "no card");
    if w.depth != d {
        let l = |id: PlaceId| w.links().lies.iter().find(|l| l.0 == id).unwrap().1;
        let (a, b) = (l(PlaceId::of(d, 0)).world_of(a), l(w.floor.place).world_of([w.player.x, w.player.y, w.player.z]));
        return Some((a, b, v, [w.player.vx, w.player.vy, w.player.vz]));
    }
    None
}
#[test]
fn one_falls_to_what_is_right_below() {
    let mut fell = vec![];
    for seed in [0, 100, 200, 300] {
        let mut w = World::lab_breaks(seed);
        let (a, b, v, u) = walks_on(&mut w, 40).unwrap_or_else(|| panic!("seed {}: nobody fell", w.seed));
        assert_eq!(w.depth, 2);
        assert!((0..3).all(|k| (a[k] - b[k]).abs() < 0.4), "seed {}: {a:?} and {b:?}", w.seed);
        assert!(u[2] < 0. && (u[2] - v[2]).abs() < 1., "seed {}: as fast as before: {v:?} {u:?}", w.seed);
        assert!(w.links().on(), "the floor above is still there");
        let (lives, z) = (w.player.lives, w.player.z);
        w.mobs.clear();
        let (mut hearts, mut heap) = (lives, 0.);
        for n in 0..180 {
            w.events.clear();
            w.step(&Input::default());
            if n == 90 { hearts = w.player.lives; heap = w.floor.ground_at(w.player.x, w.player.y) - w.floor.ground[w.floor.idx(w.player.x, w.player.y)]; }
        }
        let p = &w.player;
        assert!(p.vz == 0. && (p.z - w.floor.ground_at(p.x, p.y)).abs() < 0.3, "seed {}: it lies at {} over {}", w.seed, p.z, w.floor.ground_at(p.x, p.y));
        fell.push(format!("seed {}: {:.2} down from the hole onto a heap {heap:.2} high, {} hearts, {} after three seconds {}", w.seed, z - p.z, lives - hearts, w.player.lives, w.ended_by));
        assert_eq!(w.audit(), Ok(()));
    }
    println!("{fell:#?}");
    assert!(fell.iter().all(|f| !f.contains(" 0 after")), "whoever is whole and falls through thin ground lives");
}
/// It breaks under a bomb with nobody on it, and is open to feet from every side.
#[test]
fn one_walks_into_it_from_beside() {
    let mut w = World::lab_breaks(0);
    let (x, y) = (w.player.x, w.player.y);
    w.mobs.clear();
    let ahead = (w.player.face.cos(), w.player.face.sin());
    for n in 0..60 * 20 {
        if !w.links().holes.is_empty() { break; }
        w.events.clear();
        // Half a step nearer, and then blow after blow at the floor in front.
        let to = if n < 11 { ahead } else { (0., 0.) };
        w.step(&Input { mx: to.0, my: to.1, attack: n > 30 && n % 84 < 54, pitch: -0.7, aim: Some(w.player.face), ..Default::default() });
    }
    assert!(!w.links().holes.is_empty(), "blows open it");
    assert!((w.player.x - x).hypot(w.player.y - y) < 1.5 && w.depth == 1, "whoever strikes stands beside it");
    walks_on(&mut w, 10).expect("and walks in");
}
/// The floor above goes on as it was left, with its hole, and what fell out of it lies below.
#[test]
fn its_stones_lie_in_the_room_below() {
    let mut w = World::lab_breaks(0);
    walks_on(&mut w, 40).expect("somebody fell");
    for _ in 0..240 { w.events.clear(); w.step(&Input::default()); }
    let h = w.links().holes[0];
    let l = w.links().lies.iter().find(|l| l.0 == w.floor.place).unwrap().1;
    let near = w.lost.iter().filter(|s| { let p = l.world_of([s.at.0, s.at.1, 0.]); (p[0] - h.x as f32 - 0.5).hypot(p[1] - h.y as f32 - 0.5) < 4. }).count();
    println!("{near} pieces lie under {} holes", w.links().holes.len());
    assert!(near >= 2, "{near}");
}
/// It is the floor the stair leads to, with all that is on it.
#[test]
fn it_is_the_floor_the_stair_leads_to() {
    let mut a = World::lab_breaks(0);
    let mut b = a.clone();
    walks_on(&mut a, 40).expect("somebody fell");
    b.lab_goes(2);
    let is = |w: &World| (w.depth, w.floor.which(), w.player.keys, w.player.kits, w.odds.on, w.floor.toll, w.floor.free_gems);
    assert_eq!(is(&a), is(&b));
}
/// Without the switch it is as it was: no lies, no holes, and somebody who falls is set down.
#[test]
fn without_it_nothing_is_different() {
    let w = World::lab_ground(0);
    assert!(!w.breaks() && !w.links().on() && w.links().lies.is_empty());
}
#[test]
fn it_is_the_same_every_time_and_after_a_save() {
    let mut a = World::lab_breaks(0);
    let mut b = World::lab_breaks(0);
    walks_on(&mut a, 40).expect("somebody fell");
    walks_on(&mut b, 40).expect("somebody fell");
    assert_eq!(a.save_differs(&b), None);
    let mut c = World::resume(&a.save_exact()).expect("it is one of ours");
    for _ in 0..240 { for w in [&mut a, &mut c] { w.events.clear(); w.step(&Input::default()); } }
    assert_eq!(c.save_differs(&a), None);
}
/// Whoever hunts somebody goes where they last saw them, and that is a hole. Nobody carries them down. The Warden keeps its floor.
#[test]
fn who_is_after_one_comes_down_as_well() {
    let mut came = vec![];
    for kind in [MobKind::Bonehand, MobKind::Warden] {
        let mut w = World::lab_breaks(0);
        w.mobs.clear();
        let (x, y, back) = (w.player.x, w.player.y, w.player.face + std::f32::consts::PI);
        w.lab_beast(kind, x + back.cos() * 1.5, y + back.sin() * 1.5);
        let m = w.mobs.last_mut().unwrap();
        (m.mode, m.gone) = (Mode::Chase, false);
        w.player.max_lives = 30;
        w.player.lives = 30;
        if walks_on(&mut w, 40).is_none() { came.push((kind, "nobody fell", 0)); continue; }
        let had: Vec<u32> = w.mobs.iter().map(|m| m.id).collect();
        let mut at = None;
        for n in 0..60 * 15 {
            w.events.clear();
            w.step(&Input::default());
            if at.is_none() && w.mobs.iter().any(|m| m.kind == kind && !had.contains(&m.id)) { at = Some(n); }
        }
        let still = w.place_within(PlaceId::of(1, 0), |w| w.mobs.iter().filter(|m| m.kind == kind && !m.gone).map(|m| (m.mode, m.x, m.y, m.z)).collect::<Vec<_>>()).unwrap();
        println!("{kind:?} above: {still:?}");
        came.push((kind, if at.is_some() { "came" } else { "stayed" }, at.unwrap_or(0) / 60));
        assert_eq!(w.audit(), Ok(()));
    }
    println!("after one, and in how many seconds: {came:?}");
    assert!(came[0].1 == "came" && came[0].2 < 5 && came[1].1 == "stayed", "{came:?}");
}
/// A gem that lay there falls as far as anybody, and is one that can be had below. One is not two.
#[test]
fn what_lies_on_it_falls_and_is_found() {
    let mut w = World::lab_breaks(0);
    let p = (w.player.x, w.player.y);
    // In its corner, where nobody picks it up who walks to the middle.
    let at = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab && !t.gone).min_by(|a, b| (a.x - p.0).hypot(a.y - p.1).total_cmp(&(b.x - p.0).hypot(b.y - p.1))).map(|t| (t.x + (t.x - p.0).signum() * 0.4, t.y + 0.4, t.room)).unwrap();
    let of = |w: &mut World, d: u32| w.place_within(PlaceId::of(d, 0), |w| w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem && !t.gone).count());
    w.floor.add_thing(ThingKind::Gem, at.0, at.1, at.2);
    let above = of(&mut w, 1).unwrap();
    let below = { let mut b = w.clone(); b.lab_goes(2); of(&mut b, 2).unwrap() };
    let mut high = 0f32;
    // A gem can bounce off the lip and start falling after the player.
    // Observe it for the entire settling interval, including those last three seconds.
    let mut see = |w: &mut World| {
        if let Some(h) = w.place_within(PlaceId::of(2, 0), |w| w.lost.iter().filter(|l| l.goods().is_some()).map(|l| l.at.2 + w.floor.ground_at(l.at.0, l.at.1) - w.floor.ground[w.floor.idx(l.at.0, l.at.1)]).fold(0., f32::max)) { high = high.max(h); }
    };
    let had = w.floor.things.len();
    let mut after = 0;
    for _ in 0..60 * 40 {
        // Whoever fell goes on looking: it may come down after them.
        let fell = if after > 0 { w.events.clear(); w.step(&Input::default()); true } else { goes_at_it(&mut w).is_some() };
        see(&mut w);
        if fell { after += 1; }
        if after > 60 { break; }
    }
    assert_eq!(w.depth, 2, "somebody fell");
    for _ in 0..60 * 3 { w.events.clear(); w.step(&Input::default()); see(&mut w); }
    // From the floor it lay on, and that is over the roof of the room below, not under it.
    let roof = w.links().holes.iter().map(|h| { let l = w.links().lie(PlaceId::of(2, 0)); let q = l.under(h.x, h.y); let f = &w.floor; let i = (q.1 * f.w + q.0) as usize; [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().map(|d| (i as i32 + d.0 + d.1 * f.w) as usize).filter(|j| f.tiles[*j].open()).map(|j| f.ceil[j] - f.ground[j]).fold(f32::INFINITY, f32::min) }).fold(f32::INFINITY, f32::min);
    assert!(high > roof, "it is seen falling: {high} over the floor, whatever is heaped there, under a roof {roof} high");
    let (a, b) = (of(&mut w, 1).unwrap(), of(&mut w, 2).unwrap());
    println!("gems {above} and {below}, then {a} and {b} with {} in the purse; it was seen {high} over the ground; {had} things", w.player.gems);
    assert_eq!(a + b + w.player.gems as usize, above + below);
    assert_eq!(a, above - 1);
}
/// Whoever looks into the room below from above is told where its roof is open, or it would be drawn as if it were shut.
#[test]
fn a_place_that_is_looked_into_knows_its_holes() {
    let mut w = World::lab_breaks(0);
    let below = PlaceId::of(2, 0);
    let mut seen = None;
    for _ in 0..60 * 40 {
        let fell = goes_at_it(&mut w).is_some();
        if !fell && !w.links().holes.is_empty() { seen = w.place_within(below, |w| (w.roof_holes(), w.roof_holes().iter().all(|i| w.floor.ceil[*i] > w.floor.ground[*i] + 3.))); }
        if fell { break; }
    }
    assert_eq!(w.depth, 2, "somebody fell");
    let (shafts, open) = seen.expect("one looks down before one falls");
    assert!(!shafts.is_empty() && open && shafts == w.roof_holes(), "{shafts:?} and {:?}", w.roof_holes());
    assert!(w.place_within(PlaceId::of(1, 0), |w| w.roof_holes()).unwrap().is_empty(), "nothing is open over the first floor");
}
/// A run that is begun with it, from the way in to where the floor is thin and through: on tape, and the tape says the same again. The run is kept
/// right below the hole and goes on from there.
#[test]
fn a_real_run_goes_through_and_its_tape_and_save_know_it() {
    use gem_core::tape::{Player as Plays, Recorder, Start, Tape};
    let run = |seed: u32| {
        let start = Start::New { seed, delver: data::Delver::ALL[0] };
        let mut w = start.world().unwrap();
        w.set_breaks(true);
        let mut r = Recorder::new(start, &w).unwrap();
        let slabs: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).collect();
        let from = w.floor.steps((w.player.x, w.player.y));
        let to = slabs.into_iter().min_by_key(|t| from[w.floor.idx(t.0, t.1)]).filter(|t| from[w.floor.idx(t.0, t.1)] < u16::MAX)?;
        let far = w.floor.steps(to);
        let mut after = 0;
        for n in 0..60 * 60 {
            if w.phase != Phase::Play { return None; }
            let i = if w.depth == 1 {
                let (x, y) = (w.player.x.floor(), w.player.y.floor());
                let at = |x: f32, y: f32| far.get(w.floor.idx(x + 0.5, y + 0.5)).copied().unwrap_or(u16::MAX);
                let next = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].map(|d| (x + d.0, y + d.1)).into_iter().min_by_key(|p| at(p.0, p.1)).filter(|p| at(p.0, p.1) < at(x, y)).unwrap_or((x, y));
                // On the slab itself back and forth: it is weight and steps that wear it.
                let on = at(x, y) == 0;
                let t = (next.0 + 0.5 + if on { if n / 30 % 2 == 0 { 0.3 } else { -0.3 } } else { 0. } - w.player.x, next.1 + 0.5 - w.player.y);
                let d = t.0.hypot(t.1).max(0.05);
                Input { mx: t.0 / d, my: t.1 / d, use_: n % 20 == 0, ..Input::default() }
            } else { after += 1; Input::default() };
            w.step(&i);
            w.events.clear();
            r.step(&i, None, &w);
            if after == 45 {
                r.close(&w);
                return Some((w, r.tape().to_text()));
            }
        }
        None
    };
    let (w, text) = (0..24).find_map(run).expect("in one of so many runs somebody walks to thin ground and through it");
    println!("seed {}: below after {:.0} s, {} lives, {} letters of tape", w.seed, w.time, w.player.lives, text.len());
    assert!(w.depth == 2 && w.links().on() && w.ways.stays);
    assert!(text.contains("do breaks"));
    let t = Tape::from_text(&text).expect("it reads back");
    let (mut again, mut p) = Plays::new(&t).unwrap();
    while p.step(&mut again) { again.events.clear(); }
    assert_eq!(p.parted(), None);
    assert_eq!(gem_core::tape::sums(&again), gem_core::tape::sums(&w));
    // Kept, and come back to: both places are there and go on alike.
    let mut a = w.clone();
    let mut b = World::resume(&w.save_exact()).expect("it is a run");
    assert_eq!(gem_core::tape::sums(&a), gem_core::tape::sums(&b));
    for n in 0..180 {
        for w in [&mut a, &mut b] { w.step(&Input::default()); w.events.clear(); }
        assert_eq!(gem_core::tape::sums(&a), gem_core::tape::sums(&b), "step {n}");
    }
}
