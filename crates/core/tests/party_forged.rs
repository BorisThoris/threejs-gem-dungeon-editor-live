//! A party comes from another machine, whole. Whoever wrote it may have put anything in it.

use gem_core::*;

/// Walks about and hits what is there.
fn about(k: u32) -> Input { Input { mx: (k as f32 / 40.).cos(), my: (k as f32 / 40.).sin(), attack: k % 50 == 10, kick: k % 170 == 90, use_: k % 90 == 60, aim: Some(k as f32 / 60.), ..Default::default() } }
fn plays(w: &mut World, steps: u32) { for n in 0..steps { let given: Vec<Input> = (0..w.seats()).map(|k| about(n + 25 * k as u32)).collect(); w.step_party(&given); } }

#[test]
fn nobody_comes_in_with_a_limb_or_a_height_beyond_reckoning() {
    let mut w = World::lab(5);
    w.mobs.clear();
    w.lab_guard(8.5, 7.5, false);
    let m = &mut w.mobs[0];
    let mut parts = vec![];
    m.stand(1., &mut parts, &mut Default::default());
    m.limp = tumble::Limp::of(m.figure(), &m.body, &parts, gem_matter::V::default()).map(Box::new);
    assert!(m.limp.is_some() && World::party_unpack(&w.party_pack()).is_some(), "as it is it comes in");
    let forged: [(&str, fn(&mut Mob)); 8] = [
        ("height", |m| m.h = 2e38),
        ("joint", |m| m.limp.as_mut().unwrap().limbs[1].here.2 = 2e38),
        ("turn", |m| m.limp.as_mut().unwrap().limbs[1].turn.0.0 = 2e38),
        ("corner", |m| m.limp.as_mut().unwrap().hull[0].0 = 2e38),
        ("strength", |m| m.limp.as_mut().unwrap().firm = 2e38),
        ("weight", |m| m.limp.as_mut().unwrap().limbs[0].mass = 1e-40),
        ("bone", |m| m.limp.as_mut().unwrap().limbs[1].on = Some(200)),
        ("side", |m| m.limp.as_mut().unwrap().round = 0.5),
    ];
    for (what, forge) in forged {
        let mut w = w.clone();
        forge(&mut w.mobs[0]);
        assert!(World::party_unpack(&w.party_pack()).is_none(), "a forged {what} comes in");
    }
}

#[test]
fn a_forged_party_does_no_harm() {
    let all = gem_asked::map(0..4, |t| {
        let mut w = World::party(5 + t, &Delver::ALL[..2 + t as usize % 3]);
        plays(&mut w, 900);
        if t > 1 { w.quits(1); }
        let packed = w.party_pack();
        assert!(World::party_unpack(&packed).is_some());
        let (mut r, mut taken, mut none) = (rng::Rng::new(31 + t), 0, 0);
        for k in 0..900 {
            let mut b = packed.clone();
            for _ in 0..r.int(1, 3) {
                // Most of it is the floor's tiles. The first player stands at the front, the others at the end.
                let far = if k % 3 == 0 { b.len() } else { 6000.min(b.len()) } as i32;
                let at = r.int(0, far - 1) as usize;
                let at = if k % 3 == 1 { b.len() - 1 - at } else { at };
                b[at] = [0, 1, 2, 127, 128, 255, b[at] ^ 1, b[at].wrapping_add(1)][r.int(0, 7) as usize];
            }
            if k % 40 == 0 { b.truncate(r.int(0, b.len() as i32 - 1) as usize); }
            match World::party_unpack(&b) { None => none += 1, Some(mut w) => { taken += 1; w.sit(w.seats() - 1); w.sit(0); plays(&mut w, 60); } }
        }
        (taken, none)
    });
    for (taken, none) in all { println!("{taken} lies that make a party, {none} that do not"); assert!(none > 50); }
}
