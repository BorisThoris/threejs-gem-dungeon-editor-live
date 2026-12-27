//! Roots are wood that is alive: water goes up them, and what becomes of them follows from that.

use gem_core::roots::Run;
use gem_core::{Input, World};
use gem_matter::roots::LENGTHS;
use gem_matter::{Figure, Stuff};

fn room() -> World { World::lab_roots(5) }
fn wait(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as usize { w.player.lives = 9; w.step(&Input::default()); } }
/// One with its foot in the floor and something growing on from it.
fn rooted(w: &World) -> usize {
    (0..w.roots.runs.len()).find(|i| { let r = &w.roots.runs[*i]; r.up.is_none() && r.way[0].at.2 < 0.2 && r.way[0].at.0 < 9. && r.f != Figure::Rootlet && w.roots.runs.iter().any(|c| c.up == Some((*i as u32, LENGTHS as u8 - 1))) }).expect("a root out of the floor")
}
fn next(w: &World, i: usize) -> usize { w.roots.runs.iter().position(|c| c.up == Some((i as u32, LENGTHS as u8 - 1))).expect("it goes on") }
fn whole(r: &Run) -> bool { r.body.skin.is_empty() || r.body.left as usize == r.body.skin.len() }
/// Cuts it through a little over its foot.
fn cut(w: &mut World, i: usize) { for _ in 0..12 { if w.roots.runs[i].body.skin.is_empty() || w.lab_root_share(i, 1) > 0. { w.lab_root_cut(i, 1); } } }

#[test]
fn roots_lie_on_stone_and_keep_out_of_the_way() {
    for seed in gem_asked::among(1..20) {
        let w = World::lab_roots(seed);
        assert!(w.roots.runs.len() > 20, "seed {seed}: only {}", w.roots.runs.len());
        for (i, r) in w.roots.runs.iter().enumerate() {
            for b in &r.way {
                assert!([b.at.0, b.at.1, b.at.2].iter().all(|v| v.is_finite()) && b.at.2 < 3.1 && b.at.2 > -0.3, "seed {seed} run {i}: {b:?}");
                // Never out in the room at the height of a head, but close to a wall or up under the roof.
                let wall = [(0.35, 0.), (-0.35, 0.), (0., 0.35), (0., -0.35)].iter().any(|o| !w.floor.tile(b.at.0 + o.0, b.at.1 + o.1).open());
                assert!(wall || b.at.2 > 1.7, "seed {seed} run {i} stands in the way: {b:?}");
            }
            for l in r.way.windows(2) { let d = (l[1].at - l[0].at).len(); assert!((0.02..0.3).contains(&d), "seed {seed} run {i}: a length of {d}"); }
            if let Some((u, k)) = r.up { let p = w.roots.runs[u as usize].way[k as usize + (k as usize == LENGTHS - 1) as usize].at; assert!((p - r.way[0].at).len() < 0.35, "seed {seed} run {i} hangs on nothing"); }
        }
    }
}

#[test]
fn the_same_seed_has_the_same_roots_and_at_rest_they_cost_nothing() {
    let (a, mut b) = (room(), room());
    let ways = |w: &World| format!("{:?}", w.roots.runs.iter().map(|r| (r.f, r.way)).collect::<Vec<_>>());
    assert_eq!(ways(&a), ways(&b));
    wait(&mut b, 3.);
    assert!(b.roots.busy() == 0 && b.roots.runs.iter().all(|r| r.body.skin.is_empty()), "{} are awake", b.roots.busy());
}

#[test]
fn cut_at_its_foot_it_bleeds_withers_and_comes_down() {
    let mut w = room();
    let i = rooted(&w);
    let n = next(&w, i);
    cut(&mut w, i);
    assert!(w.pools.cells.iter().any(|c| c.stuff == Stuff::Sap), "nothing ran out of it");
    assert!(!w.roots.runs[n].gone && whole(&w.roots.runs[n]), "what is over the cut is still on the wall");
    let was = w.roots.runs[n].sap[0];
    wait(&mut w, 12.);
    assert!(w.roots.runs[n].sap[0] < was - 0.2, "it still drinks: {}", w.roots.runs[n].sap[0]);
    let mut fell = 0;
    for _ in 0..90 { wait(&mut w, 1.); fell = fell.max(w.lost.len()); if w.roots.runs[n].gone { break; } }
    assert!(w.roots.runs[n].gone && fell > 0, "{} of it is left, {fell} pieces came down", w.roots.runs[n].body.left);
}

