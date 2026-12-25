//! A party comes from another machine, whole. Whoever wrote it may have put anything in it.

use gem_core::*;

/// Walks about and hits what is there.
fn about(k: u32) -> Input { Input { mx: (k as f32 / 40.).cos(), my: (k as f32 / 40.).sin(), attack: k % 50 == 10, shove: k % 170 == 90, use_: k % 90 == 60, aim: Some(k as f32 / 60.), ..Default::default() } }
fn plays(w: &mut World, steps: u32) { for n in 0..steps { let given: Vec<Input> = (0..w.seats()).map(|k| about(n + 25 * k as u32)).collect(); w.step_party(&given); } }

#[test]
fn a_forged_party_does_no_harm() {
    let threads: Vec<_> = (0..4u32).map(|t| std::thread::spawn(move || {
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
    })).collect();
    for t in threads { let (taken, none) = t.join().expect("no lie makes it fall over"); println!("{taken} lies that make a party, {none} that do not"); assert!(none > 50); }
}
