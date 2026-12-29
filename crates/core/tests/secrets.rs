//! What can be found: that each kind is there over many floors, that every clue is true, that nothing needed is hidden and
//! nothing can be had twice.

use gem_core::made::Made;
use gem_core::map::*;
use gem_core::secrets::{Ore, Tale, What, belongs};
use gem_core::*;
use gem_matter::{Stuff, bank, lay};

const SEEDS: u32 = 120;
fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
/// Every floor as somebody comes onto it.
fn worlds(n: u32) -> impl Iterator<Item = World> { gem_asked::seeds(n).flat_map(|s| (1..=tuning::FLOORS).map(move |d| World::lab_on(Floor::generate(seed(s), d, Default::default())))) }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(w.player.face), ..Default::default() }); w.audit().unwrap(); } }
fn press(w: &mut World, i: Input, s: f32) { w.player.lives = 9; w.step(&Input { aim: Some(w.player.face), ..i }); wait(w, s); }
fn hit(w: &mut World) { press(w, Input { attack: true, ..Default::default() }, 0.8); }
/// The same, down at a crate or a barrel a tile off: a level blow goes over it. The eyes are on the middle of what is left of it until
/// the blow has landed: where the last ones took the wood away the next meets nothing.
fn hit_low(w: &mut World, thing: usize) {
    let mut parts = vec![];
    let slots = &gem_matter::plan(props::stand(&w.floor.things[thing], 0., &mut parts).unwrap()).slots;
    let left: Vec<_> = slots.iter().enumerate().filter(|(i, _)| w.prop(thing).is_none_or(|p| p.body.skin[*i].held)).map(|(_, s)| parts[s.part as usize].put(s.at)).collect();
    let mid = |of: fn(&gem_matter::V) -> f32| left.iter().map(of).sum::<f32>() / left.len() as f32;
    let far = (mid(|v| v.0) - w.player.x).hypot(mid(|v| v.1) - w.player.y);
    let pitch = (mid(|v| v.2) - tuning::EYE_H).atan2(far);
    for k in 0..48 { w.player.lives = 9; w.step(&Input { aim: Some(w.player.face), attack: k == 0, pitch, ..Default::default() }); w.audit().unwrap(); }
}
fn put(w: &mut World, x: f32, y: f32, at: (f32, f32)) { let p = &mut w.player; (p.x, p.y, p.px, p.py, p.face) = (x, y, x, y, (at.1 - y).atan2(at.0 - x)); }
/// On the tile in front of a hollow, looking at it.
fn before(w: &mut World, k: usize) -> (f32, f32) { let h = &w.secrets.hollows[k]; let (c, o) = (h.crack(), h.out); put(w, c.0 + o.0 as f32 * 0.7, c.1 + o.1 as f32 * 0.7, c); c }
fn heard(w: &World, k: Ev) -> usize { w.events.iter().filter(|e| e.kind == k).count() }
fn ether(w: &World) -> f32 { w.player.ether + w.loose().1 }

#[test]
fn there_is_something_to_find_on_most_floors_and_never_too_much() {
    if !gem_asked::all("shares of 120 seeds") { return; }
    let (mut hollow, mut inside, mut ore, mut tales, mut gems, mut n) = (0, 0, [0; 5], [0; 6], 0, 0);
    let (mut worth, mut held, mut open) = (0., 0., 0);
    for w in worlds(SEEDS) {
        // What there is without any of it: ether in creatures, and gems in plain sight.
        held += w.mobs.iter().map(ether::weight).sum::<f32>();
        open += w.floor.free_gems;
        let (s, d) = (&w.secrets, w.depth as usize - 1);
        use tuning::secrets as t;
        assert!(s.hollows.len() <= t::HOLLOWS[d] && s.stowed.len() <= t::STOWS[d]);
        assert!(s.seams.iter().filter(|s| Ore::of(&w.floor.things[s.thing]) != Ore::Glim).count() <= t::SEAMS[d]);
        let g = s.hollows.iter().map(|h| h.holds).chain(s.stowed.iter().map(|s| s.what)).chain(s.frozen.iter().map(|z| z.what)).filter(|w| *w == What::Gem).count();
        assert!(g <= t::GEMS);
        (hollow, inside, gems, n) = (hollow + !s.hollows.is_empty() as usize, inside + !s.stowed.is_empty() as usize, gems + g, n + 1);
        for s in &s.seams { ore[Ore::of(&w.floor.things[s.thing]) as usize] += 1; worth += s.left; }
        for s in &s.scenes { tales[s.tale as usize] += 1; }
    }
    println!("of {n} floors: {hollow} hollow, {inside} with something in something; ore {ore:?} worth {worth}; tales {tales:?}; gems {gems}");
    assert!(hollow * 10 > n * 7 && inside * 10 > n * 8, "{hollow} {inside} of {n}");
    // Light stone is not in the ground here.
    assert!(Ore::ALL.iter().zip(ore).all(|(o, k)| *o == Ore::Light || k > n / 12), "{ore:?}");
    assert!(tales.iter().all(|k| *k > n / 25), "{tales:?}");
    println!("ether in creatures {held}, in walls {worth}; gems in sight {open}, hidden {gems}");
    // A find, not a living.
    assert!(gems < n * 13 / 10 && worth < held * 0.2);
}

