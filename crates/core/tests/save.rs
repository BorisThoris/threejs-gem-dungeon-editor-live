//! A run put away and taken up again is the same run: not nearly, but to the last bit, for as long as anybody plays on.

use gem_core::bot::Bot;
use gem_core::map::*;
use gem_core::stress::Load;
use gem_core::tries::{Aim, Harm, Put};
use gem_core::tuning::{DT, EYE_H, ether::GRAINS_MAX};
use gem_core::*;
use gem_matter::{Stuff, V, Zone};
use std::time::Instant;

fn unpacked(w: &World, what: &str) -> World {
    let r = World::save_unpack(&w.save_pack()).0.unwrap_or_else(|| panic!("{what}: it does not read what it wrote: {}", w.save_why_not()));
    if let Some(d) = w.save_differs(&r) { panic!("{what}: read back otherwise, at {d}"); }
    r
}
fn told(w: &World) -> impl Iterator<Item = (Ev, [u32; 4], u64, Option<MobKind>)> + '_ { w.events.iter().map(|e| (e.kind, [e.x, e.y, e.n, e.h].map(f32::to_bits), e.cells, e.mob)) }
/// One step of a run and of those taken up from it.
fn step(w: &mut World, others: &mut [World], i: &Input, k: u32, what: &str) {
    w.events.clear();
    w.step(i);
    // The reference is identical for every restored branch at this tick.
    let reference = (!others.is_empty() && k.is_multiple_of(40)).then(|| tape::sums(w));
    for (n, o) in others.iter_mut().enumerate() {
        o.events.clear();
        o.step(i);
        assert!(told(w).eq(told(o)), "{what}, the {n}th taken up, {k} steps on: something else happened. {:?}", w.save_differs(o));
        if k.is_multiple_of(40) && let Some(d) = w.save_differs(o) { panic!("{what}, the {n}th taken up, {k} steps on: {d}"); }
        // What the save does not write is asked by the tape, which knows nothing of saves.
        if let Some(a) = &reference { assert_eq!(a, &tape::sums(o), "{what}, the {n}th taken up, {k} steps on"); }
        if k.is_multiple_of(200) && let Err(e) = o.audit() { panic!("{what}, {k} steps on: {e}"); }
    }
}
fn plays_on(mut w: World, seconds: f32, what: &str, mut plays: impl FnMut(&World, u32) -> Input) -> World {
    let mut r = [unpacked(&w, what)];
    for k in 0..(seconds / DT) as u32 { let i = plays(&w, k); step(&mut w, &mut r, &i, k, what); }
    if let Some(d) = w.save_differs(&r[0]) { panic!("{what}, at the end: {d}"); }
    w
}

/// What may be going on when somebody closes the window. A puzzle half done, which the bot leaves alone, is in the set-ups.
const MOMENTS: [&str; 11] = ["a fight", "fires", "pieces in the air", "grains on their way", "a door half open", "an arena", "somebody down", "a body cut", "on the stairs", "the Crown", "another cycle"];
fn now(w: &World) -> [bool; 11] {
    [
        w.mobs.iter().any(|m| matches!(m.mode, Mode::Windup | Mode::Attack)), !w.fires.is_empty(), w.lost.iter().any(|l| !l.rests), w.grains.iter().any(|g| g.mind == ether::Mind::Reel),
        w.floor.doors.iter().any(|d| d.open > 0.1 && d.open < 0.9), w.arena.is_some(), w.mobs.iter().any(|m| m.mode == Mode::Down), w.mobs.iter().any(|m| !m.body.skin.is_empty() && m.mode != Mode::Dead),
        w.phase == Phase::Descend, w.boss.as_ref().is_some_and(|b| b.beat > 0), w.cycle > 0,
    ]
}
/// Plays a run; takes it up again at each new moment and every so often besides; and every one of those plays on beside it.
fn along(mut w: World, greedy: bool, minutes: f32, crown: bool, seen: &mut [u32; 11]) -> (u32, f32) {
    let what = format!("seed {} from floor {}", w.seed, w.depth);
    let mut bot = Bot::new(greedy);
    let (mut beside, mut ends, mut here): (Vec<World>, Vec<u32>, [bool; 11]) = (vec![], vec![], [false; 11]);
    let (mut taken, mut next, mut played) = (0, 300, 0.);
    for k in 0..(minutes * 60. / DT) as u32 {
        let is = now(&w);
        let new = (0..11).any(|m| is[m] && !here[m]);
        if (new || k >= next) && beside.len() < 4 && w.player.lives > 0 {
            let text = w.save_exact();
            let r = World::resume(&text).unwrap_or_else(|| panic!("{what}, step {k}: not a save. {}", w.save_why_not()));
            if let Some(d) = w.save_differs(&r) { panic!("{what}, step {k}: read back otherwise, at {d}"); }
            for m in 0..11 { if is[m] { here[m] = true; seen[m] += 1; } }
            beside.push(r);
            // The first is played to the end, and the others for two minutes.
            ends.push(if taken == 0 { u32::MAX } else { k + (120. / DT) as u32 });
            taken += 1;
            next = k + (25. / DT) as u32;
        }
        let i = bot.play(&w);
        step(&mut w, &mut beside, &i, k, &what);
        played += beside.len() as f32 * DT;
        for n in (0..ends.len()).rev() { if ends[n] <= k { ends.remove(n); beside.remove(n); } }
        match w.phase {
            Phase::Crossroads => for w in beside.iter_mut().chain([&mut w]) { if crown { w.face_crown() } else { w.continue_cycle() } },
            Phase::Won | Phase::Lost => break,
            _ => {}
        }
    }
    if matches!(w.phase, Phase::Won | Phase::Lost) { assert_eq!(w.save_exact(), "", "{what}: there is nothing to go back to"); }
    (taken, played)
}

#[test]
fn it_plays_on_the_same() {
    let results = gem_asked::map(0..4, |t| {
        let (mut seen, mut taken, mut played) = ([0; 11], 0, 0.);
        let mut run = |w: World, minutes: f32, crown: bool| { let (n, s) = along(w, true, minutes, crown, &mut seen); taken += n; played += s; };
        for seed in gem_asked::seeds(8).filter(|s| s % 4 == t) { run(World::new(seed * 7919 + 5, Delver::ALL[seed as usize % Delver::ALL.len()]), 6., true); }
        // Luck brings no Harrier down in every set of runs.
        let mut w = World::new(t + 40, Delver::ALL[2]);
        let id = w.lab_beast(MobKind::Harrier, w.player.x + 1.5, w.player.y);
        let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
        m.set(Mode::Down);
        (m.h, m.timer) = (0., 1.6);
        run(w, 1., true);
        // From the place above; the Crown Chamber, and a second time round.
        run(World::above(t, Delver::ALL[1]), 2., true);
        let mut w = World::new(t, Delver::ALL[0]);
        (w.phase, w.player.weapon) = (Phase::Crossroads, Weapon::Axe);
        w.player.weapons.push(Weapon::Axe);
        let mut again = w.clone();
        w.face_crown();
        run(w, 3., true);
        again.continue_cycle();
        run(again, 3., false);
        (seen, taken, played)
    });
    let (mut seen, mut taken, mut played) = ([0; 11], 0, 0.);
    for (s, n, p) in results { for k in 0..11 { seen[k] += s[k]; } taken += n; played += p; }
    println!("taken up {taken} times, and played on for {:.0} minutes together", played / 60.);
    for (m, n) in MOMENTS.iter().zip(seen) { println!("  {n:>3} times: {m}"); }
    let never: Vec<_> = MOMENTS.iter().zip(seen).filter(|m| m.1 == 0).map(|m| m.0).collect();
    if gem_asked::all("how many there are of all the seeds") { assert!(never.is_empty(), "never taken up in {never:?}"); }
}

fn aim(w: &World, x: f32, y: f32, h: f32) -> Aim { let eye = V(w.player.x, w.player.y, EYE_H); Aim { eye, dir: (V(x, y, h) - eye).norm(), spot: (x, y), room: Some((x, y)) } }
fn shards(w: &World) -> impl Iterator<Item = &lost::Lost> { w.lost.iter().filter(|l| l.shard.is_some()) }
/// Walks about and hits what is there.
fn about(k: u32) -> Input { Input { mx: (k as f32 / 40.).cos(), my: (k as f32 / 40.).sin(), attack: k % 50 == 10, kick: k % 170 == 90, use_: k % 90 == 60, aim: Some(k as f32 / 60.), ..Default::default() } }

/// One cut and bleeding, one alight, and what hangs on them.
#[test]
fn roots_are_kept_as_they_are() {
    let mut w = World::lab_roots(5);
    let i = w.roots.runs.iter().position(|r| r.up.is_none() && r.way[0].at.2 < 0.2).expect("a root out of the floor");
    for _ in 0..4 { w.lab_root_cut(i, 1); }
    let k = w.roots.runs.iter().rposition(|r| r.up.is_none()).expect("another");
    w.lab_root_light(k, 2);
    for _ in 0..30 { w.step(&Input::default()); }
    assert!(w.roots.busy() > 0 && !w.roots.runs[i].body.skin.is_empty());
    plays_on(w, 25., "roots", |_, k| about(k));
}

/// Grains of what falls upwards lie under the roof and are no heap on the floor, nor after a run is taken up again.
#[test]
fn grains_under_the_roof_are_taken_up() {
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (3.5, 3.5);
    for k in 0..40 { for s in [Stuff::Lightstone, Stuff::Stone] { w.lab_mote(s, 8.5 + (k % 8) as f32 * 0.05, 7.5, 0.4); } }
    for _ in 0..180 { w.step(&Input::default()); }
    let lie = |s| w.grains.iter().filter(|g| g.stuff == s && g.mind == ether::Mind::Lie).count();
    assert_eq!([lie(Stuff::Lightstone), lie(Stuff::Stone)], [40, 40]);
    plays_on(w, 10., "grains under the roof", |_, k| about(k)).audit().unwrap();
}

