//! What draws whom: that they come, that what they take is still somewhere, and that none of it is the player's doing.

use gem_core::appetite::{APPETITES, hunts};
use gem_core::made::Made;
use gem_core::map::*;
use gem_core::*;
use gem_matter::Stuff;

fn lab() -> World { let mut w = World::lab(5); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 10.5); w }
fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input { aim: Some(0.), ..Default::default() }); w.audit().unwrap(); } }
fn all(w: &World) -> f32 { w.mobs.iter().map(ether::weight).sum::<f32>() + w.loose().1 + w.player.ether }
fn mob(w: &World, id: u32) -> &Mob { w.mobs.iter().find(|m| m.id == id).unwrap() }

/// A row nobody could ever act on is not a row: what is wanted is there to be had, and nobody eats its own kind.
#[test]
fn every_row_can_come_about() {
    for a in APPETITES {
        assert!(a.sees > 0. && a.fast > 0. && !hunts(a.who, a.who), "{a:?}");
        // A quicker prey gets away as often as not, so from one of a few places is enough.
        let comes = |nearer: f32| {
            let mut w = lab();
            let id = w.lab_beast(a.who, 8. + nearer, 7.);
            use appetite::Food::*;
            match a.food { Lying(s) | Pooled(s) | Growing(s) => for _ in 0..3 { w.lab_pour(s, 10.5, 7.); }, Beast(k) => { w.lab_beast(k, 10.5, 7.); } }
            let had = all(&w);
            let mut came = false;
            for _ in 0..60 * 30 { w.player.lives = 9; w.step(&Input::default()); let m = mob(&w, id); came |= m.wits.want.is_some_and(|q| APPETITES[q.row].food == a.food && (q.x - m.x).hypot(q.y - m.y) < 0.5); }
            assert!((all(&w) - had).abs() < 0.01, "{a:?}: {had} then {}", all(&w));
            came
        };
        assert!((0..6).any(|k| comes(k as f32 * 0.2)), "{a:?} never came to it");
    }
}

#[test]
fn a_rat_carries_the_dead_about_and_gives_them_back() {
    let mut w = lab();
    for _ in 0..12 { w.lab_pour(Stuff::Flesh, 10.5, 7.); }
    let id = w.lab_beast(MobKind::Rat, 8., 7.);
    let had = all(&w);
    let mut most = 0;
    for _ in 0..20 { wait(&mut w, 1.); most = most.max(mob(&w, id).maw.len()); assert!((all(&w) - had).abs() < 0.01); }
    assert!(most > 40 && most <= tuning::appetite::MAW, "{most}");
    // Cut down with it inside.
    let (x, y) = (mob(&w, id).x, mob(&w, id).y);
    if !mob(&w, id).maw.is_empty() {
        (w.player.x, w.player.y) = (x + 1., y);
        w.equip(Weapon::Sword);
        w.player.ready_at = 0.;
        w.step(&Input { attack: true, aim: Some(std::f32::consts::PI), ..Default::default() });
        for _ in 0..30 { w.step(&Input { aim: Some(0.), ..Default::default() }); }
        assert!((all(&w) - had).abs() < 0.01, "{had} then {}", all(&w));
        if mob(&w, id).mode == Mode::Dead { assert!(mob(&w, id).maw.is_empty()); }
    }
}

#[test]
fn the_hunter_is_nobodys_kill() {
    let mut w = lab();
    let rats: Vec<u32> = (0..2).map(|k| w.lab_beast(MobKind::Rat, 7.5 + k as f32 * 3., 5.)).collect();
    w.lab_beast(MobKind::Stoat, 9.5, 9.);
    let had = all(&w);
    wait(&mut w, 60.);
    assert!(rats.iter().any(|r| w.mobs.iter().find(|m| m.id == *r).is_none_or(|m| m.mode == Mode::Dead)), "it caught none");
    assert!(w.stats.kills == 0 && w.events.iter().all(|e| e.kind != Ev::Kill));
    assert!((all(&w) - had).abs() < 0.01 && w.alarm < 0.5);
}