// One floor at a time. Keep only the first diagnostic of each law, never a bank of worlds.
// A named check still has its own outcome, even when one of the other laws fails.
fn initial() -> &'static [Result<(), String>; 3] {
    static CHECKS: std::sync::OnceLock<[Result<(), String>; 3]> = std::sync::OnceLock::new();
    CHECKS.get_or_init(|| {
        let floors = gem_asked::seeds(SEEDS).flat_map(|s| (1..=tuning::FLOORS).map(move |d| {
            let g = Floor::generate(seed(s), d, Default::default());
            (World::lab_on(g.clone()), g)
        }));
        gem_asked::inspect(floors, [way, hollows, seams])
    })
}
macro_rules! check {
    ($condition:expr) => { if !$condition { return Err(stringify!($condition).to_string()); } };
    ($condition:expr, $($why:tt)+) => { if !$condition { return Err(format!($($why)+)); } };
}
fn way((w, g): &(World, Floor)) -> Result<(), String> {
    let need = |f: &Floor| f.things.iter().filter(|t| !t.gone && matches!(t.kind, ThingKind::Gem | ThingKind::Key | ThingKind::Chest | ThingKind::Vein | ThingKind::Stairs | ThingKind::Plinth | ThingKind::Nest)).map(|t| (t.kind, t.x as i32, t.y as i32)).collect::<Vec<_>>();
    // But for what stands behind bars, which is over and above it as well.
    let caged = |t: &(ThingKind, i32, i32)| t.0 == ThingKind::Chest && w.floor.things.iter().any(|b| b.kind == ThingKind::Bars && (b.x - 0.5 - t.1 as f32).abs() + (b.y - 0.5 - t.2 as f32).abs() < 1.1);
    let (after, before) = (need(&w.floor).into_iter().filter(|t| !caged(t)).collect::<Vec<_>>(), need(g));
    check!(after == before, "seed {} depth {}: {after:?} != {before:?}", w.seed, w.depth);
    check!((w.floor.toll, w.floor.free_gems) == (g.toll, g.free_gems), "seed {} depth {}: changed toll or gems", w.seed, w.depth);
    // Whoever could walk somewhere still can, but where a post, a coffer, a wonder or a cart stands by itself, and nobody can walk into a hollow.
    let (a, b) = (w.floor.reachable(false), g.reachable(false));
    let post = |i: usize| w.floor.things.iter().any(|t| matches!(t.kind, ThingKind::Post | ThingKind::Coffer | ThingKind::Wonder | ThingKind::Cart) && w.floor.idx(t.x, t.y) == i);
    for i in 0..a.len() { check!(a[i] || !b[i] || post(i), "seed {} depth {}: shut in", w.seed, w.depth); }
    for h in &w.secrets.hollows { for c in &h.cells { check!(!w.floor.tile(c.0 as f32 + 0.5, c.1 as f32 + 0.5).open()); } }
    Ok(())
}

fn hollows((w, _): &(World, Floor)) -> Result<(), String> {
    let f = &w.floor;
    for h in &w.secrets.hollows {
        for c in &h.cells { for k in 0..9 {
            let p = (c.0 + k % 3 - 1, c.1 + k / 3 - 1);
            check!(f.tiles[(p.1 * f.w + p.0) as usize] == Tile::Wall && f.door_at[(p.1 * f.w + p.0) as usize] < 0, "seed {} depth {}", w.seed, w.depth);
        } }
        let c = h.cells[0];
        check!((2..=tuning::secrets::FLANKED).any(|k| f.tile((c.0 - h.out.0 * k) as f32 + 0.5, (c.1 - h.out.1 * k) as f32 + 0.5).open()));
        // It is not cracked, so no lens and no eye finds it.
        check!(w.building.weak_at(h.seam.0, h.seam.1).is_none());
    }
    Ok(())
}

fn seams((w, _): &(World, Floor)) -> Result<(), String> {
    let deepest = w.floor.rooms.iter().map(|r| r.dist).max().unwrap() as f32;
    for s in &w.secrets.seams {
        let t = &w.floor.things[s.thing];
        let o = t.out();
        check!(belongs(&w.floor, Ore::of(t), t.x - o.0 * 0.52, t.y - o.1 * 0.52, t.room, deepest), "{t:?}");
        let back = (t.x - o.0 * 0.6, t.y - o.1 * 0.6);
        check!(w.floor.tile(back.0, back.1) == Tile::Wall && w.floor.tile(t.x, t.y).open());
        check!(w.building.weak_at(back.0 as i32, back.1 as i32).is_none());
    }
    Ok(())
}

/// The floor that was generated has all of what it asks for in plain sight, and what is hidden is over and above that.
#[test]
fn nothing_the_way_on_needs_is_hidden() { initial()[0].as_ref().unwrap(); }

#[test]
fn a_hollow_is_shut_all_round_and_the_map_has_room_for_it() { initial()[1].as_ref().unwrap(); }

