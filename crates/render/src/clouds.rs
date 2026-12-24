//! The clouds as the card sees them: for every grain of the sky a tone, from the dark of an underside to full sun. The rules say
//! which grains there are (`gem_core::clouds`); how the light gets to each is worked out here, a few rows a frame, because it
//! hardly changes and the card should not have to ask it for every pixel. `clouded` in `clouds.wgsl` walks through it.

use crate::{camera::V3, gpu::Gpu};
use gem_core::clouds::{ACROSS, Clouds, LAYERS, PUFF};

/// Two texels to a column, each seven grains of four bits, the lowest first: 0 for none, else its tone and one. The last four
/// bits say how many columns off, whichever way, the nearest is that has any: so far a look may leap. Beside all of those one
/// more to each: how hard it comes down from there; the rest is free.
pub const WIDE: usize = ACROSS * 3;
/// Rows of columns worked out in a frame.
const ROWS: usize = 2;
/// Tiles between the places asked for shade on the way to the sun and overhead.
const STRIDE: f32 = 4.;

/// The furthest a look leaps.
const LEAP: usize = 15;

/// How far the sun goes before all of it is lit anew, as the cosine: three degrees, less than one tone on nearly every grain.
const TURNS: f32 = 0.99863;

/// A row of columns, a bit for each.
type Row = u128;
const _: () = assert!(ACROSS == Row::BITS as usize);

#[derive(Default)]
pub struct Sheet { card: Vec<[u8; 4]>, /// By column: how far off along its own row the nearest cloud is.
    aside: Vec<u8>, turn: usize, up: bool,
    /// What each column had when it was last looked at, its water with it, and where the sun stood for all of them.
    had: Vec<u16>, load: Vec<u8>, to: V3, /// How far off the columns are that the light on one goes by, with the sun there.
    by: Vec<(i32, i32)>,
    /// By row: whose tones have to be worked out again, and who may be nearer to a cloud than it says, or further.
    pale: Vec<Row>, far: Vec<Row> }