#[test]
fn nothing_is_forgotten() {
    let (mut done, mut wrong) = (0, vec![]);
    let mut on = |what: &str, w: World, is: &dyn Fn(&World) -> bool| {
        if !is(&w) { wrong.push(what.to_string()); }
        // All that is wrong is said at once.
        let plays = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { plays_on(w, 25., what, |_, k| about(k)); }));
        if let Err(e) = plays { wrong.push(e.downcast_ref::<String>().cloned().unwrap_or_else(|| what.into())); }
        done += 1;
    };
    // A barrel with a hole in it, which runs out; one with oil; a wall with marks; a creeper alight.
    let mut w = World::lab(3);
    for (x, n) in [(5.5, 1), (8.5, 2)] { let a = aim(&w, x, 5.5, 0.4); w.lab_put(Put::Thing(ThingKind::Barrel, n), false, &a).unwrap(); }
    w.step(&Input::default());
    for x in [5.5, 8.5] { for h in [0.3, 0.4, 0.5] { let a = aim(&w, x, 5.5, h); let _ = w.lab_harm(Harm::Pierce, 3, 0., None, &a); } }
    for _ in 0..30 { w.step(&Input::default()); }
    on("a barrel with a hole", w, &|w| w.props.iter().any(|p| p.holds.is_some() && p.hole != (0., 0.)));
    // Snow all over, and a barrel that was struck has none of it.
    let mut w = World::lab_glade(3, gem_core::sky::Weather { hour: 12., cloud: 0.5, rain: 0., snow: 0., mist: 0., wind: 1., warm: -5. });
    let b = w.floor.add_thing(ThingKind::Barrel, w.player.x + 3., w.player.y, 0).id;
    w.lab_snow(0., 0.6, 0.6);
    w.lab_chip(b);
    w.step(&Input::default());
    on("a barrel with its snow shaken off", w, &|w| w.snow.caps.len() == 1);
    // Where two kinds of place meet, and something comes up there.
    let w = (0..40).map(|k| World::new(k, Delver::ALL[0])).find(|w| !w.hems.seeps.is_empty()).expect("a border that seeps");
    on("a border that seeps", w, &|w| !w.hems.seeps.is_empty() && !w.floor.plan.tiles.is_empty());
    let mut w = World::lab_door(3, Biome::Timber);
    for k in 0..200 { w.step(&Input { mx: 0., my: -1., attack: k % 40 == 20, aim: Some(-1.57), ..Default::default() }); }
    on("a chipped wall", w, &|w| !w.building.marked.is_empty());
    // One gem that has come to lie, and a flask and a key on their way down.
    let mut w = World::lab(4);
    w.lab_goods(ThingKind::Gem, 7.5, 5.5, 0.8, gem_matter::V::default());
    for _ in 0..240 { w.step(&Input::default()); }
    for (k, x) in [(ThingKind::Drop, 9.5), (ThingKind::Key, 11.5)] { w.lab_goods(k, x, 5.5, 1.2, gem_matter::V(0.5, 0., 0.)); }
    for _ in 0..6 { w.step(&Input::default()); }
    on("a gem that lies, a flask and a key that fall", w, &|w| !w.lying.is_empty() && w.lost.iter().filter(|l| l.goods().is_some()).count() == 2);
    // Somebody on their way from a kick. He is on his feet: the boot lands on what it meets, and goes over a guard asleep in a heap.
    let mut w = World::lab(4);
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.safe_until) = (9.5, 10.5, 0.);
    w.lab_guard(9.5, 9.4, false);
    w.mobs[0].set(Mode::Stagger);
    (w.mobs[0].timer, w.mobs[0].face) = (0.4, 1.57);
    for k in 0..60 { w.step(&Input { aim: Some(-1.57), kick: k == 0, ..Default::default() }); if w.mobs[0].flung != (0., 0.) { break; } }
    on("somebody in the air", w, &|w| w.mobs[0].flung != (0., 0.));
    // A barrel kicked off its foot, shut yet, with what was in it.
    let mut w = World::lab(4);
    w.mobs.clear();
    for t in &mut w.floor.things { if is_breakable(t.kind) { t.gone = true; } }
    (w.player.x, w.player.y) = (9.5, 10.5);
    let b = w.lab_rest(ThingKind::Barrel, 9.5, 9.5);
    w.floor.things[b].n = gem_core::props::barrel_of(Stuff::Oil);
    for k in 0..90 { w.step(&Input { aim: Some(-1.57), kick: k == 0, ..Default::default() }); if !w.bowled.is_empty() { break; } }
    on("a barrel that rolls", w, &|w| w.bowled.len() == 1);
    // What falls upwards: on its chains with something on it, loose under the roof; and a star on its way and where it fell.
    let mut w = World::lab(4);
    w.mobs.clear();
    w.moor(8.5, 7.5, 0.);
    w.lab_piece(gem_matter::Figure::Cask, 8.5, 7.5, 2.1);
    for _ in 0..90 { w.step(&Input::default()); }
    let up = |w: &World| w.lost.iter().any(|l| l.shard.as_ref().is_some_and(|s| s.falls < 0.));
    on("a boulder on its chains", w.clone(), &up);
    w.lab_unchain(0);
    w.lab_unchain(0);
    for _ in 0..20 { w.step(&Input::default()); }
    on("a boulder let loose", w, &up);
    let mut w = World::lab_land(4);
    let (x, y) = (w.player.x + 3., w.player.y);
    w.lab_star(x, y);
    for _ in 0..60 { w.step(&Input::default()); }
    on("a star on its way", w.clone(), &|w| w.star_at().is_some() && w.star_body().is_some());
    for _ in 0..200 { w.step(&Input::default()); }
    on("a star that has come down", w, &|w| w.lost.iter().any(|l| l.figure == gem_matter::Figure::Fallen));
    for burns in [false, true] {
        let mut w = World::lab_door(3, Biome::Timber);
        let (f, p) = (w.player.face, (w.player.x, w.player.y));
        if burns { let d = w.floor.doors.iter().min_by(|a, b| { let far = |d: &Door| (d.center().0 - p.0).hypot(d.center().1 - p.1); far(a).total_cmp(&far(b)) }).unwrap().tiles().next().unwrap(); (w.player.x, w.player.y) = w.floor.start; w.lab_light(d.0 as f32 + 0.5, d.1 as f32 + 0.5); }
        for k in 0..240 { w.step(&Input { attack: !burns && k == 0, aim: Some(f), ..Default::default() }); }
        on(if burns { "a door alight" } else { "a door that has been hit" }, w, &|w| !w.building.leaves.is_empty());
    }
    let mut w = World::lab_weak(1);
    for k in 0..90 { w.step(&Input { attack: k % 40 == 10, aim: Some(w.player.face), ..Default::default() }); }
    let f = w.player.face;
    w.lab_bomb(w.player.x + f.cos() * 0.6, w.player.y + f.sin() * 0.6);
    on("a bomb at a cracked wall", w, &|w| w.floor.things.iter().any(|t| t.kind == ThingKind::Bomb && t.on));
    let mut w = World::lab(5);
    for k in [ThingKind::Snare, ThingKind::Spikes, ThingKind::Sporecap, ThingKind::Cauldron] { assert!((0..60).any(|n| { let a = aim(&w, 3.5 + (n % 12) as f32, 4.5 + (n / 12) as f32, 0.2); w.lab_put(Put::Thing(k, 0), false, &a).is_ok() }), "{k:?}"); }
    let cap = w.lab_cap(10.5, 8.5);
    w.lab_beast(MobKind::Rat, 6.5, 5.5);
    w.lab_beast(MobKind::Stoat, 11.5, 5.5);
    w.step(&Input::default());
    on("a snare, a cap and who runs into them", w, &|w| w.floor.things[cap].kind == ThingKind::Sporecap && w.mobs.len() >= 2);
    // Ice, a flood and fire on water.
    for l in Load::ALL.into_iter().filter(|l| *l != Load::All && *l != Load::Dust) { let mut w = World::lab(6); w.lab_load(l); for _ in 0..40 { w.step(&Input::default()); } on(l.name(), w, &|w| !w.pools.cells.is_empty() || !w.mobs.is_empty()); }
    let mut w = World::lab_room(2, made::Made::Overgrown);
    let at = w.growth.cells[w.growth.cells.len() / 2].at;
    let (x, y) = w.growth.spot(at);
    w.lab_light(x, y);
    for _ in 0..30 { w.step(&Input::default()); }
    on("a creeper alight", w, &|w| !w.fires.is_empty() && !w.growth.cells.is_empty());
    // Somebody who has lost an arm, with his sword on the floor; plates, a cracked lantern and a burning blade on you.
    let mut w = World::lab(7);
    w.mobs.clear();
    // He lies in a heap until he is woken, and then he is up in a second or so.
    let a = aim(&w, 9.5, 5., 0.);
    let _ = w.lab_put(Put::Mob(MobKind::Bonehand, true), true, &a);
    for _ in 0..90 { w.player.lives = 9; w.step(&Input::default()); }
    (w.mobs[0].hp, w.mobs[0].max_hp) = (90, 90);
    (w.player.x, w.player.y) = (w.mobs[0].x, w.mobs[0].y + 1.5);
    w.lab_gear(0.4, true, true);
    w.lab_blade();
    for _ in 0..40 {
        w.step(&Input::default());
        if !w.lost.is_empty() { break; }
        // He is mostly gaps: the eyes go up and down him until they meet something.
        let (x, y) = (w.mobs[0].x, w.mobs[0].y);
        for h in 1..16 { let a = aim(&w, x, y, h as f32 * 0.1); if w.lab_harm(Harm::Cut, 3, 1.2, Some(Zone::ArmR), &a).is_ok() { break; } }
    }
    on("a guard without his arm", w, &|w| !w.lost.is_empty() && w.player.gear.plates.is_some() && w.player.gear.cracked && w.mobs.iter().any(|m| !m.body.skin.is_empty()));
    // A sword off the floor in the hand, notched, and the blade of another before the feet.
    let mut w = World::lab(8);
    w.mobs.clear();
    w.lab_found(gem_matter::Figure::WSword, (0., 1.), w.player.x, w.player.y - 0.6);
    for _ in 0..60 { w.step(&Input::default()); }
    w.step(&Input { use_: true, ..Default::default() });
    w.player.gear.dull[Weapon::Found as usize] = 0.4;
    w.lab_found(gem_matter::Figure::WSword, (0.4, 1.), w.player.x + 1., w.player.y);
    on("a sword that was taken up", w, &|w| w.player.weapon == Weapon::Found && w.player.gear.piece.is_some() && w.lost.iter().any(|l| l.wear.is_some()));
    let mut w = World::lab(8);
    w.mobs.clear();
    let warden = w.lab_beast(MobKind::Warden, 9.5, 5.5);
    w.step(&Input::default());
    for _ in 0..11 { let a = aim(&w, 9.5, 5.5, 1.2); let _ = w.lab_harm(Harm::Blunt, 2, 0., None, &a); for _ in 0..8 { w.step(&Input::default()); } }
    on("the Warden, hurt", w, &|w| w.mobs.iter().any(|m| m.id == warden && !m.body.skin.is_empty()));
    // Everybody at once.
    let mut w = World::lab(9);
    w.mobs.clear();
    for (n, k) in tries::MOBS.into_iter().enumerate() { let a = aim(&w, 3.5 + (n % 6) as f32 * 2., 3.5 + (n / 6) as f32 * 2., 1.); let _ = w.lab_put(Put::Mob(k, n % 2 == 0), true, &a); }
    w.player.lives = 90;
    on("everybody", w, &|w| w.mobs.len() > 10);
    // A memory puzzle half done; an arena running; every other kind of room there is, and every made one.
    use RoomKind::*;
    for k in [Treasure, Shop, Shrine, Vault, Arena, Memory, Ledger, Trap, Boss] {
        let mut w = World::lab_kind(2, k);
        let l = w.floor.things.iter().find(|t| t.kind == ThingKind::Lectern).map(|t| (t.x, t.y));
        if let (Memory, Some((x, y))) = (k, l) {
            for (dx, dy) in [(0., 0.9), (0.9, 0.), (-0.9, 0.), (0., -0.9)] {
                if w.memory.is_some() || !w.floor.tile(x + dx, y + dy).open() { continue; }
                (w.player.x, w.player.y) = (x + dx, y + dy);
                for n in 0..30 { w.step(&Input { use_: n == 5, aim: Some(f32::atan2(-dy, -dx)), ..Default::default() }); }
            }
        } else { for n in 0..240 { w.step(&about(n)); } }
        on(&format!("a room: {k:?}"), w, &|w| k != Memory || w.memory.is_some());
    }
    for m in made::Made::ALL { let mut w = World::lab_room(2, m); for n in 0..60 { w.step(&about(n)); } on(&format!("{m:?}"), w, &|_| true); }
    // A pillar cut through: leaning, then in pieces that fall, then lying about; and the middle of one gone at a blast.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_pillar(8.5, 7.5);
    (w.player.x, w.player.y) = (7.3, 7.5);
    for k in 0..1800 { w.player.lives = 90; w.step(&Input { aim: Some(0.), attack: k % 60 == 0, ..Default::default() }); if shards(&w).any(|l| !l.rests && l.body.left > 300) { break; } }
    on("a pillar going over", w.clone(), &|w| shards(w).any(|l| !l.rests));
    for _ in 0..900 { w.player.lives = 90; w.step(&Input::default()); if shards(&w).count() > 2 && shards(&w).any(|l| l.rests) && shards(&w).any(|l| !l.rests) { break; } }
    on("a pillar in pieces, in the air and at rest", w.clone(), &|w| shards(w).any(|l| l.rests) && shards(w).any(|l| !l.rests));
    for _ in 0..900 { w.player.lives = 90; w.step(&Input::default()); }
    on("a pillar in pieces, at rest", w, &|w| shards(w).count() > 2 && shards(w).all(|l| l.rests));
    let mut w = World::lab(5);
    for x in [7.5, 9.5, 11.5] { w.lab_pillar(x, 6.5); }
    for x in [8.5, 10.5] { w.lab_bomb(x, 6.5); }
    for _ in 0..24 { w.player.lives = 90; w.step(&Input::default()); }
    on("pillars and bombs", w, &|w| shards(w).any(|l| !l.rests));
    // Water, oil on it and slag against it, on their way down into a hole, with what floats; somebody walks through it.
    let mut w = World::lab(5);
    w.mobs.clear();
    for y in 4..10 { for x in 7..13 { let i = w.floor.idx(x as f32, y as f32); let rim = (x - 7).min(12 - x).min(y - 4).min(9 - y); w.floor.ground[i] = -0.25 * (rim + 1).min(2) as f32; } }
    w.lab_beast(MobKind::Rat, 5.5, 6.5);
    for (s, x) in [(Stuff::Water, 5.5), (Stuff::Water, 5.8), (Stuff::Oil, 5.5), (Stuff::Water, 6.2), (Stuff::Slag, 9.5)] { w.lab_pour(s, x, 6.5); for _ in 0..12 { w.step(&about(0)); } }
    on("a flood", w, &|w| w.pools.awake() > 10 && w.pools.cells.iter().any(|c| c.under.is_some()));
    for m in [made::Made::Sluice, made::Made::Slagvault] {
        let mut w = World::lab_room(2, m);
        let gate = w.stores[0].gate;
        w.lab_open(gate);
        for k in 0..150 { w.player.lives = 90; w.step(&about(k)); }
        on(&format!("{m:?}, let out"), w, &|w| w.stores.iter().any(|s| s.from.is_some()) && !w.pools.cells.is_empty());
    }
    // Smoke, soot, wet feet and frost.
    let mut w = World::lab(5);
    w.lab_light(9.5, 6.5);
    w.lab_pour(Stuff::Ice, 12.5, 4.5);
    w.lab_pour(Stuff::Water, w.player.x + 1., w.player.y);
    for k in 0..400 { w.player.lives = 90; w.step(&Input { mx: if k % 160 < 80 { 1. } else { -1. }, ..Default::default() }); }
    on("smoke, soot, frost and footprints", w, &|w| w.smoke.any && !w.tread.prints.is_empty() && [traces::Trace::Char, traces::Trace::Damp, traces::Trace::Rime].iter().all(|t| w.traces.cells.iter().any(|c| w.traces.level(*t, *c) > 0)));
    // A store, an edge and a coat; each power at work, and the button half way down.
    for power in powers::Power::ALL {
        let mut w = World::lab(5);
        for s in [Stuff::Iron, Stuff::Wood, Stuff::Stone, Stuff::Bone] { w.lab_store(s, 60); }
        (w.player.craft.power, w.player.ether) = (power, 100.);
        w.lab_edge(Stuff::Bone);
        w.lab_edge(Stuff::Oil);
        let (x, y) = (w.player.x, w.player.y);
        w.lab_pour(Stuff::Water, x + 1.5, y);
        for n in 0..40 { let mut g = w.grain_for_tools(Stuff::Iron); (g.x, g.y, g.h) = (x + 1.2 + n as f32 * 0.02, y, 0.4); w.grains.push(g); }
        let a = aim(&w, x + 1.6, y, 0.4);
        let _ = w.lab_put(Put::Thing(ThingKind::Crate, 0), false, &a);
        let _ = w.lab_harm(Harm::Cut, 3, 0., None, &a);
        for k in 0..46 { w.step(&Input { power: k < 30 && k % 10 < 3 || k > 43, aim: Some(0.), pitch: -0.7, ..Default::default() }); }
        on(&format!("{power:?} at work"), w, &|w| w.player.craft.store.all().count() > 1 && w.player.gear.bound.edges.iter().any(|e| e.is_some()) && w.player.gear.bound.coats.iter().any(|e| e.is_some()));
    }
    // Those that are made of something else than flesh, with some of it gone.
    // A slime comes apart, and each piece of it is a smaller one that can be cut again.
    for k in [MobKind::Golem, MobKind::Clockwork, MobKind::Slime] {
        let mut w = World::lab(5);
        w.mobs.clear();
        let id = w.lab_beast(k, 9.5, 5.5);
        w.step(&Input::default());
        for n in 0..12 { let Some((x, y)) = w.mobs.iter().find(|m| m.id == id && !m.gone).map(|m| (m.x, m.y)) else { break }; let a = aim(&w, x, y, 0.3 + (n % 4) as f32 * 0.3); let _ = w.lab_harm(if n % 2 == 0 { Harm::Cut } else { Harm::Blunt }, 1, 0.6, None, &a); for _ in 0..6 { w.player.lives = 90; w.step(&Input::default()); } if w.mobs.iter().any(|m| m.id == id && m.hp * 2 < m.max_hp) { break; } }
        on(&format!("a wounded {k:?}"), w, &|w| w.mobs.iter().any(|m| m.kind == k && m.mode != Mode::Dead && !m.body.skin.is_empty()) || k == MobKind::Slime && w.mobs.iter().any(|m| m.kind == MobKind::Gob && m.mode != Mode::Dead && !m.body.skin.is_empty()));
    }
    // Two pieces of one slime that have found each other and are not yet one.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(MobKind::Slime, 9.5, 5.5);
    (w.player.x, w.player.y) = (3.5, 11.);
    w.step(&Input::default());
    let a = aim(&w, 9.5, 5.5, 0.4);
    let _ = w.lab_harm(Harm::Cut, 1, std::f32::consts::FRAC_PI_2, None, &a);
    let touches = |w: &World| w.mobs.iter().filter(|m| m.rejoin.touched > 0.).count() == 2;
    for n in 0..60 * 9 {
        for (k, m) in w.mobs.iter_mut().filter(|m| m.mode != Mode::Dead).enumerate() {
            if n < 260 { (m.x, m.y) = (8.9 + 1.2 * k as f32, 5.5); m.set(Mode::Stagger); m.timer = 9.; } else if n == 260 { m.set(Mode::Chase); m.timer = 6.; }
        }
        w.player.lives = 90;
        w.step(&Input::default());
        if touches(&w) { break; }
    }
    on("two pieces of a slime that touch", w, &touches);
    let mut w = World::lab_crown(3, 0);
    for k in 0..120 { w.player.lives = 90; w.step(&about(k)); }
    for z in [Zone::ArmL, Zone::Torso] { w.lab_unhang(z); for k in 0..60 { w.player.lives = 90; w.step(&about(k)); } }
    on("the Crown with plates off", w, &|w| w.boss.is_some() && w.mobs.iter().any(|m| m.kind == MobKind::Crown && !m.body.skin.is_empty() && m.body.worn < m.body.clad));
    // Save a flying bat as it turns off the rim and again after it leaves.
    let mut w = World::lab(5);
    w.mobs.clear();
    // Give the bat a way to the inner face of the rim, keeping its outer wall intact.
    for y in 3..=8 {
        let i = (y * w.floor.w + 1) as usize;
        w.floor.tiles[i] = Tile::Floor;
        w.floor.flags[i] = 0;
        w.floor.ceil[i] = 3.;
    }
    let id = w.lab_beast(MobKind::Bats, 2.5, 5.5);
    w.step(&Input::default());
    if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id) { (m.v, m.face, m.t) = (1., std::f32::consts::PI, 0.); m.mode = Mode::Flee; }
    let at_rim = |w: &World| w.mobs.iter().any(|m| m.id == id && (1. ..1.35).contains(&m.x) && m.face.cos() > 0. && !m.gone);
    for _ in 0..60 {
        w.step(&Input::default());
        if at_rim(&w) { break; }
    }
    on("bats at the rim", w.clone(), &at_rim);
    for _ in 0..250 { w.step(&Input::default()); }
    on("bats that are gone", w, &|w| w.mobs.iter().all(|m| m.id != id || m.gone));
    let mut w = World::above(3, Delver::ALL[0]);
    for k in 0..200 { w.step(&about(k)); }
    on("the yard", w, &|w| w.is_above() && !w.floor.soil.is_empty());
    // What is hidden: a wall about to be opened, ore half dug, and rooms that tell of something.
    for what in ["hollow", "iron", "Statue", "ice", "Bled", "Charred", "Disarmed"] {
        let (mut w, at) = World::lab_secret(3, what);
        let a = (at.1 - w.player.y).atan2(at.0 - w.player.x);
        for k in 0..240 { w.player.lives = 90; w.step(&Input { mx: a.cos() * 0.5, my: a.sin() * 0.5, attack: k % 40 == 20, aim: Some(a), ..Default::default() }); }
        on(&format!("a secret: {what}"), w, &|_| true);
    }
    // Empty places on the belt, something owed, and lives lost to somebody with a name of his own.
    let mut w = World::lab(5);
    let p = &mut w.player;
    (p.items, p.gaps, p.owed, p.lives) = (vec![Item::Bomb, Item::Snare], 0b101, 2, 9);
    w.fate.losses.push(fate::Loss { by: format!("a rat, the {}th", 7).into(), depth: 1, cycle: 0, at: 3.5, lives: 1, iron: false, behind: true, past: false, stood: Some(Stuff::Oil) });
    w.fate.tried = gem_matter::bank::Pair::all().take(3).collect();
    on("places on the belt, and a loss", w, &|w| w.player.at(0).is_none() && w.player.at(3) == Some(Item::Snare) && w.fate.losses.len() == 1);
    // A coffer beaten on, with things in it.
    let mut w = World::lab(1);
    w.mobs.clear();
    w.floor.things.iter_mut().filter(|t| (t.x - 9.5).hypot(t.y - 5.5) < 2.5).for_each(|t| t.gone = true);
    w.lab_coffer(hoard::Whose::Thief, vec![secrets::What::Gem, secrets::What::Item(1), secrets::What::Word], 9.5, 5.5);
    (w.player.x, w.player.y) = (9.5, 6.6);
    for k in 0..70 { w.player.lives = 9; w.step(&Input { attack: k % 60 == 5, aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -0.7, ..Default::default() }); }
    on("a coffer that is beaten on", w, &|w| w.hoard.len() == 1 && w.props.iter().any(|p| p.thing == w.hoard[0].thing));
    // Part of a roof is down, the rest groans, and more is on its way.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.step(&Input::default());
    let v = [(6.5, 5.5), (12.5, 5.5), (6.5, 9.5), (12.5, 9.5)].map(|p| w.lab_pillar(p.0, p.1));
    (w.player.x, w.player.y) = (3.5, 11.5);
    let wait = |w: &mut World, n: u32, till: &dyn Fn(&World) -> bool| for _ in 0..n { if till(w) { break; } w.player.lives = 9; w.step(&Input::default()); };
    w.lab_give(v[0]);
    wait(&mut w, 600, &|w| !w.building.fallen.is_empty());
    on("a roof with a hole in it", w.clone(), &|w| !w.building.fallen.is_empty() && w.building.frames.iter().any(|f| !f.still));
    wait(&mut w, 300, &|_| false);
    w.lab_give(v[1]);
    wait(&mut w, 600, &|w| !w.building.falls.is_empty());
    on("a roof coming down", w, &|w| !w.building.falls.is_empty());
    // The same with bombs among the pillars, saved at every moment there is in a fall, as each of them comes.
    let stage = |w: &World, k: usize| shards(w).any(|l| l.shard.as_ref().unwrap().stage()[k]);
    let bay = |w: &World, loose: bool| w.building.falls.iter().any(|f| matches!(f.load, support::Load::Bay(_)) && f.loose == loose);
    let moments: [(&str, &dyn Fn(&World) -> bool); 9] = [
        ("pillars struck that have still to go over", &|w| w.save_felled() > 0),
        ("a pillar on its hinge", &|w| stage(w, 0)),
        ("a piece about to break", &|w| stage(w, 1)),
        ("pieces of one another in the air", &|w| shards(w).any(|l| l.shard.as_ref().unwrap().stage()[2] && !l.rests)),
        ("a stump in the ground and pieces in the air", &|w| shards(w).any(|l| l.shard.as_ref().unwrap().rooted) && shards(w).any(|l| !l.rests)),
        ("a bay that trickles", &|w| bay(w, false)),
        // A laid roof is no longer a bay once it lets go: it comes down as the grains it was laid of.
        ("a bay in the air", &|w| bay(w, true) || shards(w).any(|l| l.figure == gem_matter::Figure::RoofTile && !l.rests)),
        ("a bay down and another on its way", &|w| !w.building.fallen.is_empty() && !w.building.falls.is_empty()),
        ("a roof that settles", &|w| !w.building.fallen.is_empty() && w.building.falls.is_empty() && w.building.frames.iter().any(|f| !f.still)),
    ];
    let mut w = World::lab(5);
    w.mobs.clear();
    w.step(&Input::default());
    for x in [7.5, 9.5, 11.5] { for y in [5.5, 8.5] { w.lab_pillar(x, y); } }
    (w.player.x, w.player.y) = (3.5, 11.5);
    for x in [8.5, 10.5] { w.lab_bomb(x, 5.5); }
    let mut met = [false; 9];
    for k in 0..1800 {
        w.player.lives = 90;
        w.step(&Input::default());
        if k == 500 { w.lab_bomb(8.5, 8.5); w.lab_bomb(10.5, 8.5); }
        for (n, (what, is)) in moments.iter().enumerate() { if !met[n] && is(&w) { met[n] = true; on(what, w.clone(), is); } }
        if met.iter().all(|m| *m) { break; }
    }
    let never: Vec<&str> = moments.iter().zip(met).filter(|m| !m.1).map(|m| m.0.0).collect();
    // Poison: in a Harrier, in a rat, but in no guard, who is bone; in you and on your blade; a jar of it just broken, and balm beside.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_guard(9.5, 5.5, true);
    w.lab_beast(MobKind::Rat, 7.5, 5.5);
    w.lab_beast(MobKind::Harrier, 11.5, 5.5);
    let jar = w.lab_jar(Stuff::Venom, 6.5, 6.5);
    w.lab_pour(Stuff::Balm, 11.5, 7.5);
    w.lab_coat();
    w.step(&Input::default());
    w.lab_ill(0.6);
    w.lab_ill_me(0.5);
    (w.player.mends, w.player.lives) = (3., 9);
    w.lab_break(jar);
    on("poison just let loose", w.clone(), &|w| w.player.ill > 0.4 && w.player.mends > 0. && w.mobs.iter().filter(|m| m.body.ill > 0.).count() == 2);
    for k in 0..90 { w.player.lives = 9; w.step(&about(k)); }
    on("poison at work", w, &|w| w.player.ill > 0. && w.pools.cells.iter().any(|c| c.stuff == Stuff::Venom));
    // One that has lost its head, and feels its way about.
    let mut w = World::lab(5);
    (w.floor.things, w.floor.made) = Default::default();
    w.mobs.clear();
    w.lab_beast(MobKind::Bonehand, 9.5, 5.);
    let m = &mut w.mobs[0];
    (m.face, m.hp, m.max_hp, m.timer) = (std::f32::consts::FRAC_PI_2, 9, 9, 6.);
    m.set(Mode::Chase);
    (w.player.x, w.player.y) = (9.5, 9.5);
    for _ in 0..10 { w.player.lives = 9; w.step(&Input::default()); }
    w.mobs[0].strip(&[Zone::Head]);
    (w.player.x, w.player.y) = (15.5, 5.5);
    on("one that has just lost its head", w.clone(), &|w| w.mobs[0].blind());
    for _ in 0..600 { w.player.lives = 9; w.step(&Input::default()); }
    on("one that feels its way", w, &|w| w.mobs[0].blind() && w.mobs[0].mode == Mode::Chase);
    // Burnt, eaten, rusted and frosted, with some of it cut away since, and the frost half gone.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_guard(9.5, 5.5, true);
    let a = aim(&w, 11.5, 5.5, 0.4);
    let _ = w.lab_put(Put::Thing(ThingKind::Crate, 0), false, &a);
    w.step(&Input::default());
    let _ = w.lab_harm(Harm::Cut, 3, 0., None, &a);
    for (what, much) in [("Char", 0.6), ("Eaten", 0.5), ("Rust", 0.7), ("Frost", 0.9)] { w.lab_stain(what, much, (11.5, 5.5)); }
    for n in 0..4 { let a = aim(&w, 9.5, 5.5, 0.5 + n as f32 * 0.3); let _ = w.lab_harm(Harm::Cut, 1, 0.6, None, &a); for _ in 0..8 { w.player.lives = 9; w.step(&Input::default()); } }
    let has = |b: &ether::Body, k: usize| (0..b.skin.len()).any(|i| { let s = b.stain(i); [s.char, s.eaten, s.rust, s.rime][k] > 0 });
    let marks = |w: &World| [0, 1, 2, 3].map(|k| w.mobs.iter().map(|m| &m.body).chain(w.props.iter().map(|p| &p.body)).any(|b| has(b, k)));
    println!("char, eaten, rust, rime: {:?}", marks(&w));
    on("burnt, eaten, rusted and frosted", w, &|w| marks(w) == [true; 4] && w.mobs.iter().any(|m| (0..4).filter(|k| has(&m.body, *k)).count() > 1));
    // An odd place half way through whatever goes on there, and what is known of the others.
    let mut w = World::new(3, Delver::ALL[0]);
    let known = odd::Known { met: vec![odd::Odd::Lake, odd::Odd::Queue], last: vec![odd::Odd::Queue], dry: 2, bare: 3 };
    w.odds.draw = odd::Draw { what: Some(odd::Odd::Cloud), deep: 1 };
    let mut here = odd::Here::new(odd::Odd::Cloud, vec![1], { let r = &w.floor.rooms[1]; (r.cx as f32 + 0.5, r.cy as f32 + 0.5) });
    here.state = [0.25, -3., 7.5, 1.];
    (w.odds.known, w.odds.on, w.odds.here, w.odds.found) = (Some(known), Some(1), Some(here), vec![odd::Odd::Lake]);
    on("an odd place", w, &|w| w.odds.here.as_ref().is_some_and(|h| h.state[2] == 7.5) && w.odds.known.is_some());
    // A run that holds one of a kind further down, and a hungry blade that has waited for a while.
    let mut w = World::new(3, Delver::ALL[0]);
    w.odds.gift = gem_core::uniques::Gift { one: Some(gem_core::uniques::Unique::Rod), deep: 2, given: false };
    w.player.starved = 4.5;
    on("one of a kind", w, &|w| w.odds.gift.deep == 2 && w.player.starved == 4.5);
    // A bell that has been struck.
    let (mut w, at) = World::lab_secret(3, "Bell");
    for t in &mut w.floor.things { if t.kind != ThingKind::Wonder && (t.x - at.0).hypot(t.y - at.1) < 3. { t.gone = true; } }
    let p = &mut w.player;
    (p.x, p.y, p.face) = (at.0, at.1 + 1.2, -std::f32::consts::FRAC_PI_2);
    for k in 0..60 { let a = w.player.face; w.player.lives = 9; w.step(&Input { attack: k == 0, aim: Some(a), ..Default::default() }); }
    on("a bell that has been struck", w, &|w| w.wonder.as_ref().is_some_and(|m| m.rung == 1));
    // Rain on a wood that burns.
    let mut w = World::lab_glade(3, sky::Weather { hour: 15., cloud: 1., rain: 1., wind: 5., warm: 12., ..Default::default() });
    w.lab_light(w.player.x + 3., w.player.y);
    w.lab_pour(Stuff::Water, w.player.x, w.player.y + 2.);
    for k in 0..200 { w.player.lives = 9; w.step(&about(k)); }
    on("a glade in the rain", w, &|w| w.sky.on && w.sky.soaked > 0. && !w.pools.cells.is_empty() && w.green.tufts.iter().any(|t| t.high > 0. && t.worn > 0.));
    // A blade alight from the tip on; a dart in the air; crumbs along a wall that somebody has blown at; and two who stand guard and talk.
    let mut w = World::lab(5);
    w.mobs.clear();
    let k = w.player.weapon as usize;
    w.player.gear.bound.coats[k] = Some(craft::Coat { stuff: Stuff::Oil, left: 1 });
    w.lab_blade();
    for _ in 0..30 { w.step(&Input::default()); }
    on("a blade alight", w, &|w| (1..blaze::LONG as u32).contains(&w.player.gear.blaze.lit.count_ones()));
    let mut w = World::lab(5);
    w.mobs.clear();
    for t in &mut w.floor.things { if t.kind != ThingKind::Brazier { t.gone = true; } }
    let i = w.floor.add_thing(ThingKind::Dart, 9.5, 7.5, 0).id;
    assert!(w.machine_for(i), "no wall to shoot from");
    (w.player.x, w.player.y) = (9.5, 10.5);
    (w.floor.things[i].state, w.floor.things[i].t) = (1, 0.);
    for _ in 0..60 { if !w.darts().is_empty() { break; } w.step(&Input::default()); }
    on("a dart in the air", w, &|w| !w.darts().is_empty());
    let mut w = World::new(7, Delver::ALL[0]);
    let (had, at) = (w.floor.crumbs.lie.len(), w.floor.crumbs.lie[0].tile as i32);
    w.lab_bomb((at % w.floor.w) as f32 + 0.5, (at / w.floor.w) as f32 + 0.5);
    for _ in 0..200 { w.step(&Input::default()); }
    on("crumbs that were blown at", w, &|w| (1..had).contains(&w.floor.crumbs.lie.len()));
    let mut w = (0..40).map(|seed| World::new(seed, Delver::ALL[0])).find(|w| w.pair.is_some()).expect("two who stand guard");
    for _ in 0..200 { w.step(&Input::default()); }
    on("two who talk", w, &|w| w.pair.is_some());
    // Sand that runs and that water wells up in; quicklime half slaked; what is thrown and in the air; a trap held down by a weight.
    let bare = || { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w };
    let mut w = bare();
    w.lab_pit(8, 5, 3, 3, 1.);
    for _ in 0..4 { for (x, y) in [(8.8, 5.8), (10.2, 7.2)] { w.lab_pour(Stuff::Sand, x, y); } for _ in 0..30 { w.step(&Input::default()); } }
    for k in 0..36 { w.lab_spring(8.25 + (k % 6) as f32 * 0.5, 5.25 + (k / 6) as f32 * 0.5, 0.05); }
    for _ in 0..200 { w.step(&Input::default()); }
    w.lab_pour(Stuff::Sand, 9.5, 6.5);
    for _ in 0..5 { w.step(&Input::default()); }
    on("wet sand that runs", w, &|w| w.pools.awake() > 0 && w.pools.cells.iter().any(|c| c.stuff == Stuff::Sand && c.wet > 0.));
    let mut w = bare();
    w.lab_pour(Stuff::Quicklime, 9.5, 6.5);
    for _ in 0..180 { w.step(&Input::default()); }
    w.lab_pour(Stuff::Water, 9.5, 7.8);
    for _ in 0..600 { if w.pools.cells.iter().any(|c| c.stuff == Stuff::Lime) { break; } w.step(&Input::default()); }
    on("quicklime half slaked", w, &|w| [Stuff::Quicklime, Stuff::Lime].iter().all(|s| w.pools.cells.iter().any(|c| c.stuff == *s)) && w.pools.cells.iter().any(|c| c.stuff == Stuff::Quicklime && c.warm > 100.));
    let mut w = bare();
    (w.player.items, w.player.gaps, w.player.slots) = (vec![Item::Bomb], 0, 16);
    w.step(&Input::default());
    w.step(&Input { aim: Some(0.), pitch: -(1.35f32 / 4.).atan(), slot: 1, toss: true, ..Default::default() });
    for _ in 0..12 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
    on("a thing thrown", w, &|w| w.player.items.is_empty() && w.lost.iter().any(|l| l.goods().is_some() && !l.rests));
    let mut w = bare();
    let i = w.floor.add_thing(ThingKind::Spikes, 9.5, 7.5, 0).id;
    for k in 0..60 { let mut g = w.grain_for_tools(Stuff::Stone); (g.x, g.y, g.h) = (9.19 + (k % 8) as f32 * 0.09, 7.19 + (k / 8) as f32 * 0.09, 0.1); w.grains.push(g); }
    for _ in 0..60 { w.step(&Input::default()); }
    w.lab_guard(9.5, 7.5, false);
    for _ in 0..120 { for m in &mut w.mobs { m.set(Mode::Stagger); m.timer = 9.; (m.x, m.y) = (9.5, 7.5); } w.step(&Input::default()); }
    on("a trap held down by a weight", w, &|w| w.floor.things[i].on && w.mobs.iter().any(|m| m.mode != Mode::Dead));
    // Snow on the roof of a shed that is too rotten for it, with a fire below.
    let mut w = World::lab_glade(3, sky::Weather { hour: 12., cloud: 0.5, rain: 0., snow: 0.4, mist: 0., wind: 1., warm: -5. });
    let s = glade::SHED;
    w.lab_snow(0., 1., 1.);
    w.lab_rots(s.0, s.1, 0.47);
    w.lab_light(s.0, s.1);
    for _ in 0..60 { w.step(&Input::default()); }
    on("snow on a roof", w, &|w| w.snow.roofs.all.len() > 1 && w.roof_snow(w.floor.idx(s.0, s.1)) > 0.);
    // A stone whose joints have been opened, a little here and all round there, so that it is about to fall.
    for by in [0.3, 1.] {
        let mut w = World::lab_walls(5, Biome::Stone, 2);
        for _ in 0..30 { w.step(&Input::default()); }
        let (_, joints) = w.floor.stands_at([7.05, 8.5, 1.2]).expect("there is a wall");
        for j in joints.iter().filter(|j| j.to.is_some()) { w.joint_opens(j, by); }
        for _ in 0..5 { w.step(&Input::default()); }
        on("a stone with open joints", w, &|w| w.floor.stands_at([7.05, 8.5, 1.2]).is_some_and(|(_, j)| j.iter().any(|j| j.to.is_some() && j.open >= by)));
    }
    // What a creature has on its mind.
    use life::{drives, herd, senses};
    let mut w = World::lab(5);
    w.mobs.clear();
    let id = w.lab_beast(MobKind::Rat, 9.5, 5.5);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    (m.soul.hungry, m.soul.aim, m.soul.home, m.soul.with) = (0.7, drives::Aim::Gather, Some((8.5, 4.5)), Some(id));
    m.soul.mark = Some(senses::Mark { x: 7.5, y: 5.5, at: 1., by: senses::Sense::Nose, of: senses::Of::Cry(herd::Word::Food), id: 3, sure: 0.4 });
    w.life.cries.push(herd::Cry { x: 7.5, y: 5.5, by: id, kind: MobKind::Rat, word: herd::Word::Food, about: Some((8., 6.)), r: 6. });
    on("a rat with something on its mind", w, &|w| w.mobs.iter().any(|m| m.soul.mark.is_some()) && w.life.cries.len() == 1);
    // Somebody who was struck, which the codex keeps.
    let mut w = World::lab(6);
    w.mobs.clear();
    w.lab_beast(MobKind::Rat, w.player.x + 0.9, w.player.y);
    for k in 0..120 { w.player.lives = 9; w.step(&Input { attack: k % 30 == 5, aim: Some(0.), ..Default::default() }); }
    on("a blow the codex keeps", w, &|w| w.codex != Default::default());
    // Between two times round, before anybody has chosen.
    let mut w = World::new(3, Delver::ALL[0]);
    w.phase = Phase::Crossroads;
    on("at the crossroads", w, &|w| w.phase == Phase::Crossroads);
    // The people above on their way at noon, one of them hurt, and a dive they have heard of.
    let mut w = World::above(7, Delver::ALL[0]);
    (w.home.folk[0], w.home.last) = (home::Regard { met: true, told: true, dealt: true, sore: 2 }, Some(home::Last { fate: home::Fate::Lost, depth: 3, who: Delver::ALL[1] }));
    w.home.gone = vec![home::Gone { end: w.home.last.unwrap(), by: Some(Stuff::Bone) }];
    w.shown = house::Shown { meetings: 9, deeds: vec![Deed::ALL[0]] };
    w.sky.wait_till(12.);
    for _ in 0..200 { w.step(&Input::default()); }
    on("people above", w, &|w| w.home.folk[0].met && w.shown.meetings == 9 && w.sky.ahead > 0. && w.mobs.iter().filter(|m| folk::is(m.kind)).count() > 1);
    // Bone in blood, which has been answered once and is not said again; a roof that cracked and held.
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (9.5, 8.5);
    w.lab_edge(Stuff::Bone);
    w.lab_pour(Stuff::Blood, 9.5, 7.3);
    for k in 0..80 { w.step(&Input { attack: k == 0, aim: Some(-std::f32::consts::FRAC_PI_2), pitch: -((EYE_H - 0.1) / 1.2).atan(), ..Default::default() }); }
    (w.building.held, w.building.eased) = (vec![w.floor.idx(9.5, 5.5)], w.time);
    on("bone tried in blood", w, &|w| w.notice.contains("leave each other alone") && w.building.held.len() == 1);
    // Somebody soaked and somebody frozen, a barrel full of oil, and what has been cut off the one that is wet.
    let mut w = World::lab(5);
    w.mobs.clear();
    for (x, deed) in [(9.5, soaking::Deed::Soak(Stuff::Water)), (12.5, soaking::Deed::Freeze)] { w.lab_beast(MobKind::Bonehand, x, 6.); assert!(w.lab_damp(deed, x, 6., 0.4, 1.2) > 0); }
    let i = w.lab_rest(ThingKind::Barrel, 6.5, 6.5);
    let of = w.floor.things[i].id;
    assert!(w.lab_damp(soaking::Deed::Soak(Stuff::Oil), 6.5, 6.5, 0.4, 9.) > 0);
    for _ in 0..40 {
        w.player.lives = 9;
        w.step(&Input::default());
        if w.lost.iter().any(|l| l.body.damped()) { break; }
        let (x, y) = (w.mobs[0].x, w.mobs[0].y);
        for h in 1..16 { let a = aim(&w, x, y, h as f32 * 0.1); if w.lab_harm(Harm::Cut, 3, 1.2, Some(Zone::ArmR), &a).is_ok() { break; } }
    }
    on("wet, frozen and full of oil", w, &|w| w.mobs.iter().filter(|m| m.body.damped() && m.body.dampens()).count() > 1 && w.lost.iter().any(|l| l.body.damped()) && w.prop(of).is_some_and(|p| p.body.damped()));
    // Everything that can be the matter with the player, on the full setting.
    let mut w = World::lab(5);
    w.set_bites(wounds::Bites::Full);
    for (a, much) in wounds::Ail::ALL.into_iter().zip([0.9, 0.7, 0.5, 0.8, 0.6]) { w.lab_wound(a, much); }
    for k in 0..90 { w.player.lives = 9; w.step(&about(k)); }
    on("wounded all over", w, &|w| w.player.wounds.bites == wounds::Bites::Full && wounds::Ail::ALL.iter().all(|a| w.player.wounds.of(*a) > 0.));
    // A cinder that has half set; and what the others have in mind who change.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_beast(MobKind::Cinder, 9.5, 6.);
    for k in 0..240 { w.player.lives = 9; if k % 20 == 0 { let (x, y) = (w.mobs[0].x, w.mobs[0].y); w.lab_pour(Stuff::Water, x, y); } w.step(&Input::default()); if w.mobs[0].wits.turn.set > 0.1 { break; } }
    w.lab_light(12.5, 6.5);
    w.step(&Input::default());
    on("a cinder that sets", w, &|w| w.mobs.iter().any(|m| (0.01..1.).contains(&m.wits.turn.set)) && !w.fires.is_empty());
    let mut w = World::lab(5);
    w.mobs.clear();
    for (k, x) in [(MobKind::Prism, 6.5), (MobKind::Briar, 9.5), (MobKind::Mimic, 12.5), (MobKind::Wick, 14.5)] { w.lab_beast(k, x, 5.5); }
    for k in 0..60 { w.player.lives = 90; w.step(&about(k)); }
    let at = w.time;
    for m in &mut w.mobs { let t = &mut m.wits.turn; (t.grows_at, t.cracks_at, t.root, t.root_at, t.known) = (at + 3., at + 1., Some((8.5, 8.5)), at + 2., true); }
    on("a prism, a briar, a mimic and a wick", w, &|w| w.mobs.len() == 4 && w.mobs.iter().all(|m| m.wits.turn.known && m.wits.turn.root.is_some()));
    // The Warden in the middle of counting.
    let mut w = World::new(1, Delver::ALL[0]);
    w.player.gems = 9;
    let mut heard = 0.;
    for _ in 0..60 * 200 { w.player.lives = 9; w.events.clear(); w.step(&Input::default()); if let Some(e) = w.events.iter().find(|e| e.kind == Ev::Knock) { heard = e.n; } if heard == 4. { break; } }
    on("the Warden at its fourth knock of nine", w, &|_| heard == 4.);
    // A drop on its way down from the roof of a cistern.
    let falls = |w: &World| w.grains.iter().any(|g| g.stuff == Stuff::Water && g.h > 0.5 && g.vh < 0.);
    let w = (3..40).find_map(|seed| {
        let mut w = World::lab_room(seed, made::Made::Cistern);
        w.mobs.clear();
        for _ in 0..60 * 20 { if falls(&w) { return Some(w); } w.step(&Input::default()); }
        None
    }).expect("a cistern that drips where one stands");
    on("a drop from the roof", w, &falls);
    // The ground has gone, with somebody hurt, a gem and a piece of somebody on it, and none of them has landed yet; and the player after them.
    let mut w = (1..200).map(|s| World::new(s, Delver::ALL[0])).find(|w| w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).count() > 1).expect("one in two hundred has some");
    w.mobs.clear();
    let slabs: Vec<(usize, f32, f32)> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).map(|t| (t.id, t.x, t.y)).collect();
    let (i, x, y) = slabs[0];
    w.lab_beast(MobKind::Bonehand, x, y);
    w.step(&Input::default());
    let id = w.mobs[0].id;
    let gone = |w: &World| ground::open(&w.floor.things[i]);
    let mut on_it = false;
    for k in 0..1200 {
        if gone(&w) && !w.fallen.is_empty() { break; }
        if let Some(m) = w.mobs.iter_mut().find(|m| m.id == id && !m.gone) { (m.x, m.y, m.hp) = (x, y, 60); m.set(Mode::Stagger); m.timer = 99.; }
        if !on_it {
            let (px, py) = (w.player.x, w.player.y);
            (w.player.x, w.player.y) = (x + 1.2, y);
            for h in 1..16 { let a = aim(&w, x, y, h as f32 * 0.1); if w.lab_harm(Harm::Cut, 1, 1.2, Some(Zone::ArmR), &a).is_ok() { break; } }
            (w.player.x, w.player.y) = (px, py);
            if let Some(l) = w.lost.first_mut() { let by = V(x - l.at.0, y - l.at.1, 0.); for p in &mut l.parts { p.at = p.at + by; } l.at = l.at + by; on_it = true; let mut t = w.floor.things[i].clone(); (t.id, t.kind, t.n, t.state) = (w.floor.things.len(), ThingKind::Gem, 1, 0); w.floor.things.push(t); }
        }
        w.player.lives = 9;
        w.step(&if k % 2 == 0 { Input::default() } else { Input { aim: Some(1.), ..Default::default() } });
    }
    use ground::What;
    let has = |w: &World| [w.fallen.iter().any(|f| matches!(&f.what, What::Mob { body, .. } if !body.skin.is_empty())), w.fallen.iter().any(|f| matches!(f.what, What::Thing(ThingKind::Gem, _))), w.fallen.iter().any(|f| matches!(f.what, What::Piece(_)))];
    println!("fallen: {:?}", w.fallen);
    on("what the ground took with it", w.clone(), &|w| has(w) == [true; 3]);
    let (j, x, y) = *slabs.iter().rfind(|s| !ground::open(&w.floor.things[s.0])).expect("some of it still stands");
    for _ in 0..1200 { if w.floor.things[j].state == ground::GOING { break; } w.player.lives = 9; (w.player.x, w.player.y) = (x, y); w.step(&Input::default()); }
    let mut below = 0;
    let end = plays_on(w.clone(), 12., "the ground going under the player", |w, _| { below = w.depth; Input::default() });
    assert!((below, end.phase) == (2, Phase::Play) && end.mobs.iter().any(|m| m.kind == MobKind::Bonehand && m.hp < m.max_hp || !m.body.skin.is_empty()), "nobody fell: {below}");
    on("the ground going under the player", w, &|w| w.depth == 1 && w.floor.things[j].state == ground::GOING && has(w) == [true; 3]);
    // Off a gallery, and somebody else on it.
    let mut w = World::lab_levels(7);
    w.lab_beast(MobKind::Bonehand, 14.5, 3.5);
    w.lab_stand(12.5, 3.5);
    for _ in 0..46 { w.step(&Input { my: 1., aim: Some(std::f32::consts::FRAC_PI_2), ..Default::default() }); }
    on("in the air off a gallery", w.clone(), &|w| w.floor.tall && !w.floor.treads.is_empty() && w.player.vz < 0. && w.player.z > 0.5 && w.mobs.iter().any(|m| m.z > 1.));
    for _ in 0..60 { if w.player.vz == 0. { break; } w.step(&Input::default()); }
    on("just come down", w, &|w| w.player.vz == 0. && w.player.z < 0.);
    // Bars that a weight on the pan has begun to lift.
    let (mut w, bars, pan) = World::lab_cage(5, Stuff::Iron);
    (w.player.x, w.player.y) = (7.5, 5.5);
    for _ in 0..200 { w.step(&Input::default()); if w.floor.things[bars].t > 0. { break; } }
    on("somebody on the pan", w, &|w| w.floor.things[pan].state > 0 || w.floor.things[bars].t > 0.);
    // Snow, and a place that the ground keeps free of it.
    let mut w = World::lab_glade(3, sky::Weather { hour: 12., cloud: 1., snow: 1., warm: -6., ..Default::default() });
    let (x, y) = (w.player.x, w.player.y);
    w.sky_warms(x + 2., y, 3.);
    for k in 0..200 { w.step(&about(k)); }
    on("a warm place in the snow", w, &|w| w.sky.hearth(x + 2., y) > 0.);
    // The shopkeeper has had what he was short of, and has paid.
    let mut w = World::new(404, Delver::Vagrant);
    w.mobs.clear();
    let t = w.floor.things.iter().find(|t| t.kind == ThingKind::Shopkeeper).expect("a shop").clone();
    let a = (0..16).map(|k| k as f32 * std::f32::consts::TAU / 16.).find(|a| nav::ray(&w.floor, t.x, t.y, *a, 1.4) >= 1.3 && w.floor.tile(t.x + a.cos() * 1.1, t.y + a.sin() * 1.1).open()).expect("room in front of him");
    (w.player.x, w.player.y) = (t.x + a.cos() * 1.1, t.y + a.sin() * 1.1);
    for o in &mut w.floor.things { if o.kind == ThingKind::Stand { o.gone = true; } }
    let of = w.wanted().expect("he wants something");
    w.lab_store(of.stuff, of.grains as u16);
    for k in 0..6 { w.step(&Input { aim: Some(a + std::f32::consts::PI), use_: k == 3, ..Default::default() }); }
    on("a commission that is paid", w, &|w| w.wanted().is_none() && w.player.gems > 0);
    // A wall with a hole in it: what is over it hangs, and then comes down.
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    w.lab_blocks_out(7, 8, 0., 0.5);
    for _ in 0..20 { w.step(&Input::default()); }
    on("a wall with a hole at its foot", w.clone(), &|w| w.floor.walls.at(7, 8).is_some() && w.lost.len() + w.floor.walls.of.len() > 0);
    for _ in 0..60 { w.step(&Input::default()); }
    on("blocks on their way down", w, &|w| !w.lost.is_empty());
    // A bridge with too many on it, and one somebody has begun to cut.
    let mut w = World::lab_levels(7);
    w.mobs.clear();
    for k in 0..9 { let id = w.lab_guard(11.5 + 0.8 * (k + 1i32).div_euclid(2) as f32 * if k % 2 == 0 { 1. } else { -1. }, 10.5, false); let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap(); m.z = heights::STOREY; m.set(Mode::Sleep); }
    let planks = w.floor.decks.len();
    for _ in 0..40 { w.step(&Input::default()); }
    on("a bridge that is asked too much", w.clone(), &|w| w.floor.decks.len() == planks && w.deck_shares().iter().any(|s| s.1 > 0.3));
    for _ in 0..1200 { if w.floor.decks.len() < planks { break; } w.step(&Input::default()); }
    on("a bridge that goes", w, &|w| w.floor.decks.len() < planks && !w.floor.decks.is_empty());
    // Both with a shield, and it takes blows.
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.lives, w.player.max_lives) = (99, 99);
    w.lab_shield(None);
    let id = w.lab_guard(w.player.x + 1.2, w.player.y, false);
    w.lab_shield(Some(id));
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    (m.max_hp, m.hp) = (99, 99);
    m.set(Mode::Chase);
    for k in 0..240 { w.step(&Input { aim: Some(0.), attack: k % 40 == 10, ..Default::default() }); }
    on("shields that have taken blows", w, &|w| w.player.gear.shield.as_ref().is_some_and(|b| !b.skin.is_empty()) && w.mobs[0].shield.is_some());
    // Blades: one snapped, one charred, one without its head, and one that went into water hot.
    let mut w = World::lab(5);
    use snaps::{Blade, Broke};
    w.player.weapons = Weapon::MADE.to_vec();
    w.player.gear.blades[..3].copy_from_slice(&[Blade { broke: Broke::Snapped, ..Default::default() }, Blade { char: 0.4, ..Default::default() }, Blade { broke: Broke::Headless, ..Default::default() }]);
    on("blades that are no longer whole", w, &|w| w.player.gear.blades.iter().filter(|b| **b != Blade::default()).count() == 3);
    // One that a bath has made hard, and one that is in the fire.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.player.weapons = Weapon::MADE.to_vec();
    (w.player.x, w.player.y) = (9.5, 8.5);
    let i = w.floor.add_thing(ThingKind::Brazier, 9.5, 7.4, 0).id;
    w.floor.things[i].on = true;
    w.player.gear.irons.temper[Weapon::Spear as usize] = gem_matter::temper::quenched(Stuff::Iron, 200, Stuff::Water).unwrap();
    let up = Input { aim: Some(-std::f32::consts::FRAC_PI_2), ..Default::default() };
    w.step(&up);
    w.work_bench(craft::Work::Glow).unwrap();
    for _ in 0..60 { w.step(&up); }
    on("a blade in the fire and one that has been hardened", w, &|w| w.player.gear.irons.heat[0] > 40. && w.player.gear.temper(Weapon::Spear).hard());
    // Limbs of iron and of stone, hot and brittle, and oil for blood.
    let mut w = World::lab(5);
    for (p, s, n) in [(limbs::Place::Hands, Stuff::Iron, 1.), (limbs::Place::Legs, Stuff::Stone, 0.6), (limbs::Place::Blood, Stuff::Oil, 0.8)] { w.lab_limb(p, s, n); }
    w.lab_limb_is(limbs::Place::Hands, 180., 0.5);
    on("limbs of other stuff", w, &|w| w.player.limbs.all().count() == 3 && w.player.limbs.of(limbs::Place::Hands).is_some_and(|l| l.heat > 100. && l.frail > 0.));
    // Snow and leaves on the ground, with the wind in them and somebody walking through.
    let mut w = World::lab_glade(3, sky::Weather { hour: 21., cloud: 0.2, wind: 6., warm: -2., snow: 0.6, ..Default::default() });
    w.lab_snow(0.3, 0.6, 0.8);
    for i in 0..8 { for j in 0..8 { w.lab_litter(w.player.x + 1. + i as f32 * 0.25, w.player.y + j as f32 * 0.25, 200, 1); } }
    for k in 0..300 { w.step(&about(k)); }
    on("snow and leaves on the ground", w, &|w| w.snow.all > 0 && w.snow.cells.iter().any(|c| c.packed > 0));
    // A thaw, with more water than the ground drinks on its way to the hollows.
    let mut w = World::lab_glade(3, sky::Weather { hour: 12., cloud: 0.5, warm: 5., ..Default::default() });
    w.lab_snow(0.3, 0.6, 0.8);
    for _ in 0..4200 { w.step(&Input::default()); }
    on("a thaw", w, &|w| w.snow.all > 0 && w.pools.all_of(Stuff::Water) > 1.);
    // Ice on the pond, and somebody on it.
    let mut w = World::lab_glade(3, sky::Weather { hour: 12., warm: -6., ..Default::default() });
    w.lab_ice(0.6);
    (w.player.x, w.player.y) = (31.5, 15.5);
    for k in 0..120 { w.step(&about(k)); }
    on("ice that cracks", w, &|w| w.lake.sheets.iter().any(|s| s.thick > 0.) && w.lake.sheets.iter().any(|s| s.cracked > 0.));
    let mut w = World::lab_land(7);
    w.lab_year(3.);
    for k in 0..120 { w.step(&about(k)); }
    on("the land in autumn", w, &|w| w.litter.all > 10_000 && (0..w.floor.things.len()).any(|i| w.leaves.of(i) < 1.));
    // The dusk of a warm day, with fireflies out.
    let mut w = World::lab_glade(3, sky::Weather { hour: 20., warm: 16., ..Default::default() });
    for k in 0..120 { w.step(&about(k)); }
    on("fireflies", w, &|w| w.flies.swarms.iter().any(|s| s.out > 0.));
    // A slab with three heaps, and one that somebody has taken from.
    let mut w = World::lab(5);
    w.mobs.clear();
    (w.player.x, w.player.y) = (9.5, 7.5);
    w.lab_slab(9.5, 6.4, &[Stuff::Iron, Stuff::Bone, Stuff::Stone]);
    for _ in 0..100 { w.step(&Input::default()); }
    on("three heaps on a slab", w.clone(), &|w| w.slab_open());
    let s = w.slab_spot(0).unwrap();
    let a = Some((s.1 - w.player.y).atan2(s.0 - w.player.x));
    for use_ in [false, true, false] { w.step(&Input { aim: a, pitch: -0.4, use_, ..Default::default() }); }
    on("a hand that has just been taken from a slab", w, &|w| !w.slab_open() && w.player.limbs.all().count() == 1);
    // Water with a charge still in it.
    let mut w = World::lab(5);
    for _ in 0..3 { w.lab_pour(Stuff::Water, 9.5, 5.6); }
    for _ in 0..60 { w.step(&Input::default()); }
    w.lab_arc(9.5, 5.6);
    on("water that is live", w, &|w| w.live(9.5, 5.6));
    // A room that is nearly safe, one that is, and one that is no longer.
    let mut w = (0..200u32).find_map(|n| {
        let mut w = World::new(n.wrapping_mul(0x9e37_79b1), Delver::ALL[0]);
        w.mobs.clear();
        for t in &mut w.floor.things { if is_hearth(t) { t.state = TENDED; } }
        let r = w.floor.rooms.iter().find(|r| r.kind == RoomKind::Normal && w.asks(r.id).all())?.id;
        let i = (0..w.floor.tiles.len()).find(|&i| w.floor.room_at[i] == r as i16 && w.floor.flags[i] & SOLID == 0)?;
        (w.player.x, w.player.y) = ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5);
        (w.player.lives, w.player.max_lives) = (99, 99);
        for _ in 0..30 { w.step(&Input::default()); }
        (w.haven.room == r as i32 && w.haven.level > 0. && !w.haven.holds).then_some(w)
    }).expect("some room can be made safe");
    on("a room that is nearly safe", w.clone(), &|w| w.haven.level > 0. && !w.haven.holds);
    for _ in 0..60 * 60 { if w.haven.holds { break; } w.step(&Input::default()); }
    on("a room that is safe", w.clone(), &|w| w.haven.holds && w.haven.told);
    let r = w.haven.room as usize;
    for t in &mut w.floor.things { if t.room == r && is_hearth(t) { t.on = false; } }
    for _ in 0..60 { w.step(&Input::default()); }
    on("a room whose fire has gone out", w, &|w| w.haven.wavers());
    // Between two floors, with somebody at the door above, before the coal is burnt and after.
    let mut w = (0..20u32).map(|n| World::lab_landing(n, 2)).find(|w| w.landing.on).expect("there is rock somewhere");
    for _ in 0..30 { w.step(&Input::default()); }
    on("on a landing", w.clone(), &|w| w.landing_waits());
    let i = w.floor.things.iter().position(|t| t.kind == ThingKind::Forge && t.room == w.landing.room).unwrap();
    let (x, y, f) = { let t = &w.floor.things[i]; (t.x, t.y, t.face) };
    (w.player.x, w.player.y) = (x + f.cos(), y + f.sin());
    for use_ in [false, true, false] { w.step(&Input { aim: Some((-f.sin()).atan2(-f.cos())), use_, ..Default::default() }); }
    for _ in 0..60 { w.step(&Input::default()); }
    on("a landing with its coal burnt", w, &|w| w.floor.things.iter().any(|t| t.kind == ThingKind::Scuttle && t.n == 0) && w.haven.level > 0.);
    // Up to the knees in quicksand that wells up under them, with gravel sunk into it.
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_pit(8, 5, 3, 3, 2.);
    for _ in 0..12 { for k in 0..9 { w.lab_pour(Stuff::Sand, 8.5 + (k % 3) as f32, 5.5 + (k / 3) as f32); } for _ in 0..30 { w.step(&Input::default()); } }
    w.lab_pour(Stuff::Gravel, 8.5, 5.5);
    for k in 0..36 { w.lab_spring(8.25 + (k % 6) as f32 * 0.5, 5.25 + (k / 6) as f32 * 0.5, 0.3); }
    for _ in 0..90 * 60 { if w.quick(9.5, 6.5) > 0.6 { break; } w.step(&Input::default()); }
    (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 6.5, 9.5, 6.5);
    for _ in 0..180 { w.step(&Input::default()); }
    on("somebody in quicksand", w, &|w| w.mire.me() > 0.2);
    println!("{done} set-ups");
    assert!(never.is_empty(), "a fall without these: {never:?}");
    assert!(wrong.is_empty(), "these do not stand as they say, or are not kept: {wrong:#?}");
}