#[test]
fn a_hollow_sounds_hollow_and_opens_and_what_was_in_it_can_be_had() {
    let mut n = 0;
    for mut w in worlds(14) {
        w.mobs.clear();
        for k in 0..w.secrets.hollows.len() {
            let c = before(&mut w, k);
            // Nothing in the way of the blade, which may be alight by now, and then a banner is in its way as well.
            for t in w.floor.things.iter_mut().filter(|t| (takes_blows(t.kind) || t.kind == ThingKind::Banner) && (t.x - c.0).hypot(t.y - c.1) < 3.) { t.gone = true; }
            w.building.rests.clear();
            w.secrets.stowed.clear();
            let had = w.floor.things.len();
            w.events.clear();
            // The dust is of what the wall is built of behind its face. It is counted while it falls: where it has rolled to afterwards is chance.
            let core = lay::page(w.floor.look_at(lay::Side::Ceiling, c.0, c.1), lay::Deep::Core);
            let falls = |w: &World| w.grains.iter().filter(|g| core.all().iter().any(|l| l.stuff() == g.stuff) && (g.x - c.0).hypot(g.y - c.1) < 1.).count();
            let (there, mut dust) = (falls(&w), 0);
            for f in 0..48 {
                w.player.lives = 9;
                w.step(&Input { aim: Some(w.player.face), attack: f == 0, ..Default::default() });
                w.audit().unwrap();
                dust = dust.max(falls(&w).saturating_sub(there));
            }
            assert_eq!(heard(&w, Ev::Hollow), 1, "seed {} depth {} at {c:?}: {:?}", w.seed, w.depth, w.events.iter().map(|e| e.kind).collect::<Vec<_>>());
            assert!(dust > 3, "no dust: {dust}");
            assert!(w.building.weak_at(w.secrets.hollows[k].seam.0, w.secrets.hollows[k].seam.1).is_some());
            for _ in 0..12 { if w.secrets.hollows[k].open { break; } hit(&mut w); }
            let h = w.secrets.hollows[k].clone();
            assert!(h.open, "it takes too much");
            let reachable = w.floor.reachable(false);
            for c in &h.cells { assert!(reachable[w.floor.idx(c.0 as f32 + 0.5, c.1 as f32 + 0.5)]); }
            let want = match h.holds { What::Gem => Some(ThingKind::Gem), What::Key => Some(ThingKind::Key), What::Item(_) => Some(ThingKind::Drop), What::Charges(_) => Some(ThingKind::Charges), _ => None };
            if let Some(k) = want { assert!(w.floor.things[had..].iter().any(|t| t.kind == k), "{k:?} is missing"); }
            assert!(w.floor.things[had..].iter().any(|t| t.kind == ThingKind::Bones));
            n += 1;
        }
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 20); }
}

/// It was a hole before anybody broke in, so the lab's line does not say afterwards that stones came out of it.
#[test]
fn an_open_hollow_comes_back_as_it_was() {
    let mut n = 0;
    for s in 0..6 {
        let at = gem_core::scene::Place::Made(Made::Smithy);
        let mut w = World::lab_at(s, at);
        w.mobs.clear();
        for k in 0..w.secrets.hollows.len() {
            before(&mut w, k);
            for _ in 0..14 { if w.secrets.hollows[k].open { break; } hit(&mut w); }
            n += w.secrets.hollows[k].open as u32;
        }
        let v = World::lab_read(&w.lab_text(s, at)).unwrap().0;
        for (a, b) in w.secrets.hollows.iter().zip(&v.secrets.hollows) {
            assert_eq!(a.open, b.open);
            for c in a.cells.iter().chain([&a.seam]) { let i = (c.1 * w.floor.w + c.0) as usize; assert_eq!((w.floor.tiles[i], w.floor.room_at[i], w.floor.ground[i], w.floor.walls.at(c.0, c.1).map(|q| w.floor.walls.bitten(q))), (v.floor.tiles[i], v.floor.room_at[i], v.floor.ground[i], v.floor.walls.at(c.0, c.1).map(|q| v.floor.walls.bitten(q))), "seed {s}, {c:?}"); }
        }
    }
    assert!(n > 3, "{n} opened");
}

#[test]
fn sound_stone_does_not_sound_hollow() {
    let mut n = 0;
    for mut w in worlds(12) {
        w.mobs.clear();
        let hs = w.secrets.hollows.clone();
        for h in &hs {
            // The same wall, three stones along.
            let s = (h.out.1 * 3, h.out.0 * 3);
            let at = (h.crack().0 + s.0 as f32, h.crack().1 + s.1 as f32);
            let (x, y) = (at.0 + h.out.0 as f32 * 0.7, at.1 + h.out.1 as f32 * 0.7);
            let i = w.floor.idx(x, y);
            if !w.floor.tile(x, y).open() || w.floor.flags[i] & SOLID != 0 || w.floor.tile(x - h.out.0 as f32, y - h.out.1 as f32) != Tile::Wall || w.floor.door_at[i] >= 0 { continue; }
            put(&mut w, x, y, at);
            w.events.clear();
            hit(&mut w);
            assert_eq!(heard(&w, Ev::Hollow), 0);
            n += 1;
        }
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 5, "{n}"); }
}

#[test]
fn what_is_spilt_beside_it_drains_and_is_behind_the_wall() {
    let lies = |w: &World, s: Stuff| w.pools.cells.iter().filter(|c| c.stuff == s).map(|c| c.deep).sum::<f32>();
    // Before the first hollow on a floor with none of it lying about already, and one that drinks: how many do is asked below.
    let dry = |s: Stuff| (4..).map(|n| World::lab_secret(n, "hollow")).find(|(w, _)| w.pools.cells.iter().all(|c| c.stuff != s)).unwrap();
    for s in [Stuff::Water, Stuff::Oil] {
        let (mut w, c) = dry(s);
        let out = w.secrets.hollows[0].out;
        let (px, py) = (w.player.x, w.player.y);
        w.lab_pour(s, c.0 + out.0 as f32 * 0.8, c.1 + out.1 as f32 * 0.8);
        let had = lies(&w, s);
        wait(&mut w, 8.);
        let (left, took) = (lies(&w, s), w.secrets.hollows[0].took.iter().find(|t| t.0 == s).map_or(0., |t| t.1));
        println!("{s:?}: {had} poured, {left} left, {took} behind the wall");
        assert!(left < had * 0.35 && took > had * 0.5);
        assert_eq!((w.player.x, w.player.y), (px, py));
    }
    // The same against a wall with nothing behind it stays, where the floor is level: down a slope it runs out thin and dries.
    let level = |w: &World, c: (f32, f32)| { let g = w.floor.ground_at(c.0, c.1); (-3..=3).all(|y| (-3..=3).all(|x| { let (x, y) = (c.0 + x as f32, c.1 + y as f32); !w.floor.tile(x, y).open() || w.floor.ground_at(x, y) == g })) };
    let (mut w, c) = (4..).map(|n| World::lab_secret(n, "hollow")).find(|(w, c)| { let o = w.secrets.hollows[0].out; w.pools.cells.iter().all(|k| k.stuff != Stuff::Water) && level(w, (c.0 + o.0 as f32 * 0.8, c.1 + o.1 as f32 * 0.8)) }).unwrap();
    let out = w.secrets.hollows[0].out;
    w.secrets.hollows.clear();
    w.lab_pour(Stuff::Water, c.0 + out.0 as f32 * 0.8, c.1 + out.1 as f32 * 0.8);
    let had = lies(&w, Stuff::Water);
    wait(&mut w, 8.);
    assert!(lies(&w, Stuff::Water) > had * 0.6);
}

