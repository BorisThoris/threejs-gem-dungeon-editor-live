//! What would show of `struck`: who goes first, who hardly goes, that it runs over into what the rules do, that it ends, and that nobody is seen far
//! from where they are.
use gem_matter::struck::*;
use gem_matter::{Act, Figure, GRAIN, Part, Stuff, V, Zone, bones::frame, plan, pose, v};

/// Everybody who can come apart.
fn all() -> impl Iterator<Item = Figure> { Figure::ALL.iter().copied().filter(|f| gem_matter::anatomy(*f).apart) }
/// Very different ones: two legs and plates, a giant, four legs, no legs, wings, stone, one single lump, a plant, ten legs, the largest there is.
const WHO: [Figure; 20] = { use Figure::*; [Bonehand, Ironhand, Husk, Warden, Cutpurse, Golem, Clockwork, Slime, Gob, Rat, Louse, Stoat, Harrier, Toad, Briar, Mimic, Cinder, Prism, Olm, Crown] };

fn stands(f: Figure) -> Vec<Part> { let mut p = vec![]; pose(f, Act::Idle, 0.3, &mut p); p }
/// The place of it that a blow from `from` meets, so high of all its height.
fn met(f: Figure, parts: &[Part], high: f32, from: V) -> V {
    let own = || plan(f).slots.iter().filter(|s| s.zone != Zone::Held).map(|s| parts[s.part as usize].put(s.at));
    let top = own().map(|q| q.2).fold(0f32, f32::max);
    let far = |q: &V| (q.2 - high * top).abs() * 4. - q.dot(from);
    own().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap()
}
fn blow(at: V, way: V, push: f32) -> Contact { Contact { at, way, push, drags: 0.03, on: Stuff::Flesh, by: Stuff::Iron } }
fn struck(f: Figure, parts: &[Part], c: &Contact, heavy: f32) -> Struck { let mut s = Struck::new(f); s.meets(parts, None, Some(0.), c, &Sent { heavy, ..Default::default() }); s }
fn beat(parts: &[Part], has: Has, held: bool, soon: f32) -> Beat<'_> { Beat { parts, has, held, soon, free: None } }
/// How far the farthest grain of each bone is from where it was, and of what it holds.
fn strays(f: Figure, was: &[Part], now: &[Part]) -> (Vec<f32>, f32) {
    let b = frame(f);
    let (mut out, mut held) = (vec![0f32; b.bones.len()], 0f32);
    for s in &plan(f).slots {
        let far = (now[s.part as usize].put(s.at) - was[s.part as usize].put(s.at)).len();
        assert!(far.is_finite(), "{f:?}: a grain is nowhere");
        if s.zone == Zone::Held { held = held.max(far); } else { let k = b.of[s.part as usize] as usize; out[k] = out[k].max(far); }
    }
    (out, held)
}
fn seen(s: &Struck, parts: &[Part]) -> Vec<Part> { let mut q = vec![]; if s.rests() { parts.to_vec() } else { s.drawn(1., &mut q); q } }
fn most(of: &[f32]) -> f32 { of.iter().copied().fold(0., f32::max) }

#[test]
fn what_is_met_goes_first_and_what_hangs_on_it_follows() {
    use Figure::*;
    for (f, zone, from) in [(Bonehand, Zone::ArmL, v(1., -0.6, -0.3)), (Bonehand, Zone::Head, v(1., 0., 0.)), (Bonehand, Zone::LegR, v(1., 0., -0.5)), (Golem, Zone::ArmL, v(0.3, -1., -0.5)), (Warden, Zone::Head, v(1., 0., 0.)), (Clockwork, Zone::ArmL, v(1., -0.6, -0.3))] {
        let parts = stands(f);
        let at = plan(f).slots.iter().filter(|s| s.zone == zone).map(|s| parts[s.part as usize].put(s.at)).max_by(|a, b| a.dot(from).total_cmp(&b.dot(from))).unwrap();
        let mut s = struck(f, &parts, &blow(at, v(-from.0, -from.1, 0.).norm(), 12.), 4.);
        s.tick(&beat(&parts, Has::Stands, true, 1.));
        let first = strays(f, &parts, &seen(&s, &parts)).0;
        assert!(first[s.met()] > 0. && most(&first) <= first[s.met()] * 1.6, "{f:?} {zone:?}: {first:.3?}, and {} was met", s.met());
        for _ in 0..8 { s.tick(&beat(&parts, Has::Stands, true, 1.)); }
        let later = strays(f, &parts, &seen(&s, &parts)).0;
        let rest = |of: &[f32]| of.iter().enumerate().filter(|(k, _)| *k != s.met()).map(|k| *k.1).fold(0f32, f32::max);
        println!("{f:?} {zone:?}: {:.2} grains and the rest {:.2} in the first step, {:.2} and {:.2} after nine", first[s.met()] / GRAIN, rest(&first) / GRAIN, later[s.met()] / GRAIN, rest(&later) / GRAIN);
        assert!(rest(&later) > 0.03 * GRAIN, "{f:?} {zone:?}: nothing follows");
    }
}