/// A stream with a slick alight on it, slag thrown in for a dam and a crate on its way; and the one on the land, crossed on foot.
#[test]
fn running_water_is_kept_as_it_runs() {
    let mut w = World::lab_falls(1);
    let r = *w.streams.reaches.iter().filter(|r| !r.pool && !r.top).nth(2).unwrap();
    let (x, y) = ((r.at as i32 % w.floor.w) as f32 + 0.5, (r.at as i32 / w.floor.w) as f32 + 0.5);
    w.lab_pour(Stuff::Oil, x, y);
    for k in 0..90 { if k == 40 { w.lab_light(x, y); } w.step(&Input::default()); }
    assert!(!w.streams.adrift.is_empty());
    for _ in 0..6 { w.lab_pour(Stuff::Slag, x, y); }
    let w = plays_on(w, 20., "a stream with things in it", |_, k| about(k));
    // Whoever says it runs on from where there is nothing is not believed.
    for lie in [|w: &mut World| w.streams.reaches[0].at = u32::MAX, |w: &mut World| w.streams.reaches[0].to = Some(9999), |w: &mut World| w.floor.springs[0].x = -4] { let mut w = w.clone(); lie(&mut w); assert!(World::save_unpack(&w.save_pack()).0.is_none()); }
    let mut w = World::lab_land(7);
    (w.player.x, w.player.y) = (82.5, 32.8);
    let mut w = plays_on(w, 10., "the stream on the land", |_, k| about(k));
    w.lab_ice(0.65);
    let (x, y) = w.streams.falls.iter().find(|f| f.drop() > 10.).expect("the great fall").lands();
    for _ in 0..4 { w.lab_strikes_ice(x, y, 0.5); }
    let w = plays_on(w, 3., "a waterfall with ice broken away from it", |_, k| about(k));
    assert!(w.streams.falls.iter().any(|f| f.ice > 0.));
}

