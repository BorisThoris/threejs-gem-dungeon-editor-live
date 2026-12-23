//! What is in the air out of doors: pollen over high grass, leaves off the trees when it blows, something small over the
//! flowers by day and lights over the wet places by night. There is no more of it than of the dust below.

use super::*;
use gem_core::World;
use gem_core::green::{Sort, is_tree};
use gem_core::map::ThingKind;

const RATE: f32 = 34.;
impl Fx {
    /// `ground`: how high the land is somewhere.
    pub fn open_air(&mut self, w: &World, eye: [f32; 3], dt: f32, ground: impl Fn(f32, f32) -> f32) {
        self.base = 0.;
        let s = &w.sky;
        if self.unit() > RATE * dt || self.bits.len() > POOL / 2 || s.rain > 0.15 || s.snow > 0.1 { return; }
        let (a, d) = (self.span(0., std::f32::consts::TAU), 1. + 12. * self.unit().sqrt());
        let (x, y) = (eye[0] + a.cos() * d, eye[1] + a.sin() * d);
        if !w.floor.under_sky(x, y) { return; }
        let (wx, wy) = w.wind_at(x, y);
        let (t, seed, what) = (w.tuft(x, y), self.unit(), self.unit());
        let still = Bit { x, y, h: ground(x, y) + 0.2, vx: wx * 0.4, vy: wy * 0.4, vh: 0., age: 0., life: self.span(3., 7.), size: 0.6, grow: 0., fall: 0., drag: 0.1, gain: 1., alpha: 0.8, rgb: [255; 3], glow: false, smoke: false, seed, wander: 0.8, floor: 0. };
        if what < 0.4 {
            // Off a crown, and down with the wind.
            let near: Option<(f32, f32, ThingKind)> = w.floor.things.iter().filter(|t| is_tree(t.kind) && t.kind != ThingKind::Pine && !t.gone && (t.x - x).hypot(t.y - y) < 2.5).map(|t| (t.x, t.y, t.kind)).next();
            let Some((tx, ty, kind)) = near else { return };
            if self.unit() > 0.15 + s.wind * 0.12 { return; }
            let rgb = match (kind, (seed * 3.) as u32) { (ThingKind::Birch, _) => [206, 172, 62], (_, 0) => [96, 116, 44], (_, 1) => [148, 128, 48], _ => [168, 96, 44] };
            let h = ground(tx, ty) + self.span(1.8, 2.8);
            self.put(Bit { x: tx + a.cos() * 0.9, y: ty + a.sin() * 0.9, h, vh: -0.35, rgb, size: 1.1, wander: 1.6, life: 6.5, ..still });
        } else if s.night() {
            if t.high < 0.3 || s.warm < 6. || s.wind > 3. || !matches!(t.sort, Sort::Reed | Sort::Fern) && what < 0.93 { return; }
            let (vh, h) = (self.span(-0.04, 0.08), still.h + self.span(0.1, 0.9));
            self.put(Bit { h, vh, vx: 0., vy: 0., rgb: [176, 236, 96], glow: true, gain: 1.4, size: 0.9, wander: 1.1, ..still });
        } else if t.sort == Sort::Flowers && what < 0.62 && s.wind < 4. && s.warm > 8. {
            let rgb = [[244, 236, 206], [240, 176, 60], [130, 168, 232]][(seed * 3.) as usize % 3];
            let h = still.h + self.span(0.2, 0.7);
            self.put(Bit { h, vx: 0., vy: 0., rgb, size: 1.5, wander: 3.4, life: 7., ..still });
        } else if t.high > 0.25 && s.warm > 6. {
            let (vh, h) = (self.span(-0.02, 0.06), still.h + self.span(0.1, 1.6));
            self.put(Bit { h, vh, rgb: [250, 236, 186], gain: 0.8, ..still });
        }
    }
}