#[test]
fn only_water_makes_it_swell_and_heal() {
    let grown = |wet: bool| {
        let mut w = room();
        let i = rooted(&w);
        w.lab_root_cut(i, 3);
        let had = w.roots.runs[i].body.left;
        assert!((had as usize) < w.roots.runs[i].body.skin.len());
        let (at, out) = (w.roots.runs[i].way[0].at, w.roots.runs[i].way[0].out);
        for _ in 0..30 { if wet { w.lab_pour(Stuff::Water, at.0 + out.0 * 0.2, at.1 + out.1 * 0.2); } wait(&mut w, 1.); }
        (w.roots.runs[i].sap[0], w.roots.runs[i].body.left as i32 - had as i32)
    };
    let (dry, wet) = (grown(false), grown(true));
    assert!(wet.0 > 0.9 && wet.1 > 0, "watered: {wet:?}");
    assert!(dry.0 < 0.8 && dry.1 <= 0, "not watered: {dry:?}");
}

#[test]
fn a_dry_one_burns_along_its_length_and_a_wet_one_hardly() {
    let burnt = |sap: f32| {
        let mut w = room();
        let i = rooted(&w);
        for r in &mut w.roots.runs { r.sap = [sap; LENGTHS]; }
        w.lab_root_light(i, 1);
        let mut far = 0;
        for _ in 0..24 { wait(&mut w, 0.5); let r = &w.roots.runs[i]; for k in 0..LENGTHS { if w.lab_root_share(i, k) < 0.9 && !r.body.skin.is_empty() { far = far.max(k); } } }
        far
    };
    let (dry, wet) = (burnt(0.2), burnt(0.7));
    assert!(dry >= LENGTHS - 2, "it went out at length {dry}");
    assert!(wet < dry, "wet {wet}, dry {dry}");
}

#[test]
fn frozen_it_snaps_at_one_blow() {
    let left = |cold: f32| { let mut w = room(); let i = rooted(&w); w.roots.runs[i].cold = [cold; LENGTHS]; w.lab_root_cut(i, 4); w.lab_root_share(i, 4) };
    assert!(left(1.) < 0.1 && left(0.) > left(1.) + 0.15, "{} frozen, {} not", left(1.), left(0.));
}

#[test]
fn poison_goes_up_it_and_kills_it() {
    let mut w = room();
    let i = rooted(&w);
    let n = next(&w, i);
    let (at, out) = (w.roots.runs[i].way[0].at, w.roots.runs[i].way[0].out);
    for _ in 0..25 { w.lab_pour(Stuff::Bile, at.0 + out.0 * 0.2, at.1 + out.1 * 0.2); wait(&mut w, 1.); }
    assert!(w.roots.runs[i].bad[7] > 0.3, "{:?}", w.roots.runs[i].bad);
    assert!(w.roots.runs[n].bad[0] > 0.1, "it goes on into the next");
    wait(&mut w, 30.);
    assert!(w.roots.runs[i].sap[6] < 0.4, "{:?}", w.roots.runs[i].sap);
}

#[test]
fn a_vine_falls_with_what_it_hung_on() {
    let mut w = (1..40).map(World::lab_roots).find(|w| w.roots.runs.iter().any(|r| r.f == Figure::Vine)).expect("a vine somewhere");
    let v = w.roots.runs.iter().position(|r| r.f == Figure::Vine).unwrap();
    let (up, k) = w.roots.runs[v].up.unwrap();
    for _ in 0..14 { w.lab_root_cut(up as usize, k as usize); }
    wait(&mut w, 2.);
    assert!(w.roots.runs[v].gone, "it hangs in the air");
}

#[test]
fn a_root_across_a_way_says_how_low_it_is_until_it_is_cut() {
    let mut w = room();
    let i = rooted(&w);
    let r = &mut w.roots.runs[i];
    for (k, b) in r.way.iter_mut().enumerate() { b.at = gem_matter::V(9. + k as f32 * 0.16, 7., 1.1); b.out = gem_matter::V(0., 0., -1.); b.thick = 1.; }
    let low = w.root_over(9.6, 7., 0.3).expect("it is over one's head");
    assert!((0.9..1.1).contains(&low), "{low}");
    assert_eq!(w.root_over(9.6, 8.5, 0.3).filter(|h| *h < 1.7), None, "it reaches too far");
    // Watered it hangs lower.
    w.roots.runs[i].sap = [1.; LENGTHS];
    assert!(w.root_over(9.6, 7., 0.3).unwrap() < low);
    for k in 1..7 { for _ in 0..12 { if w.lab_root_share(i, k) > 0. { w.lab_root_cut(i, k); } } }
    assert!(w.root_over(9.6, 7., 0.1).is_none_or(|h| h > 1.7), "what is cut away is still in the way");
}

