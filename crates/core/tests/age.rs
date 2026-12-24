//! What is built is as old as it is, by the laws it lives under, and says the same to whoever asks.

use gem_core::data::Delver;
use gem_core::pieces::*;
use gem_core::*;

fn seed(n: u32) -> u32 { n.wrapping_mul(0x9e37_79b1) ^ 11 }
fn tile(f: &map::Floor, x: i32, y: i32) -> Stands { f.stands_in([x as f32, y as f32, -4.], [x as f32 + 1., y as f32 + 1., 12.], false) }
fn walls(f: &map::Floor, every: usize) -> Vec<(i32, i32)> { (0..f.tiles.len()).filter(|i| f.walls.may[*i].is_some()).step_by(every).map(|i| (i as i32 % f.w, i as i32 / f.w)).collect() }

#[test]
fn a_joint_is_as_old_from_either_side() {
    let mut n = 0;
    for s in 0..4 {
        let w = World::new(seed(s), Delver::ALL[0]);
        for (x, y) in walls(&w.floor, 41) {
            let all = w.floor.stands_in([x as f32 - 3., y as f32 - 3., -4.], [x as f32 + 4., y as f32 + 4., 12.], false);
            let (one, many) = (tile(&w.floor, x, y), w.floor.aged(&all));
            for (j, a) in one.joints.iter().zip(w.floor.aged(&one)) {
                let told = |of: Id, to: Id| all.joints.iter().position(|k| k.of == of && k.to == Some(to) && k.from == j.from && k.upto == j.upto).map(|i| many[i]);
                let Some(to) = j.to else { assert!(a.is_none()); continue };
                assert_eq!(told(j.of, to), Some(a), "alone or among others");
                if a.is_some() { assert_eq!(told(to, j.of), Some(a), "{j:?}"); n += 1; }
            }
        }
    }
    assert!(n > 2000, "{n}");
}

/// Whether a joint is open says how wet it is there, and what it was laid in.
#[test]
fn water_and_not_chance_makes_a_wall_old() {
    let mut of: std::collections::BTreeMap<String, (u32, u32, f32, u32)> = Default::default();
    let (mut low, mut high) = ((0., 0), (0., 0));
    let (mut took, mut joints) = (std::time::Duration::ZERO, 0);
    for s in 0..10 { for depth in 1..=tuning::FLOORS {
        let mut f = map::Floor::generate(seed(s), depth, map::Options::default());
        f.walls.may = masonry::may_open(&f).into();
        f.walls.plots = bond::plots(&f);
        for (x, y) in walls(&f, 17) {
            let t = tile(&f, x, y);
            let now = std::time::Instant::now();
            let all = f.aged(&t);
            took += now.elapsed();
            joints += all.len();
            let foot = t.pieces.iter().map(|p| p.from[2]).fold(f32::MAX, f32::min);
            for (j, a) in t.joints.iter().zip(all) {
                let Some(a) = a else { continue };
                assert!((0. ..=tuning::age::MOST).contains(&a.open) && a.grown.is_none_or(|g| g.1 <= a.open), "{a:?}");
                let e = of.entry(format!("{depth} {:?}", f.rooms.iter().find(|r| x >= r.x - 1 && x <= r.x + r.w && y >= r.y - 1 && y <= r.y + r.h).map(|r| r.biome))).or_default();
                (e.0, e.1, e.2, e.3) = (e.0 + 1, e.1 + (a.open > 0.15) as u32, e.2 + a.open, e.3 + a.grown.is_some() as u32);
                let to = if j.from[2] - foot < 0.6 { &mut low } else { &mut high };
                (to.0, to.1) = (to.0 + a.open, to.1 + 1);
            }
        }
    } }
    for (k, (n, open, sum, green)) in &of { println!("{k}: {n} joints, {:.1} in 100 open, {:.3} on the whole, {:.1} in 100 green", *open as f32 * 100. / *n as f32, sum / *n as f32, *green as f32 * 100. / *n as f32); }
    let (low, high) = (low.0 / low.1 as f32, high.0 / high.1 as f32);
    println!("{low:.3} at the foot, {high:.3} above; {:.1} us a joint", took.as_secs_f64() * 1e6 / joints as f64);
    assert!(low > high * 1.5, "{low} {high}");
    // Most is sound, even where it is wettest, and moss keeps a wall wetter than dressed stone in a dry place does.
    let share = |b: &str| { let all: Vec<_> = of.iter().filter(|e| e.0.contains(b)).collect(); all.iter().map(|e| e.1.1).sum::<u32>() as f32 / all.iter().map(|e| e.1.0).sum::<u32>() as f32 };
    assert!((0.03..0.3).contains(&share("Moss")) && share("Moss") > share("Stone") * 5., "{} {}", share("Moss"), share("Stone"));
}
