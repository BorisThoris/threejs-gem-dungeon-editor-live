use gem_core::green::{KNOBS, is_tree};
use gem_core::map::ThingKind;
use gem_core::sky::Weather;
use gem_core::state::*;
use gem_core::{World, data::Weapon};
use std::sync::atomic::Ordering::Relaxed;
const FAIR: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: 14. };
fn run(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.step(&Input::default()); } }
#[test]
fn sweep() {
    for k in [250, 500, 750, 1000, 1500, 2000, 3000] {
        KNOBS[0].store(k, Relaxed);
        for wind in [1., 6.] { let n: Vec<_> = (0..6).map(|seed| { let mut g = World::lab_glade(seed, Weather { wind, ..FAIR }); (g.player.x, g.player.y) = (4., 40.); g.lab_light(22.5, 26.5); run(&mut g, 60.); g.green.tufts.iter().filter(|t| t.burnt > 0.).count() }).collect(); println!("FIRE {k} wind {wind}: {n:?}"); }
    }
    KNOBS[0].store(1000, Relaxed);
    let trunk = |w: &World| w.lost.iter().filter(|l| gem_matter::green::is_tree(l.figure)).map(|l| (l.body.left, l.at.0, l.at.1, l.at.2)).max_by_key(|l| l.0);
    for kind in [ThingKind::Oak, ThingKind::Pine, ThingKind::Birch] {
        let new = || { let mut w = World::lab_glade(1, FAIR); w.floor.add_thing(kind, 22.5, 26.5, 0).solid = true; let i = w.floor.things.len() - 1; (w.player.x, w.player.y, w.player.face) = (22.5, 27.7, -1.5708); (w, i) };
        for k in [250, 500, 1000, 2000, 4000] { for blade in [true, false] {
            KNOBS[1].store(k, Relaxed);
            let (mut w, _) = new();
            if !blade { w.player.weapon = *Weapon::ALL.iter().find(|k| k.info().balls > 0).unwrap(); }
            let mut n = 0;
            while trunk(&w).is_none_or(|t| t.0 < 300) && n < 60 { w.player.charges = 99; w.step(&Input { attack: true, aim: Some(-1.5708), ..Default::default() }); run(&mut w, 1.2); (w.player.x, w.player.y, w.player.face) = (22.5, 27.7, -1.5708); n += 1; }
            let first = trunk(&w); run(&mut w, 8.);
            println!("TREE {kind:?} {k} blade {blade}: {n} blows {first:?} then {:?}, {} pieces, lives {}", trunk(&w), w.lost.len(), w.player.lives);
        } }
        KNOBS[1].store(1000, Relaxed);
        for far in [0.8, 1.4, 2., 2.6] {
            let (mut w, i) = new(); w.player.y = 26.5 + far; assert!(is_tree(w.floor.things[i].kind));
            w.lab_fell(i, 1.5708);
            println!("UNDER {kind:?} {far}: mass {:?}", w.lost.iter().map(|l| l.shard.as_ref().map(|s| s.mass)).collect::<Vec<_>>());
            for t in 0..150 { w.step(&Input::default()); if t % 15 == 0 { print!("{:?} ", w.lost.first().map(|l| (l.body.left, (l.at.1 * 100.) as i32, (l.at.2 * 100.) as i32, (l.v.len() * 10.) as i32, (l.spin.len() * 10.) as i32))); } }
            println!("\n   lives {} at {:?}", w.player.lives, (w.player.x, w.player.y));
        }
    }
}