/// The player's own sword, and not the lab's: it cuts what is looked at, and only from near by.
#[test]
fn a_sword_cuts_the_root_one_looks_at() {
    let left = |off: f32| {
        let mut w = room();
        let (i, k) = (0..w.roots.runs.len()).flat_map(|i| (1..7).map(move |k| (i, k))).find(|(i, k)| { let r = &w.roots.runs[*i]; let b = r.way[*k]; r.f != Figure::Rootlet && r.f != Figure::Vine && b.out.2.abs() < 0.5 && (0.8..1.5).contains(&b.at.2) }).expect("one at the height of a chest");
        let b = w.roots.runs[i].way[k];
        let mid = (b.at + w.roots.runs[i].way[k + 1].at) * 0.5;
        (w.player.x, w.player.y) = (mid.0 + b.out.0 * off, mid.1 + b.out.1 * off);
        let aim = Some((-b.out.1).atan2(-b.out.0));
        let pitch = ((mid.2 - (gem_core::tuning::EYE_H - 0.1)) / off).atan();
        for n in 0..240 { w.player.lives = 9; w.step(&Input { aim, pitch, attack: n % 60 < 2, ..Default::default() }); }
        // Whichever of those that cross there it met.
        w.roots.runs.iter().map(|r| if r.body.skin.is_empty() { 0 } else { r.body.skin.len() - r.body.left as usize }).sum::<usize>()
    };
    let (near, far) = (left(0.8), left(3.));
    assert!(near > 10, "the sword took {near} grains");
    assert_eq!(far, 0, "it cuts from across the room");
}

/// A run on tape is held to what became of the roots, too.
#[test]
fn two_worlds_with_other_roots_are_not_the_same() {
    let of = |w: &World| gem_core::tape::sums(w).into_iter().find(|s| s.0 == "roots").expect("a part of its own").1;
    let (a, mut b) = (room(), room());
    assert_eq!(of(&a), of(&b));
    b.lab_root_cut(rooted(&a), 3);
    assert_ne!(of(&a), of(&b));
}

/// One that comes down out of the roof has its foot up there, and drinks with its tip.
#[test]
fn it_drinks_with_its_tip_and_the_water_goes_up() {
    let w = room();
    let (i, k) = (0..w.roots.runs.len()).flat_map(|i| (4..LENGTHS).map(move |k| (i, k))).find(|(i, k)| { let r = &w.roots.runs[*i]; r.f != Figure::Vine && r.way[0].at.2 > 1. && r.way[*k].at.2 < 0.3 }).expect("one that comes down to the floor");
    let sap = |stuff: Option<Stuff>| {
        let mut w = room();
        let b = w.roots.runs[i].way[k];
        for _ in 0..20 { if let Some(s) = stuff { w.lab_pour(s, b.at.0 + b.out.0 * 0.2, b.at.1 + b.out.1 * 0.2); } wait(&mut w, 1.); }
        (w.roots.runs[i].sap, w.roots.runs[i].bad)
    };
    let (dry, wet, bad) = (sap(None), sap(Some(Stuff::Water)), sap(Some(Stuff::Bile)));
    assert!(wet.0[k] > 0.9 && wet.0[k - 3] > dry.0[k - 3] + 0.05, "dry {dry:?}, wet {wet:?}");
    assert!(bad.1[k] > 0.4 && bad.1[k - 2] > 0.1, "{bad:?}");
}
#[test]
fn no_crumb_of_it_hangs_on_where_it_was_cut_through() {
    let mut w = room();
    let i = rooted(&w);
    for _ in 0..12 { if w.lab_root_share(i, 4) >= 0.3 { w.lab_root_cut(i, 4); } }
    let r = &w.roots.runs[i];
    let (p, of) = (gem_matter::plan(r.f), gem_matter::roots::lengths(r.f));
    let on = |j: usize| of[p.slots[j].part as usize] as usize;
    let held = |j: usize| r.body.skin[j].held;
    // Splinters may still sit on the stumps to either side, but nothing sits on air.
    let mut seen = vec![false; p.slots.len()];
    let mut todo: Vec<usize> = (0..seen.len()).filter(|j| held(*j) && on(*j) != 4).collect();
    for j in &todo { seen[*j] = true; }
    while let Some(j) = todo.pop() { for q in p.near[j] { if q != gem_matter::NONE && held(q as usize) && !std::mem::replace(&mut seen[q as usize], true) { todo.push(q as usize); } } }
    assert!(w.lab_root_share(i, 4) < 0.3, "it is not cut through");
    assert!((0..seen.len()).all(|j| !held(j) || seen[j]), "crumbs are left");
}

