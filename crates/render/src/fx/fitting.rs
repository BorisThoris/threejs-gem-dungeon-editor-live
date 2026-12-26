//! Outfit grains rise above the counter and disperse when the gear has settled into the loadout.

use super::Fx;
use crate::{grains::Grains, level::Level};
use gem_core::{World, ether::Body, seen, wield::Hand};
use gem_matter::{Act, Figure, Part, R, V, aim, moves::{self, Grip}, yaw};

pub(super) const SHOW_FOR: f32 = 2.45;

pub(super) struct Fitting { pub seat: usize, pub kit: u8, pub x: f32, pub y: f32, pub age: f32 }

impl Fx {
    pub(crate) fn fitting_hands(&self, seat: usize) -> bool { self.fittings.iter().any(|f| f.seat == seat && f.age < 1.45) }

    pub(crate) fn show_fittings(&self, w: &World, level: &Level, out: &mut Grains, calm: bool) {
        if w.depth != 0 { return; }
        for f in &self.fittings {
            if f.seat >= w.seats() || w.left(f.seat) { continue; }
            let p = w.seat(f.seat);
            let g = level.ground_at(f.x, f.y);
            let reveal = if calm { 1. } else { ((f.age - 0.12) / 0.95).clamp(0., 1.) };
            let fade = if calm { 1. } else { ((SHOW_FOR - f.age) / 0.34).clamp(0., 1.) };
            let height = g + 0.76 + 1.5 * (reveal * fade);
            let turn = yaw(0.65 + if calm { 0. } else { 0.34 * f.age });
            let middle = V(f.x, f.y, 0.78);
            let present = |out: &mut Grains| { if reveal < 1. || fade < 1. { out.trim(height); } };
            let glow = if calm { 0.12 } else { 0.16 + 0.85 * (1. - reveal * fade) };
            for (i, arm) in w.outfit_weapons(f.kit).enumerate() {
                let position = middle + V(0., 0.31 + i as f32 * 0.29, 0.51);
                let grip = Grip { at: position, turn: aim(V(0.39, -0.32, 0.86), V(1., 0., 0.)) };
                let figure = seen::weapon(arm);
                out.body(0, figure, &Body::default(), g, 0., glow, |parts, _| {
                    moves::hold(figure, &grip, parts);
                    for q in parts {
                        q.at = position + (q.at - position) * 0.75;
                        q.turn = R(q.turn.0 * 0.75, q.turn.1 * 0.75, q.turn.2 * 0.75);
                    }
                });
                present(out);
            }
            if let Some((figure, body)) = &p.gear.plates {
                let at = middle + V(0., -0.10, -0.08);
                let size = 0.67;
                out.body(0, *figure, body, g, 0., glow, |parts, _| {
                    gem_matter::pose(*figure, Act::Idle, 0., parts);
                    arranged(parts, at, turn, size);
                });
                present(out);
            }
            if let Some(shield) = p.gear.shield_in(Hand::Left).or_else(|| p.gear.shield_in(Hand::Right)) {
                out.body(0, Figure::Shield, shield, g, 0., glow, |parts, _| {
                    gem_matter::pose(Figure::Shield, Act::Idle, 0., parts);
                    arranged(parts, middle + V(0., -0.48, 0.37), turn, 0.8);
                });
                present(out);
            }
            if !calm {
                for k in 0..44 {
                    let t = k as f32 * 2.399 + f.age * 6.;
                    let r = 0.34 + 0.34 * fade + 0.025 * (k % 4) as f32;
                    let h = height + 0.16 * (t * 0.8).sin() - (k % 6) as f32 * 0.047;
                    let at = V(f.x + t.cos() * r, f.y + t.sin() * r, h);
                    out.live.push(crate::grains::dot(at, 0.021 * fade, 0, [113, 237, 211], 2, V(0., 0., 1.), 0, 0));
                }
            }
        }
    }
}

fn arranged(parts: &mut [Part], at: V, turn: R, s: f32) {
    for p in parts {
        p.at = at + turn.go(p.at * s);
        p.turn = turn.then(R(p.turn.0 * s, p.turn.1 * s, p.turn.2 * s));
    }
}