/// What the place above remembers is kept beside the run and is newer than it: whoever has cleared it does not get it back from a save.
/// In the middle of a storm, with a fire under it: clouds that pour, are charged, and are warm in one place.
#[test]
fn clouds_are_taken_up_as_they_hung() {
    let storm = sky::Weather { hour: 13., cloud: 0.95, rain: 0.9, snow: 0., mist: 0., wind: 3., warm: 12. };
    let mut w = World::lab_glade(3, storm);
    let full = |w: &World| w.clouds.pours.contains(&true) && w.clouds.charge.iter().any(|c| *c > 0) && w.clouds.warm.iter().any(|c| *c > 0);
    for k in 0..7200 { if k % 60 == 0 { w.lab_light(20.5, 20.5); } if k > 1200 && full(&w) { break; } w.step(&Input::default()); }
    assert!(full(&w), "no storm to put away");
    plays_on(w, 40., "a storm over a fire", |_, k| about(k));
}
#[test]
fn what_is_kept_of_the_place_above_goes_before_what_a_save_says() {
    let mut w = World::above(7, Delver::ALL[0]);
    w.home.folk[0].met = true;
    w.shown.meetings = 9;
    let text = w.save_exact();
    let own = World::resume(&text).unwrap();
    assert_eq!((own.home.folk[0].met, own.shown.meetings), (true, 9), "nobody says otherwise");
    let mut home = home::Home::default();
    home.folk[1].sore = 2;
    for text in [text.clone(), of_another_build(&text)] {
        let r = World::resume_as(&text, home.clone(), house::Shown { meetings: 4, deeds: vec![] }).unwrap();
        assert_eq!((&r.home, r.shown.meetings), (&home, 4));
    }
}