impl Sheet {
    pub fn frame(&mut self, gpu: &Gpu, c: Option<&Clouds>, to: V3) {
        let Some(c) = c.filter(|c| !c.grains.is_empty()) else { self.up = false; return };
        for (y, n) in self.follow(c, to) { gpu.send_clouds(y, &self.card[y * WIDE..(y + n) * WIDE]); }
    }
    /// Brings the next rows up to the sky, and says which of them are not what they were: the first, and how many.
    fn follow(&mut self, c: &Clouds, to: V3) -> Option<(usize, usize)> {
        // All of it at once when somebody comes out under the sky.
        let all = !self.up;
        let rows = if all { ACROSS } else { ROWS };
        if all { *self = Sheet { card: vec![[0; 4]; WIDE * ACROSS], aside: vec![0; ACROSS * ACROSS], had: c.grains.clone(), load: c.load.clone(), to, by: goes_by(to), pale: vec![Row::MAX; ACROSS], far: vec![Row::MAX; ACROSS], turn: 0, up: true }; }
        // At the start of a round, so that none is lit two ways.
        if self.turn == 0 && self.to[0] * to[0] + self.to[1] * to[1] + self.to[2] * to[2] < TURNS { (self.to, self.by) = (to, goes_by(to)); self.pale.fill(Row::MAX); }
        if all { for y in 0..ACROSS { along(&c.grains[y * ACROSS..][..ACROSS], &mut self.aside[y * ACROSS..][..ACROSS]); } }
        // Far enough ahead that whatever a row goes by has been looked at before its turn comes.
        else { for y in self.turn..self.turn + rows { self.look(c, (y + LEAP) % ACROSS); } }
        let mut sent = all;
        for y in self.turn..self.turn + rows {
            let (pale, far) = (std::mem::take(&mut self.pale[y]), std::mem::take(&mut self.far[y]));
            let mut due = pale | far;
            sent |= due != 0;
            while due != 0 {
                let x = due.trailing_zeros() as usize;
                due &= due - 1;
                let to = &mut self.card[y * WIDE + x * 2..][..2];
                if pale >> x & 1 == 1 { for (t, new) in to.iter_mut().zip(column(&c.grains, c.load[y * ACROSS + x], x, y, self.to)) { *t = [new[0], new[1], new[2], new[3] | t[3] & 0xf0]; } }
                if far >> x & 1 == 1 { let off = leaps(&self.aside, x, y) << 4; for t in to { t[3] = t[3] & 15 | off; } }
            }
            for x in 0..ACROSS {
                let i = y * ACROSS + x;
                let (falls, was) = (if c.pours[i] { c.load[i] } else { 0 }, &mut self.card[y * WIDE + ACROSS * 2 + x][0]);
                if *was != falls { (*was, sent) = (falls, true); }
            }
        }
        let first = self.turn;
        self.turn = (first + rows) % ACROSS;
        sent.then_some((first, rows))
    }
    /// What has changed in a row, and whom it counts for.
    fn look(&mut self, c: &Clouds, y: usize) {
        let at = y * ACROSS..(y + 1) * ACROSS;
        // Whose grains are others, whose water is, and who has a cloud now and had none, or the other way round.
        let (mut other, mut wet, mut came): (Row, Row, Row) = (0, 0, 0);
        for (x, ((g, l), (had, load))) in c.grains[at.clone()].iter().zip(&c.load[at.clone()]).zip(self.had[at.clone()].iter_mut().zip(&mut self.load[at.clone()])).enumerate() {
            if g != had { other |= 1 << x; if (*g == 0) != (*had == 0) { came |= 1 << x; } *had = *g; }
            if l != load { *load = *l; if *g != 0 { wet |= 1 << x; } }
        }
        self.pale[y] |= wet;
        // Whoever goes by a column stands as far from it the other way.
        if other != 0 { for (a, b) in &self.by { self.pale[(y as i32 - b).rem_euclid(ACROSS as i32) as usize] |= other.rotate_right(a.rem_euclid(ACROSS as i32) as u32); } }
        if came != 0 { along(&c.grains[at.clone()], &mut self.aside[at]); marks(&mut self.far, came, y, LEAP); }
    }
}
/// The columns that `column` and `tone` ask about a grain, from its own: two each way, all beside it, and those on the way to the sun.
fn goes_by(to: V3) -> Vec<(i32, i32)> {
    let mut by: Vec<_> = (-2..=2).flat_map(|b: i32| (-2..=2).map(move |a: i32| (a, b))).filter(|(a, b)| a.abs() < 2 && b.abs() < 2 || *a == 0 || *b == 0).collect();
    // One that is come to just at an edge is there on both sides of it: a sum rounds otherwise in another place.
    for k in 1..7 { let at = |v: f32| [-1e-3, 1e-3].map(|e| (0.5 + v * (k as f32 * STRIDE / PUFF) + e).floor() as i32); for a in at(to[0]) { for b in at(to[1]) { by.push((a, b)); } } }
    by.sort_unstable();
    by.dedup();
    by
}
/// Everybody no further than `r` from one of `who` in row `y`, over the edges too.
fn marks(rows: &mut [Row], who: Row, y: usize, r: usize) {
    let wide = (1..=r as u32).fold(who, |all, k| all | who.rotate_left(k) | who.rotate_right(k));
    for k in 0..=2 * r { rows[(y + ACROSS - r + k) % ACROSS] |= wide; }
}

