//! What fire, water and cold leave on walls and ceilings, cell by cell.

use gem_core::faces::{OVER, Spot};
use gem_core::map::Biome;
use gem_core::traces::Trace;
use gem_core::{Input, World};
use gem_matter::Stuff;

fn wait(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as usize { w.player.lives = 9; w.step(&Input::default()); } }
fn wall(of: Biome) -> World { let mut w = World::lab_walls(5, of, 1); w.fires.clear(); w.mobs.clear(); (w.player.x, w.player.y) = (3.5, 4.5); w }
/// Cells of the wall's west face with more than so much of it: how many, and how high the highest of them is.
fn on(w: &World, k: Trace, more: u8) -> (usize, f32) {
    w.traces.faces.all().filter(|(s, l)| s.side == 2 && s.tile as i32 % w.floor.w == 7 && l[k as usize] > more).fold((0, 0f32), |m, (s, _)| (m.0 + 1, m.1.max((s.up as f32 + 1.) / 4.)))
}

/// Soot goes up: the wall is black over a fire and hardly beside it, so is the ceiling over that, and it stays when the fire has gone.
#[test]
fn a_fire_blackens_the_wall_over_it() {
    let mut w = wall(Biome::Stone);
    assert_eq!(w.traces.faces.all().count(), 0);
    w.lab_light(6.5, 9.5);
    wait(&mut w, 8.);
    assert!(w.fires.is_empty());
    let (n, high) = on(&w, Trace::Char, 60);
    let aside = w.traces.faces.all().filter(|(s, l)| s.tile as i32 == 7 + 7 * w.floor.w && l[0] > 60).count();
    let over = w.traces.faces.all().filter(|(s, _)| s.side as usize == OVER).count();
    println!("{n} cells of soot, up to {high}; {aside} two tiles aside, {over} on the ceiling, which is {} high", w.floor.ceil_at(6.5, 9.5));
    assert!(n > 20 && high > 1.4 && aside == 0);
    wait(&mut w, 60.);
    assert_eq!(on(&w, Trace::Char, 60), (n, high));
}

/// Where a fire has had something to burn the wall is truly black, though it stands half a tile from it, and thinner the higher up.
#[test]
fn a_long_fire_leaves_the_wall_black_and_thins_upwards() {
    let mut w = wall(Biome::Stone);
    for _ in 0..3 { w.lab_pour(Stuff::Oil, 6.5, 9.5); w.lab_light(6.5, 9.5); wait(&mut w, 6.); }
    let up = |z: f32| w.face_level(Trace::Char, (7, 9), 2, 0.5, z);
    println!("from the foot up: {:?}", [0.4, 1., 1.5, 2., 2.5].map(up));
    assert!(up(0.4) > 230 && up(2.) < up(0.4) && up(2.5) < up(2.));
}

/// Tiles that burn side by side blacken one roof, and no clean stripe is left where they meet.
#[test]
fn a_floor_that_burns_leaves_one_black_roof() {
    let mut w = wall(Biome::Stone);
    for _ in 0..3 { for x in [4.5, 5.5] { w.lab_pour(Stuff::Oil, x, 9.5); w.lab_light(x, 9.5); } wait(&mut w, 6.); }
    let roof = |x: i32, along: u8| w.traces.faces.level(Trace::Char, Spot { tile: (9 * w.floor.w + x) as u32, side: OVER as u8, up: 1, along });
    let row: Vec<u8> = (4..6).flat_map(|x| (0..4).map(move |a| (x, a))).map(|(x, a)| roof(x, a)).collect();
    println!("along the roof over both: {row:?}");
    assert!(row[1] > 60 && row[3].min(row[4]) as f32 > row[1].max(row[6]) as f32 * 0.85);
}

/// Water climbs as high as the stuff of the wall lets it and no higher, slowly, and dries again.
#[test]
fn a_wet_foot_climbs_as_high_as_the_wall_drinks() {
    let climbs = |of: Biome| {
        let mut w = wall(of);
        w.lab_pour(Stuff::Water, 6.7, 9.5);
        wait(&mut w, 1.5);
        let soon = on(&w, Trace::Damp, 0);
        for _ in 0..3 { w.lab_pour(Stuff::Water, 6.7, 9.5); wait(&mut w, 10.); }
        let then = on(&w, Trace::Damp, 0);
        let lets = w.floor.faced((9 * w.floor.w + 7) as usize).soaks().climbs;
        println!("{of:?}: {soon:?}, then {then:?}; it lets water up {lets}");
        assert!(then.0 > 4 && then.1 > lets - 0.3 && then.1 <= lets + 0.25);
        let much = |w: &World| w.traces.faces.all().map(|(_, l)| l[Trace::Damp as usize] as u32).sum::<u32>();
        let was = much(&w);
        wait(&mut w, 400.);
        assert!(much(&w) < was / 4, "{} of {was}", much(&w));
        then.1
    };
    assert!(climbs(Biome::Timber) < climbs(Biome::Stone) && climbs(Biome::Stone) <= climbs(Biome::Cistern));
}

