//! The blades of what grows on open ground (`gem_core::green`), so many to a tile and fewer the further off, made anew when
//! the eye has moved on or some of it has been eaten, trodden, mown or burnt. The bending is the shader's.

use crate::level::Level;
use bytemuck::{Pod, Zeroable};
use gem_core::World;
use gem_core::green::Sort;
use gem_core::inspect::Lens;

#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
#[repr(C)]
pub struct Blade { pub at: [f32; 4], pub look: [u8; 4], pub how: [u8; 4] }

/// Blades on a tile right in front of the eye, and how far there are any.
const MANY: usize = 34;
const FAR: f32 = 30.;
/// The eye may go this far before they are laid anew, and so long at least passes between two times.
const MOVED: f32 = 1.5;
const EVERY: f32 = 0.2;

/// How many of them are drawn so far off, of all there are. `grass.wgsl` says the same.
fn thick(away: f32) -> f32 { let k = ((away - 24.) / 6.).clamp(0., 1.); (1.12 - away * 0.075).clamp(0.1, 1.) * (1. - k * k * (3. - 2. * k)) }
fn hash(x: i32, y: i32, k: u32) -> u32 { let h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ k.wrapping_mul(0xc2b2_ae35); let h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d); let h = (h ^ h >> 12).wrapping_mul(0x297a_2d39); h ^ h >> 15 }

const PETALS: [[u8; 3]; 5] = [[236, 232, 214], [240, 200, 74], [214, 84, 92], [142, 120, 214], [236, 232, 214]];

/// The flowers of a meadow that lies in drifts (`gem_core::garden`): ox-eyes, buttercups, poppies, cornflowers; their colour and
/// how wide they are.
const DRIFTS: [([u8; 3], u8); gem_core::tuning::garden::DRIFTS as usize] = [([236, 232, 214], 62), ([240, 194, 52], 50), ([204, 48, 38], 66), ([88, 102, 214], 56)];
/// So many heads on a tile where they are thickest; and the share of the grass that is gone from afar when the last of them go.
const HEADS: usize = 30;
const LASTS: f32 = 0.4;

#[derive(Default)]
pub struct Grass { pub blades: Vec<Blade>, rev: u32, eye: [f32; 2], since: f32, seed: u32 }
impl Grass {
    /// The blades stay till the next frame: it has to see that there were any, or the card keeps them.
    pub fn forget(&mut self) { self.rev = u32::MAX; self.since = EVERY; }
    /// Whether they are other blades than before.
    pub fn frame(&mut self, w: Option<&World>, level: &Level, eye: [f32; 3], dt: f32) -> bool {
        let Some(w) = w.filter(|w| !w.green.tufts.is_empty()) else { let had = !self.blades.is_empty(); self.blades.clear(); return had };
        self.since += dt;
        let moved = (eye[0] - self.eye[0]).hypot(eye[1] - self.eye[1]) > MOVED;
        if self.seed == w.floor.seed && !moved && (w.green.rev == self.rev || self.since < EVERY) && !self.blades.is_empty() { return false; }
        (self.rev, self.eye, self.since, self.seed) = (w.green.rev, [eye[0], eye[1]], 0., w.floor.seed);
        self.blades.clear();
        let f = &w.floor;
        let r = FAR as i32 + 1;
        for ty in (eye[1] as i32 - r).max(0)..(eye[1] as i32 + r).min(f.h) { for tx in (eye[0] as i32 - r).max(0)..(eye[0] as i32 + r).min(f.w) {
            let t = w.green.tufts[(ty * f.w + tx) as usize];
            let blooms = w.green_fresh(tx as f32 + 0.5, ty as f32 + 0.5) > 0.5;
            if t.sort == Sort::Bare || t.high < 0.03 && t.burnt <= 0. { continue; }
            // As near as the eye may come before the next time.
            let away = ((tx as f32 + 0.5 - eye[0]).hypot(ty as f32 + 0.5 - eye[1]) - 0.7 - MOVED).max(0.);
            let rich = f.rich(tx, ty);
            let most = match t.sort { Sort::Fern => 16, Sort::Reed => 24, _ => MANY };
            let n = (most as f32 * thick(away)).ceil() as usize;
            let drift = f.drift(tx, ty).filter(|_| blooms && t.sort == Sort::Flowers && t.high > 0.15);
            for k in 0..n {
                let h = hash(tx, ty, k as u32);
                let part = |s: u32| (h >> s & 255) as f32 / 255.;
                let (x, y) = (tx as f32 + part(0), ty as f32 + part(8));
                let g = level.ground_at(x, y);
                // Trodden ground shows between what is left.
                if part(16) < t.worn * 0.8 { continue; }
                let black = t.burnt > 0.35 && t.high < 0.15;
                if black && k % 3 > 0 { continue; }
                let high = if black { 0.07 + 0.06 * part(16) } else { t.high * match t.sort { Sort::Reed => 1.35, Sort::Fern => 0.75, _ => 0.72 } * (0.6 + 0.5 * part(16)) + 0.03 };
                let (sort, wide) = match t.sort { _ if black => (5, 30), Sort::Fern => (1, 84), Sort::Reed => (2, 48), _ => (0, 34) };
                let rank = (k as f32 / most as f32 * 255.) as u8;
                let how = [(h >> 4) as u8, (h >> 13) as u8, rank, wide];
                let dry = if rich * 255. > (h >> 13 & 255) as f32 { 0 } else { ((h >> 11) as u8).max(1) };
                self.blades.push(Blade { at: [x, y, g, high], look: [(h >> 21) as u8, dry, (t.damp * 255.) as u8, sort], how });
                if black { continue; }
                // Flowers of a kind stand together.
                if t.sort == Sort::Flowers && drift.is_none() && k % 4 == 1 && blooms { let c = PETALS[(hash(tx.div_euclid(3), ty.div_euclid(3), 77) as usize + (h >> 28) as usize / 13) % PETALS.len()]; self.blades.push(Blade { at: [x, y, g, high * 1.04], look: [c[0], c[1], c[2], 3], how: [how[0], how[1], rank, 74] }); }
                if t.sort == Sort::Reed && k % 3 == 1 { self.blades.push(Blade { at: [x, y, g, high * 0.97], look: [104, 70, 40, 4], how: [how[0], how[1], rank, 60] }); }
            }
            // A drift is flowers first and grass after, and its colour carries as far as grass is drawn at all.
            let Some((kind, much)) = drift else { continue };
            let (c, wide) = DRIFTS[kind as usize % DRIFTS.len()];
            for k in 0..(HEADS as f32 * much).ceil() as u32 {
                let rank = k as f32 / HEADS as f32 * LASTS;
                if rank > thick(away) + 0.02 { break; }
                let h = hash(tx, ty, 500 + k);
                let part = |s: u32| (h >> s & 255) as f32 / 255.;
                if part(16) < t.worn * 0.8 { continue; }
                let (x, y) = (tx as f32 + part(0), ty as f32 + part(8));
                let (g, high) = (level.ground_at(x, y), t.high * 0.72 * (0.75 + 0.4 * part(20)) + 0.05);
                let how = [(h >> 4) as u8, (h >> 13) as u8, (rank * 255.) as u8, wide];
                if away < 9. { self.blades.push(Blade { at: [x, y, g, high], look: [110, 40, (t.damp * 255.) as u8, 0], how: [how[0], how[1], how[2], 24] }); }
                // No two of a kind are quite the same colour.
                let c = c.map(|v: u8| (v as f32 * (0.66 + 0.34 * part(12))) as u8);
                self.blades.push(Blade { at: [x, y, g, high * 1.03], look: [c[0], c[1], c[2], 3], how });
            }
        } }
        true
    }
}

