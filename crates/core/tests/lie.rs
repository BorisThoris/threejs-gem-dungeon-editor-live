//! Every floor has its place in the one world under the yard, and any cell of that world says what stands in it.
use gem_core::land::{LAND, YARD};
use gem_core::{Delver, World};
use gem_core::layers::Layers;
use gem_core::lie::*;
use gem_core::map::*;
use gem_core::tuning::lie::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) }
fn floors(seed: u32) -> Vec<Floor> { (1..=3).map(|d| Floor::generate(seed, d, Options::default())).chain([Floor::crown_chamber(seed)]).collect() }

/// No two of them meet, there is ground over every ceiling, each way down is over the way in below, and there is a room to fall into
/// under the yard.
#[test]
fn no_two_places_meet() {
    let land = Floor::land(LAND);
    for n in 0..60 {
        let fs = floors(seed(n));
        let mut whole = Whole::new(seed(n), &land);
        let lies: Vec<Lie> = fs.iter().map(|f| whole.hang(f)).collect();
        let mut ceilings = std::collections::HashMap::new();
        for (k, (f, l)) in fs.iter().zip(&lies).enumerate().rev() {
            let mut near = i32::MAX;
            for y in 0..f.h { for x in 0..f.w {
                let i = (y * f.w + x) as usize;
                if !f.tiles[i].open() { continue; }
                let at = l.over(x, y);
                assert_eq!(l.under(at.0, at.1), (x, y));
                let (low, high) = (l.nought as f32 / 4. + f.ground[i], l.nought as f32 / 4. + f.ceil[i]);
                if let Some(under) = ceilings.insert(at, high) { assert!(low - under >= 2., "seed {n}: floor {} is {} over what is below it", k + 1, low - under); }
                let top = if land.inside(at.0, at.1) { land.ground[(at.1 * land.w + at.0) as usize] } else { -3.5 };
                near = near.min(((top - high) * 4.) as i32);
            } }
            assert!(near >= COVER, "seed {n}: floor {} is {near} cells under the sky", k + 1);
            if k > 0 { let e = fs[k - 1].exit; assert_eq!(lies[k - 1].over(e.0 as i32, e.1 as i32), l.over(f.start.0 as i32, f.start.1 as i32)); }
        }
        let dry = (YARD.1 + 1..YARD.1 + YARD.3 - 1).flat_map(|y| (YARD.0 + 1..YARD.0 + YARD.2 - 1).map(move |x| (x, y))).filter(|(x, y)| { let q = lies[0].under(*x, *y); fs[0].inside(q.0, q.1) && fs[0].tiles[(q.1 * fs[0].w + q.0) as usize] == Tile::Floor }).count();
        assert!(dry >= LANDS, "seed {n}: {dry} tiles under the yard");
    }
}

/// What the world says of a cell is what the floor there says of it, and where there is none, what the ground is made of.
#[test]
fn the_world_says_what_each_floor_says() {
    let land = Floor::land(LAND);
    for n in 0..4 {
        let mut fs = floors(seed(n));
        // One that somebody has gone into, and the others as they were drawn.
        fs[0] = World::new(seed(n), Delver::ALL[0]).floor;
        let mut whole = Whole::new(seed(n), &land);
        let lies: Vec<Lie> = fs.iter().map(|f| whole.hang(f)).collect();
        let all = std::iter::once((Lie::LAND, &land)).chain(lies.into_iter().zip(&fs));
        let (mut airy, mut built, mut ground, mut built_at) = (0, 0, 0, [0; 5]);
        let mut wrong: Vec<String> = vec![];
        let mut yes = |ok: bool, what: &str, f: &Floor, at: (i32, i32, i32)| if !ok { wrong.push(format!("floor {} at {at:?}: {what}, {:?} from {} to {}", f.depth, f.tiles[(at.1 * f.w + at.0) as usize], f.ground[(at.1 * f.w + at.0) as usize], f.ceil[(at.1 * f.w + at.0) as usize])); };
        for (l, f) in all {
            for y in (0..f.h).step_by(3) { for x in (0..f.w).step_by(3) { for h in (-12..40).step_by(3) {
                // The country says where the water of the lake and the sea stands and not how deep it is: down to the bed they differ.
                if f.is_land() && matches!(f.tiles[(y * f.w + x) as usize], Tile::Water | Tile::Void) && h >= SEABED { continue; }
                let at = l.over(x, y);
                let (cx, cy, cz) = (at.0 * 4 + 1, at.1 * 4 + 2, l.nought + h);
                let own = f.stands_at([x as f32 + 0.375, y as f32 + 0.625, h as f32 / 4. + 0.125]);
                match whole.stands(cx, cy, cz) {
                    Stands::Air(p) if p == f.place => { airy += 1; yes(own.as_ref().is_none_or(|o| !o.0.id.ground()), "air, and there is ground", f, (x, y, h)); }
                    Stands::Built(p) if p == f.place => { built += 1; built_at[(f.depth as usize).min(4)] += 1; yes(own.is_some() || f.built_in(x, y).is_some(), "built, and there is nothing", f, (x, y, h)); }
                    // Another floor lies there, which this one takes for rock.
                    Stands::Air(_) | Stands::Built(_) => {}
                    Stands::Ground(_) => { ground += 1; yes(own.is_some(), "ground, and there is nothing", f, (x, y, h)); }
                }
            } } }
        }
        assert!(wrong.is_empty(), "seed {n}, {} cells: {:#?}", wrong.len(), wrong.iter().step_by(wrong.len().div_ceil(24)).collect::<Vec<_>>());
        println!("seed {n}: {airy} of air, {built} built {built_at:?}, {ground} of ground");
        assert!(airy > 1000 && built > 500 && ground > 1000 && built_at[1..4].iter().all(|n| *n > 100), "each floor has its walls");
        // Off every floor it is the formula and nothing else.
        let l = Layers::new(seed(n));
        for (x, y) in [(-200, -200), (900, 40), (30, 900)] { for z in -160..-16 { assert_eq!(whole.stands(x, y, z), Stands::Ground(l.ground_of(x, y, z))); } }
    }
}

/// A column is the same as its cells, has no gaps, and from the yard down leads through the ground into the first floor.
#[test]
fn whoever_digs_in_the_yard_comes_out_below() {
    let land = Floor::land(LAND);
    for n in 0..20 {
        let fs = floors(seed(n));
        let mut whole = Whole::new(seed(n), &land);
        for f in &fs { whole.hang(f); }
        let mut lands = 0;
        for y in YARD.1 + 1..YARD.1 + YARD.3 - 1 { for x in YARD.0 + 1..YARD.0 + YARD.2 - 1 {
            let runs = whole.column(x * 4 + 1, y * 4 + 1, -140, 40);
            assert!(runs.first().unwrap().low == -140 && runs.last().unwrap().high == 40 && runs.windows(2).all(|r| r[0].high == r[1].low && r[0].is != r[1].is));
            for r in &runs { for z in [r.low, r.high - 1] { assert_eq!(whole.stands(x * 4 + 1, y * 4 + 1, z), r.is); } }
            let under: Vec<&Run> = runs.iter().rev().skip_while(|r| r.is == Stands::Air(land.place)).collect();
            if let Some(k) = under.iter().position(|r| r.is == Stands::Air(fs[0].place)) { lands += 1; assert!(k > 0 && under[..k].iter().map(|r| r.high - r.low).sum::<i32>() >= COVER); }
        } }
        assert!(lands >= LANDS, "seed {n}: {lands}");
    }
}
