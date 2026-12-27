//! Twenty guards chase a stationary delver in the Assay Room.

use gem_core::{Input, Mode, Phase, World};
use std::hint::black_box;
use std::time::Instant;

const AT: (f32, f32) = (11.25, 9.2);
const SEEDS: [u32; 3] = [5, 6, 7];
const STEPS: usize = 240;

fn assay(seed: u32) -> World {
    let mut world = World::lab(seed);
    world.floor.things.clear();
    world.mobs.clear();
    (world.player.x, world.player.y) = AT;
    (world.player.px, world.player.py) = AT;
    world.player.stood = AT;
    for row in 0..4 {
        for column in 0..5 {
            // Keep the starting angle calculation in the host's runtime math.
            let (x, y) = black_box((8.6 + column as f32 * 0.39, 5.3 + row as f32 * 0.39));
            world.lab_guard(x, y, (row + column) % 4 == 0);
            let guard = world.mobs.last_mut().expect("guard was spawned");
            guard.face = (AT.1 - y).atan2(AT.0 - x);
            guard.set(Mode::Chase);
        }
    }
    world
}

pub(super) fn run() {
    let mut wall = Vec::with_capacity(SEEDS.len() * STEPS);
    let mut work = 0.;
    let (mut nearby, mut mixed, mut rigs) = (0, 0, 0);
    for seed in SEEDS {
        let mut world = assay(seed);
        for step in 0..STEPS {
            let start = Instant::now();
            let was = super::worked();
            world.step(&Input::default());
            work += super::worked() - was;
            wall.push(start.elapsed());
            assert_eq!(world.phase, Phase::Play, "seed {seed}, step {step}: the encounter ended early");
            for (i, a) in world.mobs.iter().enumerate() {
                let active = a.limp.is_some();
                rigs += usize::from(active);
                for b in &world.mobs[i + 1..] {
                    let (dx, dy) = (a.x - b.x, a.y - b.y);
                    if dx * dx + dy * dy < 0.6 * 0.6 {
                        nearby += 1;
                        mixed += usize::from(active != b.limp.is_some());
                    }
                }
            }
        }
        let mut trace = 0xcbf29ce484222325_u64;
        for m in &world.mobs {
            for word in [m.id, m.x.to_bits(), m.y.to_bits(), m.face.to_bits()] {
                trace = (trace ^ u64::from(word)).wrapping_mul(0x100000001b3);
            }
        }
        println!("seed {seed}: trace {trace:016x}");
    }
    wall.sort_unstable();
    let n = wall.len();
    let ms = |p: usize| wall[(n * p).div_ceil(100) - 1].as_secs_f64() * 1000.;
    println!("{n} steps; wall p50 {:.3} ms, p95 {:.3} ms, p99 {:.3} ms; worked {:.2} s", ms(50), ms(95), ms(99), work / 1000.);
    println!("mean per step: {:.2} nearby pairs, {:.2} with one active rig, {:.2} active rigs",
        nearby as f64 / n as f64, mixed as f64 / n as f64, rigs as f64 / n as f64);
}