/// Rime stands over rimed ground and goes with it, and fire takes both that and the wet.
#[test]
fn rime_goes_and_fire_dries() {
    let mut w = wall(Biome::Stone);
    for y in [9., 9.5, 10.] { w.lab_pour(Stuff::Ice, 6.7, y); }
    wait(&mut w, 5.);
    let (n, high) = on(&w, Trace::Rime, 40);
    println!("{n} cells of rime, up to {high}");
    assert!(n > 4 && high <= 0.75);
    // The same wet wall twice, once the puddle has gone, and a fire at one of them.
    let wet = |lit: bool| {
        let mut o = wall(Biome::Stone);
        o.lab_pour(Stuff::Water, 6.7, 9.5);
        let mut secs = 0;
        while !o.pools.cells.is_empty() && secs < 300 { wait(&mut o, 1.); secs += 1; }
        assert!(o.pools.cells.is_empty() && on(&o, Trace::Damp, 0).0 > 4, "{secs}");
        if lit { o.lab_light(6.5, 9.5); }
        wait(&mut o, 6.);
        o.traces.faces.all().map(|(_, l)| l[Trace::Damp as usize] as u32).sum::<u32>()
    };
    let (cold, warm) = (wet(false), wet(true));
    println!("{cold} of wet left by itself, {warm} over a fire");
    assert!(warm < cold / 2);
    wait(&mut w, 200.);
    assert_eq!(on(&w, Trace::Rime, 0).0, 0);
}

/// What is on a stone goes with it, and the rest stays.
#[test]
fn a_stone_takes_its_soot_with_it() {
    let mut w = wall(Biome::Stone);
    w.lab_light(6.5, 9.5);
    wait(&mut w, 8.);
    let was: Vec<Spot> = w.traces.faces.all().filter(|(s, _)| s.side == 2).map(|(s, _)| *s).collect();
    let (p, _) = w.floor.stands_at([7.05, 9.5, 1.2]).unwrap();
    w.lab_block_out(p.mid());
    wait(&mut w, 1.5);
    let now: Vec<Spot> = w.traces.faces.all().filter(|(s, _)| s.side == 2).map(|(s, _)| *s).collect();
    let gone: Vec<&Spot> = was.iter().filter(|s| !now.contains(s)).collect();
    println!("{} of {} cells went with {:?}..{:?}", gone.len(), was.len(), p.from, p.to);
    let within = |s: &Spot| { let z = (s.up as f32 + 0.5) / 4.; z > p.from[2] && z < p.to[2] };
    assert!(!gone.is_empty() && gone.len() < was.len() && gone.iter().all(|s| within(s)));
}

/// A floor nobody has touched keeps no cell of it, however damp its walls are, but for what somebody burnt there long ago.
#[test]
fn a_wall_left_alone_keeps_nothing() {
    let mut w = wall(Biome::Cistern);
    wait(&mut w, 30.);
    assert_eq!(w.traces.faces.all().count(), 0);
}

/// Nothing lands where a stone is gone, and a run taken up from a save has the same on its walls as the one that went on.
#[test]
fn a_hole_takes_no_soot_and_a_save_keeps_the_rest() {
    let mut w = wall(Biome::Stone);
    let (p, _) = w.floor.stands_at([7.05, 9.5, 1.2]).unwrap();
    w.lab_block_out(p.mid());
    wait(&mut w, 2.);
    w.lab_light(6.5, 9.5);
    w.lab_pour(Stuff::Water, 6.7, 7.5);
    wait(&mut w, 1.);
    for _ in 0..12 {
        wait(&mut w, 1.);
        let o = World::save_unpack(&w.save_pack()).0.expect("it can be taken up");
        let of = |w: &World| w.traces.faces.all().map(|(s, l)| (*s, *l)).collect::<Vec<_>>();
        let (mut a, mut b) = (w.clone(), o.clone());
        wait(&mut a, 0.7);
        wait(&mut b, 0.7);
        assert!(of(&a) == of(&b));
    }
    let hole = |s: &Spot| { let (y, z) = ((s.tile as i32 / w.floor.w) as f32 + (s.along as f32 + 0.5) / 4., (s.up as f32 + 0.5) / 4.); s.side == 2 && y > p.from[1] && y < p.to[1] && z > p.from[2] && z < p.to[2] };
    assert!(w.traces.faces.all().count() > 20 && !w.traces.faces.all().any(|(s, _)| hole(s)));
}