/// Wind, what falls and what is wet, as `common.wgsl` has them.
pub fn weather(w: Option<&World>, lens: Lens, calm: bool, flashes: bool) -> [[f32; 4]; 4] {
    let Some(s) = w.map(|w| &w.sky).filter(|s| s.on && lens == Lens::Off) else { return [[0.; 4], [0.; 4], [0.; 4], [0., 0., 0., 1.]] };
    let wind = if calm { s.wind.min(0.8) } else { s.wind };
    let me = w.map_or((0., 0.), |w| (w.player.x, w.player.y));
    let far = |h: &(f32, f32, f32)| (h.0 - me.0).hypot(h.1 - me.1) - h.2;
    let warm = s.hearths.iter().min_by(|a, b| far(a).total_cmp(&far(b))).map_or([0.; 4], |h| [h.0, h.1, h.2, 0.]);
    let warm = [warm[0], warm[1], warm[2], w.map_or(1., |w| w.green.fresh)];
    [[s.blows.0 * wind, s.blows.1 * wind, wind, if calm { 0. } else { s.drift }], [s.rain, s.snow, s.mist, s.lying], [s.soaked, if flashes { s.flash } else { 0. }, s.rime(), s.light()], warm]
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::sky::Weather;
    #[test]
    fn blades_are_laid_when_there_is_something_new_and_not_otherwise() {
        let fair = Weather { hour: 12., warm: 14., wind: 1., ..Default::default() };
        let mut w = World::lab_glade(3, fair);
        let mut l = Level::default();
        l.build(&w.floor);
        let mut g = Grass::default();
        let eye = [22.5, 32.5, 1.5];
        assert!(g.frame(Some(&w), &l, eye, 0.1));
        println!("{} blades", g.blades.len());
        assert!((4_000..60_000).contains(&g.blades.len()));
        assert!(!g.frame(Some(&w), &l, eye, 0.1) && !g.frame(Some(&w), &l, [23., 32.5, 1.5], 1.));
        w.green.rev += 1;
        assert!(g.frame(Some(&w), &l, eye, 0.3));
        let below = World::new(3, gem_core::data::Delver::ALL[0]);
        assert!(g.frame(Some(&below), &l, eye, 0.1) && g.blades.is_empty());
    }
    /// The shader draws fewer the further off; there must always be as many here as it asks for.
    #[test]
    fn there_are_never_fewer_than_are_drawn() { for k in 0..300 { let d = k as f32 * 0.1; assert!(thick(d) >= thick(d + 0.1) - 1e-5); } assert!(thick(0.) == 1. && thick(30.) < 1e-5); }
    #[test]
    fn a_floor_without_grass_takes_the_old_blades_off_the_card() {
        let mut g = Grass { blades: vec![Blade::zeroed()], ..Grass::default() };
        g.forget();
        assert!(g.frame(None, &Level::default(), [0.; 3], 0.01), "the card is told");
        assert!(g.blades.is_empty());
    }
}