/// Floors fall away here and there, and a hollow stands where they do not, if there is such a place.
#[test]
fn most_hollows_drink_what_is_spilt_before_them() {
    if !gem_asked::all("a share of 40 hollows") { return; }
    let drank = (0..160).step_by(4).filter(|n| {
        let (mut w, c) = World::lab_secret(*n, "hollow");
        let out = w.secrets.hollows[0].out;
        w.lab_pour(Stuff::Water, c.0 + out.0 as f32 * 0.8, c.1 + out.1 as f32 * 0.8);
        wait(&mut w, 8.);
        // Whoever waits on thin ground meanwhile is a floor further down.
        w.secrets.hollows.first().is_some_and(|h| h.took.iter().any(|t| t.0 == Stuff::Water && t.1 > 3.))
    }).count();
    println!("{drank} of 40");
    assert!(drank >= 25, "{drank} of 40");
}

#[test]
fn oil_behind_a_wall_brings_it_down_when_fire_gets_to_it() {
    let (mut w, c) = World::lab_secret(3, "hollow");
    let o = w.secrets.hollows[0].out;
    let front = (c.0 + o.0 as f32 * 0.44, c.1 + o.1 as f32 * 0.44);
    // Well clear of it.
    let far = (0..w.floor.tiles.len()).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5)).find(|p| w.floor.tile(p.0, p.1).open() && (p.0 - c.0).hypot(p.1 - c.1) > 9.).unwrap();
    put(&mut w, far.0, far.1, c);
    for _ in 0..2 { w.lab_pour(Stuff::Oil, front.0, front.1); wait(&mut w, 6.); }
    assert!(!w.secrets.hollows[0].open);
    w.lab_light(front.0, front.1);
    wait(&mut w, 2.);
    assert!(w.secrets.hollows[0].open && w.fires.len() > 1);
}

#[test]
fn a_flame_leans_to_a_crack_until_it_is_open() {
    let (mut w, c) = World::lab_secret(3, "hollow");
    let o = w.secrets.hollows[0].out;
    let near = (c.0 + o.0 as f32 * 1.2, c.1 + o.1 as f32 * 1.2);
    let (dx, dy) = w.draught(near.0, near.1);
    assert!(dx * -o.0 as f32 + dy * -o.1 as f32 > 0.5);
    assert_eq!(w.draught(c.0 + o.0 as f32 * 9., c.1 + o.1 as f32 * 9.), (0., 0.));
    before(&mut w, 0);
    for _ in 0..12 { hit(&mut w); }
    assert!(w.secrets.hollows[0].open);
    assert_eq!(w.draught(near.0, near.1), (0., 0.));
    // Often enough there is a flame there to see it by.
    let (mut by, mut n) = (0, 0);
    for w in worlds(40) { for h in &w.secrets.hollows { n += 1; let c = h.crack(); by += w.floor.things.iter().any(|t| !t.gone && matches!(t.kind, ThingKind::Torch | ThingKind::Brazier) && { let d = w.draught(t.x, t.y); d.0.hypot(d.1) > 0.3 && (t.x - c.0).hypot(t.y - c.1) < 3.2 }) as usize; } }
    println!("{by} of {n} hollows bend a flame");
    if gem_asked::all("how many there are of all the seeds") { assert!(by * 3 > n); }
}

#[test]
fn a_wall_that_hides_a_way_draws_the_air_and_freezes_at_its_foot_while_the_lamp_is_low() {
    let rime = |w: &World, x: f32, y: f32| (-3..=3).flat_map(|a| (-3..=3).map(move |b| (a, b))).map(|(a, b)| w.traces.at(gem_core::traces::Trace::Rime, x + a as f32 * 0.12, y + b as f32 * 0.12)).max().unwrap();
    let mut n = 0;
    for mut w in worlds(30) {
        let Some((i, c, f)) = w.floor.doors.iter().enumerate().find_map(|(i, d)| {
            let (c, s) = (d.center(), if d.across { (1., 0.) } else { (0., 1.) });
            let f = [-1., 1.].map(|k| (c.0 + s.0 * k, c.1 + s.1 * k)).into_iter().find(|f| w.floor.tile(f.0, f.1).open())?;
            (d.kind == DoorKind::Crack && d.open == 0. && !w.door_overgrown(d)).then_some((i, c, f))
        }) else { continue };
        let foot = (c.0 + (f.0 - c.0) * 0.6, c.1 + (f.1 - c.1) * 0.6);
        w.mobs.clear();
        put(&mut w, f.0, f.1, c);
        let to = w.draught(f.0, f.1);
        assert!(to.0 * (c.0 - f.0) + to.1 * (c.1 - f.1) > 0.3, "door {i}: {to:?}");
        // The lamp up and full: nothing. Down: frost, and with the lamp up again it goes.
        let stand = |w: &mut World, up: bool, s: f32| for _ in 0..(s * 60.) as u32 { (w.player.oil, w.player.lamp_up, w.player.raise, w.player.lives) = (if up { 90. } else { 12. }, up, up as u8 as f32, 9); put(w, f.0, f.1, c); w.step(&Input { aim: Some(w.player.face), ..Default::default() }); };
        stand(&mut w, true, 2.);
        assert!(!w.sees_cracks());
        let bare = rime(&w, foot.0, foot.1);
        stand(&mut w, false, 3.);
        assert!(w.sees_cracks());
        let cold = rime(&w, foot.0, foot.1);
        assert!(bare < 40 && cold > 90, "door {i} of floor {}: {bare}, then {cold}", w.depth);
        n += 1;
        if n == 4 { break; }
    }
    assert!(n >= 3, "{n}");
}

