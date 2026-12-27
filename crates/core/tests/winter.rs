//! The land in deep winter: the lake is ice, the ways are glaze, and whoever is out in it still gets where they want.

use gem_core::land::ways;
use gem_core::map::Tile;
use gem_core::sky::Weather;
use gem_core::tuning::DT;
use gem_core::*;

const FROST: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: -8. };
const ISLE: (f32, f32) = (89., 43.);

/// Steps from every tile to one of them, where feet can go now.
fn steps_to(w: &World, at: (f32, f32)) -> Vec<u16> {
    let (shut, n, wide) = (w.lab_ways(), w.floor.tiles.len(), w.floor.w);
    let mut d = vec![u16::MAX; n];
    let mut next = std::collections::VecDeque::from([w.floor.idx(at.0, at.1)]);
    d[next[0]] = 0;
    while let Some(i) = next.pop_front() {
        for o in [1, -1, wide, -wide] {
            let j = (i as i32 + o) as usize;
            if j < n && !shut[j] && w.floor.tiles[j].open() && d[j] == u16::MAX { d[j] = d[i] + 1; next.push_back(j); }
        }
    }
    d
}

/// Goes there as anybody would who knows the way, looking for it anew each second. How long that took, or nothing.
fn walks(w: &mut World, at: (f32, f32), near: f32, secs: f32) -> Option<f32> {
    let (mut way, wide) = (vec![], w.floor.w);
    for k in 0..(secs / DT) as i32 {
        if (w.player.x - at.0).hypot(w.player.y - at.1) < near { return Some(k as f32 * DT); }
        if k % 60 == 0 { way = steps_to(w, at); }
        let here = w.floor.idx(w.player.x, w.player.y) as i32;
        let next = [1, -1, wide, -wide].into_iter().map(|o| here + o).min_by_key(|j| way[*j as usize]).filter(|j| way[*j as usize] < u16::MAX)?;
        let (x, y) = ((next % wide) as f32 + 0.5 - w.player.x, (next / wide) as f32 + 0.5 - w.player.y);
        let far = x.hypot(y).max(0.01);
        w.step(&Input { mx: x / far, my: y / far, ..Default::default() });
        w.events.clear();
        play::check::step(w).unwrap();
    }
    None
}

/// From the shore to the island and on to the second way down, on six lands: over thick ice, over ice that goes under them, and
/// with a thaw that comes while they are out there.
#[test]
fn nobody_is_held_by_the_ice_or_by_the_glaze() {
    for seed in gem_asked::among(1..7) {
        for (out, back) in [(0.9, 0.9), (0.9, 0.3), (0.9, 0.)] {
            let mut w = World::above(seed, Delver::ALL[seed as usize % Delver::ALL.len()]);
            w.mobs.clear();
            w.sky.fix(Some(FROST));
            w.lab_snow(0.3, 0.4, 0.4);
            for c in &mut w.snow.cells { if c.deep > 0 { c.packed = 255; } }
            w.lab_ice(out);
            // The first dry ground south of the lake.
            let (x, mut y) = (86, 45);
            while w.floor.tile(x as f32 + 0.5, y as f32 + 0.5) == Tile::Water { y += 1; }
            w.lab_stand(x as f32 + 0.5, y as f32 + 1.5);
            w.step(&Input::default());
            let lives = w.player.lives;
            let there = walks(&mut w, ISLE, 0.8, 60.).unwrap_or_else(|| panic!("seed {seed}: never on the island, at {},{}", w.player.x, w.player.y));
            w.lab_ice(back);
            let down = walks(&mut w, ways(seed)[1], 1.5, 180.).unwrap_or_else(|| panic!("seed {seed}, ice {back}: never off it, at {},{}", w.player.x, w.player.y));
            println!("seed {seed}, ice {out} and then {back}: {there:.0} s out, {down:.0} s to the way down");
            assert_eq!(w.player.lives, lives);
        }
    }
}

/// Wherever on the lake somebody is when its ice goes, there is a way ashore, and then the deep is shut to them again.
#[test]
fn whoever_is_out_there_when_the_ice_goes_comes_ashore() {
    let mut w = World::lab_land(7);
    w.mobs.clear();
    w.sky.fix(Some(Weather { warm: 9., ..FROST }));
    w.step(&Input::default());
    let mid = |w: &World, tile: u32| ((tile as i32 % w.floor.w) as f32 + 0.5, (tile as i32 / w.floor.w) as f32 + 0.5);
    // Not a step in from the shore, but wherever the deep begins.
    let deep: Vec<(f32, f32)> = w.lake.sheets.iter().filter(|s| s.deep).map(|s| mid(&w, s.tile)).filter(|p| (p.0 - 86.).hypot(p.1 - 45.) < 20.).collect();
    assert!(deep.len() > 60, "{}", deep.len());
    let shore = (86.5, (45..).find(|y| w.floor.tile(86.5, *y as f32 + 0.5) != Tile::Water).unwrap() as f32 + 1.5);
    let lives = w.player.lives;
    for from in deep.iter().copied().step_by(4).chain([ISLE, (ISLE.0 + 1.9, ISLE.1), (ISLE.0, ISLE.1 - 1.9)]) {
        w.lab_ice(0.9);
        w.lab_stand(from.0, from.1);
        for _ in 0..3 { w.step(&Input::default()); }
        w.lab_ice(0.);
        w.step(&Input::default());
        assert!(walks(&mut w, shore, 0.8, 90.).is_some(), "from {from:?} only to {:?}", (w.player.x, w.player.y));
        assert_eq!(w.player.lives, lives);
        for _ in 0..240 { let (x, y) = (86. - w.player.x, 45. - w.player.y); let d = x.hypot(y).max(0.01); w.step(&Input { mx: x / d, my: y / d, ..Default::default() }); }
        let (x, y) = (w.player.x, w.player.y);
        assert!(!deep.iter().any(|p| (p.0 - x).abs() < 0.5 && (p.1 - y).abs() < 0.5 && (p.0 - x).hypot(p.1 - y) < gem_core::tuning::PLAYER_R + 0.35), "back in the deep at {:?}", (x, y));
    }
}