/// Whatever is legal has to pass: a save that is refused is a run that is gone. Every second of many runs, on every floor, in the
/// yard and a second time round, and every time anything begins that was not going on before.
#[test]
fn every_save_on_the_way_can_be_read() {
    let all = gem_asked::all("coverage of every floor over 48 runs");
    let results = gem_asked::map(0..4, |t| {
        let (mut read, mut floors, mut wrong) = (0, [0; 5], std::collections::BTreeMap::new());
        for n in (0..if all { 48u32 } else { 6 }).filter(|n| n % 4 == t) {
            let seed = n.wrapping_mul(0x9e37_79b1) ^ 77;
            let who = Delver::ALL[n as usize % Delver::ALL.len()];
            let mut w = match n % 6 {
                4 => World::above(seed, who),
                5 => { let mut w = World::new(seed, who); w.phase = Phase::Crossroads; if n % 12 == 5 { w.face_crown() } else { w.continue_cycle() } w }
                d => { let w = World::new(seed, who); let at = w.checkpoint().replacen("depth=1", &format!("depth={}", d.max(1)), 1); World::resume(&at).unwrap() }
            };
            let (mut bot, mut was) = (Bot::new(n % 3 != 0), [false; 11]);
            for k in 0..(150. / DT) as u32 {
                let is = now(&w);
                if (k % 60 == 0 || is != was && k % 7 == 0) && w.player.lives > 0 && !matches!(w.phase, Phase::Won | Phase::Lost) {
                    let no = match World::resume(&w.save_exact()) { None => Some(w.save_why_not()), Some(r) => w.save_differs(&r) };
                    if let Some(no) = no { wrong.entry(no).or_insert_with(|| format!("run {n}, seed {seed}, floor {}, {k} steps on, {:?}", w.depth, w.phase)); }
                    read += 1;
                    floors[w.depth as usize] += 1;
                    was = is;
                }
                let i = bot.play(&w);
                w.step(&i);
                w.events.clear();
                match w.phase { Phase::Crossroads => if n % 2 == 0 { w.face_crown() } else { w.continue_cycle() }, Phase::Won | Phase::Lost => break, _ => {} }
            }
        }
        (read, floors, wrong)
    });
    let (mut read, mut floors, mut wrong) = (0, [0; 5], std::collections::BTreeMap::new());
    for (r, f, no) in results { read += r; wrong.extend(no); for d in 0..5 { floors[d] += f[d]; } }
    println!("{read} saves read back, by floor {floors:?}");
    assert!(wrong.is_empty(), "these are legal, and refused or read otherwise: {wrong:#?}");
    assert!(read > 0);
    if all { assert!(floors.iter().all(|f| *f > 20), "{floors:?}"); }
}

