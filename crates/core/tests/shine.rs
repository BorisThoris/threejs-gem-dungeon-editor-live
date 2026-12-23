//! That a light which has shrunk with what made it changes nothing about who sees whom, unless it was one the rules go by.

use gem_core::bot::Bot;
use gem_core::map::MobKind;
use gem_core::*;
use gem_matter::Zone;

/// A run with the fire cut out of every Warden's head as it turns up. `bright`: its light is put back to what it was with it.
/// What everybody did in it, step by step, as one number; and for how many steps such a light was less than whole.
fn run(seed: u32, bright: bool) -> (u64, u32) {
    let mut w = World::new(seed, Delver::ALL[seed as usize % Delver::ALL.len()]);
    let mut bot = Bot::new(true);
    let (mut print, mut dim) = (0xcbf2_9ce4_8422_2325u64, 0);
    for _ in 0..3 * 60 * 60 {
        for m in w.mobs.iter_mut().filter(|m| m.kind == MobKind::Warden && m.body.skin.is_empty()) { m.strip(&[Zone::Head]); }
        for l in w.lights.iter_mut().filter(|l| l.kind == LightKind::Warden && l.radius < 3.4) { dim += 1; if bright { l.radius = 3.4; } }
        let input = bot.play(&w);
        w.step(&input);
        let mut mix = |v: f32| print = (print ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3);
        for v in [w.player.x, w.player.y, w.player.exposure, w.player.ether, w.player.lives as f32, w.events.len() as f32] { mix(v); }
        for m in &w.mobs { mix(m.x); mix(m.y); mix(m.hp as f32); mix(m.mode as u8 as f32); }
        w.events.clear();
        if matches!(w.phase, Phase::Won | Phase::Lost | Phase::Crossroads) { break; }
    }
    (print, dim)
}

#[test]
fn nobody_goes_by_the_light_of_a_warden() {
    let mut dim = 0;
    for seed in [5, 9, 21] {
        let (a, b) = (run(seed, false), run(seed, true));
        assert_eq!(a.0, b.0, "seed {seed}");
        dim += a.1;
    }
    println!("{dim} steps with less light");
    assert!(dim > 300, "no Warden to go by");
}

/// Whole creatures light as they always did, in play as well as on paper.
#[test]
fn a_whole_one_lights_as_before() {
    for (kind, h, r, light) in [(MobKind::Warden, 1.9, 3.4, LightKind::Warden), (MobKind::Wisp, 1.2, 4.2, LightKind::Wisp), (MobKind::Sentry, 1.7, 2., LightKind::Sentry)] {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_beast(kind, 9.5, 6.);
        for _ in 0..3 { w.step(&Input::default()); }
        let l = w.lights.iter().find(|l| l.kind == light).unwrap_or_else(|| panic!("{kind:?} gives none"));
        assert_eq!((l.h, l.radius), (h, r), "{kind:?}");
    }
}
