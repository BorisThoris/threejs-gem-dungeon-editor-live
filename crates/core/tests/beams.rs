//! Joists, beams and ribs in their true lengths: what each bears, and what comes down with it.
use gem_core::beams::*;
use gem_core::map::*;
use gem_core::paving::{TILE, Way};
use gem_matter::Stuff;

fn rooms(way: Way) -> Vec<(Floor, Beams)> {
    (0..60).flat_map(|s| { let f = Floor::generate(s, s % 3 + 1, Options::default()); (0..f.rooms.len()).filter(|r| f.roof_way(*r) == way).map(|r| Beams::of(&f, r)).filter(|b| !b.spars.is_empty()).map(|b| (f.clone(), b)).collect::<Vec<_>>() }).collect()
}

#[test]
fn a_roof_nobody_touched_stays_up() {
    for way in [Way::Joists, Way::Ribs, Way::Vault] {
        let all = rooms(way);
        println!("{way:?}: {} rooms, {} lengths", all.len(), all.iter().map(|b| b.1.spars.len()).sum::<usize>());
        assert!(all.len() > 10);
        for (_, mut b) in all { assert_eq!(b.settles(), Vec::<usize>::new()); }
    }
}
#[test]
fn a_joist_burnt_through_lets_down_its_own_slabs_and_no_others() {
    let mut n = 0;
    for (f, b) in rooms(Way::Joists) { for k in (0..b.spars.len()).filter(|k| !b.spars[*k].bears.is_empty()) {
        // Charred by a fifth it holds, by half it does not.
        let mut c = b.clone();
        c.spars[k].left = 0.8;
        assert_eq!(c.settles(), Vec::<usize>::new());
        c.spars[k].left = 0.5;
        let fell = c.settles();
        assert!(b.spars[k].bears.iter().all(|t| fell.contains(t)));
        if b.spars.iter().any(|s| s.along != b.spars[k].along && s.thick < b.spars[k].thick) { continue; }
        assert_eq!(fell, b.spars[k].bears);
        for t in &fell { let x = [*t as i32 % f.w, *t as i32 / f.w][1 - b.spars[k].along]; assert!((x * TILE + TILE / 2 - b.spars[k].at).abs() <= 84, "{x} {:?}", b.spars[k]); }
        // Once down is down.
        assert_eq!(c.settles(), Vec::<usize>::new());
        n += 1;
    } }
    println!("{n} joists");
    assert!(n > 50);
}
#[test]
fn without_the_beam_under_them_joists_reach_too_far() {
    let mut more = 0;
    for (_, b) in rooms(Way::Joists) { for k in 0..b.spars.len() {
        let mut c = b.clone();
        c.spars[k].left = 0.;
        c.settles();
        more += (c.spars.iter().filter(|s| s.gone).count() > 1) as i32;
    } }
    println!("{more} beams took joists along");
    assert!(more > 3);
}
#[test]
fn a_rib_without_a_wedge_is_none() {
    let (_, b) = rooms(Way::Vault).swap_remove(0);
    let k = b.spars.iter().position(|s| !s.bears.is_empty()).unwrap();
    assert_eq!(b.spars[k].of, Stuff::Stone);
    let mut c = b.clone();
    c.spars[k].left = 0.;
    assert_eq!(c.settles(), b.spars[k].bears);
    let s = &b.spars[k];
    let mut p = [0; 2];
    (p[s.along], p[1 - s.along]) = (s.from + 1, s.at);
    assert_eq!(b.over(p[0], p[1]), Some((k, 1)));
}