fn a_run(seed: u32, seconds: f32) -> World {
    let (mut w, mut bot) = (World::new(seed, Delver::ALL[0]), Bot::new(true));
    while w.time < seconds { let i = bot.play(&w); w.step(&i); w.events.clear(); w.player.lives = w.player.lives.max(2); }
    w
}

/// Every kind of it, in throats and on its way through the room, and then half of a room gone off and the other half about to.
#[test]
fn what_hangs_in_the_air_is_kept() {
    let mut w = World::lab(5);
    for t in &mut w.floor.things { if matches!(t.kind, ThingKind::Brazier | ThingKind::Torch) { t.on = false; t.gone = true; } }
    w.lab_guard(9.5, 5.5, true);
    w.lab_beast(MobKind::Rat, 11.5, 6.5);
    let (x, y) = (w.player.x, w.player.y);
    for (k, s) in gem_core::smoke::HANGS.into_iter().enumerate() { assert!(w.air_add(s, [x, x, 11.5, 11.5, 9.5, 13.5][k], [y, y, 6.5, 6.5, 8.5, 6.5][k], 6.) > 5., "{s:?}"); }
    for k in 0..90 { w.player.lives = 90; for m in w.mobs.iter_mut().filter(|m| m.kind == MobKind::Rat) { (m.x, m.y, m.hp) = (11.5, 6.5, m.max_hp); } w.step(&about(k)); }
    assert!(w.smoke.others && w.mobs.iter().any(|m| m.lungs.slow_until > 0.), "nobody has coughed");
    let mut w = plays_on(w, 4., "gases and throats", |_, k| about(k));
    w.air_add(Stuff::Damp, 9.5, 8.5, 30.);
    w.events.clear();
    w.lab_light(9.5, 8.5);
    for _ in 0..90 { if w.events.iter().any(|e| e.kind == Ev::Flash) { break; } w.step(&Input::default()); }
    assert!(w.events.iter().any(|e| e.kind == Ev::Flash && e.n > 9.), "it did not go off");
    plays_on(w, 6., "air on its way up", |_, k| about(k));
}