#[test]
fn the_heavier_somebody_is_the_less_it_moves_them() {
    let gone = |f: Figure| {
        let parts = stands(f);
        let mut s = struck(f, &parts, &blow(met(f, &parts, 0.6, v(1., 0., 0.)), v(-1., 0., 0.), 12.), 2.5);
        // Along the blow, and over the time of three shakes, so that what only shakes goes nowhere.
        let mut far = 0f32;
        for _ in 0..18 { s.tick(&beat(&parts, Has::Stands, false, 1.)); let q = seen(&s, &parts); far -= plan(f).slots.iter().map(|s| (q[s.part as usize].put(s.at) - parts[s.part as usize].put(s.at)).0).sum::<f32>() / plan(f).slots.len() as f32; }
        far / 18. / GRAIN
    };
    let all = [Figure::Rat, Figure::Bonehand, Figure::Husk].map(|f| (f, gone(f)));
    println!("each goes, in grains, {all:.2?}");
    for w in all.windows(2) { assert!(w[0].1 > w[1].1, "{:?} against {:?}", w[0], w[1]); }
}

#[test]
fn what_is_light_leaves_the_floor_and_what_is_heavy_does_not() {
    for (f, leaves) in [(Figure::Rat, true), (Figure::Toad, true), (Figure::Bonehand, false), (Figure::Golem, false), (Figure::Warden, false)] {
        let parts = stands(f);
        let low = |q: &[Part]| plan(f).slots.iter().map(|s| q[s.part as usize].put(s.at).2).fold(f32::MAX, f32::min);
        let mut s = struck(f, &parts, &blow(met(f, &parts, 0.6, v(1., 0., 0.)), v(-1., 0., 0.), 33.), 6.3);
        let mut up = 0f32;
        for n in 0..60 { s.tick(&beat(&parts, Has::Stands, n < 9, 1.)); let q = low(&seen(&s, &parts)) - low(&parts); up = up.max(q); assert!(q > -0.6 * GRAIN, "{f:?} is in the floor by {q}"); }
        println!("{f:?}: {:.2} grains off the floor", up / GRAIN);
        assert_eq!(up > 0.3 * GRAIN, leaves, "{f:?}: {}", up / GRAIN);
    }
}

/// The rules hold somebody still for nine beats and then send them off at once. Nothing that is seen leaps, and it never stands still meanwhile.
#[test]
fn it_runs_through_the_standstill_into_what_the_rules_do() {
    for f in [Figure::Bonehand, Figure::Husk, Figure::Rat, Figure::Clockwork] {
        let parts = stands(f);
        let fast = 3. * GRAIN * 60.;
        let goes = |_: usize| (v(-fast, 0., 0.), V::default());
        let mut s = Struck::new(f);
        s.meets(&parts, None, Some(0.), &blow(met(f, &parts, 0.8, v(1., 0., 0.)), v(-1., 0., 0.), 12.), &Sent { heavy: 2.5, still: 0.15, goes: Some(&goes), dead: false, slides: false });
        let (mut was, mut went) = (parts.clone(), 0f32);
        for n in 0..40 {
            let gone = if n < 9 { 0. } else { (n - 8) as f32 * fast / 60. * 0.9f32.powi(n - 9) };
            let now: Vec<Part> = parts.iter().map(|p| Part { at: p.at + v(-gone, 0., 0.), ..*p }).collect();
            s.tick(&beat(&now, Has::Sways, n < 9, 1.));
            let q = seen(&s, &now);
            let step = most(&strays(f, &was, &q).0) / GRAIN;
            assert!(step < 4.5, "{f:?}: {step} grains in step {n}");
            assert!(n == 0 || (step - went).abs() < 2.2, "{f:?}: from {went} to {step} grains a step at {n}");
            assert!(n > 8 || step > 0.2, "{f:?} stands still in step {n}");
            (was, went) = (q, step);
        }
    }
}

#[test]
fn it_ends_in_the_pose_it_plays() {
    for f in WHO { let parts = stands(f); for has in [Has::Stands, Has::Staggers, Has::Dead] { for push in [4., 15., 50.] { for high in [0.1, 0.5, 0.95] {
        let mut s = struck(f, &parts, &blow(met(f, &parts, high, v(1., 0.3, 0.)), v(-1., -0.3, 0.), push), 3.);
        let mut n = 0;
        while !s.rests() { s.tick(&beat(&parts, has, false, 1.)); n += 1; assert!(n < 240, "{f:?} {has:?} {push} at {high}: it goes on and on"); }
    } } } }
}

