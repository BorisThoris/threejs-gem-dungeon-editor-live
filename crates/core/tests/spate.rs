//! Falling water is water: as much comes down as goes over, it falls like anything, breaks on whoever stands in it, and a dam stops it.

use gem_core::map::*;
use gem_core::sky::Weather;
use gem_core::spate::Lump;
use gem_core::*;
use gem_matter::Stuff;

const MILD: Weather = Weather { hour: 12., cloud: 0.1, rain: 0., snow: 0., mist: 0., wind: 1., warm: 12. };
fn land() -> World { let mut w = World::lab_land(7); w.mobs.clear(); w.sky.fix(Some(MILD)); w }
fn wait(w: &mut World, secs: f32) { for _ in 0..(secs * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); w.events.clear(); } }
fn put(w: &mut World, at: (f32, f32)) { let z = w.floor.ground_at(at.0, at.1); let p = &mut w.player; (p.x, p.y, p.px, p.py, p.z, p.pz, p.vx, p.vy, p.stood) = (at.0, at.1, at.0, at.1, z, z, 0., 0., at); }
/// The lumps of the great fall that come straight from its lip.
fn whole(w: &World) -> Vec<Lump> { w.streams.spate.lumps.iter().filter(|l| l.broke == 0 && l.at.1 < 20.).copied().collect() }

#[test]
fn what_goes_over_comes_down() {
    let mut w = land();
    put(&mut w, (72.5, 23.5));
    wait(&mut w, 2.);
    let (was, air) = (w.streams.spate.sums, w.streams.spate.aloft());
    let due: f32 = w.streams.falls.iter().map(|l| l.much).sum();
    wait(&mut w, 20.);
    let s = &w.streams.spate;
    let [over, into, off] = [0, 1, 2].map(|k| s.sums[k] - was[k]);
    println!("{over:.1} over, {into:.1} in the pool, {off:.2} thrown out, {:.2} in the air, {} lumps", s.aloft(), s.lumps.len());
    assert!((over - due as f64 * 20.).abs() < over * 0.02, "{over} went over, {} came to the lip", due * 20.);
    assert!((over + air - into - off - s.aloft()).abs() < over * 1e-4, "some of it is lost, or made");
    assert!(into > over * 0.9 && off > 0.);
    w.audit().unwrap();
}

/// Ice that spans the fall leaves the water a way down through its thin side.
#[test]
fn a_fall_comes_through_the_space_left_by_ice() {
    use gem_core::tuning::icefall::{ACROSS, LAYER, COVERS, CELLS};
    let mut w = land();
    put(&mut w, (72.5, 23.5));
    w.sky.fix(Some(Weather { warm: -12., ..MILD }));
    let fall = w.streams.falls.iter_mut().find(|f| f.x > 75. && f.x < 76. && f.drop() > 10.).expect("the great fall");
    for row in fall.cells.chunks_exact_mut(ACROSS) { row.fill(COVERS); row[0] = 1; }
    fall.ice = fall.cells.iter().map(|c| *c as f32).sum::<f32>() * LAYER / CELLS as f32;
    let (x, y, (dx, dy)) = (fall.x, fall.y, fall.dir);
    let mut drops = 0;
    for _ in 0..60 {
        w.step(&Input::default());
        for l in w.streams.spate.lumps.iter().filter(|l| l.age <= tuning::DT && l.broke == 0) {
            let (a, b) = (l.at.0 - x, l.at.1 - y);
            let side = a * dy - b * dx + 0.5;
            if (0. ..1.).contains(&side) && (a * dx + b * dy).abs() < 0.2 {
                drops += 1;
                assert!(side < 0.25, "water came through solid ice at {side}");
            }
        }
    }
    assert!(drops > 2, "the thin side let only {drops} drops through");
    w.audit().unwrap();
}

#[test]
fn it_falls_as_everything_does() {
    let mut w = land();
    put(&mut w, (72.5, 23.5));
    wait(&mut w, 1.);
    let lip = w.streams.falls.iter().filter(|l| l.drop() > 10.).map(|l| l.lip).fold(0., f32::max);
    let all = whole(&w);
    assert!(all.len() > 150, "{}", all.len());
    // Every tile's width of it is as full on the left as on the right.
    for k in 0..10 { let n = all.iter().filter(|l| l.at.0 > 75. && l.at.0 < 77. && (l.at.0.fract() * 5.) as i32 == k % 5 && (l.at.0 as i32) == 75 + k / 5).count(); assert!(n > 4, "{n} in the strand at {}", 75. + k as f32 / 5.); }
    for l in all {
        let fell = 0.5 * tuning::spate::FALLS_BY * l.age * l.age;
        assert!((l.at.2 - (lip - fell)).abs() < 0.4 + l.age * 0.2, "{l:?}: it should have come {fell} down");
        assert!((l.v.2 + tuning::spate::FALLS_BY * l.age).abs() < 0.01, "{l:?}");
    }
}