#[test]
fn they_are_where_water_is() {
    let (mut near, mut far) = (0, 0);
    for seed in gem_asked::among(1..20) {
        let w = World::lab_roots(seed);
        // The pool lies from 12 to 16, along the far wall.
        for r in w.roots.runs.iter().filter(|r| r.up.is_none()) { let p = r.way[0].at; if (p.0 - 14.).hypot(p.1 - 3.) < 5. { near += 1; } else { far += 1; } }
    }
    // Three times as much wall is far from it as is near.
    if gem_asked::all("how many there are of all the seeds") { assert!(near > far, "{near} by the water, {far} away from it"); }
}

/// Natural runs have to clear the final walking surface, including its heaps and shelves.
#[test]
fn wet_banks_grow_bounded_roots_and_keep_a_way_under_them() {
    use gem_core::tuning::roots::{FLOOR_MAX, ROOM_MAX};
    let mut counts = vec![];
    let mut banks = vec![];
    for seed in gem_asked::among(1..13) { for depth in 1..4 {
        let w = World::lab_on(gem_core::map::Floor::generate(seed, depth, Default::default()));
        let mut rooms = vec![0; w.floor.rooms.len()];
        let who = format!("{seed}/{depth}");
        counts.push(w.roots.runs.len());
        assert!(w.roots.runs.len() <= FLOOR_MAX && w.roots.busy() == 0, "{who}");
        for r in &w.roots.runs {
            rooms[r.room as usize] += 1;
            assert!(rooms[r.room as usize] <= ROOM_MAX && w.floor.made_of(r.room as usize).is_none());
            assert!(!r.gone && r.damp(0).bad == 0., "{who}");
            if r.up.is_none() {
                let b = r.way[0];
                assert!(w.floor.nature.at(b.at.0 + b.out.0 * 0.4, b.at.1 + b.out.1 * 0.4, gem_core::nature::Bent::Wet) >= gem_core::tuning::nature::DAMP, "{who}");
            }
            for b in r.way.iter().filter(|b| b.out.2.abs() > 0.5 || r.f == Figure::Vine) {
                let h = b.at.2 + r.ground - w.floor.ground_at(b.at.0, b.at.1);
                assert!(h >= 1.75 && w.root_over(b.at.0, b.at.1, 0.2).is_none_or(|z| z >= 1.7), "{who}: {h}");
            }
        }
        if w.roots.runs.iter().any(|r| r.way[..LENGTHS].iter().enumerate().any(|(k, b)| {
            let (x, y) = (b.at.0 + b.out.0 * 0.12, b.at.1 + b.out.1 * 0.12);
            r.grips >> k & 1 == 1 && w.heaped(x, y) > 0. && w.floor.ground_at(x, y) >= r.ground + b.at.2
        })) { banks.push((seed, depth)); }
        w.audit().unwrap();
        for s in w.pools.cells.iter().map(|c| c.stuff).collect::<std::collections::HashSet<_>>() {
            let (is, owed) = (w.pools.all_of(s), w.pools.owed(s));
            assert!((is - owed).abs() < 0.02 + owed * 0.001, "{who} {s:?}: {is} present, {owed} owed");
        }
    } }
    println!("Runs by floor {counts:?}, banks {banks:?}");
    if gem_asked::all("roots embedded in real torn banks") { assert!(!banks.is_empty()); }
    assert!(counts.iter().any(|n| *n > 0));
}

#[test]
fn a_bound_bank_slides_after_a_cut_or_fire_without_losing_soil() {
    let bank = |bare: bool| {
        let mut w = room();
        let mut r = w.roots.runs[rooted(&w)].clone();
        r.sap = [0.2; LENGTHS];
        let b = r.way[0];
        let at = (b.at.0 + b.out.0 * 0.2, b.at.1 + b.out.1 * 0.2);
        w.roots = Default::default();
        if !bare { w.roots.runs.push(r); }
        for _ in 0..6 { w.lab_strew(Stuff::Earth, at.0, at.1, 4.); }
        wait(&mut w, 10.);
        (w, at)
    };
    let ((held, at), (loose, _)) = (bank(false), bank(true));
    let height = |w: &World| w.heaped(at.0, at.1);
    let (a, b) = (height(&held), height(&loose));
    assert!(a > b * 1.1, "held {a} bare {b}");
    let all = held.pools.all_of(Stuff::Earth);
    for fire in [false, true] {
        let mut w = World::save_unpack(&held.save_pack()).0.expect("restored bank");
        assert_eq!(held.save_differs(&w), None);
        if fire { w.lab_root_light(0, 0); }
        else { for _ in 0..12 { if w.lab_root_share(0, 0) > 0. { w.lab_root_cut(0, 0); } } }
        wait(&mut w, 15.);
        let c = height(&w);
        println!("held {a:.2}, bare {b:.2}, fire {fire}: {c:.2}");
        assert!(c < a * 0.95);
        assert!((w.pools.all_of(Stuff::Earth) - all).abs() < 0.02 + all * 0.001);
        w.audit().unwrap();
    }
}