#[test]
fn nobody_alive_is_seen_further_away_than_a_blow_leaves_time_for() {
    let mut far = (0f32, 0f32, 0f32);
    for f in all() { let parts = stands(f); for push in [0.5, 12., 200., 1e6] { for high in [0.05, 0.4, 1.] { for way in [v(-1., 0., 0.), v(0., 1., 0.), v(0.4, -0.4, 0.8), v(0., 0., -1.)] {
        let from = if way.2 > -0.5 { -way } else { v(1., 0., 0.) };
        let c = blow(met(f, &parts, high, from), way, push);
        let sent = Sent { heavy: 5., ..Default::default() };
        let mut s = struck(f, &parts, &c, 5.);
        // And one that has lost every third grain, and what it had on one side.
        if high == 0.4 { s.meets(&parts, Some(&|i| { let p = &plan(f).slots[i]; (i % 3 > 0 && !matches!(p.zone, Zone::ArmL | Zone::LegL)).then_some(p.stuff) }), Some(0.), &c, &sent); }
        for n in 0..50 {
            if n % 13 == 12 { s.meets(&parts, None, Some(0.), &c, &sent); }
            let soon = ((40 - n) as f32 / 60.).max(0.);
            s.tick(&beat(&parts, [Has::Stands, Has::Staggers, Has::Sways][n as usize / 13 % 3], n < 9, soon));
            let (body, held) = strays(f, &parts, &seen(&s, &parts));
            // Half a grain for those beyond the corners it is measured at.
            let (trunk, limbs) = (ASTRAY.0.min(CLOSES * soon) + 0.5 * GRAIN, ASTRAY.1.min(CLOSES * soon) + 0.5 * GRAIN);
            let over = |far: f32, may: f32| (far - may) / GRAIN;
            far = (far.0.max(body[0]), far.1.max(most(&body)), far.2.max(held));
            assert!(body[0] <= trunk && most(&body) <= limbs, "{f:?}, {push} at {high}, step {n}: trunk {:.2} over, limbs {:.2} over", over(body[0], trunk), over(most(&body), limbs));
        }
    } } } }
    println!("in grains, a trunk {:.2}, limbs {:.2}, what is held {:.2}", far.0 / GRAIN, far.1 / GRAIN, far.2 / GRAIN);
}

#[test]
fn a_body_stays_in_one_piece() {
    let mut worst = (0f32, Figure::Rat);
    for f in WHO { let parts = stands(f); for high in [0.1, 0.5, 0.95] {
        let mut s = struck(f, &parts, &blow(met(f, &parts, high, v(1., 0.4, 0.)), v(-1., -0.4, 0.), 40.), 4.);
        for n in 0..20 { s.tick(&beat(&parts, Has::Stands, n < 9, 1.)); let q = seen(&s, &parts);
            for b in &frame(f).bones { let mut opens: Vec<f32> = b.joint.iter().map(|(i, j)| { let at = |of: &[Part], i: u16| { let s = &plan(f).slots[i as usize]; of[s.part as usize].put(s.at) };
                (at(&q, *i) - at(&q, *j)).len() - (at(&parts, *i) - at(&parts, *j)).len() }).collect();
                opens.sort_by(f32::total_cmp);
                if let Some(o) = opens.get(opens.len() / 2) && *o > worst.0 { worst = (*o, f); } } }
    } }
    println!("the middle of a joint opens by {:.2} grains at the most, of {:?}", worst.0 / GRAIN, worst.1);
    assert!(worst.0 < GRAIN * 2.);
}

#[test]
fn whoever_has_lost_a_limb_or_all_of_it_is_still_no_trouble() {
    for f in WHO { let parts = stands(f); let p = plan(f); let c = blow(met(f, &parts, 0.7, v(1., 0., 0.)), v(-1., 0., 0.), 10.); let sent = Sent { heavy: 3., ..Default::default() };
        for gone in Zone::ALL { let mut s = Struck::new(f); s.meets(&parts, Some(&|i| (p.slots[i].zone != gone).then_some(p.slots[i].stuff)), Some(0.), &c, &sent); for _ in 0..30 { s.tick(&beat(&parts, Has::Stands, false, 1.)); } assert!(seen(&s, &parts).iter().all(|q| q.at.len().is_finite()), "{f:?} without {gone:?}"); }
        let mut s = Struck::new(f); s.meets(&parts, Some(&|_| None), Some(0.), &c, &sent); assert!(s.rests(), "{f:?}");
        for bad in [blow(c.at, v(0., 0., 0.), 10.), blow(c.at, c.way, f32::NAN), blow(c.at, c.way, -3.)] { assert!(struck(f, &parts, &bad, 3.).rests(), "{f:?}"); }
    }
}
