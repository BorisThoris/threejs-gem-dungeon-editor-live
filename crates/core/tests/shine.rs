//! That a light which has shrunk with what made it changes nothing about who sees whom, unless it was one the rules go by.

use gem_core::bot::Bot;
use gem_core::map::MobKind;
use gem_core::*;
use gem_matter::Zone;

/// What is done to the lights after every step, before anybody goes by them.
#[derive(Clone, Copy, PartialEq)]
enum To { Nothing, /// A Warden's is put back to what it was with all of its fire.
    Bright, /// Braziers and torches have none.
    Dark }
/// A run with the fire cut out of every Warden's head as it turns up.
/// What everybody did in it, step by step, as one number; and for how many steps such a light was less than whole.
fn run(seed: u32, to: To) -> (u64, u32) {
    let mut w = World::new(seed, Delver::ALL[seed as usize % Delver::ALL.len()]);
    let mut bot = Bot::new(true);
    let (mut print, mut dim) = (0xcbf2_9ce4_8422_2325u64, 0);
    for _ in 0..3 * 60 * 60 {
        for m in w.mobs.iter_mut().filter(|m| m.kind == MobKind::Warden && m.body.skin.is_empty()) { m.strip(&[Zone::Head]); }
        for l in w.lights.iter_mut().filter(|l| l.kind == LightKind::Warden && l.radius < 3.4) { dim += 1; if to == To::Bright { l.radius = 3.4; } }
        if to == To::Dark { w.lights.retain(|l| !matches!(l.kind, LightKind::Brazier | LightKind::Torch)); }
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
    let (mut dim, mut told) = (0, false);
    for seed in [5, 9, 21] {
        let (a, b) = (run(seed, To::Nothing), run(seed, To::Bright));
        assert_eq!(a.0, b.0, "seed {seed}");
        dim += a.1;
        told |= a.0 != run(seed, To::Dark).0;
    }
    println!("{dim} steps with less light");
    assert!(dim > 300, "no Warden to go by");
    assert!(told, "this would not notice if somebody did");
}

/// Whole creatures light as they always did, in play as well as on paper.
#[test]
fn a_whole_one_lights_as_before() {
    for (kind, h, r, light) in [(MobKind::Warden, 1.9, 3.4, LightKind::Warden), (MobKind::Crown, 3., 8., LightKind::Boss), (MobKind::Wisp, 1.2, 4.2, LightKind::Wisp), (MobKind::Sentry, 1.7, 2., LightKind::Sentry)] {
        let mut w = World::lab(5);
        w.mobs.clear();
        w.lab_beast(kind, 9.5, 6.);
        for _ in 0..3 { w.step(&Input::default()); }
        let l = w.lights.iter().find(|l| l.kind == light).unwrap_or_else(|| panic!("{kind:?} gives none"));
        assert_eq!((l.h, l.radius), (h, r), "{kind:?}");
    }
}
