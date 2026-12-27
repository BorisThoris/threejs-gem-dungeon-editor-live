//! What kind of hill a run goes down into: that it is the same all the way down, and can be read before anybody goes in.

use gem_core::hill::Hill;
use gem_core::map::*;
use gem_core::nature::Bent;
use gem_core::tuning::{FLOORS, hill};
use gem_core::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn of(h: Hill) -> impl Iterator<Item = u32> { (0..).map(seed).filter(move |s| Hill::of(*s) == h) }

/// What a hill has much of it has much of on all of its floors, and the one beside it has not.
#[test]
fn a_hill_is_what_it_is_all_the_way_down() {
    if !gem_asked::all("forty hills of each kind at each depth") { return; }
    // Of the open ground: how much is under water, and how much is hot; seams, and how much of the ground is in caves.
    let mean = |h: Hill, d: u32| {
        let counts = gem_asked::map(of(h).take(40), |s| {
            let mut n = [0f32; 4];
            let w = World::lab_on(Floor::generate(s, d, Options::default()));
            let f = &w.floor;
            let open: Vec<usize> = (0..f.tiles.len()).filter(|&i| f.tiles[i].open()).collect();
            let share = |is: &dyn Fn(usize) -> bool| open.iter().filter(|&&i| is(i)).count() as f32 / open.len() as f32 / 40.;
            n[0] += share(&|i| f.tiles[i] == Tile::Water);
            n[1] += share(&|i| f.nature.at((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5, Bent::Hot) > 0.4);
            n[2] += f.things.iter().filter(|t| t.kind == ThingKind::Ore).count() as f32 / 40.;
            n[3] += share(&|i| f.room_at[i] >= 0 && f.site(f.room_at[i] as usize).shape == place::Shape::Cave);
            n
        });
        std::array::from_fn::<_, 4, _>(|i| counts.iter().map(|n| n[i]).sum::<f32>())
    };
    for d in 1..=FLOORS {
        let all = Hill::ALL.map(|h| mean(h, d));
        for (h, n) in Hill::ALL.iter().zip(all) { println!("depth {d} {h:?}: water {:.3}, hot {:.3}, ore {:.2}, cave {:.3}", n[0], n[1], n[2], n[3]); }
        for (k, much, little) in [(0, Hill::Wet, Hill::Hot), (1, Hill::Hot, Hill::Wet), (2, Hill::Rich, Hill::Wet), (3, Hill::Hollow, Hill::Plain)] {
            assert!(all[much as usize][k] > all[little as usize][k] * 1.4, "depth {d}: {much:?} {:.3}, and {little:?} {:.3}", all[much as usize][k], all[little as usize][k]);
        }
    }
}

/// It lies before the gate, on the side of the way and not on it, and is there still when somebody has looked about.
#[test]
fn what_came_out_of_it_lies_before_the_gate() {
    let mut seen = 0;
    for h in Hill::ALL {
        let mut w = World::above(of(h).next().unwrap(), Delver::ALL[0]);
        let near = |w: &World, s| w.pools.cells.iter().filter(|c| { let (x, y) = w.pools.spot(c.at); c.stuff == s && (x - hill::HEAP.0).hypot(y - hill::HEAP.1) < 3. }).map(|c| c.deep).sum::<f32>();
        let Some(s) = h.shows() else { continue };
        assert!(s.row().flow.is_some(), "{s:?} cannot be poured");
        let had = near(&w, s);
        for _ in 0..60 * 20 { w.step(&Input::default()); }
        println!("{h:?}: {had} of {s:?}, and {} after 20 s", near(&w, s));
        assert!(had > hill::HEAPED * 0.8 && near(&w, s) > hill::HEAPED * 0.4, "{h:?}: {had} of {s:?}, then {}", near(&w, s));
        assert!(!w.pools.cells.iter().any(|c| { let (x, y) = w.pools.spot(c.at); c.stuff == s && (x - land::WAYS[0].0).abs() < 1. && y > land::WAYS[0].1 && y < land::START.1 }), "{h:?} lies in the way");
        seen += 1;
    }
    assert_eq!(seen, Hill::ALL.len() - 1);
}

/// None of them is most runs, and none of them is a rumour.
#[test]
fn every_kind_of_hill_is_met_in_a_dozen_runs_or_two() {
    let n = Hill::ALL.map(|h| (0..2000).filter(|k| Hill::of(seed(*k)) == h).count());
    println!("{n:?} of 2000");
    assert!(n.iter().all(|n| (150..800).contains(n)), "{n:?}");
}