/// How far off the nearest cloud is along a row, which goes round.
fn along(row: &[u16], to: &mut [u8]) {
    for (x, d) in to.iter_mut().enumerate() { *d = (0..=LEAP).find(|k| row[(x + k) % ACROSS] != 0 || row[(x + ACROSS - k) % ACROSS] != 0).unwrap_or(LEAP) as u8; }
}
/// And in any direction, a step aslant counting as one.
fn leaps(aside: &[u8], x: usize, y: usize) -> u8 {
    let at = |k: usize| aside[(y + k) % ACROSS * ACROSS + x].min(aside[(y + ACROSS - k) % ACROSS * ACROSS + x]);
    let mut best = LEAP as u8;
    for k in 0..=LEAP { if k as u8 >= best { break; } best = best.min(at(k).max(k as u8)); }
    best
}

fn held(g: &[u16], x: i32, y: i32, z: i32) -> bool {
    let n = ACROSS as i32 - 1;
    (0..LAYERS as i32).contains(&z) && g[(y & n) as usize * ACROSS + (x & n) as usize] >> z & 1 == 1
}
/// The tones of one column. The water it carries darkens it, most at the foot.
fn column(g: &[u16], load: u8, x: usize, y: usize, to: V3) -> [[u8; 4]; 2] {
    let mut out = [[0u8; 4]; 2];
    let (x, y) = (x as i32, y as i32);
    // One with nothing at all beside it is too thin to be seen: it would hang there like a ball.
    let n = ACROSS as i32 - 1;
    if [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(a, b)| g[((y + b) & n) as usize * ACROSS + ((x + a) & n) as usize] == 0) { return out; }
    for z in (0..LAYERS as i32).filter(|z| held(g, x, y, *z)) {
        // Kept as its root: an eye tells the dark ones apart better than the light.
        let t = 1 + ((tone(g, (x, y, z), to) * (1. - load as f32 / 255. * (0.6 - 0.04 * z as f32))).sqrt() * 14. + 0.5) as u8;
        let (half, k) = (z as usize / 7, z as usize % 7);
        out[half][k / 2] |= t << (k % 2 * 4);
    }
    out
}
/// 0 to 1: which way the cloud bulges at a grain, and how much of it is between there and the sun, and overhead.
fn tone(g: &[u16], (x, y, z): (i32, i32, i32), to: V3) -> f32 {
    let mut out = [0f32; 3];
    for k in 0..3 { for s in [-1, 1] { for (far, much) in [(1, 0.7), (2, 1.)] {
        let mut e = [0; 3];
        e[k] = s * far;
        if !held(g, x + e[0], y + e[1], z + e[2]) { out[k] += s as f32 * much; }
    } } }
    let l = out.iter().map(|v| v * v).sum::<f32>().sqrt().max(0.5);
    let at = |k: f32, way: V3| held(g, (x as f32 + 0.5 + way[0] * k).floor() as i32, (y as f32 + 0.5 + way[1] * k).floor() as i32, (z as f32 + 0.5 + way[2] * k).floor() as i32);
    let deep = (1..7).filter(|k| at(*k as f32 * STRIDE / PUFF, to)).count() as f32;
    let over = (1..5).filter(|k| at(*k as f32 * STRIDE / PUFF, [0., 0., 1.])).count() as f32;
    let faces = (out[0] * to[0] + out[1] * to[1] + out[2] * to[2]) / l;
    // From below there is only what comes through: the thicker it is there, the darker. That gives an underside its hollows.
    if !held(g, x, y, z - 1) {
        let n = ACROSS as i32 - 1;
        let thick = (0..9).map(|k| g[((y + k / 3 - 1) & n) as usize * ACROSS + ((x + k % 3 - 1) & n) as usize].count_ones()).sum::<u32>() as f32 / 9.;
        return (0.6 * (-0.16 * thick).exp() + 0.2 * faces.max(0.)).clamp(0., 1.);
    }
    (0.68 + 0.4 * faces + 0.08 * out[2] / l - 0.06 * deep - 0.07 * over).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_faces_the_sun_is_lighter_than_what_does_not_and_no_grain_is_lost() {
        let mut g = vec![0u16; ACROSS * ACROSS];
        for y in 0..9 { for x in 0..9 { g[y * ACROSS + x] = 0x1ff; } }
        let to = [0.8, 0., 0.6];
        let t = |x, y, z| tone(&g, (x, y, z), to);
        assert!(t(8, 4, 8) > 0.9 && t(8, 4, 4) > t(0, 4, 4) + 0.3 && t(4, 4, 8) > t(4, 4, 0) + 0.3, "{} {} {} {} {}", t(8, 4, 8), t(8, 4, 4), t(0, 4, 4), t(4, 4, 8), t(4, 4, 0));
        for (x, y) in [(0, 0), (4, 4), (8, 2), (20, 20)] {
            let c = column(&g, 0, x, y, to);
            for z in 0..14 { assert_eq!(c[z / 7][z % 7 / 2] >> (z % 7 % 2 * 4) & 15 != 0, g[y * ACROSS + x] >> z & 1 == 1); }
        }
    }
    /// However the sky has changed, by itself or all at once, a sheet that has followed it has what a new one has.
    #[test]
    fn a_sheet_that_has_followed_is_as_good_as_a_new_one() {
        let to = [0.48, 0.36, 0.8];
        let asks = |cover, falls| gem_core::clouds::Asks { clock: 0., wind: (0.5, 0.2), cover, falls };
        let mut c = Clouds::new(asks(0.25, 0.), vec![], 0);
        let mut s = Sheet::default();
        assert_eq!(s.follow(&c, to), Some((0, ACROSS)));
        let same = |s: &mut Sheet, c: &Clouds, what: &str| {
            for _ in 0..2 * ACROSS / ROWS { s.follow(c, to); }
            let mut new = Sheet::default();
            new.follow(c, to);
            assert!(s.card == new.card, "{what}");
            assert!((0..ACROSS / ROWS).all(|_| s.follow(c, to).is_none()), "{what}: nothing more to send");
        };
        same(&mut s, &c, "nothing happened");
        // One comes at a corner, one goes from the middle of a cloud, and one gets heavy.
        c.grains[0] ^= 0x3f;
        c.grains[ACROSS * ACROSS - 1] ^= 1;
        let i = c.grains.iter().position(|g| *g != 0).unwrap();
        c.grains[i] = 0;
        let i = c.grains.iter().rposition(|g| g.count_ones() > 3).unwrap();
        (c.load[i], c.pours[i]) = (200, true);
        same(&mut s, &c, "a few columns");
        for (k, falls) in [(0.5, 0.), (0.9, 1.), (0.2, 0.)] {
            // It goes on while the sheet follows, and stops at any place of its round.
            for k2 in 0..700 { c.step(asks(k, falls)); if k2 % 2 == 0 { s.follow(&c, to); } }
            same(&mut s, &c, "a while of weather");
        }
        c = Clouds::new(asks(0.7, 1.), vec![], 0);
        same(&mut s, &c, "another sky");
        c.grains.fill(0);
        same(&mut s, &c, "none");
    }
    /// A look that leaps must not leap over a cloud.
    #[test]
    fn nothing_is_nearer_than_it_says() {
        let c = Clouds::new(gem_core::clouds::Asks { clock: 0., wind: (0., 0.), cover: 0.25, falls: 0. }, vec![], 0);
        let mut aside = vec![0; ACROSS * ACROSS];
        for (g, a) in c.grains.chunks(ACROSS).zip(aside.chunks_mut(ACROSS)) { along(g, a); }
        for i in (0..c.grains.len()).step_by(37) {
            let (x, y) = (i % ACROSS, i / ACROSS);
            let near = (0..=LEAP).find(|k| { let s = 2 * k + 1; (0..s * s).any(|j| c.grains[(y + ACROSS - k + j / s) % ACROSS * ACROSS + (x + ACROSS - k + j % s) % ACROSS] != 0) }).unwrap_or(LEAP);
            assert_eq!(leaps(&aside, x, y) as usize, near, "{x} {y}");
        }
    }
}