#[test]
fn a_grazer_carries_the_light_it_ate_and_runs() {
    let mut w = lab();
    for _ in 0..2 { w.lab_pour(Stuff::Fungus, 9.5, 7.); }
    let id = w.lab_beast(MobKind::Louse, 8., 7.);
    let had: f32 = w.growth.cells.iter().map(|c| c.deep).sum();
    wait(&mut w, 25.);
    assert!(w.growth.cells.iter().map(|c| c.deep).sum::<f32>() < had && mob(&w, id).fed > 0.2, "{}", mob(&w, id).fed);
    let m = mob(&w, id);
    let (x, y) = (m.x, m.y);
    assert!(w.lights.iter().any(|l| l.kind == LightKind::Glow && (l.x - x).hypot(l.y - y) < 0.1));
    (w.player.x, w.player.y) = (x, y + 1.5);
    for k in 0..90 { w.step(&Input { mx: if k / 5 % 2 == 0 { 0.3 } else { -0.3 }, ..Default::default() }); }
    assert!((mob(&w, id).x - w.player.x).hypot(mob(&w, id).y - w.player.y) > 2.);
}

#[test]
fn loose_iron_ends_up_in_the_nest() {
    let mut w = lab();
    w.floor.add_thing(ThingKind::Nest, 14.5, 10.5, 0);
    for _ in 0..5 { w.lab_pour(Stuff::Iron, 7., 5.); }
    w.lab_beast(MobKind::Rat, 6., 5.);
    let had = all(&w);
    wait(&mut w, 45.);
    let there = w.grains.iter().filter(|g| g.stuff == Stuff::Iron && (g.x - 14.5).hypot(g.y - 10.5) < 2.).count();
    assert!(there > 8, "{there}");
    assert!((all(&w) - had).abs() < 0.01);
}

/// Nothing has begun before the player is there, and then all of it has.
#[test]
fn whoever_walks_into_the_rot_walks_into_a_meal() {
    let mut w = World::lab_room(5, Made::Rot);
    let r = w.floor.made.iter().find(|m| m.what == Made::Rot).unwrap().room;
    let kinds = |w: &World, k: MobKind| w.mobs.iter().filter(|m| m.kind == k).count();
    assert!(kinds(&w, MobKind::Rat) > 1 && kinds(&w, MobKind::Louse) > 0);
    w.floor.rooms[r].visited = false;
    // Out of the way, where coming in does not count.
    let (had, blood) = (w.growth.cells.clone(), w.pools.cells.iter().filter(|c| { let p = w.pools.spot(c.at); w.floor.room_of(p.0, p.1) == r as i32 }).map(|c| (c.at, c.stuff, c.deep)).collect::<Vec<_>>());
    let at = (w.player.x, w.player.y);
    (w.player.x, w.player.y) = w.floor.start;
    wait(&mut w, 20.);
    let here = |p: (f32, f32)| w.floor.room_of(p.0, p.1) == r as i32;
    assert!(w.growth.cells.iter().filter(|c| here(w.growth.spot(c.at))).all(|c| had.contains(c)), "it grew");
    // There may be more: spikes come up in there all the same, and what ambles onto them runs out.
    assert!(blood.len() > 3 && blood.iter().all(|b| w.pools.cells.iter().any(|c| (c.at, c.stuff) == (b.0, b.1) && c.deep >= b.2 - 1e-4)), "it dried");
    assert!(w.mobs.iter().all(|m| !here((m.x, m.y)) || m.maw.is_empty()), "somebody ate");
    (w.player.x, w.player.y) = at;
    let mut busy = false;
    for _ in 0..60 * 15 { w.player.lives = 9; w.step(&Input::default()); busy |= w.mobs.iter().filter(|m| m.wits.want.is_some()).count() > 1; }
    assert!(busy && w.mobs.iter().any(|m| !m.maw.is_empty() || m.fed > 0.));
}
