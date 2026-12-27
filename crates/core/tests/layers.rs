//! What the ground is made of where nobody has been.
use gem_core::land::Soil;
use gem_core::layers::*;
use gem_core::tuning::layers::*;
use std::collections::BTreeMap;

/// From the yard down to below the last floor, in quarters of a tile.
const HIGH: i32 = YARD / 16;
const LOW: i32 = -40 * 4;
fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
/// Places all over the country and out beyond its edges.
fn about() -> impl Iterator<Item = (i32, i32)> { (-40..500).step_by(37).flat_map(|x| (-40..420).step_by(41).map(move |y| (x, y))) }

#[test]
fn whoever_digs_down_meets_the_beds_in_their_order() {
    for n in 0..40 {
        let l = Layers::new(seed(n));
        for (x, y) in about() {
            let runs = l.column(x, y, LOW, HIGH);
            // A fault that leans is crossed on the way down, and there one bed may come twice.
            if runs.iter().any(|r| r.is.sound < 255) { continue; }
            let mut k = 0;
            for r in runs.iter().rev() {
                // Flint lies in chalk, gravel in sand, and clay in sandstone too.
                let own = match r.is.bed { Bed::Flint => Bed::Chalk, Bed::Gravel => Bed::Sand, Bed::Clay if k >= 4 => Bed::Sandstone, b => b };
                k = (k..=BEDS.len()).find(|i| BEDS.get(*i).map_or(Bed::Granite, |b| b.0) == own).unwrap_or_else(|| panic!("seed {n} at {x} {y}: {:?} at {} is out of its place", r.is.bed, r.high));
            }
        }
    }
}

#[test]
fn each_floor_lies_mostly_in_ground_of_its_own() {
    let floors: [(i32, i32, &[Bed]); 3] = [(-12, -3, &[Bed::Chalk, Bed::Flint]), (-24, -14, &[Bed::Sandstone, Bed::Slate, Bed::Coal]), (-36, -26, &[Bed::Granite])];
    for (nth, (low, high, own)) in floors.iter().enumerate() {
        let shares: Vec<f32> = (0..60).map(|n| {
            let l = Layers::new(seed(n));
            let (mut all, mut good) = (0, 0);
            for (x, y) in about() { for r in l.column(x, y, low * 4, high * 4) { all += r.high - r.low; if own.contains(&r.is.bed) { good += r.high - r.low; } } }
            good as f32 / all as f32
        }).collect();
        let (least, mean) = (shares.iter().copied().fold(1., f32::min), shares.iter().sum::<f32>() / shares.len() as f32);
        println!("floor {}: {mean:.2} of it, {least:.2} at the least", nth + 1);
        assert!(least > 0.5 && mean > 0.7, "floor {}: {mean} of the ground is its own, {least} at the least", nth + 1);
    }
}

#[test]
fn there_is_some_of_every_bed_under_every_seed() {
    for n in 0..40 {
        let l = Layers::new(seed(n));
        let mut much: BTreeMap<String, i32> = BTreeMap::new();
        let (mut ore, mut broken) = (0, 0);
        for (x, y) in about() { for r in l.column(x, y, LOW, HIGH) {
            let h = r.high - r.low;
            *much.entry(format!("{:?}", r.is.bed)).or_default() += h;
            if r.is.ore { ore += h; }
            if r.is.sound < 255 { broken += h; }
        } }
        for b in Bed::ALL.iter().filter(|b| !matches!(b, Bed::Turf | Bed::Earth)) { assert!(much.contains_key(&format!("{b:?}")), "seed {n} has no {b:?}: {much:?}"); }
        assert!(ore > 0 && broken > 0, "seed {n}: ore {ore}, broken {broken}");
    }
}

#[test]
fn sand_over_the_clay_stands_in_water() {
    let l = Layers::new(seed(3));
    let mut met = 0;
    for (x, y) in about() { for r in l.column(x, y, LOW, HIGH).windows(2) {
        if r[0].is.bed == Bed::Clay && r[1].is.bed == Bed::Sand && r[0].is.sound == 255 && r[1].is.sound == 255 { met += 1; assert_eq!(r[1].is.wet, 255, "dry on the clay at {x} {y} {}", r[1].low); }
    } }
    assert!(met > 50, "only {met} places where they meet");
}