#[test]
fn what_is_in_a_thing_is_heard_and_comes_out_of_it_once() {
    // Kicked, and struck with a blade: a kick may well be the end of it, and what was in it comes out of it as well.
    for kind in ["Statue", "Pillar", "Crate", "Barrel"] { for kick in [true, false] {
        let (mut w, at) = World::lab_secret(1, kind);
        let s = *w.secrets.stowed.iter().find(|s| (w.floor.things[s.thing].x, w.floor.things[s.thing].y) == at).unwrap();
        let blow = |w: &mut World| if matches!(kind, "Crate" | "Barrel") { hit_low(w, s.thing) } else { hit(w) };
        let near = [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)].into_iter().map(|d| (at.0 + d.0, at.1 + d.1)).find(|p| w.floor.tile(p.0, p.1).open() && w.floor.flags[w.floor.idx(p.0, p.1)] & SOLID == 0).unwrap();
        // A torch within reach would get the kick instead.
        for t in w.floor.things.iter_mut().filter(|t| is_alight(t) && (t.x - at.0).hypot(t.y - at.1) < 3.) { t.gone = true; }
        put(&mut w, near.0, near.1, at);
        w.events.clear();
        let had = w.floor.things.len();
        if kick {
            press(&mut w, Input { kick: true, ..Default::default() }, 0.7);
            assert!(w.events.iter().any(|e| e.kind == Ev::Shift && e.n == 1.), "{kind} says nothing");
            // It may lie there whole.
            for _ in 0..6 { if w.floor.things[s.thing].gone { break; } blow(&mut w); }
            wait(&mut w, 3.);
            while let Some(b) = w.bowled.first().map(|b| b.id) { w.lost.retain(|l| l.id != b); wait(&mut w, 0.1); }
        }
        let mut blows = 0;
        while !w.floor.things[s.thing].gone && blows < 60 { blow(&mut w); blows += 1; }
        println!("{kind}: {blows} blows, {:?}", s.what);
        assert!(kick || (1..30).contains(&blows), "{kind}: {blows}");
        wait(&mut w, 0.3);
        assert!(w.secrets.inside(s.thing).is_none());
        let kind = match s.what { What::Gem => ThingKind::Gem, What::Key => ThingKind::Key, What::Item(_) => ThingKind::Drop, What::Charges(_) => ThingKind::Charges, _ => panic!() };
        // Powder may have been walked over already.
        assert!(w.floor.things[had..].iter().filter(|t| t.kind == kind).count() >= 1, "{kind:?}, kicked {kick}");
    } }
    // And one with nothing in it says that.
    let mut w = World::lab_on(Floor::generate(seed(0), 1, Default::default()));
    w.mobs.clear();
    let i = w.floor.things.iter().position(|t| matches!(t.kind, ThingKind::Crate | ThingKind::Barrel | ThingKind::Pillar) && w.secrets.inside(t.id).is_none() && w.floor.tile(t.x - 1., t.y).open() && w.floor.flags[w.floor.idx(t.x - 1., t.y)] & SOLID == 0).unwrap();
    let at = (w.floor.things[i].x, w.floor.things[i].y);
    put(&mut w, at.0 - 1., at.1, at);
    w.events.clear();
    press(&mut w, Input { kick: true, ..Default::default() }, 0.7);
    assert!(w.events.iter().any(|e| e.kind == Ev::Shift && e.n == 0.));
}

#[test]
fn a_slip_tells_the_truth() {
    let mut n = 0;
    for mut w in worlds(SEEDS) {
        let Some(s) = w.secrets.stowed.iter().copied().find(|s| matches!(s.what, What::Slip(_))) else { continue };
        let What::Slip(k) = s.what else { unreachable!() };
        w.mobs.clear();
        let (h, t) = (w.secrets.hollows[k].clone(), w.floor.things[s.thing].clone());
        w.floor.things[s.thing].gone = true;
        // A roof that comes down for want of it would have the last word.
        w.building.rests.retain(|r| r.on != gem_core::support::On::Thing(s.thing));
        put(&mut w, t.x + 0.1, t.y, (t.x, t.y));
        wait(&mut w, 0.3);
        let r = &w.floor.rooms[h.room];
        assert!(r.marked && r.charted && w.notice.contains(r.name), "{}", w.notice);
        let side = match h.out { (0, 1) => "north", (0, -1) => "south", (1, 0) => "west", _ => "east" };
        assert!(w.notice.contains(side));
        n += 1;
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 5, "{n}"); }
}

#[test]
fn ore_is_where_it_has_a_reason_to_be() { initial()[2].as_ref().unwrap(); }

