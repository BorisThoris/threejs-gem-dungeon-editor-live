//! What a place itself shows in the air and on its walls: motes of whatever hangs or grows there, dust of the dry ground, and a glint
//! off ore that lies bare in a face. All of it is asked of the world where it is, and where there is nothing there is nothing to see.

use super::{Bit, Fx, POOL};
use gem_core::World;
use gem_core::flakes::colour;
use gem_core::map::{Floor, ThingKind};
use gem_core::smoke::{KINDS, airs};
use gem_matter::plan;

/// Motes looked for in a second, how far from the eye, and how many glints there are at most in a second.
const MOTES: f32 = 26.;
const ROUND: f32 = 8.;
const GLINTS: f32 = 5.;
/// Less of anything in the air than this shows no motes; and a grain that shines less than this has no glint.
const SHOWS: f32 = 0.02;
const SHINES: u8 = 7;

impl Fx {
    /// Dust in still air, spores over what sheds them, flakes in smoke.
    pub fn motes(&mut self, w: Option<&World>, f: &Floor, eye: [f32; 2], dt: f32) {
        if self.unit() > MOTES * dt || self.bits.len() > POOL / 2 { return; }
        let (x, y) = (eye[0] + self.span(-ROUND, ROUND), eye[1] + self.span(-ROUND, ROUND));
        if x < 1. || y < 1. || x >= f.w as f32 - 1. || y >= f.h as f32 - 1. || !f.tile(x, y).open() { return; }
        let (i, roll) = (f.idx(x, y), self.unit());
        let hangs = w.and_then(|w| {
            let sheds = w.growth.at(x, y).and_then(|(s, deep)| Some((s.row().airs.as_ref()?, deep)));
            (0..KINDS).map(|k| (airs(k), w.smoke.of_kind(k, i))).chain(sheds).find(|(_, much)| *much > SHOWS && roll < *much)
        });
        let (rgb, rise) = match hangs {
            Some((a, _)) => (a.rgb.map(|c| (c as u16 * 3 / 2).min(255) as u8), 0.12 * a.rises),
            None => {
                let (on, wet) = w.map_or((f.faced(i), false), |w| { let g = w.underfoot(x, y); (g.stuff, g.wet.is_some()) });
                if wet || roll > on.ring().grit { return; }
                (colour(on), 0.02)
            }
        };
        let (h, life, gain, seed) = (f.ground_at(x, y) + self.span(0.1, 2.8), self.span(4., 9.), self.span(0.6, 1.4), self.unit());
        self.put(Bit { x, y, h, vh: rise, life, size: 0.6, drag: 0.4, gain, alpha: 0.7, rgb, seed, wander: 0.6, ..Default::default() });
    }
    /// Now and then the light catches a grain of ore that is bare. One that has been dug out has none left to catch it.
    pub fn glints(&mut self, w: &World, eye: [f32; 2], dt: f32) {
        if self.unit() > GLINTS * dt { return; }
        let near = |t: &&gem_core::map::Thing| !t.gone && t.kind == ThingKind::Ore && (t.x - eye[0]).hypot(t.y - eye[1]) < ROUND;
        let n = w.floor.things.iter().filter(near).count();
        let Some(t) = w.floor.things.iter().filter(near).nth((self.unit() * n as f32) as usize) else { return };
        let mut parts = vec![];
        let Some(f) = gem_core::props::stand(t, 0., &mut parts) else { return };
        let (slots, body) = (&plan(f).slots, w.prop(t.id).map(|p| &p.body));
        for _ in 0..8 {
            let k = (self.unit() * slots.len() as f32) as usize % slots.len();
            let (s, held) = (&slots[k], body.is_none_or(|b| b.skin[k].held));
            if s.core || !held || s.stuff.row().gloss < SHINES { continue; }
            let at = parts[s.part as usize].put(s.at);
            let out = (t.face.cos() * 0.03, t.face.sin() * 0.03);
            self.put(Bit { x: at.0 + out.0, y: at.1 + out.1, h: w.floor.foot_of(t) + at.2, life: 0.8, size: 3., gain: 3., alpha: 1., rgb: s.rgb, glow: true, ..Default::default() });
            return;
        }
    }
}
