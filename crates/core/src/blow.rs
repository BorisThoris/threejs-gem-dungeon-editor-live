//! How a blow is told of, for whoever hears it: what it met, what it was of, and its energy.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::data::Weapon;
use crate::ether::Cut;
use crate::state::{Mob, World};
use crate::tuning::{blow::*, contact::BOUNCES, noise};
use gem_matter::{Stuff, plan};
use std::sync::OnceLock;

/// What met what in a blow, and how hard, 0 to 1. It goes with `Ev::Hit` in one number.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Met { pub on: Stuff, pub by: Stuff, pub force: f32 }
impl Met {
    /// This hit still counts for simulation and captions. The kick event carries its own audiovisual impact.
    pub const HEARD_AS_KICK: u64 = 1 << 24;
    pub fn pack(self) -> u64 { (1 + self.on as u64) | (self.by as u64) << 8 | ((self.force.clamp(0., 1.) * 255.) as u64) << 16 }
    pub fn of(cells: u64) -> Option<Met> {
        let of = |n: u64| Stuff::ALL.get(n as usize & 255).copied();
        Some(Met { on: of((cells & 255).checked_sub(1)?)?, by: of(cells >> 8)?, force: (cells >> 16 & 255) as f32 / 255. })
    }
}
/// The energy of something of that weight, in grains of stone, at that speed, in tiles a second: 0 a thrown pebble, 1 an axe swung with
/// both hands. The ear goes by how many times as much it is.
pub fn energy(weight: f32, speed: f32) -> f32 { ((weight * speed * speed).larger(1.).logarithm2() * LOUDER - FAINT).clamp(LEAST, 1.) }

/// What a weapon weighs, in grains of stone, and what it strikes with, worked out from its figure.
fn weighed(w: Weapon) -> (f32, Stuff) {
    static ALL: [OnceLock<(f32, Stuff)>; Weapon::ALL.len()] = [const { OnceLock::new() }; Weapon::ALL.len()];
    *ALL[w as usize].get_or_init(|| { let f = w.figure(); (plan(f).slots.iter().map(|s| s.stuff.weighs()).sum(), crate::groan::mostly(f)) })
}

impl World {
    /// What a blow on `m` is, for the ear. One that nobody holds a weapon to goes by the harm it does.
    pub(crate) fn met(&self, m: &Mob, damage: i32, cut: &Cut) -> Met {
        let on = m.body.mostly(m.figure());
        let p = &self.player;
        if self.sim.fist && let Some(blow) = p.arms.hand_blow() && p.act == crate::Act::Attack {
            let by = p.limbs.of(crate::limbs::Place::Hands).map_or(Stuff::Flesh, |hand| hand.stuff);
            let (mine, its) = (self.weight_behind(), m.heft());
            return Met { on, by, force: energy(mine * its / (mine + its), blow.impact_speed()) };
        }
        // From the eye that aims, and a gun a little under it.
        let eyes = self.sight_eye(m.z).2;
        let touched_point = matches!(cut, Cut::Ball { .. }) && self.sim.touch.is_some();
        let mine = touched_point || matches!(cut, Cut::Blade { eye, .. } | Cut::Ball { eye, .. } if (eye.0, eye.1) == (p.x, p.y) && (eye.2 - eyes).abs() < 0.2);
        let w = p.working_arm();
        let (by, force) = match cut {
            _ if mine && w.balls > 0 => (Stuff::Iron, energy(BALL.0, BALL.1)),
            _ if mine => {
                let (weight, by) = p.found().map_or_else(|| weighed(p.weapon), |k| k.weighs());
                // Round as far as its arc, or straight out, in the time it takes to come.
                let (reach, arc) = if p.arms.charged() { let (reach, arc, _) = p.stroke_span(); (reach, arc) } else if p.arms.special() {
                    let (_, _, reach, arc, _) = crate::tuning::arms::stroke(p.weapon);
                    let s = p.handling();
                    (reach * s.reach, arc * s.arc)
                } else { (w.reach, w.arc) };
                let way = reach * (2. * arc.to_radians()).larger(1.);
                let wind = if p.arms.heavy() || p.arms.quick { p.swing_times().0 } else { w.windup };
                (if p.loot.get(p.weapon).is_some() { self.blade_is() } else { by }, energy(weight * self.heft() * p.handling().mass, way / (wind + COMES)))
            }
            Cut::None => (Stuff::Flesh, HAND),
            _ => (Stuff::Iron, energy(HARM.0 * damage.clamp(1, 8) as f32, HARM.1)),
        };
        Met { on, by, force }
    }

    /// How many tiles off a blow on a body is heard: as far as the weapon by itself where it goes into something soft, and up to `noise::HIT`
    /// the harder what it met is and the harder it came. `stopped`: how much of it was held up. A plate or a shield that throws it back rings.
    pub(crate) fn blow_heard(&self, met: Met, stopped: f32) -> f32 {
        let own = self.player.working_arm().noise.smaller(noise::HIT);
        let hard = if stopped > BOUNCES { 1. } else { (met.on.ring().hard / noise::RINGS_OUT).smaller(1.) };
        let dull = hard.raised(4);
        own + (noise::HIT - own) * (dull + (hard - dull) * met.force * met.force)
    }
}
