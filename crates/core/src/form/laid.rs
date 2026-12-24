//! How what is overhead lies. Stone does not bend: a slab that has given way lies in pieces, each still straight, one a little
//! turned and one a little beside where it was, and between them it has cracked. Timber does bend, all of it in one long bow.

use super::*;

/// How far beside its place each corner of a tile of roof is now, east and south in tiles, and on which of its sides (west, north,
/// east, south, a bit for each) there is a crack.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Laid { pub off: [[f32; 2]; 4], pub cracks: u8 }

impl Form {
    pub fn laid(&self, x: i32, y: i32) -> Laid { self.laid.get(&(y * self.w + x)).copied().unwrap_or_default() }

    pub(super) fn lay(&mut self, f: &Floor, shut: &impl Fn(i32, i32) -> bool, ages: &[f32]) {
        let roll = |i: i32, k: u32| { let mut r = Rng::new((i as u32).wrapping_mul(0x9e37_79b1) ^ f.seed.wrapping_mul(37) ^ k.wrapping_mul(0xc2b2_ae35)); r.next(); r.unit() };
        // Where one row of pieces ends and the next begins: two to four tiles on, never the same twice.
        let cut = |v: i32, salt: i32| { let edge = |k: i32| k * PIECE + (roll(k + salt * 977, 1) * 2.) as i32; let k = v.div_euclid(PIECE); if v < edge(k) { k - 1 } else { k } };
        let piece = |x: i32, y: i32| {
            if shut(x, y) { return None; }
            let r = f.room_at[(y * f.w + x) as usize];
            if usize::try_from(r).is_ok_and(|r| matches!(self.rooms[r], Cause::True | Cause::Dug)) { return None; }
            let row = cut(y, r as i32 + 2);
            Some((r, row, cut(x + (roll(row, 2) * PIECE as f32) as i32, row + 31 * (r as i32 + 2))))
        };
        let mut laid = BTreeMap::new();
        for y in 0..f.h { for x in 0..f.w {
            let Some(own) = piece(x, y) else { continue };
            let at = [0, 1, 2, 3].map(|c| [(x + (c & 1)) as f32, (y + (c >> 1)) as f32]);
            let room = usize::try_from(own.0).ok();
            if let Some(r) = room.filter(|r| f.rooms[*r].biome == Biome::Timber) {
                let m = &f.rooms[r];
                let bow = |k: u32| { let v = roll(r as i32, 40 + k) * 2. - 1.; BOW * ages[r] * (0.5 + 0.5 * v.abs()) * v.signum() };
                let (a, b) = (bow(0), bow(1));
                let arc = |t: f32| (t.clamp(0., 1.) * std::f32::consts::PI).sin();
                laid.insert(y * f.w + x, Laid { off: at.map(|p| [a * arc((p[1] - m.y as f32) / m.h as f32), b * arc((p[0] - m.x as f32) / m.w as f32)]), cracks: 0 });
                continue;
            }
            let key = own.0 as i32 * 7919 + own.1 * 613 + own.2 * 101;
            let old = room.map_or(1., |r| ages[r]);
            let v = |k: u32| (roll(key, k) * 2. - 1.) * old;
            // About the middle of the piece.
            let (mx, my) = ((own.2 * PIECE) as f32 + 1.5, (own.1 * PIECE) as f32 + 1.5);
            let (turn, by) = (TURNED * v(3), [BESIDE * v(4), BESIDE * v(5)]);
            let off = at.map(|p| [by[0] - turn * (p[1] - my), by[1] + turn * (p[0] - mx).clamp(-4., 4.)]);
            let level = |a: i32, b: i32| (f.ceil[(b * f.w + a) as usize] - f.ceil[(y * f.w + x) as usize]).abs() < 0.01;
            let cracks = [(x - 1, y), (x, y - 1), (x + 1, y), (x, y + 1)].into_iter().enumerate().filter(|(_, n)| piece(n.0, n.1).is_some_and(|o| o != own) && level(n.0, n.1)).map(|(k, _)| 1 << k).sum();
            laid.insert(y * f.w + x, Laid { off, cracks });
        } }
        self.laid = laid;
    }
}