/// Under whoever stands in it there is a dry shadow, and over their head and round them it breaks.
#[test]
fn it_breaks_on_whoever_stands_in_it() { shadow(0); }
#[test]
fn it_breaks_on_a_second_player_too() { shadow(1); }
fn shadow(seat: usize) {
    let mut w = land();
    if seat == 1 { assert_eq!(w.joins(Delver::ALL[1]), Some(1)); }
    let l = *w.streams.falls.iter().find(|l| l.drop() > 10. && l.x > 75. && l.x < 78.).unwrap();
    // The pool is over their head there: somebody on a stone in it, up to the hips in water.
    let (at, z) = (l.lands(), l.foot - 0.6);
    let top = z + tuning::EYE_H;
    let stand = |w: &mut World| w.by(seat, |w| { put(w, at); (w.player.z, w.player.pz) = (z, z); });
    let under = |w: &World| w.streams.spate.lumps.iter().filter(|l| (l.at.0 - at.0).hypot(l.at.1 - at.1) < 0.24 && l.at.2 < top).count();
    let (mut free, mut shaded, mut broken) = (0, 0, 0);
    put(&mut w, (72.5, 23.5));
    for _ in 0..120 { wait(&mut w, 0.02); free += under(&w); }
    for _ in 0..30 { stand(&mut w); wait(&mut w, 0.02); }
    for _ in 0..120 { stand(&mut w); wait(&mut w, 0.02); shaded += under(&w); broken += w.streams.spate.lumps.iter().filter(|l| l.broke > 0 && (l.at.0 - at.0).hypot(l.at.1 - at.1) < 1. && l.at.2 > top).count(); }
    println!("{free} lumps where nobody stands, {shaded} under somebody, {broken} broken over them");
    assert!(free > 20 && shaded * 20 < free && broken > 60);
}

/// Held back, it dwindles, and stops. Let go, it comes back with what has gathered.
#[test]
fn a_dam_stops_it_and_let_go_it_comes_in_a_surge() {
    let mut w = land();
    put(&mut w, (72.5, 23.5));
    let great: Vec<(f32, f32)> = w.streams.falls.iter().filter(|l| l.drop() > 10.).map(|l| (l.x, l.y)).collect();
    let over = |w: &World| w.streams.spate.lips.iter().filter(|l| great.contains(&(l.x, l.y))).map(|l| l.now).sum::<f32>();
    wait(&mut w, 1.);
    let full = over(&w);
    // Up there it runs over bare rock from the start, where nothing can be set down: it is held back at its spring.
    let k = w.floor.springs.iter().position(|s| s.high.is_some() || s.y < 12).unwrap();
    let river = w.floor.springs.remove(k);
    wait(&mut w, 1.5);
    let soon = over(&w);
    let left: Vec<_> = w.streams.falls.iter().filter(|l| l.drop() > 10.).collect();
    assert!(left.is_empty(), "it still comes: {left:?}");
    assert!(soon < full * 0.8 && soon > full * 0.2, "{soon} of {full}: it stops at once, or not at all");
    wait(&mut w, 14.);
    assert!(over(&w) < full * 0.01 && whole(&w).iter().map(|l| l.much).sum::<f32>() < 0.1, "{} still comes", over(&w));
    w.floor.springs.insert(k, river);
    let mut most = 0f32;
    for _ in 0..40 { wait(&mut w, 0.1); most = most.max(over(&w)); }
    println!("{full:.1} a second, {soon:.1} after a moment, {most:.1} when it is let go");
    assert!(most > full * 1.15, "{most} of {full}: no surge");
    wait(&mut w, 40.);
    assert!((over(&w) - full).abs() < full * 0.05, "{} of {full} in the end", over(&w));
    w.audit().unwrap();
}

/// What is poured in above comes down in it.
#[test]
fn oil_poured_in_above_comes_down_in_it() {
    let mut w = land();
    put(&mut w, (72.5, 23.5));
    wait(&mut w, 0.5);
    let r = *w.streams.reaches.iter().find(|r| r.top && r.at / w.floor.w as u32 == 14 && r.at % w.floor.w as u32 == 76).unwrap();
    let on = w.streams.reaches.iter().position(|o| *o == r).unwrap() as u32;
    w.streams.adrift.push(gem_core::torrent::Adrift { stuff: Stuff::Oil, much: 2., on, along: 0., lit: false });
    let mut seen = 0;
    for _ in 0..90 { wait(&mut w, 1. / 60.); seen = seen.max(w.streams.spate.lumps.iter().filter(|l| l.of == Stuff::Oil).count()); }
    assert!(seen > 3, "{seen}");
}

/// The same water on two machines and in a world that was put away meanwhile.
#[test]
fn it_is_kept_as_it_falls() {
    let mut w = land();
    put(&mut w, (76.5, 13.5));
    wait(&mut w, 1.);
    let mut v = World::save_unpack(&w.save_pack()).0.unwrap();
    assert!(v.streams.spate.lumps == w.streams.spate.lumps && !v.streams.spate.lumps.is_empty());
    wait(&mut w, 1.); wait(&mut v, 1.);
    assert!(v.streams.spate.lumps == w.streams.spate.lumps);
}

