//! How many rooms are safe as they stand, and what the others want for it: `cargo run --release -p gem_core --example havens -- <seeds>`.
use gem_core::map::ThingKind;
use gem_core::*;

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(200);
    for depth in 1..=tuning::FLOORS {
        let (mut rooms, mut yes, mut by, mut one, mut with) = (0, 0, [0; 4], [0; 4], 0);
        // Everything but the fire is as it should be, and one stands there: burning, or cold.
        let (mut trim, mut light, mut act) = (0, 0, 0);
        for s in 0..n {
            let mut w = World::new(s.wrapping_mul(0x9e37_79b1), Delver::ALL[0]);
            if depth > 1 { w = World::resume(&w.checkpoint().replace("depth=1", &format!("depth={depth}"))).expect("the same run, further down"); }
            let (mut any, mut here) = (false, false);
            for r in 0..w.floor.rooms.len() {
                let a = w.asks(r);
                let a = [a.shut, a.lit, a.dry, a.empty];
                rooms += 1;
                any |= a == [true; 4];
                if a == [true, false, true, true] {
                    let has = |on: bool| w.floor.things.iter().any(|t| t.room == r && !t.gone && t.on == on && (on && map::is_hearth(t) || t.kind == ThingKind::Brazier));
                    if has(true) { trim += 1; here = true; } else if has(false) { light += 1; here = true; }
                }
                yes += (a == [true; 4]) as u32;
                for k in 0..4 { by[k] += a[k] as u32; one[k] += (!a[k] && a.iter().filter(|b| !**b).count() == 1) as u32; }
            }
            with += any as u32;
            act += here as u32;
        }
        println!("floor {depth}: {rooms} rooms, {yes} safe as they stand, on {with} of {n} floors | shut {} lit {} dry {} empty {} | want only: a door {}, a fire {}, drying {}, a fight {} | one press away: {trim} to trim, {light} to light, on {act} floors", by[0], by[1], by[2], by[3], one[0], one[1], one[2], one[3]);
    }
}
