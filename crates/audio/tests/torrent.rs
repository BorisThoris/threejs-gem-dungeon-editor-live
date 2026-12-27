//! The great fall by ear: a roar beside it, a rumble from the yard, and dull with the head under water.
use gem_audio::Recorder;
use gem_core::{View, World, tuning::DT};

const SR: u32 = 24_000;

/// Decibels of all of it, and of what is above 1 kHz, for one who stands there; with the fall and without it.
fn heard(at: (f32, f32), falls: bool) -> (f32, f32) {
    let mut w = World::lab_land(5);
    w.mobs.clear();
    if !falls { w.streams.falls.clear(); }
    let z = w.floor.ground_at(at.0, at.1);
    let p = &mut w.player;
    (p.x, p.y, p.px, p.py, p.z, p.pz) = (at.0, at.1, at.0, at.1, z, z);
    w.player.room = w.floor.room_of(at.0, at.1);
    let view = View { yaw: -std::f32::consts::FRAC_PI_2, pitch: 0. };
    let (mut rec, mut out) = (Recorder::new(SR, 5), vec![]);
    for _ in 0..150 { rec.frame(Some(&w), view, &[], false, 1., 0., DT, &mut out); }
    out.clear();
    for _ in 0..180 { rec.frame(Some(&w), view, &[], false, 1., 0., DT, &mut out); }
    let k = 1. - (-std::f32::consts::TAU * 1000. / SR as f32).exp();
    let (mut all, mut high, mut low) = (0f64, 0f64, [0f32; 2]);
    for (i, x) in out.iter().enumerate() { let l = &mut low[i % 2]; *l += (x - *l) * k; all += (*x as f64).powi(2); high += ((x - *l) as f64).powi(2); }
    let db = |v: f64| (10. * (v / out.len() as f64).max(1e-12).log10()) as f32;
    (db(all), db(high))
}

#[test]
fn the_fall_roars_near_and_rumbles_from_the_yard() {
    let places = [("pool's bank", (72.5, 24.5)), ("behind it", (77.5, 13.8)), ("the lake's shore", (70.5, 38.5)), ("the yard", (56., 53.5)), ("under water", (76.5, 18.5))];
    let [bank, behind, shore, yard, under] = places.map(|(name, at)| {
        let (with, without) = (heard(at, true), heard(at, false));
        println!("{name}: {:.1} dB, above 1 kHz {:.1}; without the fall {:.1}, {:.1}", with.0, with.1, without.0, without.1);
        (with, without)
    });
    assert!(bank.0.0 > shore.0.0 + 3. && shore.0.0 > yard.0.0, "nearer is louder");
    assert!(bank.0.0 > bank.1.0 + 10. && behind.0.0 > behind.1.0 + 10., "beside it one hears little else");
    assert!(yard.0.0 > yard.1.0 + 1., "it is not heard in the yard");
    // From far off and under water it is dull.
    let dull = |l: (f32, f32)| l.0 - l.1;
    assert!(dull(yard.0) > dull(bank.0) + 2., "from the yard it hisses");
    assert!(dull(under.0) > dull(bank.0) + 6., "under water it hisses");
    // And never so loud that nothing else gets through.
    assert!(behind.0.0 < -12., "it drowns the rest");
}
