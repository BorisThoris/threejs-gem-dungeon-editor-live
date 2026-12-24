//! How many blows it takes, and what it costs: the feel of the fight in numbers, to lay beside those of another build.
//!
//!     cargo run -p gem_core --release --example blows

use gem_core::map::MobKind::{self, *};
use gem_core::*;
use std::f32::consts::FRAC_PI_2;

const SEEDS: u32 = 16;
const WHO: [(&str, MobKind, bool); 7] = [("guard", Bonehand, false), ("in plate", Bonehand, true), ("husk", Husk, false), ("thief", Cutpurse, false), ("harrier", Harrier, false), ("rat", Rat, false), ("warden", Warden, true)];

/// The lab with one of them awake `d` in front of the player, on open floor.
fn set(seed: u32, (_, kind, clad): (&str, MobKind, bool), arm: Weapon, d: f32) -> World {
    let mut w = World::lab(seed);
    w.floor.things.clear();
    w.mobs.clear();
    (w.player.x, w.player.y, w.player.px, w.player.py) = (9.5, 8., 9.5, 8.);
    let id = w.lab_beast(kind, 9.5, 8. - d);
    let m = w.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.clad = clad && kind == Bonehand;
    m.face = FRAC_PI_2;
    m.gone = false;
    m.set(match kind { Bonehand | Husk => Mode::Chase, Harrier => Mode::Down, Cutpurse => Mode::Idle, _ => Mode::Stagger });
    (w.player.weapon, w.player.lives, w.player.max_lives, w.player.charges) = (arm, 99, 99, 24);
    w
}
fn up(w: &World) -> Option<usize> { w.mobs.iter().position(|m| m.mode != Mode::Dead && !m.gone) }

/// It stands still for it. Where on it the blow lands goes from the head to the knees and back.
fn blows(seed: u32, who: (&str, MobKind, bool), arm: Weapon) -> f32 {
    let mut w = set(seed, who, arm, 1.2);
    for n in 0..60 {
        for k in 0..130 {
            let Some(i) = up(&w) else { return n as f32 + (k > 0) as u8 as f32 };
            let m = &mut w.mobs[i];
            (m.x, m.y, m.h) = (9.5, 6.8, 0.);
            m.set(match who.1 { Harrier => Mode::Down, Cutpurse => Mode::Idle, _ => Mode::Stagger });
            m.timer = 9.;
            w.step(&Input { aim: Some(-FRAC_PI_2), attack: k == 0, pitch: [0., -0.35, 0.05, -0.15][(n + seed as usize) % 4], ..Default::default() });
            w.events.clear();
            if w.time >= w.player.ready_at && k > 20 { break; }
        }
    }
    60.
}
/// It fights back, and the player swings whenever they can, and does not step aside. Blows, hearts lost, seconds.
fn fight(seed: u32, who: (&str, MobKind, bool), arm: Weapon) -> [f32; 3] {
    let mut w = set(seed, who, arm, 2.5);
    let (mut n, mut lost) = (0., 0.);
    for k in 0..60 * 60 {
        let Some(i) = up(&w) else { return [n, lost, k as f32 / 60.] };
        let (m, p) = (&w.mobs[i], &w.player);
        let (dx, dy) = (m.x - p.x, m.y - p.y);
        let near = dx.hypot(dy) < arm.info().reach.min(2.9) + 0.2;
        let attack = near && w.time >= p.ready_at;
        n += attack as u8 as f32;
        let had = p.lives;
        w.step(&Input { aim: Some(dy.atan2(dx)), attack, ..Default::default() });
        lost += (had - w.player.lives).max(0) as f32;
        w.events.clear();
    }
    [n, lost, 60.]
}
fn mean(of: impl Fn(u32) -> f32) -> f32 { (0..SEEDS).map(of).sum::<f32>() / SEEDS as f32 }

fn main() {
    print!("blows to kill, standing still\n{:<13}", "");
    for w in WHO { print!("{:>10}", w.0); }
    for &arm in Weapon::MADE { print!("\n{:<13}", format!("{arm:?}")); for who in WHO { print!("{:>10.2}", mean(|s| blows(s, who, arm))); } }
    print!("\n\nfighting back: blows / hearts lost / seconds\n{:<13}", "");
    for w in &WHO[..3] { print!("{:>22}", w.0); }
    for &arm in Weapon::MADE { print!("\n{:<13}", format!("{arm:?}")); for who in &WHO[..3] { let f = |k: usize| mean(|s| fight(s, *who, arm)[k]); print!("{:>22}", format!("{:.2} / {:.2} / {:.1}", f(0), f(1), f(2))); } }
    println!("\n\nin plate with a shield up, awake: blows until the first one is through / until he is dead");
    for &arm in Weapon::MADE { println!("{:<13}{:>6.2} / {:.2}", format!("{arm:?}"), mean(|s| behind(s, arm).0), mean(|s| behind(s, arm).1)); }
}
/// He stands behind his shield and is struck from the front, and nobody is clever about it.
fn behind(seed: u32, arm: Weapon) -> (f32, f32) {
    let mut w = set(seed, WHO[1], arm, 1.2);
    let id = w.mobs[0].id;
    w.lab_shield(Some(id));
    // On his feet, and it is in front of him.
    for _ in 0..60 { let m = &mut w.mobs[0]; m.set(Mode::Idle); (m.x, m.y) = (9.5, 6.8); w.step(&Input { aim: Some(-FRAC_PI_2), ..Default::default() }); }
    let mut through = 0.;
    for n in 0..60 {
        for k in 0..130 {
            let Some(i) = up(&w) else { let n = n as f32 + (k > 0) as u8 as f32; return (if through > 0. { through } else { n }, n) };
            let m = &mut w.mobs[i];
            (m.x, m.y, m.h) = (9.5, 6.8, 0.);
            if m.mode != Mode::Idle || m.t > 2. { m.set(Mode::Idle); }
            let had = m.hp;
            w.step(&Input { aim: Some(-FRAC_PI_2), attack: k == 0, pitch: [0., -0.35, 0.05, -0.15][(n + seed as usize) % 4], ..Default::default() });
            w.events.clear();
            if through == 0. && w.mobs[i].hp < had { through = n as f32 + 1.; }
            if w.time >= w.player.ready_at && k > 20 { break; }
        }
    }
    (60., 60.)
}