/// Every way of digging gets out what it says, no two the same, never more than there was, and never again.
#[test]
fn ore_gives_what_it_holds_once_and_by_how_it_was_dug() {
    use tuning::secrets as t;
    for (k, what) in ["iron", "crystal", "gold"].into_iter().enumerate() {
        let mut got = vec![];
        for how in ["blade", "ball", "bomb"] {
            // One with nothing else in the wall near it: a bomb would get that out as well.
            let alone = |w: &World, at: (f32, f32)| w.secrets.seams.iter().map(|s| &w.floor.things[s.thing]).filter(|t| (t.x - at.0).hypot(t.y - at.1) < tuning::BOMB_RADIUS + 0.4).count() == 1;
            let (mut w, at) = (4..40).map(|n| World::lab_secret(n, what)).find(|(w, at)| alone(w, *at)).expect("some seam is alone");
            let i = w.secrets.seams.iter().map(|s| s.thing).find(|i| (w.floor.things[*i].x, w.floor.things[*i].y) == at).unwrap();
            let o = w.floor.things[i].out();
            put(&mut w, at.0 + o.0 * 0.6, at.1 + o.1 * 0.6, at);
            w.player.ether = 0.;
            // Some lies about on any floor.
            let lay = ether(&w);
            w.player.max_lives = 9;
            let mut n = 0;
            match how {
                "bomb" => { w.lab_bomb(at.0 + o.0 * 0.4, at.1 + o.1 * 0.4); w.player.safe_until = w.time + 9.; wait(&mut w, 2.); }
                _ => { if how == "ball" { w.equip(Weapon::Pistol); wait(&mut w, 1.); } while !w.floor.things[i].gone && n < 90 { w.player.charges = 5; press(&mut w, Input { attack: true, ..Default::default() }, 1.1); n += 1; } }
            }
            assert!(w.floor.things[i].gone, "{what} by {how}: {n} blows and still there");
            // What is paid for a first try (`fate.rs`) did not come out of the ore.
            let dug = |w: &World| ether(w) - lay - w.fate.tries() as f32 * tuning::fate::PAYS;
            let tried = |w: &World| w.fate.tried.list().to_vec();
            let e = dug(&w);
            println!("{what} by {how}: {n} blows, {e:.2} of {}, tried {:?}", t::WORTH[k], tried(&w));
            got.push(e);
            for _ in 0..5 { hit(&mut w); }
            println!("    and after five more, {:.2}, tried {:?}", dug(&w), tried(&w));
            assert!(dug(&w) <= e + 0.01, "it gives twice");
        }
        for (g, y) in got.iter().zip([t::BLADE, t::BALL, t::BOMB]) { assert!((g - t::WORTH[k] * y).abs() < 0.35, "{what}: {got:?}"); }
    }
}

#[test]
fn bile_eats_the_iron_and_leaves_the_gold() {
    let (mut w, at) = World::lab_secret(2, "iron");
    let i = w.secrets.seams.iter().map(|s| s.thing).find(|i| (w.floor.things[*i].x, w.floor.things[*i].y) == at).unwrap();
    let o = w.floor.things[i].out();
    w.player.ether = 0.;
    let lay = ether(&w);
    for _ in 0..12 { w.lab_pour(Stuff::Bile, at.0 + o.0 * 0.3, at.1 + o.1 * 0.3); w.events.clear(); wait(&mut w, 5.); if w.floor.things[i].gone { break; } assert_eq!(heard(&w, Ev::Chip), 0); }
    assert!(w.floor.things[i].gone);
    assert!((ether(&w) - lay - tuning::secrets::WORTH[0] * tuning::secrets::BILE).abs() < 0.3, "{}", ether(&w) - lay);
}

#[test]
fn what_burnt_down_long_ago_lies_there_as_it_was_left() {
    // On the first of them a whole store of crates has burnt, more than there may be pieces.
    let store = World::new(3668339987, data::Delver::ALL[0]);
    assert!(store.secrets.scenes.iter().any(|s| s.tale == Tale::Charred), "nothing has burnt there");
    for mut w in std::iter::once(store).chain(worlds(10)) {
        let lies = |w: &World| w.lost.iter().filter(|l| l.shard.is_some()).map(|l| (l.id, l.body.left)).collect::<Vec<_>>();
        let was = lies(&w);
        w.step(&Input::default());
        assert_eq!(lies(&w), was, "seed {} depth {}", w.seed, w.depth);
    }
}