#[test]
fn a_damaged_save_is_no_save() {
    let w = a_run(5, 60.);
    let text = w.save_exact();
    assert!(World::resume(&text).is_some());
    let all: Vec<char> = text.chars().collect();
    let mut r = rng::Rng::new(9);
    for k in 0..600 {
        let n = if k < 40 { all.len() - 1 - k } else { r.int(0, all.len() as i32 - 1) as usize };
        assert!(World::resume(&all[..n].iter().collect::<String>()).is_none(), "cut to {n} of {}", all.len());
    }
    for k in 0..1500 {
        let at = if k < 60 { k } else { r.int(0, all.len() as i32 - 1) as usize };
        let mut b = all.clone();
        b[at] = if b[at] == '7' { '8' } else { '7' };
        assert!(World::resume(&b.iter().collect::<String>()).is_none(), "another letter at {at}");
    }
    assert!(World::resume(&format!("{text}x")).is_none() && World::resume(&text.replace("gem2 ", "gem3 ")).is_none());
}

/// Whoever writes his own save, with the right sum under it, gets a world that can be played or none.
/// No kick and no bomb throws anybody like that, and a step of the world would hardly end over it.
#[test]
fn a_save_with_a_speed_beyond_the_game_is_refused() {
    let mut w = World::lab(7);
    w.lab_guard(9.5, 5.5, true);
    let opens = |flung: (f32, f32), slips: (f32, f32)| { let mut w = w.clone(); (w.mobs[0].flung, w.mobs[0].slips) = (flung, slips); World::save_unpack(&w.save_pack()).0.map(|w| (w.mobs[0].flung, w.mobs[0].slips)) };
    for v in [1e9, -1e9, f32::MAX] {
        for v in [(v, 0.), (0., v)] {
            assert!(opens(v, (0., 0.)).is_none(), "thrown at {v:?} tiles a second");
            assert!(opens((0., 0.), v).is_none(), "driven {v:?} tiles off");
        }
    }
    // Far harder than anything in the game throws, and it comes back as it was.
    for v in [(0., 0.), (12., -7.5), (-900., 900.)] { assert_eq!(opens(v, v), Some((v, v))); }
}

/// The drawing goes over every row of a wall between the lowest and the highest edge of its chips.
#[test]
fn a_save_with_a_chip_taller_than_any_wall_is_refused() {
    use gem_core::building::{Chip, Marked};
    let w = World::lab(7);
    let opens = |h: f32, r: f32| { let mut w = w.clone(); w.building.marked = vec![Marked { x: 3, y: 3, chips: vec![Chip { side: 0, along: 0.5, h, r }] }]; World::save_unpack(&w.save_pack()).0.is_some() };
    for (h, r) in [(1e9, 0.1), (-1e9, 0.1), (1., 1e9), (1., -1e9)] { assert!(!opens(h, r), "{r} wide and {h} up"); }
    for (h, r) in [(1., 0.1), (-20., gem_core::tuning::building::CHIP_MOST), (40., 0.)] { assert!(opens(h, r), "{r} wide and {h} up"); }
}

#[test]
fn a_forged_save_does_no_harm() {
    // Places that nothing was taken from, or further on than there are any.
    for gaps in [1 << 31, 0b100, u32::MAX] { let mut w = World::new(3, Delver::ALL[0]); (w.player.items, w.player.gaps) = (vec![Item::Bomb], gaps); assert!(World::save_unpack(&w.save_pack()).0.is_none(), "{gaps:b}"); }
    let results = gem_asked::map(0..4, |t| {
        let w = match t { 0 => a_run(5, 60.), 1 => { let mut w = World::lab(7); w.lab_guard(9.5, 5.5, true); for _ in 0..5 { w.step(&Input::default()); } w }, 2 => World::lab_kind(2, RoomKind::Memory), _ => { let mut w = World::new(3, Delver::ALL[1]); w.phase = Phase::Crossroads; w.face_crown(); for n in 0..600 { w.step(&about(n)); } w } };
        let packed = w.save_pack();
        assert!(World::save_unpack(&packed).0.is_some());
        let (mut r, mut taken, mut none) = (rng::Rng::new(31 + t), 0, 0);
        for k in 0..if gem_asked::full() { 1200 } else { 120 } {
            let mut b = packed.clone();
            for _ in 0..r.int(1, 3) {
                // Most of it is the floor's tiles; what is worth lying about is at both ends.
                let far = if k % 3 == 0 { b.len() } else { 6000.min(b.len()) } as i32;
                let at = r.int(0, far - 1) as usize;
                let at = if k % 3 == 1 { b.len() - 1 - at } else { at };
                b[at] = [0, 1, 2, 127, 128, 255, b[at] ^ 1, b[at].wrapping_add(1)][r.int(0, 7) as usize];
            }
            if k % 40 == 0 { b.truncate(r.int(0, b.len() as i32 - 1) as usize); }
            match World::save_unpack(&b).0 { None => none += 1, Some(mut w) => { taken += 1; for n in 0..90 { w.step(&about(n)); } } }
        }
        (taken, none)
    });
    let all = gem_asked::all("how many of 1200 lies are told");
    for (taken, none) in &results { println!("{taken} lies that make a world, {none} that do not"); assert!(*none > 0); }
    if all { assert!(results.iter().all(|r| r.1 > 100)); }
}