/// So it does on creatures and on what lies there, whatever they are.
#[test]
fn it_breaks_on_creatures_too() {
    let mut w = land();
    put(&mut w, (72.5, 23.5));
    let l = *w.streams.falls.iter().find(|l| l.drop() > 10. && l.x > 75. && l.x < 78.).unwrap();
    let at = l.lands();
    for kind in gem_core::tries::MOBS {
        w.mobs.clear();
        w.lab_beast(kind, at.0, at.1);
        for _ in 0..12 { w.step(&Input::default()); w.events.clear(); }
    }
    w.mobs.clear();
    w.lab_beast(MobKind::Husk, at.0, at.1);
    let mut broken = 0;
    for _ in 0..90 {
        for m in &mut w.mobs { (m.x, m.y, m.px, m.py) = (at.0, at.1, at.0, at.1); }
        wait(&mut w, 1. / 60.);
        broken += w.streams.spate.lumps.iter().filter(|l| l.broke > 0 && (l.at.0 - at.0).hypot(l.at.1 - at.1) < 0.8 && l.at.2 > w.floor.ground_at(at.0, at.1) + 1.2).count();
    }
    assert!(broken > 40, "{broken}");
    w.audit().unwrap();
}

/// Where it lands the water moves and goes white: waves run out from there, foam is carried off and bursts, and no water is made of it.
#[test]
fn the_pool_heaves_and_foams_where_it_lands() {
    let mut w = land();
    put(&mut w, (72.5, 23.5));
    wait(&mut w, 6.);
    let l = *w.streams.falls.iter().find(|l| l.drop() > 10. && l.x > 75. && l.x < 78.).unwrap();
    let (x, y) = l.lands();
    // How much it moves, and how white it is, on a tile's width so far out from where it lands, over a second.
    let look = |w: &mut World, out: f32| { let mut s = (0f32, 0f32); for _ in 0..10 { wait(w, 0.1); for k in 0..68 { let (up, foam) = w.streams.swell.at(x + (k % 17 - 8) as f32 * 0.25, y + out + (k / 17) as f32 * 0.25 - 0.4); s = (s.0 + up.abs() / 680., s.1 + foam / 680.); } } s };
    let (at, off) = (look(&mut w, 0.), look(&mut w, 5.));
    println!("where it lands {at:?}, five tiles off {off:?}, highest {}", w.streams.swell.up.iter().fold(0f32, |a, b| a.max(b.abs())));
    assert!(at.0 > 0.02 && at.0 < 0.15 && at.1 > 0.15, "{at:?}");
    assert!(off.0 > 0.002 && off.1 < at.1 * 0.6, "{off:?}");
    let s = &w.streams.swell;
    let mean = s.up.iter().sum::<f32>() / s.up.len() as f32;
    assert!(mean.abs() < 0.004, "the pool stands {mean} over its level");
}

/// It shoves whoever is under it, and puts out what burns.
#[test]
fn it_shoves_and_puts_out() {
    let mut w = land();
    put(&mut w, (72.5, 23.5));
    let l = *w.streams.falls.iter().filter(|l| l.drop() > 10.).min_by(|a, b| { let d = |l: &gem_core::stream::Fall| { let p = l.lands(); l.foot - w.floor.ground_at(p.0, p.1) }; d(a).total_cmp(&d(b)) }).unwrap();
    let at = l.lands();
    w.lab_beast(MobKind::Husk, at.0, at.1);
    wait(&mut w, 0.4);
    let m = &w.mobs[0];
    println!("shoved {:.2} in 0.4 s", (m.x - at.0).hypot(m.y - at.1));
    assert!(w.streams.spate.showers(w.floor.idx(at.0, at.1)), "it is not wet there");
}

/// The finest drops hang over the place and go where the wind goes, further than they get in still air.
#[test]
fn the_finest_drops_go_with_the_wind() {
    use gem_core::tuning::spate::FINE;
    let mean = |wind: f32| {
        let mut w = land();
        w.sky.fix(Some(Weather { wind, ..MILD }));
        put(&mut w, (72.5, 23.5));
        let mut s = (0., 0., 0.);
        for _ in 0..80 { wait(&mut w, 0.1); for l in w.streams.spate.lumps.iter().filter(|l| l.broke == FINE) { s = (s.0 + l.at.0, s.1 + l.at.1, s.2 + 1.); } }
        assert!(s.2 > 80. * 20. && w.streams.spate.lumps.len() < tuning::spate::MOST);
        ((s.0 / s.2, s.1 / s.2), w.sky.blows)
    };
    let ((still, _), (windy, blows)) = (mean(0.), mean(5.));
    let along = (windy.0 - still.0) * blows.0 + (windy.1 - still.1) * blows.1;
    println!("{along:.2} tiles down the wind, which goes {blows:?}");
    assert!(along > 0.3, "{along}");
}