#[test]
fn rooms_tell_the_truth_however_late_somebody_comes() {
    let mut seen = [0; 6];
    for mut w in worlds(40) {
        if w.secrets.scenes.is_empty() { continue; }
        // The player waits by the stair, where nothing gets at them, and only then goes to look.
        w.mobs.retain(|m| m.kind != MobKind::Warden);
        for _ in 0..90 * 60 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); }
        for s in w.secrets.scenes.clone() {
            let at = format!("seed {} depth {} {:?} in {}", w.seed, w.depth, s.tale, s.room);
            if w.floor.rooms[s.room].visited { continue; }
            seen[s.tale as usize] += 1;
            match s.tale {
                Tale::Charred => {
                    assert!(!w.floor.things.iter().any(|t| !t.gone && t.room == s.room && ether::flammable(t.kind)), "{at}");
                    // Venom that somebody has bled there since burns, and is no part of what the room tells.
                    let spilt = |w: &World, c: &(i32, i32)| w.pools.on(c.0, c.1, |s| s.row().flow.is_some_and(|f| f.fuel > 0.)) > 0.;
                    for c in &s.char { let p = (c.0 as f32 + 0.5, c.1 as f32 + 0.5); if w.floor.door_at[w.floor.idx(p.0, p.1)] < 0 && !spilt(&w, c) { let n = w.fires.len(); w.lab_light_only(p.0, p.1); assert_eq!(w.fires.len(), n, "something burns; {at}"); } }
                }
                Tale::Bled => {
                    let blood: Vec<(f32, f32)> = w.pools.cells.iter().filter(|c| c.stuff == Stuff::Blood).map(|c| w.pools.spot(c.at)).filter(|p| w.floor.room_of(p.0, p.1) == s.room as i32).collect();
                    let by = |p: (f32, f32), r: f32| blood.iter().any(|b| (b.0 - p.0).hypot(b.1 - p.1) < r);
                    assert!(by(s.at, 1.) && by(s.from, 2.), "it has dried; {at}");
                    // No step of it so long that it would be lost.
                    let mut on = vec![s.at]; let mut k = 0;
                    while k < on.len() { let p = on[k]; k += 1; for b in &blood { if (b.0 - p.0).hypot(b.1 - p.1) < 1.7 && !on.contains(b) { on.push(*b); } } }
                    assert!(on.iter().any(|p| (p.0 - s.from.0).hypot(p.1 - s.from.1) < 2.), "it leads nowhere; {at}");
                    match s.who {
                        Some(id) => { let m = w.mobs.iter().find(|m| m.id == id).unwrap(); assert!((m.x - s.at.0).hypot(m.y - s.at.1) < 1.5, "{:?} is off by {} {at}", m.mode, (m.x - s.at.0).hypot(m.y - s.at.1)); assert!(!m.whole(), "{:?} is well {at}", m.kind); }
                        None => assert!(w.floor.things.iter().any(|t| t.kind == ThingKind::Bones && (t.x, t.y) == s.at), "{at}"),
                    }
                }
                Tale::Disarmed => {
                    let m = w.mobs.iter().find(|m| Some(m.id) == s.who).unwrap();
                    let l = w.lost.iter().find(|l| Some(l.id) == s.lost).unwrap_or_else(|| panic!("nobody waited for it; {at}"));
                    assert!(m.disarmed() && l.owner == m.id && l.rests && l.body.left > 0, "{} {:?} {} {} {} {at}", m.disarmed(), m.mode, l.owner == m.id, l.rests, l.body.left);
                    assert!((l.at.0 - m.x).hypot(l.at.1 - m.y) > 3., "{at}");
                }
                Tale::Eaten => {
                    let m = w.mobs.iter().find(|m| Some(m.id) == s.who).unwrap();
                    assert!(m.clad && (0.2..0.9).contains(&m.armour()), "{} {:?} holds {} off by {} {at}", m.armour(), m.mode, m.body.left, (m.x - s.at.0).hypot(m.y - s.at.1));
                    assert!(w.pools.cells.iter().any(|c| bank::MEETINGS.iter().any(|r| r.0 == c.stuff && r.1 == Stuff::Iron)), "{at}");
                }
                Tale::Cooled => {
                    // The broken one by the water, the whole one by the oil, and both still there.
                    let tub = |p: (f32, f32)| w.floor.things.iter().filter(|t| t.kind == ThingKind::Tub).min_by(|a, b| (a.x - p.0).hypot(a.y - p.1).total_cmp(&(b.x - p.0).hypot(b.y - p.1))).and_then(props::holds);
                    assert_eq!((tub(s.at), tub(s.from)), (Some(Stuff::Water), Some(Stuff::Oil)), "{at}");
                    let left = |p: (f32, f32)| w.lost.iter().filter(|l| (l.at.0 - p.0).hypot(l.at.1 - p.1) < 0.6).map(|l| l.body.left).max().unwrap_or(0);
                    assert!(left(s.at) > 0 && left(s.at) < left(s.from), "{at}: {} grains by the water, {} by the oil", left(s.at), left(s.from));
                }
                Tale::Dug => {
                    let h = w.secrets.hollows.iter().find(|h| h.crack() == s.at).unwrap();
                    assert!(w.building.marked.iter().any(|m| (m.x, m.y) == h.seam && m.chips.len() > 2), "{at}");
                    assert!(w.lost.iter().any(|l| Some(l.id) == s.lost), "{at}");
                }
                Tale::Followed => panic!("{at}: nobody went before"),
            }
        }
    }
    println!("{seen:?}");
    if gem_asked::all("how many there are of all the seeds") { assert!(seen.iter().all(|n| *n > 0), "{seen:?}"); }
}

/// The guard with empty hands wants its weapon back.
#[test]
fn a_disarmed_guard_goes_for_what_was_taken() {
    // On a floor where whoever looks on does not stand in its way: it would strike at them first, with nothing in its hands.
    let (mut w, at) = World::lab_secret(2, "Disarmed");
    let id = w.secrets.scenes.iter().find(|s| s.tale == Tale::Disarmed).unwrap().who.unwrap();
    wait(&mut w, 0.5);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.set(Mode::Chase);
    m.timer = 60.;
    let mut armed = false;
    for _ in 0..40 * 60 { w.player.lives = 9; w.player.safe_until = w.time + 1.; w.step(&Input { aim: Some(0.), ..Default::default() }); if w.mobs.iter().any(|m| m.id == id && !m.disarmed()) { armed = true; break; } }
    assert!(armed, "it never got to {at:?}");
}

/// What has been opened and dug stays so for as long as the floor does; and starting the floor again starts the purse again.
#[test]
fn what_is_taken_stays_taken() {
    let (mut w, _) = World::lab_secret(3, "hollow");
    let (seed, depth) = (w.seed, w.depth);
    before(&mut w, 0);
    for _ in 0..12 { hit(&mut w); }
    let n = w.floor.things.len();
    wait(&mut w, 30.);
    assert!(w.secrets.hollows[0].open && w.floor.things.len() == n);
    let a = World::lab_on(Floor::generate(seed, depth, Default::default()));
    let b = World::resume(a.checkpoint()).unwrap();
    assert_eq!(format!("{:?}", a.secrets), format!("{:?}", b.secrets));
    assert_eq!(a.player.ether, b.player.ether);
}