#[test]
fn an_old_save_gives_the_start_of_its_floor() {
    let w = a_run(5, 60.);
    let start = World::resume(w.checkpoint()).expect("a line of before");
    assert_eq!((start.time, start.checkpoint()), (0., w.checkpoint()));
    let start = World::resume(&w.checkpoint_now()).expect("and what is left");
    // The same line, from a build whose world has another shape.
    let text = w.save_exact();
    let words: Vec<&str> = text.splitn(5, ' ').collect();
    let of = "0123456789abcdef";
    let sum = [of, words[3], words[4]].iter().flat_map(|s| s.bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let old = World::resume(&format!("gem2 {of} {sum:016x} {} {}", words[3], words[4])).expect("it still says where the floor began");
    assert_eq!(start.save_differs(&old), None);
    assert!(World::resume(&format!("gem2 {of} {} {} {}", words[2], words[3], words[4])).is_none(), "its sum is wrong");
    assert_eq!(World::lab(3).save_exact(), "", "the lab is not saved");
}

/// The line says how deep snow lies and nothing of what it lies on: a run that was put away above in winter goes on there, whatever
/// more a build has come to know of its snow and its ice.
#[test]
fn a_run_put_away_in_the_snow_goes_on() {
    let line = World::above(7, Delver::ALL[0]).checkpoint().to_string();
    let line = line.split(' ').filter(|p| !p.starts_with("snow=")).map(|p| p.strip_prefix("sky=").map_or(p.to_string(), |s| {
        let mut n: Vec<String> = s.split(',').map(String::from).collect();
        // In the middle of winter, wet and with snow on it.
        (n[1], n[2], n[3]) = (gem_core::season::clock_of(3.).to_string(), "0.4".into(), "0.5".into());
        format!("sky={}", n.join(","))
    })).collect::<Vec<_>>().join(" ") + " snow=0.7";
    let mut w = World::resume(&line).expect("it goes on");
    assert_eq!((w.depth, w.time), (0, 0.));
    assert!(w.snow.all > 0 && w.snow.peak >= 0.5, "{} {}", w.snow.all, w.snow.peak);
    for k in 0..600 { w.step(&about(k)); }
    w.audit().unwrap();
}

/// What was used on a floor is gone when it has to be begun again, and what was found there is not got twice.
#[test]
fn a_floor_begun_again_gives_nothing_back() {
    let new = World::new(11, Delver::ALL[0]);
    let with = |line: String, key: &str, is: &str| line.split(' ').map(|p| match p.split_once('=') { Some((k, _)) if k == key => format!("{k}={is}"), _ => p.to_string() }).collect::<Vec<_>>().join(" ");
    let mut line = new.checkpoint().to_string();
    for (key, is) in [("depth", "2"), ("items", "0,1,0"), ("charges", "6"), ("lives", "3"), ("max", "3"), ("oil", "80"), ("store", "Iron:40,Bone:10")] { line = with(line, key, is); }
    let mut w = World::resume(&line).expect("the second floor");
    assert_eq!((w.player.items.len(), w.player.charges, w.player.lives, w.player.oil, w.player.craft.store.of(Stuff::Iron)), (3, 6, 3, 80., 40));
    // One drunk and another found; a life, two shots and some oil gone; iron spent and wood got; an edge worn, a glass broken.
    (w.player.items, w.player.charges, w.player.lives, w.player.oil) = (vec![Item::ALL[2], Item::ALL[0], Item::ALL[1]], 4, 2, 31.5);
    w.player.craft.store = Default::default();
    w.lab_store(Stuff::Iron, 15);
    w.lab_store(Stuff::Wood, 20);
    w.lab_store(Stuff::Bone, 25);
    (w.player.gear.dull[0], w.player.gear.cracked) = (0.25, true);
    let line = w.checkpoint_now();
    println!("{line}");
    let r = World::resume(&line).unwrap();
    let p = &r.player;
    assert_eq!((r.depth, r.time, p.lives, p.charges, p.oil), (2, 0., 2, 4, 31.5));
    assert_eq!(p.items, [Item::ALL[0], Item::ALL[1]]);
    assert_eq!([Stuff::Iron, Stuff::Bone, Stuff::Wood].map(|s| p.craft.store.of(s)), [15, 10, 0]);
    assert_eq!((p.gear.dull[0], p.gear.cracked), (0.25, true));
    assert!(!r.checkpoint().contains("left_") && r.checkpoint().contains(" lives=2 "), "and it is the start of this floor from now on");
    // More than there was at the start is no gain either.
    w.player.lives = 3;
    (w.player.charges, w.player.oil) = (12, 100.);
    let r = World::resume(&w.checkpoint_now()).unwrap();
    assert_eq!((r.player.lives, r.player.charges, r.player.oil), (3, 6, 80.));
    // What is left of the belt stays in its places, whatever was used from in front of it.
    let mut w = World::resume(&with(w.checkpoint().to_string(), "items", "0,1,2")).unwrap();
    (w.player.items, w.player.gaps) = (vec![Item::ALL[1], Item::ALL[2]], 0b1);
    let p = World::resume(&w.checkpoint_now()).unwrap().player;
    assert_eq!([0, 1, 2].map(|k| p.at(k)), [None, Some(Item::ALL[1]), Some(Item::ALL[2])]);
    for bad in ["left_lives=0", "left_lives=-4"] { assert!(World::resume(&format!("{} {bad}", w.checkpoint())).is_none(), "{bad}"); }
    for odd in ["left_lives=x", "left_oil=NaN", "left_items=99,,7000", "left_store=Iron,Mud:3,Gold:-1", "left_dull=a,NaN,9", "gaps=4294967295", "left_items=1 left_gaps=4294967295"] { World::resume(&format!("{} {odd}", w.checkpoint())).expect(odd).audit().unwrap(); }
}

/// A run saved by the build before last, whose world had another shape and whose floors were drawn otherwise.
/// The same line with another shape, sealed again.
fn of_another_build(line: &str) -> String {
    let v: Vec<&str> = line.splitn(5, ' ').collect();
    let of = "0123456789abcdef";
    let sum = of.bytes().chain(v[3].bytes()).chain(v[4].bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    format!("gem2 {of} {sum:016x} {} {}", v[3], v[4])
}
#[test]
fn a_save_of_another_build_is_entered_without_harm() {
    let text = include_str!("saves/before-the-third-wave.txt");
    let mut w = World::resume(text).expect("it gives the start of its floor");
    assert_eq!((w.seed, w.depth, w.time, w.player.lives), (7, 1, 0., 3));
    w.audit().unwrap();
    let r = World::resume(&w.save_exact()).expect("and is saved as this build saves");
    assert_eq!(w.save_differs(&r), None);
    let mut bot = Bot::new(true);
    for k in 0..60 * 60 { let i = bot.play(&w); step(&mut w, &mut [], &i, k, "an old run"); if k % 200 == 0 { w.audit().unwrap(); } }
    assert!(w.stats.rooms > 1, "it can be played: {} rooms", w.stats.rooms);
    assert!(World::resume(&text.replacen("lives=3", "lives=9", 1)).is_none(), "nobody has been at it");
    // One of today, as a build would find it that has another world: what is known of odd places and the draw of the run stay.
    let known = odd::Known { met: vec![odd::Odd::Lake, odd::Odd::Queue], last: vec![odd::Odd::Queue], dry: 2, bare: 3 };
    let mut w = World::knowing(11, Delver::ALL[0], Some(known));
    let (knew, line) = (w.odds.known.clone(), w.checkpoint().split(' ').filter(|p| !p.starts_with("odd=")).collect::<Vec<_>>().join(" ") + " odd=lake:2:0");
    w = World::resume(&line).expect("a run that has a lake further down");
    for k in 0..200 { w.step(&about(k)); }
    (w.player.lives, w.player.charges) = (2, 1);
    let exact = World::resume(&w.save_exact()).unwrap();
    let other = World::resume(&of_another_build(&w.save_exact())).expect("it gives the start of its floor");
    assert_eq!((exact.time, other.time), (w.time, 0.));
    for r in [&exact, &other] { assert_eq!((r.odds.draw, r.odds.on, &r.odds.known), (odd::Draw { what: Some(odd::Odd::Lake), deep: 2 }, None, &knew)); assert_eq!((r.player.lives, r.player.charges), (2, 1)); }
}

/// Two lines as d1a76427b wrote them, the build in which staves, runes and forged weapons came: of a floor's start, and of that
/// with what was used since. The floor begins anew and everybody has in hand what was theirs.
#[test]
fn a_run_of_the_build_with_the_first_staves_goes_on() {
    use gem_core::powers::{Carrier, Facet, Spell, Verb};
    use Weapon::*;
    for (line, ether) in include_str!("saves/staves-and-marks.txt").lines().zip([85.841805, 59.841805]) {
        let mut w = World::resume(line).expect("it gives the start of its floor");
        w.audit().unwrap();
        let p = &w.player;
        assert_eq!((w.seed, w.depth, w.time, p.lives, p.ether), (91, 2, 0., 3, ether));
        assert_eq!((p.weapon, &p.weapons[..], p.arms.arrows, p.items.len()), (Bill, &[Sword, Bow, Knife, Staff, Bill][..], 6, 2));
        assert_eq!(p.craft.spell, Spell { carrier: Carrier::Line, first: Verb::Thrust, then: Some(Verb::Set), facet: Facet::Broad });
        let bow = p.loot.get(Bow).expect("the smith's");
        assert_eq!((bow.name(Bow).as_str(), bow.quality(), bow.enchant()), ("Swift wood bow", 11, 3));
        let (of, m) = p.loot.offer.expect("one to look at");
        assert_eq!((of, m.name(of).as_str(), m.quality(), p.loot.count()), (Bill, "Heavy iron bill", 39, 3));
        let r = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("and is saved as this build saves: {}", w.save_why_not()));
        assert_eq!(w.save_differs(&r), None);
        let mut bot = Bot::new(true);
        for k in 0..60 * 60 { let i = bot.play(&w); step(&mut w, &mut [], &i, k, "a run with staves"); if k % 200 == 0 { w.audit().unwrap(); } }
    }
}

/// What it takes: the letters of it, and the time to write it and to read it.
#[test]
fn a_save_is_small_and_quick() {
    let mut wrecked = World::lab(6);
    wrecked.lab_load(Load::Guards);
    wrecked.lab_load(Load::BurningOil);
    wrecked.player.lives = 90;
    for x in [6.5, 8.5, 10.5] { wrecked.lab_pillar(x, 7.5); wrecked.lab_bomb(x + 0.8, 7.5); }
    for k in 0..900 { wrecked.step(&about(k)); }
    // A whole floor of it: as many grains as there may be, no two alike, every wet place there is room for, and the Warden and
    // some guards with not a place on them as it was made.
    let mut worst = a_run(5, 120.);
    let mut r = rng::Rng::new(4);
    let open: Vec<(f32, f32)> = (0..worst.floor.h * 2).flat_map(|y| (0..worst.floor.w * 2).map(move |x| (x as f32 / 2. + 0.2, y as f32 / 2. + 0.2))).filter(|p| worst.floor.tile(p.0, p.1) == Tile::Floor).collect();
    for p in open.iter().step_by(9) { worst.lab_pour(Stuff::Creeper, p.0, p.1); }
    for p in &open { if worst.pools.cells.len() < 4090 { worst.lab_pour(Stuff::Oil, p.0, p.1); } }
    worst.lab_beast(MobKind::Warden, worst.floor.start.0, worst.floor.start.1);
    for _ in 0..4 { worst.lab_guard(worst.floor.start.0, worst.floor.start.1, true); }
    let n = worst.mobs.len();
    for m in &mut worst.mobs[n - 5..] { m.strip(&[Zone::Held]); for s in &mut m.body.skin { s.rgb = [r.int(0, 255) as u8, r.int(0, 255) as u8, r.int(0, 255) as u8]; } }
    while worst.grains.len() < GRAINS_MAX {
        let p = open[r.int(0, open.len() as i32 - 1) as usize];
        let mut g = worst.grain_for_tools([Stuff::Bone, Stuff::Iron, Stuff::Cloth, Stuff::Wood][r.int(0, 3) as usize]);
        (g.x, g.y, g.h, g.worth, g.rgb) = (p.0 + r.between(0., 0.2), p.1 + r.between(0., 0.2), r.between(0.1, 1.), r.between(0., 0.1), [r.int(60, 200) as u8, r.int(60, 200) as u8, 90]);
        worst.grains.push(g);
    }
    worst.player.lives = 90;
    for k in 0..20 { worst.step(&about(k)); }
    for (what, w, most) in [("just begun", World::new(5, Delver::ALL[0]), 60_000), ("an ordinary floor", a_run(5, 120.), 200_000), ("a wrecked one", wrecked, 280_000), ("the worst", worst, 600_000)] {
        let start = World::new(5, Delver::ALL[0]).checkpoint().to_string();
        let ms = |f: &mut dyn FnMut()| (0..7).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f32() * 1e3 }).fold(f32::MAX, f32::min);
        let (mut packed, mut text, mut read) = (vec![], String::new(), None);
        let a = ms(&mut || packed = w.save_pack());
        let b = ms(&mut || text = World::save_seal(&packed, &start));
        let c = ms(&mut || read = World::save_unpack(&packed).0);
        let read = read.unwrap_or_else(|| panic!("{what} does not read back: {}", w.save_why_not()));
        assert_eq!(w.save_differs(&read), None, "{what}");
        println!("{what}: {} grains, {} wet, {} grown, {} mobs; {} bytes, {} letters; packed in {a:.2} ms, squeezed in {b:.2}, read in {c:.2}", w.grains.len(), w.pools.cells.len(), w.growth.cells.len(), w.mobs.len(), packed.len(), text.chars().count());
        println!("  of that: {:?}", w.save_sizes().into_iter().take(7).collect::<Vec<_>>());
        assert!(text.chars().count() < most, "{what}: {} letters", text.chars().count());
        assert!(w.grains.len() <= GRAINS_MAX);
    }
}