/// Whoever breaks into one can go on from there: over many seeds the greater part of what is hollow hangs together.
#[test]
fn caverns_wind_through_the_limestone_and_nowhere_else() {
    let mut whole = vec![];
    for n in 0..8 {
        let l = Layers::new(seed(n));
        // Half a tile apart, over 64 tiles by 64.
        let mut on: BTreeMap<(i32, i32), (i32, i32)> = BTreeMap::new();
        let (mut stone, mut hollow, mut stream) = (0, 0, 0);
        for x in 0..128 { for y in 0..128 { for r in l.column(100 + x * 2, 100 + y * 2, LOW, HIGH) {
            if r.is.bed == Bed::Limestone { stone += r.high - r.low; }
            if !r.is.hollow { continue; }
            assert_eq!(r.is.bed, Bed::Limestone);
            hollow += r.high - r.low;
            if r.is.wet == 255 { stream += r.high - r.low; }
            let e = on.entry((x, y)).or_insert((r.low, r.high));
            *e = (e.0.min(r.low), e.1.max(r.high));
        } } }
        let high = on.values().map(|e| e.1 - e.0).max().unwrap_or(0);
        let (mut left, mut most, all) = (on.clone(), 0, on.len());
        while let Some((&at, _)) = left.iter().next() {
            let (mut n, mut edge) = (0, vec![(at, left.remove(&at).unwrap())]);
            while let Some(((x, y), e)) = edge.pop() { n += 1; for q in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] { if left.get(&q).is_some_and(|o| o.0 < e.1 && e.0 < o.1) { let o = left.remove(&q).unwrap(); edge.push((q, o)); } } }
            most = most.max(n);
        }
        let share = hollow as f32 / stone as f32;
        println!("seed {n}: {:.1} % of the limestone is hollow, up to {:.2} tiles high, {:.0} % of it hangs together, {stream} of stream", share * 100., high as f32 / 4., most as f32 / all as f32 * 100.);
        assert!((0.02..0.3).contains(&share) && high >= 4 && stream > 0, "seed {n}");
        whole.push(most as f32 / all as f32);
    }
    assert!(whole.iter().sum::<f32>() / whole.len() as f32 > 0.5, "{whole:?}");
}

#[test]
fn turf_and_earth_follow_the_land() {
    let l = Layers::new(seed(1));
    // The top of the land at 5 tiles, which is a quarter's edge.
    let (top, z) = (5 * 64, 5 * 4);
    let is = |z: i32, soil| l.under(200, 180, z, top, soil).map(|g| g.bed);
    assert_eq!(is(z, Soil::Meadow), None, "over the ground is air");
    assert_eq!([is(z - 1, Soil::Meadow), is(z - 2, Soil::Meadow), is(z - 1, Soil::Path), is(z - 1, Soil::Shore)], [Some(Bed::Turf), Some(Bed::Earth), Some(Bed::Earth), Some(Bed::Sand)]);
    assert_eq!(is(z - 1, Soil::Rock), Some(l.ground_of(200, 180, z - 1).bed));
    assert_eq!(is(z - 12, Soil::Meadow), Some(l.ground_of(200, 180, z - 12).bed), "under its skin the hill is what lies there");
}

/// Changes only when somebody means to change the ground. The same number has to come out on every machine.
#[test]
fn the_ground_of_a_seed_is_always_the_same() {
    let mut sum = 0xcbf2_9ce4_8422_2325_u64;
    for n in 0..5 { let l = Layers::new(seed(n)); for (x, y) in about() { for z in LOW..HIGH {
        let g = l.ground_of(x, y, z);
        for v in [g.bed as u8, g.sound, g.wet, g.ore as u8, g.hollow as u8] { sum = (sum ^ v as u64).wrapping_mul(0x100_0000_01b3); }
    } } }
    // Includes the hill’s seams and the width and water line of its caves.
    assert_eq!(sum, 0x55293eb7ddb5eb01, "{sum:#x}");
}

/// Far from any room the same hill carries through to the stone, the holes and the water in them.
#[test]
fn the_rock_between_the_floors_belongs_to_the_hill() {
    use gem_core::hill::Hill;
    let count = |hill| {
        let (mut veins, mut air, mut water) = (0, 0, 0);
        for s in (0..).map(seed).filter(|s| Hill::of(*s) == hill).take(16) {
            let l = Layers::new(s);
            for (x, y) in about() { for r in l.column(x, y, LOW, HIGH) {
                let n = r.high - r.low;
                if r.is.ore { veins += n; }
                if r.is.hollow { air += n; if r.is.wet > 0 { water += n; } }
            } }
        }
        println!("{hill:?}: ore {veins}, cavern {air}, stream {water}");
        (veins, air, water)
    };
    let plain = count(Hill::Plain);
    let wet = count(Hill::Wet);
    assert!(count(Hill::Rich).0 > plain.0 && plain.0 > wet.0);
    assert!(count(Hill::Hollow).1 > plain.1);
    assert!(wet.2 > count(Hill::Hot).2);
}

/// Every bed is made of what it is called by, and comes down as what it breaks into, sandstone as sand; coal alone would
/// take fire, no rock is taken for wood, and only granite bears more than what lies on it.
#[test]
fn each_bed_is_of_a_stuff_of_its_own() {
    use gem_core::crumbs::crumbles;
    use gem_matter::Stuff;
    let of: Vec<Stuff> = Bed::ALL.iter().filter(|b| **b != Bed::Turf).map(|b| b.stuff()).collect();
    for (i, s) in of.iter().enumerate() { assert!(!of[..i].contains(s) && *s != Stuff::Stone, "{s:?} twice"); assert!(crumbles(*s).is_some(), "{s:?} comes down as nothing"); }
    assert_eq!((crumbles(Stuff::Sandstone), crumbles(Stuff::Clay), crumbles(Stuff::Granite)), (Some(Stuff::Sand), Some(Stuff::Clay), Some(Stuff::Gravel)));
    assert_eq!(of.iter().filter(|s| s.row().tinder > 0.).collect::<Vec<_>>(), [&Stuff::Coal]);
    assert!(!of.iter().any(|s| gem_matter::bank::fibrous(*s)));
    assert_eq!(Stuff::Limestone.row().warmth.bakes.unwrap().2, Stuff::Quicklime);
    assert!(of.iter().all(|s| *s == Stuff::Granite || s.bears().pulled < Stuff::Granite.bears().pulled));
}