/// Ice holds what is in it as long as nothing warm or hard comes near, and then lets it go.
#[test]
fn what_is_in_the_ice_comes_out_of_it() {
    let mut n = 0;
    for mut w in worlds(30) {
        let Some(z) = w.secrets.frozen.first().copied() else { continue };
        n += 1;
        let things = w.floor.things.len();
        wait(&mut w, 1.);
        if n < 8 {
            wait(&mut w, 40.);
            assert_eq!(w.secrets.frozen, [z], "it thawed by itself, seed {} depth {}", w.seed, w.depth);
        }
        // Low, from beside it. There may be a wall close behind it: whoever looks down strikes the floor before that. Nor from round a corner, which would take the blow.
        let from = (0..8).map(|k| (z.at.0 + (k as f32 * 0.785).cos(), z.at.1 + (k as f32 * 0.785).sin())).find(|p| w.floor.tile(p.0, p.1).open() && w.floor.flags[w.floor.idx(p.0, p.1)] & map::SOLID == 0 && nav::clear(&w.floor, p.0, p.1, z.at.0, z.at.1, false)).unwrap();
        w.mobs.clear();
        // Nothing else in the way of the blade.
        for t in w.floor.things.iter_mut().filter(|t| takes_blows(t.kind) && (t.x - z.at.0).hypot(t.y - z.at.1) < 3.) { t.gone = true; }
        if n % 2 == 0 { put(&mut w, from.0, from.1, z.at); for k in 0..50 { w.player.lives = 9; let face = w.player.face; w.step(&Input { attack: k == 0, aim: Some(face), pitch: -0.85, ..Default::default() }); } }
        else { w.lab_bomb(z.at.0, z.at.1); wait(&mut w, 4.); }
        assert!(w.secrets.frozen.is_empty(), "still in it, {} after {n}, from {:?} at {:?} seed {} depth {}", w.floor.tile(from.0, from.1) as u8, from, z.at, w.seed, w.depth);
        assert!(w.floor.things.len() > things || w.floor.things.iter().any(|t| (t.x, t.y) == z.at), "nothing came of it");
    }
    if gem_asked::all("how many there are of all the seeds") { assert!(n > 5, "{n}"); }
    // More than half of the floors that have water have some (159 of 273), whatever the room is for that it stands in. A few floors do not tell that from less.
    if !gem_asked::all("a share of 150 seeds") { return; }
    let (mut iced, mut wet) = (0, 0);
    for w in worlds(150) { wet += w.floor.tiles.contains(&Tile::Water) as i32; iced += !w.secrets.frozen.is_empty() as i32; }
    println!("ice on {iced} of {wet} floors with water");
    assert!(iced * 10 > wet * 3);
}

/// Whoever takes all there is and starts the floor again has none of it, and it is all there again: nothing is had twice.
#[test]
fn starting_again_gives_it_all_back() {
    let mut w = (0..40).flat_map(|s| (1..=tuning::FLOORS).map(move |d| World::lab_on(Floor::generate(seed(s), d, Default::default())))).find(|w| !w.secrets.frozen.is_empty() && !w.secrets.seams.is_empty() && !w.secrets.hollows.is_empty()).unwrap();
    let ice = |w: &World| w.pools.cells.iter().filter(|c| c.stuff == Stuff::Ice).map(|c| c.at).collect::<Vec<_>>();
    let (was, cold, had, text) = (format!("{:?}", w.secrets), ice(&w), (w.player.ether, w.player.gems, w.player.items.len()), w.checkpoint().to_string());
    w.mobs.clear();
    let (z, h) = (w.secrets.frozen[0].at, w.secrets.hollows[0].clone());
    let ore = { let t = &w.floor.things[w.secrets.seams[0].thing]; (t.x + t.out().0 * 0.4, t.y + t.out().1 * 0.4) };
    for at in [z, ore, (h.crack().0 + h.out.0 as f32 * 0.4, h.crack().1 + h.out.1 as f32 * 0.4)] { w.lab_bomb(at.0, at.1); }
    wait(&mut w, 4.);
    assert!(w.secrets.frozen.is_empty() && w.secrets.hollows[0].open && w.secrets.seams[0].left <= 0.);
    // Gathers what flew out of the seam, from beside the hole that the bomb made in the floor: whoever falls through it begins another floor.
    let open = w.floor.reachable(false);
    let by = (0..open.len()).filter(|i| open[*i]).map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5))
        .filter(|p| !w.floor.things.iter().any(|t| t.kind == ThingKind::Slab && (t.x - p.0).abs().max((t.y - p.1).abs()) < 0.6))
        .min_by(|a, b| (a.0 - ore.0).hypot(a.1 - ore.1).total_cmp(&(b.0 - ore.0).hypot(b.1 - ore.1))).unwrap();
    let depth = w.depth;
    put(&mut w, by.0, by.1, ore);
    wait(&mut w, 3.);
    assert_eq!(w.depth, depth, "it fell through the hole");
    w.player.ether += 1.;
    assert_eq!(w.checkpoint(), text, "it is written when a floor begins, and not since");
    let b = World::resume(&text).unwrap();
    assert_eq!((format!("{:?}", b.secrets), ice(&b)), (was, cold));
    assert_eq!((b.player.ether, b.player.gems, b.player.items.len()), had);
}

/// A blade aimed at the floor in front of a wall comes to the floor.
#[test]
fn ice_by_a_wall_can_be_struck() {
    let mut w = World::lab(1);
    w.watch(None);
    let wall = (0..40).map(|k| 9.5 - k as f32).find(|x| !w.floor.tile(*x, 9.5).open()).unwrap();
    let at = (wall + 1., 9.5);
    for t in w.floor.things.iter_mut().filter(|t| (t.x - at.0).hypot(t.y - at.1) < 3.) { t.gone = true; }
    for _ in 0..3 { w.lab_pour(gem_matter::Stuff::Ice, at.0, at.1); }
    wait(&mut w, 0.5);
    put(&mut w, at.0 + 1., at.1, at);
    w.events.clear();
    for k in 0..50 { let face = w.player.face; w.step(&Input { attack: k == 0, aim: Some(face), pitch: -0.85, ..Default::default() }); }
    assert!(w.events.iter().any(|e| e.kind == Ev::IceBreaks) && !w.events.iter().any(|e| e.kind == Ev::Chip));
}
